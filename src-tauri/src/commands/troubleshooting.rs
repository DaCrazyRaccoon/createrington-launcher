use std::{
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use launcher_core::diagnostics;
use launcher_game::{Game, GameFailure, LauncherValues, LogShare};
use launcher_install::{CacheUsage, InstallFailure, Installers, Instances};
use launcher_presence::Presence;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;
use tokio::sync::oneshot;

use super::{
    presence::presence_setting,
    settings::{apply, Applied},
};
use crate::{
    error::{ShellError, ShellFailure},
    window,
};

#[tauri::command]
pub(crate) fn data_open(app: AppHandle) -> Result<(), ShellFailure> {
    let folder = app.path().app_local_data_dir().map_err(ShellError::from)?;
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|error| ShellError::folder(folder.clone(), error))?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn cache_usage(
    installers: State<'_, Installers>,
) -> Result<CacheUsage, InstallFailure> {
    Ok(installers.cache_usage().await)
}

#[tauri::command]
pub(crate) async fn cache_clear(
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<CacheUsage, InstallFailure> {
    installers.clear_cache(|| game.is_any_running()).await?;
    Ok(installers.cache_usage().await)
}

#[tauri::command]
pub(crate) async fn java_remove(
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<(), InstallFailure> {
    Ok(installers.remove_java(|| game.is_any_running()).await?)
}

#[tauri::command]
pub(crate) async fn diagnostics(
    game: State<'_, Game>,
    installers: State<'_, Installers>,
    instances: State<'_, Instances>,
    share: State<'_, LogShare>,
) -> Result<String, ShellFailure> {
    Ok(game.diagnostics(&installers, &instances, &share).await)
}

async fn pick_report_file(app: &AppHandle) -> Option<PathBuf> {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs());
    let mut dialog = app
        .dialog()
        .file()
        .set_title("Save diagnostic info")
        .set_file_name(diagnostics::file_name(now))
        .add_filter("Text", &["txt"]);
    if let Ok(downloads) = app.path().download_dir() {
        dialog = dialog.set_directory(downloads);
    }
    if let Some(main) = window::main(app) {
        dialog = dialog.set_parent(&main);
    }
    let (sender, receiver) = oneshot::channel();
    dialog.save_file(move |picked| {
        let _ = sender.send(picked);
    });
    receiver.await.ok()??.into_path().ok()
}

#[tauri::command]
pub(crate) async fn diagnostics_save(
    app: AppHandle,
    game: State<'_, Game>,
    installers: State<'_, Installers>,
    instances: State<'_, Instances>,
    share: State<'_, LogShare>,
) -> Result<Option<String>, ShellFailure> {
    let Some(path) = pick_report_file(&app).await else {
        return Ok(None);
    };
    game.save_diagnostics(&installers, &instances, &share, &path)
        .await
        .map_err(ShellError::DiagnosticsSave)?;
    log::info!("diagnostic info saved at {}", path.display());
    let name = path
        .file_name()
        .map(|name| name.to_string_lossy().into_owned());
    Ok(name)
}

#[tauri::command]
pub(crate) async fn launcher_log_share(
    game: State<'_, Game>,
    share: State<'_, LogShare>,
) -> Result<String, GameFailure> {
    Ok(game.share_launcher_log(&share).await?)
}

#[tauri::command]
pub(crate) async fn launcher_settings_reset(
    window: WebviewWindow,
    game: State<'_, Game>,
    presence: State<'_, Presence>,
    installers: State<'_, Installers>,
) -> Result<LauncherValues, GameFailure> {
    let resetting = game.reset_launcher_settings();
    let reset = presence.switch_after(resetting, presence_setting).await?;
    apply(&reset, Applied::ALL, &window, &installers);
    Ok(reset)
}
