use std::{path::PathBuf, sync::Arc};

use launcher_core::config::Channel;

use crate::{error::StoreError, uuid::plain_uuid};

#[cfg(windows)]
mod dpapi;
#[cfg(any(windows, test))]
mod protected;

const SERVICE: &str = "com.createrington.launcher";
const CURSEFORGE_KEY_ACCOUNT: &str = "curseforge-api-key";

/// One of the tokens the vault keeps for an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Token {
    /// The Microsoft refresh token, which the Xbox Live, XSTS and Minecraft tokens are derived from.
    Microsoft,
    /// The refresh token of the main app.
    App,
    /// The account's last Minecraft access token with its expiry, used until it runs out and for a start while Microsoft cannot be reached.
    Minecraft,
    /// The account's Xbox Live user token with its expiry, so Microsoft is asked only once it runs out.
    Xbox,
    /// The account's XSTS token for Minecraft with its user hash and expiry.
    Xsts,
}

impl Token {
    /// Every token of an account, the Microsoft refresh token last: cleared in this order, no token is left behind without the one it was derived from.
    pub(crate) const ALL: [Self; 5] = [
        Self::App,
        Self::Minecraft,
        Self::Xsts,
        Self::Xbox,
        Self::Microsoft,
    ];

    /// The tokens derived from the Microsoft refresh token, in the order a start tries them.
    pub(crate) const DERIVED: [Self; 3] = [Self::Minecraft, Self::Xsts, Self::Xbox];

    fn entry(self) -> &'static str {
        match self {
            Self::Microsoft => "microsoft-refresh-token",
            Self::App => "app-refresh-token",
            Self::Minecraft => "minecraft-access-token",
            Self::Xbox => "xbox-user-token",
            Self::Xsts => "xsts-token",
        }
    }

    fn form(self) -> Form {
        match self {
            // Windows keeps a password as UTF-16, and a token an earlier launcher left there is read in the form it was written: the other form reads a broken token, and the good one is then removed.
            Self::Microsoft | Self::App => Form::Password,
            Self::Minecraft | Self::Xbox | Self::Xsts => Form::Bytes,
        }
    }
}

/// Where one token lives between runs.
pub trait TokenStore: Send + Sync + 'static {
    fn load(&self) -> Result<Option<String>, StoreError>;
    fn save(&self, token: &str) -> Result<(), StoreError>;
    fn clear(&self) -> Result<(), StoreError>;
}

/// Where the tokens of every signed-in account live between runs: one entry per token and account, keyed by the Minecraft UUID.
pub trait Vault: Send + Sync + 'static {
    /// The entry of this token of the account.
    fn store(&self, token: Token, uuid: &str) -> Arc<dyn TokenStore>;
    /// The single entry of a launcher from before several accounts, which kept `Token::Microsoft` and `Token::App` only. It is moved into the account's own entry at the first start.
    fn earlier(&self, token: Token) -> Arc<dyn TokenStore>;
}

/// Where this computer keeps the accounts' tokens. On Windows that is one file per token under `folder`, protected for this Windows user: Credential Manager refuses an entry over 2560 bytes, which a token can be. Elsewhere it is the OS keyring.
#[cfg(windows)]
pub fn system_vault(channel: Channel, folder: PathBuf) -> impl Vault {
    protected::ProtectedFiles::new(folder, dpapi::Dpapi, KeyringVault::new(channel))
}

/// Where this computer keeps the accounts' tokens: the OS keyring, so nothing is written under `folder`.
#[cfg(not(windows))]
pub fn system_vault(channel: Channel, _folder: PathBuf) -> impl Vault {
    KeyringVault::new(channel)
}

/// One entry of the OS keyring: Credential Manager on Windows, the Secret Service of the desktop (GNOME Keyring, KWallet) on Linux.
pub struct KeyringStore {
    service: String,
    account: String,
    form: Form,
}

#[derive(Clone, Copy)]
enum Form {
    Password,
    Bytes,
}

impl KeyringStore {
    /// The entry for the player's own CurseForge API key. The key belongs to the player, not to a build, so every channel reads the same entry.
    pub fn curseforge_key() -> Self {
        Self {
            service: SERVICE.to_string(),
            account: CURSEFORGE_KEY_ACCOUNT.to_string(),
            form: Form::Password,
        }
    }

    fn entry(&self) -> Result<keyring::Entry, StoreError> {
        keyring::Entry::new(&self.service, &self.account).map_err(into_store_error)
    }
}

struct KeyringVault {
    service: String,
}

impl KeyringVault {
    fn new(channel: Channel) -> Self {
        Self {
            service: service_name(channel),
        }
    }

    fn entry(&self, account: String, form: Form) -> Arc<dyn TokenStore> {
        Arc::new(KeyringStore {
            service: self.service.clone(),
            account,
            form,
        })
    }
}

impl Vault for KeyringVault {
    fn store(&self, token: Token, uuid: &str) -> Arc<dyn TokenStore> {
        self.entry(account_entry(token, uuid), token.form())
    }

