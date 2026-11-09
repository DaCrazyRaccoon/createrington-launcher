use std::path::PathBuf;

use launcher_api::ReleaseLevel;
use launcher_install::{Instance, ParallelDownloads};
use serde::{Deserialize, Serialize};

use crate::{
    backups::{
        AutoBackupSettings, BackupsKept, BackupsKeptChoice, BackupsKeptSetting, SwitchChoice,
    },
    error::GameError,
    game::{save_own, Game},
    game_window::{GameWindowSettings, WhilePlaying, WindowSize, WindowSizeChoice},
    hooks::{self, Hook, HookSettings, LauncherHooks},
    jvm,
    jvm_settings::{JvmContext, JvmSettings, LauncherJvm},
    memory::{self, MemorySettings},
    notices::LauncherUpdates,
    preferences::{InterfaceScale, InterfaceScaleSetting, ReduceMotion, StartPage, Theme},
    settings::{self, LauncherSettings, ParallelDownloadsSetting},
    sources::{ContentSite, SitesHidden},
};

/// Launcher settings the player changed, saved together. A field left out keeps what is stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct LauncherChange {
    /// Memory for every instance without a setting of its own, rounded to a whole number of gigabytes within the machine.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub memory_mb: Option<u64>,
    /// The Java for every instance without one of its own: the launcher's, or a picked file checked before anything is saved.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub java: Option<JavaChoice>,
    /// JVM flags for every instance without flags of its own, refused when one of them is the launcher's to set.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub extra_flags: Option<String>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub extra_flags_on: Option<bool>,
    /// `NAME=value` pairs for every instance without variables of its own, refused when one is not well formed.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub environment: Option<String>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub environment_on: Option<bool>,
    /// The command run before the game of every instance without one of its own starts, refused when a quote is not closed.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub pre_launch: Option<String>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub pre_launch_on: Option<bool>,
    /// The command the game of every instance without one of its own is started through.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub wrapper: Option<String>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub wrapper_on: Option<bool>,
    /// The command run once the game of every instance without one of its own has ended.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub post_exit: Option<String>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub post_exit_on: Option<bool>,
    /// The size the game window opens with for every instance without one of its own, refused outside the range.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub window_size: Option<WindowSize>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub window_size_on: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub fullscreen: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub while_playing: Option<WhilePlaying>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub back_after_game: Option<bool>,
    /// Whether the worlds played are backed up once the game of every instance without a choice of its own has ended.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub backups_on_exit: Option<bool>,
    /// How many automatic backups of one world stay, moved into the range the launcher allows.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub backups_kept: Option<u32>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub discord_presence: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub discord_shows_modpack: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub discord_shows_server: Option<bool>,
    /// How many files download at once, moved into the range the launcher allows.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub parallel_downloads: Option<u32>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub start_page: Option<StartPage>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub servers_shown: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub saves_shown: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub screenshots_shown: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub schematics_shown: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub createrington_packs_shown: Option<bool>,
    /// Refused when it would hide CurseForge and Modrinth both.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub curseforge_shown: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub modrinth_shown: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub default_site: Option<ContentSite>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub update_releases: Option<ReleaseLevel>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub content_updates_on_start: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub launcher_updates: Option<LauncherUpdates>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub release_notes_shown: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub finished_notifications: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub update_notifications: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub crash_notifications: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub failure_notifications: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub desktop_notifications: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub system_window_frame: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub verbose_logging: Option<bool>,
    /// The scale in percent, moved onto the nearest step within the range the launcher allows.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub interface_scale: Option<u32>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub reduce_motion: Option<ReduceMotion>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub theme: Option<Theme>,
}

