use std::{fs, io, path::PathBuf};

use serde::{Deserialize, Serialize};

use crate::{
    error::StoreError,
    membership::{plain_uuid, write_whole},
    minecraft::Profile,
};

const FORMAT: u32 = 1;

/// One Minecraft account signed in on this machine, as the window lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub uuid: String,
    pub name: String,
    pub skin_url: Option<String>,
}

impl From<&Profile> for Account {
    fn from(profile: &Profile) -> Self {
        Self {
            uuid: plain_uuid(&profile.uuid),
            name: profile.name.clone(),
            skin_url: profile.skin_url.clone(),
        }
    }
}

/// Every signed-in account in the order they were added, and the one the launcher plays as.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Accounts {
    #[serde(default = "launcher_core::format::first")]
    #[cfg_attr(feature = "bindings", ts(skip))]
    format: u32,
    #[serde(default)]
    pub active: Option<String>,
    #[serde(default)]
    pub accounts: Vec<Account>,
}

impl Accounts {
    pub fn is_empty(&self) -> bool {
        self.accounts.is_empty()
    }

    pub fn find(&self, uuid: &str) -> Option<&Account> {
        let uuid = plain_uuid(uuid);
        self.accounts.iter().find(|account| account.uuid == uuid)
    }

    /// Whether signing out of the account, the active one when `None`, makes another account the active one.
    pub fn hands_over(&self, uuid: Option<&str>) -> bool {
        let active = match uuid {
            Some(uuid) => self.is_active(uuid),
            None => self.active.is_some(),
        };
        active && self.accounts.len() > 1
    }

    pub(crate) fn active_account(&self) -> Option<&Account> {
        self.find(self.active.as_deref()?)
    }

    pub(crate) fn is_active(&self, uuid: &str) -> bool {
        self.active.as_deref() == Some(plain_uuid(uuid).as_str())
    }

    pub(crate) fn keep(&mut self, account: Account) {
        match self
            .accounts
            .iter_mut()
            .find(|listed| listed.uuid == account.uuid)
        {
            Some(listed) => *listed = account,
            None => self.accounts.push(account),
        }
    }

    pub(crate) fn activate(&mut self, uuid: &str) {
        self.active = Some(plain_uuid(uuid));
    }

    pub(crate) fn remove(&mut self, uuid: &str, preferred: Option<&str>) -> Option<&Account> {
        let uuid = plain_uuid(uuid);
        let Some(index) = self
            .accounts
            .iter()
            .position(|account| account.uuid == uuid)
        else {
            return self.active_account();
        };
        self.accounts.remove(index);
        if self.active.as_deref() != Some(uuid.as_str()) {
            return self.active_account();
        }
        let preferred = preferred
            .map(plain_uuid)
            .and_then(|preferred| {
                self.accounts
                    .iter()
                    .position(|account| account.uuid == preferred)
            })
            .or_else(|| (!self.accounts.is_empty()).then(|| index.min(self.accounts.len() - 1)));
        self.active = preferred.map(|index| self.accounts[index].uuid.clone());
        preferred.map(|index| &self.accounts[index])
    }
}

/// Where the list of accounts lives between runs.
pub trait AccountStore: Send + Sync + 'static {
    fn load(&self) -> Result<Accounts, StoreError>;
    fn save(&self, accounts: &Accounts) -> Result<(), StoreError>;
}

/// A JSON file in the launcher's data folder. It holds names and UUIDs only: the tokens stay in the vault.
pub struct AccountsFile {
    path: PathBuf,
}

impl AccountsFile {
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }
}

