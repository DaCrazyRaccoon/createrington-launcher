use launcher_game::{Game, GameFailure, LastView, MemorySettings, ParallelDownloadsSetting};
use launcher_install::{Installers, InstanceId, Instances, ParallelDownloads};
use tauri::State;

use super::usable_instance;

#[tauri::command]
pub async fn memory_get(
    instance: InstanceId,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<MemorySettings, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    Ok(game.memory(&instance).await)
}

#[tauri::command]
pub async fn memory_set_launcher(
    instance: InstanceId,
    memory_mb: u64,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<MemorySettings, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    Ok(game.set_launcher_memory(&instance, memory_mb).await?)
}

#[tauri::command]
pub async fn memory_set_custom(
    instance: InstanceId,
    memory_mb: Option<u64>,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<MemorySettings, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    Ok(game.set_custom_memory(&instance, memory_mb).await?)
}

#[tauri::command]
pub async fn content_management_get(
    instance: InstanceId,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<bool, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    Ok(game.content_management(&instance).await)
}

#[tauri::command]
pub async fn content_management_set(
    instance: InstanceId,
    on: bool,
    instances: State<'_, Instances>,
    game: State<'_, Game>,
) -> Result<bool, GameFailure> {
    let instance = usable_instance(&instance, &instances).await?;
    Ok(game.set_content_management(&instance, on).await?)
}

#[tauri::command]
pub async fn parallel_downloads_get(
    game: State<'_, Game>,
) -> Result<ParallelDownloadsSetting, GameFailure> {
    Ok(game.parallel_downloads().await.into())
}

#[tauri::command]
pub async fn parallel_downloads_set(
    count: u32,
    game: State<'_, Game>,
    installers: State<'_, Installers>,
) -> Result<ParallelDownloadsSetting, GameFailure> {
    let stored = game
        .set_parallel_downloads(ParallelDownloads::nearest(count.into()))
        .await?;
    installers.set_parallel_downloads(stored);
    Ok(stored.into())
}

#[tauri::command]
pub async fn view_last_get(game: State<'_, Game>) -> Result<LastView, GameFailure> {
    Ok(game.last_view().await)
}

#[tauri::command]
pub async fn view_last_set(view: LastView, game: State<'_, Game>) -> Result<(), GameFailure> {
    Ok(game.set_last_view(view).await?)
}
