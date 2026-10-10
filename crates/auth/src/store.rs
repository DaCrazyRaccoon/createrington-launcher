use launcher_core::config::Channel;

use crate::error::StoreError;

const SERVICE: &str = "com.createrington.launcher";
const MICROSOFT_ACCOUNT: &str = "microsoft-refresh-token";
const APP_ACCOUNT: &str = "app-refresh-token";
const CURSEFORGE_KEY_ACCOUNT: &str = "curseforge-api-key";

/// Where one refresh token lives between runs.
pub trait TokenStore: Send + Sync + 'static {
    fn load(&self) -> Result<Option<String>, StoreError>;
    fn save(&self, token: &str) -> Result<(), StoreError>;
    fn clear(&self) -> Result<(), StoreError>;
}

/// The OS keyring: Credential Manager on Windows, the Secret Service of the desktop (GNOME Keyring, KWallet) on Linux.
pub struct KeyringStore {
    service: String,
    account: &'static str,
}

impl KeyringStore {
    /// The entry for the Microsoft refresh token. Each channel keeps its own, so a tester build never signs a player build out.
    pub fn microsoft(channel: Channel) -> Self {
        Self {
            service: service_name(channel),
            account: MICROSOFT_ACCOUNT,
        }
    }

    /// The entry for the refresh token of the main app's launcher session.
    pub fn app(channel: Channel) -> Self {
        Self {
            service: service_name(channel),
            account: APP_ACCOUNT,
        }
    }

    /// The entry for the player's own CurseForge API key. The key belongs to the player, not to a build, so every channel reads the same entry.
    pub fn curseforge_key() -> Self {
        Self {
            service: SERVICE.to_string(),
            account: CURSEFORGE_KEY_ACCOUNT,
        }
    }

    fn entry(&self) -> Result<keyring::Entry, StoreError> {
        keyring::Entry::new(&self.service, self.account).map_err(into_store_error)
    }
}

impl TokenStore for KeyringStore {
    fn load(&self) -> Result<Option<String>, StoreError> {
        match self.entry()?.get_password() {
            Ok(token) => Ok(Some(token)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(error) => Err(into_store_error(error)),
        }
    }

    fn save(&self, token: &str) -> Result<(), StoreError> {
        self.entry()?.set_password(token).map_err(into_store_error)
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
}
