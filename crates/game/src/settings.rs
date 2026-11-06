use std::{
    io,
    path::{Path, PathBuf},
};

use launcher_api::ReleaseLevel;
use launcher_install::{InstanceId, ParallelDownloads};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::{Map, Value};
use tokio::fs;

use crate::{
    backups::{readable_kept, BackupsKept},
    game_window::{readable_size, WhilePlaying, WindowSize},
    hooks::Hook,
    notices::{LauncherUpdates, Notifications},
    preferences::{readable, InterfaceScale, ReduceMotion, StartPage, Theme},
    sources::ContentSite,
};

const FORMAT: u32 = 1;

pub(crate) trait Stored: DeserializeOwned + Default {
    fn in_this_format(self) -> Self;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct LauncherSettings {
    #[serde(default = "launcher_core::format::first")]
    pub format: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_mb: Option<u64>,
    /// A Java the player picked for every instance without one of its own, instead of the launcher's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub java_path: Option<PathBuf>,
    /// JVM flags for every instance without flags of its own, as typed.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub extra_jvm_flags: String,
    /// Whether the flags are passed to the game. Off until the player turns it on.
    #[serde(skip_serializing_if = "is_off")]
    pub extra_jvm_flags_on: bool,
    /// Environment variables for every instance without variables of its own, `NAME=value` pairs as typed.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub environment: String,
    #[serde(skip_serializing_if = "is_off")]
    pub environment_on: bool,
    /// The command run before the game of every instance without one of its own starts, as typed.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pre_launch: String,
    /// Whether the command is run. Off until the player turns it on.
    #[serde(skip_serializing_if = "is_off")]
    pub pre_launch_on: bool,
    /// The command the game of every instance without one of its own is started through, as typed.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub wrapper: String,
    #[serde(skip_serializing_if = "is_off")]
    pub wrapper_on: bool,
    /// The command run once the game of every instance without one of its own has ended, as typed.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub post_exit: String,
    #[serde(skip_serializing_if = "is_off")]
    pub post_exit_on: bool,
    /// The size the game window opens with for every instance without a size of its own, as typed.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "readable_size"
    )]
    pub window_size: Option<WindowSize>,
    /// Whether the size is asked of the game. Off until the player turns it on: the game decides.
    #[serde(skip_serializing_if = "is_off")]
    pub window_size_on: bool,
    /// Whether the game of every instance without a choice of its own starts in fullscreen.
    #[serde(skip_serializing_if = "is_off")]
    pub fullscreen: bool,
    #[serde(
        skip_serializing_if = "WhilePlaying::is_default",
        deserialize_with = "readable"
    )]
    pub while_playing: WhilePlaying,
    /// Whether the window minimised for the game comes back once the game closes.
    #[serde(skip_serializing_if = "is_on")]
    pub back_after_game: bool,
    /// Whether the worlds played are backed up once the game of every instance without a choice of its own has ended. Off until the player turns it on.
    #[serde(skip_serializing_if = "is_off")]
    pub backups_on_exit: bool,
    /// How many automatic backups of one world stay, for every instance without a count of its own.
    #[serde(
        skip_serializing_if = "BackupsKept::is_default",
        deserialize_with = "readable"
    )]
    pub backups_kept: BackupsKept,
    #[serde(skip_serializing_if = "is_on")]
    pub discord_presence: bool,
    /// Whether Discord is told the modpack's name and icon.
    #[serde(skip_serializing_if = "is_on")]
    pub discord_shows_modpack: bool,
    /// Whether Discord is told the server the launcher started the game on. Off until the player turns it on: the address may be a private one.
    #[serde(skip_serializing_if = "is_off")]
    pub discord_shows_server: bool,
    #[serde(
        skip_serializing_if = "ParallelDownloads::is_default",
        deserialize_with = "readable_count"
    )]
    pub parallel_downloads: ParallelDownloads,
    #[serde(
        skip_serializing_if = "LastView::is_library",
        deserialize_with = "readable_view"
    )]
    pub last_view: LastView,
    #[serde(
        skip_serializing_if = "StartPage::is_default",
        deserialize_with = "readable"
    )]
    pub start_page: StartPage,
    #[serde(skip_serializing_if = "is_on")]
    pub servers_shown: bool,
    #[serde(skip_serializing_if = "is_on")]
    pub saves_shown: bool,
    #[serde(skip_serializing_if = "is_on")]
    pub screenshots_shown: bool,
    #[serde(skip_serializing_if = "is_on")]
    pub schematics_shown: bool,
    /// Whether the Add instance window offers the Createrington packs.
    #[serde(skip_serializing_if = "is_on")]
    pub createrington_packs_shown: bool,
    /// Whether the Add content and Add instance windows offer CurseForge. Never off together with `modrinth_shown`.
    #[serde(skip_serializing_if = "is_on")]
    pub curseforge_shown: bool,
    /// Whether the Add content and Add instance windows offer Modrinth.
    #[serde(skip_serializing_if = "is_on")]
    pub modrinth_shown: bool,
    /// The site the Add content and Add instance windows open on.
    #[serde(
        skip_serializing_if = "ContentSite::is_default",
        deserialize_with = "readable"
    )]
    pub default_site: ContentSite,
    /// The least finished files that count as updates and as a project's newest. Everything until chosen otherwise.
    #[serde(
        skip_serializing_if = "ReleaseLevel::is_default",
        deserialize_with = "readable"
    )]
    pub update_releases: ReleaseLevel,
    /// Whether the open modpack's content is checked for updates as soon as the launcher opens it, instead of once its Contents page is opened. Off until the player turns it on.
    #[serde(skip_serializing_if = "is_off")]
    pub content_updates_on_start: bool,
    #[serde(
        skip_serializing_if = "LauncherUpdates::is_default",
        deserialize_with = "readable"
    )]
    pub launcher_updates: LauncherUpdates,
    /// Whether the release notes open by themselves after an update.
    #[serde(skip_serializing_if = "is_on")]
    pub release_notes_shown: bool,
    #[serde(skip_serializing_if = "is_on")]
    pub finished_notifications: bool,
    #[serde(skip_serializing_if = "is_on")]
    pub update_notifications: bool,
    #[serde(skip_serializing_if = "is_on")]
    pub crash_notifications: bool,
    #[serde(skip_serializing_if = "is_on")]
    pub failure_notifications: bool,
    /// Whether a wanted notice also becomes a desktop notification while the window is in the background.
    #[serde(skip_serializing_if = "is_on")]
    pub desktop_notifications: bool,
    /// Whether the window wears the system's frame instead of the launcher's own title bar.
    #[serde(skip_serializing_if = "is_off")]
    pub system_window_frame: bool,
    #[serde(skip_serializing_if = "InterfaceScale::is_default")]
    pub interface_scale: InterfaceScale,
    #[serde(
        skip_serializing_if = "ReduceMotion::is_default",
        deserialize_with = "readable"
    )]
    pub reduce_motion: ReduceMotion,
    #[serde(
        skip_serializing_if = "Theme::is_default",
        deserialize_with = "readable"
    )]
    pub theme: Theme,
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

