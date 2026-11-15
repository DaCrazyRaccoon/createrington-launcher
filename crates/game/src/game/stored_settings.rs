use std::{
    io,
    path::PathBuf,
    time::{SystemTime, UNIX_EPOCH},
};

use launcher_api::ReleaseLevel;
use launcher_install::Instance;

use super::{Game, Playtime, StartSettings, WindowSettings};
use crate::{
    backups::AutoBackups,
    error::GameError,
    game_window::DuringGame,
    memory::{self, MemorySettings},
    notices::{LauncherUpdates, Notifications},
    preferences::{InterfaceScale, Opening, Theme},
    settings::{self, InstanceSettings, LastView, LauncherSettings},
};

const SETTINGS_FILE: &str = "launcher.json";

impl Game {
    /// What the window opens on: what it showed when the launcher last closed (the Library until an instance was opened), with the Library in front when the player starts there.
    pub async fn opening(&self) -> Opening {
        let _saving = self.saving.lock().await;
        let launcher: LauncherSettings = settings::load(&self.settings).await;
        Opening::of(launcher.last_view, launcher.start_page)
    }

    /// Stores what the window shows now, for the next start. The window stores this by itself, so settings that hold nothing valid are refused like ones that cannot be read, and stay where they are.
    pub async fn set_last_view(&self, view: LastView) -> Result<(), GameError> {
        let _saving = self.saving.lock().await;
        let mut launcher: LauncherSettings = settings::load_untouched(&self.settings)
            .await
            .map_err(GameError::UnreadableSettings)?;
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

    pub(super) async fn note_played(&self, instance: &Instance) {
        self.note(instance, "when it was played", |own| {
            own.last_played_at = Some(seconds_now());
        })
        .await;
    }

    pub(super) async fn note_time_played(&self, instance: &Instance, seconds: u64) {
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
        let stored: Option<InstanceSettings> =
            settings::load_readable(&settings_of(instance)).await;
        let Some(mut own) = stored else {
            log::warn!(
                "did not note {what} of {}: its settings cannot be read",
                instance.id
            );
            return;
        };
        if own.memory_before_launcher_settings.is_some() {
            let Some(launcher) = settings::load_readable(&self.settings).await else {
                log::warn!(
                    "did not note {what} of {}: the launcher's settings cannot be read",
                    instance.id
                );
                return;
            };
            if let Err(error) = self.with_memory_moved(launcher, instance, &mut own).await {
                log::warn!("did not note {what} of {}: {error}", instance.id);
                return;
            }
        }
        change(&mut own);
        if let Err(error) = save_own(instance, &own).await {
            log::warn!("could not note {what} of {}: {error}", instance.id);
        }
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

    /// What the launcher needs from its settings at start, in one read. A file that holds no valid settings is set aside first, so the next save does not replace what the player wrote in it.
    pub async fn start_settings(&self) -> StartSettings {
        let _saving = self.saving.lock().await;
        let (launcher, set_aside): (LauncherSettings, _) =
            settings::load_at_start(&self.settings).await;
        StartSettings {
            window: WindowSettings {
                interface_scale: launcher.interface_scale,
                theme: launcher.theme,
                system_window_frame: launcher.system_window_frame,
            },
            verbose_logging: launcher.verbose_logging,
            parallel_downloads: launcher.parallel_downloads,
            set_aside,
        }
    }

    pub(crate) async fn settings(
        &self,
        instance: &Instance,
    ) -> (LauncherSettings, InstanceSettings) {
        let mut own = settings::load(&settings_of(instance)).await;
        let read = match settings::load_readable(&self.settings).await {
            Some(launcher) => self
                .with_memory_moved(launcher, instance, &mut own)
                .await
                .ok(),
            None => None,
        };
        let launcher = read.unwrap_or_else(|| LauncherSettings {
            memory_mb: own.memory_before_launcher_settings.take(),
            ..LauncherSettings::default()
        });
        (launcher, own)
    }

    pub(crate) async fn settings_to_change(
        &self,
        instance: &Instance,
    ) -> Result<(LauncherSettings, InstanceSettings), GameError> {
        let mut own = settings::load_to_change(&settings_of(instance))
            .await
            .map_err(GameError::UnreadableSettings)?;
        let launcher = self.launcher_settings_to_change().await?;
        let launcher = self.with_memory_moved(launcher, instance, &mut own).await?;
        Ok((launcher, own))
    }

    pub(crate) async fn launcher_settings_to_change(&self) -> Result<LauncherSettings, GameError> {
        settings::load_to_change(&self.settings)
            .await
            .map_err(GameError::UnreadableSettings)
    }

    async fn with_memory_moved(
        &self,
        mut launcher: LauncherSettings,
        instance: &Instance,
        own: &mut InstanceSettings,
    ) -> Result<LauncherSettings, GameError> {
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

pub(super) fn seconds_now() -> u64 {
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
