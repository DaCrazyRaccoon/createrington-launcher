use launcher_game::Game;
use launcher_install::{InstallError, InstallFailureKind, InstallOutcome};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::window;

const TITLE: &str = "Createrington Launcher";

#[derive(Clone, Copy)]
pub enum Purpose {
    Install,
    Repair,
}

fn refused(error: &InstallError) -> bool {
    matches!(
        error.kind(),
        InstallFailureKind::InProgress
            | InstallFailureKind::Cancelled
            | InstallFailureKind::GameRunning
            | InstallFailureKind::Repairing
            | InstallFailureKind::Stopped
    )
}

pub async fn install_done(
    app: &AppHandle,
    name: &str,
    purpose: Purpose,
    result: &Result<InstallOutcome, InstallError>,
) {
    if matches!(result, Err(error) if refused(error)) {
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
    let body = match (result, purpose) {
        (Ok(_), _) => format!("{name} is ready to play."),
        (Err(_), Purpose::Install) => format!("The install of {name} failed."),
        (Err(_), Purpose::Repair) => format!("The repair of {name} failed."),
    };
    let shown = app.notification().builder().title(TITLE).body(body).show();
    if let Err(error) = shown {
        log::warn!("could not show the notification: {error}");
    }
}