/// The launcher settings the Settings window changes, as stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct LauncherValues {
    /// The launcher's memory setting and the range it can be moved in, with no instance's own.
    pub memory: MemorySettings,
    pub jvm: LauncherJvm,
    pub hooks: LauncherHooks,
    /// The size as typed, kept while the switch is off.
    pub window_size: Option<WindowSize>,
    pub window_size_on: bool,
    pub fullscreen: bool,
    pub while_playing: WhilePlaying,
    pub back_after_game: bool,
    pub backups_on_exit: bool,
    pub backups_kept: BackupsKeptSetting,
    pub discord_presence: bool,
    pub discord_shows_modpack: bool,
    pub discord_shows_server: bool,
    pub parallel_downloads: ParallelDownloadsSetting,
    pub start_page: StartPage,
    pub servers_shown: bool,
    pub saves_shown: bool,
    pub screenshots_shown: bool,
    pub schematics_shown: bool,
    pub createrington_packs_shown: bool,
    pub curseforge_shown: bool,
    pub modrinth_shown: bool,
    pub default_site: ContentSite,
    pub update_releases: ReleaseLevel,
    pub content_updates_on_start: bool,
    pub launcher_updates: LauncherUpdates,
    pub release_notes_shown: bool,
    pub finished_notifications: bool,
    pub update_notifications: bool,
    pub crash_notifications: bool,
    pub failure_notifications: bool,
    pub desktop_notifications: bool,
    pub system_window_frame: bool,
    pub verbose_logging: bool,
    pub interface_scale: InterfaceScaleSetting,
    pub reduce_motion: ReduceMotion,
    pub theme: Theme,
}

/// Where the game of an instance takes its memory setting from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum MemoryChoice {
    Launcher,
    Custom {
        #[serde(rename = "memoryMb")]
        memory_mb: u64,
    },
}

impl MemoryChoice {
    fn custom_mb(self) -> Option<u64> {
        match self {
            Self::Launcher => None,
            Self::Custom { memory_mb } => Some(memory_mb),
        }
    }
}

/// The Java that starts the game of an instance.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum JavaChoice {
    Launcher,
    /// A `java` or `javaw` executable the player picked, checked before anything is saved.
    Own {
        path: PathBuf,
    },
}

/// What the player changed on the Options page of an instance, saved together. A field left out keeps what is stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct OptionsChange {
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub content_management: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub memory: Option<MemoryChoice>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub java: Option<JavaChoice>,
    /// The player's own JVM flags as typed, refused when one of them is the launcher's to set.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub extra_flags: Option<String>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub extra_flags_on: Option<bool>,
    /// `NAME=value` pairs as typed, refused when one is not well formed.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub environment: Option<String>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub environment_on: Option<bool>,
    /// The instance's own command run before its game starts, refused when a quote is not closed.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub pre_launch: Option<String>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub pre_launch_on: Option<bool>,
    /// The instance's own command its game is started through.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub wrapper: Option<String>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub wrapper_on: Option<bool>,
    /// The instance's own command run once its game has ended.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub post_exit: Option<String>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub post_exit_on: Option<bool>,
    /// The size this instance's game window opens with, refused outside the range.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub window_size: Option<WindowSizeChoice>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub fullscreen: Option<SwitchChoice>,
    /// Whether the worlds played in this instance are backed up once its game has ended.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub backups_on_exit: Option<SwitchChoice>,
    /// How many automatic backups of one world of this instance stay, moved into the range the launcher allows.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub backups_kept: Option<BackupsKeptChoice>,
}

/// The settings of an instance its Options page shows, as stored.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct InstanceOptions {
    pub content_management: bool,
    pub memory: MemorySettings,
    pub jvm: JvmSettings,
    pub hooks: HookSettings,
    pub window: GameWindowSettings,
    pub backups: AutoBackupSettings,
}

/// A change to one hook command: the text, the switch, or both.
type HookChange<'a> = (Hook, Option<&'a String>, Option<bool>);

impl LauncherChange {
    fn hooks(&self) -> [HookChange<'_>; 3] {
        [
            (
                Hook::PreLaunch,
                self.pre_launch.as_ref(),
                self.pre_launch_on,
            ),
            (Hook::Wrapper, self.wrapper.as_ref(), self.wrapper_on),
            (Hook::PostExit, self.post_exit.as_ref(), self.post_exit_on),
        ]
    }
}

impl OptionsChange {
    fn hooks(&self) -> [HookChange<'_>; 3] {
        [
            (
                Hook::PreLaunch,
                self.pre_launch.as_ref(),
                self.pre_launch_on,
            ),
            (Hook::Wrapper, self.wrapper.as_ref(), self.wrapper_on),
            (Hook::PostExit, self.post_exit.as_ref(), self.post_exit_on),
        ]
    }
}

