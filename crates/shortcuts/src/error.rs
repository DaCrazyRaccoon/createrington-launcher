use std::io;

use launcher_core::{causes::with_causes, files};
use launcher_install::{InstallError, InstallFailureKind};
use serde::Serialize;

/// Why a shortcut could not be made. The text is what the player reads.
#[derive(Debug, thiserror::Error)]
pub enum ShortcutError {
    #[error("Shortcuts cannot be made on this system.")]
    Unsupported,
    #[error("A shortcut cannot be saved there. Choose a name that ends in .{0}.")]
    Place(&'static str),
    #[error("This server address cannot be joined.")]
    Server,
    #[error("This world is no longer in the instance.")]
    World,
    #[error("A shortcut joins a server or opens a world, not both.")]
    ServerAndWorld,
    #[error("The launcher could not find its own program.")]
    Program(#[source] io::Error),
    #[error("The shortcut could not be saved.")]
    Write(#[source] io::Error),
    /// Work off the async runtime never answered: it panicked, or the launcher is closing.
    #[error("Making the shortcut stopped unexpectedly. Try again.")]
    Stopped(#[source] io::Error),
    #[error(transparent)]
    Install(#[from] InstallError),
}

/// What a `ShortcutError` is to the window: its own reasons, or the kind of the install trouble underneath.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum ShortcutFailureKind {
    Unsupported,
    Place,
    Server,
    World,
    ServerAndWorld,
    Program,
    Write,
    Stopped,
    #[serde(untagged)]
    Install(InstallFailureKind),
}

impl ShortcutError {
    pub fn kind(&self) -> ShortcutFailureKind {
        match self {
            Self::Unsupported => ShortcutFailureKind::Unsupported,
            Self::Place(_) => ShortcutFailureKind::Place,
            Self::Server => ShortcutFailureKind::Server,
            Self::World => ShortcutFailureKind::World,
            Self::ServerAndWorld => ShortcutFailureKind::ServerAndWorld,
            Self::Program(_) => ShortcutFailureKind::Program,
            Self::Write(_) => ShortcutFailureKind::Write,
            Self::Stopped(_) => ShortcutFailureKind::Stopped,
            Self::Install(error) => ShortcutFailureKind::Install(error.kind()),
        }
    }
}

pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ShortcutError> + Send + 'static,
) -> Result<T, ShortcutError> {
    files::blocking(ShortcutError::Stopped, work).await
}

/// What the UI receives when a shortcut could not be made. Carries no path.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct ShortcutFailure {
    pub kind: ShortcutFailureKind,
    pub message: String,
}

impl From<ShortcutError> for ShortcutFailure {
    fn from(error: ShortcutError) -> Self {
        log::warn!("{}", with_causes(&error));
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

impl From<InstallError> for ShortcutFailure {
    fn from(error: InstallError) -> Self {
        Self::from(ShortcutError::from(error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_carries_the_kind_and_the_text_the_player_reads() {
        let failure = ShortcutFailure::from(ShortcutError::Place("lnk"));
        assert_eq!(failure.kind, ShortcutFailureKind::Place);
        assert_eq!(
            failure.message,
            "A shortcut cannot be saved there. Choose a name that ends in .lnk."
        );
        let value = serde_json::to_value(failure).unwrap();
        assert_eq!(value["kind"], "place");
    }

    #[tokio::test]
    async fn lost_work_is_stopped_and_keeps_why_for_the_log() {
        let lost = blocking(|| -> Result<(), ShortcutError> { panic!("the work fell over") }).await;
        let error = lost.unwrap_err();
        assert!(matches!(error, ShortcutError::Stopped(_)));
        assert!(with_causes(&error).contains("panicked"));
        let failure = ShortcutFailure::from(error);
        assert_eq!(failure.kind, ShortcutFailureKind::Stopped);
        assert_eq!(
            failure.message,
            "Making the shortcut stopped unexpectedly. Try again."
        );
        assert_eq!(serde_json::to_value(failure).unwrap()["kind"], "stopped");
    }
}
