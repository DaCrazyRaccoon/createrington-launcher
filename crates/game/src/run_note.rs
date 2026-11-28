use std::{fs, path::PathBuf};

use launcher_core::{
    files::{blocking, blocking_or_none, missing_is_fine},
    state::{self, Versioned},
};
use launcher_install::InstanceId;
use launcher_saves::WorldsBefore;
use serde::{Deserialize, Serialize};

use crate::process::ProcessMark;

/// The run that is going on, as a launcher that starts next to it needs to know it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct RunNote {
    pub instance: InstanceId,
    /// The process the game was started as.
    pub process: ProcessMark,
    /// The worlds as they were before the game started.
    pub worlds: WorldsBefore,
}

impl Versioned for RunNote {
    const FORMAT: u32 = 1;
}

/// The file the note of a run lies in, from the start of its game until its worlds are backed up. Without a path no run is noted.
#[derive(Debug, Clone, Default)]
pub(crate) struct RunNotes(Option<PathBuf>);

impl RunNotes {
    pub(crate) fn at(path: PathBuf) -> Self {
        Self(Some(path))
    }

    /// Writes the note. A run that could not be noted goes on without one, which is logged.
    pub(crate) async fn write(&self, note: RunNote) {
        let Some(path) = self.0.clone() else {
            return;
        };
        let written = blocking(|lost| lost, move || state::write(&path, &note)).await;
        if let Err(error) = written {
            log::warn!("could not note that the game runs: {error}");
        }
    }

    /// The note a launcher before this one left behind. A file that holds no note is removed. Blocks.
    pub(crate) fn read(&self) -> Option<RunNote> {
        match state::read(self.0.as_deref()?) {
            Ok(note) => note,
            Err(unread) => {
                log::warn!("could not read whether a game still runs: {unread}");
                if unread.is_invalid() {
                    self.remove();
                }
                None
            }
        }
    }

    pub(crate) async fn clear(&self) {
        let notes = self.clone();
        blocking_or_none("removing the note of the run", move || notes.remove()).await;
    }

    fn remove(&self) {
        let Some(path) = self.0.as_deref() else {
            return;
        };
        if let Err(error) = missing_is_fine(fs::remove_file(path)) {
            log::warn!("could not remove the note of the run: {error}");
        }
    }
}