/// The Parallel downloads setting as the window shows it: the count in effect and the range it can be moved in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ParallelDownloadsSetting {
    pub count: u32,
    pub min: u32,
    pub max: u32,
}

impl From<ParallelDownloads> for ParallelDownloadsSetting {
    fn from(count: ParallelDownloads) -> Self {
        Self {
            count: count.count(),
            min: ParallelDownloads::LEAST,
            max: ParallelDownloads::MOST,
        }
    }
}

/// What the window showed when the launcher closed, so it opens on it again.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum LastView {
    #[default]
    Library,
    Instance {
        id: InstanceId,
    },
}

impl LastView {
    fn is_library(&self) -> bool {
        *self == Self::Library
    }
}

fn readable_view<'de, D: serde::Deserializer<'de>>(deserializer: D) -> Result<LastView, D::Error> {
    let stored = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value(stored).unwrap_or_default())
}

fn readable_count<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<ParallelDownloads, D::Error> {
    let stored = Value::deserialize(deserializer)?;
    Ok(stored
        .as_f64()
        .map_or_else(ParallelDownloads::default, |count| {
            ParallelDownloads::nearest(count as u64)
        }))
}

fn is_on(setting: &bool) -> bool {
    *setting
}

fn is_off(setting: &bool) -> bool {
    !*setting
}

