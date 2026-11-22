use std::path::PathBuf;

use launcher_install::{Instance, LaunchProfile, ParallelDownloads};
use serde::{Deserialize, Serialize};

use crate::{
    backups::{AutoBackupSettings, BackupsKept, BackupsKeptSetting},
    error::GameError,
    game::{save_own, Game},
    game_window::{GameWindowSettings, WindowSize, WindowSizeRefused},
    hooks::{HookSettings, LauncherHooks},
    jvm_settings::{JvmContext, JvmSettings, LauncherJvm},
    memory::{self, MemorySettings},
    overridable::Choice,
    preferences::{InterfaceScale, InterfaceScaleSetting, Preferences, PreferencesChange},
    settings::{self, InstanceSettings, LauncherSettings, ParallelDownloadsSetting},
    sources::SitesHidden,
    texts::TextsChange,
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
    pub java: Option<Choice<PathBuf>>,
    /// The typed settings for every instance that does not use its own.
    #[serde(flatten)]
    pub texts: TextsChange,
    /// The size the game window opens with for every instance without one of its own, refused outside the range.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub window_size: Option<WindowSize>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub window_size_on: Option<bool>,
    /// How many automatic backups of one world stay, moved into the range the launcher allows.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub backups_kept: Option<u32>,
    /// How many files download at once, moved into the range the launcher allows.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub parallel_downloads: Option<u32>,
    /// The scale in percent, moved onto the nearest step within the range the launcher allows.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub interface_scale: Option<u32>,
    /// The settings stored as the window shows them. Hiding CurseForge and Modrinth both is refused.
    #[serde(flatten)]
    pub preferences: PreferencesChange,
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
    pub backups_kept: BackupsKeptSetting,
    pub parallel_downloads: ParallelDownloadsSetting,
    pub interface_scale: InterfaceScaleSetting,
    #[serde(flatten)]
    pub preferences: Preferences,
}

/// What the player changed on the Options page of an instance, saved together. A field left out keeps what is stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct OptionsChange {
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub content_management: Option<bool>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub memory: Option<Choice<u64>>,
    /// A `java` or `javaw` executable the player picked, checked before anything is saved.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub java: Option<Choice<PathBuf>>,
    /// The instance's own typed settings. A switch says whether the game gets the instance's own text instead of the launcher's.
    #[serde(flatten)]
    pub texts: TextsChange,
    /// The size this instance's game window opens with, refused outside the range.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub window_size: Option<Choice<WindowSize>>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub fullscreen: Option<Choice<bool>>,
    /// Whether the worlds played in this instance are backed up once its game has ended.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub backups_on_exit: Option<Choice<bool>>,
    /// How many automatic backups of one world of this instance stay, moved into the range the launcher allows.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub backups_kept: Option<Choice<u32>>,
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

impl LauncherValues {
    fn of(launcher: &LauncherSettings, jvm: LauncherJvm, total_mb: Option<u64>) -> Self {
        Self {
            memory: memory::settings(launcher.memory_mb, None, total_mb),
            jvm,
            hooks: LauncherHooks::of(launcher),
            window_size: launcher.window_size,
            window_size_on: launcher.window_size_on,
            backups_kept: launcher.backups_kept.into(),
            parallel_downloads: launcher.parallel_downloads.into(),
            interface_scale: launcher.interface_scale.into(),
            preferences: launcher.preferences.clone(),
        }
    }
}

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
    launcher.texts.apply(&change.texts);
    if let Some(size) = change.window_size {
        launcher.window_size = Some(size);
    }
    if let Some(on) = change.window_size_on {
        launcher.window_size_on = on;
    }
    if let Some(count) = change.backups_kept {
        launcher.backups_kept = BackupsKept::nearest(count.into());
    }
    if let Some(count) = change.parallel_downloads {
        launcher.parallel_downloads = ParallelDownloads::nearest(count.into());
    }
    if let Some(percent) = change.interface_scale {
        launcher.interface_scale = InterfaceScale::nearest(percent.into());
    }
    launcher.preferences.apply(change.preferences);
}

fn checked(size: WindowSize) -> Result<WindowSize, WindowSizeRefused> {
    WindowSize::checked(size.width, size.height)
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
        self.instance_options(
            instance,
            &launcher,
            &own,
            context,
            memory::total_memory_mb(),
        )
        .await
    }

    async fn instance_options(
        &self,
        instance: &Instance,
        launcher: &LauncherSettings,
        own: &InstanceSettings,
        context: JvmContext<'_>,
        total_mb: Option<u64>,
    ) -> InstanceOptions {
        InstanceOptions {
            content_management: own.content_management,
            memory: memory::settings(launcher.memory_mb, own.custom_memory_mb, total_mb),
            jvm: self.jvm_settings(instance, launcher, own, context).await,
            hooks: HookSettings::of(launcher, own),
            window: GameWindowSettings::of(launcher, own),
            backups: AutoBackupSettings::of(launcher, own),
        }
    }

    async fn java_to_store(
        &self,
        choice: Option<&Choice<PathBuf>>,
        profile: Option<&LaunchProfile>,
    ) -> Result<Option<Option<PathBuf>>, GameError> {
        Ok(match choice {
            None => None,
            Some(Choice::Launcher) => Some(None),
            Some(Choice::Custom { value }) => Some(Some(self.usable_java(value, profile).await?)),
        })
    }

    /// Checks every change to the launcher's settings, then stores them all in one write: a change that is refused leaves the file as it was. Answers with what is stored.
    pub async fn save_launcher_settings(
        &self,
        change: LauncherChange,
    ) -> Result<LauncherValues, GameError> {
        let java_path = self.java_to_store(change.java.as_ref(), None).await?;
        change.texts.check()?;
        change.window_size.map(checked).transpose()?;

        let total_mb = memory::total_memory_mb();
        let saving = self.saving.lock().await;
        let stored = self.launcher_settings_to_change().await?;
        let mut launcher = stored.clone();
        apply(&mut launcher, change, java_path, total_mb);
        let shown = &launcher.preferences;
        if !shown.curseforge_shown && !shown.modrinth_shown {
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
        let java_path = self
            .java_to_store(change.java.as_ref(), context.profile)
            .await?;
        change.texts.check()?;
        let window_size = change
            .window_size
            .map(|choice| choice.own().map(checked).transpose())
            .transpose()?;

        let total_mb = memory::total_memory_mb();
        let saving = self.saving.lock().await;
        let (launcher, stored) = self.settings_to_change(instance).await?;
        let mut own = stored.clone();
        own.texts.pin();
        own.texts.apply(&change.texts);
        own.texts.tidy();
        if let Some(on) = change.content_management {
            own.content_management = on;
        }
        if let Some(choice) = change.memory {
            own.custom_memory_mb =
                memory::settings(launcher.memory_mb, choice.own(), total_mb).custom_mb;
        }
        if let Some(path) = java_path {
            own.java_path = path;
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
            own.backups_kept = choice.own().map(|count| BackupsKept::nearest(count.into()));
        }
        if own != stored {
            save_own(instance, &own)
                .await
                .map_err(GameError::Settings)?;
        }
        drop(saving);

        Ok(self
            .instance_options(instance, &launcher, &own, context, total_mb)
            .await)
    }
}

#[cfg(test)]
mod tests;
