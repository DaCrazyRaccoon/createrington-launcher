use std::{
    collections::{HashMap, HashSet},
    fmt,
    future::Future,
    io,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use launcher_api::ReleaseLevel;
use launcher_auth::SignedInPlayer;
use launcher_install::{Instance, InstanceId, LaunchProfile, ParallelDownloads};
use serde::Serialize;
use tokio::{
    fs::{self, File},
    io::AsyncWriteExt,
    process::Command,
    sync::Notify,
    time::{Instant, MissedTickBehavior},
};

use crate::{
    backups::{AutoBackups, BackupsMade},
    crash::{self, CrashCause},
    error::GameError,
    game_window::{DuringGame, GameWindow},
    hooks::{self, Hook, HookContext, HookFailure, Hooks, Ran},
    java::JavaProbe,
    logs::{self, LogsUsage, OldLogs},
    memory::{self, MemorySettings},
    notices::{LauncherUpdates, Notifications},
    preferences::{InterfaceScale, Opening, Theme},
    settings::{self, InstanceSettings, LastView, LauncherSettings},
    share::LogShare,
    window,
};

const SETTINGS_FILE: &str = "launcher.json";
const LOG_PREFIX: &str = "game-";
const LOG_SUFFIX: &str = "log";
const PREVIOUS_LOG_SUFFIX: &str = "previous.log";
/// The launcher's own log, as the log plugin of the window names it.
const LAUNCHER_LOG: &str = "launcher.log";
const LAUNCHER_NAME: &str = "createrington-launcher";
const USER_TYPE: &str = "msa";
const WINDOW_POLL: Duration = Duration::from_millis(500);
const WINDOW_WAIT: Duration = Duration::from_secs(300);
const PLAYTIME_SAVE: Duration = Duration::from_secs(300);

/// Where the game goes on start instead of its title screen, when its version can.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum QuickPlay<'a> {
    /// Joins the server at this address.
    Server(&'a str),
    /// Opens the world in this folder of the instance's `saves`.
    World(&'a str),
}

impl<'a> QuickPlay<'a> {
    fn feature(self) -> &'static str {
        match self {
            Self::Server(_) => "is_quick_play_multiplayer",
            Self::World(_) => "is_quick_play_singleplayer",
        }
    }

    fn placeholder(self) -> &'static str {
        match self {
            Self::Server(_) => "quickPlayMultiplayer",
            Self::World(_) => "quickPlaySingleplayer",
        }
    }

    fn target(self) -> &'a str {
        match self {
            Self::Server(target) | Self::World(target) => target,
        }
    }
}

impl fmt::Display for QuickPlay<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Server(server) => write!(formatter, "on {server}"),
            Self::World(world) => write!(formatter, "in the world {world}"),
        }
    }
}

/// Who plays. The access token is handed to the game and to nothing else.
#[derive(Clone)]
pub struct Player {
    pub name: String,
    pub uuid: String,
    pub access_token: String,
}

impl fmt::Debug for Player {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Player")
            .field("name", &self.name)
            .field("uuid", &self.uuid)
            .finish_non_exhaustive()
    }
}

impl From<SignedInPlayer> for Player {
    fn from(player: SignedInPlayer) -> Self {
        Self {
            name: player.profile.name,
            uuid: player.profile.uuid,
            access_token: player.access_token,
        }
    }
}

/// How a run of the game ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct GameExit {
    /// The game ended with an error code or was killed, and not by the player's Stop.
    pub crashed: bool,
    /// The player stopped the game through the launcher.
    pub stopped: bool,
    pub code: Option<i32>,
    /// Why it crashed, when its output says so.
    pub cause: Option<CrashCause>,
    /// The post-exit command failed. The run of the game itself is as the other fields say.
    pub post_exit: Option<HookFailure>,
    /// The worlds played were backed up once the game had ended. `None` when none was, or when the backups are off.
    pub backups: Option<BackupsMade>,
}

impl GameExit {
    /// The player stopped the run before the game had started.
    fn stopped_early() -> Self {
        Self {
            crashed: false,
            stopped: true,
            code: None,
            cause: None,
            post_exit: None,
            backups: None,
        }
    }
}

/// Steps the launcher runs around the game process, as `play_when` takes them: `before` once the pre-launch command has run and just before the game starts, `after` once the game has ended and before the post-exit command, with what `before` answered and whether the game crashed or was stopped. What `after` answers goes on the exit.
pub struct Around<Before, After> {
    pub before: Before,
    pub after: After,
}

/// How much an instance has been played.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Playtime {
    /// When the game was last started, in seconds since 1970. `None` until it has been.
    pub last_played_at: Option<u64>,
    /// How long it has been played in all, in seconds, from the window of each run to its end.
    pub played_seconds: u64,
}

/// What the window needs before it is built: its scale, its colours and whose frame it wears.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowSettings {
    pub interface_scale: InterfaceScale,
    pub theme: Theme,
    pub system_window_frame: bool,
}

/// Starts the game of an instance and follows it until it ends. One game runs at a time, whichever instance it belongs to.
pub struct Game {
    pub(crate) settings: PathBuf,
    logs: PathBuf,
    playing: Mutex<Option<Running>>,
    pub(crate) saving: tokio::sync::Mutex<()>,
    pub(crate) java: JavaProbe,
    has_window: fn(u32) -> bool,
    playtime_save: Duration,
}

struct Running {
    id: InstanceId,
    stop: Arc<Notify>,
}

/// The time of a run since its window appeared, and how much of it is stored already.
struct Counted {
    from: Instant,
    noted_seconds: u64,
}

impl Counted {
    fn now() -> Self {
        Self {
            from: Instant::now(),
            noted_seconds: 0,
        }
    }

    fn fresh_seconds(&mut self) -> u64 {
        let total = self.from.elapsed().as_secs();
        let fresh = total.saturating_sub(self.noted_seconds);
        self.noted_seconds = total;
        fresh
    }
}

struct Playing<'a>(&'a Mutex<Option<Running>>);

impl Drop for Playing<'_> {
    fn drop(&mut self) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = None;
    }
}

impl Game {
    /// `settings` is the file of the launcher's own settings, `logs` the folder the game's output goes to, one file per instance.
    pub fn new(settings: impl Into<PathBuf>, logs: impl Into<PathBuf>) -> Self {
        Self {
            settings: settings.into(),
            logs: logs.into(),
            playing: Mutex::new(None),
            saving: tokio::sync::Mutex::new(()),
            java: JavaProbe::default(),
            has_window: window::has_window,
            playtime_save: PLAYTIME_SAVE,
        }
    }

    #[cfg(test)]
    fn seeing_windows(mut self, has_window: fn(u32) -> bool) -> Self {
        self.has_window = has_window;
        self
    }

    #[cfg(test)]
    fn saving_playtime_every(mut self, every: Duration) -> Self {
        self.playtime_save = every;
        self
    }

    /// Whether the game that is running, if any, is the one of the instance with this ID.
    pub fn is_running(&self, id: &InstanceId) -> bool {
        self.playing().as_ref().is_some_and(|run| run.id == *id)
    }

    /// Whether a game is running, of whichever instance.
    pub fn is_any_running(&self) -> bool {
        self.playing().is_some()
    }

    /// The instance whose game is running, if one is.
    pub fn running(&self) -> Option<InstanceId> {
        self.playing().as_ref().map(|run| run.id.clone())
    }

    /// Ends the running game when it is the one of this instance. Answers whether there was one to end; `play` then returns with `stopped`.
    pub fn stop(&self, id: &InstanceId) -> bool {
        let playing = self.playing();
        let Some(run) = playing.as_ref().filter(|run| run.id == *id) else {
            return false;
        };
        run.stop.notify_one();
        true
    }

    /// What the window opens on: what it showed when the launcher last closed (the Library until an instance was opened), with the Library in front when the player starts there.
    pub async fn opening(&self) -> Opening {
        let _saving = self.saving.lock().await;
        let launcher: LauncherSettings = settings::load(&self.settings).await;
        Opening::of(launcher.last_view, launcher.start_page)
    }

    /// Stores what the window shows now, for the next start.
    pub async fn set_last_view(&self, view: LastView) -> Result<(), GameError> {
        let _saving = self.saving.lock().await;
        let mut launcher = self.launcher_settings_to_change().await?;
        if launcher.last_view != view {
            launcher.last_view = view;
            settings::save(&self.settings, &launcher)
                .await
                .map_err(GameError::Settings)?;
        }
        Ok(())
    }

    /// The launcher's memory setting and this instance's own, when it has one.
    pub async fn memory(&self, instance: &Instance) -> MemorySettings {
        let _saving = self.saving.lock().await;
        let (launcher, own) = self.settings(instance).await;
        memory::settings(
            launcher.memory_mb,
            own.custom_memory_mb,
            memory::total_memory_mb(),
        )
    }

    /// Gives this instance a memory setting of its own. `None` takes it away, so the launcher's applies again.
    pub async fn set_custom_memory(
        &self,
        instance: &Instance,
        memory_mb: Option<u64>,
    ) -> Result<MemorySettings, GameError> {
        let _saving = self.saving.lock().await;
        let (launcher, mut own) = self.settings_to_change(instance).await?;
        let wanted = memory::settings(launcher.memory_mb, memory_mb, memory::total_memory_mb());
        if own.custom_memory_mb != wanted.custom_mb {
            own.custom_memory_mb = wanted.custom_mb;
            save_own(instance, &own)
                .await
                .map_err(GameError::Settings)?;
        }
        Ok(wanted)
    }

