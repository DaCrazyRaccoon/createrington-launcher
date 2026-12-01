use std::{
    future::Future,
    io,
    path::Path,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex, MutexGuard, PoisonError,
    },
    time::{Duration, Instant},
};

use launcher_api::{AppContent, Pack};
use launcher_content::Curseforge;
use launcher_core::causes::with_causes;
use serde::Serialize;
use tokio::sync::watch;

use crate::{
    adding::ContentAdding,
    busy::{Busy, Claimed},
    carry::Carrying,
    content_import::ContentImport,
    disk,
    error::InstallError,
    history::{DownloadItem, Ending},
    identify::Sites,
    installers::Shared,
    instance::{Instance, InstanceId, Named, Origin},
    listing::ContentsListing,
    loader::GameVersion,
    manage::ContentManager,
    modpack::Modpack,
    pack::{self, PackRecord},
    profile::LaunchProfile,
    progress::{Progress, ProgressSnapshot},
    runtime::Runtime,
    versions::Versions,
};

/// The part of the install that is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    /// A repair is hashing what is installed.
    Verify,
    /// What the game runs on is being worked out, which downloads the loader's installer.
    Prepare,
    Java,
    Minecraft,
    Loader,
    Pack,
    /// The game folder of the modpack is being deleted.
    Remove,
    /// Content the player picked is being downloaded.
    Content,
    /// The player's files are being copied over from another launcher's instance.
    Import,
}

/// What an install is doing right now, for the UI to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct InstallStatus {
    pub running: bool,
    /// `None` before the first step of a run has started.
    pub step: Option<Step>,
    /// Another install is putting Java, Minecraft or the loader in place and this one waits for it. `None` while nothing is waited for.
    pub waiting: Option<Waiting>,
    /// `cancel` would stop the run. No longer the case once the run replaces the installed release.
    pub cancellable: bool,
    /// Counts the bytes of every step of the run, whose total is known before the first step starts, and the files of the step that is on.
    pub progress: ProgressSnapshot,
}

/// Whose install a run waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum Waiting {
    /// The install of another instance of this launcher.
    Modpack,
    /// A launcher of another channel, or one this launcher cannot see into.
    Launcher,
}

impl InstallStatus {
    pub(crate) fn idle() -> Self {
        Self {
            running: false,
            step: None,
            waiting: None,
            cancellable: false,
            progress: ProgressSnapshot::default(),
        }
    }
}

/// A run that said what it downloads, for the UI to list while it is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RunningDownload {
    pub instance: InstanceId,
    /// The first thing the run downloads: the modpack, or the file the player picked.
    #[serde(flatten)]
    pub item: DownloadItem,
    /// How many more files the run brings with it.
    pub more: usize,
    #[serde(flatten)]
    pub status: InstallStatus,
}

#[derive(Default)]
struct State {
    step: Option<Step>,
    waiting: Option<Waiting>,
    repair: bool,
    begun: bool,
    progress: Progress,
    declared: Option<Declared>,
}

#[derive(Clone)]
struct Declared {
    run: String,
    items: Vec<DownloadItem>,
    settled: Vec<Option<Settled>>,
    recorded: bool,
}

/// What became of one declared file on its own, whatever its run ends with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Settled {
    /// It is in place, also when a later file of the run fails.
    Placed,
    /// The run decided not to bring it, so it is no download.
    LeftOut,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    Possible,
    Asked,
    TooLate,
}

const SPARE_BYTES: u64 = 100_000_000;
/// How long the check before the game, and the listing of the contents, wait for the app to place the installed files. Nothing the game needs depends on the answer.
pub(crate) const DETAILS_TIMEOUT: Duration = Duration::from_secs(10);
const PROJECTS_RETRY_AFTER: Duration = Duration::from_secs(60);
// A refresh is a file batch, which the app allows a player only a few of in fifteen minutes.
const CONTENTS_REFRESH_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// How long the cache's word on a project is taken without asking the app again. A logo's address changes when its author uploads a new one.
pub(crate) const PROJECTS_FRESH_FOR_SECS: u64 = 24 * 60 * 60;

pub(crate) use launcher_core::time::seconds_now;

struct Naming {
    folder_waits: AtomicBool,
    moved: AtomicBool,
    describing: tokio::sync::Mutex<()>,
}