fn is_zero(seconds: &u64) -> bool {
    *seconds == 0
}

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            format: FORMAT,
            memory_mb: None,
            java_path: None,
            extra_jvm_flags: String::new(),
            extra_jvm_flags_on: false,
            environment: String::new(),
            environment_on: false,
            pre_launch: String::new(),
            pre_launch_on: false,
            wrapper: String::new(),
            wrapper_on: false,
            post_exit: String::new(),
            post_exit_on: false,
            window_size: None,
            window_size_on: false,
            fullscreen: false,
            while_playing: WhilePlaying::default(),
            back_after_game: true,
            backups_on_exit: false,
            backups_kept: BackupsKept::default(),
            discord_presence: true,
            discord_shows_modpack: true,
            discord_shows_server: false,
            parallel_downloads: ParallelDownloads::default(),
            last_view: LastView::Library,
            start_page: StartPage::default(),
            servers_shown: true,
            saves_shown: true,
            screenshots_shown: true,
            schematics_shown: true,
            createrington_packs_shown: true,
            curseforge_shown: true,
            modrinth_shown: true,
            default_site: ContentSite::default(),
            update_releases: ReleaseLevel::default(),
            content_updates_on_start: false,
            launcher_updates: LauncherUpdates::default(),
            release_notes_shown: true,
            finished_notifications: true,
            update_notifications: true,
            crash_notifications: true,
            failure_notifications: true,
            desktop_notifications: true,
            system_window_frame: false,
            interface_scale: InterfaceScale::default(),
            reduce_motion: ReduceMotion::default(),
            theme: Theme::default(),
            unknown: Map::new(),
        }
    }
}

impl LauncherSettings {
    pub(crate) fn notifications(&self) -> Notifications {
        Notifications {
            finished: self.finished_notifications,
            updates: self.update_notifications,
            crashes: self.crash_notifications,
            failures: self.failure_notifications,
            desktop: self.desktop_notifications,
        }
    }

    /// The command of `hook` as typed, whether it is on or not.
    pub(crate) fn hook(&self, hook: Hook) -> &str {
        match hook {
            Hook::PreLaunch => &self.pre_launch,
            Hook::Wrapper => &self.wrapper,
            Hook::PostExit => &self.post_exit,
        }
    }

    pub(crate) fn hook_on(&self, hook: Hook) -> bool {
        match hook {
            Hook::PreLaunch => self.pre_launch_on,
            Hook::Wrapper => self.wrapper_on,
            Hook::PostExit => self.post_exit_on,
        }
    }
}

impl Stored for LauncherSettings {
    fn in_this_format(self) -> Self {
        Self {
            format: self.format.max(FORMAT),
            ..self
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct InstanceSettings {
    #[serde(default = "launcher_core::format::first")]
    pub format: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_memory_mb: Option<u64>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub content_management: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub last_played_at: Option<u64>,
    #[serde(skip_serializing_if = "is_zero")]
    pub played_seconds: u64,
    /// A Java the player picked for this instance instead of the launcher's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub java_path: Option<PathBuf>,
    /// The player's own JVM flags as typed, checked when they were saved.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub extra_jvm_flags: String,
    /// Whether the game gets the instance's own flags instead of the launcher's. Unset, it does once there are some: a file of an older launcher never says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra_jvm_flags_on: Option<bool>,
    /// Environment variables for the game as typed, `NAME=value` pairs, checked when they were saved.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub environment: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub environment_on: Option<bool>,
    /// The command run before this instance's game starts, as typed.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub pre_launch: String,
    /// Whether the game gets the instance's own pre-launch command, which may be none, instead of the launcher's. Unset, it does once there is one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pre_launch_on: Option<bool>,
    /// The command this instance's game is started through, as typed.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub wrapper: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub wrapper_on: Option<bool>,
    /// The command run once this instance's game has ended, as typed.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub post_exit: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub post_exit_on: Option<bool>,
    /// The size this instance's game window opens with instead of the launcher's.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "readable_size"
    )]
    pub window_size: Option<WindowSize>,
    /// Whether this instance's game starts in fullscreen, instead of the launcher's choice.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fullscreen: Option<bool>,
    /// Whether the worlds played in this instance are backed up once its game has ended, instead of the launcher's choice.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backups_on_exit: Option<bool>,
    /// How many automatic backups of one world of this instance stay, instead of the launcher's count.
    #[serde(
        skip_serializing_if = "Option::is_none",
        deserialize_with = "readable_kept"
    )]
    pub backups_kept: Option<BackupsKept>,
    #[serde(rename = "memoryMb", skip_serializing)]
    pub memory_before_launcher_settings: Option<u64>,
    #[serde(flatten)]
    pub unknown: Map<String, Value>,
}

impl Default for InstanceSettings {
    fn default() -> Self {
        Self {
            format: FORMAT,
            custom_memory_mb: None,
            content_management: false,
            last_played_at: None,
            played_seconds: 0,
            java_path: None,
            extra_jvm_flags: String::new(),
            extra_jvm_flags_on: None,
            environment: String::new(),
            environment_on: None,
            pre_launch: String::new(),
            pre_launch_on: None,
            wrapper: String::new(),
            wrapper_on: None,
            post_exit: String::new(),
            post_exit_on: None,
            window_size: None,
            fullscreen: None,
            backups_on_exit: None,
            backups_kept: None,
            memory_before_launcher_settings: None,
            unknown: Map::new(),
        }
    }
}

