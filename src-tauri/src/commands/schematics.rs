use std::path::PathBuf;

use launcher_install::{Installers, Instance, InstanceId, Instances};
use launcher_schematics::{
    Schematic, SchematicView, Schematics, SchematicsError, SchematicsFailure,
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
pub struct SchematicRow {
    #[serde(flatten)]
    schematic: Schematic,
    thumbnail_url: Option<String>,
}

fn schematic_row(instance: &InstanceId, schematic: Schematic) -> SchematicRow {
    SchematicRow {
        thumbnail_url: schematic
            .thumbnail
            .then(|| schematic::thumbnail_url(instance, &schematic)),
        schematic,
    }
}

async fn installed_minecraft(installers: &Installers, instance: &Instance) -> Option<String> {
    let state = installers
        .of(instance)
        .versions()
        .installed_state()
        .await
        .ok()?;
    state.game.map(|game| game.minecraft_version)
}

#[tauri::command]
pub async fn schematics_list(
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
pub async fn schematics_shown(
    instance: InstanceId,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    schematics: State<'_, Schematics>,
) -> Result<bool, SchematicsFailure> {
    let found = instances.find(&instance).await?;
    let version = installed_minecraft(&installers, &found).await;
    Ok(schematics.shown(&found, version.as_deref()).await)
}

#[tauri::command]
pub async fn schematic_view(
    instance: InstanceId,
    file: String,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    schematics: State<'_, Schematics>,
) -> Result<SchematicView, SchematicsFailure> {
    let found = instances.find(&instance).await?;
    let version = installed_minecraft(&installers, &found)
        .await
        .ok_or(SchematicsError::NotInstalled)?;
    let mut view = schematics.view(&found, &file, &version).await?;
    view.atlas = schematic::atlas_url(&instance, &view.atlas);
    Ok(view)
}

#[tauri::command]
pub async fn schematic_thumbnail_keep(
    instance: InstanceId,
    file: String,
    image: String,
    instances: State<'_, Instances>,
    schematics: State<'_, Schematics>,
) -> Result<(), SchematicsFailure> {
    let found = instances.find(&instance).await?;
    Ok(schematics.keep_thumbnail(&found, &file, image).await?)
}

#[tauri::command]
pub async fn schematics_import(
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
pub async fn schematic_delete(
    instance: InstanceId,
    file: String,
    instances: State<'_, Instances>,
    schematics: State<'_, Schematics>,
) -> Result<(), SchematicsFailure> {
    let found = instances.find(&instance).await?;
    Ok(schematics.delete(&found, &file).await?)
}

#[tauri::command]
pub async fn schematic_reveal(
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
pub async fn schematics_folder_open(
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