    /// Whether the player may add, update, switch off and delete the content of this instance. Off until it is turned on.
    pub async fn content_management(&self, instance: &Instance) -> bool {
        let _saving = self.saving.lock().await;
        let (_, own) = self.settings(instance).await;
        own.content_management
    }

    /// When the game of this instance was last started, in seconds since 1970. `None` until it has been.
    pub async fn last_played(&self, instance: &Instance) -> Option<u64> {
        let _saving = self.saving.lock().await;
        let (_, own) = self.settings(instance).await;
        own.last_played_at
    }

    /// How much this instance has been played: the last start and the time in all.
    pub async fn playtime(&self, instance: &Instance) -> Playtime {
        let _saving = self.saving.lock().await;
        let (_, own) = self.settings(instance).await;
        Playtime {
            last_played_at: own.last_played_at,
            played_seconds: own.played_seconds,
        }
    }

    async fn note_played(&self, instance: &Instance) {
        self.note(instance, "when it was played", |own| {
            own.last_played_at = Some(seconds_now());
        })
        .await;
    }

    async fn note_time_played(&self, instance: &Instance, seconds: u64) {
        if seconds == 0 {
            return;
        }
        self.note(instance, "the time it was played", |own| {
            own.played_seconds = own.played_seconds.saturating_add(seconds);
        })
        .await;
    }

    async fn note(
        &self,
        instance: &Instance,
        what: &str,
        change: impl FnOnce(&mut InstanceSettings),
    ) {
        let _saving = self.saving.lock().await;
        let Some(mut own) = settings::load_readable(&settings_of(instance)).await else {
            log::warn!(
                "did not note {what} of {}: its settings cannot be read",
                instance.id
            );
            return;
        };
        if let Err(error) = self.launcher_settings_with(instance, &mut own).await {
            log::warn!("did not note {what} of {}: {error}", instance.id);
            return;
        }
        change(&mut own);
        if let Err(error) = save_own(instance, &own).await {
            log::warn!("could not note {what} of {}: {error}", instance.id);
        }
    }

    /// How many files download at once. The default until chosen otherwise.
    pub async fn parallel_downloads(&self) -> ParallelDownloads {
        let _saving = self.saving.lock().await;
        let launcher: LauncherSettings = settings::load(&self.settings).await;
        launcher.parallel_downloads
    }

    /// The least finished files that count as updates and as a project's newest. Everything until chosen otherwise.
    pub async fn release_level(&self) -> ReleaseLevel {
        let _saving = self.saving.lock().await;
        let launcher: LauncherSettings = settings::load(&self.settings).await;
        launcher.update_releases
    }

    /// The size of the window's text and controls, as the window is built. 100 percent until chosen otherwise.
    pub async fn interface_scale(&self) -> InterfaceScale {
        let _saving = self.saving.lock().await;
        let launcher: LauncherSettings = settings::load(&self.settings).await;
        launcher.interface_scale
    }

    /// The colours of the window. Dark until chosen otherwise.
    pub async fn theme(&self) -> Theme {
        let _saving = self.saving.lock().await;
        let launcher: LauncherSettings = settings::load(&self.settings).await;
        launcher.theme
    }

    /// Which notices the player wants and whether they reach the desktop. All on until chosen otherwise.
    pub async fn notifications(&self) -> Notifications {
        let _saving = self.saving.lock().await;
        let launcher: LauncherSettings = settings::load(&self.settings).await;
        launcher.notifications()
    }

    /// Whether a new version of the launcher is offered or installed at start. Offered until chosen otherwise.
    pub async fn launcher_updates(&self) -> LauncherUpdates {
        let _saving = self.saving.lock().await;
        let launcher: LauncherSettings = settings::load(&self.settings).await;
        launcher.launcher_updates
    }

    /// What the launcher does with its window around a run of the game, as the player set it.
    pub async fn during_game(&self) -> DuringGame {
        let _saving = self.saving.lock().await;
        let launcher: LauncherSettings = settings::load(&self.settings).await;
        DuringGame::of(&launcher)
    }

    /// Whether the worlds played in this instance are backed up once its game has ended, and how many backups of a world stay.
    pub async fn auto_backups(&self, instance: &Instance) -> AutoBackups {
        let _saving = self.saving.lock().await;
        let (launcher, own) = self.settings(instance).await;
        AutoBackups::of(&launcher, &own)
    }

    /// What the window needs before it is built, read from the settings in one go.
    pub async fn window_settings(&self) -> WindowSettings {
        let _saving = self.saving.lock().await;
        let launcher: LauncherSettings = settings::load(&self.settings).await;
        WindowSettings {
            interface_scale: launcher.interface_scale,
            theme: launcher.theme,
            system_window_frame: launcher.system_window_frame,
        }
    }

    /// Starts the game of this instance and returns when it has ended. With `quick_play`, the game joins that server or opens that world instead of showing its title screen, when its version can. `on_window` is called once, when the game shows its window.
    pub async fn play(
        &self,
        instance: &Instance,
        profile: &LaunchProfile,
        player: Player,
        quick_play: Option<QuickPlay<'_>>,
        on_window: impl FnOnce(),
    ) -> Result<GameExit, GameError> {
        self.play_when(
            instance,
            profile,
            player,
            quick_play,
            || Ok(()),
            on_window,
            Around {
                before: || async {},
                after: |(), _| async { None },
            },
        )
        .await
    }

    /// Starts the game as `play` does, once `allowed` lets it. `allowed` is asked after the game counts as running, so whatever it asks about and that checks `is_any_running` before it starts cannot start next to this game. The steps of `around` run while the game still counts as running: `before` once the pre-launch command has run, `after` once the game has ended and before the post-exit command.
    #[allow(clippy::too_many_arguments)]
    pub async fn play_when<Noted, Before, After>(
        &self,
        instance: &Instance,
        profile: &LaunchProfile,
        player: Player,
        quick_play: Option<QuickPlay<'_>>,
        allowed: impl FnOnce() -> Result<(), GameError>,
        on_window: impl FnOnce(),
        around: Around<impl FnOnce() -> Before, impl FnOnce(Noted, bool) -> After>,
    ) -> Result<GameExit, GameError>
    where
        Before: Future<Output = Noted>,
        After: Future<Output = Option<BackupsMade>>,
    {
        let (_playing, stop) = self.claim(&instance.id).ok_or(GameError::AlreadyRunning)?;
        allowed()?;
        let (launcher, own) = {
            let _saving = self.saving.lock().await;
            self.settings(instance).await
        };
        let memory_mb = memory::settings(
            launcher.memory_mb,
            own.custom_memory_mb,
            memory::total_memory_mb(),
        )
        .in_effect_mb();
        let jvm = self.jvm_for_launch(&launcher, &own, profile).await?;
        let window = GameWindow::of(&launcher, &own);
        let hooks = Hooks::of(&launcher, &own);
        let folder = instance.folder();
        let log = self.log_of(instance);
        for needed in [folder, &profile.natives_dir] {
            fs::create_dir_all(needed)
                .await
                .map_err(GameError::Folder)?;
        }
        let context = HookContext {
            name: instance.name.clone(),
            id: instance.folder_name(),
            dir: folder.to_path_buf(),
            java: jvm.java.clone(),
            java_args: java_args(memory_mb, &jvm.flags),
        };
        let variables = context.variables();
        let run_hook = |hook: Hook| {
            let words = hooks::words(hook, hooks.command(hook), &variables);
            let (environment, variables, stop) = (&jvm.environment, &variables, &stop);
            async move { hooks::run(hook, &words, folder, environment, variables, stop).await }
        };
        if run_hook(Hook::PreLaunch).await? == Ran::Stopped {
            return Ok(GameExit::stopped_early());
        }
        let noted = (around.before)().await;
        let version = profile
            .values
            .get("version_name")
            .map_or("", String::as_str);
        let wrapper = hooks::words(Hook::Wrapper, &hooks.wrapper, &variables);
        let through = match wrapper.is_empty() {
            true => String::new(),
            false => format!(" through {}", wrapper.join(" ")),
        };
        let headline = match quick_play {
            Some(quick_play) => format!(
                "Starting Minecraft {version} for {} with {memory_mb} MB {quick_play}{window} using {}{through}",
                player.name, jvm.note
            ),
            None => format!(
                "Starting Minecraft {version} for {} with {memory_mb} MB{window} using {}{through}",
                player.name, jvm.note
            ),
        };
        let (output, errors) = open_log(&log, &headline).await;

        let mut command = match wrapper.split_first() {
            Some((program, rest)) => {
                let mut command = Command::new(program);
                command.args(rest).arg(&jvm.java);
                command
            }
            None => Command::new(&jvm.java),
        };
        let mut game = command
            .args(arguments(
                profile, &player, folder, memory_mb, &jvm.flags, quick_play, &window,
            ))
            .envs(jvm.environment.iter().map(|(name, value)| (name, value)))
            .envs(variables.iter().map(|(name, value)| (*name, value)))
            .current_dir(folder)
            .stdin(Stdio::null())
            .stdout(output)
            .stderr(errors)
            .spawn()
            .map_err(|error| match wrapper.is_empty() {
                true => GameError::Start(error),
                false => GameError::Hook(HookFailure {
                    hook: Hook::Wrapper,
                    problem: format!("The wrapper command could not be started: {error}."),
                    output: String::new(),
                }),
            })?;
        drop(player);
        log::info!("{headline}");
        self.note_played(instance).await;

        let process = game.id();
        let mut on_window = Some(on_window);
        let mut poll = tokio::time::interval(WINDOW_POLL);
        let give_up = Instant::now() + WINDOW_WAIT;
        let mut save = tokio::time::interval(self.playtime_save);
        save.set_missed_tick_behavior(MissedTickBehavior::Delay);
        let mut counted: Option<Counted> = None;
        let mut stopped = false;
        let status = loop {
            tokio::select! {
                status = game.wait() => break status.map_err(GameError::Wait)?,
                _ = stop.notified() => {
                    if stopped {
                        continue;
                    }
                    on_window = None;
                    match game.start_kill() {
                        Ok(()) => stopped = true,
                        Err(error) => log::warn!("could not end Minecraft: {error}"),
                    }
                }
                _ = poll.tick(), if on_window.is_some() => {
                    let shown = process.is_some_and(self.has_window);
                    if shown || Instant::now() > give_up {
                        if let Some(on_window) = on_window.take().filter(|_| shown) {
                            counted = Some(Counted::now());
                            save.reset();
                            on_window();
                        }
                    }
                }
                _ = save.tick(), if counted.is_some() => {
                    if let Some(counted) = &mut counted {
                        self.note_time_played(instance, counted.fresh_seconds()).await;
                    }
                }
            }
        };
        if let Some(mut counted) = counted {
            self.note_time_played(instance, counted.fresh_seconds())
                .await;
        }

        let crashed = !stopped && !status.success();
        let cause = match crashed {
            true => crash::cause(&log, &jvm.flags).await,
            false => None,
        };
        if crashed {
            log::warn!(
                "Minecraft ended with code {:?}, known cause: {cause:?}",
                status.code()
            );
        } else if stopped {
            log::info!("Minecraft was stopped");
        } else {
            log::info!("Minecraft was closed");
        }
        let after = (around.after)(noted, crashed || stopped);
        tokio::pin!(after);
        let backups = loop {
            tokio::select! {
                made = &mut after => break made,
                _ = stop.notified() => {}
            }
        };
        let post_exit = run_hook(Hook::PostExit).await.err();
        Ok(GameExit {
            crashed,
            stopped,
            code: status.code(),
            cause,
            post_exit,
            backups,
        })
    }