impl InstanceSettings {
    /// Whether the game gets the instance's own flags, which may be none, instead of the launcher's.
    pub(crate) fn flags_own(&self) -> bool {
        self.extra_jvm_flags_on
            .unwrap_or(!self.extra_jvm_flags.is_empty())
    }

    /// Whether the game gets the instance's own environment variables instead of the launcher's.
    pub(crate) fn environment_own(&self) -> bool {
        self.environment_on.unwrap_or(!self.environment.is_empty())
    }

    /// The instance's own command of `hook` as typed, whether it is the one in effect or not.
    pub(crate) fn hook(&self, hook: Hook) -> &str {
        match hook {
            Hook::PreLaunch => &self.pre_launch,
            Hook::Wrapper => &self.wrapper,
            Hook::PostExit => &self.post_exit,
        }
    }

    /// Whether the game gets the instance's own command of `hook`, which may be none, instead of the launcher's.
    pub(crate) fn hook_own(&self, hook: Hook) -> bool {
        self.hook_switch(hook)
            .unwrap_or(!self.hook(hook).is_empty())
    }

    pub(crate) fn hook_switch(&self, hook: Hook) -> Option<bool> {
        match hook {
            Hook::PreLaunch => self.pre_launch_on,
            Hook::Wrapper => self.wrapper_on,
            Hook::PostExit => self.post_exit_on,
        }
    }

    pub(crate) fn set_hook(&mut self, hook: Hook, command: Option<String>, on: Option<bool>) {
        let (text, switch) = match hook {
            Hook::PreLaunch => (&mut self.pre_launch, &mut self.pre_launch_on),
            Hook::Wrapper => (&mut self.wrapper, &mut self.wrapper_on),
            Hook::PostExit => (&mut self.post_exit, &mut self.post_exit_on),
        };
        if let Some(command) = command {
            *text = command;
        }
        if let Some(on) = on {
            *switch = Some(on);
        }
    }

    /// Drops a choice the text alone says, so the file holds only what an older launcher would not read the same.
    pub(crate) fn tidy(&mut self) {
        if self.extra_jvm_flags_on == Some(!self.extra_jvm_flags.is_empty()) {
            self.extra_jvm_flags_on = None;
        }
        if self.environment_on == Some(!self.environment.is_empty()) {
            self.environment_on = None;
        }
        for hook in Hook::ALL {
            if self.hook_switch(hook) == Some(!self.hook(hook).is_empty()) {
                self.set_hook_switch(hook, None);
            }
        }
    }

    fn set_hook_switch(&mut self, hook: Hook, on: Option<bool>) {
        match hook {
            Hook::PreLaunch => self.pre_launch_on = on,
            Hook::Wrapper => self.wrapper_on = on,
            Hook::PostExit => self.post_exit_on = on,
        }
    }
}

impl Stored for InstanceSettings {
    fn in_this_format(self) -> Self {
        Self {
            format: self.format.max(FORMAT),
            ..self
        }
    }
}

pub(crate) fn part_of(path: &Path) -> PathBuf {
    path.with_extension(format!("json.{}.part", std::process::id()))
}

enum Unreadable {
    Io(io::Error),
    Invalid,
}

/// The settings in this file, or the defaults when there is none. A file that is there but cannot be read or is not valid counts as the defaults, for a reader that only shows them.
pub(crate) async fn load<T: Stored>(path: &Path) -> T {
    read(path).await.unwrap_or_default()
}

/// The settings in this file, the defaults when there is none, and `None` when the file is there but cannot be read or is not valid, so a write nobody asked for does not replace it with the defaults.
pub(crate) async fn load_readable<T: Stored>(path: &Path) -> Option<T> {
    read(path).await.ok()
}

/// The settings a change the player asked for starts from: the stored ones, the defaults when there is no file or it holds nothing valid, and the error when the file is there but could not be read, so the change never replaces settings it did not see.
pub(crate) async fn load_to_change<T: Stored>(path: &Path) -> io::Result<T> {
    match read(path).await {
        Ok(settings) => Ok(settings),
        Err(Unreadable::Invalid) => Ok(T::default()),
        Err(Unreadable::Io(error)) => Err(error),
    }
}