/// What the installer of one instance asked once already, and whom it leaves alone for a while after they did not answer.
#[derive(Default)]
pub(crate) struct Backoffs {
    details_asked: Option<String>,
    projects_failed_at: Option<Instant>,
    contents_refreshed_at: Option<Instant>,
    /// When Modrinth last failed to say what the files put there by hand are, for the same reason.
    pub(crate) modrinth_failed_at: Option<Instant>,
    fingerprints_failed_at: Option<Instant>,
}

fn may_ask(failed_at: Option<Instant>) -> bool {
    failed_at.is_none_or(|at| at.elapsed() >= PROJECTS_RETRY_AFTER)
}

/// The installer of one instance: what every operation on the instance shares, the instance, its run, what the run says of itself, and the stop. The operations are `modpack`, `versions`, `manage`, `adding`, `content_import`, `listing` and `carrying`.
pub struct Installer {
    pub(crate) shared: Arc<Shared>,
    pub(crate) instance: Instance,
    naming: Naming,
    pub(crate) ask_free_space: fn(&Path) -> io::Result<u64>,
    pub(crate) running: Busy,
    state: Mutex<State>,
    stop: watch::Sender<Stop>,
    backoffs: Mutex<Backoffs>,
}

impl Installer {
    /// The installer of `instance`, with nothing running and nothing asked yet.
    pub(crate) fn new(shared: Arc<Shared>, instance: &Instance) -> Self {
        Self {
            shared,
            naming: Naming {
                folder_waits: AtomicBool::new(instance.waits_for_its_name()),
                moved: AtomicBool::new(false),
                describing: tokio::sync::Mutex::new(()),
            },
            instance: instance.clone(),
            ask_free_space: disk::free_space,
            running: Busy::new(),
            state: Mutex::default(),
            stop: watch::Sender::new(Stop::Possible),
            backoffs: Mutex::default(),
        }
    }

