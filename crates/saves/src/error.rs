use std::io;

use launcher_core::{causes::log_causes, files};
use launcher_install::{InstallError, InstallFailureKind};
use launcher_nbt::NbtError;
use serde::Serialize;

use crate::level::MAX_NAME_CHARS;

/// Why the worlds or the backups could not be listed, or a change to one of them was not made. The text is what the player reads.
#[derive(Debug, thiserror::Error)]
pub enum SavesError {
    #[error("Could not read the saves folder.")]
    Folder(#[source] io::Error),
    #[error("This world no longer exists.")]
    UnknownWorld,
    #[error("This backup no longer exists.")]
    UnknownBackup,
    #[error("Could not read the world.")]
    Read(#[source] io::Error),
    #[error("Could not read the world's level.dat.")]
    Level(#[source] NbtError),
    #[error("The game is running. Close it before changing a world.")]
    GameRunning,
    #[error("Another world of this instance is still being changed.")]
    Busy,
    #[error("The world name must have 1 to {MAX_NAME_CHARS} characters.")]
    Name,
    #[error("Could not create the backup. Check that the disk is not full.")]
    BackUp(#[source] io::Error),
    #[error("The launcher cannot restore a world from this backup.")]
    BadBackup(#[source] io::Error),
    #[error("Could not restore the backup. Check that the disk is not full.")]
    Restore(#[source] io::Error),
    #[error("Could not restore the backup or put back the world it was to replace. That world is in the saves folder as {folder}.")]
    SetAside {
        folder: String,
        #[source]
        source: io::Error,
    },
    #[error("Could not duplicate the world. Check that the disk is not full.")]
    Copy(#[source] io::Error),
    #[error("Could not rename the world.")]
    Write(#[source] io::Error),
    #[error("Could not move it to the recycle bin.")]
    Delete(#[source] io::Error),
    /// Work off the async runtime never answered: it panicked, or the launcher is closing.
    #[error("Working on the worlds stopped unexpectedly. Try again.")]
    Stopped(#[source] io::Error),
    #[error(transparent)]
    Install(#[from] InstallError),
}

/// What a `SavesError` is to the window, which branches on it: its own reasons, or the kind of the install trouble underneath.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SavesFailureKind {
    Folder,
    UnknownWorld,
    UnknownBackup,
    Read,
    Level,
    GameRunning,
    Busy,
    Name,
    BackUp,
    BadBackup,
    Restore,
    Copy,
    Write,
    Delete,
    Stopped,
    #[serde(untagged)]
    Install(InstallFailureKind),
}

impl SavesError {
    pub fn kind(&self) -> SavesFailureKind {
        match self {
            Self::Folder(_) => SavesFailureKind::Folder,
            Self::UnknownWorld => SavesFailureKind::UnknownWorld,
            Self::UnknownBackup => SavesFailureKind::UnknownBackup,
            Self::Read(_) => SavesFailureKind::Read,
            Self::Level(_) => SavesFailureKind::Level,
            Self::GameRunning => SavesFailureKind::GameRunning,
            Self::Busy => SavesFailureKind::Busy,
            Self::Name => SavesFailureKind::Name,
            Self::BackUp(_) => SavesFailureKind::BackUp,
            Self::BadBackup(_) => SavesFailureKind::BadBackup,
            Self::Restore(_) | Self::SetAside { .. } => SavesFailureKind::Restore,
            Self::Copy(_) => SavesFailureKind::Copy,
            Self::Write(_) => SavesFailureKind::Write,
            Self::Delete(_) => SavesFailureKind::Delete,
            Self::Stopped(_) => SavesFailureKind::Stopped,
            Self::Install(error) => SavesFailureKind::Install(error.kind()),
        }
    }
}

pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, SavesError> + Send + 'static,
) -> Result<T, SavesError> {
    files::blocking(SavesError::Stopped, work).await
}

/// What the UI receives when a request about worlds or backups fails. Carries no path.
#[derive(Debug, Clone, Serialize)]
pub struct SavesFailure {
    pub kind: SavesFailureKind,
    pub message: String,
}

impl From<SavesError> for SavesFailure {
    fn from(error: SavesError) -> Self {
        log_causes(&error);
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

impl From<InstallError> for SavesFailure {
    fn from(error: InstallError) -> Self {
        Self::from(SavesError::from(error))
    }
}

#[cfg(test)]
mod tests {
    use launcher_core::causes::with_causes;

    use super::*;

    #[test]
    fn failure_carries_the_kind_and_the_text_the_player_reads() {
        let failure = SavesFailure::from(SavesError::GameRunning);
        assert_eq!(failure.kind, SavesFailureKind::GameRunning);
        let value = serde_json::to_value(failure).unwrap();
        assert_eq!(value["kind"], "game-running");
        assert_eq!(
            value["message"],
            "The game is running. Close it before changing a world."
        );
        assert_eq!(value.as_object().unwrap().len(), 2);

        let gone = serde_json::to_value(SavesFailure::from(InstallError::UnknownInstance)).unwrap();
        assert_eq!(gone["kind"], "unknown-instance");
        assert_eq!(
            SavesError::Name.to_string(),
            "The world name must have 1 to 32 characters."
        );

        let waiting = SavesFailure::from(SavesError::SetAside {
            folder: ".New World.replaced".into(),
            source: io::ErrorKind::PermissionDenied.into(),
        });
        assert_eq!(waiting.kind, SavesFailureKind::Restore);
        assert_eq!(
            waiting.message,
            "Could not restore the backup or put back the world it was to replace. That world is in the saves folder as .New World.replaced."
        );
    }

    #[tokio::test]
    async fn lost_work_is_stopped_and_keeps_why_for_the_log() {
        let lost = blocking(|| -> Result<(), SavesError> { panic!("the work fell over") }).await;
        let error = lost.unwrap_err();
        assert!(matches!(error, SavesError::Stopped(_)));
        assert!(with_causes(&error).contains("panicked"));
        let failure = SavesFailure::from(error);
        assert_eq!(failure.kind, SavesFailureKind::Stopped);
        assert_eq!(
            failure.message,
            "Working on the worlds stopped unexpectedly. Try again."
        );
        assert_eq!(serde_json::to_value(failure).unwrap()["kind"], "stopped");
    }
}
