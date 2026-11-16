use std::io;

use launcher_api::PackOffer;
use launcher_auth::Auth;
use launcher_game::Game;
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

async fn offers(auth: &Auth) -> Vec<PackOffer> {
    auth.packs().await.unwrap_or_else(|error| {
        log::warn!("the app's packs are not known, no instance is taken for one: {error}");
        Vec::new()
    })
}

async fn found(launcher: Launcher, folder: &str, auth: &Auth) -> Result<Found, ImportError> {
    launcher_import::find(&roots(launcher)?, launcher, folder, &offers(auth).await).await
}

#[tauri::command]
pub(crate) async fn import_scan(
    launcher: Launcher,
    auth: State<'_, Auth>,
) -> Result<Scan, ImportFailure> {
    Ok(launcher_import::scan(&roots(launcher)?, launcher, &offers(&auth).await).await?)
}

#[tauri::command]
pub(crate) async fn import_holdings(
    launcher: Launcher,
    folder: String,
    auth: State<'_, Auth>,
) -> Result<Vec<Holding>, ImportFailure> {
    let found = found(launcher, &folder, &auth).await?;
    let held = tokio::task::spawn_blocking(move || launcher_import::holdings(&found))
        .await
        .map_err(io::Error::other)
        .and_then(|held| held)
        .map_err(|source| ImportError::Unreadable { launcher, source })?;
    Ok(held)
}

#[tauri::command]
pub(crate) async fn import_sizes(
    launcher: Launcher,
    folder: String,
    auth: State<'_, Auth>,
) -> Result<Vec<KindSize>, ImportFailure> {
    let found = found(launcher, &folder, &auth).await?;
    let sizes = tokio::task::spawn_blocking(move || {
        launcher_import::holdings(&found).map(|held| launcher_import::sizes(&found, &held))
    })
    .await
    .map_err(io::Error::other)
    .and_then(|sizes| sizes)
    .map_err(|source| ImportError::Unreadable { launcher, source })?;
    Ok(sizes)
}

#[tauri::command]
pub(crate) async fn import_start(
    launcher: Launcher,
    folder: String,
    kinds: Vec<Kind>,
    app: AppHandle,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<Started, ImportFailure> {
    if game.is_any_running() {
        return Err(InstallError::GameRunning.into());
    }
    let offers = offers(app.state::<Auth>().inner()).await;
    let found = launcher_import::find(&roots(launcher)?, launcher, &folder, &offers).await?;
    let started =
        launcher_import::start(&installers, &instances, &found, &kinds, &offers, |source| {
            site_of(&app, source)
        })
        .await?;
    if let Some(memory_mb) = found.memory_mb.filter(|_| kinds.contains(&Kind::Memory)) {
        if let Err(error) = game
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
