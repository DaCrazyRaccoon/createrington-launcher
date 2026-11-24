use std::{io, sync::Arc};

use launcher_game::{Game, Settings};
use launcher_import::{
    Found, Holding, ImportError, ImportFailure, Kind, KindSize, Launcher, Roots, Scan, Started,
};
use launcher_install::{InstallError, Installers, InstanceId, Instances};
use tauri::{AppHandle, Manager, State};

use super::{instance_if_not_running, site_of};

fn roots(launcher: Launcher) -> Result<Roots, ImportError> {
    Roots::of_user().ok_or_else(|| ImportError::Unreadable {
        launcher,
        source: io::Error::other("the user's folders are not known"),
    })
}

async fn found(launcher: Launcher, folder: &str) -> Result<Found, ImportError> {
    launcher_import::find(&roots(launcher)?, launcher, folder).await
}

#[tauri::command]
pub(crate) async fn import_scan(launcher: Launcher) -> Result<Scan, ImportFailure> {
    Ok(launcher_import::scan(&roots(launcher)?, launcher).await?)
}

#[tauri::command]
pub(crate) async fn import_holdings(
    launcher: Launcher,
    folder: String,
) -> Result<Vec<Holding>, ImportFailure> {
    let found = found(launcher, &folder).await?;
    Ok(launcher_import::holdings(&found).await?)
}

#[tauri::command]
pub(crate) async fn import_sizes(
    launcher: Launcher,
    folder: String,
) -> Result<Vec<KindSize>, ImportFailure> {
    let found = found(launcher, &folder).await?;
    Ok(launcher_import::sizes(&found).await?)
}

#[tauri::command]
pub(crate) async fn import_start(
    launcher: Launcher,
    folder: String,
    kinds: Vec<Kind>,
    app: AppHandle,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<Started, ImportFailure> {
    if game.is_any_running() {
        return Err(InstallError::GameRunning.into());
    }
    let found = found(launcher, &folder).await?;
    let started =
        launcher_import::start(&installers, &found, &kinds, |source| site_of(&app, source)).await?;
    if let Some(memory_mb) = found.memory_mb.filter(|_| kinds.contains(&Kind::Memory)) {
        if let Err(error) = app
            .state::<Arc<Settings>>()
            .set_custom_memory(&started.instance, Some(memory_mb))
            .await
        {
            log::warn!("the memory setting did not come along: {error}");
        }
    }
    Ok(started)
}

#[tauri::command]
pub(crate) async fn import_carry(
    instance: InstanceId,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<(), ImportFailure> {
    let instance = instance_if_not_running(&instance, &instances, &game).await?;
    Ok(installers.of(&instance).carrying().run().await?)
}
