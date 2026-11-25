use std::{
    convert::identity,
    io,
    path::{Path, PathBuf},
};

use launcher_core::{
    files::{blocking, missing_is_fine, write_whole},
    state::{self, Unread, Versioned},
};
use launcher_install::{InstanceId, ParallelDownloads};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use tokio::fs;

use crate::{
    backups::{readable_kept, BackupsKept},
    game_window::{readable_size, WindowSize},
    notices::Notifications,
    preferences::{readable, InterfaceScale, Preferences},
    texts::{Texts, STORED_TEXTS},
};

const FORMAT: u32 = 1;

pub(crate) trait Stored: Versioned + Default + Clone + PartialEq + Send + 'static {
    /// Whether the file stays when every setting in it is at its default. An instance's does not.
    const KEPT_AT_DEFAULTS: bool;
}

/// Who a write to a settings file is for, which decides what a file that holds nothing valid does to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Write {
    /// The player asked for the change: such a file is set aside and the change starts from the defaults.
    Asked,
    /// The launcher writes by itself: such a file stays where it is and the write is refused.
    Unasked,
}

/// Whether a setting holds what it holds while nobody has chosen: such a setting is left out of the file.
pub(crate) fn is_default<T: Default + PartialEq>(setting: &T) -> bool {
    *setting == T::default()
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct LauncherSettings {
    #[serde(default = "launcher_core::format::first", skip_serializing)]
    pub format: u32,
    #[serde(skip_serializing_if = "is_default")]
    pub memory_mb: Option<u64>,
    /// A Java the player picked for every instance without one of its own, instead of the launcher's.
    #[serde(skip_serializing_if = "is_default")]
    pub java_path: Option<PathBuf>,
    /// The typed settings for every instance that does not use its own. A switch is off until the player turns it on.
    #[serde(flatten)]
    pub texts: Texts<bool>,
    /// The size the game window opens with for every instance without a size of its own, as typed.
    #[serde(skip_serializing_if = "is_default", deserialize_with = "readable_size")]
    pub window_size: Option<WindowSize>,
    /// Whether the size is asked of the game. Off until the player turns it on: the game decides.
    #[serde(skip_serializing_if = "is_default")]
    pub window_size_on: bool,
    /// How many automatic backups of one world stay, for every instance without a count of its own.
    #[serde(skip_serializing_if = "is_default", deserialize_with = "readable")]
    pub backups_kept: BackupsKept,
    #[serde(
        skip_serializing_if = "is_default",
        deserialize_with = "readable_count"
    )]
    pub parallel_downloads: ParallelDownloads,
    #[serde(skip_serializing_if = "is_default", deserialize_with = "readable")]
    pub last_view: LastView,
    #[serde(skip_serializing_if = "is_default")]
    pub interface_scale: InterfaceScale,
    #[serde(flatten, serialize_with = "Preferences::write_chosen")]
    pub preferences: Preferences,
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

impl Default for LauncherSettings {
    fn default() -> Self {
        Self {
            format: FORMAT,
            memory_mb: None,
            java_path: None,
            texts: Texts::default(),
            window_size: None,
            window_size_on: false,
            backups_kept: BackupsKept::default(),
            parallel_downloads: ParallelDownloads::default(),
            last_view: LastView::default(),
            interface_scale: InterfaceScale::default(),
            preferences: Preferences::default(),
            unknown: Map::new(),
        }
    }
}

impl LauncherSettings {
    pub(crate) fn notifications(&self) -> Notifications {
        let chosen = &self.preferences;
        Notifications {
            finished: chosen.finished_notifications,
            updates: chosen.update_notifications,
            crashes: chosen.crash_notifications,
            failures: chosen.failure_notifications,
            desktop: chosen.desktop_notifications,
        }
    }
}

impl Versioned for LauncherSettings {
    const FORMAT: u32 = FORMAT;

    fn written_in(&self) -> u32 {
        self.format
    }
}

impl Stored for LauncherSettings {
    const KEPT_AT_DEFAULTS: bool = true;
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct InstanceSettings {
    #[serde(default = "launcher_core::format::first", skip_serializing)]
    pub format: u32,
    #[serde(skip_serializing_if = "is_default")]
    pub custom_memory_mb: Option<u64>,
    #[serde(skip_serializing_if = "is_default")]
    pub content_management: bool,
    #[serde(skip_serializing_if = "is_default")]
    pub last_played_at: Option<u64>,
    #[serde(skip_serializing_if = "is_default")]
    pub played_seconds: u64,
    /// A Java the player picked for this instance instead of the launcher's.
    #[serde(skip_serializing_if = "is_default")]
    pub java_path: Option<PathBuf>,
    /// The instance's own typed settings. A switch says whether the game gets the instance's own text, which may be none, instead of the launcher's.
    #[serde(flatten)]
    pub texts: Texts<Option<bool>>,
    /// The size this instance's game window opens with instead of the launcher's.
    #[serde(skip_serializing_if = "is_default", deserialize_with = "readable_size")]
    pub window_size: Option<WindowSize>,
    /// Whether this instance's game starts in fullscreen, instead of the launcher's choice.
    #[serde(skip_serializing_if = "is_default")]
    pub fullscreen: Option<bool>,
    /// Whether the worlds played in this instance are backed up once its game has ended, instead of the launcher's choice.
    #[serde(skip_serializing_if = "is_default")]
    pub backups_on_exit: Option<bool>,
    /// How many automatic backups of one world of this instance stay, instead of the launcher's count.
    #[serde(skip_serializing_if = "is_default", deserialize_with = "readable_kept")]
    pub backups_kept: Option<BackupsKept>,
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
            texts: Texts::default(),
            window_size: None,
            fullscreen: None,
            backups_on_exit: None,
            backups_kept: None,
            unknown: Map::new(),
        }
    }
}

