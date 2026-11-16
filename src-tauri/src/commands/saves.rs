use std::collections::BTreeMap;

use launcher_game::Game;
use launcher_install::{InstanceId, Instances};
use launcher_saves::{Backup, Restore, Saves, SavesFailure, World};
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::{
    error::{OpenFailure, ShellError},
    schemes::world,
};

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub(crate) struct WorldRow {
    #[serde(flatten)]
    world: World,
    icon_url: Option<String>,
}

#[tauri::command]
pub(crate) async fn saves_list(
    instance: InstanceId,
    instances: State<'_, Instances>,
    saves: State<'_, Saves>,
    game: State<'_, Game>,
) -> Result<Vec<WorldRow>, SavesFailure> {
    let found = instances.find(&instance).await?;
    let listed = saves.list(&found, game.is_running(&instance)).await?;
    Ok(listed
        .into_iter()
        .map(|world| WorldRow {
            icon_url: world
                .icon_at
                .map(|at| world::icon_url(&instance, &world.folder, at)),
            world,
        })
        .collect())
}

#[tauri::command]
pub(crate) async fn saves_sizes(
    instance: InstanceId,
    instances: State<'_, Instances>,
    saves: State<'_, Saves>,
) -> Result<BTreeMap<String, u64>, SavesFailure> {
    let found = instances.find(&instance).await?;
    Ok(saves.sizes(&found).await?)
}

#[tauri::command]
pub(crate) async fn saves_backups(
    instance: InstanceId,
    instances: State<'_, Instances>,
    saves: State<'_, Saves>,
) -> Result<Vec<Backup>, SavesFailure> {
    let found = instances.find(&instance).await?;
    Ok(saves.backups(&found).await?)
}

#[tauri::command]
pub(crate) async fn save_back_up(
    instance: InstanceId,
    folder: String,
    instances: State<'_, Instances>,
    saves: State<'_, Saves>,
    game: State<'_, Game>,
) -> Result<Backup, SavesFailure> {
    let found = instances.find(&instance).await?;
    Ok(saves
        .back_up(&found, &folder, || game.is_running(&instance))
        .await?)
}

#[tauri::command]
pub(crate) async fn save_restore(
    instance: InstanceId,
    file: String,
    how: Restore,
    instances: State<'_, Instances>,
    saves: State<'_, Saves>,
    game: State<'_, Game>,
) -> Result<String, SavesFailure> {
    let found = instances.find(&instance).await?;
    Ok(saves
        .restore(&found, &file, how, || game.is_running(&instance))
        .await?)
}

#[tauri::command]
pub(crate) async fn save_duplicate(
    instance: InstanceId,
    folder: String,
    instances: State<'_, Instances>,
    saves: State<'_, Saves>,
    game: State<'_, Game>,
) -> Result<String, SavesFailure> {
    let found = instances.find(&instance).await?;
    Ok(saves
        .duplicate(&found, &folder, || game.is_running(&instance))
        .await?)
}

#[tauri::command]
pub(crate) async fn save_rename(
    instance: InstanceId,
    folder: String,
    name: String,
    instances: State<'_, Instances>,
    saves: State<'_, Saves>,
    game: State<'_, Game>,
) -> Result<(), SavesFailure> {
    let found = instances.find(&instance).await?;
    Ok(saves
        .rename(&found, &folder, &name, || game.is_running(&instance))
        .await?)
}

#[tauri::command]
pub(crate) async fn save_delete(
    instance: InstanceId,
    folder: String,
    instances: State<'_, Instances>,
    saves: State<'_, Saves>,
    game: State<'_, Game>,
) -> Result<(), SavesFailure> {
    let found = instances.find(&instance).await?;
    Ok(saves
        .delete(&found, &folder, || game.is_running(&instance))
        .await?)
}

#[tauri::command]
pub(crate) async fn save_backup_delete(
    instance: InstanceId,
    file: String,
    instances: State<'_, Instances>,
    saves: State<'_, Saves>,
) -> Result<(), SavesFailure> {
    let found = instances.find(&instance).await?;
    Ok(saves.delete_backup(&found, &file).await?)
}

#[tauri::command]
pub(crate) async fn save_folder_open(
    instance: InstanceId,
    folder: String,
    app: AppHandle,
    instances: State<'_, Instances>,
    saves: State<'_, Saves>,
) -> Result<(), OpenFailure> {
    let found = instances.find(&instance).await?;
    let path = saves.world(&found, &folder).await?;
    app.opener()
        .open_path(path.to_string_lossy(), None::<&str>)
        .map_err(|error| ShellError::folder(path, error))?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn save_backup_reveal(
    instance: InstanceId,
    file: String,
    app: AppHandle,
    instances: State<'_, Instances>,
    saves: State<'_, Saves>,
) -> Result<(), OpenFailure> {
    let found = instances.find(&instance).await?;
    let path = saves.backup_file(&found, &file).await?;
    app.opener()
        .reveal_item_in_dir(&path)
        .map_err(|error| ShellError::folder(path, error))?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn saves_folder_open(
    instance: InstanceId,
    backups: bool,
    app: AppHandle,
    instances: State<'_, Instances>,
) -> Result<(), OpenFailure> {
    let found = instances.find(&instance).await?;
    let folder = Saves::folder_made(&found, backups).await?;
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|error| ShellError::folder(folder, error))?;
    Ok(())
}
