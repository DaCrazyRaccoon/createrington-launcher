use std::{
    fmt,
    path::PathBuf,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};

use launcher_auth::SignedInPlayer;
use launcher_install::{InstanceId, ParallelDownloads};
use serde::Serialize;
use tokio::sync::{watch, Notify};

use crate::{
    backups::BackupsMade,
    crash::CrashCause,
    hooks::HookFailure,
    java::JavaProbe,
    preferences::{InterfaceScale, Theme},
    window,
};

mod command_line;
mod diagnostics;
mod log_files;
mod run;
mod stored_settings;

pub use command_line::QuickPlay;
pub(crate) use stored_settings::{save_own, settings_of};

const PLAYTIME_SAVE: Duration = Duration::from_secs(300);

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

/// What the launcher takes from its settings before its window is built, from one read of the file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartSettings {
    pub window: WindowSettings,
    pub verbose_logging: bool,
    pub parallel_downloads: ParallelDownloads,
    /// Where the settings file was moved because it held no valid settings, so the player can be told once. The defaults apply.
    pub set_aside: Option<PathBuf>,
}

/// Starts the game of an instance and follows it until it ends. One game runs at a time, whichever instance it belongs to.
pub struct Game {
    pub(crate) settings: PathBuf,
    logs: PathBuf,
    playing: Mutex<Option<Running>>,
    running: watch::Sender<Option<InstanceId>>,
    pub(crate) saving: tokio::sync::Mutex<()>,
    pub(crate) java: JavaProbe,
    has_window: fn(&[u32]) -> bool,
    playtime_save: Duration,
}

struct Running {
    id: InstanceId,
    stop: Arc<Notify>,
}

struct Playing<'a>(&'a Game);

impl Drop for Playing<'_> {
    fn drop(&mut self) {
        let mut playing = self.0.playing();
        *playing = None;
        self.0.running.send_replace(None);
    }
}

impl Game {
    /// `settings` is the file of the launcher's own settings, `logs` the folder the game's output goes to, one file per instance.
    pub fn new(settings: impl Into<PathBuf>, logs: impl Into<PathBuf>) -> Self {
        Self {
            settings: settings.into(),
            logs: logs.into(),
            playing: Mutex::new(None),
            running: watch::Sender::new(None),
            saving: tokio::sync::Mutex::new(()),
            java: JavaProbe::default(),
            has_window: window::has_window,
            playtime_save: PLAYTIME_SAVE,
        }
    }

    #[cfg(test)]
    fn seeing_windows(mut self, has_window: fn(&[u32]) -> bool) -> Self {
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

    /// `running` as it changes: when a game counts as running, which is before its process starts, and when its run has ended, after the backups and the post-exit command.
    pub fn running_changes(&self) -> watch::Receiver<Option<InstanceId>> {
        self.running.subscribe()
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
        self.running.send_replace(Some(id.clone()));
        Some((Playing(self), stop))
    }

    fn playing(&self) -> MutexGuard<'_, Option<Running>> {
        self.playing.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests;
