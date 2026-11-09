//! A note the panic hook leaves behind, so the next start can tell the player that the launcher crashed.

use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};

const FILE_NAME: &str = "last-crash.json";

/// The crashes since a start last read the note.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct LastCrash {
    /// When the last one happened, in seconds since 1970.
    pub at: u64,
    /// What the panic said, with where it happened.
    pub message: String,
    pub count: u32,
}

/// The note in the launcher's data folder.
#[derive(Debug, Clone)]
pub struct CrashNote {
    path: PathBuf,
}

impl CrashNote {
    pub fn in_folder(folder: &Path) -> Self {
        Self {
            path: folder.join(FILE_NAME),
        }
    }

    /// Adds a crash to the note. Blocking, for the panic hook, where nothing else can run.
    pub fn record(&self, message: &str, at: u64) -> io::Result<()> {
        let before = self.read().ok().flatten().map_or(0, |crash| crash.count);
        let crash = LastCrash {
            at,
            message: message.to_owned(),
            count: before.saturating_add(1),
        };
        let text = serde_json::to_string(&crash).map_err(io::Error::other)?;
        fs::write(&self.path, text)
    }

    /// The crashes the note holds, and the note is gone. `None` when the launcher did not crash since the note was last taken.
    pub fn take(&self) -> io::Result<Option<LastCrash>> {
        let crash = self.read();
        match fs::remove_file(&self.path) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(error) => return Err(error),
        }
        crash
    }

    fn read(&self) -> io::Result<Option<LastCrash>> {
        match fs::read_to_string(&self.path) {
            Ok(text) => Ok(serde_json::from_str(&text).ok()),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder() -> PathBuf {
        let dir = std::env::temp_dir().join(format!("launcher-crash-{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn a_start_without_a_crash_finds_nothing() {
        let dir = folder();
        let note = CrashNote::in_folder(&dir);

        assert_eq!(note.take().unwrap(), None);
        fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn crashes_add_up_until_a_start_takes_them() {
        let dir = folder();
        let note = CrashNote::in_folder(&dir);

        note.record("panicked at src/a.rs:1:1:\nfirst", 100)
            .unwrap();
        note.record("panicked at src/b.rs:2:2:\nsecond", 200)
            .unwrap();
        let taken = note.take().unwrap();
        let again = note.take().unwrap();
        fs::remove_dir_all(&dir).unwrap();

        assert_eq!(
            taken,
            Some(LastCrash {
                at: 200,
                message: "panicked at src/b.rs:2:2:\nsecond".into(),
                count: 2,
            })
        );
        assert_eq!(again, None);
    }

    #[test]
    fn an_unreadable_note_is_cleared_and_counting_starts_again() {
        let dir = folder();
        let note = CrashNote::in_folder(&dir);
        fs::write(dir.join(FILE_NAME), "not json").unwrap();

        assert_eq!(note.take().unwrap(), None);
        assert!(!dir.join(FILE_NAME).exists());
        note.record("again", 300).unwrap();
        assert_eq!(note.take().unwrap().map(|crash| crash.count), Some(1));
        fs::remove_dir_all(&dir).unwrap();
    }
}
