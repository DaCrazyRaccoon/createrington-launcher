use std::io;

use launcher_core::{causes::log_causes, files};
use launcher_install::{InstallError, InstallFailureKind};
use serde::Serialize;

/// Why the screenshots could not be listed or one of them could not be handled. The text is what the player reads.
#[derive(Debug, thiserror::Error)]
pub enum ScreenshotsError {
    #[error("The screenshots folder could not be read.")]
    Folder(#[source] io::Error),
    #[error("There is no such screenshot.")]
    Unknown,
    #[error("The screenshot could not be read.")]
    Read(#[source] io::Error),
    #[error("The screenshot is not a picture the launcher can show.")]
    Decode(#[source] image::ImageError),
    #[error("The screenshot could not be deleted.")]
    Delete(#[source] io::Error),
    #[error("The screenshot could not be copied.")]
    Clipboard(#[source] arboard::Error),
    #[error("The picture is not one the launcher can save.")]
    Picture,
    #[error("The picture could not be saved.")]
    Save(#[source] io::Error),
    #[error("The video is not one the launcher can save.")]
    Video,
    #[error("The video could not be saved.")]
    VideoSave(#[source] io::Error),
    /// Work off the async runtime never answered: it panicked, or the launcher is closing.
    #[error("Working on the screenshots stopped unexpectedly. Try again.")]
    Stopped(#[source] io::Error),
    #[error(transparent)]
    Install(#[from] InstallError),
}

/// What a `ScreenshotsError` is to the window, which branches on it: its own reasons, or the kind of the install trouble underneath.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum ScreenshotsFailureKind {
    Folder,
    UnknownScreenshot,
    Read,
    Decode,
    Delete,
    Clipboard,
    Picture,
    Save,
    Video,
    VideoSave,
    Stopped,
    #[serde(untagged)]
    Install(InstallFailureKind),
}

impl ScreenshotsError {
    pub fn kind(&self) -> ScreenshotsFailureKind {
        match self {
            Self::Folder(_) => ScreenshotsFailureKind::Folder,
            Self::Unknown => ScreenshotsFailureKind::UnknownScreenshot,
            Self::Read(_) => ScreenshotsFailureKind::Read,
            Self::Decode(_) => ScreenshotsFailureKind::Decode,
            Self::Delete(_) => ScreenshotsFailureKind::Delete,
            Self::Clipboard(_) => ScreenshotsFailureKind::Clipboard,
            Self::Picture => ScreenshotsFailureKind::Picture,
            Self::Save(_) => ScreenshotsFailureKind::Save,
            Self::Video => ScreenshotsFailureKind::Video,
            Self::VideoSave(_) => ScreenshotsFailureKind::VideoSave,
            Self::Stopped(_) => ScreenshotsFailureKind::Stopped,
            Self::Install(error) => ScreenshotsFailureKind::Install(error.kind()),
        }
    }
}

pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ScreenshotsError> + Send + 'static,
) -> Result<T, ScreenshotsError> {
    files::blocking(ScreenshotsError::Stopped, work).await
}

/// What the UI receives when a request about screenshots fails. Carries no path.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct ScreenshotsFailure {
    pub kind: ScreenshotsFailureKind,
    pub message: String,
}

impl From<ScreenshotsError> for ScreenshotsFailure {
    fn from(error: ScreenshotsError) -> Self {
        log_causes(&error);
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

impl From<InstallError> for ScreenshotsFailure {
    fn from(error: InstallError) -> Self {
        Self::from(ScreenshotsError::from(error))
    }
}

#[cfg(test)]
mod tests {
    use launcher_core::causes::with_causes;

    use super::*;

    #[test]
    fn failure_carries_the_kind_and_the_text_the_player_reads() {
        let failure = ScreenshotsFailure::from(ScreenshotsError::Unknown);
        assert_eq!(failure.kind, ScreenshotsFailureKind::UnknownScreenshot);
        assert_eq!(failure.message, "There is no such screenshot.");
        let value = serde_json::to_value(failure).unwrap();
        assert_eq!(value["kind"], "unknown-screenshot");
        assert_eq!(value.as_object().unwrap().len(), 2);

        let gone = ScreenshotsFailure::from(InstallError::UnknownInstance);
        assert_eq!(
            gone.kind,
            ScreenshotsFailureKind::Install(InstallFailureKind::UnknownInstance)
        );
        let value = serde_json::to_value(gone).unwrap();
        assert_eq!(value["kind"], "unknown-instance");
    }

    #[tokio::test]
    async fn lost_work_is_stopped_and_keeps_why_for_the_log() {
        let lost =
            blocking(|| -> Result<(), ScreenshotsError> { panic!("the work fell over") }).await;
        let error = lost.unwrap_err();
        assert!(matches!(error, ScreenshotsError::Stopped(_)));
        assert!(with_causes(&error).contains("panicked"));
        let failure = ScreenshotsFailure::from(error);
        assert_eq!(failure.kind, ScreenshotsFailureKind::Stopped);
        assert_eq!(
            failure.message,
            "Working on the screenshots stopped unexpectedly. Try again."
        );
        assert_eq!(serde_json::to_value(failure).unwrap()["kind"], "stopped");
    }
}
