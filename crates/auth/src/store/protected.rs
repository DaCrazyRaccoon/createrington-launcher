use std::{
    fs, io,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
};

use super::{
    account_entry, TokenStore, Vault, APP_ACCOUNT, MICROSOFT_ACCOUNT, MINECRAFT_ACCOUNT,
    XBOX_ACCOUNT, XSTS_ACCOUNT,
};
use launcher_core::files::write_whole;

use crate::error::StoreError;

pub(crate) trait Protection: Send + Sync + 'static {
    fn protect(&self, plain: &[u8]) -> io::Result<Vec<u8>>;
    fn unprotect(&self, protected: &[u8]) -> io::Result<Vec<u8>>;
}

pub(crate) struct ProtectedFiles<P> {
    folder: PathBuf,
    protection: Arc<P>,
    earlier: Box<dyn Vault>,
    writing: Arc<Mutex<()>>,
}

impl<P: Protection> ProtectedFiles<P> {
    pub(crate) fn new(folder: PathBuf, protection: P, earlier: impl Vault) -> Self {
        Self {
            folder,
            protection: Arc::new(protection),
            earlier: Box::new(earlier),
            writing: Arc::default(),
        }
    }

    fn store(&self, entry: &str, earlier: Arc<dyn TokenStore>) -> Arc<dyn TokenStore> {
        Arc::new(ProtectedFile {
            path: self.folder.join(file_name(entry)),
            protection: Arc::clone(&self.protection),
            earlier,
            writing: Arc::clone(&self.writing),
        })
    }
}

impl<P: Protection> Vault for ProtectedFiles<P> {
    fn microsoft(&self, uuid: &str) -> Arc<dyn TokenStore> {
        self.store(
            &account_entry(MICROSOFT_ACCOUNT, uuid),
            self.earlier.microsoft(uuid),
        )
    }

    fn app(&self, uuid: &str) -> Arc<dyn TokenStore> {
        self.store(&account_entry(APP_ACCOUNT, uuid), self.earlier.app(uuid))
    }

    fn minecraft(&self, uuid: &str) -> Arc<dyn TokenStore> {
        self.store(
            &account_entry(MINECRAFT_ACCOUNT, uuid),
            self.earlier.minecraft(uuid),
        )
    }

    fn xbox(&self, uuid: &str) -> Arc<dyn TokenStore> {
        self.store(&account_entry(XBOX_ACCOUNT, uuid), self.earlier.xbox(uuid))
    }

    fn xsts(&self, uuid: &str) -> Arc<dyn TokenStore> {
        self.store(&account_entry(XSTS_ACCOUNT, uuid), self.earlier.xsts(uuid))
    }

    fn earlier_microsoft(&self) -> Arc<dyn TokenStore> {
        self.store(MICROSOFT_ACCOUNT, self.earlier.earlier_microsoft())
    }

    fn earlier_app(&self) -> Arc<dyn TokenStore> {
        self.store(APP_ACCOUNT, self.earlier.earlier_app())
    }
}

fn file_name(entry: &str) -> String {
    let name: String = entry
        .chars()
        .map(|character| {
            if character.is_ascii_alphanumeric() || character == '-' {
                character
            } else {
                '.'
            }
        })
        .collect();
    format!("{name}.bin")
}

struct ProtectedFile<P> {
    path: PathBuf,
    protection: Arc<P>,
    earlier: Arc<dyn TokenStore>,
    writing: Arc<Mutex<()>>,
}

impl<P: Protection> ProtectedFile<P> {
    fn write(&self, token: &str) -> Result<(), StoreError> {
        let protected = self.protection.protect(token.as_bytes()).map_err(failed)?;
        write_whole(&self.path, &protected).map_err(failed)
    }

    fn take_earlier(&self) -> Option<String> {
        let token = match self.earlier.load() {
            Ok(token) => token?,
            Err(error) => {
                log::warn!(
                    "the keyring could not be asked for a token an earlier launcher kept: {}",
                    cause_of(&error)
                );
                return None;
            }
        };
        match self.write(&token) {
            Ok(()) => {
                self.drop_earlier();
                log::info!("a sign-in token moved out of the keyring into its own file");
            }
            Err(error) => log::warn!(
                "a sign-in token could not move out of the keyring: {}",
                cause_of(&error)
            ),
        }
        Some(token)
    }

