use std::{error::Error, io, path::PathBuf};

use launcher_install::{InstallError, InstallFailure};
use launcher_saves::{SavesError, SavesFailure};
use launcher_schematics::{SchematicsError, SchematicsFailure};
use launcher_screenshots::{ScreenshotsError, ScreenshotsFailure};
use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum ShellError {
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
    #[error("No update is waiting to be installed.")]
    NoUpdate,
    #[error("The update is already being installed.")]
    UpdateRunning,
    #[error("This launcher cannot replace itself.")]
    ManualUpdate,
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

impl From<tauri_plugin_updater::Error> for ShellError {
    fn from(error: tauri_plugin_updater::Error) -> Self {
        Self::Update(Box::new(error))
    }
}

impl ShellError {
    pub fn browser(error: tauri_plugin_opener::Error) -> Self {
        Self::Browser(Box::new(error))
    }

    pub fn folder(path: PathBuf, error: tauri_plugin_opener::Error) -> Self {
        Self::Folder {
            path,
            source: Box::new(error),
        }
    }

    pub fn kind(&self) -> ShellFailureKind {
        match self {
            Self::NotAWebLink => ShellFailureKind::NotAWebLink,
            Self::Browser(_) => ShellFailureKind::Browser,
            Self::Folder { .. } => ShellFailureKind::Folder,
            Self::Notes(_) => ShellFailureKind::Notes,
            Self::NoUpdate => ShellFailureKind::NoUpdate,
            Self::UpdateRunning => ShellFailureKind::UpdateRunning,
            Self::ManualUpdate => ShellFailureKind::ManualUpdate,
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
            Self::Update(_) => log::error!("{self}{cause}"),
            Self::Folder { path, .. } => log::warn!("{self} ({}){cause}", path.display()),
            _ => log::warn!("{self}{cause}"),
        }
    }
}

/// What a `ShellError` is to the window, which branches on it: trouble opening a link or a folder, noting the release notes, or installing an update.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum ShellFailureKind {
    NotAWebLink,
    Browser,
    Folder,
    Notes,
    NoUpdate,
    UpdateRunning,
    ManualUpdate,
    Update,
    Launcher,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct ShellFailure {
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
pub enum OpenFailure {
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
}
