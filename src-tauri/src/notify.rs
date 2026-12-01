use std::sync::Arc;

use launcher_game::{Notice, Settings};
use launcher_install::{InstallError, InstallFailureKind, InstallOutcome};
use tauri::{AppHandle, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::window;

const TITLE: &str = "Createrington Launcher";

#[derive(Clone, Copy)]
pub(crate) enum Purpose {
    Install,
    Repair,
}

fn was_refused(error: &InstallError) -> bool {
    matches!(
        error.kind(),
        InstallFailureKind::InProgress
            | InstallFailureKind::Cancelled
            | InstallFailureKind::GameRunning
            | InstallFailureKind::Repairing
            | InstallFailureKind::Stopped
    )
}

pub(crate) fn is_in_front(app: &AppHandle) -> bool {
    window::main(app)
        .and_then(|window| window.is_focused().ok())
        .unwrap_or(false)
}

pub(crate) async fn show(app: &AppHandle, notice: Notice, body: &str) {
    send(app, notice, body, is_in_front(app)).await;
}

async fn send(app: &AppHandle, notice: Notice, body: &str, in_front: bool) {
    if in_front
        || !app
            .state::<Arc<Settings>>()
            .notifications()
            .await
            .shows_on_desktop(notice)
    {
        return;
    }
    // Only Linux reads the body as markup: Windows would show an escaped one as it is.
    let body = match cfg!(target_os = "linux") {
        true => escaped(body),
        false => body.to_owned(),
    };
    let shown = app.notification().builder().title(TITLE).body(body).show();
    if let Err(error) = shown {
        log::warn!("could not show the notification: {error}");
    }
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

pub(crate) async fn install_done(
    app: &AppHandle,
    name: &str,
    purpose: Purpose,
    result: &Result<InstallOutcome, InstallError>,
) {
    if matches!(result, Err(error) if was_refused(error)) {
        return;
    }
    let (notice, body) = match (result, purpose) {
        (Ok(_), _) => (Notice::Finished, format!("{name} is ready to play.")),
        (Err(_), Purpose::Install) => (Notice::Failure, format!("Could not install {name}.")),
        (Err(_), Purpose::Repair) => (Notice::Failure, format!("Could not repair {name}.")),
    };
    show(app, notice, &body).await;
}

pub(crate) async fn crashed(app: &AppHandle, name: &str, was_in_front: bool) {
    send(
        app,
        Notice::Crash,
        &format!("{name} crashed."),
        was_in_front,
    )
    .await;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_is_escaped_so_that_no_desktop_reads_it_as_markup() {
        assert_eq!(
            escaped("<b>Above</b> & Beyond is ready to play."),
            "&lt;b&gt;Above&lt;/b&gt; &amp; Beyond is ready to play."
        );
        assert_eq!(escaped("R&amp;D"), "R&amp;amp;D");
        assert_eq!(escaped("Tom's \"Pack\""), "Tom's \"Pack\"");
    }
}