    fn drop_earlier(&self) {
        if let Err(error) = self.earlier.clear() {
            log::warn!(
                "a token an earlier launcher kept could not be removed from the keyring: {}",
                cause_of(&error)
            );
        }
    }
}

impl<P: Protection> TokenStore for ProtectedFile<P> {
    fn load(&self) -> Result<Option<String>, StoreError> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let protected = match fs::read(&self.path) {
            Ok(protected) => protected,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(self.take_earlier()),
            Err(error) => return Err(failed(error)),
        };
        let token = self.protection.unprotect(&protected).and_then(|plain| {
            String::from_utf8(plain)
                .map_err(|error| io::Error::new(io::ErrorKind::InvalidData, error.utf8_error()))
        });
        match token {
            Ok(token) => Ok(Some(token)),
            Err(error) => {
                log::warn!(
                    "a kept sign-in token cannot be read by this user of this computer, so it counts as missing: {error}"
                );
                Ok(None)
            }
        }
    }

    fn save(&self, token: &str) -> Result<(), StoreError> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        self.write(token)?;
        self.drop_earlier();
        Ok(())
    }

    fn clear(&self) -> Result<(), StoreError> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        match fs::remove_file(&self.path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(failed(error)),
        }
        self.earlier.clear()
    }
}

fn failed(error: io::Error) -> StoreError {
    StoreError::File(Box::new(error))
}

fn cause_of(error: &StoreError) -> String {
    std::error::Error::source(error).map_or_else(|| error.to_string(), ToString::to_string)
}

#[cfg(test)]
mod tests {
    use std::{
        path::Path,
        sync::atomic::{AtomicBool, Ordering},
    };

    use launcher_testing::Scratch;

    use super::*;

    const UUID: &str = "0123456789abcdef0123456789abcdef";
    const MARK: &[u8] = b"protected:";

    #[derive(Default)]
    struct Reversing {
        refusing: AtomicBool,
    }

    impl Protection for Reversing {
        fn protect(&self, plain: &[u8]) -> io::Result<Vec<u8>> {
            if self.refusing.load(Ordering::SeqCst) {
                return Err(io::Error::other("the protection is not available"));
            }
            let mut protected = MARK.to_vec();
            protected.extend(plain.iter().rev());
            Ok(protected)
        }

        fn unprotect(&self, protected: &[u8]) -> io::Result<Vec<u8>> {
            let reversed = protected
                .strip_prefix(MARK)
                .ok_or_else(|| io::Error::from(io::ErrorKind::InvalidData))?;
            Ok(reversed.iter().rev().copied().collect())
        }
    }

    #[derive(Default)]
    struct Keyring {
        token: Mutex<Option<String>>,
        silent: AtomicBool,
    }

    impl Keyring {
        fn holding(token: &str) -> Arc<Self> {
            let keyring = Self::default();
            *keyring.token.lock().unwrap() = Some(token.to_owned());
            Arc::new(keyring)
        }

        fn token(&self) -> Option<String> {
            self.token.lock().unwrap().clone()
        }

        fn answer(&self) -> Result<(), StoreError> {
            if self.silent.load(Ordering::SeqCst) {
                return Err(StoreError::Failed("the keyring does not answer".into()));
            }
            Ok(())
        }
    }

    impl TokenStore for Keyring {
        fn load(&self) -> Result<Option<String>, StoreError> {
            self.answer()?;
            Ok(self.token())
        }

        fn save(&self, token: &str) -> Result<(), StoreError> {
            self.answer()?;
            *self.token.lock().unwrap() = Some(token.to_owned());
            Ok(())
        }

        fn clear(&self) -> Result<(), StoreError> {
            self.answer()?;
            *self.token.lock().unwrap() = None;
            Ok(())
        }
    }

    struct EmptyKeyring;

    impl Vault for EmptyKeyring {
        fn microsoft(&self, _uuid: &str) -> Arc<dyn TokenStore> {
            Arc::<Keyring>::default()
        }

        fn app(&self, _uuid: &str) -> Arc<dyn TokenStore> {
            Arc::<Keyring>::default()
        }

        fn minecraft(&self, _uuid: &str) -> Arc<dyn TokenStore> {
            Arc::<Keyring>::default()
        }