    fn earlier(&self, token: Token) -> Arc<dyn TokenStore> {
        self.entry(token.entry().to_owned(), token.form())
    }
}

fn account_entry(token: Token, uuid: &str) -> String {
    format!("{}:{}", token.entry(), plain_uuid(uuid))
}

impl TokenStore for KeyringStore {
    fn load(&self) -> Result<Option<String>, StoreError> {
        let entry = self.entry()?;
        let loaded = match self.form {
            Form::Password => entry.get_password(),
            Form::Bytes => entry.get_secret().and_then(|bytes| {
                String::from_utf8(bytes)
                    .map_err(|error| keyring::Error::BadEncoding(error.into_bytes()))
            }),
        };
        match loaded {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(into_store_error(error)),
        }
    }

    fn save(&self, token: &str) -> Result<(), StoreError> {
        let entry = self.entry()?;
        match self.form {
            Form::Password => entry.set_password(token),
            Form::Bytes => entry.set_secret(token.as_bytes()),
        }
        .map_err(into_store_error)
    }

    fn clear(&self) -> Result<(), StoreError> {
        match self.entry()?.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(error) => Err(into_store_error(error)),
        }
    }
}

fn service_name(channel: Channel) -> String {
    match channel {
        Channel::Production => SERVICE.to_string(),
        Channel::Staging => format!("{SERVICE}.staging"),
        Channel::Dev => format!("{SERVICE}.dev"),
    }
}

#[cfg(not(target_os = "linux"))]
fn into_store_error(error: keyring::Error) -> StoreError {
    StoreError::Failed(Box::new(error))
}

#[cfg(target_os = "linux")]
fn into_store_error(error: keyring::Error) -> StoreError {
    match error {
        keyring::Error::NoStorageAccess(_) => StoreError::Locked(Box::new(error)),
        keyring::Error::PlatformFailure(_) if names_no_provider(&error) => {
            StoreError::NoProvider(Box::new(error))
        }
        error => StoreError::Failed(Box::new(error)),
    }
}

#[cfg(target_os = "linux")]
fn names_no_provider(error: &keyring::Error) -> bool {
    let text = error.to_string();
    NO_PROVIDER_SIGNS.iter().any(|sign| text.contains(sign))
}

#[cfg(target_os = "linux")]
const NO_PROVIDER_SIGNS: [&str; 3] = [
    "org.freedesktop.secrets",
    "ServiceUnknown",
    "NameHasNoOwner",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[cfg(target_os = "linux")]
    #[test]
    fn only_a_desktop_without_a_keyring_is_told_what_to_install() {
        let missing = keyring::Error::PlatformFailure(
            "The name org.freedesktop.secrets was not provided by any .service files".into(),
        );
        assert!(matches!(
            into_store_error(missing),
            StoreError::NoProvider(_)
        ));
        let other = keyring::Error::PlatformFailure("session negotiation failed".into());
        assert!(matches!(into_store_error(other), StoreError::Failed(_)));
        let locked = keyring::Error::NoStorageAccess("the collection is locked".into());
        assert!(matches!(into_store_error(locked), StoreError::Locked(_)));
        assert!(matches!(
            into_store_error(keyring::Error::NoEntry),
            StoreError::Failed(_)
        ));
    }

    #[test]
    fn channels_do_not_share_a_keyring_entry() {
        assert_eq!(
            service_name(Channel::Production),
            "com.createrington.launcher"
        );
        assert_eq!(
            service_name(Channel::Staging),
            "com.createrington.launcher.staging"
        );
        assert_eq!(service_name(Channel::Dev), "com.createrington.launcher.dev");
    }

    #[test]
    fn every_account_keeps_its_own_entries() {
        assert_eq!(
            account_entry(Token::Microsoft, "01234567-89AB-cdef-0123-456789abcdef"),
            "microsoft-refresh-token:0123456789abcdef0123456789abcdef"
        );
        assert_eq!(account_entry(Token::App, "ffff"), "app-refresh-token:ffff");
        assert_eq!(
            account_entry(Token::Minecraft, "ffff"),
            "minecraft-access-token:ffff"
        );
        assert_eq!(account_entry(Token::Xbox, "ffff"), "xbox-user-token:ffff");
        assert_eq!(account_entry(Token::Xsts, "ffff"), "xsts-token:ffff");
    }

    #[test]
    fn every_token_is_listed_once_and_the_microsoft_one_last() {
        let mut entries: Vec<&str> = Token::ALL.into_iter().map(Token::entry).collect();
        entries.sort_unstable();
        entries.dedup();

        assert_eq!(entries.len(), Token::ALL.len());
        assert_eq!(Token::ALL.last(), Some(&Token::Microsoft));
        assert!(Token::DERIVED
            .iter()
            .all(|token| Token::ALL.contains(token) && *token != Token::Microsoft));
    }
}