impl Versioned for InstanceSettings {
    const FORMAT: u32 = FORMAT;

    fn written_in(&self) -> u32 {
        self.format
    }
}

impl Stored for InstanceSettings {
    const KEPT_AT_DEFAULTS: bool = false;
}

/// The launcher's settings file as a bug report shows it: what the player typed in free form (Java flags, environment, hook commands) only says whether it is set, since it may hold secrets. `None` when the text is not a settings object.
pub(crate) fn redacted(text: &str) -> Option<String> {
    let mut stored: Value = serde_json::from_str(text).ok()?;
    let fields = stored.as_object_mut()?;
    for key in STORED_TEXTS {
        if let Some(field) = fields.get_mut(key) {
            let set = field.as_str().is_some_and(|typed| !typed.trim().is_empty());
            *field = Value::from(if set { "set" } else { "empty" });
        }
    }
    serde_json::to_string_pretty(&stored).ok()
}

// The settings in this file, or the defaults when there is none. A file that is there but cannot be read or is not valid counts as the defaults, for a reader that only shows them.
pub(crate) async fn load<T: Stored>(path: &Path) -> T {
    read(path).await.unwrap_or_default()
}

/// The settings a write starts from, by who it is for.
pub(crate) async fn load_for<T: Stored>(write: Write, path: &Path) -> io::Result<T> {
    match write {
        Write::Asked => load_to_change(path).await,
        Write::Unasked => load_untouched(path).await,
    }
}

/// The settings a change the player asked for starts from: the stored ones, the defaults when there is no file or it holds nothing valid, and the error when the file is there but could not be read, so the change never replaces settings it did not see. A file that holds nothing valid is set aside first, so the change does not replace what the player wrote in it.
pub(crate) async fn load_to_change<T: Stored>(path: &Path) -> io::Result<T> {
    let file = path.to_owned();
    blocking(identity, move || state::read_to_change(&file)).await
}

/// The settings a write the player did not ask for starts from: the stored ones, the defaults when there is no file, and the error when the file is there but could not be read or holds nothing valid. Such a file stays where it is.
pub(crate) async fn load_untouched<T: Stored>(path: &Path) -> io::Result<T> {
    read(path).await.map_err(|unread| unread.into_io(path))
}

/// The settings at the launcher's start, the defaults when there are none, and where the file was set aside when it held nothing valid.
pub(crate) async fn load_at_start<T: Stored>(path: &Path) -> (T, Option<PathBuf>) {
    match read(path).await {
        Ok(settings) => (settings, None),
        Err(unread) if unread.is_invalid() => match set_aside(path).await {
            Ok(kept) => (T::default(), Some(kept)),
            Err(error) => {
                log::warn!("could not set {} aside: {error}", path.display());
                (T::default(), None)
            }
        },
        Err(_) => (T::default(), None),
    }
}

async fn set_aside(path: &Path) -> io::Result<PathBuf> {
    let file = path.to_owned();
    blocking(identity, move || state::set_aside(&file)).await
}

async fn read<T: Stored>(path: &Path) -> Result<T, Unread> {
    let file = path.to_owned();
    let read = blocking(Unread::Io, move || state::read::<T>(&file)).await;
    match read {
        Ok(settings) => Ok(settings.unwrap_or_default()),
        Err(unread) => {
            log::warn!("{} gave no settings: {unread}", path.display());
            Err(unread)
        }
    }
}

pub(crate) async fn save<T: Versioned>(path: &Path, settings: &T) -> io::Result<()> {
    let bytes = state::to_pretty(settings)?;
    let file = path.to_owned();
    blocking(identity, move || write_whole(&file, &bytes)).await
}

pub(crate) async fn remove(path: &Path) -> io::Result<()> {
    missing_is_fine(fs::remove_file(path).await)
}

/// Stores the settings as this file, which goes when it would hold only defaults and is not kept at them.
pub(crate) async fn store<T: Stored>(path: &Path, settings: &T) -> io::Result<()> {
    match T::KEPT_AT_DEFAULTS || *settings != T::default() {
        true => save(path, settings).await,
        false => remove(path).await,
    }
}

#[cfg(test)]
mod tests;