impl AccountStore for AccountsFile {
    fn load(&self) -> Result<Accounts, StoreError> {
        let json = match fs::read(&self.path) {
            Ok(json) => json,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Accounts::default()),
            Err(error) => return Err(StoreError::File(Box::new(error))),
        };
        match serde_json::from_slice::<Accounts>(&json) {
            Ok(mut accounts) => {
                if accounts.active_account().is_none() {
                    accounts.active = None;
                }
                Ok(accounts)
            }
            Err(error) => {
                log::warn!(
                    "{} is not valid, starting over: {error}",
                    self.path.display()
                );
                Ok(Accounts::default())
            }
        }
    }

    fn save(&self, accounts: &Accounts) -> Result<(), StoreError> {
        let accounts = Accounts {
            format: accounts.format.max(FORMAT),
            ..accounts.clone()
        };
        write_whole(&self.path, &accounts).map_err(|error| StoreError::File(Box::new(error)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(uuid: &str) -> Account {
        Account {
            uuid: uuid.into(),
            name: uuid.to_uppercase(),
            skin_url: None,
        }
    }

    fn listing(uuids: &[&str], active: &str) -> Accounts {
        let mut accounts = Accounts::default();
        for uuid in uuids {
            accounts.keep(account(uuid));
        }
        accounts.activate(active);
        accounts
    }

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("launcher-accounts-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("data").join("accounts.json")
    }

    #[test]
    fn removing_the_active_account_hands_over_to_the_next_one() {
        let mut accounts = listing(&["a", "b", "c"], "b");
        assert_eq!(
            accounts.remove("b", None).map(|a| a.uuid.as_str()),
            Some("c")
        );
        assert_eq!(accounts.active.as_deref(), Some("c"));

        assert_eq!(
            accounts.remove("c", None).map(|a| a.uuid.as_str()),
            Some("a")
        );
        assert_eq!(accounts.remove("a", None), None);
        assert_eq!(accounts.active, None);
        assert!(accounts.is_empty());
    }

    #[test]
    fn removing_the_active_account_goes_back_to_the_preferred_one() {
        let mut accounts = listing(&["a", "b", "c"], "c");
        assert_eq!(
            accounts.remove("c", Some("a")).map(|a| a.uuid.as_str()),
            Some("a")
        );
        let mut accounts = listing(&["a", "b", "c"], "c");
        assert_eq!(
            accounts.remove("c", Some("gone")).map(|a| a.uuid.as_str()),
            Some("b")
        );
    }

    #[test]
    fn removing_another_account_keeps_the_active_one() {
        let mut accounts = listing(&["a", "b"], "a");
        assert_eq!(
            accounts.remove("b", None).map(|a| a.uuid.as_str()),
            Some("a")
        );
        assert_eq!(
            accounts.remove("unknown", None).map(|a| a.uuid.as_str()),
            Some("a")
        );
        assert_eq!(accounts.accounts, [account("a")]);
    }

    #[test]
    fn only_signing_out_of_the_active_account_with_others_left_hands_over() {
        let accounts = listing(&["a", "b"], "a");
        assert!(accounts.hands_over(None));
        assert!(accounts.hands_over(Some("A")));
        assert!(!accounts.hands_over(Some("b")));
        assert!(!listing(&["a"], "a").hands_over(None));
        assert!(!Accounts::default().hands_over(None));
    }

    #[test]
    fn an_account_signed_in_again_is_brought_up_to_date_in_its_place() {
        let mut accounts = listing(&["a", "b"], "a");
        accounts.keep(Account {
            name: "Renamed".into(),
            ..account("a")
        });
        assert_eq!(accounts.accounts.len(), 2);
        assert_eq!(accounts.accounts[0].name, "Renamed");
        assert!(accounts.is_active("A"));
    }

    #[test]
    fn the_list_is_written_and_read_again() {
        let path = scratch("kept");
        let file = AccountsFile::at(&path);
        assert_eq!(file.load().unwrap(), Accounts::default());

        let accounts = listing(&["a", "b"], "b");
        file.save(&accounts).unwrap();

        let read = file.load().unwrap();
        assert_eq!(read.active.as_deref(), Some("b"));
        assert_eq!(read.accounts, accounts.accounts);
        let written = fs::read_to_string(&path).unwrap();
        assert!(written.contains("\"format\": 1"));
        assert!(written.contains("\"skinUrl\": null"));
        let _ = fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn an_active_account_that_is_not_listed_is_not_trusted() {
        let path = scratch("orphan");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, br#"{"active":"x","accounts":[]}"#).unwrap();
        assert_eq!(AccountsFile::at(&path).load().unwrap().active, None);

        fs::write(&path, b"{\"accounts\":").unwrap();
        assert_eq!(AccountsFile::at(&path).load().unwrap(), Accounts::default());
        let _ = fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn a_list_that_cannot_be_read_or_written_is_not_blamed_on_the_credential_store() {
        let path = scratch("blocked");
        fs::create_dir_all(&path).unwrap();
        let file = AccountsFile::at(&path);

        let unread = file.load().unwrap_err();
        let unwritten = file.save(&listing(&["a"], "a")).unwrap_err();

        for error in [unread, unwritten] {
            assert!(matches!(error, StoreError::File(_)));
            assert!(!error.to_string().contains("credential store"));
        }
        let _ = fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }
}
