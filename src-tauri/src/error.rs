use std::{error::Error, io, path::PathBuf};

use serde::Serialize;

#[derive(Debug, thiserror::Error)]
pub enum ShellError {
    #[error("This link cannot be opened.")]
    NotAWebLink,
    #[error("Could not open your browser.")]
    Browser(#[source] tauri_plugin_opener::Error),
    #[error("Could not open the folder.")]
    Folder {
        path: PathBuf,
        #[source]
        source: tauri_plugin_opener::Error,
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
    Update(#[source] tauri_plugin_updater::Error),
    #[error("Something went wrong inside the launcher.")]
    Tauri(#[from] tauri::Error),
}

impl ShellError {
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
