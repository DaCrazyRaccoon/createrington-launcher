use std::{error::Error, io, path::PathBuf};

use launcher_install::{InstallError, InstallFailure};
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

    pub fn kind(&self) -> &'static str {
        match self {
            Self::NotAWebLink => "not-a-web-link",
            Self::Browser(_) => "browser",
            Self::Folder { .. } => "folder",
            Self::Notes(_) => "notes",
            Self::NoUpdate => "no-update",
            Self::UpdateRunning => "update-running",
            Self::ManualUpdate => "manual-update",
            Self::Update(_) => "update",
            Self::Tauri(_) => "launcher",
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

#[derive(Debug, Clone, Serialize)]
pub struct ShellFailure {
    pub kind: &'static str,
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
#[serde(untagged)]
pub enum OpenFailure {
    Install(InstallFailure),
    Screenshots(ScreenshotsFailure),
    Shell(ShellFailure),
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
