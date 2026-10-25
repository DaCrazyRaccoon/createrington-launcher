use launcher_install::{
    DownloadEntry, DownloadItem, InstallError, InstallFailure, Installers, RunningDownload,
};
use serde::Serialize;
use tauri::State;

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct RunningDownloads {
    runs: Vec<RunningDownload>,
    revision: u64,
}

#[tauri::command]
pub fn downloads_running(installers: State<'_, Installers>) -> RunningDownloads {
    RunningDownloads {
        runs: installers.running(),
        revision: installers.history().revision(),
    }
}

#[tauri::command]
pub async fn downloads_history(
    installers: State<'_, Installers>,
) -> Result<Vec<DownloadEntry>, InstallFailure> {
    let entries = installers
        .history()
        .entries()
        .await
        .inspect_err(|error| log::warn!("could not read the download history: {error}"))
        .map_err(InstallError::from)?;
    Ok(entries)
}

#[tauri::command]
pub async fn downloads_forget(
    ids: Vec<i64>,
    installers: State<'_, Installers>,
) -> Result<(), InstallFailure> {
    installers
        .history()
        .forget(ids)
        .await
        .inspect_err(|error| log::warn!("could not take downloads off the history: {error}"))
        .map_err(InstallError::from)?;
    Ok(())
}

#[tauri::command]
pub async fn downloads_dropped(
    item: DownloadItem,
    installers: State<'_, Installers>,
) -> Result<(), InstallFailure> {
    installers.history().never_started(item).await;
    Ok(())
}
