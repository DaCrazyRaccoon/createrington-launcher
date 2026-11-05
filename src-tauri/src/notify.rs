use launcher_game::Game;
use launcher_install::{InstallError, InstallOutcome};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::window;

const TITLE: &str = "Createrington Launcher";

pub async fn install_done(
    app: &AppHandle,
    name: &str,
    result: &Result<InstallOutcome, InstallError>,
) {
    if matches!(result, Err(InstallError::Cancelled)) {
        return;
    }
    if !app.state::<Game>().install_notifications().await {
        return;
    }
    let minimised = window::main(app)
        .and_then(|window| window.is_minimized().ok())
        .unwrap_or(false);
    if !minimised {
        return;
    }
    let body = match result {
        Ok(_) => format!("{name} is ready to play."),
        Err(_) => format!("{name} could not be installed."),
    };
    let shown = app.notification().builder().title(TITLE).body(body).show();
    if let Err(error) = shown {
        log::warn!("could not show the notification: {error}");
    }
}
