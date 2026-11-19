use launcher_install::{
    DownloadEntry, DownloadItem, InstallError, InstallFailure, Installers, RunningDownloads,
};
use tauri::State;

#[tauri::command]
pub(crate) fn downloads_running(installers: State<'_, Installers>) -> RunningDownloads {
    installers.downloads()
}

#[tauri::command]
pub(crate) async fn downloads_history(
    installers: State<'_, Installers>,
) -> Result<Vec<DownloadEntry>, InstallFailure> {
    let entries = installers
        .history()
        .entries()
        .await
        .inspect_err(|error| log::warn!("could not read the download history: {error}"))
        .map_err(InstallError::History)?;
    Ok(entries)
}

#[tauri::command]
pub(crate) async fn downloads_forget(
    ids: Vec<i64>,
    installers: State<'_, Installers>,
) -> Result<(), InstallFailure> {
    installers
        .history()
        .forget(ids)
        .await
        .inspect_err(|error| log::warn!("could not take downloads off the history: {error}"))
        .map_err(InstallError::History)?;
    Ok(())
}

#[tauri::command]
pub(crate) async fn downloads_dropped(
    item: DownloadItem,
    installers: State<'_, Installers>,
) -> Result<(), InstallFailure> {
    installers.history().never_started(item).await;
    Ok(())
}