        fn xbox(&self, _uuid: &str) -> Arc<dyn TokenStore> {
            Arc::<Keyring>::default()
        }

        fn xsts(&self, _uuid: &str) -> Arc<dyn TokenStore> {
            Arc::<Keyring>::default()
        }

        fn earlier_microsoft(&self) -> Arc<dyn TokenStore> {
            Arc::<Keyring>::default()
        }

        fn earlier_app(&self) -> Arc<dyn TokenStore> {
            Arc::<Keyring>::default()
        }
    }

    fn files(folder: PathBuf) -> ProtectedFiles<Reversing> {
        ProtectedFiles::new(folder, Reversing::default(), EmptyKeyring)
    }

    fn files_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .map(|entries| {
                entries
                    .filter_map(|entry| entry.ok()?.file_name().into_string().ok())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    #[test]
    fn a_token_longer_than_a_keyring_entry_can_be_is_kept() {
        let scratch = Scratch::new("long");
        let folder = scratch.join("data").join("tokens");
        let store = files(folder.clone()).microsoft(UUID);
        let token = "M.C540_BAY.0.U.-".repeat(400);
        assert!(token.len() > 2560);

        store.save(&token).unwrap();

        assert_eq!(store.load().unwrap(), Some(token.clone()));
        assert_eq!(
            files(folder).microsoft(UUID).load().unwrap(),
            Some(token),
            "a launcher started later reads it too"
        );
    }

    #[test]
    fn a_token_left_in_the_keyring_moves_into_its_file() {
        let scratch = Scratch::new("moves");
        let folder = scratch.join("data").join("tokens");
        let keyring = Keyring::holding("earlier");
        let vault = files(folder.clone());
        let store = vault.store("xsts-token:ffff", keyring.clone());

        assert_eq!(store.load().unwrap().as_deref(), Some("earlier"));

        assert_eq!(keyring.token(), None);
        assert_eq!(files_in(&folder), ["xsts-token.ffff.bin"]);
        assert_eq!(store.load().unwrap().as_deref(), Some("earlier"));
    }

    #[test]
    fn a_token_that_cannot_move_stays_in_the_keyring() {
        let scratch = Scratch::new("stays");
        let folder = scratch.join("data").join("tokens");
        let keyring = Keyring::holding("earlier");
        let vault = files(folder.clone());
        vault.protection.refusing.store(true, Ordering::SeqCst);
        let store = vault.store("xsts-token:ffff", keyring.clone());

        assert_eq!(store.load().unwrap().as_deref(), Some("earlier"));

        assert_eq!(keyring.token().as_deref(), Some("earlier"));
        assert!(files_in(&folder).is_empty());
        assert!(matches!(store.save("next"), Err(StoreError::File(_))));
    }

    #[test]
    fn a_folder_that_cannot_be_written_is_not_blamed_on_the_credential_store() {
        let scratch = Scratch::new("blocked");
        let folder = scratch.join("data").join("tokens");
        fs::create_dir_all(folder.parent().unwrap()).unwrap();
        fs::write(&folder, b"a file where the folder should be").unwrap();
        let store = files(folder).microsoft(UUID);

        let error = store.save("token").unwrap_err();

        assert!(matches!(error, StoreError::File(_)));
        assert_eq!(
            error.to_string(),
            "Could not read or save your sign-in on this computer."
        );
    }

    #[test]
    fn a_saved_token_replaces_what_the_keyring_still_holds() {
        let scratch = Scratch::new("replaces");
        let folder = scratch.join("data").join("tokens");
        let keyring = Keyring::holding("earlier");
        let store = files(folder).store("xsts-token:ffff", keyring.clone());

        store.save("rotated").unwrap();

        assert_eq!(keyring.token(), None);
        assert_eq!(store.load().unwrap().as_deref(), Some("rotated"));
    }

    #[test]
    fn a_cleared_token_is_gone_from_its_file_and_from_the_keyring() {
        let scratch = Scratch::new("cleared");
        let folder = scratch.join("data").join("tokens");
        let keyring = Keyring::holding("earlier");
        let store = files(folder.clone()).store("xsts-token:ffff", keyring.clone());
        store.save("rotated").unwrap();
        keyring
            .save("written by an earlier launcher since")
            .unwrap();

        store.clear().unwrap();

        assert!(files_in(&folder).is_empty());
        assert_eq!(keyring.token(), None);
        assert_eq!(store.load().unwrap(), None);
        store.clear().unwrap();
    }

    #[test]
    fn a_token_the_keyring_refuses_to_drop_is_not_reported_as_cleared() {
        let scratch = Scratch::new("refuses");
        let folder = scratch.join("data").join("tokens");
        let keyring = Keyring::holding("earlier");
        let store = files(folder).store("xsts-token:ffff", keyring.clone());
        keyring.silent.store(true, Ordering::SeqCst);

        assert!(matches!(store.clear(), Err(StoreError::Failed(_))));
    }

    #[test]
    fn a_file_this_user_cannot_read_counts_as_no_token() {
        let scratch = Scratch::new("unreadable");
        let folder = scratch.join("data").join("tokens");
        let keyring = Keyring::holding("earlier");
        let store = files(folder.clone()).store("xsts-token:ffff", keyring.clone());
        fs::create_dir_all(&folder).unwrap();
        fs::write(
            folder.join("xsts-token.ffff.bin"),
            b"copied from another computer",
        )
        .unwrap();

        assert_eq!(store.load().unwrap(), None);
        assert_eq!(
            keyring.token().as_deref(),
            Some("earlier"),
            "the file is there, so the keyring is not asked"
        );

        store.save("signed in again").unwrap();
        assert_eq!(store.load().unwrap().as_deref(), Some("signed in again"));
    }

    #[test]
    fn a_keyring_that_does_not_answer_holds_nothing_to_move() {
        let scratch = Scratch::new("silent");
        let folder = scratch.join("data").join("tokens");
        let keyring = Keyring::holding("earlier");
        keyring.silent.store(true, Ordering::SeqCst);
        let store = files(folder).store("xsts-token:ffff", keyring);

        assert_eq!(store.load().unwrap(), None);

        store.save("signed in").unwrap();
        assert_eq!(store.load().unwrap().as_deref(), Some("signed in"));
    }

    #[test]
    fn every_token_of_every_account_has_its_own_file() {
        let scratch = Scratch::new("own-file");
        let folder = scratch.join("data").join("tokens");
        let vault = files(folder.clone());
        let other = "ffffffffffffffffffffffffffffffff";
        let stores = [
            vault.microsoft(UUID),
            vault.microsoft(other),
            vault.app(UUID),
            vault.minecraft(UUID),
            vault.xbox(UUID),
            vault.xsts(UUID),
            vault.earlier_microsoft(),
            vault.earlier_app(),
        ];
        for (number, store) in stores.iter().enumerate() {
            store.save(&format!("token {number}")).unwrap();
        }

        for (number, store) in stores.iter().enumerate() {
            assert_eq!(store.load().unwrap(), Some(format!("token {number}")));
        }
        assert_eq!(
            files_in(&folder),
            [
                "app-refresh-token.0123456789abcdef0123456789abcdef.bin",
                "app-refresh-token.bin",
                "microsoft-refresh-token.0123456789abcdef0123456789abcdef.bin",
                "microsoft-refresh-token.bin",
                "microsoft-refresh-token.ffffffffffffffffffffffffffffffff.bin",
                "minecraft-access-token.0123456789abcdef0123456789abcdef.bin",
                "xbox-user-token.0123456789abcdef0123456789abcdef.bin",
                "xsts-token.0123456789abcdef0123456789abcdef.bin",
            ]
        );
    }

    #[test]
    fn a_dashed_uuid_names_the_same_file() {
        let scratch = Scratch::new("dashed");
        let folder = scratch.join("data").join("tokens");
        let vault = files(folder);
        vault
            .microsoft("01234567-89AB-cdef-0123-456789abcdef")
            .save("token")
            .unwrap();

        assert_eq!(
            vault.microsoft(UUID).load().unwrap().as_deref(),
            Some("token")
        );
    }

    #[test]
    fn no_entry_names_a_file_outside_the_folder() {
        let name = file_name("xsts-token:..\\../accounts");
        assert_eq!(name, "xsts-token.......accounts.bin");
        assert!(Path::new(&name)
            .parent()
            .is_some_and(|parent| parent == Path::new("")));
    }
}
