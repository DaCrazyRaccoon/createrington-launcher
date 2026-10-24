use std::{path::Path, sync::Arc};

use launcher_api::ProjectSource;
use launcher_auth::Auth;
use launcher_content::Modrinth;
use launcher_install::{
    InstallError, InstallFailure, Installers, Instance, InstanceId, Instances, LoaderKind,
    LoaderVersion, PackFilePreview,
};
use tauri::{AppHandle, State};
use tauri_plugin_opener::OpenerExt;

use super::site_of;
use crate::error::{OpenFailure, ShellError};

#[tauri::command]
pub async fn instances_list(
    instances: State<'_, Instances>,
) -> Result<Vec<Instance>, InstallFailure> {
    Ok(instances.list().await?)
}

#[tauri::command]
pub async fn instance_folder_open(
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
pub async fn instance_of_pack(
    slug: String,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
) -> Result<Instance, InstallFailure> {
    let offers = auth.packs().await.map_err(InstallError::from)?;
    let offer = offers
        .into_iter()
        .find(|offer| offer.slug == slug)
        .ok_or(InstallError::PackGone)?;
    let project = offer.latest.as_ref().and_then(|pack| pack.project.as_ref());
    Ok(instances.of_pack(&offer.slug, &offer.name, project).await?)
}

#[tauri::command]
pub async fn minecraft_versions(
    installers: State<'_, Installers>,
) -> Result<Vec<String>, InstallFailure> {
    Ok(installers.minecraft_versions().await?)
}

#[tauri::command]
pub async fn loader_versions(
    loader: LoaderKind,
    minecraft_version: String,
    installers: State<'_, Installers>,
) -> Result<Vec<LoaderVersion>, InstallFailure> {
    Ok(installers
        .loader_versions(loader, &minecraft_version)
        .await?)
}

#[tauri::command]
pub async fn instance_create_custom(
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
pub async fn instance_import_pack_file(
    path: String,
    app: AppHandle,
    installers: State<'_, Installers>,
    modrinth: State<'_, Arc<Modrinth>>,
) -> Result<Instance, InstallFailure> {
    let curseforge = site_of(&app, ProjectSource::Curseforge)?;
    Ok(installers
        .import_pack_file(Path::new(&path), modrinth.inner().as_ref(), &curseforge)
        .await?)
}

#[tauri::command]
pub async fn pack_file_peek(
    path: String,
    installers: State<'_, Installers>,
) -> Result<PackFilePreview, InstallFailure> {
    Ok(installers.peek_pack_file(Path::new(&path)).await?)
}