    /// Uploads the output of the last run of this instance and answers with the address it can be read at.
    pub async fn share_log(
        &self,
        instance: &Instance,
        share: &LogShare,
    ) -> Result<String, GameError> {
        Ok(share.share(&self.log_of(instance)).await?)
    }

    /// Uploads the launcher's own log, as `share_log` does a game's, and answers with the address it can be read at.
    pub async fn share_launcher_log(&self, share: &LogShare) -> Result<String, GameError> {
        Ok(share.share(&self.logs.join(LAUNCHER_LOG)).await?)
    }

    /// Deletes the output the game of this instance left behind. For an instance that is gone.
    pub async fn remove_logs(&self, instance: &Instance) {
        let log = self.log_of(instance);
        for file in [log.with_extension(PREVIOUS_LOG_SUFFIX), log] {
            if let Err(error) = settings::remove(&file).await {
                log::warn!("could not remove {}: {error}", file.display());
            }
        }
    }

    /// What the log folder holds, with what `remove_old_logs` would free.
    pub async fn logs_usage(&self, instances: &[Instance]) -> LogsUsage {
        let old = self.old_logs(instances);
        tokio::task::spawn_blocking(move || logs::usage(&old))
            .await
            .unwrap_or_default()
    }

    /// Deletes the earlier logs: the launcher's rotated ones, the output of the games before the last and of modpacks that are gone, and the game's own archived logs in each modpack whose game is not running. Answers the bytes freed.
    pub async fn remove_old_logs(&self, instances: &[Instance]) -> u64 {
        let old = self.old_logs(instances);
        tokio::task::spawn_blocking(move || logs::remove(&old))
            .await
            .unwrap_or_default()
    }

    fn old_logs(&self, instances: &[Instance]) -> OldLogs {
        let mut kept = HashSet::from([self.logs.join(LAUNCHER_LOG)]);
        let mut archives = Vec::new();
        for instance in instances {
            let log = self.log_of(instance);
            if self.is_running(&instance.id) {
                kept.insert(log.with_extension(PREVIOUS_LOG_SUFFIX));
            } else {
                archives.push(instance.folder().join(logs::GAME_LOGS_DIR));
            }
            kept.insert(log);
        }
        OldLogs {
            folder: self.logs.clone(),
            kept,
            archives,
        }
    }

    fn log_of(&self, instance: &Instance) -> PathBuf {
        let name = format!("{LOG_PREFIX}{}.{LOG_SUFFIX}", instance.folder_name());
        self.logs.join(name)
    }

    fn claim(&self, id: &InstanceId) -> Option<(Playing<'_>, Arc<Notify>)> {
        let mut playing = self.playing();
        if playing.is_some() {
            return None;
        }
        let stop = Arc::new(Notify::new());
        *playing = Some(Running {
            id: id.clone(),
            stop: stop.clone(),
        });
        Some((Playing(&self.playing), stop))
    }

    fn playing(&self) -> MutexGuard<'_, Option<Running>> {
        self.playing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(crate) async fn settings(
        &self,
        instance: &Instance,
    ) -> (LauncherSettings, InstanceSettings) {
        let mut own = settings::load(&settings_of(instance)).await;
        let launcher = match self.launcher_settings_with(instance, &mut own).await {
            Ok(launcher) => launcher,
            Err(_) => LauncherSettings {
                memory_mb: own.memory_before_launcher_settings.take(),
                ..LauncherSettings::default()
            },
        };
        (launcher, own)
    }

    pub(crate) async fn settings_to_change(
        &self,
        instance: &Instance,
    ) -> Result<(LauncherSettings, InstanceSettings), GameError> {
        let mut own = settings::load_to_change(&settings_of(instance))
            .await
            .map_err(GameError::UnreadableSettings)?;
        let launcher = self.launcher_settings_with(instance, &mut own).await?;
        Ok((launcher, own))
    }

    pub(crate) async fn launcher_settings_to_change(&self) -> Result<LauncherSettings, GameError> {
        settings::load_to_change(&self.settings)
            .await
            .map_err(GameError::UnreadableSettings)
    }

    async fn launcher_settings_with(
        &self,
        instance: &Instance,
        own: &mut InstanceSettings,
    ) -> Result<LauncherSettings, GameError> {
        let mut launcher = self.launcher_settings_to_change().await?;
        if let Some(before) = own.memory_before_launcher_settings.take() {
            let moved = self.move_memory(before, &mut launcher, instance, own).await;
            if let Err(error) = moved {
                log::warn!("could not move the memory setting to the launcher's settings: {error}");
                own.memory_before_launcher_settings = Some(before);
                return Err(GameError::Settings(error));
            }
        }
        Ok(launcher)
    }

    async fn move_memory(
        &self,
        before: u64,
        launcher: &mut LauncherSettings,
        instance: &Instance,
        own: &mut InstanceSettings,
    ) -> io::Result<()> {
        match launcher.memory_mb {
            None => {
                launcher.memory_mb = Some(before);
                settings::save(&self.settings, launcher).await?;
            }
            Some(now) if now != before && own.custom_memory_mb.is_none() => {
                own.custom_memory_mb = Some(before);
            }
            Some(_) => {}
        }
        save_own(instance, own).await
    }
}

fn seconds_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

pub(crate) fn settings_of(instance: &Instance) -> PathBuf {
    instance.folder().join(SETTINGS_FILE)
}

pub(crate) async fn save_own(instance: &Instance, own: &InstanceSettings) -> io::Result<()> {
    let path = settings_of(instance);
    if *own == InstanceSettings::default() {
        return settings::remove(&path).await;
    }
    settings::save(&path, own).await
}

async fn open_log(log: &Path, headline: &str) -> (Stdio, Stdio) {
    let kept = fs::rename(log, log.with_extension(PREVIOUS_LOG_SUFFIX)).await;
    if let Err(error) = kept.as_ref().map_err(io::Error::kind) {
        if error != io::ErrorKind::NotFound {
            log::warn!("could not keep the game log of the run before: {error}");
        }
    }
    match create_log(log, headline).await {
        Ok(streams) => streams,
        Err(error) => {
            log::warn!("the game runs without a log file: {error}");
            (Stdio::null(), Stdio::null())
        }
    }
}

async fn create_log(log: &Path, headline: &str) -> io::Result<(Stdio, Stdio)> {
    if let Some(folder) = log.parent() {
        fs::create_dir_all(folder).await?;
    }
    let mut file = File::create(log).await?;
    file.write_all(format!("{headline}\n").as_bytes()).await?;
    file.flush().await?;
    let file = file.into_std().await;
    Ok((file.try_clone()?.into(), file.into()))
}

