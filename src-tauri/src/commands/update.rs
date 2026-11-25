use std::{
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use launcher_core::{config, update::Pace};
use launcher_game::{Game, LauncherUpdates, Settings};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{
    error::{ShellError, ShellFailure},
    events::{self, EventName},
};

const CHECK_TIMEOUT: Duration = Duration::from_secs(5);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);
const PROGRESS_TOLD_EVERY: Duration = Duration::from_millis(100);

#[derive(Default)]
pub(crate) struct PendingUpdate(Mutex<Option<Update>>);

pub(crate) struct ShortcutStart(pub bool);

#[derive(Default)]
pub(crate) struct UpdateProgress(Mutex<Option<UpdateDownload>>);

#[derive(Debug, Clone, Copy, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub(crate) struct UpdateDownload {
    downloaded: u64,
    total: Option<u64>,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateOffer {
    version: String,
    required: bool,
    download_url: String,
    manual: bool,
    automatic: bool,
}

async fn find_update(app: &AppHandle) -> tauri_plugin_updater::Result<Option<Update>> {
    let Some(source) = config::update_source() else {
        return Ok(None);
    };
    let updater = app
        .updater_builder()
        .endpoints(vec![source.endpoint.parse()?])?
        .timeout(CHECK_TIMEOUT)
        .build()?;
    updater.check().await
}

fn is_manual() -> bool {
    use tauri::utils::{config::BundleType, platform::bundle_type};

    cfg!(target_os = "linux") && !matches!(bundle_type(), Some(BundleType::AppImage))
}

fn download_url(update: &Update, manual: bool) -> String {
    let url = update.download_url.to_string();
    if !manual {
        return url;
    }
    launcher_core::update::deb_next_to(&url).unwrap_or(url)
}

async fn installs_at_start(app: &AppHandle) -> bool {
    !app.state::<ShortcutStart>().0
        && app.state::<Arc<Settings>>().launcher_updates().await == LauncherUpdates::Automatic
}

fn installs_itself(installs_at_start: bool, required: bool, manual: bool, playing: bool) -> bool {
    installs_at_start && !required && !manual && !playing
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn set_progress(app: &AppHandle, progress: Option<UpdateDownload>) {
    *locked(&app.state::<UpdateProgress>().0) = progress;
}

struct Claimed<'a>(&'a AppHandle);

impl Drop for Claimed<'_> {
    fn drop(&mut self) {
        set_progress(self.0, None);
        events::tell(self.0, EventName::UpdateProgress, None::<UpdateDownload>);
    }
}

fn claim<U: Clone>(
    progress: &mut Option<UpdateDownload>,
    pending: Option<&U>,
    manual: bool,
) -> Result<U, ShellError> {
    if progress.is_some() {
        return Err(ShellError::UpdateRunning);
    }
    let update = pending.ok_or(ShellError::NoUpdate)?;
    if manual {
        return Err(ShellError::ManualUpdate);
    }
    *progress = Some(UpdateDownload {
        downloaded: 0,
        total: None,
    });
    Ok(update.clone())
}

#[tauri::command]
pub(crate) async fn update_check(app: AppHandle) -> Option<UpdateOffer> {
    let mut update = match find_update(&app).await {
        Ok(update) => update?,
        Err(error) => {
            log::warn!("update check failed: {error}");
            return None;
        }
    };
    update.timeout = Some(DOWNLOAD_TIMEOUT);
    let version = update.version.clone();
    let required = update.raw_json["required"].as_bool().unwrap_or(false);
    let manual = is_manual();
    let download_url = download_url(&update, manual);
    match (required, manual) {
        (true, false) => log::info!("version {version} is available and required"),
        (false, false) => log::info!("version {version} is available"),
        (_, true) => log::info!(
            "version {version} is available at {download_url}, this build does not replace itself"
        ),
    }
    let automatic = installs_itself(
        installs_at_start(&app).await,
        required,
        manual,
        app.state::<Game>().running().is_some(),
    );
    *locked(&app.state::<PendingUpdate>().0) = Some(update);
    Some(UpdateOffer {
        version,
        required,
        download_url,
        manual,
        automatic,
    })
}

#[tauri::command]
pub(crate) async fn update_at_start(app: AppHandle) -> bool {
    config::update_source().is_some() && installs_at_start(&app).await
}

#[tauri::command]
pub(crate) async fn update_install(app: AppHandle) -> Result<(), ShellFailure> {
    let update = {
        let progress = app.state::<UpdateProgress>();
        let pending = app.state::<PendingUpdate>();
        let mut progress = locked(&progress.0);
        let pending = locked(&pending.0);
        claim(&mut progress, pending.as_ref(), is_manual())?
    };
    let _claimed = Claimed(&app);
    let counted = Mutex::new((0u64, Pace::new(PROGRESS_TOLD_EVERY)));
    let on_chunk = |chunk: usize, total: Option<u64>| {
        let mut counted = locked(&counted);
        let (downloaded, pace) = &mut *counted;
        *downloaded += chunk as u64;
        let progress = Some(UpdateDownload {
            downloaded: *downloaded,
            total,
        });
        set_progress(&app, progress);
        let complete = total.is_some_and(|total| *downloaded >= total);
        if complete || pace.is_due(Instant::now()) {
            events::tell(&app, EventName::UpdateProgress, progress);
        }
    };
    update
        .download_and_install(on_chunk, || {})
        .await
        .map_err(ShellError::from)?;
    app.restart()
}

#[tauri::command]
pub(crate) fn update_progress(progress: State<'_, UpdateProgress>) -> Option<UpdateDownload> {
    *locked(&progress.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const AUTOMATIC: bool = false;

    #[test]
    fn an_update_installs_itself_only_when_chosen_optional_replaceable_and_no_game_runs() {
        assert!(installs_itself(true, false, false, false));
        assert!(!installs_itself(false, false, false, false));
        assert!(!installs_itself(true, true, false, false));
        assert!(!installs_itself(true, false, true, false));
        assert!(!installs_itself(true, false, false, true));
    }

    #[test]
    fn second_install_is_refused_while_the_first_downloads() {
        let mut progress = None;
        let pending = Some("1.2.3");

        let first = claim(&mut progress, pending.as_ref(), AUTOMATIC);
        let second = claim(&mut progress, pending.as_ref(), AUTOMATIC);

        assert_eq!(first.unwrap(), "1.2.3");
        assert!(
            matches!(second, Err(ShellError::UpdateRunning)),
            "{second:?}"
        );
        assert!(progress.is_some());
    }

    #[test]
    fn install_is_open_again_once_the_download_ended() {
        let mut progress = None;
        let pending = Some("1.2.3");
        claim(&mut progress, pending.as_ref(), AUTOMATIC).unwrap();

        progress = None;
        let again = claim(&mut progress, pending.as_ref(), AUTOMATIC);

        assert_eq!(again.unwrap(), "1.2.3");
    }

    #[test]
    fn nothing_pending_and_a_manual_update_are_told_apart_and_claim_nothing() {
        let mut progress = None;

        let none = claim(&mut progress, None::<&&str>, AUTOMATIC);
        let manual = claim(&mut progress, Some(&"1.2.3"), true);

        assert!(matches!(none, Err(ShellError::NoUpdate)), "{none:?}");
        assert!(
            matches!(manual, Err(ShellError::ManualUpdate)),
            "{manual:?}"
        );
        assert!(progress.is_none());
    }
}
