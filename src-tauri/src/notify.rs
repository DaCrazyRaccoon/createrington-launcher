use launcher_game::{Game, Notice};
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

fn in_front(app: &AppHandle) -> bool {
    window::main(app)
        .and_then(|window| window.is_focused().ok())
        .unwrap_or(false)
}

pub async fn show(app: &AppHandle, notice: Notice, body: &str) {
    if !app.state::<Game>().notifications().await.on_desktop(notice) || in_front(app) {
        return;
    }
    let shown = app.notification().builder().title(TITLE).body(body).show();
    if let Err(error) = shown {
        log::warn!("could not show the notification: {error}");
    }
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
    let (notice, body) = match (result, purpose) {
        (Ok(_), _) => (Notice::Finished, format!("{name} is ready to play.")),
        (Err(_), Purpose::Install) => (Notice::Failure, format!("The install of {name} failed.")),
        (Err(_), Purpose::Repair) => (Notice::Failure, format!("The repair of {name} failed.")),
    };
    show(app, notice, &body).await;
}

pub async fn crashed(app: &AppHandle, name: &str) {
    show(app, Notice::Crash, &format!("{name} crashed.")).await;
}
