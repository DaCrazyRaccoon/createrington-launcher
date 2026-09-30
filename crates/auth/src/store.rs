use launcher_core::config::Channel;

use crate::error::StoreError;

const SERVICE: &str = "com.createrington.launcher";
const ACCOUNT: &str = "microsoft-refresh-token";

/// Where the Microsoft refresh token lives between runs.
pub trait TokenStore: Send + Sync + 'static {
    fn load(&self) -> Result<Option<String>, StoreError>;
    fn save(&self, token: &str) -> Result<(), StoreError>;
    fn clear(&self) -> Result<(), StoreError>;
}

/// The OS keyring: Credential Manager on Windows, the kernel keyring (emptied on logout) on Linux.
pub struct KeyringStore {
    service: String,
}

impl KeyringStore {
    /// Each channel keeps its own entry, so a tester build never signs a player build out.
    pub fn new(channel: Channel) -> Self {
        Self {
            service: service_name(channel),
        }
    }

    fn entry(&self) -> Result<keyring::Entry, StoreError> {
        keyring::Entry::new(&self.service, ACCOUNT).map_err(into_store_error)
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

fn into_store_error(error: keyring::Error) -> StoreError {
    StoreError(Box::new(error))
}

#[cfg(test)]
mod tests {
    use super::*;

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
