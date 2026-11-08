use launcher_core::diagnostics::Diagnostics;
use launcher_game::{Game, GameFailure, LauncherValues, LogShare};
use launcher_install::{CacheUsage, InstallFailure, Installers, Instances};
use launcher_presence::Presence;
use tauri::{AppHandle, Manager, State, WebviewWindow};
use tauri_plugin_opener::OpenerExt;

use super::{
    presence::presence_setting,
    settings::{apply, Applied},
};
use crate::error::{ShellError, ShellFailure};

#[tauri::command]
pub fn data_open(app: AppHandle) -> Result<(), ShellFailure> {
    let folder = app.path().app_local_data_dir().map_err(ShellError::from)?;
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|error| ShellError::folder(folder.clone(), error))?;
    Ok(())
}

#[tauri::command]
pub async fn cache_usage(installers: State<'_, Installers>) -> Result<CacheUsage, InstallFailure> {
    Ok(installers.cache_usage().await)
}

#[tauri::command]
pub async fn cache_clear(
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<CacheUsage, InstallFailure> {
    installers.clear_cache(|| game.is_any_running()).await?;
    Ok(installers.cache_usage().await)
}

#[tauri::command]
pub async fn java_remove(
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<(), InstallFailure> {
    Ok(installers.remove_java(|| game.is_any_running()).await?)
}

#[tauri::command]
pub async fn diagnostics(
    installers: State<'_, Installers>,
    instances: State<'_, Instances>,
) -> Result<String, InstallFailure> {
    let java = installers
        .java_runtimes()
        .await?
        .into_iter()
        .map(|runtime| format!("{} ({})", runtime.version, runtime.component))
        .collect();
    let instances = instances.list().await?.len();
    Ok(Diagnostics::of(java, instances).text())
}

#[tauri::command]
pub async fn launcher_log_share(
    game: State<'_, Game>,
    share: State<'_, LogShare>,
) -> Result<String, GameFailure> {
    Ok(game.share_launcher_log(&share).await?)
}

#[tauri::command]
pub async fn launcher_settings_reset(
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