fn arguments(
    profile: &LaunchProfile,
    player: &Player,
    game_directory: &Path,
    memory_mb: u64,
    jvm_flags: &[String],
    quick_play: Option<QuickPlay<'_>>,
    window: &GameWindow,
) -> Vec<String> {
    let width = window.size.map(|size| size.width.to_string());
    let height = window.size.map(|size| size.height.to_string());
    let mut values: HashMap<&str, &str> = profile
        .values
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    let game_directory = game_directory.to_string_lossy();
    values.extend([
        ("auth_player_name", player.name.as_str()),
        ("auth_uuid", player.uuid.as_str()),
        ("auth_access_token", player.access_token.as_str()),
        ("auth_xuid", ""),
        ("clientid", ""),
        ("user_type", USER_TYPE),
        ("game_directory", &*game_directory),
        ("launcher_name", LAUNCHER_NAME),
        ("launcher_version", env!("CARGO_PKG_VERSION")),
    ]);
    let joining = quick_play.and_then(|quick_play| {
        let arguments = profile.feature_arguments.get(quick_play.feature());
        if arguments.is_none() {
            log::warn!(
                "this version of Minecraft cannot start {quick_play}, it opens on the title screen"
            );
        }
        values.insert(quick_play.placeholder(), quick_play.target());
        arguments
    });
    if let (Some(width), Some(height)) = (&width, &height) {
        values.insert("resolution_width", width);
        values.insert("resolution_height", height);
    }

    let fill = |argument: &String| substitute(argument, &values);
    let mut arguments: Vec<String> = profile.jvm_arguments.iter().map(fill).collect();
    arguments.push(format!("-Xmx{memory_mb}M"));
    arguments.extend(jvm_flags.iter().cloned());
    arguments.push(profile.main_class.clone());
    arguments.extend(profile.game_arguments.iter().map(fill));
    arguments.extend(joining.into_iter().flatten().map(fill));
    arguments.extend(window.arguments(profile).iter().map(fill));
    arguments
}

/// The memory and the player's flags as one line for a hook, a flag with a space in it quoted.
fn java_args(memory_mb: u64, flags: &[String]) -> String {
    let mut line = format!("-Xmx{memory_mb}M");
    for flag in flags {
        line.push(' ');
        match flag.contains(char::is_whitespace) {
            true => {
                line.push('"');
                line.push_str(flag);
                line.push('"');
            }
            false => line.push_str(flag),
        }
    }
    line
}

