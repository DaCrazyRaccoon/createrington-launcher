use std::sync::{Mutex, PoisonError};

use launcher_core::{
    config::{self, LauncherInfo},
    crash::LastCrash,
    link,
    notes::{self, ReleaseNotes},
};
use launcher_game::{LogShare, UiReport};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_opener::OpenerExt;

use crate::{
    error::{ShellError, ShellFailure},
    window,
};

pub struct PendingCrash(Mutex<Option<LastCrash>>);

impl PendingCrash {
    pub fn new(crash: Option<LastCrash>) -> Self {
        Self(Mutex::new(crash))
    }
}

#[tauri::command]
pub fn crash_last_take(pending: State<'_, PendingCrash>) -> Option<LastCrash> {
    pending
        .0
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .take()
}

#[tauri::command]
pub fn launcher_info() -> LauncherInfo {
    config::launcher_info()
}

#[tauri::command]
pub fn apply_open(app: AppHandle) -> Result<(), ShellFailure> {
    app.opener()
        .open_url(config::apply_url(), None::<&str>)
        .map_err(ShellError::browser)?;
    Ok(())
}

#[tauri::command]
pub fn link_open(app: AppHandle, url: String) -> Result<(), ShellFailure> {
    if !link::is_web_link(&url) {
        return Err(ShellError::NotAWebLink.into());
    }
    app.opener()
        .open_url(&url, None::<&str>)
        .map_err(ShellError::browser)?;
    Ok(())
}

#[tauri::command]
pub async fn release_notes(app: AppHandle) -> Result<ReleaseNotes, ShellFailure> {
    let dir = window::layout(&app).map_err(ShellError::from)?.data();
    let load = move || notes::load(&dir, config::launcher_info().version);
    let loaded = tauri::async_runtime::spawn_blocking(load)
        .await
        .map_err(ShellError::from)?;
    Ok(loaded)
}

#[tauri::command]
pub async fn release_notes_seen(app: AppHandle) -> Result<(), ShellFailure> {
    let dir = window::layout(&app).map_err(ShellError::from)?.data();
    let mark = move || notes::mark_seen(&dir, config::launcher_info().version);
    tauri::async_runtime::spawn_blocking(mark)
        .await
        .map_err(ShellError::from)?
        .map_err(ShellError::Notes)?;
    Ok(())
}

#[tauri::command]
pub fn window_show(app: AppHandle) {
    window::show_main(&app);
}

#[tauri::command]
pub fn log_frontend(share: State<'_, LogShare>, report: UiReport) {
    report.write(&share);
}

#[tauri::command]
pub fn logs_open(app: AppHandle) -> Result<(), ShellFailure> {
    let folder = app.path().app_log_dir().map_err(ShellError::from)?;
    app.opener()
        .open_path(folder.to_string_lossy(), None::<&str>)
        .map_err(|error| ShellError::folder(folder.clone(), error))?;
    Ok(())
}
