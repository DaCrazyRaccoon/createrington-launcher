use std::{error::Error, io};

use serde::Serialize;

use crate::download::DownloadError;

/// Why an install did not finish. The text is what the player reads.
#[derive(Debug, thiserror::Error)]
pub enum InstallError {
    #[error("An install is already running.")]
    InProgress,
    #[error("Could not reach the download servers. Check your connection and try again.")]
    Network(#[source] reqwest::Error),
    #[error(
        "The download servers answered with an unexpected error ({status}). Try again in a moment."
    )]
    Service { status: u16 },
    #[error("A download did not match its published hash. Try again.")]
    Mismatch,
    #[error("The download servers answered in a form this launcher does not understand. Check for a launcher update.")]
    Response(#[source] serde_json::Error),
    #[error("The download servers sent more data than this launcher accepts. Try again.")]
    Oversized,
    #[error("The download servers listed a file outside the game folder.")]
    UnsafePath,
    #[error("Minecraft {0} does not exist.")]
    UnknownVersion(String),
    #[error("Minecraft {0} is too old for this launcher.")]
    UnsupportedVersion(String),
    #[error("There is no Java for this system.")]
    NoRuntime,
    #[error("This launcher cannot install the mod loader \"{0}\".")]
    UnsupportedLoader(String),
    #[error("{0} does not exist.")]
    UnknownLoader(String),
    #[error("{loader} is not made for Minecraft {minecraft}.")]
    LoaderMismatch { loader: String, minecraft: String },
    #[error("The mod loader's installer is in a form this launcher does not understand. Check for a launcher update.")]
    Profile,
    #[error("A downloaded file is damaged. Try again.")]
    Archive(#[source] zip::result::ZipError),
    #[error("Setting up the mod loader failed. Try again.")]
    Processor(#[source] io::Error),
    #[error("The game is not installed yet.")]
    NotInstalled,
    #[error("Could not write the game files. Check that the disk is not full.")]
    Disk(#[source] io::Error),
    #[error("The install stopped unexpectedly. Try again.")]
    Stopped,
}

impl InstallError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::InProgress => "in-progress",
            Self::Network(_) => "network",
            Self::Service { .. } => "service",
            Self::Mismatch => "mismatch",
            Self::Response(_) | Self::Oversized | Self::UnsafePath | Self::Archive(_) => "response",
            Self::UnknownVersion(_) => "unknown-version",
            Self::UnsupportedVersion(_) => "unsupported-version",
            Self::NoRuntime => "no-runtime",
            Self::UnknownLoader(_) => "unknown-loader",
            Self::LoaderMismatch { .. } => "loader-mismatch",
            Self::UnsupportedLoader(_) | Self::Profile => "unsupported-loader",
            Self::Processor(_) => "processor",
            Self::NotInstalled => "not-installed",
            Self::Disk(_) => "disk",
            Self::Stopped => "stopped",
        }
    }
}

impl From<DownloadError> for InstallError {
    fn from(error: DownloadError) -> Self {
        match error {
            DownloadError::Network { source, .. } => Self::Network(source),
            DownloadError::Status { status, .. } => Self::Service { status },
            DownloadError::Mismatch { .. } => Self::Mismatch,
            DownloadError::Io { source, .. } => Self::Disk(source),
            DownloadError::Stopped(_) => Self::Stopped,
        }
    }
}

/// What the UI receives when an install fails. Carries no address and no path.
#[derive(Debug, Clone, Serialize)]
pub struct InstallFailure {
    pub kind: &'static str,
    pub message: String,
}

impl From<InstallError> for InstallFailure {
    fn from(error: InstallError) -> Self {
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

pub(crate) fn with_causes(error: &dyn Error) -> String {
    let mut text = error.to_string();
    let mut cause = error.source();
    while let Some(error) = cause {
        text.push_str(": ");
        text.push_str(&error.to_string());
        cause = error.source();
    }
    text
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn download_failure_becomes_what_the_player_can_act_on() {
        let status = DownloadError::Status {
            name: "java.exe".into(),
            status: 503,
        };
        assert!(matches!(
            InstallError::from(status),
            InstallError::Service { status: 503 }
        ));

        let mismatch = DownloadError::Mismatch {
            name: "java.exe".into(),
        };
        assert!(matches!(
            InstallError::from(mismatch),
            InstallError::Mismatch
        ));

        let disk = DownloadError::Io {
            path: PathBuf::from("java.exe"),
            source: io::Error::other("disk full"),
        };
        assert!(matches!(InstallError::from(disk), InstallError::Disk(_)));
    }

    #[test]
    fn failure_serialises_kind_and_message_only() {
        let failure = InstallFailure::from(InstallError::UnknownVersion("1.99".into()));
        let value = serde_json::to_value(failure).unwrap();
        assert_eq!(value["kind"], "unknown-version");
        assert_eq!(value["message"], "Minecraft 1.99 does not exist.");
        assert_eq!(value.as_object().unwrap().len(), 2);
    }

    #[test]
    fn causes_are_listed_after_the_message() {
        let error = InstallError::Disk(io::Error::other("disk full"));
        assert!(with_causes(&error).ends_with(": disk full"));
    }
}
