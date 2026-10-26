use launcher_auth::Auth;
use launcher_game::Game;
use launcher_install::{
    InstallError, InstallFailure, InstallOutcome, InstallStatus, Installers, InstanceId, Instances,
};
use tauri::{AppHandle, State};

use super::{all_at_rest, instance_at_rest, tidy_shared};

#[tauri::command]
pub async fn install_start(
    instance: InstanceId,
    app: AppHandle,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<InstallOutcome, InstallFailure> {
    let instance = instance_at_rest(&instance, &instances, &game).await?;
    let outcome = installers
        .of(&instance)
        .modpack()
        .install(auth.inner())
        .await?;
    tidy_shared(&app);
    Ok(outcome)
}

#[tauri::command]
pub async fn install_release(
    instance: InstanceId,
    version: String,
    app: AppHandle,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<InstallOutcome, InstallFailure> {
    let instance = instance_at_rest(&instance, &instances, &game).await?;
    let installer = installers.of(&instance);
    let outcome = installer
        .modpack()
        .install_release(auth.inner(), &version)
        .await?;
    tidy_shared(&app);
    Ok(outcome)
}

#[tauri::command]
pub async fn install_newest(
    instance: InstanceId,
    app: AppHandle,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<InstallOutcome, InstallFailure> {
    let instance = instance_at_rest(&instance, &instances, &game).await?;
    let outcome = installers
        .of(&instance)
        .modpack()
        .install_newest(auth.inner())
        .await?;
    tidy_shared(&app);
    Ok(outcome)
}

#[tauri::command]
pub async fn install_repair(
    instance: InstanceId,
    auth: State<'_, Auth>,
    instances: State<'_, Instances>,
    installers: State<'_, Installers>,
    game: State<'_, Game>,
) -> Result<InstallOutcome, InstallFailure> {
    let instance = all_at_rest(&instance, &instances, &game).await?;
    let no_game = || match game.is_any_running() {
        true => Err(InstallError::GameRunning),
        false => Ok(()),
    };
    Ok(installers
        .of(&instance)
        .modpack()
        .repair_when(auth.inner(), no_game)
        .await?)
}

#[tauri::command]
pub fn install_cancel(instance: InstanceId, installers: State<'_, Installers>) -> bool {
    installers.cancel(&instance)
}

#[tauri::command]
pub fn install_status(instance: InstanceId, installers: State<'_, Installers>) -> InstallStatus {
    installers.status(&instance)
}
