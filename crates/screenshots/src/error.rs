use std::io;

use launcher_install::InstallError;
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
    Delete(#[source] trash::Error),
    #[error("The screenshot could not be copied.")]
    Clipboard(#[source] arboard::Error),
    #[error(transparent)]
    Install(#[from] InstallError),
}

impl ScreenshotsError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Folder(_) => "folder",
            Self::Unknown => "unknown-screenshot",
            Self::Read(_) => "read",
            Self::Decode(_) => "decode",
            Self::Delete(_) => "delete",
            Self::Clipboard(_) => "clipboard",
            Self::Install(error) => error.kind(),
        }
    }
}

/// What the UI receives when a request about screenshots fails. Carries no path.
#[derive(Debug, Clone, Serialize)]
pub struct ScreenshotsFailure {
    pub kind: &'static str,
    pub message: String,
}

impl From<ScreenshotsError> for ScreenshotsFailure {
    fn from(error: ScreenshotsError) -> Self {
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
    use super::*;

    #[test]
    fn failure_carries_the_kind_and_the_text_the_player_reads() {
        let failure = ScreenshotsFailure::from(ScreenshotsError::Unknown);
        assert_eq!(failure.kind, "unknown-screenshot");
        assert_eq!(failure.message, "There is no such screenshot.");
        let value = serde_json::to_value(failure).unwrap();
        assert_eq!(value.as_object().unwrap().len(), 2);

        let gone = ScreenshotsFailure::from(InstallError::UnknownInstance);
        assert_eq!(gone.kind, "unknown-instance");
    }
}
