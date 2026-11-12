use std::{path::PathBuf, sync::Arc};

use launcher_core::config::Channel;

use crate::{error::StoreError, membership::plain_uuid};

#[cfg(windows)]
mod dpapi;
#[cfg(any(windows, test))]
mod protected;

const SERVICE: &str = "com.createrington.launcher";
const MICROSOFT_ACCOUNT: &str = "microsoft-refresh-token";
const APP_ACCOUNT: &str = "app-refresh-token";
const MINECRAFT_ACCOUNT: &str = "minecraft-access-token";
const XBOX_ACCOUNT: &str = "xbox-user-token";
const XSTS_ACCOUNT: &str = "xsts-token";
const CURSEFORGE_KEY_ACCOUNT: &str = "curseforge-api-key";

/// Where one token lives between runs.
pub trait TokenStore: Send + Sync + 'static {
    fn load(&self) -> Result<Option<String>, StoreError>;
    fn save(&self, token: &str) -> Result<(), StoreError>;
    fn clear(&self) -> Result<(), StoreError>;
}

/// Where the tokens of every signed-in account live between runs: one entry per token and account, keyed by the Minecraft UUID.
pub trait Vault: Send + Sync + 'static {
    fn microsoft(&self, uuid: &str) -> Arc<dyn TokenStore>;
    fn app(&self, uuid: &str) -> Arc<dyn TokenStore>;
    /// The account's last Minecraft access token with its expiry, used until it runs out and for a start while Microsoft cannot be reached.
    fn minecraft(&self, uuid: &str) -> Arc<dyn TokenStore>;
    /// The account's Xbox Live user token with its expiry, so Microsoft is asked only once it runs out.
    fn xbox(&self, uuid: &str) -> Arc<dyn TokenStore>;
    /// The account's XSTS token for Minecraft with its user hash and expiry.
    fn xsts(&self, uuid: &str) -> Arc<dyn TokenStore>;
    /// The single Microsoft entry of a launcher from before several accounts, moved into the account's own entry at the first start.
    fn earlier_microsoft(&self) -> Arc<dyn TokenStore>;
    /// The single app entry of a launcher from before several accounts.
    fn earlier_app(&self) -> Arc<dyn TokenStore>;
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

    fn store(&self, account: String, form: Form) -> Arc<dyn TokenStore> {
        Arc::new(KeyringStore {
            service: self.service.clone(),
            account,
            form,
        })
    }
}

impl Vault for KeyringVault {
    fn microsoft(&self, uuid: &str) -> Arc<dyn TokenStore> {
        self.store(account_entry(MICROSOFT_ACCOUNT, uuid), Form::Password)
    }

    fn app(&self, uuid: &str) -> Arc<dyn TokenStore> {
        self.store(account_entry(APP_ACCOUNT, uuid), Form::Password)
    }

    fn minecraft(&self, uuid: &str) -> Arc<dyn TokenStore> {
        self.store(account_entry(MINECRAFT_ACCOUNT, uuid), Form::Bytes)
    }

    fn xbox(&self, uuid: &str) -> Arc<dyn TokenStore> {
        self.store(account_entry(XBOX_ACCOUNT, uuid), Form::Bytes)
    }

    fn xsts(&self, uuid: &str) -> Arc<dyn TokenStore> {
        self.store(account_entry(XSTS_ACCOUNT, uuid), Form::Bytes)
    }

    fn earlier_microsoft(&self) -> Arc<dyn TokenStore> {
        self.store(MICROSOFT_ACCOUNT.to_string(), Form::Password)
    }

    fn earlier_app(&self) -> Arc<dyn TokenStore> {
        self.store(APP_ACCOUNT.to_string(), Form::Password)
    }
}

fn account_entry(token: &str, uuid: &str) -> String {
    format!("{token}:{}", plain_uuid(uuid))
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
            account_entry(MICROSOFT_ACCOUNT, "01234567-89AB-cdef-0123-456789abcdef"),
            "microsoft-refresh-token:0123456789abcdef0123456789abcdef"
        );
        assert_eq!(account_entry(APP_ACCOUNT, "ffff"), "app-refresh-token:ffff");
        assert_eq!(
            account_entry(MINECRAFT_ACCOUNT, "ffff"),
            "minecraft-access-token:ffff"
        );
        assert_eq!(account_entry(XBOX_ACCOUNT, "ffff"), "xbox-user-token:ffff");
        assert_eq!(account_entry(XSTS_ACCOUNT, "ffff"), "xsts-token:ffff");
    }
}
