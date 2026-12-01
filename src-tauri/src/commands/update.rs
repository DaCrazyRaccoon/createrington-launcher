use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    time::{Duration, Instant},
};

use launcher_core::{
    causes::with_causes,
    config, files,
    update::{self, Downloading, Pace, Package},
};
use launcher_game::{Game, LauncherUpdates, Settings};
use serde::Serialize;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{
    error::{ShellError, ShellFailure},
    events::{self, EventName},
    open,
};

const CHECK_TIMEOUT: Duration = Duration::from_secs(5);
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(600);
const STALL_TIMEOUT: Duration = Duration::from_secs(30);
const PROGRESS_TOLD_EVERY: Duration = Duration::from_millis(100);

#[derive(Default)]
pub(crate) struct PendingUpdate(Mutex<Option<Update>>);

pub(crate) struct ShortcutStart(pub bool);

#[derive(Default)]
pub(crate) struct UpdateProgress(Mutex<Option<UpdateDownload>>);

#[derive(Default)]
pub(crate) struct RunningUpdate(Mutex<Option<Arc<Downloading>>>);

/// Whether an update is replacing the launcher right now. Asked for a game after it counts as running, and set before `update_install` asks whether a game runs, so of the two that start in the same moment one always loses.
#[derive(Default)]
pub(crate) struct Replacing(AtomicBool);

struct ReplacingNow<'a>(&'a Replacing);

impl Replacing {
    fn begin(&self, is_any_running: impl FnOnce() -> bool) -> Result<ReplacingNow<'_>, ShellError> {
        self.0.store(true, Ordering::SeqCst);
        let now = ReplacingNow(self);
        match is_any_running() {
            true => Err(ShellError::UpdateGameRunning),
            false => Ok(now),
        }
    }
}

impl Drop for ReplacingNow<'_> {
    fn drop(&mut self) {
        self.0 .0.store(false, Ordering::SeqCst);
    }
}

pub(crate) fn is_replacing(app: &AppHandle) -> bool {
    app.state::<Replacing>().0.load(Ordering::SeqCst)
}

#[derive(Debug, Clone, Copy, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub(crate) struct UpdateDownload {
    downloaded: u64,
    total: Option<u64>,
    whole: bool,
}

#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub(crate) struct UpdateOffer {
    version: String,
    required: bool,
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
        .configure_client(|client| client.read_timeout(STALL_TIMEOUT))
        .build()?;
    updater.check().await
}

fn is_manual() -> bool {
    use tauri::utils::{config::BundleType, platform::bundle_type};

    cfg!(target_os = "linux") && !matches!(bundle_type(), Some(BundleType::AppImage))
}

fn package() -> Package {
    if is_manual() {
        Package::Deb
    } else if cfg!(windows) {
        Package::Setup
    } else if cfg!(target_os = "macos") {
        Package::Bundle
    } else {
        Package::AppImage
    }
}

async fn as_published(mut update: Update, package: Package) -> Result<Update, ShellError> {
    if package != Package::Deb {
        return Ok(update);
    }
    let published = update::published_deb_next_to(update.download_url.as_str()).await?;
    update.download_url = published
        .url
        .parse()
        .map_err(tauri_plugin_updater::Error::from)?;
    update.signature = published.signature;
    Ok(update)
}

fn size_limit(update: &Update, package: Package) -> u64 {
    package.size_limit(update.raw_json["size"].as_u64())
}

async fn downloaded(
    claimed: &Claimed<'_>,
    update: &Update,
    package: Package,
) -> Result<Vec<u8>, ShellError> {
    let running = &claimed.running;
    let download = update.download(telling(claimed.app, running), || {});
    let bytes = running.run(download).await??;
    tell_whole(claimed.app);
    package.check(&bytes)?;
    Ok(bytes)
}

fn downloads(app: &AppHandle) -> Result<PathBuf, ShellError> {
    let path = app.path();
    Ok(path.download_dir().or_else(|_| path.home_dir())?)
}

