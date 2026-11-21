use std::path::PathBuf;

use launcher_core::causes::with_causes;
use launcher_install::{InstallError, Installers, Instance, InstanceId, Instances};
use std::collections::BTreeMap;

use launcher_schematics::{
    SaveAs, Schematic, SchematicBlock, SchematicView, Schematics, SchematicsError,
    SchematicsFailure, Swaps,
};
use serde::Serialize;
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use crate::{
    error::{OpenFailure, ShellError},
    schemes::schematic,
};

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub(crate) struct SchematicRow {
    #[serde(flatten)]
    schematic: Schematic,
    thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub(crate) struct SchematicViewRow {
    #[serde(flatten)]
    view: SchematicView,
    atlas_url: String,
}

fn schematic_row(instance: &InstanceId, schematic: Schematic) -> SchematicRow {
    SchematicRow {
        thumbnail_url: schematic
            .thumbnail
            .then(|| schematic::thumbnail_url(instance, &schematic)),
        schematic,
    }
}

async fn installed_minecraft(
    installers: &Installers,
    instance: &Instance,
) -> Result<Option<String>, InstallError> {
    let state = installers.of(instance).versions().installed_state().await?;
    Ok(state.game.map(|game| game.minecraft_version))
}

#[tauri::command]
pub(crate) async fn schematics_list(
    instance: InstanceId,
    instances: State<'_, Instances>,
    schematics: State<'_, Schematics>,
) -> Result<Vec<SchematicRow>, SchematicsFailure> {
    let found = instances.find(&instance).await?;
    Ok(schematics
        .list(&found)
        .await?
        .into_iter()
        .map(|schematic| schematic_row(&instance, schematic))
        .collect())
}

#[tauri::command]
pub(crate) async fn schematics_shown(
    instance: InstanceId,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    schematics: State<'_, Schematics>,
) -> Result<bool, SchematicsFailure> {
    let found = instances.find(&instance).await?;
    let version = match installed_minecraft(&installers, &found).await {
        Ok(version) => version,
        Err(error) => {
            log::warn!(
                "what {} has installed is not known, its schematics are shown as if nothing is: {}",
                found.name,
                with_causes(&error)
            );
            None
        }
    };
    Ok(schematics.is_shown(&found, version.as_deref()).await)
}

#[tauri::command]
pub(crate) async fn schematic_view(
    instance: InstanceId,
    file: String,
    swaps: Option<Swaps>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    schematics: State<'_, Schematics>,
) -> Result<SchematicViewRow, SchematicsFailure> {
    let found = instances.find(&instance).await?;
    let version = installed_minecraft(&installers, &found)
        .await?
        .ok_or(SchematicsError::NotInstalled)?;
    let view = schematics
        .view(&found, &file, &version, swaps.unwrap_or_default())
        .await?;
    Ok(SchematicViewRow {
        atlas_url: schematic::atlas_url(&instance, &view.atlas),
        view,
    })
}

#[tauri::command]
pub(crate) async fn schematic_blocks(
    instance: InstanceId,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    schematics: State<'_, Schematics>,
) -> Result<Vec<SchematicBlock>, SchematicsFailure> {
    let found = instances.find(&instance).await?;
    let version = installed_minecraft(&installers, &found)
        .await?
        .ok_or(SchematicsError::NotInstalled)?;
    Ok(schematics.blocks(&found, &version).await?)
}

#[tauri::command]
pub(crate) async fn schematic_block_icons(
    instance: InstanceId,
    blocks: Vec<String>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    schematics: State<'_, Schematics>,
) -> Result<BTreeMap<String, String>, SchematicsFailure> {
    let found = instances.find(&instance).await?;
    let version = installed_minecraft(&installers, &found)
        .await?
        .ok_or(SchematicsError::NotInstalled)?;
    Ok(schematics.block_icons(&found, &version, blocks).await?)
}

#[tauri::command]
pub(crate) async fn schematic_save(
    instance: InstanceId,
    file: String,
    swaps: Swaps,
    name: Option<String>,
    instances: State<'_, Instances>,
    schematics: State<'_, Schematics>,
) -> Result<String, SchematicsFailure> {
    let found = instances.find(&instance).await?;
    found.usable()?;
    let save_as = name.map_or(SaveAs::Overwrite, SaveAs::New);
    Ok(schematics.save(&found, &file, swaps, save_as).await?)
}

#[tauri::command]
pub(crate) async fn schematic_atlas(
    key: String,
    schematics: State<'_, Schematics>,
) -> Result<tauri::ipc::Response, SchematicsFailure> {
    match schematics.atlas(&key).await? {
        Some(bytes) => Ok(tauri::ipc::Response::new(bytes)),
        None => Err(SchematicsError::Read(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "the atlas is gone from the cache",
        ))
        .into()),
    }
}

#[tauri::command]
pub(crate) async fn schematic_mesh_data(
    key: String,
    schematics: State<'_, Schematics>,
) -> Result<tauri::ipc::Response, SchematicsFailure> {
    match schematics.mesh_data(&key).await? {
        Some(bytes) => Ok(tauri::ipc::Response::new(bytes)),
        None => Err(SchematicsError::Read(std::io::Error::new(
            std::io::ErrorKind::NotFound,
            "the mesh data is gone from the cache",
        ))
        .into()),
    }
}

#[tauri::command]
pub(crate) async fn schematic_thumbnail_keep(
    instance: InstanceId,
    file: String,
    bytes: u64,
    modified_at: u64,
    image: String,
    instances: State<'_, Instances>,
    schematics: State<'_, Schematics>,
) -> Result<(), SchematicsFailure> {
    let found = instances.find(&instance).await?;
    Ok(schematics
        .keep_thumbnail(&found, &file, bytes, modified_at, image)
        .await?)
}

#[tauri::command]
pub(crate) async fn schematics_import(
    instance: InstanceId,
    paths: Vec<PathBuf>,
    instances: State<'_, Instances>,
    schematics: State<'_, Schematics>,
) -> Result<Vec<String>, SchematicsFailure> {
    let found = instances.find(&instance).await?;
    found.usable()?;
    Ok(schematics.import(&found, paths).await?)
}

#[tauri::command]
pub(crate) async fn schematic_delete(
    instance: InstanceId,
    file: String,
    instances: State<'_, Instances>,
    schematics: State<'_, Schematics>,
) -> Result<(), SchematicsFailure> {
    let found = instances.find(&instance).await?;
    Ok(schematics.delete(&found, &file).await?)
}

#[tauri::command]
pub(crate) async fn schematic_reveal(
    instance: InstanceId,
    file: String,
    app: AppHandle,
    instances: State<'_, Instances>,
    schematics: State<'_, Schematics>,
) -> Result<(), OpenFailure> {
    let found = instances.find(&instance).await?;
    let path = schematics.file(&found, &file).await?;
    app.opener()
        .reveal_item_in_dir(&path)
        .map_err(|error| ShellError::folder(path, error))?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn schematics_folder_open(
    instance: InstanceId,
    app: AppHandle,
    instances: State<'_, Instances>,
) -> Result<(), OpenFailure> {
    let found = instances.find(&instance).await?;
    let folder = Schematics::folder_made(&found).await?;
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|error| ShellError::folder(folder, error))?;
    Ok(())
}
