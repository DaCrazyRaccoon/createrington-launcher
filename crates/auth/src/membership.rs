use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use serde::{Deserialize, Serialize};

use crate::error::StoreError;

const FORMAT: u32 = 1;

/// Whether the signed-in player is a member of Createrington, as the app last said.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum Membership {
    Member,
    NotAMember,
    Banned,
    /// The app could not be asked, and it never answered for this account before.
    Unknown,
}

impl Membership {
    pub fn is_member(self) -> bool {
        self == Self::Member
    }

    /// The app answered: the verdict is worth remembering.
    pub fn is_definite(self) -> bool {
        self != Self::Unknown
    }
}

/// Where the app's last verdict on each account lives between runs, so a start with the app unreachable begins from it.
pub trait MembershipStore: Send + Sync + 'static {
    fn remembered(&self, uuid: &str) -> Result<Option<Membership>, StoreError>;
    fn remember(&self, uuid: &str, membership: Membership) -> Result<(), StoreError>;
}

/// A JSON file with one entry per Minecraft account, in the launcher's data folder. One writer at a time: a verdict is read, changed and written back under the lock, so two answers arriving together cannot lose each other.
pub struct MembershipFile {
    path: PathBuf,
    writing: Mutex<()>,
}

#[derive(Default, Serialize, Deserialize)]
struct Remembered {
    #[serde(default = "launcher_core::format::first")]
    format: u32,
    #[serde(default)]
    players: BTreeMap<String, Membership>,
}

impl MembershipFile {
    pub fn at(path: impl Into<PathBuf>) -> Self {
        Self {
            path: path.into(),
            writing: Mutex::new(()),
        }
    }

    fn read(&self) -> Result<Remembered, StoreError> {
        let json = match fs::read(&self.path) {
            Ok(json) => json,
            Err(error) if error.kind() == io::ErrorKind::NotFound => {
                return Ok(Remembered::default())
            }
            Err(error) => return Err(StoreError::Failed(Box::new(error))),
        };
        match serde_json::from_slice(&json) {
            Ok(remembered) => Ok(remembered),
            Err(error) => {
                log::warn!(
                    "{} is not valid, starting over: {error}",
                    self.path.display()
                );
                Ok(Remembered::default())
            }
        }
    }

    fn write(&self, remembered: &Remembered) -> Result<(), StoreError> {
        write_whole(&self.path, remembered).map_err(|error| StoreError::Failed(Box::new(error)))
    }
}

pub(crate) fn write_whole(path: &Path, value: &impl Serialize) -> io::Result<()> {
    write_bytes_whole(path, &serde_json::to_vec_pretty(value)?)
}

pub(crate) fn write_bytes_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let mut part = path.as_os_str().to_owned();
    part.push(format!(".{}.part", std::process::id()));
    let part = PathBuf::from(part);
    fs::write(&part, bytes)?;
    if let Err(error) = fs::rename(&part, path) {
        let _ = fs::remove_file(&part);
        return Err(error);
    }
    Ok(())
}

impl MembershipStore for MembershipFile {
    fn remembered(&self, uuid: &str) -> Result<Option<Membership>, StoreError> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        Ok(self.read()?.players.get(&plain_uuid(uuid)).copied())
    }

    fn remember(&self, uuid: &str, membership: Membership) -> Result<(), StoreError> {
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut remembered = self.read()?;
        remembered.format = remembered.format.max(FORMAT);
        if remembered.players.insert(plain_uuid(uuid), membership) == Some(membership) {
            return Ok(());
        }
        self.write(&remembered)
    }
}

pub(crate) fn plain_uuid(uuid: &str) -> String {
    uuid.chars()
        .filter(|character| *character != '-')
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("launcher-membership-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir.join("data").join("membership.json")
    }

    #[test]
    fn verdicts_are_kept_per_account_and_read_again() {
        let path = scratch("kept");
        let file = MembershipFile::at(&path);

        assert_eq!(file.remembered("abc").unwrap(), None);
        file.remember("01234567-89AB-cdef-0123-456789abcdef", Membership::Member)
            .unwrap();
        file.remember("ffff", Membership::NotAMember).unwrap();

        assert_eq!(
            file.remembered("0123456789abcdef0123456789abcdef").unwrap(),
            Some(Membership::Member)
        );
        assert_eq!(
            file.remembered("FFFF").unwrap(),
            Some(Membership::NotAMember)
        );
        assert_eq!(file.remembered("other").unwrap(), None);
        let written = fs::read_to_string(&path).unwrap();
        assert!(written.contains("\"format\": 1"));
        assert!(written.contains("\"not-a-member\""));
        let _ = fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn a_file_that_cannot_be_read_starts_over() {
        let path = scratch("broken");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, b"{\"players\":").unwrap();
        let file = MembershipFile::at(&path);

        assert_eq!(file.remembered("abc").unwrap(), None);
        file.remember("abc", Membership::Banned).unwrap();
        assert_eq!(file.remembered("abc").unwrap(), Some(Membership::Banned));
        let _ = fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn verdicts_remembered_at_the_same_time_are_all_kept() {
        let path = scratch("together");
        let file = std::sync::Arc::new(MembershipFile::at(&path));
        let verdicts = [
            Membership::Member,
            Membership::NotAMember,
            Membership::Banned,
            Membership::Member,
        ];

        let writers: Vec<_> = (0..16)
            .map(|index| {
                let file = std::sync::Arc::clone(&file);
                std::thread::spawn(move || {
                    file.remember(&format!("player-{index}"), verdicts[index % 4])
                        .unwrap()
                })
            })
            .collect();
        for writer in writers {
            writer.join().unwrap();
        }

        for index in 0..16 {
            assert_eq!(
                file.remembered(&format!("player-{index}")).unwrap(),
                Some(verdicts[index % 4]),
                "player-{index}"
            );
        }
        let _ = fs::remove_dir_all(path.parent().unwrap().parent().unwrap());
    }

    #[test]
    fn the_verdict_reaches_the_ui_in_kebab_case() {
        assert_eq!(
            serde_json::to_value(Membership::NotAMember).unwrap(),
            "not-a-member"
        );
        assert_eq!(
            serde_json::to_value(Membership::Unknown).unwrap(),
            "unknown"
        );
        assert!(Membership::Member.is_member());
        assert!(!Membership::Unknown.is_definite());
        assert!(Membership::Banned.is_definite());
    }
}
