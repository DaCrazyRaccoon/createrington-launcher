use std::io;

use launcher_core::{
    causes::log_causes,
    files::{self, KeepError},
};
use launcher_install::{InstallError, InstallFailureKind};
use launcher_nbt::NbtError;
use serde::Serialize;

use crate::structure::{StructureError, MAX_BLOCKS};

/// Why the schematics could not be listed or shown, or a change to one of them was not made. The text is what the player reads.
#[derive(Debug, thiserror::Error)]
pub enum SchematicsError {
    #[error("The schematics folder could not be read.")]
    Folder(#[source] io::Error),
    #[error("There is no such schematic.")]
    UnknownSchematic,
    #[error("The schematic could not be read.")]
    Read(#[source] io::Error),
    #[error("The file is not a schematic the launcher can read.")]
    Damaged(#[source] StructureError),
    #[error("The schematic has more than {MAX_BLOCKS} blocks, too many to show.")]
    TooLarge,
    #[error("Install the modpack to see its blocks.")]
    NotInstalled,
    #[error("The schematic could not be added. Check that the disk is not full.")]
    Import(#[source] io::Error),
    #[error("It could not be moved to the recycle bin.")]
    Delete(#[source] io::Error),
    #[error("The picture could not be read.")]
    Picture,
    #[error("The picture could not be kept. Check that the disk is not full.")]
    Keep(#[source] io::Error),
    #[error(
        "That name cannot be a file name. Leave out / \\ : * ? \" < > | and dots at the ends."
    )]
    Name,
    #[error("A schematic with this name already exists.")]
    NameTaken,
    #[error("The schematic could not be saved. Check that the disk is not full.")]
    Save(#[source] io::Error),
    /// Work off the async runtime never answered: it panicked, or the launcher is closing.
    #[error("Working on the schematics stopped unexpectedly. Try again.")]
    Stopped(#[source] io::Error),
    #[error(transparent)]
    Install(#[from] InstallError),
}

impl From<StructureError> for SchematicsError {
    fn from(error: StructureError) -> Self {
        match error {
            StructureError::TooLarge => Self::TooLarge,
            other => Self::Damaged(other),
        }
    }
}

impl From<KeepError> for SchematicsError {
    fn from(error: KeepError) -> Self {
        match error {
            KeepError::Kind => Self::Picture,
            KeepError::Write(error) => Self::Keep(error),
        }
    }
}

impl From<NbtError> for SchematicsError {
    fn from(error: NbtError) -> Self {
        Self::Damaged(error.into())
    }
}

/// What a `SchematicsError` is to the window, which branches on it: its own reasons, or the kind of the install trouble underneath.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum SchematicsFailureKind {
    Folder,
    UnknownSchematic,
    Read,
    Damaged,
    TooLarge,
    NotInstalled,
    Import,
    Delete,
    Picture,
    Keep,
    Name,
    NameTaken,
    Save,
    Stopped,
    #[serde(untagged)]
    Install(InstallFailureKind),
}

impl SchematicsError {
    pub fn kind(&self) -> SchematicsFailureKind {
        match self {
            Self::Folder(_) => SchematicsFailureKind::Folder,
            Self::UnknownSchematic => SchematicsFailureKind::UnknownSchematic,
            Self::Read(_) => SchematicsFailureKind::Read,
            Self::Damaged(_) => SchematicsFailureKind::Damaged,
            Self::TooLarge => SchematicsFailureKind::TooLarge,
            Self::NotInstalled => SchematicsFailureKind::NotInstalled,
            Self::Import(_) => SchematicsFailureKind::Import,
            Self::Delete(_) => SchematicsFailureKind::Delete,
            Self::Picture => SchematicsFailureKind::Picture,
            Self::Keep(_) => SchematicsFailureKind::Keep,
            Self::Name => SchematicsFailureKind::Name,
            Self::NameTaken => SchematicsFailureKind::NameTaken,
            Self::Save(_) => SchematicsFailureKind::Save,
            Self::Stopped(_) => SchematicsFailureKind::Stopped,
            Self::Install(error) => SchematicsFailureKind::Install(error.kind()),
        }
    }
}

pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, SchematicsError> + Send + 'static,
) -> Result<T, SchematicsError> {
    files::blocking(SchematicsError::Stopped, work).await
}

/// What the UI receives when a request about schematics fails. Carries no path.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct SchematicsFailure {
    pub kind: SchematicsFailureKind,
    pub message: String,
}

impl From<SchematicsError> for SchematicsFailure {
    fn from(error: SchematicsError) -> Self {
        log_causes(&error);
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

impl From<InstallError> for SchematicsFailure {
    fn from(error: InstallError) -> Self {
        Self::from(SchematicsError::from(error))
    }
}

#[cfg(test)]
mod tests {
    use launcher_core::causes::with_causes;

    use super::*;

    #[test]
    fn failure_carries_the_kind_and_the_text_the_player_reads() {
        let failure = SchematicsFailure::from(SchematicsError::from(StructureError::TooLarge));
        assert_eq!(failure.kind, SchematicsFailureKind::TooLarge);
        let value = serde_json::to_value(failure).unwrap();
        assert_eq!(value["kind"], "too-large");
        assert_eq!(
            value["message"],
            "The schematic has more than 1000000 blocks, too many to show."
        );
        let damaged = SchematicsError::from(NbtError::NoRoot).kind();
        assert_eq!(damaged, SchematicsFailureKind::Damaged);
        let gone =
            serde_json::to_value(SchematicsFailure::from(InstallError::UnknownInstance)).unwrap();
        assert_eq!(gone["kind"], "unknown-instance");
    }

    #[tokio::test]
    async fn lost_work_is_stopped_and_keeps_why_for_the_log() {
        let lost =
            blocking(|| -> Result<(), SchematicsError> { panic!("the work fell over") }).await;
        let error = lost.unwrap_err();
        assert!(matches!(error, SchematicsError::Stopped(_)));
        assert!(with_causes(&error).contains("panicked"));
        let failure = SchematicsFailure::from(error);
        assert_eq!(failure.kind, SchematicsFailureKind::Stopped);
        assert_eq!(
            failure.message,
            "Working on the schematics stopped unexpectedly. Try again."
        );
        assert_eq!(serde_json::to_value(failure).unwrap()["kind"], "stopped");
    }
}