    /// The modpack of the instance and what it runs on: installed, repaired and removed.
    pub fn modpack(&self) -> Modpack<'_> {
        Modpack::new(self)
    }

    /// The releases of the modpack: the installed one against the newest, and the pack file that carries one.
    pub fn versions(&self) -> Versions<'_> {
        Versions::new(self)
    }

    /// The content the instance holds: switched, searched, removed and checked for updates.
    pub fn manage(&self) -> ContentManager<'_> {
        ContentManager::new(self)
    }

    /// Content the player brings into the instance: planned and installed.
    pub fn adding(&self) -> ContentAdding<'_> {
        ContentAdding::new(self)
    }

    /// Content the player brings into the instance from files on the computer: matched, then copied.
    pub fn content_import(&self) -> ContentImport<'_> {
        ContentImport::new(self)
    }

    /// Every mod, resource pack and shader the instance holds, listed.
    pub fn listing(&self) -> ContentsListing<'_> {
        ContentsListing::new(self)
    }

    /// The files of another launcher's instance the instance takes over: noted, then copied.
    pub fn carrying(&self) -> Carrying<'_> {
        Carrying::new(self)
    }

    /// Java, Minecraft and the loader the instance runs on, in the shared folder.
    pub(crate) fn runtime(&self) -> Runtime<'_> {
        Runtime::new(self)
    }

    /// CurseForge for the files of a pack that is not the app's: asked with the player's key when one is set, through the app otherwise.
    pub(crate) fn curseforge<'a, S: AppContent>(&self, app: &'a S) -> Curseforge<&'a S> {
        match &self.shared.sites.curseforge_key {
            Some(key) => Curseforge::with_key(app, Arc::clone(key)),
            None => Curseforge::new(app),
        }
    }

    pub(crate) fn backoffs(&self) -> MutexGuard<'_, Backoffs> {
        self.backoffs.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) fn may_ask_about_projects(&self) -> bool {
        may_ask(self.backoffs().projects_failed_at)
    }

    pub(crate) fn projects_failed(&self) {
        self.backoffs().projects_failed_at = Some(Instant::now());
    }

    pub(crate) fn may_refresh_contents(&self) -> bool {
        self.backoffs()
            .contents_refreshed_at
            .is_none_or(|at| at.elapsed() >= CONTENTS_REFRESH_EVERY)
    }

    pub(crate) fn begin_contents_refresh(&self) -> bool {
        let mut backoffs = self.backoffs();
        if backoffs
            .contents_refreshed_at
            .is_some_and(|at| at.elapsed() < CONTENTS_REFRESH_EVERY)
        {
            return false;
        }
        backoffs.contents_refreshed_at = Some(Instant::now());
        true
    }

    pub(crate) fn may_ask_modrinth(&self) -> bool {
        may_ask(self.backoffs().modrinth_failed_at)
    }

    pub(crate) fn modrinth_failed(&self) {
        self.backoffs().modrinth_failed_at = Some(Instant::now());
    }

    pub(crate) fn may_ask_fingerprints(&self) -> bool {
        may_ask(self.backoffs().fingerprints_failed_at)
    }

    pub(crate) fn fingerprints_failed(&self) {
        self.backoffs().fingerprints_failed_at = Some(Instant::now());
    }

    /// The cache and the two sites as hashes are asked of them, each site only while it is not left alone after a failure.
    pub(crate) fn sites<'a, M, C>(&'a self, modrinth: &'a M, curseforge: &'a C) -> Sites<'a, M, C> {
        Sites {
            cache: &self.shared.cache,
            modrinth,
            curseforge,
            ask_modrinth: self.may_ask_modrinth(),
            ask_app: self.may_ask_fingerprints(),
        }
    }

    pub(crate) fn has_asked_about(&self, version: &str) -> bool {
        self.backoffs().details_asked.as_deref() == Some(version)
    }

    pub(crate) fn remember_asked(&self, version: &str) {
        self.backoffs().details_asked = Some(version.to_owned());
    }

    /// Whether the run that is on is a repair.
    pub(crate) fn is_repairing(&self) -> bool {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.repair && self.running.is_claimed()
    }

    /// Whether a run that shows its progress is on, as `begin` claims one: an install, a repair, a removal, a download of content, a copy. A quick change that only claims the instance is none.
    pub(crate) fn is_in_a_run(&self) -> bool {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.begun && self.running.is_claimed()
    }

    pub(crate) fn status(&self) -> InstallStatus {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let running = self.running.is_claimed();
        InstallStatus {
            running,
            step: state.step,
            waiting: state.waiting,
            cancellable: running && *self.stop.borrow() == Stop::Possible,
            progress: state.progress.snapshot(),
        }
    }

    /// What the run that is on downloads. `None` while nothing runs, and while a run has not said yet what it brings: it is still asking, or it found everything in place.
    pub(crate) fn download(&self) -> Option<RunningDownload> {
        let status = self.status();
        if !status.running {
            return None;
        }
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let declared = state.declared.as_ref()?;
        let (first, rest) = declared.items.split_first()?;
        Some(RunningDownload {
            instance: self.instance.id.clone(),
            item: first.clone(),
            more: rest.len(),
            status,
        })
    }

    /// Stops the running install or repair, which then ends with `InstallError::Cancelled`. What it has downloaded stays, and the next run continues from there. `false` when nothing is running or when the run is already replacing the installed release, which it finishes.
    pub(crate) fn cancel(&self) -> bool {
        if !self.running.is_claimed() {
            return false;
        }
        self.stop.send_if_modified(|stop| {
            let possible = *stop == Stop::Possible;
            if possible {
                *stop = Stop::Asked;
            }
            possible
        });
        self.tell_followers();
        *self.stop.borrow() == Stop::Asked
    }

    /// How to start the instance: the installed release of its modpack, or the game an instance without a pack was made for. Call `Modpack::install` first, which also checks that no file went missing.
    pub async fn profile(&self) -> Result<LaunchProfile, InstallError> {
        let game = self.game().await?.ok_or(InstallError::NotInstalled)?;
        self.runtime().profile_of(&game).await
    }

    /// Names the instance after the project of `pack`, when the pack names one.
    pub(crate) async fn describe(&self, pack: &Pack) {
        let Some(project) = &pack.project else {
            return;
        };
        let _describing = self.naming.describing.lock().await;
        if let Err(error) = self.instance.describe(project).await {
            log::warn!(
                "the instance could not be named after {}: {}",
                project.name,
                with_causes(&error)
            );
        }
    }

    /// Names the instance's folder after its modpack, once, while nothing is installed into it.
    pub(crate) async fn name_folder(&self) {
        if !self.naming.folder_waits.load(Ordering::Acquire) {
            return;
        }
        let Ok(_claimed) = self.claim() else {
            return;
        };
        let _describing = self.naming.describing.lock().await;
        let folder = self.instance.folder();
        if !matches!(pack::record(folder).await, Ok(None)) || pack::is_under_way(folder).await {
            return;
        }
        match self.shared.instances.name_folder(&self.instance.id).await {
            Ok(Named::NotYet) => {}
            Ok(named) => {
                self.naming.folder_waits.store(false, Ordering::Release);
                if named == Named::Moved {
                    self.naming.moved.store(true, Ordering::Release);
                }
            }
            Err(error) => log::warn!(
                "the folder {} could not be named after its modpack: {error}",
                folder.display()
            ),
        }
    }

    /// Notes that the instance keeps the folder it has, so it is not named after its modpack later.
    pub(crate) async fn keep_folder(&self) {
        if !self.naming.folder_waits.load(Ordering::Acquire) {
            return;
        }
        let _describing = self.naming.describing.lock().await;
        match self.instance.keep_folder().await {
            Ok(_) => self.naming.folder_waits.store(false, Ordering::Release),
            Err(error) => log::warn!(
                "the folder {} could not be noted as kept: {}",
                self.instance.folder().display(),
                with_causes(&error)
            ),
        }
    }

    pub(crate) async fn record(&self) -> Result<Option<PackRecord>, InstallError> {
        self.instance.usable()?;
        pack::record(self.instance.folder()).await
    }

    /// What the instance runs: the Minecraft version and loader of the installed release, or what an instance without a pack was made for. `None` while no release is installed.
    pub(crate) async fn game(&self) -> Result<Option<GameVersion>, InstallError> {
        let record = self.record().await?;
        self.game_of(record.as_ref())
    }

    /// `game` for an instance whose record is read already.
    pub(crate) fn game_of(
        &self,
        record: Option<&PackRecord>,
    ) -> Result<Option<GameVersion>, InstallError> {
        match &self.instance.origin {
            Origin::Createrington { .. } | Origin::Modrinth { .. } | Origin::Curseforge { .. } => {
                record.map(PackRecord::game).transpose()
            }
            Origin::Custom {
                minecraft_version,
                loader,
            } => Ok(Some(GameVersion::parse(
                minecraft_version,
                loader.as_deref(),
            )?)),
        }
    }

    /// Claims the instance for a quick change that shows no progress. Refused while a run is on.
    pub(crate) fn claim(&self) -> Result<Claimed<'_>, InstallError> {
        self.instance.usable()?;
        self.claim_folder()
    }

    fn claim_folder(&self) -> Result<Claimed<'_>, InstallError> {
        let claimed = self.running.claim().ok_or(InstallError::InProgress)?;
        match self.naming.moved.load(Ordering::Acquire) {
            true => Err(InstallError::InProgress),
            false => Ok(claimed),
        }
    }

    pub(crate) fn update_step(&self, step: Option<Step>) {
        self.update(|state| {
            state.step = step;
            state.progress.restart_files();
        });
        self.tell_followers();
    }

    pub(crate) fn update_waiting(&self, waiting: Option<Waiting>) {
        self.update(|state| state.waiting = waiting);
        self.tell_followers();
    }

    fn update(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner));
    }

    fn tell_followers(&self) {
        self.shared.changes.notify_one();
    }

    /// Claims the instance for a run that shows progress and can be stopped as `stop` allows. Refused while a run is on.
    pub(crate) fn begin(&self, stop: Stop) -> Result<(Claimed<'_>, Progress), InstallError> {
        let running = self.claim_folder()?;
        self.stop.send_replace(stop);
        let progress = Progress::new();
        self.update(|state| {
            *state = State {
                begun: true,
                progress: progress.clone(),
                ..State::default()
            }
        });
        self.tell_followers();
        Ok((running, progress))
    }

    /// Shows `progress` as the progress of the run that is on, for a run that only waits for the run of another instance, as an instance does while its copy is made.
    pub(crate) fn show_progress(&self, progress: &Progress) {
        self.update(|state| state.progress = progress.clone());
        self.tell_followers();
    }

    /// Marks the run that is on as a repair, which `Installers::repairing` counts. `end` takes the mark away.
    pub(crate) fn mark_repair(&self) {
        self.update(|state| state.repair = true);
    }

    /// Says what this run downloads. From here on the run is listed as in progress, and when it ends its downloads enter the history. A run that finds everything in place says nothing and leaves no trace.
    pub(crate) async fn declare(&self, items: Vec<DownloadItem>) {
        self.declare_shown(items, true).await;
    }

    /// `declare`, with `recorded` saying whether the run enters the history when it ends or is only listed while it is on.
    pub(crate) async fn declare_shown(&self, items: Vec<DownloadItem>, recorded: bool) {
        if items.is_empty() {
            return;
        }
        let declared = Declared {
            run: uuid::Uuid::new_v4().to_string(),
            settled: vec![None; items.len()],
            items,
            recorded,
        };
        self.update(|state| state.declared = Some(declared.clone()));
        self.tell_followers();
        if recorded {
            self.shared
                .history
                .started(&declared.run, &declared.items)
                .await;
        }
    }

    /// Whether the run that is on said what it downloads.
    pub(crate) fn has_declared(&self) -> bool {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.declared.is_some()
    }

    /// Says what became of the declared file with this name, so the history does not give it the ending of the whole run: a file that is in place stays completed when a later one fails, and one the run left out leaves no entry.
    pub(crate) fn settle(&self, file: &str, settled: Settled) {
        self.update(|state| {
            let Some(declared) = state.declared.as_mut() else {
                return;
            };
            if let Some(at) = declared.items.iter().position(|item| item.file == file) {
                declared.settled[at] = Some(settled);
            }
        });
    }

    /// Lets go of the claim of the run and clears what the run said of itself as one change, so no status shows a run that is still on without its step.
    pub(crate) fn end(&self, running: Claimed<'_>) {
        {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.step = None;
            state.waiting = None;
            state.repair = false;
            state.begun = false;
            state.declared = None;
            drop(running);
        }
        self.tell_followers();
    }

    /// Ends the run that holds `running` with `result`: its declared downloads enter the history with how they ended, and the status goes idle.
    pub(crate) async fn finish<T>(
        &self,
        running: Claimed<'_>,
        result: Result<T, InstallError>,
    ) -> Result<T, InstallError> {
        let declared = {
            let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.declared.clone()
        };
        if let Some(declared) = declared.filter(|declared| declared.recorded) {
            let of_run = Ending::of(&result);
            let ended = declared
                .items
                .into_iter()
                .zip(declared.settled)
                .map(|(item, settled)| {
                    let ending = match settled {
                        Some(Settled::Placed) => Some(Ending::Completed),
                        Some(Settled::LeftOut) => None,
                        None => Some(of_run),
                    };
                    (item, ending)
                });
            self.shared
                .history
                .ended(&declared.run, ended.collect())
                .await;
        }
        self.end(running);
        match &result {
            Ok(_) => {}
            Err(InstallError::Cancelled) => log::info!("install cancelled"),
            Err(error) => log::error!("install failed: {}", with_causes(error)),
        }
        result
    }

    /// Runs what `run` makes of the progress as a run of the instance: claimed as `begin` claims it, stopped by `cancel` until it passes the last stop, and ended as `finish` ends it. Refused while a run is on.
    pub(crate) async fn run<T, R>(&self, run: impl FnOnce(Progress) -> R) -> Result<T, InstallError>
    where
        R: Future<Output = Result<T, InstallError>>,
    {
        let (running, progress) = self.begin(Stop::Possible)?;
        let result = self.unless_cancelled(run(progress)).await;
        self.finish(running, result).await
    }

    /// Runs what `fill` makes of the progress as the run that makes this new instance: its pack file is downloaded, or its folder copied. The instance carries `pack::ADDING_FILE` meanwhile, and `cancel` stops the run. A run that does not end well takes the instance away again before it ends, so whatever lists the instances when the run is over no longer finds it; the caller drops the installer. Refused while a run is on.
    pub(crate) async fn run_making<R>(
        &self,
        fill: impl FnOnce(Progress) -> R,
    ) -> Result<(), InstallError>
    where
        R: Future<Output = Result<(), InstallError>>,
    {
        let (running, progress) = self.begin(Stop::Possible)?;
        let folder = self.instance.folder();
        let adding = folder.join(pack::ADDING_FILE);
        let making = async {
            tokio::fs::write(&adding, b"")
                .await
                .map_err(InstallError::Disk)?;
            fill(progress).await?;
            tokio::fs::remove_file(&adding)
                .await
                .map_err(InstallError::Disk)
        };
        let made = self.unless_cancelled(making).await;
        if made.is_err() {
            let _ = self.pass_the_last_stop();
            self.update_step(Some(Step::Remove));
            if let Err(removal) = pack::remove(folder).await {
                log::warn!(
                    "the instance {} that was not made to the end stays: {}",
                    self.instance.id,
                    with_causes(&removal)
                );
            }
        }
        self.finish(running, made).await
    }

    /// Runs `run` until it ends or `cancel` asks the run to stop, which ends it with `Cancelled`.
    pub(crate) async fn unless_cancelled<T>(
        &self,
        run: impl Future<Output = Result<T, InstallError>>,
    ) -> Result<T, InstallError> {
        let mut stop = self.stop.subscribe();
        tokio::select! {
            biased;
            _ = stop.wait_for(|stop| *stop == Stop::Asked) => Err(InstallError::Cancelled),
            result = run => result,
        }
    }

    /// Resolves once `cancel` asked the run to stop.
    pub(crate) fn stop_asked(&self) -> impl Future<Output = ()> + Send + 'static {
        let mut stop = self.stop.subscribe();
        async move {
            let _ = stop.wait_for(|stop| *stop == Stop::Asked).await;
        }
    }

    /// Whether `cancel` asked the run to stop.
    pub(crate) fn is_stopping(&self) -> bool {
        *self.stop.borrow() == Stop::Asked
    }

    /// Takes the run past the point where `cancel` can stop it. `Cancelled` when it was asked to stop before.
    pub(crate) fn pass_the_last_stop(&self) -> Result<(), InstallError> {
        let passed = self.stop.send_if_modified(|stop| {
            let possible = *stop == Stop::Possible;
            if possible {
                *stop = Stop::TooLate;
            }
            possible
        });
        if passed {
            self.tell_followers();
            Ok(())
        } else {
            Err(InstallError::Cancelled)
        }
    }

    async fn free_space(&self) -> Option<u64> {
        let folder = self.shared.layout.shared();
        let ask = self.ask_free_space;
        let asked = tokio::task::spawn_blocking(move || ask(&folder)).await;
        match asked.map_err(io::Error::other).and_then(|free| free) {
            Ok(free) => Some(free),
            Err(error) => {
                log::warn!("the free disk space is not known: {error}");
                None
            }
        }
    }

    /// Whether the drive of the shared folder has `space` bytes and some to spare. `DiskFull` when it has not; a drive whose free space is not known passes.
    pub(crate) async fn fits(&self, space: u64) -> Result<(), InstallError> {
        if space == 0 {
            return Ok(());
        }
        let needed = space + SPARE_BYTES;
        match self.free_space().await {
            Some(free) if free < needed => {
                log::warn!("the install needs {needed} bytes and the drive has {free} free");
                Err(InstallError::DiskFull { needed, free })
            }
            _ => Ok(()),
        }
    }

    /// `result`, with a disk error that ran the drive full told as `DiskFull` when what `progress` has left to do no longer fits.
    pub(crate) async fn told_when_full<T>(
        &self,
        result: Result<T, InstallError>,
        progress: &Progress,
    ) -> Result<T, InstallError> {
        let error = match result {
            Err(InstallError::Disk(error)) if disk::is_full(&error) => error,
            result => return result,
        };
        let snapshot = progress.snapshot();
        let left = snapshot.total.saturating_sub(snapshot.done);
        if left == 0 {
            return Err(InstallError::Disk(error));
        }
        let needed = left + SPARE_BYTES;
        match self.free_space().await {
            Some(free) if free < needed => {
                log::warn!("the drive ran full during the install: {error}");
                Err(InstallError::DiskFull { needed, free })
            }
            _ => Err(InstallError::Disk(error)),
        }
    }
}

#[cfg(test)]
pub(crate) mod tests;
