use launcher_auth::Auth;
use launcher_game::Game;
use launcher_install::{Installers, RunsChange};
use serde::Serialize;
use tauri::{async_runtime::spawn, AppHandle, Emitter, Manager};
use tokio::sync::watch;

pub(crate) const INSTALL_STATUS: &str = "install-status";
pub(crate) const DOWNLOADS_RUNNING: &str = "downloads-running";
pub(crate) const GAME_RUNNING: &str = "game-running";
pub(crate) const SIGN_IN_STEP: &str = "sign-in-step";
pub(crate) const UPDATE_PROGRESS: &str = "update-progress";

pub(crate) fn tell<T: Serialize + Clone>(app: &AppHandle, event: &str, payload: T) {
    if let Err(error) = app.emit(event, payload) {
        log::warn!("the window could not be told about {event}: {error}");
    }
}

async fn forward<T>(app: AppHandle, event: &'static str, mut changes: watch::Receiver<T>)
where
    T: Serialize + Clone + Send + Sync,
{
    while changes.changed().await.is_ok() {
        let now = changes.borrow_and_update().clone();
        tell(&app, event, now);
    }
}

pub(crate) fn start(app: &AppHandle) {
    spawn(forward(
        app.clone(),
        SIGN_IN_STEP,
        app.state::<Auth>().step_changes(),
    ));
    spawn(forward(
        app.clone(),
        GAME_RUNNING,
        app.state::<Game>().running_changes(),
    ));
    let app = app.clone();
    spawn(async move {
        let installers = app.state::<Installers>();
        let told = |change| match change {
            RunsChange::Status(status) => tell(&app, INSTALL_STATUS, status),
            RunsChange::Downloads(downloads) => tell(&app, DOWNLOADS_RUNNING, downloads),
        };
        installers.follow(told).await;
    });
}
