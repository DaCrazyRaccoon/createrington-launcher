use launcher_game::{Game, LogsUsage};
use launcher_install::{InstallFailure, Installers, Instances, StorageUsage, Tidied};
use tauri::State;

#[tauri::command]
pub(crate) async fn storage_usage(
    installers: State<'_, Installers>,
) -> Result<StorageUsage, InstallFailure> {
    Ok(installers.storage_usage().await?)
}

#[tauri::command]
pub(crate) async fn logs_usage(
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<LogsUsage, InstallFailure> {
    let instances = instances.list().await?;
    Ok(game.logs_usage(&instances).await)
}

#[tauri::command]
pub(crate) async fn unused_remove(
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<Tidied, InstallFailure> {
    Ok(installers.free_unused(|| game.is_any_running()).await?)
}

#[tauri::command]
pub(crate) async fn logs_remove_old(
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<u64, InstallFailure> {
    let instances = instances.list().await?;
    Ok(game.remove_old_logs(&instances).await)
}
