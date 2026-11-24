use std::{io, sync::Arc};

use launcher_api::PackOffer;
use launcher_auth::Auth;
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

async fn offers(auth: &Auth) -> Vec<PackOffer> {
    auth.packs().await.unwrap_or_else(|error| {
        log::warn!("the app's packs are not known, no instance is taken for one: {error}");
        Vec::new()
    })
}

async fn found(launcher: Launcher, folder: &str, app: &AppHandle) -> Result<Found, ImportError> {
    let offers = offers(app.state::<Auth>().inner()).await;
    let (installers, instances) = (app.state::<Installers>(), app.state::<Instances>());
    let roots = roots(launcher)?;
    launcher_import::find(&roots, launcher, folder, &offers, &installers, &instances).await
}

#[tauri::command]
pub(crate) async fn import_scan(
    launcher: Launcher,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
) -> Result<Scan, ImportFailure> {
    let offers = offers(&auth).await;
    let roots = roots(launcher)?;
    Ok(launcher_import::scan(&roots, launcher, &offers, &installers, &instances).await?)
}

#[tauri::command]
pub(crate) async fn import_holdings(
    launcher: Launcher,
    folder: String,
    app: AppHandle,
) -> Result<Vec<Holding>, ImportFailure> {
    let found = found(launcher, &folder, &app).await?;
    Ok(launcher_import::holdings(&found).await?)
}

#[tauri::command]
pub(crate) async fn import_sizes(
    launcher: Launcher,
    folder: String,
    app: AppHandle,
) -> Result<Vec<KindSize>, ImportFailure> {
    let found = found(launcher, &folder, &app).await?;
    Ok(launcher_import::sizes(&found).await?)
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
    let roots = roots(launcher)?;
    let found =
        launcher_import::find(&roots, launcher, &folder, &offers, &installers, &instances).await?;
    let started =
        launcher_import::start(&installers, &instances, &found, &kinds, &offers, |source| {
            site_of(&app, source)
        })
        .await?;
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