async fn read<T: Stored>(path: &Path) -> Result<T, Unreadable> {
    let json = match fs::read(path).await {
        Ok(json) => json,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(T::default()),
        Err(error) => {
            log::warn!("could not read {}: {error}", path.display());
            return Err(Unreadable::Io(error));
        }
    };
    serde_json::from_slice(&json)
        .map(T::in_this_format)
        .map_err(|error| {
            log::warn!("{} is not valid: {error}", path.display());
            Unreadable::Invalid
        })
}

pub(crate) async fn save<T: Serialize>(path: &Path, settings: &T) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).await?;
    }
    let part = part_of(path);
    fs::write(&part, serde_json::to_vec_pretty(settings)?).await?;
    if let Err(error) = fs::rename(&part, path).await {
        let _ = fs::remove_file(&part).await;
        return Err(error);
    }
    Ok(())
}

pub(crate) async fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path).await {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::scratch_dir;

    #[tokio::test]
    async fn saved_settings_are_loaded_again() {
        let dir = scratch_dir("settings");
        let path = dir.join("instance").join("launcher.json");
        assert_eq!(
            load::<InstanceSettings>(&path).await,
            InstanceSettings::default()
        );

        let chosen = InstanceSettings {
            custom_memory_mb: Some(6144),
            ..InstanceSettings::default()
        };
        save(&path, &chosen).await.unwrap();

        assert_eq!(load::<InstanceSettings>(&path).await, chosen);
        assert!(!part_of(&path).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn last_view_is_stored_and_one_this_launcher_cannot_read_is_the_library() {
        let dir = scratch_dir("settings-view");
        let path = dir.join("settings.json");
        let opened = LauncherSettings {
            last_view: LastView::Instance {
                id: "a1b2".parse().unwrap(),
            },
            ..LauncherSettings::default()
        };
        save(&path, &opened).await.unwrap();

        let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            written["lastView"],
            serde_json::json!({ "kind": "instance", "id": "a1b2" })
        );
        assert_eq!(load::<LauncherSettings>(&path).await, opened);

        std::fs::write(
            &path,
            br#"{"memoryMb":4096,"lastView":{"kind":"featured"}}"#,
        )
        .unwrap();
        let read: LauncherSettings = load(&path).await;
        assert_eq!(read.memory_mb, Some(4096));
        assert_eq!(read.last_view, LastView::Library);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn parallel_downloads_are_stored_unless_the_default_and_read_within_the_range() {
        let dir = scratch_dir("settings-parallel");
        let path = dir.join("settings.json");
        let chosen = LauncherSettings {
            parallel_downloads: ParallelDownloads::nearest(32),
            ..LauncherSettings::default()
        };
        save(&path, &chosen).await.unwrap();

        let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(written["parallelDownloads"], serde_json::json!(32));
        assert_eq!(load::<LauncherSettings>(&path).await, chosen);

        save(&path, &LauncherSettings::default()).await.unwrap();
        let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(written.get("parallelDownloads"), None);
        let read: LauncherSettings = load(&path).await;
        assert_eq!(read.parallel_downloads.count(), 16);

        for (stored, count) in [("0", 1), ("999", 64), ("-5", 1), ("\"many\"", 16)] {
            std::fs::write(&path, format!(r#"{{"parallelDownloads":{stored}}}"#)).unwrap();
            let read: LauncherSettings = load(&path).await;
            assert_eq!(read.parallel_downloads.count(), count, "stored {stored}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn preferences_are_stored_unless_the_default_and_unknown_ones_read_as_the_default() {
        let dir = scratch_dir("settings-preferences");
        let path = dir.join("settings.json");
        let chosen = LauncherSettings {
            start_page: StartPage::Library,
            servers_shown: false,
            schematics_shown: false,
            createrington_packs_shown: false,
            curseforge_shown: false,
            default_site: ContentSite::Modrinth,
            update_releases: ReleaseLevel::Beta,
            content_updates_on_start: true,
            launcher_updates: LauncherUpdates::Automatic,
            release_notes_shown: false,
            update_notifications: false,
            desktop_notifications: false,
            system_window_frame: true,
            interface_scale: InterfaceScale::nearest(120.0),
            reduce_motion: ReduceMotion::On,
            theme: Theme::Light,
            ..LauncherSettings::default()
        };
        save(&path, &chosen).await.unwrap();

        let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "format": 1,
                "startPage": "library",
                "serversShown": false,
                "schematicsShown": false,
                "createringtonPacksShown": false,
                "curseforgeShown": false,
                "defaultSite": "modrinth",
                "updateReleases": "beta",
                "contentUpdatesOnStart": true,
                "launcherUpdates": "automatic",
                "releaseNotesShown": false,
                "updateNotifications": false,
                "desktopNotifications": false,
                "systemWindowFrame": true,
                "interfaceScale": 120,
                "reduceMotion": "on",
                "theme": "light"
            })
        );
        assert_eq!(load::<LauncherSettings>(&path).await, chosen);

        std::fs::write(
            &path,
            br#"{"memoryMb":4096,"startPage":"servers","interfaceScale":137,"reduceMotion":2,"theme":"sepia","defaultSite":"createrington","updateReleases":"nightly","launcherUpdates":"silent"}"#,
        )
        .unwrap();
        let read: LauncherSettings = load(&path).await;
        assert_eq!(read.memory_mb, Some(4096));
        assert_eq!(read.start_page, StartPage::LastOpened);
        assert_eq!(read.interface_scale.percent(), 140);
        assert_eq!(read.reduce_motion, ReduceMotion::System);
        assert_eq!(read.theme, Theme::Dark);
        assert_eq!(read.default_site, ContentSite::Curseforge);
        assert_eq!(read.update_releases, ReleaseLevel::Alpha);
        assert_eq!(read.launcher_updates, LauncherUpdates::Ask);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn unreadable_settings_fall_back_to_the_defaults() {
        let dir = scratch_dir("settings-broken");
        let path = dir.join("settings.json");

        std::fs::write(&path, b"{\"memoryMb\":").unwrap();
        assert_eq!(
            load::<LauncherSettings>(&path).await,
            LauncherSettings::default()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_change_starts_from_the_defaults_without_a_valid_file_and_refuses_one_it_cannot_read()
    {
        let dir = scratch_dir("settings-to-change");
        let path = dir.join("settings.json");
        let read: LauncherSettings = load_to_change(&path).await.unwrap();
        assert_eq!(read, LauncherSettings::default());

        std::fs::write(&path, b"{\"memoryMb\":").unwrap();
        let read: LauncherSettings = load_to_change(&path).await.unwrap();
        assert_eq!(read, LauncherSettings::default());

        std::fs::write(&path, br#"{"memoryMb":4096}"#).unwrap();
        let read: LauncherSettings = load_to_change(&path).await.unwrap();
        assert_eq!(read.memory_mb, Some(4096));

        let unreadable = dir.join("unreadable.json");
        std::fs::create_dir_all(&unreadable).unwrap();
        let refused = load_to_change::<LauncherSettings>(&unreadable).await;
        assert!(refused.is_err());
        assert!(load_readable::<LauncherSettings>(&unreadable)
            .await
            .is_none());
        assert_eq!(
            load::<LauncherSettings>(&unreadable).await,
            LauncherSettings::default()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn settings_of_a_newer_launcher_are_kept_when_the_file_is_written_again() {
        let dir = scratch_dir("settings-newer");
        let path = dir.join("settings.json");
        std::fs::write(
            &path,
            br#"{"format":2,"memoryMb":4096,"gameWindow":{"width":1280},"closeWhilePlaying":true}"#,
        )
        .unwrap();

        let mut newer: LauncherSettings = load(&path).await;
        assert_eq!(newer.memory_mb, Some(4096));
        newer.memory_mb = Some(6144);
        save(&path, &newer).await.unwrap();

        let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "format": 2,
                "memoryMb": 6144,
                "gameWindow": { "width": 1280 },
                "closeWhilePlaying": true
            })
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn settings_with_a_lower_number_are_written_with_the_number_of_this_launcher() {
        let dir = scratch_dir("settings-lower");
        let launcher = dir.join("settings.json");
        let instance = dir.join("launcher.json");
        std::fs::write(&launcher, br#"{"format":0,"memoryMb":4096}"#).unwrap();
        std::fs::write(&instance, br#"{"format":0,"customMemoryMb":6144}"#).unwrap();

        let read: LauncherSettings = load(&launcher).await;
        save(&launcher, &read).await.unwrap();
        let read: InstanceSettings = load(&instance).await;
        save(&instance, &read).await.unwrap();

        assert_eq!(
            std::fs::read_to_string(&launcher).unwrap(),
            "{\n  \"format\": 1,\n  \"memoryMb\": 4096\n}"
        );
        assert_eq!(
            std::fs::read_to_string(&instance).unwrap(),
            "{\n  \"format\": 1,\n  \"customMemoryMb\": 6144\n}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn file_that_could_not_replace_the_settings_is_not_left_behind() {
        let dir = scratch_dir("settings-blocked");
        let path = dir.join("settings.json");
        std::fs::create_dir_all(&path).unwrap();

        let saved = save(&path, &LauncherSettings::default()).await;

        assert!(saved.is_err());
        assert!(!part_of(&path).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn memory_stored_by_an_older_launcher_is_read_and_never_written_again() {
        let dir = scratch_dir("settings-older");
        let path = dir.join("launcher.json");
        std::fs::write(&path, br#"{"memoryMb":6144}"#).unwrap();

        let older: InstanceSettings = load(&path).await;
        assert_eq!(older.format, 1);
        assert_eq!(older.memory_before_launcher_settings, Some(6144));
        assert_eq!(older.custom_memory_mb, None);

        save(&path, &older).await.unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "{\n  \"format\": 1\n}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn jvm_settings_are_stored_unless_the_default_and_unknown_ones_read_as_the_default() {
        let dir = scratch_dir("settings-jvm");
        let path = dir.join("launcher.json");
        let chosen = InstanceSettings {
            java_path: Some(PathBuf::from("C:\\Java\\bin\\javaw.exe")),
            extra_jvm_flags: "-XX:+UseStringDeduplication".into(),
            extra_jvm_flags_on: Some(false),
            environment: "MESA_GL_VERSION_OVERRIDE=4.5".into(),
            environment_on: Some(false),
            ..InstanceSettings::default()
        };
        save(&path, &chosen).await.unwrap();
        let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "format": 1,
                "javaPath": "C:\\Java\\bin\\javaw.exe",
                "extraJvmFlags": "-XX:+UseStringDeduplication",
                "extraJvmFlagsOn": false,
                "environment": "MESA_GL_VERSION_OVERRIDE=4.5",
                "environmentOn": false
            })
        );
        assert_eq!(load::<InstanceSettings>(&path).await, chosen);

        save(&path, &InstanceSettings::default()).await.unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "{\n  \"format\": 1\n}"
        );

        std::fs::write(
            &path,
            br#"{"garbageCollector":"zgc","customMemoryMb":6144}"#,
        )
        .unwrap();
        let read: InstanceSettings = load(&path).await;
        assert_eq!(read.unknown["garbageCollector"], "zgc");
        assert_eq!(read.extra_jvm_flags_on, None);
        assert!(!read.flags_own());
        assert!(!read.environment_own());
        assert_eq!(read.custom_memory_mb, Some(6144));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn own_flags_follow_the_text_unless_the_file_says_and_a_choice_the_text_says_is_not_written() {
        let typed = |text: &str, on: Option<bool>| InstanceSettings {
            extra_jvm_flags: text.to_owned(),
            extra_jvm_flags_on: on,
            environment: text.to_owned(),
            environment_on: on,
            ..InstanceSettings::default()
        };
        assert!(!typed("", None).flags_own());
        assert!(typed("-XX:+UseZGC", None).flags_own());
        assert!(typed("", Some(true)).flags_own());
        assert!(!typed("-XX:+UseZGC", Some(false)).flags_own());
        assert!(typed("A=1", None).environment_own());
        assert!(!typed("A=1", Some(false)).environment_own());

        let mut said = typed("-XX:+UseZGC", Some(true));
        said.tidy();
        assert_eq!(said, typed("-XX:+UseZGC", None));
        let mut none = typed("", Some(true));
        none.tidy();
        assert_eq!(none, typed("", Some(true)));
        let mut off = typed("-XX:+UseZGC", Some(false));
        off.tidy();
        assert_eq!(off, typed("-XX:+UseZGC", Some(false)));
        let mut empty = typed("", Some(false));
        empty.tidy();
        assert_eq!(empty, typed("", None));
    }

    #[tokio::test]
    async fn launcher_jvm_settings_are_stored_unless_the_default() {
        let dir = scratch_dir("settings-launcher-jvm");
        let path = dir.join("settings.json");
        let chosen = LauncherSettings {
            java_path: Some(PathBuf::from("C:\\Java\\bin\\javaw.exe")),
            extra_jvm_flags: "-XX:+UseZGC".into(),
            environment: "A=1".into(),
            environment_on: true,
            ..LauncherSettings::default()
        };
        save(&path, &chosen).await.unwrap();
        let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "format": 1,
                "javaPath": "C:\\Java\\bin\\javaw.exe",
                "extraJvmFlags": "-XX:+UseZGC",
                "environment": "A=1",
                "environmentOn": true
            })
        );
        assert_eq!(load::<LauncherSettings>(&path).await, chosen);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn game_window_settings_are_stored_unless_the_default_and_a_size_out_of_range_is_dropped()
    {
        let dir = scratch_dir("settings-game-window");
        let launcher = dir.join("settings.json");
        let instance = dir.join("launcher.json");
        let size = WindowSize {
            width: 1280,
            height: 720,
        };
        let chosen = LauncherSettings {
            window_size: Some(size),
            window_size_on: true,
            fullscreen: true,
            while_playing: WhilePlaying::Closed,
            back_after_game: false,
            ..LauncherSettings::default()
        };
        save(&launcher, &chosen).await.unwrap();
        let written: Value = serde_json::from_slice(&std::fs::read(&launcher).unwrap()).unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "format": 1,
                "windowSize": { "width": 1280, "height": 720 },
                "windowSizeOn": true,
                "fullscreen": true,
                "whilePlaying": "closed",
                "backAfterGame": false
            })
        );
        assert_eq!(load::<LauncherSettings>(&launcher).await, chosen);

        let own = InstanceSettings {
            window_size: Some(size),
            fullscreen: Some(false),
            ..InstanceSettings::default()
        };
        save(&instance, &own).await.unwrap();
        let written: Value = serde_json::from_slice(&std::fs::read(&instance).unwrap()).unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "format": 1,
                "windowSize": { "width": 1280, "height": 720 },
                "fullscreen": false
            })
        );
        assert_eq!(load::<InstanceSettings>(&instance).await, own);

        std::fs::write(
            &launcher,
            br#"{"windowSize":{"width":40,"height":720},"windowSizeOn":true,"whilePlaying":"gone"}"#,
        )
        .unwrap();
        let read: LauncherSettings = load(&launcher).await;
        assert_eq!(read.window_size, None);
        assert!(read.window_size_on);
        assert_eq!(read.while_playing, WhilePlaying::Minimised);
        assert!(read.back_after_game);
        std::fs::write(&instance, br#"{"windowSize":"big","fullscreen":true}"#).unwrap();
        let read: InstanceSettings = load(&instance).await;
        assert_eq!(read.window_size, None);
        assert_eq!(read.fullscreen, Some(true));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn backup_settings_are_stored_unless_the_default_and_a_count_is_read_within_the_range() {
        let dir = scratch_dir("settings-backups");
        let launcher = dir.join("settings.json");
        let instance = dir.join("launcher.json");
        let chosen = LauncherSettings {
            backups_on_exit: true,
            backups_kept: BackupsKept::nearest(3),
            ..LauncherSettings::default()
        };
        save(&launcher, &chosen).await.unwrap();
        let written: Value = serde_json::from_slice(&std::fs::read(&launcher).unwrap()).unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "format": 1,
                "backupsOnExit": true,
                "backupsKept": 3
            })
        );
        assert_eq!(load::<LauncherSettings>(&launcher).await, chosen);

        let own = InstanceSettings {
            backups_on_exit: Some(false),
            backups_kept: Some(BackupsKept::nearest(8)),
            ..InstanceSettings::default()
        };
        save(&instance, &own).await.unwrap();
        let written: Value = serde_json::from_slice(&std::fs::read(&instance).unwrap()).unwrap();
        assert_eq!(
            written,
            serde_json::json!({
                "format": 1,
                "backupsOnExit": false,
                "backupsKept": 8
            })
        );
        assert_eq!(load::<InstanceSettings>(&instance).await, own);

        std::fs::write(&launcher, br#"{"backupsOnExit":true,"backupsKept":999}"#).unwrap();
        let read: LauncherSettings = load(&launcher).await;
        assert!(read.backups_on_exit);
        assert_eq!(read.backups_kept.count(), 20);
        std::fs::write(&launcher, br#"{"backupsKept":"many"}"#).unwrap();
        let read: LauncherSettings = load(&launcher).await;
        assert_eq!(read.backups_kept.count(), 5);
        std::fs::write(&instance, br#"{"backupsKept":"many","backupsOnExit":true}"#).unwrap();
        let read: InstanceSettings = load(&instance).await;
        assert_eq!(read.backups_kept, None);
        assert_eq!(read.backups_on_exit, Some(true));
        std::fs::write(&instance, br#"{"backupsKept":0}"#).unwrap();
        let read: InstanceSettings = load(&instance).await;
        assert_eq!(read.backups_kept, Some(BackupsKept::nearest(1)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn removing_a_file_that_is_not_there_is_fine() {
        let dir = scratch_dir("settings-remove");
        let path = dir.join("launcher.json");

        remove(&path).await.unwrap();
        std::fs::write(&path, b"{}").unwrap();
        remove(&path).await.unwrap();

        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
