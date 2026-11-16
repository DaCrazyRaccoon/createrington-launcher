use std::{error::Error, io, path::PathBuf};

use launcher_install::{InstallError, InstallFailure};
use launcher_saves::{SavesError, SavesFailure};
use launcher_schematics::{SchematicsError, SchematicsFailure};
use launcher_screenshots::{ScreenshotsError, ScreenshotsFailure};
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub(crate) enum ShellError {
    #[error("This link cannot be opened.")]
    NotAWebLink,
    #[error("Could not open your browser.")]
    Browser(#[source] Box<tauri_plugin_opener::Error>),
    #[error("Could not open the folder.")]
    Folder {
        path: PathBuf,
        #[source]
        source: Box<tauri_plugin_opener::Error>,
    },
    #[error("Could not note that the release notes were shown.")]
    Notes(#[source] io::Error),
    #[error("Could not save the diagnostic info.")]
    DiagnosticsSave(#[source] io::Error),
    #[error("No update is waiting to be installed.")]
    NoUpdate,
    #[error("The update is already being installed.")]
    UpdateRunning,
    #[error("This launcher cannot replace itself.")]
    ManualUpdate,
    #[error("The update failed its safety check and was not installed.")]
    UpdateSignature(#[source] Box<tauri_plugin_updater::Error>),
    #[error("The update could not be downloaded. Check your connection and try again.")]
    UpdateNetwork(#[source] Box<tauri_plugin_updater::Error>),
    #[error("The update could not be saved. Free some disk space and try again.")]
    UpdateDisk(#[source] Box<tauri_plugin_updater::Error>),
    #[error("The installer of the update did not start.")]
    UpdateInstaller(#[source] Box<tauri_plugin_updater::Error>),
    #[error("The update could not be installed.")]
    Update(#[source] Box<tauri_plugin_updater::Error>),
    #[error("Something went wrong inside the launcher.")]
    Tauri(#[source] Box<tauri::Error>),
}

impl From<tauri::Error> for ShellError {
    fn from(error: tauri::Error) -> Self {
        Self::Tauri(Box::new(error))
    }
}

fn is_disk_full(error: &io::Error) -> bool {
    matches!(
        error.kind(),
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded
    )
}

impl From<tauri_plugin_updater::Error> for ShellError {
    fn from(error: tauri_plugin_updater::Error) -> Self {
        use tauri_plugin_updater::Error;

        let wrap = match &error {
            Error::Minisign(_)
            | Error::Base64(_)
            | Error::SignatureUtf8(_)
            | Error::SignedVersionMismatch { .. }
            | Error::MissingSignedVersion => Self::UpdateSignature,
            Error::Reqwest(_) | Error::Network(_) | Error::Http(_) => Self::UpdateNetwork,
            Error::Io(io) if is_disk_full(io) => Self::UpdateDisk,
            Error::TempDirNotFound
            | Error::TempDirNotOnSameMountPoint
            | Error::FailedToDetermineExtractPath => Self::UpdateDisk,
            Error::Io(_) if cfg!(windows) => Self::UpdateInstaller,
            Error::AuthenticationFailed | Error::DebInstallFailed | Error::PackageInstallFailed => {
                Self::UpdateInstaller
            }
            _ => Self::Update,
        };
        wrap(Box::new(error))
    }
}

impl ShellError {
    pub(crate) fn browser(error: tauri_plugin_opener::Error) -> Self {
        Self::Browser(Box::new(error))
    }

    pub(crate) fn folder(path: PathBuf, error: tauri_plugin_opener::Error) -> Self {
        Self::Folder {
            path,
            source: Box::new(error),
        }
    }

    pub(crate) fn kind(&self) -> ShellFailureKind {
        match self {
            Self::NotAWebLink => ShellFailureKind::NotAWebLink,
            Self::Browser(_) => ShellFailureKind::Browser,
            Self::Folder { .. } => ShellFailureKind::Folder,
            Self::Notes(_) => ShellFailureKind::Notes,
            Self::DiagnosticsSave(_) => ShellFailureKind::DiagnosticsSave,
            Self::NoUpdate => ShellFailureKind::NoUpdate,
            Self::UpdateRunning => ShellFailureKind::UpdateRunning,
            Self::ManualUpdate => ShellFailureKind::ManualUpdate,
            Self::UpdateSignature(_) => ShellFailureKind::UpdateSignature,
            Self::UpdateNetwork(_) => ShellFailureKind::UpdateNetwork,
            Self::UpdateDisk(_) => ShellFailureKind::UpdateDisk,
            Self::UpdateInstaller(_) => ShellFailureKind::UpdateInstaller,
            Self::Update(_) => ShellFailureKind::Update,
            Self::Tauri(_) => ShellFailureKind::Launcher,
        }
    }

    fn log(&self) {
        let cause = self
            .source()
            .map(|cause| format!(" {cause}"))
            .unwrap_or_default();
        match self {
            Self::UpdateSignature(_)
            | Self::UpdateNetwork(_)
            | Self::UpdateDisk(_)
            | Self::UpdateInstaller(_)
            | Self::Update(_) => log::error!("{self}{cause}"),
            Self::Folder { path, .. } => log::warn!("{self} ({}){cause}", path.display()),
            _ => log::warn!("{self}{cause}"),
        }
    }
}

/// What a `ShellError` is to the window, which branches on it: trouble opening a link or a folder, noting the release notes, or installing an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub(crate) enum ShellFailureKind {
    NotAWebLink,
    Browser,
    Folder,
    Notes,
    DiagnosticsSave,
    NoUpdate,
    UpdateRunning,
    ManualUpdate,
    UpdateSignature,
    UpdateNetwork,
    UpdateDisk,
    UpdateInstaller,
    Update,
    Launcher,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub(crate) struct ShellFailure {
    pub kind: ShellFailureKind,
    pub message: String,
}

impl From<ShellError> for ShellFailure {
    fn from(error: ShellError) -> Self {
        error.log();
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(untagged)]
pub(crate) enum OpenFailure {
    Install(InstallFailure),
    Screenshots(ScreenshotsFailure),
    Saves(SavesFailure),
    Schematics(SchematicsFailure),
    Shell(ShellFailure),
}

impl From<SavesError> for OpenFailure {
    fn from(error: SavesError) -> Self {
        Self::Saves(error.into())
    }
}

impl From<SchematicsError> for OpenFailure {
    fn from(error: SchematicsError) -> Self {
        Self::Schematics(error.into())
    }
}

impl From<InstallError> for OpenFailure {
    fn from(error: InstallError) -> Self {
        Self::Install(error.into())
    }
}

impl From<ScreenshotsError> for OpenFailure {
    fn from(error: ScreenshotsError) -> Self {
        Self::Screenshots(error.into())
    }
}

impl From<ShellError> for OpenFailure {
    fn from(error: ShellError) -> Self {
        Self::Shell(error.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_open_failure_serialises_like_the_failure_it_wraps() {
        let shell = OpenFailure::from(ShellError::folder(
            PathBuf::from("mods"),
            tauri_plugin_opener::Error::UnsupportedPlatform,
        ));
        let value = serde_json::to_value(shell).unwrap();
        assert_eq!(value["kind"], "folder");
        assert_eq!(value["message"], "Could not open the folder.");
        assert_eq!(value.as_object().unwrap().len(), 2);

        let gone = OpenFailure::from(InstallError::UnknownInstance);
        let value = serde_json::to_value(gone).unwrap();
        assert_eq!(value["kind"], "unknown-instance");

        let missing = OpenFailure::from(ScreenshotsError::Unknown);
        let value = serde_json::to_value(missing).unwrap();
        assert_eq!(value["kind"], "unknown-screenshot");
    }

    fn update_kind(error: tauri_plugin_updater::Error) -> ShellFailureKind {
        ShellError::from(error).kind()
    }

    #[test]
    fn a_failed_update_names_its_cause() {
        use tauri_plugin_updater::Error;

        assert_eq!(
            update_kind(Error::SignatureUtf8("x".into())),
            ShellFailureKind::UpdateSignature
        );
        assert_eq!(
            update_kind(Error::SignedVersionMismatch {
                signed: "1.0.0".into(),
                announced: "1.0.1".into(),
            }),
            ShellFailureKind::UpdateSignature
        );
        assert_eq!(
            update_kind(Error::Network(
                "Download request failed with status: 503".into()
            )),
            ShellFailureKind::UpdateNetwork
        );
        assert_eq!(
            update_kind(Error::Io(io::Error::from(io::ErrorKind::StorageFull))),
            ShellFailureKind::UpdateDisk
        );
        assert_eq!(
            update_kind(Error::TempDirNotFound),
            ShellFailureKind::UpdateDisk
        );
        assert_eq!(
            update_kind(Error::Io(io::Error::from(io::ErrorKind::PermissionDenied))),
            if cfg!(windows) {
                ShellFailureKind::UpdateInstaller
            } else {
                ShellFailureKind::Update
            }
        );
        assert_eq!(
            update_kind(Error::InvalidUpdaterFormat),
            ShellFailureKind::Update
        );
    }
}
