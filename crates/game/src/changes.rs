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
mod tests {
    use super::*;
    use crate::{
        error::GameFailureKind,
        jvm_settings::JavaSetting,
        testing::{game_in, instance_in, other_instance_in, scratch_dir},
    };

    const NO_CONTEXT: JvmContext<'static> = JvmContext {
        profile: None,
        others: &[],
    };

    fn launcher_memory(memory_mb: u64) -> LauncherChange {
        LauncherChange {
            memory_mb: Some(memory_mb),
            ..LauncherChange::default()
        }
    }

    #[tokio::test]
    async fn launchers_memory_is_stored_outside_the_instance() {
        let dir = scratch_dir("save-launcher-memory");
        let game = game_in(&dir);
        let instance = instance_in(&dir).await;
        let default = game.memory(&instance).await;
        assert!(default.launcher_mb >= default.min_mb && default.launcher_mb <= default.max_mb);
        assert!(!dir.join("settings.json").exists());

        let stored = game
            .save_launcher_settings(launcher_memory(default.min_mb + 100))
            .await
            .unwrap();

        assert_eq!(stored.memory.launcher_mb, default.min_mb);
        assert_eq!(game.memory(&instance).await.in_effect_mb(), default.min_mb);
        assert!(dir.join("settings.json").is_file());
        assert!(!instance.folder().join("launcher.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn every_launcher_change_is_stored_in_one_write_and_defaults_are_left_out() {
        let dir = scratch_dir("save-launcher-all");
        let game = game_in(&dir);
        let settings_file = dir.join("settings.json");
        let defaults = game.launcher_settings().await;
        assert!(defaults.discord_presence);
        assert!(defaults.discord_shows_modpack && !defaults.discord_shows_server);
        assert_eq!(game.parallel_downloads().await.count(), 16);

        let stored = game
            .save_launcher_settings(LauncherChange {
                memory_mb: None,
                java: None,
                extra_flags: Some(" -XX:+UseZGC ".into()),
                extra_flags_on: None,
                environment: Some("A=1".into()),
                environment_on: Some(true),
                pre_launch: Some(" sync.exe pull \"$INST_DIR\" ".into()),
                pre_launch_on: Some(true),
                wrapper: Some("gamemoderun".into()),
                wrapper_on: None,
                post_exit: None,
                post_exit_on: Some(true),
                window_size: Some(WindowSize {
                    width: 1280,
                    height: 720,
                }),
                window_size_on: Some(true),
                fullscreen: Some(true),
                while_playing: Some(WhilePlaying::Open),
                back_after_game: Some(false),
                backups_on_exit: Some(true),
                backups_kept: Some(50),
                discord_presence: Some(false),
                discord_shows_modpack: Some(false),
                discord_shows_server: Some(true),
                parallel_downloads: Some(32),
                start_page: Some(StartPage::Library),
                servers_shown: Some(false),
                saves_shown: Some(true),
                screenshots_shown: Some(false),
                schematics_shown: None,
                createrington_packs_shown: Some(false),
                curseforge_shown: Some(false),
                modrinth_shown: None,
                default_site: Some(ContentSite::Modrinth),
                update_releases: Some(ReleaseLevel::Release),
                content_updates_on_start: Some(true),
                launcher_updates: Some(LauncherUpdates::Automatic),
                release_notes_shown: Some(false),
                finished_notifications: Some(false),
                update_notifications: Some(false),
                crash_notifications: Some(false),
                failure_notifications: Some(false),
                desktop_notifications: Some(false),
                system_window_frame: Some(true),
                interface_scale: Some(126),
                reduce_motion: Some(ReduceMotion::Off),
                theme: Some(Theme::System),
            })
            .await
            .unwrap();

        assert_eq!(stored.theme, Theme::System);
        assert!(!stored.curseforge_shown && stored.modrinth_shown);
        assert_eq!(stored.default_site, ContentSite::Modrinth);
        assert_eq!(stored.update_releases, ReleaseLevel::Release);
        assert!(stored.content_updates_on_start);
        assert_eq!(game.release_level().await, ReleaseLevel::Release);
        assert_eq!(stored.launcher_updates, LauncherUpdates::Automatic);
        assert_eq!(game.launcher_updates().await, LauncherUpdates::Automatic);
        let notifications = game.notifications().await;
        assert!(
            !notifications.finished
                && !notifications.updates
                && !notifications.crashes
                && !notifications.failures
                && !notifications.desktop
        );
        assert_eq!(
            stored.window_size,
            Some(WindowSize {
                width: 1280,
                height: 720
            })
        );
        assert!(stored.window_size_on && stored.fullscreen);
        assert_eq!(stored.while_playing, WhilePlaying::Open);
        assert!(!stored.back_after_game);
        assert!(stored.backups_on_exit);
        assert_eq!(stored.backups_kept.count, 20);
        assert_eq!(stored.jvm.extra_flags, "-XX:+UseZGC");
        assert!(!stored.jvm.extra_flags_on);
        assert_eq!(stored.jvm.environment, "A=1");
        assert!(stored.jvm.environment_on);
        assert_eq!(stored.hooks.pre_launch, "sync.exe pull \"$INST_DIR\"");
        assert!(stored.hooks.pre_launch_on);
        assert_eq!(stored.hooks.wrapper, "gamemoderun");
        assert!(!stored.hooks.wrapper_on);
        assert_eq!(stored.hooks.post_exit, "");
        assert!(stored.hooks.post_exit_on);
        assert_eq!(
            stored.jvm.java,
            JavaSetting::Launcher {
                java: None,
                problem: None
            }
        );
        assert!(!stored.discord_presence);
        assert!(!stored.discord_shows_modpack && stored.discord_shows_server);
        assert_eq!(stored.parallel_downloads.count, 32);
        assert_eq!(stored.start_page, StartPage::Library);
        assert!(!stored.servers_shown && stored.saves_shown && !stored.screenshots_shown);
        assert!(stored.schematics_shown);
        assert_eq!(stored.interface_scale.percent, 130);
        assert_eq!(stored.reduce_motion, ReduceMotion::Off);
        assert_eq!(game.launcher_settings().await, stored);
        assert_eq!(game.interface_scale().await.percent(), 130);
        assert!(game.opening().await.library);
        let written: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(&settings_file).unwrap()).unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "format": 1,
                "extraJvmFlags": "-XX:+UseZGC",
                "environment": "A=1",
                "environmentOn": true,
                "preLaunch": "sync.exe pull \"$INST_DIR\"",
                "preLaunchOn": true,
                "wrapper": "gamemoderun",
                "postExitOn": true,
                "windowSize": { "width": 1280, "height": 720 },
                "windowSizeOn": true,
                "fullscreen": true,
                "whilePlaying": "open",
                "backAfterGame": false,
                "backupsOnExit": true,
                "backupsKept": 20,
                "discordPresence": false,
                "discordShowsModpack": false,
                "discordShowsServer": true,
                "parallelDownloads": 32,
                "startPage": "library",
                "serversShown": false,
                "screenshotsShown": false,
                "createringtonPacksShown": false,
                "curseforgeShown": false,
                "defaultSite": "modrinth",
                "updateReleases": "release",
                "contentUpdatesOnStart": true,
                "launcherUpdates": "automatic",
                "releaseNotesShown": false,
                "finishedNotifications": false,
                "updateNotifications": false,
                "crashNotifications": false,
                "failureNotifications": false,
                "desktopNotifications": false,
                "systemWindowFrame": true,
                "interfaceScale": 130,
                "reduceMotion": "off",
                "theme": "system"
            })
        );
        let refused = game_in(&dir)
            .save_launcher_settings(LauncherChange {
                modrinth_shown: Some(false),
                ..LauncherChange::default()
            })
            .await
            .unwrap_err();
        assert_eq!(refused.kind(), GameFailureKind::SitesHidden);
        assert!(game.launcher_settings().await.modrinth_shown);

        game_in(&dir)
            .save_launcher_settings(LauncherChange {
                memory_mb: None,
                java: Some(JavaChoice::Launcher),
                extra_flags: Some(String::new()),
                extra_flags_on: Some(false),
                environment: Some(String::new()),
                environment_on: Some(false),
                pre_launch: Some(String::new()),
                pre_launch_on: Some(false),
                wrapper: Some(String::new()),
                wrapper_on: Some(false),
                post_exit: Some(String::new()),
                post_exit_on: Some(false),
                window_size: None,
                window_size_on: Some(false),
                fullscreen: Some(false),
                while_playing: Some(WhilePlaying::Minimised),
                back_after_game: Some(true),
                backups_on_exit: Some(false),
                backups_kept: Some(5),
                discord_presence: Some(true),
                discord_shows_modpack: Some(true),
                discord_shows_server: Some(false),
                parallel_downloads: Some(16),
                start_page: Some(StartPage::LastOpened),
                servers_shown: Some(true),
                saves_shown: None,
                screenshots_shown: Some(true),
                schematics_shown: Some(true),
                createrington_packs_shown: Some(true),
                curseforge_shown: Some(true),
                modrinth_shown: Some(true),
                default_site: Some(ContentSite::Curseforge),
                update_releases: Some(ReleaseLevel::Alpha),
                content_updates_on_start: Some(false),
                launcher_updates: Some(LauncherUpdates::Ask),
                release_notes_shown: Some(true),
                finished_notifications: Some(true),
                update_notifications: Some(true),
                crash_notifications: Some(true),
                failure_notifications: Some(true),
                desktop_notifications: Some(true),
                system_window_frame: Some(false),
                interface_scale: Some(100),
                reduce_motion: Some(ReduceMotion::System),
                theme: Some(Theme::Dark),
            })
            .await
            .unwrap();
        assert_eq!(
            std::fs::read_to_string(&settings_file).unwrap(),
            "{\n  \"format\": 1,\n  \"windowSize\": {\n    \"width\": 1280,\n    \"height\": 720\n  }\n}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn an_instance_takes_the_launchers_window_unless_it_has_its_own() {
        let dir = scratch_dir("save-options-window");
        let game = game_in(&dir);
        let instance = instance_in(&dir).await;
        let instance_file = instance.folder().join("launcher.json");
        let size = WindowSize {
            width: 1280,
            height: 720,
        };
        game.save_launcher_settings(LauncherChange {
            window_size: Some(size),
            fullscreen: Some(true),
            ..LauncherChange::default()
        })
        .await
        .unwrap();

        let off = game.options(&instance, NO_CONTEXT).await.window;
        assert_eq!(off.launcher_size, None);
        assert!(off.launcher_fullscreen);
        assert_eq!(off.size, None);
        assert_eq!(off.fullscreen, None);

        game.save_launcher_settings(LauncherChange {
            window_size_on: Some(true),
            ..LauncherChange::default()
        })
        .await
        .unwrap();
        let on = game.options(&instance, NO_CONTEXT).await.window;
        assert_eq!(on.launcher_size, Some(size));

        let own = game
            .save_options(
                &instance,
                NO_CONTEXT,
                OptionsChange {
                    window_size: Some(WindowSizeChoice::Custom {
                        width: 1920,
                        height: 1080,
                    }),
                    fullscreen: Some(SwitchChoice::Custom { on: false }),
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap()
            .window;
        assert_eq!(
            own.size,
            Some(WindowSize {
                width: 1920,
                height: 1080
            })
        );
        assert_eq!(own.fullscreen, Some(false));
        assert_eq!(
            std::fs::read_to_string(&instance_file).unwrap(),
            "{\n  \"format\": 1,\n  \"windowSize\": {\n    \"width\": 1920,\n    \"height\": 1080\n  },\n  \"fullscreen\": false\n}"
        );

        let refused = game
            .save_options(
                &instance,
                NO_CONTEXT,
                OptionsChange {
                    content_management: Some(true),
                    window_size: Some(WindowSizeChoice::Custom {
                        width: 100,
                        height: 100,
                    }),
                    ..OptionsChange::default()
                },
            )
            .await;
        assert!(
            matches!(refused, Err(GameError::WindowSize(_))),
            "{refused:?}"
        );
        assert!(!game.options(&instance, NO_CONTEXT).await.content_management);

        let back = game
            .save_options(
                &instance,
                NO_CONTEXT,
                OptionsChange {
                    window_size: Some(WindowSizeChoice::Launcher),
                    fullscreen: Some(SwitchChoice::Launcher),
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap()
            .window;
        assert_eq!(back.size, None);
        assert_eq!(back.fullscreen, None);
        assert!(!instance_file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_refused_launcher_change_stores_none_of_the_others() {
        let dir = scratch_dir("save-launcher-refused");
        let game = game_in(&dir);
        let settings_file = dir.join("settings.json");

        let flags = game
            .save_launcher_settings(LauncherChange {
                discord_presence: Some(false),
                extra_flags: Some("-Xmx4G".into()),
                ..LauncherChange::default()
            })
            .await;
        let environment = game
            .save_launcher_settings(LauncherChange {
                discord_presence: Some(false),
                environment: Some("not a pair".into()),
                ..LauncherChange::default()
            })
            .await;
        let java = game
            .save_launcher_settings(LauncherChange {
                discord_presence: Some(false),
                java: Some(JavaChoice::Own {
                    path: dir.join("missing").join("javaw.exe"),
                }),
                ..LauncherChange::default()
            })
            .await;
        let size = game
            .save_launcher_settings(LauncherChange {
                discord_presence: Some(false),
                window_size: Some(WindowSize {
                    width: 1280,
                    height: 20000,
                }),
                ..LauncherChange::default()
            })
            .await;

        assert!(matches!(flags, Err(GameError::Flag(_))), "{flags:?}");
        assert!(
            matches!(environment, Err(GameError::Environment(_))),
            "{environment:?}"
        );
        assert!(matches!(java, Err(GameError::Java(_))), "{java:?}");
        assert!(matches!(size, Err(GameError::WindowSize(_))), "{size:?}");
        assert!(!settings_file.exists());
        assert!(game.launcher_settings().await.discord_presence);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn an_instance_takes_the_launchers_flags_unless_it_has_its_own_which_may_be_none() {
        let dir = scratch_dir("save-options-launcher-flags");
        let game = game_in(&dir);
        let instance = instance_in(&dir).await;
        let instance_file = instance.folder().join("launcher.json");
        game.save_launcher_settings(LauncherChange {
            extra_flags: Some("-XX:+UseZGC".into()),
            extra_flags_on: Some(true),
            environment: Some("A=1".into()),
            environment_on: Some(true),
            ..LauncherChange::default()
        })
        .await
        .unwrap();

        let untouched = game.options(&instance, NO_CONTEXT).await.jvm;
        assert_eq!(untouched.launcher_flags, "-XX:+UseZGC");
        assert_eq!(untouched.launcher_environment, "A=1");
        assert!(!untouched.extra_flags_on && !untouched.environment_on);

        let own = game
            .save_options(
                &instance,
                NO_CONTEXT,
                OptionsChange {
                    extra_flags: Some("-Dfoo=bar".into()),
                    extra_flags_on: Some(true),
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap()
            .jvm;
        assert!(own.extra_flags_on);
        assert_eq!(own.extra_flags, "-Dfoo=bar");
        assert_eq!(
            std::fs::read_to_string(&instance_file).unwrap(),
            "{\n  \"format\": 1,\n  \"extraJvmFlags\": \"-Dfoo=bar\"\n}"
        );

        let none = game
            .save_options(
                &instance,
                NO_CONTEXT,
                OptionsChange {
                    extra_flags: Some(String::new()),
                    environment_on: Some(true),
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap()
            .jvm;
        assert!(none.extra_flags_on && none.environment_on);
        assert_eq!(none.extra_flags, "");
        assert_eq!(
            std::fs::read_to_string(&instance_file).unwrap(),
            "{\n  \"format\": 1,\n  \"extraJvmFlagsOn\": true,\n  \"environmentOn\": true\n}"
        );

        let back = game
            .save_options(
                &instance,
                NO_CONTEXT,
                OptionsChange {
                    extra_flags_on: Some(false),
                    environment_on: Some(false),
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap()
            .jvm;
        assert!(!back.extra_flags_on && !back.environment_on);
        assert!(!instance_file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_launcher_change_that_changes_nothing_writes_no_file() {
        let dir = scratch_dir("save-launcher-unchanged");
        let game = game_in(&dir);

        let stored = game
            .save_launcher_settings(LauncherChange {
                discord_presence: Some(true),
                ..LauncherChange::default()
            })
            .await
            .unwrap();

        assert!(stored.discord_presence);
        assert!(!dir.join("settings.json").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_reset_forgets_every_launcher_setting_and_leaves_an_instance_its_own() {
        let dir = scratch_dir("reset-launcher");
        let game = game_in(&dir);
        let instance = instance_in(&dir).await;
        let settings_file = dir.join("settings.json");
        game.save_launcher_settings(LauncherChange {
            discord_presence: Some(false),
            theme: Some(Theme::System),
            ..LauncherChange::default()
        })
        .await
        .unwrap();
        game.set_custom_memory(&instance, Some(2048)).await.unwrap();
        assert!(settings_file.is_file());

        let reset = game.reset_launcher_settings().await.unwrap();

        assert!(reset.discord_presence);
        assert_eq!(reset.theme, Theme::Dark);
        assert_eq!(game.launcher_settings().await, reset);
        assert!(!settings_file.exists());
        assert_eq!(game.memory(&instance).await.in_effect_mb(), 2048);
        assert!(game.reset_launcher_settings().await.is_ok());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn content_management_is_off_until_it_is_turned_on_and_stays_with_the_instance() {
        let dir = scratch_dir("save-content-management");
        let game = game_in(&dir);
        let instance = instance_in(&dir).await;
        let instance_file = instance.folder().join("launcher.json");
        assert!(!game.content_management(&instance).await);

        let saved = game
            .save_options(
                &instance,
                NO_CONTEXT,
                OptionsChange {
                    content_management: Some(true),
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap();

        assert!(saved.content_management);
        assert!(game.content_management(&instance).await);
        assert_eq!(
            std::fs::read_to_string(&instance_file).unwrap(),
            "{\n  \"format\": 1,\n  \"contentManagement\": true\n}"
        );
        assert!(
            !game
                .content_management(&other_instance_in(&dir).await)
                .await
        );

        game.save_options(
            &instance,
            NO_CONTEXT,
            OptionsChange {
                content_management: Some(false),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap();
        assert!(!instance_file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn every_option_is_stored_in_one_write() {
        let dir = scratch_dir("save-options-all");
        let game = game_in(&dir);
        let instance = instance_in(&dir).await;
        let min_mb = game.memory(&instance).await.min_mb;

        let saved = game
            .save_options(
                &instance,
                NO_CONTEXT,
                OptionsChange {
                    content_management: Some(true),
                    memory: Some(MemoryChoice::Custom { memory_mb: min_mb }),
                    java: Some(JavaChoice::Launcher),
                    extra_flags: Some("  -XX:+UseStringDeduplication ".into()),
                    extra_flags_on: Some(false),
                    environment: Some("MESA_GL_VERSION_OVERRIDE=4.5".into()),
                    environment_on: Some(false),
                    pre_launch: Some(" sync.exe pull ".into()),
                    pre_launch_on: Some(true),
                    wrapper: Some("gamemoderun".into()),
                    wrapper_on: Some(false),
                    post_exit: None,
                    post_exit_on: Some(true),
                    window_size: Some(WindowSizeChoice::Custom {
                        width: 1280,
                        height: 720,
                    }),
                    fullscreen: Some(SwitchChoice::Custom { on: true }),
                    backups_on_exit: Some(SwitchChoice::Custom { on: true }),
                    backups_kept: Some(BackupsKeptChoice::Custom { count: 0 }),
                },
            )
            .await
            .unwrap();

        assert_eq!(game.options(&instance, NO_CONTEXT).await, saved);
        assert_eq!(saved.backups.on, Some(true));
        assert_eq!(saved.backups.kept, Some(1));
        assert!(!saved.backups.launcher_on);
        assert_eq!(saved.backups.launcher_kept.count, 5);
        assert_eq!(saved.hooks.pre_launch, "sync.exe pull");
        assert!(saved.hooks.pre_launch_on);
        assert_eq!(saved.hooks.wrapper, "gamemoderun");
        assert!(!saved.hooks.wrapper_on);
        assert_eq!(saved.hooks.post_exit, "");
        assert!(saved.hooks.post_exit_on);
        assert_eq!(saved.hooks.launcher_pre_launch, "");
        assert_eq!(
            saved.window.size,
            Some(WindowSize {
                width: 1280,
                height: 720
            })
        );
        assert_eq!(saved.window.fullscreen, Some(true));
        assert!(saved.content_management);
        assert_eq!(saved.memory.custom_mb, Some(min_mb));
        assert_eq!(saved.jvm.extra_flags, "-XX:+UseStringDeduplication");
        assert!(!saved.jvm.extra_flags_on);
        assert_eq!(saved.jvm.environment, "MESA_GL_VERSION_OVERRIDE=4.5");
        assert!(!saved.jvm.environment_on);
        let written: serde_json::Value = serde_json::from_slice(
            &std::fs::read(instance.folder().join("launcher.json")).unwrap(),
        )
        .unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "format": 1,
                "customMemoryMb": min_mb,
                "contentManagement": true,
                "extraJvmFlags": "-XX:+UseStringDeduplication",
                "extraJvmFlagsOn": false,
                "environment": "MESA_GL_VERSION_OVERRIDE=4.5",
                "environmentOn": false,
                "preLaunch": "sync.exe pull",
                "wrapper": "gamemoderun",
                "wrapperOn": false,
                "postExitOn": true,
                "windowSize": { "width": 1280, "height": 720 },
                "fullscreen": true,
                "backupsOnExit": true,
                "backupsKept": 1
            })
        );

        let back = game
            .save_options(
                &instance,
                NO_CONTEXT,
                OptionsChange {
                    memory: Some(MemoryChoice::Launcher),
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap();
        assert_eq!(back.memory.custom_mb, None);
        assert!(back.content_management);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_refused_change_stores_none_of_the_others() {
        let dir = scratch_dir("save-options-refused");
        let game = game_in(&dir);
        let instance = instance_in(&dir).await;
        let instance_file = instance.folder().join("launcher.json");

        let flags = game
            .save_options(
                &instance,
                NO_CONTEXT,
                OptionsChange {
                    content_management: Some(true),
                    extra_flags: Some("-Xmx4G".into()),
                    ..OptionsChange::default()
                },
            )
            .await;
        let environment = game
            .save_options(
                &instance,
                NO_CONTEXT,
                OptionsChange {
                    content_management: Some(true),
                    environment: Some("not a pair".into()),
                    ..OptionsChange::default()
                },
            )
            .await;
        let java = game
            .save_options(
                &instance,
                NO_CONTEXT,
                OptionsChange {
                    content_management: Some(true),
                    java: Some(JavaChoice::Own {
                        path: dir.join("missing").join("javaw.exe"),
                    }),
                    ..OptionsChange::default()
                },
            )
            .await;

        assert!(matches!(flags, Err(GameError::Flag(_))), "{flags:?}");
        assert!(
            matches!(environment, Err(GameError::Environment(_))),
            "{environment:?}"
        );
        assert!(matches!(java, Err(GameError::Java(_))), "{java:?}");
        assert!(!instance_file.exists());
        assert!(!game.content_management(&instance).await);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn changes_read_what_the_window_sends() {
        let launcher: LauncherChange =
            serde_json::from_value(serde_json::json!({ "parallelDownloads": 8 })).unwrap();
        assert_eq!(
            launcher,
            LauncherChange {
                parallel_downloads: Some(8),
                ..LauncherChange::default()
            }
        );

        let options: OptionsChange = serde_json::from_value(serde_json::json!({
            "memory": { "kind": "custom", "memoryMb": 6144 },
            "java": { "kind": "own", "path": "C:\\Java\\bin\\javaw.exe" },
            "extraFlagsOn": false
        }))
        .unwrap();
        assert_eq!(
            options,
            OptionsChange {
                memory: Some(MemoryChoice::Custom { memory_mb: 6144 }),
                java: Some(JavaChoice::Own {
                    path: PathBuf::from("C:\\Java\\bin\\javaw.exe")
                }),
                extra_flags_on: Some(false),
                ..OptionsChange::default()
            }
        );
        let launcher_java: OptionsChange =
            serde_json::from_value(serde_json::json!({ "java": { "kind": "launcher" } })).unwrap();
        assert_eq!(launcher_java.java, Some(JavaChoice::Launcher));
    }
}
