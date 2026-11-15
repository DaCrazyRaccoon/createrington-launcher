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
    /// Whether the launcher's own debug lines are written to its log.
    #[serde(skip_serializing_if = "is_off")]
    pub verbose_logging: bool,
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
            verbose_logging: false,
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

    pub(crate) fn is_hook_on(&self, hook: Hook) -> bool {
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
    pub(crate) fn uses_own_flags(&self) -> bool {
        self.extra_jvm_flags_on
            .unwrap_or(!self.extra_jvm_flags.is_empty())
    }

    /// Whether the game gets the instance's own environment variables instead of the launcher's.
    pub(crate) fn uses_own_environment(&self) -> bool {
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
    pub(crate) fn uses_own_hook(&self, hook: Hook) -> bool {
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

const TYPED_BY_THE_PLAYER: [&str; 5] = [
    "extraJvmFlags",
    "environment",
    "preLaunch",
    "wrapper",
    "postExit",
];

/// The launcher's settings file as a bug report shows it: what the player typed in free form (Java flags, environment, hook commands) only says whether it is set, since it may hold secrets. `None` when the text is not a settings object.
pub(crate) fn redacted(text: &str) -> Option<String> {
    let mut stored: Value = serde_json::from_str(text).ok()?;
    let fields = stored.as_object_mut()?;
    for key in TYPED_BY_THE_PLAYER {
        if let Some(field) = fields.get_mut(key) {
            let set = field.as_str().is_some_and(|typed| !typed.trim().is_empty());
            *field = Value::from(if set { "set" } else { "empty" });
        }
    }
    serde_json::to_string_pretty(&stored).ok()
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

/// The settings a change the player asked for starts from: the stored ones, the defaults when there is no file or it holds nothing valid, and the error when the file is there but could not be read, so the change never replaces settings it did not see. A file that holds nothing valid is set aside first, so the change does not replace what the player wrote in it.
pub(crate) async fn load_to_change<T: Stored>(path: &Path) -> io::Result<T> {
    match read(path).await {
        Ok(settings) => Ok(settings),
        Err(Unreadable::Invalid) => {
            set_aside(path).await?;
            Ok(T::default())
        }
        Err(Unreadable::Io(error)) => Err(error),
    }
}

/// The settings a write the player did not ask for starts from: the stored ones, the defaults when there is no file, and the error when the file is there but could not be read or holds nothing valid. Such a file stays where it is.
pub(crate) async fn load_untouched<T: Stored>(path: &Path) -> io::Result<T> {
    match read(path).await {
        Ok(settings) => Ok(settings),
        Err(Unreadable::Invalid) => Err(io::ErrorKind::InvalidData.into()),
        Err(Unreadable::Io(error)) => Err(error),
    }
}

/// The settings at the launcher's start, the defaults when there are none, and where the file was set aside when it held nothing valid.
pub(crate) async fn load_at_start<T: Stored>(path: &Path) -> (T, Option<PathBuf>) {
    match read(path).await {
        Ok(settings) => (settings, None),
        Err(Unreadable::Invalid) => match set_aside(path).await {
            Ok(kept) => (T::default(), Some(kept)),
            Err(error) => {
                log::warn!("could not set {} aside: {error}", path.display());
                (T::default(), None)
            }
        },
        Err(Unreadable::Io(_)) => (T::default(), None),
    }
}

fn broken_of(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".broken");
    path.with_file_name(name)
}

async fn set_aside(path: &Path) -> io::Result<PathBuf> {
    let kept = broken_of(path);
    fs::rename(path, &kept).await?;
    log::warn!(
        "{} holds no valid settings, it is kept as {} and the defaults apply",
        path.display(),
        kept.display()
    );
    Ok(kept)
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
mod tests;
