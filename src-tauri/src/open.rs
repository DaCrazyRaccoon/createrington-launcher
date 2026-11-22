use std::path::PathBuf;

use tauri::AppHandle;
use tauri_plugin_opener::OpenerExt;

use crate::error::ShellError;

pub(crate) fn folder(app: &AppHandle, path: PathBuf) -> Result<(), ShellError> {
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|error| ShellError::folder(path, error))
}

pub(crate) fn reveal(app: &AppHandle, path: PathBuf) -> Result<(), ShellError> {
    app.opener()
        .reveal_item_in_dir(&path)
        .map_err(|error| ShellError::folder(path, error))
}