fn check_hooks(changes: &[HookChange<'_>; 3]) -> Result<(), GameError> {
    for (hook, command, _) in changes {
        if let Some(command) = command {
            hooks::check(*hook, command)?;
        }
    }
    Ok(())
}

impl LauncherValues {
    fn of(launcher: &LauncherSettings, jvm: LauncherJvm, total_mb: Option<u64>) -> Self {
        Self {
            memory: memory::settings(launcher.memory_mb, None, total_mb),
            jvm,
            hooks: LauncherHooks::of(launcher),
            window_size: launcher.window_size,
            window_size_on: launcher.window_size_on,
            fullscreen: launcher.fullscreen,
            while_playing: launcher.while_playing,
            back_after_game: launcher.back_after_game,
            backups_on_exit: launcher.backups_on_exit,
            backups_kept: launcher.backups_kept.into(),
            discord_presence: launcher.discord_presence,
            discord_shows_modpack: launcher.discord_shows_modpack,
            discord_shows_server: launcher.discord_shows_server,
            parallel_downloads: launcher.parallel_downloads.into(),
            start_page: launcher.start_page,
            servers_shown: launcher.servers_shown,
            saves_shown: launcher.saves_shown,
            screenshots_shown: launcher.screenshots_shown,
            schematics_shown: launcher.schematics_shown,
            createrington_packs_shown: launcher.createrington_packs_shown,
            curseforge_shown: launcher.curseforge_shown,
            modrinth_shown: launcher.modrinth_shown,
            default_site: launcher.default_site,
            update_releases: launcher.update_releases,
            content_updates_on_start: launcher.content_updates_on_start,
            launcher_updates: launcher.launcher_updates,
            release_notes_shown: launcher.release_notes_shown,
            finished_notifications: launcher.finished_notifications,
            update_notifications: launcher.update_notifications,
            crash_notifications: launcher.crash_notifications,
            failure_notifications: launcher.failure_notifications,
            desktop_notifications: launcher.desktop_notifications,
            system_window_frame: launcher.system_window_frame,
            verbose_logging: launcher.verbose_logging,
            interface_scale: launcher.interface_scale.into(),
            reduce_motion: launcher.reduce_motion,
            theme: launcher.theme,
        }
    }
}

/// Applies `change` with its Java already checked: `java_path` is what the choice came to, when it made one.
fn apply(
    launcher: &mut LauncherSettings,
    change: LauncherChange,
    java_path: Option<Option<PathBuf>>,
    total_mb: Option<u64>,
) {
    if let Some(memory_mb) = change.memory_mb {
        launcher.memory_mb = Some(memory::settings(Some(memory_mb), None, total_mb).launcher_mb);
    }
    if let Some(path) = java_path {
        launcher.java_path = path;
    }
    if let Some(flags) = change.extra_flags {
        launcher.extra_jvm_flags = flags.trim().to_owned();
    }
    if let Some(environment) = change.environment {
        launcher.environment = environment.trim().to_owned();
    }
    for (typed, stored) in [
        (&change.pre_launch, &mut launcher.pre_launch),
        (&change.wrapper, &mut launcher.wrapper),
        (&change.post_exit, &mut launcher.post_exit),
    ] {
        if let Some(command) = typed {
            *stored = command.trim().to_owned();
        }
    }
    if let Some(size) = change.window_size {
        launcher.window_size = Some(size);
    }
    if let Some(while_playing) = change.while_playing {
        launcher.while_playing = while_playing;
    }
    for (told, stored) in [
        (change.extra_flags_on, &mut launcher.extra_jvm_flags_on),
        (change.environment_on, &mut launcher.environment_on),
        (change.pre_launch_on, &mut launcher.pre_launch_on),
        (change.wrapper_on, &mut launcher.wrapper_on),
        (change.post_exit_on, &mut launcher.post_exit_on),
        (change.window_size_on, &mut launcher.window_size_on),
        (change.fullscreen, &mut launcher.fullscreen),
        (change.back_after_game, &mut launcher.back_after_game),
        (change.backups_on_exit, &mut launcher.backups_on_exit),
        (change.discord_presence, &mut launcher.discord_presence),
        (
            change.discord_shows_modpack,
            &mut launcher.discord_shows_modpack,
        ),
        (
            change.discord_shows_server,
            &mut launcher.discord_shows_server,
        ),
    ] {
        if let Some(told) = told {
            *stored = told;
        }
    }
    if let Some(count) = change.backups_kept {
        launcher.backups_kept = BackupsKept::nearest(count.into());
    }
    if let Some(count) = change.parallel_downloads {
        launcher.parallel_downloads = ParallelDownloads::nearest(count.into());
    }
    if let Some(page) = change.start_page {
        launcher.start_page = page;
    }
    for (shown, stored) in [
        (change.servers_shown, &mut launcher.servers_shown),
        (change.saves_shown, &mut launcher.saves_shown),
        (change.screenshots_shown, &mut launcher.screenshots_shown),
        (change.schematics_shown, &mut launcher.schematics_shown),
        (
            change.createrington_packs_shown,
            &mut launcher.createrington_packs_shown,
        ),
        (change.curseforge_shown, &mut launcher.curseforge_shown),
        (change.modrinth_shown, &mut launcher.modrinth_shown),
        (
            change.content_updates_on_start,
            &mut launcher.content_updates_on_start,
        ),
        (
            change.release_notes_shown,
            &mut launcher.release_notes_shown,
        ),
        (
            change.finished_notifications,
            &mut launcher.finished_notifications,
        ),
        (
            change.update_notifications,
            &mut launcher.update_notifications,
        ),
        (
            change.crash_notifications,
            &mut launcher.crash_notifications,
        ),
        (
            change.failure_notifications,
            &mut launcher.failure_notifications,
        ),
        (
            change.desktop_notifications,
            &mut launcher.desktop_notifications,
        ),
        (
            change.system_window_frame,
            &mut launcher.system_window_frame,
        ),
        (change.verbose_logging, &mut launcher.verbose_logging),
    ] {
        if let Some(shown) = shown {
            *stored = shown;
        }
    }
    if let Some(site) = change.default_site {
        launcher.default_site = site;
    }
    if let Some(level) = change.update_releases {
        launcher.update_releases = level;
    }
    if let Some(updates) = change.launcher_updates {
        launcher.launcher_updates = updates;
    }
    if let Some(percent) = change.interface_scale {
        launcher.interface_scale = InterfaceScale::nearest(percent.into());
    }
    if let Some(motion) = change.reduce_motion {
        launcher.reduce_motion = motion;
    }
    if let Some(theme) = change.theme {
        launcher.theme = theme;
    }
}

impl Game {
    /// The launcher settings the Settings window shows.
    pub async fn launcher_settings(&self) -> LauncherValues {
        let launcher: LauncherSettings = {
            let _saving = self.saving.lock().await;
            settings::load(&self.settings).await
        };
        self.launcher_values(&launcher, memory::total_memory_mb())
            .await
    }

    /// Forgets every launcher setting: the file goes, so the defaults serve from now on. Answers with them. The settings of the instances stay, and so does everything outside the file: accounts and keys.
    pub async fn reset_launcher_settings(&self) -> Result<LauncherValues, GameError> {
        {
            let _saving = self.saving.lock().await;
            settings::remove(&self.settings)
                .await
                .map_err(GameError::Settings)?;
        }
        Ok(self
            .launcher_values(&LauncherSettings::default(), memory::total_memory_mb())
            .await)
    }

    async fn launcher_values(
        &self,
        launcher: &LauncherSettings,
        total_mb: Option<u64>,
    ) -> LauncherValues {
        let jvm = self.launcher_jvm(launcher).await;
        LauncherValues::of(launcher, jvm, total_mb)
    }

    /// The settings of this instance its Options page shows.
    pub async fn options(&self, instance: &Instance, context: JvmContext<'_>) -> InstanceOptions {
        let (launcher, own) = {
            let _saving = self.saving.lock().await;
            self.settings(instance).await
        };
        InstanceOptions {
            content_management: own.content_management,
            memory: memory::settings(
                launcher.memory_mb,
                own.custom_memory_mb,
                memory::total_memory_mb(),
            ),
            jvm: self.jvm_settings(instance, &launcher, &own, context).await,
            hooks: HookSettings::of(&launcher, &own),
            window: GameWindowSettings::of(&launcher, &own),
            backups: AutoBackupSettings::of(&launcher, &own),
        }
    }

    /// Checks every change to the launcher's settings, then stores them all in one write: a change that is refused leaves the file as it was. Answers with what is stored.
    pub async fn save_launcher_settings(
        &self,
        change: LauncherChange,
    ) -> Result<LauncherValues, GameError> {
        let java_path = match &change.java {
            None => None,
            Some(JavaChoice::Launcher) => Some(None),
            Some(JavaChoice::Own { path }) => Some(Some(self.usable_java(path, None).await?)),
        };
        if let Some(flags) = &change.extra_flags {
            jvm::check_flags(&jvm::split_flags(flags)?)?;
        }
        if let Some(environment) = &change.environment {
            jvm::split_environment(environment)?;
        }
        check_hooks(&change.hooks())?;
        if let Some(size) = &change.window_size {
            WindowSize::checked(size.width, size.height)?;
        }

        let total_mb = memory::total_memory_mb();
        let saving = self.saving.lock().await;
        let stored = self.launcher_settings_to_change().await?;
        let mut launcher = stored.clone();
        apply(&mut launcher, change, java_path, total_mb);
        if !launcher.curseforge_shown && !launcher.modrinth_shown {
            return Err(SitesHidden.into());
        }
        if launcher != stored {
            settings::save(&self.settings, &launcher)
                .await
                .map_err(GameError::Settings)?;
        }
        drop(saving);
        Ok(self.launcher_values(&launcher, total_mb).await)
    }

    /// Checks every change to the settings of this instance, then stores them all in one write: a change that is refused leaves the file as it was. Answers with what is stored.
    pub async fn save_options(
        &self,
        instance: &Instance,
        context: JvmContext<'_>,
        change: OptionsChange,
    ) -> Result<InstanceOptions, GameError> {
        let java_path = match &change.java {
            None => None,
            Some(JavaChoice::Launcher) => Some(None),
            Some(JavaChoice::Own { path }) => {
                Some(Some(self.usable_java(path, context.profile).await?))
            }
        };
        if let Some(flags) = &change.extra_flags {
            jvm::check_flags(&jvm::split_flags(flags)?)?;
        }
        if let Some(environment) = &change.environment {
            jvm::split_environment(environment)?;
        }
        check_hooks(&change.hooks())?;
        let window_size = change
            .window_size
            .map(WindowSizeChoice::checked)
            .transpose()?;

        let total_mb = memory::total_memory_mb();
        let saving = self.saving.lock().await;
        let (launcher, stored) = self.settings_to_change(instance).await?;
        let mut own = stored.clone();
        own.extra_jvm_flags_on = Some(own.flags_own());
        own.environment_on = Some(own.environment_own());
        for hook in Hook::ALL {
            own.set_hook(hook, None, Some(own.hook_own(hook)));
        }
        for (hook, command, on) in change.hooks() {
            own.set_hook(hook, command.map(|typed| typed.trim().to_owned()), on);
        }
        if let Some(on) = change.content_management {
            own.content_management = on;
        }
        if let Some(choice) = change.memory {
            own.custom_memory_mb =
                memory::settings(launcher.memory_mb, choice.custom_mb(), total_mb).custom_mb;
        }
        if let Some(path) = java_path {
            own.java_path = path;
        }
        if let Some(flags) = change.extra_flags {
            own.extra_jvm_flags = flags.trim().to_owned();
        }
        if let Some(on) = change.extra_flags_on {
            own.extra_jvm_flags_on = Some(on);
        }
        if let Some(environment) = change.environment {
            own.environment = environment.trim().to_owned();
        }
        if let Some(on) = change.environment_on {
            own.environment_on = Some(on);
        }
        if let Some(size) = window_size {
            own.window_size = size;
        }
        if let Some(choice) = change.fullscreen {
            own.fullscreen = choice.own();
        }
        if let Some(choice) = change.backups_on_exit {
            own.backups_on_exit = choice.own();
        }
        if let Some(choice) = change.backups_kept {
            own.backups_kept = choice.own();
        }
        own.tidy();
        if own != stored {
            save_own(instance, &own)
                .await
                .map_err(GameError::Settings)?;
        }
        drop(saving);

        Ok(InstanceOptions {
            content_management: own.content_management,
            memory: memory::settings(launcher.memory_mb, own.custom_memory_mb, total_mb),
            jvm: self.jvm_settings(instance, &launcher, &own, context).await,
            hooks: HookSettings::of(&launcher, &own),
            window: GameWindowSettings::of(&launcher, &own),
            backups: AutoBackupSettings::of(&launcher, &own),
        })
    }
}

#[cfg(test)]
mod tests;
