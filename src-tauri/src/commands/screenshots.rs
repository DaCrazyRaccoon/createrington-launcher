use std::{io, path::PathBuf};

use launcher_install::{InstanceId, Instances};
use launcher_screenshots::{Screenshot, Screenshots, ScreenshotsError, ScreenshotsFailure};
use percent_encoding::percent_decode_str;
use serde::Serialize;
use tauri::{
    ipc::{InvokeBody, Request},
    AppHandle, Manager, State,
};
use tauri_plugin_opener::OpenerExt;

use crate::{
    error::{OpenFailure, ShellError},
    schemes::shot,
};

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub(crate) struct ScreenshotRow {
    #[serde(flatten)]
    screenshot: Screenshot,
    thumbnail_url: String,
    url: String,
}

fn screenshot_row(instance: &InstanceId, screenshot: Screenshot) -> ScreenshotRow {
    ScreenshotRow {
        thumbnail_url: shot::thumbnail_url(instance, &screenshot),
        url: shot::original_url(instance, &screenshot),
        screenshot,
    }
}

#[tauri::command]
pub(crate) async fn screenshots_list(
    instance: InstanceId,
    instances: State<'_, Instances>,
    screenshots: State<'_, Screenshots>,
) -> Result<Vec<ScreenshotRow>, ScreenshotsFailure> {
    let found = instances.find(&instance).await?;
    let listed = screenshots.list(&found).await?;
    Ok(listed
        .into_iter()
        .map(|screenshot| screenshot_row(&instance, screenshot))
        .collect())
}

#[tauri::command]
pub(crate) async fn screenshot_delete(
    instance: InstanceId,
    name: String,
    instances: State<'_, Instances>,
    screenshots: State<'_, Screenshots>,
) -> Result<(), ScreenshotsFailure> {
    let found = instances.find(&instance).await?;
    Ok(screenshots.delete(&found, &name).await?)
}

#[tauri::command]
pub(crate) async fn screenshot_copy(
    instance: InstanceId,
    name: String,
    instances: State<'_, Instances>,
    screenshots: State<'_, Screenshots>,
) -> Result<(), ScreenshotsFailure> {
    let found = instances.find(&instance).await?;
    Ok(screenshots.copy(&found, &name).await?)
}

#[tauri::command]
pub(crate) async fn screenshot_save(
    instance: InstanceId,
    name: String,
    image: String,
    instances: State<'_, Instances>,
    screenshots: State<'_, Screenshots>,
) -> Result<String, ScreenshotsFailure> {
    let found = instances.find(&instance).await?;
    Ok(screenshots.save(&found, &name, image).await?)
}

const VIDEO_NAME_HEADER: &str = "x-video-name";

fn videos_folder(app: &AppHandle) -> Result<PathBuf, ScreenshotsError> {
    app.path()
        .video_dir()
        .map_err(|error| ScreenshotsError::VideoSave(io::Error::other(error)))
}

#[tauri::command]
pub(crate) async fn video_save(
    request: Request<'_>,
    app: AppHandle,
) -> Result<String, ScreenshotsFailure> {
    let InvokeBody::Raw(video) = request.body() else {
        return Err(ScreenshotsError::Video.into());
    };
    let name = request
        .headers()
        .get(VIDEO_NAME_HEADER)
        .and_then(|value| value.to_str().ok())
        .map(|value| percent_decode_str(value).decode_utf8_lossy().into_owned())
        .ok_or(ScreenshotsError::Video)?;
    let video = video.clone();
    let folder = videos_folder(&app)?;
    Ok(launcher_screenshots::save_video(folder, &name, video).await?)
}

#[tauri::command]
pub(crate) async fn video_reveal(name: String, app: AppHandle) -> Result<(), OpenFailure> {
    let folder = videos_folder(&app)?;
    let path = launcher_screenshots::video_file(&folder, &name).await?;
    app.opener()
        .reveal_item_in_dir(&path)
        .map_err(|error| ShellError::folder(path, error))?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn screenshot_reveal(
    instance: InstanceId,
    name: String,
    app: AppHandle,
    instances: State<'_, Instances>,
    screenshots: State<'_, Screenshots>,
) -> Result<(), OpenFailure> {
    let found = instances.find(&instance).await?;
    let path = screenshots.file(&found, &name).await?;
    app.opener()
        .reveal_item_in_dir(&path)
        .map_err(|error| ShellError::folder(path, error))?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn screenshots_folder_open(
    instance: InstanceId,
    app: AppHandle,
    instances: State<'_, Instances>,
) -> Result<(), OpenFailure> {
    let found = instances.find(&instance).await?;
    let folder = Screenshots::folder_made(&found).await?;
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|error| ShellError::folder(folder, error))?;
    Ok(())
}