async fn installs_at_start(app: &AppHandle) -> bool {
    !app.state::<ShortcutStart>().0
        && app.state::<Arc<Settings>>().launcher_updates().await == LauncherUpdates::Automatic
}

fn installs_itself(installs_at_start: bool, required: bool, manual: bool, playing: bool) -> bool {
    installs_at_start && !required && !manual && !playing
}

fn refusal_of(manual: bool, playing: bool) -> Option<ShellError> {
    match (manual, playing) {
        (true, _) => Some(ShellError::ManualUpdate),
        (false, true) => Some(ShellError::UpdateGameRunning),
        (false, false) => None,
    }
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn set_progress(app: &AppHandle, progress: Option<UpdateDownload>) {
    *locked(&app.state::<UpdateProgress>().0) = progress;
}

fn tell_whole(app: &AppHandle) {
    let whole = locked(&app.state::<UpdateProgress>().0)
        .as_mut()
        .map(|progress| {
            progress.whole = true;
            *progress
        });
    if whole.is_some() {
        events::tell(app, EventName::UpdateProgress, whole);
    }
}

pub(crate) fn is_downloading(app: &AppHandle) -> bool {
    locked(&app.state::<UpdateProgress>().0).is_some()
}

fn set_running(app: &AppHandle, running: Option<Arc<Downloading>>) {
    *locked(&app.state::<RunningUpdate>().0) = running;
}

struct Claimed<'a> {
    app: &'a AppHandle,
    running: Arc<Downloading>,
}

impl<'a> Claimed<'a> {
    fn new(app: &'a AppHandle, limit: u64) -> Self {
        let running = Arc::new(Downloading::new(limit));
        set_running(app, Some(running.clone()));
        Self { app, running }
    }
}

impl Drop for Claimed<'_> {
    fn drop(&mut self) {
        set_running(self.app, None);
        set_progress(self.app, None);
        events::tell(self.app, EventName::UpdateProgress, None::<UpdateDownload>);
    }
}

fn telling<'a>(
    app: &'a AppHandle,
    running: &'a Downloading,
) -> impl FnMut(usize, Option<u64>) + 'a {
    let mut pace = Pace::new(PROGRESS_TOLD_EVERY);
    move |chunk, total| {
        let downloaded = running.count(chunk, total);
        let progress = Some(UpdateDownload {
            downloaded,
            total,
            whole: false,
        });
        set_progress(app, progress);
        let complete = total.is_some_and(|total| downloaded >= total);
        if complete || pace.is_due(Instant::now()) {
            events::tell(app, EventName::UpdateProgress, progress);
        }
    }
}

