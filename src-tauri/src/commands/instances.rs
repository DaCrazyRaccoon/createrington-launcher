use std::{path::Path, sync::Arc};

use launcher_api::ProjectSource;
use launcher_content::Modrinth;
use launcher_core::startup::Startup;
use launcher_install::{
    InstallFailure, Installers, Instance, InstanceId, InstanceProject, Instances, LoaderKind,
    LoaderVersion, PackFilePreview,
};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use super::site_of;
use crate::error::{OpenFailure, ShellError};

#[tauri::command]
pub(crate) async fn instances_list(
    instances: State<'_, Instances>,
    startup: State<'_, Startup>,
) -> Result<Vec<Instance>, InstallFailure> {
    let listed = instances.list().await?;
    startup.instances_listed();
    Ok(listed)
}

#[tauri::command]
pub(crate) async fn instance_folder_open(
    instance: InstanceId,
    app: AppHandle,
    instances: State<'_, Instances>,
) -> Result<(), OpenFailure> {
    let instance = instances.find(&instance).await?;
    let folder = instance.folder();
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|error| ShellError::folder(folder.to_path_buf(), error))?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn instance_of_pack(
    slug: String,
    name: String,
    project: Option<InstanceProject>,
    instances: State<'_, Instances>,
) -> Result<Instance, InstallFailure> {
    Ok(instances.of_pack(&slug, &name, project).await?)
}

#[tauri::command]
pub(crate) async fn minecraft_versions(
    installers: State<'_, Installers>,
) -> Result<Vec<String>, InstallFailure> {
    Ok(installers.minecraft_versions().await?)
}

#[tauri::command]
pub(crate) async fn loader_versions(
    loader: LoaderKind,
    minecraft_version: String,
    installers: State<'_, Installers>,
) -> Result<Vec<LoaderVersion>, InstallFailure> {
    Ok(installers
        .loader_versions(loader, &minecraft_version)
        .await?)
}

#[tauri::command]
pub(crate) async fn instance_create_custom(
    name: String,
    minecraft_version: String,
    loader: Option<String>,
    installers: State<'_, Installers>,
) -> Result<Instance, InstallFailure> {
    Ok(installers
        .create_custom(&name, &minecraft_version, loader.as_deref())
        .await?)
}

#[tauri::command]
pub(crate) async fn instance_import_pack_file(
    path: String,
    app: AppHandle,
    installers: State<'_, Installers>,
    modrinth: State<'_, Arc<Modrinth>>,
) -> Result<Instance, InstallFailure> {
    let curseforge = site_of(&app, ProjectSource::Curseforge)?;
    Ok(installers
        .catalog()
        .import_pack_file(Path::new(&path), modrinth.inner().as_ref(), &curseforge)
        .await?)
}

#[tauri::command]
pub(crate) async fn pack_file_peek(
    path: String,
    installers: State<'_, Installers>,
) -> Result<PackFilePreview, InstallFailure> {
    Ok(installers
        .catalog()
        .peek_pack_file(Path::new(&path))
        .await?)
}
