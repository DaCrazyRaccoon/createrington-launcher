use std::{collections::HashMap, path::PathBuf};

use launcher_core::state::{self, Versioned};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    error::StoreError,
    minecraft::{Profile, SkinVariant},
    uuid::plain_uuid,
};

/// One Minecraft account signed in on this machine, as the window lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Account {
    pub uuid: String,
    pub name: String,
    pub skin_url: Option<String>,
    #[serde(default)]
    pub skin_variant: SkinVariant,
}

impl From<&Profile> for Account {
    fn from(profile: &Profile) -> Self {
        Self {
            uuid: plain_uuid(&profile.uuid),
            name: profile.name.clone(),
            skin_url: profile.skin_url.clone(),
            skin_variant: profile.skin_variant,
        }
    }
}

/// Every signed-in account in the order they were added, and the one the launcher plays as.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Accounts {
    #[serde(default)]
    pub active: Option<String>,
    #[serde(default)]
    pub accounts: Vec<Account>,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stored {
    #[serde(default = "launcher_core::format::first", skip_serializing)]
    format: u32,
    #[serde(default)]
    active: Option<String>,
    #[serde(default)]
    accounts: Vec<StoredAccount>,
    #[serde(flatten)]
    unknown: Map<String, Value>,
}

#[derive(Serialize, Deserialize)]
struct StoredAccount {
    #[serde(flatten)]
    account: Account,
    #[serde(flatten)]
    unknown: Map<String, Value>,
}

impl Versioned for Stored {
    const FORMAT: u32 = 1;

    fn written_in(&self) -> u32 {
        self.format
    }
}

impl Accounts {
    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.accounts.is_empty()
    }

    pub(crate) fn find(&self, uuid: &str) -> Option<&Account> {
        let uuid = plain_uuid(uuid);
        self.accounts.iter().find(|account| account.uuid == uuid)
    }

    pub(crate) fn hands_over(&self, uuid: &str) -> bool {
        self.is_active(uuid) && self.accounts.len() > 1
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

/// A JSON file in the launcher's data folder. It holds names and UUIDs only: the tokens stay in the vault. What a newer launcher wrote into it, about the list or about one account, stays in the file and never reaches the list this launcher works with.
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
        let stored: Stored =
            state::read_to_change(&self.path).map_err(|error| StoreError::File(Box::new(error)))?;
        let mut accounts = Accounts {
            active: stored.active,
            accounts: stored
                .accounts
                .into_iter()
                .map(|stored| stored.account)
                .collect(),
        };
        if accounts.active_account().is_none() {
            accounts.active = None;
        }
        Ok(accounts)
    }

    fn save(&self, accounts: &Accounts) -> Result<(), StoreError> {
        let before: Stored = state::read(&self.path).ok().flatten().unwrap_or_default();
        let mut kept: HashMap<String, Map<String, Value>> = before
            .accounts
            .into_iter()
            .map(|stored| (stored.account.uuid, stored.unknown))
            .collect();
        let stored = Stored {
            format: before.format,
            active: accounts.active.clone(),
            accounts: accounts
                .accounts
                .iter()
                .map(|account| StoredAccount {
                    unknown: kept.remove(&account.uuid).unwrap_or_default(),
                    account: account.clone(),
                })
                .collect(),
            unknown: before.unknown,
        };
        state::write_to_disk(&self.path, &stored).map_err(|error| StoreError::File(Box::new(error)))
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use launcher_testing::Scratch;

    use super::*;

    fn account(uuid: &str) -> Account {
        Account {
            uuid: uuid.into(),
            name: uuid.to_uppercase(),
            skin_url: None,
            skin_variant: SkinVariant::Classic,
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
        assert!(accounts.hands_over("A"));
        assert!(!accounts.hands_over("b"));
        assert!(!listing(&["a"], "a").hands_over("a"));
        assert!(!Accounts::default().hands_over("a"));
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
        let scratch = Scratch::new("kept");
        let path = scratch.join("data").join("accounts.json");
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
    }

    #[test]
    fn an_active_account_that_is_not_listed_is_not_trusted() {
        let scratch = Scratch::new("orphan");
        let path = scratch.join("data").join("accounts.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, br#"{"active":"x","accounts":[]}"#).unwrap();
        assert_eq!(AccountsFile::at(&path).load().unwrap().active, None);

        fs::write(&path, b"{\"accounts\":").unwrap();
        assert_eq!(AccountsFile::at(&path).load().unwrap(), Accounts::default());
    }

    #[test]
    fn a_list_that_holds_nothing_valid_is_kept_aside_before_a_new_one_is_written() {
        let scratch = Scratch::new("aside");
        let path = scratch.join("data").join("accounts.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"{\"accounts\":").unwrap();
        let file = AccountsFile::at(&path);

        assert_eq!(file.load().unwrap(), Accounts::default());
        file.save(&listing(&["a"], "a")).unwrap();

        let kept = scratch.join("data").join("accounts.json.broken");
        assert_eq!(fs::read(kept).unwrap(), b"{\"accounts\":");
        assert_eq!(file.load().unwrap().accounts, [account("a")]);
    }

    #[test]
    fn what_a_newer_launcher_wrote_about_the_list_and_an_account_is_written_back() {
        let scratch = Scratch::new("newer");
        let path = scratch.join("data").join("accounts.json");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(
            &path,
            br#"{"format":3,"active":"a","lastSwitch":1790000000,"accounts":[
                {"uuid":"a","name":"A","skinUrl":null,"cape":"migrator"},
                {"uuid":"b","name":"B","skinUrl":null}]}"#,
        )
        .unwrap();
        let file = AccountsFile::at(&path);

        let mut accounts = file.load().unwrap();
        assert_eq!(
            serde_json::to_value(&accounts).unwrap(),
            serde_json::json!({
                "active": "a",
                "accounts": [
                    {"uuid": "a", "name": "A", "skinUrl": null, "skinVariant": "classic"},
                    {"uuid": "b", "name": "B", "skinUrl": null, "skinVariant": "classic"},
                ],
            }),
            "the window gets what its types name and nothing else"
        );
        accounts.keep(Account {
            name: "Renamed".into(),
            ..account("a")
        });
        accounts.remove("b", None);
        file.save(&accounts).unwrap();

        let written: Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "format": 3,
                "active": "a",
                "lastSwitch": 1790000000,
                "accounts": [{"uuid": "a", "name": "Renamed", "skinUrl": null, "skinVariant": "classic", "cape": "migrator"}],
            })
        );
    }

    #[test]
    fn a_list_that_cannot_be_read_or_written_is_not_blamed_on_the_credential_store() {
        let scratch = Scratch::new("blocked");
        let path = scratch.join("data").join("accounts.json");
        fs::create_dir_all(&path).unwrap();
        let file = AccountsFile::at(&path);

        let unread = file.load().unwrap_err();
        let unwritten = file.save(&listing(&["a"], "a")).unwrap_err();

        for error in [unread, unwritten] {
            assert!(matches!(error, StoreError::File(_)));
            assert!(!error.to_string().contains("credential store"));
        }
    }
}