fn claim<U: Clone>(
    progress: &mut Option<UpdateDownload>,
    pending: Option<&U>,
    refusal: Option<ShellError>,
) -> Result<U, ShellError> {
    if progress.is_some() {
        return Err(ShellError::UpdateRunning);
    }
    let update = pending.ok_or(ShellError::NoUpdate)?;
    if let Some(refusal) = refusal {
        return Err(refusal);
    }
    *progress = Some(UpdateDownload {
        downloaded: 0,
        total: None,
        whole: false,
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
    // Without this the plugin downloads with the timeout of the check, which is too short for a package.
    update.timeout = Some(DOWNLOAD_TIMEOUT);
    let version = update.version.clone();
    let required = update.raw_json["required"].as_bool().unwrap_or(false);
    let manual = is_manual();
    match (required, manual) {
        (true, false) => log::info!("version {version} is available and required"),
        (false, false) => log::info!("version {version} is available"),
        (_, true) => {
            log::info!("version {version} is available, this build does not replace itself");
        }
    }
    let automatic = installs_itself(
        installs_at_start(&app).await,
        required,
        manual,
        app.state::<Game>().is_any_running(),
    );
    *locked(&app.state::<PendingUpdate>().0) = Some(update);
    Some(UpdateOffer {
        version,
        required,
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
        let playing = app.state::<Game>().is_any_running();
        let refusal = refusal_of(is_manual(), playing);
        claim(&mut progress, pending.as_ref(), refusal)?
    };
    let package = package();
    let claimed = Claimed::new(&app, size_limit(&update, package));
    let bytes = downloaded(&claimed, &update, package).await?;
    let replacing = app.state::<Replacing>();
    let _now = replacing.begin(|| app.state::<Game>().is_any_running())?;
    update.install(bytes).map_err(ShellError::from)?;
    app.restart()
}

#[tauri::command]
pub(crate) async fn update_download(app: AppHandle) -> Result<String, ShellFailure> {
    let update = {
        let progress = app.state::<UpdateProgress>();
        let pending = app.state::<PendingUpdate>();
        let mut progress = locked(&progress.0);
        let pending = locked(&pending.0);
        claim(&mut progress, pending.as_ref(), None)?
    };
    let package = package();
    let claimed = Claimed::new(&app, size_limit(&update, package));
    let folder = downloads(&app)?;
    let update = as_published(update, package).await?;
    let bytes = downloaded(&claimed, &update, package).await?;
    let version = update.version.clone();
    let into = folder.clone();
    let saved = files::blocking(|lost| lost, move || package.save(&into, &version, &bytes))
        .await
        .map_err(|error| ShellError::update_save(folder.clone(), error))?;
    log::info!("version {} is saved as {}", update.version, saved.display());
    if let Err(error) = open::reveal(&app, saved) {
        log::warn!("{}", with_causes(&error));
    }
    Ok(folder.display().to_string())
}

#[tauri::command]
pub(crate) fn update_stop(running: State<'_, RunningUpdate>) {
    if let Some(running) = locked(&running.0).as_ref() {
        running.stop();
    }
}

#[tauri::command]
pub(crate) fn update_progress(progress: State<'_, UpdateProgress>) -> Option<UpdateDownload> {
    *locked(&progress.0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ShellFailureKind;

    const AUTOMATIC: Option<ShellError> = None;

    #[test]
    fn an_update_installs_itself_only_when_chosen_optional_replaceable_and_no_game_runs() {
        assert!(installs_itself(true, false, false, false));
        assert!(!installs_itself(false, false, false, false));
        assert!(!installs_itself(true, true, false, false));
        assert!(!installs_itself(true, false, true, false));
        assert!(!installs_itself(true, false, false, true));
    }

    #[test]
    fn an_update_is_refused_while_a_game_runs_and_a_manual_one_whatever_runs() {
        let refused = |manual, playing| refusal_of(manual, playing).map(|error| error.kind());

        assert_eq!(refused(false, false), None);
        assert_eq!(
            refused(false, true),
            Some(ShellFailureKind::UpdateGameRunning)
        );
        assert_eq!(refused(true, true), Some(ShellFailureKind::ManualUpdate));
        assert_eq!(refused(true, false), Some(ShellFailureKind::ManualUpdate));
    }

    #[test]
    fn the_launcher_is_replaced_only_without_a_game_and_counts_as_being_so_before_it_asks() {
        let replacing = Replacing::default();
        let is_on = || replacing.0.load(Ordering::SeqCst);

        let refused = replacing.begin(|| {
            assert!(is_on());
            true
        });
        assert!(matches!(refused, Err(ShellError::UpdateGameRunning)));
        drop(refused);
        assert!(!is_on());

        let now = replacing.begin(|| false);
        assert!(now.is_ok() && is_on());
        drop(now);
        assert!(!is_on());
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
        let manual = claim(
            &mut progress,
            Some(&"1.2.3"),
            Some(ShellError::ManualUpdate),
        );

        assert!(matches!(none, Err(ShellError::NoUpdate)), "{none:?}");
        assert!(
            matches!(manual, Err(ShellError::ManualUpdate)),
            "{manual:?}"
        );
        assert!(progress.is_none());
    }
}