fn substitute(argument: &str, values: &HashMap<&str, &str>) -> String {
    let mut filled = String::with_capacity(argument.len());
    let mut rest = argument;
    while let Some(start) = rest.find("${") {
        let Some(length) = rest[start..].find('}') else {
            break;
        };
        let name = &rest[start + 2..start + length];
        filled.push_str(&rest[..start]);
        match values.get(name) {
            Some(value) => filled.push_str(value),
            None => filled.push_str(&rest[start..=start + length]),
        }
        rest = &rest[start + length + 1..];
    }
    filled.push_str(rest);
    filled
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, sync::OnceLock};

    use launcher_install::InstallError;

    use super::*;
    use crate::{
        changes::{LauncherChange, OptionsChange},
        game_window::WindowSize,
        jvm_settings::{JavaSetting, JvmContext},
        testing::{
            game_in, hook_script, instance_in, other_instance_in, scratch_dir, wrapper_script,
        },
    };

    const TOKEN: &str = "secret-token";

    fn profile(java: PathBuf, natives_dir: PathBuf) -> LaunchProfile {
        LaunchProfile {
            java,
            java_major: 21,
            main_class: "net.minecraft.client.main.Main".into(),
            jvm_arguments: vec![
                "-Djava.library.path=${natives_directory}".into(),
                "-Dminecraft.launcher.brand=${launcher_name}".into(),
                "-cp".into(),
                "${classpath}".into(),
            ],
            game_arguments: vec![
                "--username".into(),
                "${auth_player_name}".into(),
                "--version".into(),
                "${version_name}".into(),
                "--gameDir".into(),
                "${game_directory}".into(),
                "--uuid".into(),
                "${auth_uuid}".into(),
                "--accessToken".into(),
                "${auth_access_token}".into(),
                "--clientId".into(),
                "${clientid}".into(),
                "--userType".into(),
                "${user_type}".into(),
                "--quickPlayPath".into(),
                "${quickPlayPath}".into(),
            ],
            feature_arguments: BTreeMap::from([(
                "is_quick_play_multiplayer".to_owned(),
                vec![
                    "--quickPlayMultiplayer".to_owned(),
                    "${quickPlayMultiplayer}".to_owned(),
                ],
            )]),
            values: BTreeMap::from([
                ("version_name", "1.21.1".to_owned()),
                ("natives_directory", "natives".to_owned()),
                ("classpath", "lwjgl.jar;client.jar".to_owned()),
            ]),
            natives_dir,
        }
    }

    fn player(name: &str) -> Player {
        Player {
            name: name.into(),
            uuid: "069a79f444e94726a5befca90e38aaf5".into(),
            access_token: TOKEN.into(),
        }
    }

    #[cfg(windows)]
    const FAKE_JAVA: (&str, &str) = (
        "java.cmd",
        "@echo off\r\necho game output\r\necho %* | findstr /C:\"sleeper\" >nul && ping -n 3 127.0.0.1 >nul\r\necho %* | findstr /C:\"crasher\" >nul && exit /b 3\r\necho %* | findstr /C:\"hungry\" >nul && echo java.lang.OutOfMemoryError: Java heap space&& exit /b 1\r\nexit /b 0\r\n",
    );
    #[cfg(not(windows))]
    const FAKE_JAVA: (&str, &str) = (
        "java.sh",
        "#!/bin/sh\necho game output\ncase \"$*\" in *sleeper*) sleep 2;; esac\ncase \"$*\" in *crasher*) exit 3;; esac\ncase \"$*\" in *hungry*) echo \"java.lang.OutOfMemoryError: Java heap space\"; exit 1;; esac\nexit 0\n",
    );

    fn fake_java() -> PathBuf {
        static JAVA: OnceLock<PathBuf> = OnceLock::new();
        JAVA.get_or_init(|| {
            let path = scratch_dir("fake-java").join(FAKE_JAVA.0);
            std::fs::write(&path, FAKE_JAVA.1).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            path
        })
        .clone()
    }

    const LOG: &str = "game-Createrington.log";
    const PREVIOUS_LOG: &str = "game-Createrington.previous.log";

    async fn game(test: &str) -> (Game, Instance, LaunchProfile, PathBuf) {
        let dir = scratch_dir(test);
        let game = game_in(&dir);
        let instance = instance_in(&dir).await;
        let profile = profile(fake_java(), dir.join("natives"));
        (game, instance, profile, dir)
    }

    const OTHER_LOG: &str = "game-Createrington (2).log";

    async fn set_launcher_memory(game: &Game, memory_mb: u64) -> Result<(), GameError> {
        game.save_launcher_settings(LauncherChange {
            memory_mb: Some(memory_mb),
            ..LauncherChange::default()
        })
        .await
        .map(|_| ())
    }

    #[test]
    fn command_line_fills_every_placeholder_it_knows() {
        let profile = profile(PathBuf::from("java"), PathBuf::from("natives"));
        let instance = Path::new("instances").join("staging");

        let flags = ["-XX:+UseZGC".to_owned(), "-Dfoo=bar".to_owned()];
        let arguments = arguments(
            &profile,
            &player("matej"),
            &instance,
            6144,
            &flags,
            None,
            &GameWindow::GAMES_OWN,
        );

        assert_eq!(
            arguments,
            [
                "-Djava.library.path=natives",
                "-Dminecraft.launcher.brand=createrington-launcher",
                "-cp",
                "lwjgl.jar;client.jar",
                "-Xmx6144M",
                "-XX:+UseZGC",
                "-Dfoo=bar",
                "net.minecraft.client.main.Main",
                "--username",
                "matej",
                "--version",
                "1.21.1",
                "--gameDir",
                &*instance.to_string_lossy(),
                "--uuid",
                "069a79f444e94726a5befca90e38aaf5",
                "--accessToken",
                TOKEN,
                "--clientId",
                "",
                "--userType",
                "msa",
                "--quickPlayPath",
                "${quickPlayPath}",
            ]
        );
    }

    #[test]
    fn the_window_is_asked_for_after_the_games_own_arguments_with_the_size_filled_in() {
        let mut profile = profile(PathBuf::from("java"), PathBuf::from("natives"));
        profile.feature_arguments.insert(
            "has_custom_resolution".to_owned(),
            vec![
                "--width".to_owned(),
                "${resolution_width}".to_owned(),
                "--height".to_owned(),
                "${resolution_height}".to_owned(),
            ],
        );
        let instance = Path::new("instances").join("staging");
        let window = GameWindow {
            size: Some(WindowSize {
                width: 1280,
                height: 720,
            }),
            fullscreen: true,
        };

        let sized = arguments(
            &profile,
            &player("matej"),
            &instance,
            6144,
            &[],
            Some(QuickPlay::Server("mc.createrington.com")),
            &window,
        );
        let games_own = arguments(
            &profile,
            &player("matej"),
            &instance,
            6144,
            &[],
            Some(QuickPlay::Server("mc.createrington.com")),
            &GameWindow::GAMES_OWN,
        );

        assert_eq!(sized[..games_own.len()], games_own[..]);
        assert_eq!(
            sized[games_own.len()..],
            ["--width", "1280", "--height", "720", "--fullscreen"]
        );
    }

    #[test]
    fn a_server_is_joined_through_the_quick_play_arguments_of_the_version() {
        let mut profile = profile(PathBuf::from("java"), PathBuf::from("natives"));
        let instance = Path::new("instances").join("staging");

        let joining = arguments(
            &profile,
            &player("matej"),
            &instance,
            6144,
            &[],
            Some(QuickPlay::Server("mc.createrington.com")),
            &GameWindow::GAMES_OWN,
        );
        let title_screen = arguments(
            &profile,
            &player("matej"),
            &instance,
            6144,
            &[],
            None,
            &GameWindow::GAMES_OWN,
        );
        assert_eq!(
            joining[title_screen.len()..],
            ["--quickPlayMultiplayer", "mc.createrington.com"]
        );
        assert_eq!(joining[..title_screen.len()], title_screen[..]);

        profile.feature_arguments.clear();
        let too_old = arguments(
            &profile,
            &player("matej"),
            &instance,
            6144,
            &[],
            Some(QuickPlay::Server("mc.createrington.com")),
            &GameWindow::GAMES_OWN,
        );
        assert_eq!(too_old, title_screen);
    }

    #[test]
    fn a_world_is_opened_through_the_singleplayer_quick_play_arguments() {
        let mut profile = profile(PathBuf::from("java"), PathBuf::from("natives"));
        profile.feature_arguments.insert(
            "is_quick_play_singleplayer".to_owned(),
            vec![
                "--quickPlaySingleplayer".to_owned(),
                "${quickPlaySingleplayer}".to_owned(),
            ],
        );
        let instance = Path::new("instances").join("staging");

        let opening = arguments(
            &profile,
            &player("matej"),
            &instance,
            6144,
            &[],
            Some(QuickPlay::World("New World (1)")),
            &GameWindow::GAMES_OWN,
        );
        let title_screen = arguments(
            &profile,
            &player("matej"),
            &instance,
            6144,
            &[],
            None,
            &GameWindow::GAMES_OWN,
        );
        assert_eq!(
            opening[title_screen.len()..],
            ["--quickPlaySingleplayer", "New World (1)"]
        );
        assert_eq!(
            QuickPlay::World("New World").to_string(),
            "in the world New World"
        );
        assert_eq!(
            QuickPlay::Server("mc.createrington.com").to_string(),
            "on mc.createrington.com"
        );
    }

    #[test]
    fn placeholders_are_filled_wherever_they_stand() {
        let values = HashMap::from([("a", "1"), ("b", "2")]);
        assert_eq!(substitute("${a}", &values), "1");
        assert_eq!(substitute("x=${a}:${b}:${c}!", &values), "x=1:2:${c}!");
        assert_eq!(substitute("no placeholder", &values), "no placeholder");
        assert_eq!(substitute("open ${a", &values), "open ${a");
        assert_eq!(substitute("", &values), "");
    }

    #[test]
    fn token_is_not_printed_with_the_player() {
        let printed = format!("{:?}", player("matej"));
        assert!(printed.contains("matej"));
        assert!(!printed.contains(TOKEN));
    }

    #[tokio::test]
    async fn game_that_closes_normally_did_not_crash_and_left_its_output() {
        let (game, instance, profile, dir) = game("play-ok").await;
        assert_eq!(game.last_played(&instance).await, None);
        let before = seconds_now();

        let exit = game
            .play(&instance, &profile, player("matej"), None, || {})
            .await
            .unwrap();

        assert_eq!(
            exit,
            GameExit {
                crashed: false,
                stopped: false,
                code: Some(0),
                cause: None,
                post_exit: None,
                backups: None,
            }
        );
        assert!(!game.is_running(&instance.id));
        assert!(dir.join("natives").is_dir());
        let log = std::fs::read_to_string(dir.join("logs").join(LOG)).unwrap();
        assert!(log.starts_with("Starting Minecraft 1.21.1 for matej with "));
        assert!(log.contains("game output"));
        assert!(!log.contains(TOKEN));
        let played = game.last_played(&instance).await.unwrap();
        assert!(played >= before && played <= seconds_now());
        let other = other_instance_in(&dir).await;
        assert_eq!(game.last_played(&other).await, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn game_that_ends_with_an_error_code_crashed() {
        let (game, instance, profile, dir) = game("play-crash").await;

        let exit = game
            .play(&instance, &profile, player("crasher"), None, || {})
            .await
            .unwrap();

        assert_eq!(
            exit,
            GameExit {
                crashed: true,
                stopped: false,
                code: Some(3),
                cause: None,
                post_exit: None,
                backups: None,
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn game_that_ran_out_of_memory_crashed_with_that_cause() {
        let (game, instance, profile, dir) = game("play-out-of-memory").await;

        let exit = game
            .play(&instance, &profile, player("hungry"), None, || {})
            .await
            .unwrap();

        assert_eq!(
            exit,
            GameExit {
                crashed: true,
                stopped: false,
                code: Some(1),
                cause: Some(CrashCause::OutOfMemory),
                post_exit: None,
                backups: None,
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn output_of_the_run_before_is_kept() {
        let (game, instance, profile, dir) = game("play-logs").await;

        game.play(&instance, &profile, player("first"), None, || {})
            .await
            .unwrap();
        game.play(&instance, &profile, player("second"), None, || {})
            .await
            .unwrap();

        let read = |name: &str| std::fs::read_to_string(dir.join("logs").join(name)).unwrap();
        assert!(read(LOG).contains("for second with"));
        assert!(read(PREVIOUS_LOG).contains("for first with"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn game_starts_even_when_its_log_cannot_be_written() {
        let dir = scratch_dir("play-no-log");
        std::fs::write(dir.join("logs"), b"a file where the folder should be").unwrap();
        let game = game_in(&dir);
        let instance = instance_in(&dir).await;
        let profile = profile(fake_java(), dir.join("natives"));

        let exit = game
            .play(&instance, &profile, player("matej"), None, || {})
            .await
            .unwrap();

        assert!(!exit.crashed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn every_instance_has_its_own_log_and_takes_it_along_when_it_goes() {
        let (game, instance, profile, dir) = game("play-two-logs").await;
        let other = other_instance_in(&dir).await;
        let logs = dir.join("logs");

        for name in ["first", "again"] {
            game.play(&instance, &profile, player(name), None, || {})
                .await
                .unwrap();
        }
        game.play(&other, &profile, player("second"), None, || {})
            .await
            .unwrap();

        let read = |name: &str| std::fs::read_to_string(logs.join(name)).unwrap();
        assert!(read(LOG).contains("for again with"));
        assert!(read(PREVIOUS_LOG).contains("for first with"));
        assert!(read(OTHER_LOG).contains("for second with"));

        game.remove_logs(&instance).await;

        assert!(!logs.join(LOG).exists());
        assert!(!logs.join(PREVIOUS_LOG).exists());
        assert!(read(OTHER_LOG).contains("for second with"));
        game.remove_logs(&instance).await;
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn log_of_the_run_before_held_open_does_not_stop_the_game() {
        use std::os::windows::fs::OpenOptionsExt;

        let (game, instance, profile, dir) = game("play-held-log").await;
        game.play(&instance, &profile, player("first"), None, || {})
            .await
            .unwrap();
        game.play(&instance, &profile, player("second"), None, || {})
            .await
            .unwrap();
        let previous = dir.join("logs").join(PREVIOUS_LOG);
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&previous)
            .unwrap();

        let exit = game
            .play(&instance, &profile, player("third"), None, || {})
            .await
            .unwrap();

        assert!(!exit.crashed);
        drop(held);
        let read = |name: &str| std::fs::read_to_string(dir.join("logs").join(name)).unwrap();
        assert!(read(LOG).contains("for third with"));
        assert!(read(PREVIOUS_LOG).contains("for first with"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn one_game_runs_at_a_time_and_it_is_the_game_of_its_instance() {
        let (game, instance, profile, dir) = game("play-twice").await;
        let other = other_instance_in(&dir).await;
        let game = std::sync::Arc::new(game);
        assert!(!game.is_running(&instance.id));
        assert!(!game.is_any_running());

        let first = tokio::spawn({
            let (game, instance, profile) = (game.clone(), instance.clone(), profile.clone());
            async move {
                game.play(&instance, &profile, player("sleeper"), None, || {})
                    .await
            }
        });
        let started = async {
            while !game.is_running(&instance.id) {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(10), started)
            .await
            .unwrap();
        assert!(!game.is_running(&other.id));
        assert!(game.is_any_running());

        for refused in [&instance, &other] {
            let second = game
                .play(refused, &profile, player("matej"), None, || {})
                .await;
            assert!(matches!(second, Err(GameError::AlreadyRunning)));
        }
        assert!(game.is_running(&instance.id));

        assert!(!first.await.unwrap().unwrap().crashed);
        assert!(!game.is_running(&instance.id));
        assert!(!game.is_any_running());
        let exit = game
            .play(&other, &profile, player("matej"), None, || {})
            .await;
        assert!(!exit.unwrap().crashed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn game_stopped_by_the_player_ends_and_did_not_crash() {
        let (game, instance, profile, dir) = game("play-stop").await;
        let other = other_instance_in(&dir).await;
        let game = std::sync::Arc::new(game);
        assert!(!game.stop(&instance.id));

        let run = tokio::spawn({
            let (game, instance, profile) = (game.clone(), instance.clone(), profile.clone());
            async move {
                game.play(&instance, &profile, player("sleeper"), None, || {})
                    .await
            }
        });
        let started = async {
            while !game.is_running(&instance.id) {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(10), started)
            .await
            .unwrap();
        assert!(!game.stop(&other.id));
        assert!(game.is_running(&instance.id));
        assert!(game.stop(&instance.id));

        let exit = tokio::time::timeout(Duration::from_secs(1), run)
            .await
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(exit.stopped);
        assert!(!exit.crashed);
        assert_eq!(exit.cause, None);
        assert!(!game.is_any_running());
        assert!(!game.stop(&instance.id));

        let again = game
            .play(&instance, &profile, player("matej"), None, || {})
            .await
            .unwrap();
        assert!(!again.stopped);
        assert!(!again.crashed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn game_starts_with_the_launchers_flags_and_variables_unless_the_instance_has_its_own() {
        let (game, instance, profile, dir) = game("play-launcher-jvm").await;
        let read_log = || std::fs::read_to_string(dir.join("logs").join(LOG)).unwrap();
        game.save_launcher_settings(LauncherChange {
            extra_flags: Some("-XX:+UseZGC".into()),
            extra_flags_on: Some(true),
            environment: Some("LAUNCHER_VAR=1".into()),
            environment_on: Some(true),
            ..LauncherChange::default()
        })
        .await
        .unwrap();

        game.play(&instance, &profile, player("matej"), None, || {})
            .await
            .unwrap();
        let headline = read_log();
        assert!(headline.contains("flags: -XX:+UseZGC"), "{headline}");
        assert!(headline.contains("environment: LAUNCHER_VAR"), "{headline}");

        game.save_options(
            &instance,
            JvmContext {
                profile: None,
                others: &[],
            },
            OptionsChange {
                extra_flags: Some("-Dfoo=bar".into()),
                extra_flags_on: Some(true),
                environment_on: Some(true),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap();
        game.play(&instance, &profile, player("matej"), None, || {})
            .await
            .unwrap();
        let headline = read_log();
        assert!(headline.contains("flags: -Dfoo=bar"), "{headline}");
        assert!(!headline.contains("UseZGC"), "{headline}");
        assert!(!headline.contains("environment:"), "{headline}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_java_picked_in_settings_that_cannot_start_the_game_yields_to_the_launchers_own() {
        let (game, instance, profile, dir) = game("play-launcher-java").await;
        let not_java = dir.join("not-java.txt");
        std::fs::write(&not_java, b"not a program").unwrap();
        let settings_file = dir.join("settings.json");
        std::fs::write(
            &settings_file,
            format!(
                r#"{{"javaPath":{}}}"#,
                serde_json::to_string(&not_java).unwrap()
            ),
        )
        .unwrap();

        let exit = game
            .play(&instance, &profile, player("matej"), None, || {})
            .await
            .unwrap();
        assert!(!exit.crashed);
        let headline = std::fs::read_to_string(dir.join("logs").join(LOG)).unwrap();
        assert!(
            headline.contains(&format!("using {}", profile.java.display())),
            "{headline}"
        );
        let shown = game
            .jvm(
                &instance,
                JvmContext {
                    profile: Some(&profile),
                    others: &[],
                },
            )
            .await;
        match shown.java {
            JavaSetting::Launcher { problem, .. } => {
                let problem = problem.unwrap();
                assert!(
                    problem.contains("instead of the one picked in Settings"),
                    "{problem}"
                );
            }
            own => panic!("{own:?}"),
        }

        std::fs::write(
            instance.folder().join("launcher.json"),
            format!(
                r#"{{"javaPath":{}}}"#,
                serde_json::to_string(&not_java).unwrap()
            ),
        )
        .unwrap();
        let refused = game
            .play(&instance, &profile, player("matej"), None, || {})
            .await;
        assert!(matches!(refused, Err(GameError::Java(_))), "{refused:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn java_that_is_missing_is_reported() {
        let (game, instance, mut profile, dir) = game("play-missing").await;
        profile.java = dir.join("no-such-java");

        let result = game
            .play(&instance, &profile, player("matej"), None, || {})
            .await;

        assert!(matches!(result, Err(GameError::Start(_))));
        assert!(!game.is_running(&instance.id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_game_that_is_not_allowed_is_asked_about_while_it_counts_as_running() {
        let (game, instance, profile, dir) = game("play-not-allowed").await;

        let result = game
            .play_when(
                &instance,
                &profile,
                player("matej"),
                None,
                || {
                    assert!(game.is_running(&instance.id));
                    Err(GameError::from(InstallError::Repairing))
                },
                || {},
                Around {
                    before: || async {},
                    after: |(), _| async { None },
                },
            )
            .await;

        assert!(matches!(
            result,
            Err(GameError::Install(InstallError::Repairing))
        ));
        assert!(!game.is_any_running());
        assert!(!dir.join("logs").join(LOG).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn instance_keeps_its_own_memory_until_it_is_taken_away() {
        let (game, instance, _profile, dir) = game("play-memory-custom").await;
        let launcher_mb = game.memory(&instance).await.min_mb;
        set_launcher_memory(&game, launcher_mb).await.unwrap();
        let instance_file = instance.folder().join("launcher.json");

        let custom = game
            .set_custom_memory(&instance, Some(launcher_mb + 1024))
            .await
            .unwrap();
        assert_eq!(custom.custom_mb, Some(launcher_mb + 1024));
        assert_eq!(custom.in_effect_mb(), launcher_mb + 1024);
        assert_eq!(custom.launcher_mb, launcher_mb);
        assert_eq!(game.memory(&instance).await, custom);
        assert!(instance_file.is_file());
        let other = other_instance_in(&dir).await;
        assert_eq!(game.memory(&other).await.custom_mb, None);
        assert_eq!(game.memory(&other).await.in_effect_mb(), launcher_mb);

        let back = game.set_custom_memory(&instance, None).await.unwrap();
        assert_eq!(back.custom_mb, None);
        assert_eq!(back.in_effect_mb(), launcher_mb);
        assert_eq!(game.memory(&instance).await, back);
        assert!(!instance_file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn storing_what_is_already_stored_writes_no_file() {
        let (game, instance, _profile, dir) = game("play-memory-unchanged").await;

        game.set_custom_memory(&instance, None).await.unwrap();
        assert!(!instance.folder().join("launcher.json").exists());

        let stored = game.memory(&instance).await.min_mb;
        set_launcher_memory(&game, stored).await.unwrap();
        std::fs::write(
            dir.join("settings.json"),
            format!(r#"{{"memoryMb":{stored},"somethingNewer":true}}"#),
        )
        .unwrap();
        set_launcher_memory(&game, stored).await.unwrap();

        let untouched = std::fs::read_to_string(dir.join("settings.json")).unwrap();
        assert!(untouched.contains("somethingNewer"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn memory_set_before_the_launcher_had_settings_becomes_the_launchers() {
        let (game, instance, _profile, dir) = game("play-memory-moved").await;
        let instance_file = instance.folder().join("launcher.json");
        std::fs::write(&instance_file, br#"{"memoryMb":3072}"#).unwrap();

        let moved = game.memory(&instance).await;

        assert_eq!(moved.launcher_mb, 3072);
        assert_eq!(moved.custom_mb, None);
        assert_eq!(
            std::fs::read_to_string(dir.join("settings.json")).unwrap(),
            "{\n  \"format\": 1,\n  \"memoryMb\": 3072\n}"
        );
        assert!(!instance_file.exists());
        assert_eq!(game.memory(&instance).await, moved);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn memory_that_cannot_be_moved_stays_in_effect_and_is_moved_later() {
        let (game, instance, _profile, dir) = game("play-memory-move-fails").await;
        let instance_file = instance.folder().join("launcher.json");
        std::fs::write(&instance_file, br#"{"memoryMb":3072}"#).unwrap();
        std::fs::create_dir_all(dir.join("settings.json")).unwrap();

        for _ in 0..2 {
            let waiting = game.memory(&instance).await;
            assert_eq!(waiting.launcher_mb, 3072);
            assert_eq!(waiting.custom_mb, None);
            assert_eq!(waiting.in_effect_mb(), 3072);
        }
        assert_eq!(
            std::fs::read_to_string(&instance_file).unwrap(),
            r#"{"memoryMb":3072}"#
        );

        std::fs::remove_dir(dir.join("settings.json")).unwrap();
        let moved = game.memory(&instance).await;

        assert_eq!(moved.launcher_mb, 3072);
        assert_eq!(moved.custom_mb, None);
        assert!(dir.join("settings.json").is_file());
        assert!(!instance_file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn memory_that_cannot_be_moved_is_kept_by_a_setting_stored_meanwhile() {
        let (game, instance, _profile, dir) = game("play-memory-move-blocked").await;
        let instance_file = instance.folder().join("launcher.json");
        let older = br#"{"memoryMb":3072}"#;
        std::fs::write(&instance_file, older).unwrap();
        let launcher_file = dir.join("settings.json");
        let blocking = settings::part_of(&launcher_file);
        std::fs::create_dir_all(&blocking).unwrap();

        let refused = game.set_custom_memory(&instance, Some(2048)).await;

        assert!(
            matches!(refused, Err(GameError::Settings(_))),
            "{refused:?}"
        );
        assert_eq!(std::fs::read(&instance_file).unwrap(), older);
        assert!(!launcher_file.exists());
        let waiting = game.memory(&instance).await;
        assert_eq!(waiting.launcher_mb, 3072);
        assert_eq!(waiting.custom_mb, None);

        std::fs::remove_dir(&blocking).unwrap();
        let stored = game.set_custom_memory(&instance, Some(2048)).await.unwrap();

        assert_eq!(stored.launcher_mb, 3072);
        assert_eq!(stored.custom_mb, Some(2048));
        let launcher: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&launcher_file).unwrap()).unwrap();
        assert_eq!(launcher["memoryMb"], 3072);
        let own: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&instance_file).unwrap()).unwrap();
        assert_eq!(own["customMemoryMb"], 2048);
        assert!(own.get("memoryMb").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn settings_this_launcher_does_not_know_keep_the_instance_file() {
        let (game, instance, _profile, dir) = game("play-memory-newer-instance").await;
        let instance_file = instance.folder().join("launcher.json");
        std::fs::write(
            &instance_file,
            br#"{"format":2,"customMemoryMb":3072,"gameWindow":"fullscreen"}"#,
        )
        .unwrap();

        let back = game.set_custom_memory(&instance, None).await.unwrap();

        assert_eq!(back.custom_mb, None);
        assert_eq!(
            std::fs::read_to_string(&instance_file).unwrap(),
            "{\n  \"format\": 2,\n  \"gameWindow\": \"fullscreen\"\n}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_start_is_noted_next_to_the_settings_the_player_chose() {
        let (game, instance, profile, dir) = game("play-noted-keeps-settings").await;
        let instance_file = instance.folder().join("launcher.json");
        std::fs::write(
            &instance_file,
            br#"{"format":1,"customMemoryMb":3072,"contentManagement":true}"#,
        )
        .unwrap();

        game.play(&instance, &profile, player("matej"), None, || {})
            .await
            .unwrap();

        let stored: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&instance_file).unwrap()).unwrap();
        assert_eq!(stored["customMemoryMb"], 3072);
        assert_eq!(stored["contentManagement"], true);
        assert!(stored["lastPlayedAt"].is_u64());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_start_leaves_settings_it_cannot_read_as_they_are() {
        let (game, instance, profile, dir) = game("play-noted-unreadable").await;
        let instance_file = instance.folder().join("launcher.json");
        let broken = br#"{"customMemoryMb":3072,"#;
        std::fs::write(&instance_file, broken).unwrap();

        game.play(&instance, &profile, player("matej"), None, || {})
            .await
            .unwrap();

        assert_eq!(std::fs::read(&instance_file).unwrap(), broken);
        assert_eq!(game.last_played(&instance).await, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_start_leaves_launcher_settings_it_cannot_read_as_they_are() {
        let (game, instance, profile, dir) = game("play-noted-launcher-unreadable").await;
        let launcher_file = dir.join("settings.json");
        std::fs::create_dir_all(&launcher_file).unwrap();
        let instance_file = instance.folder().join("launcher.json");
        let older = br#"{"memoryMb":6144}"#;
        std::fs::write(&instance_file, older).unwrap();

        game.play(&instance, &profile, player("matej"), None, || {})
            .await
            .unwrap();

        assert!(launcher_file.is_dir());
        assert_eq!(std::fs::read(&instance_file).unwrap(), older);
        assert_eq!(game.last_played(&instance).await, None);
        assert!(!part_files_in(&dir));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_setting_is_not_stored_over_settings_that_cannot_be_read() {
        let (game, instance, _profile, dir) = game("settings-unreadable").await;
        let launcher_file = dir.join("settings.json");
        let instance_file = instance.folder().join("launcher.json");
        std::fs::create_dir_all(&launcher_file).unwrap();
        std::fs::create_dir_all(&instance_file).unwrap();
        let min_mb = game.memory(&instance).await.min_mb;

        let refused = [
            game.save_launcher_settings(LauncherChange {
                discord_presence: Some(false),
                ..LauncherChange::default()
            })
            .await
            .map(|_| ()),
            game.set_last_view(LastView::Instance {
                id: instance.id.clone(),
            })
            .await,
            set_launcher_memory(&game, min_mb).await,
            game.set_custom_memory(&instance, Some(min_mb))
                .await
                .map(|_| ()),
            game.save_options(
                &instance,
                JvmContext {
                    profile: None,
                    others: &[],
                },
                OptionsChange {
                    content_management: Some(true),
                    ..OptionsChange::default()
                },
            )
            .await
            .map(|_| ()),
        ];

        for outcome in refused {
            assert!(
                matches!(outcome, Err(GameError::UnreadableSettings(_))),
                "{outcome:?}"
            );
        }
        assert!(launcher_file.is_dir());
        assert!(instance_file.is_dir());
        assert!(!part_files_in(&dir));
        assert!(game.launcher_settings().await.discord_presence);
        assert_eq!(game.opening().await.last, LastView::Library);
        assert!(!game.content_management(&instance).await);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn a_setting_is_not_stored_over_settings_another_program_holds() {
        use std::os::windows::fs::OpenOptionsExt;

        let (game, instance, _profile, dir) = game("settings-held").await;
        let launcher_file = dir.join("settings.json");
        let stored = br#"{"memoryMb":4096,"discordPresence":true,"somethingNewer":true}"#;
        std::fs::write(&launcher_file, stored).unwrap();
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&launcher_file)
            .unwrap();

        let presence_off = || LauncherChange {
            discord_presence: Some(false),
            ..LauncherChange::default()
        };
        let refused = game.save_launcher_settings(presence_off()).await;
        let refused_too = game.set_custom_memory(&instance, Some(2048)).await;

        assert!(matches!(refused, Err(GameError::UnreadableSettings(_))));
        assert!(matches!(refused_too, Err(GameError::UnreadableSettings(_))));
        drop(held);
        assert_eq!(std::fs::read(&launcher_file).unwrap(), stored);
        assert!(!instance.folder().join("launcher.json").exists());
        assert!(!part_files_in(&dir));

        assert!(
            !game
                .save_launcher_settings(presence_off())
                .await
                .unwrap()
                .discord_presence
        );
        let written: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&launcher_file).unwrap()).unwrap();
        assert_eq!(written["memoryMb"], 4096);
        assert_eq!(written["discordPresence"], false);
        assert_eq!(written["somethingNewer"], true);
        let _ = std::fs::remove_dir_all(&dir);
    }

    fn part_files_in(dir: &Path) -> bool {
        walkdir(dir).any(|path| {
            path.extension()
                .is_some_and(|extension| extension == "part")
        })
    }

    fn walkdir(dir: &Path) -> Box<dyn Iterator<Item = PathBuf>> {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return Box::new(std::iter::empty());
        };
        Box::new(entries.flatten().flat_map(|entry| {
            let path = entry.path();
            if path.is_dir() {
                walkdir(&path)
            } else {
                Box::new(std::iter::once(path))
            }
        }))
    }

    #[tokio::test]
    async fn time_played_is_counted_from_the_window_on_and_adds_up_over_runs() {
        let (game, instance, profile, dir) = game("play-time").await;
        let game = game.seeing_windows(|_| true);
        assert_eq!(game.playtime(&instance).await.played_seconds, 0);

        game.play(&instance, &profile, player("sleeper"), None, || {})
            .await
            .unwrap();
        let first = game.playtime(&instance).await.played_seconds;
        assert!((1..=10).contains(&first), "{first}");

        game.play(&instance, &profile, player("sleeper"), None, || {})
            .await
            .unwrap();
        let second = game.playtime(&instance).await.played_seconds;
        assert!(second > first, "{second} after {first}");

        let stored: serde_json::Value = serde_json::from_slice(
            &std::fs::read(instance.folder().join("launcher.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(stored["playedSeconds"], second);
        assert!(stored["lastPlayedAt"].is_u64());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn time_played_is_stored_while_the_game_runs() {
        let (game, instance, profile, dir) = game("play-time-saved").await;
        let game = game
            .seeing_windows(|_| true)
            .saving_playtime_every(Duration::from_millis(300));

        let game = std::sync::Arc::new(game);
        let run = tokio::spawn({
            let (game, instance, profile) = (game.clone(), instance.clone(), profile.clone());
            async move {
                game.play(&instance, &profile, player("sleeper"), None, || {})
                    .await
            }
        });
        let while_running = loop {
            let played = game.playtime(&instance).await.played_seconds;
            if played >= 1 || run.is_finished() {
                break played;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        };

        run.await.unwrap().unwrap();
        assert!(while_running >= 1, "{while_running}");
        assert!(game.playtime(&instance).await.played_seconds >= while_running);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_run_whose_window_never_shows_counts_nothing() {
        let (game, instance, profile, dir) = game("play-time-no-window").await;
        let game = game.seeing_windows(|_| false);

        game.play(&instance, &profile, player("sleeper"), None, || {})
            .await
            .unwrap();

        assert_eq!(game.playtime(&instance).await.played_seconds, 0);
        let stored: serde_json::Value = serde_json::from_slice(
            &std::fs::read(instance.folder().join("launcher.json")).unwrap(),
        )
        .unwrap();
        assert!(stored.get("playedSeconds").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn memory_of_a_second_instance_stays_its_own_when_the_launcher_has_another() {
        let (game, instance, _profile, dir) = game("play-memory-second").await;
        set_launcher_memory(&game, 2048).await.unwrap();
        let instance_file = instance.folder().join("launcher.json");
        std::fs::write(&instance_file, br#"{"memoryMb":3072}"#).unwrap();

        let kept = game.memory(&instance).await;

        assert_eq!(kept.launcher_mb, 2048);
        assert_eq!(kept.custom_mb, Some(3072));
        assert_eq!(kept.in_effect_mb(), 3072);
        assert_eq!(
            std::fs::read_to_string(&instance_file).unwrap(),
            "{\n  \"format\": 1,\n  \"customMemoryMb\": 3072\n}"
        );

        std::fs::write(&instance_file, br#"{"memoryMb":2048}"#).unwrap();
        let same = game.memory(&instance).await;
        assert_eq!(same.custom_mb, None);
        assert!(!instance_file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    async fn set_launcher_hooks(game: &Game, pre_launch: &str, wrapper: &str, post_exit: &str) {
        game.save_launcher_settings(LauncherChange {
            pre_launch: Some(pre_launch.to_owned()),
            pre_launch_on: Some(true),
            wrapper: Some(wrapper.to_owned()),
            wrapper_on: Some(true),
            post_exit: Some(post_exit.to_owned()),
            post_exit_on: Some(true),
            ..LauncherChange::default()
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn a_failing_pre_launch_command_cancels_the_launch_with_its_output() {
        let (game, instance, profile, dir) = game("play-pre-launch").await;
        let script = hook_script(&dir);
        set_launcher_hooks(&game, &format!("\"{script}\" fail"), "", "").await;

        let error = game
            .play(&instance, &profile, player("matej"), None, || {})
            .await
            .unwrap_err();

        let GameError::Hook(failure) = error else {
            panic!("{error}");
        };
        assert_eq!(failure.hook, Hook::PreLaunch);
        assert_eq!(
            failure.problem,
            "The pre-launch command ended with exit code 7."
        );
        assert!(
            failure.output.contains("for Createrington"),
            "{}",
            failure.output
        );
        assert!(failure.output.contains("something went wrong"));
        assert!(!dir.join("logs").join(LOG).exists());
        assert_eq!(game.last_played(&instance).await, None);
        assert!(!game.is_running(&instance.id));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn the_game_starts_through_the_wrapper_and_a_failing_post_exit_command_is_reported() {
        let (game, instance, profile, dir) = game("play-wrapper").await;
        let script = hook_script(&dir);
        let wrapper = wrapper_script(&dir);
        set_launcher_hooks(
            &game,
            &format!("\"{script}\" ok"),
            &format!("\"{wrapper}\""),
            &format!("\"{script}\" fail"),
        )
        .await;

        let exit = game
            .play(&instance, &profile, player("matej"), None, || {})
            .await
            .unwrap();

        assert!(!exit.crashed);
        assert_eq!(exit.code, Some(0));
        let post_exit = exit.post_exit.unwrap();
        assert_eq!(post_exit.hook, Hook::PostExit);
        assert_eq!(
            post_exit.problem,
            "The post-exit command ended with exit code 7."
        );
        let log = std::fs::read_to_string(dir.join("logs").join(LOG)).unwrap();
        assert!(log.contains(&format!(" through {wrapper}\n")), "{log}");
        assert!(log.contains("wrapped for Createrington"), "{log}");
        assert!(log.contains("game output"), "{log}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_wrapper_that_cannot_be_started_is_named_instead_of_the_game() {
        let (game, instance, profile, dir) = game("play-wrapper-missing").await;
        set_launcher_hooks(&game, "", "no-such-wrapper-anywhere", "").await;

        let error = game
            .play(&instance, &profile, player("matej"), None, || {})
            .await
            .unwrap_err();

        let GameError::Hook(failure) = error else {
            panic!("{error}");
        };
        assert_eq!(failure.hook, Hook::Wrapper);
        assert!(
            failure
                .problem
                .starts_with("The wrapper command could not be started: "),
            "{}",
            failure.problem
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn stop_during_the_pre_launch_command_ends_the_run_before_the_game() {
        let (game, instance, profile, dir) = game("play-pre-launch-stop").await;
        let script = hook_script(&dir);
        set_launcher_hooks(&game, &format!("\"{script}\" sleep"), "", "").await;
        let playing = game.play(&instance, &profile, player("matej"), None, || {});
        let stopping = async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert!(game.stop(&instance.id));
        };

        let (exit, ()) = tokio::join!(playing, stopping);

        assert_eq!(exit.unwrap(), GameExit::stopped_early());
        assert!(!dir.join("logs").join(LOG).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn the_steps_around_the_game_run_after_the_pre_launch_command_and_before_the_post_exit_one(
    ) {
        let (game, instance, profile, dir) = game("play-around").await;
        let script = hook_script(&dir);
        let pre_launch = dir.join("pre-launch");
        set_launcher_hooks(
            &game,
            &format!("\"{script}\" touch \"{}\"", pre_launch.display()),
            "",
            &format!("\"{script}\" fail"),
        )
        .await;
        let marker = dir.join("after-exit");

        let exit = game
            .play_when(
                &instance,
                &profile,
                player("matej"),
                None,
                || Ok(()),
                || {},
                Around {
                    before: || async {
                        assert!(game.is_running(&instance.id));
                        assert!(pre_launch.is_file());
                        7
                    },
                    after: |noted: u32, ended_badly: bool| {
                        let (game, instance, marker) = (&game, &instance, &marker);
                        async move {
                            assert_eq!(noted, 7);
                            assert!(!ended_badly);
                            assert!(game.is_running(&instance.id));
                            assert!(game.stop(&instance.id));
                            tokio::time::sleep(Duration::from_millis(300)).await;
                            std::fs::write(marker, "ran").unwrap();
                            Some(BackupsMade {
                                worlds: 2,
                                failed: 0,
                                problem: None,
                            })
                        }
                    },
                },
            )
            .await
            .unwrap();

        assert!(!exit.crashed && !exit.stopped);
        assert_eq!(
            exit.backups,
            Some(BackupsMade {
                worlds: 2,
                failed: 0,
                problem: None,
            })
        );
        assert!(marker.is_file());
        assert_eq!(
            exit.post_exit.map(|failure| failure.problem),
            Some("The post-exit command ended with exit code 7.".to_owned())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn the_step_after_a_crashed_or_stopped_game_is_told_so() {
        let (game, instance, profile, dir) = game("play-around-crash").await;
        let told = std::sync::Arc::new(Mutex::new(Vec::new()));
        let around = || Around {
            before: || async {},
            after: {
                let told = Arc::clone(&told);
                move |(), ended_badly| async move {
                    told.lock().unwrap().push(ended_badly);
                    None
                }
            },
        };

        game.play_when(
            &instance,
            &profile,
            player("crasher"),
            None,
            || Ok(()),
            || {},
            around(),
        )
        .await
        .unwrap();
        let playing = game.play_when(
            &instance,
            &profile,
            player("sleeper"),
            None,
            || Ok(()),
            || {},
            around(),
        );
        let stopping = async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert!(game.stop(&instance.id));
        };
        let (stopped, ()) = tokio::join!(playing, stopping);
        assert!(stopped.unwrap().stopped);
        game.play_when(
            &instance,
            &profile,
            player("matej"),
            None,
            || Ok(()),
            || {},
            around(),
        )
        .await
        .unwrap();

        assert_eq!(*told.lock().unwrap(), [true, true, false]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn the_post_exit_command_runs_after_a_game_stopped_twice() {
        let (game, instance, profile, dir) = game("play-stop-twice").await;
        let script = hook_script(&dir);
        set_launcher_hooks(&game, "", "", &format!("\"{script}\" fail")).await;
        let playing = game.play(&instance, &profile, player("sleeper"), None, || {});
        let stopping = async {
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert!(game.stop(&instance.id));
            assert!(game.stop(&instance.id));
        };

        let (exit, ()) = tokio::join!(playing, stopping);

        let exit = exit.unwrap();
        assert!(exit.stopped);
        assert_eq!(
            exit.post_exit.map(|failure| failure.problem),
            Some("The post-exit command ended with exit code 7.".to_owned())
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_java_arguments_a_hook_sees_are_the_memory_and_the_flags() {
        assert_eq!(java_args(6144, &[]), "-Xmx6144M");
        assert_eq!(
            java_args(2048, &["-XX:+UseZGC".to_owned(), "-Dname=a b".to_owned()]),
            "-Xmx2048M -XX:+UseZGC \"-Dname=a b\""
        );
    }
}
