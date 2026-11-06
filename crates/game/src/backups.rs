use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::settings::{InstanceSettings, LauncherSettings};

/// How many automatic backups of one world stay, within the range a player can choose. A count outside the range is moved to its nearest end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct BackupsKept(u32);

impl BackupsKept {
    /// The count a launcher starts with.
    pub const DEFAULT: u32 = 5;
    /// The fewest automatic backups of a world a player can keep.
    pub const LEAST: u32 = 1;
    /// The most automatic backups of a world a player can keep.
    pub const MOST: u32 = 20;

    /// The count within the range nearest to `wanted`.
    pub fn nearest(wanted: u64) -> Self {
        Self(wanted.clamp(Self::LEAST.into(), Self::MOST.into()) as u32)
    }

    pub fn count(self) -> u32 {
        self.0
    }

    pub(crate) fn is_default(&self) -> bool {
        self.0 == Self::DEFAULT
    }
}

impl Default for BackupsKept {
    fn default() -> Self {
        Self(Self::DEFAULT)
    }
}

impl<'de> Deserialize<'de> for BackupsKept {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let stored = Value::deserialize(deserializer)?;
        Ok(stored.as_u64().map_or_else(Self::default, Self::nearest))
    }
}

/// A stored count of an instance's own, or none when the stored value is not a number: the launcher's applies then.
pub(crate) fn readable_kept<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<BackupsKept>, D::Error> {
    let stored = Value::deserialize(deserializer)?;
    Ok(stored.as_u64().map(BackupsKept::nearest))
}

/// The Keep the last setting as the window shows it: the count and the range it can be moved in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct BackupsKeptSetting {
    pub count: u32,
    pub min: u32,
    pub max: u32,
}

impl From<BackupsKept> for BackupsKeptSetting {
    fn from(kept: BackupsKept) -> Self {
        Self {
            count: kept.count(),
            min: BackupsKept::LEAST,
            max: BackupsKept::MOST,
        }
    }
}

/// The automatic backups of an instance as a run of its game takes them: the instance's own choices over the launcher's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AutoBackups {
    /// Whether the worlds played are backed up once the game has ended.
    pub on: bool,
    /// How many automatic backups of one world stay.
    pub kept: u32,
}

impl AutoBackups {
    pub(crate) fn of(launcher: &LauncherSettings, own: &InstanceSettings) -> Self {
        Self {
            on: own.backups_on_exit.unwrap_or(launcher.backups_on_exit),
            kept: own.backups_kept.unwrap_or(launcher.backups_kept).count(),
        }
    }
}

/// The automatic backups of an instance as its Options page shows them: the launcher's choices and the instance's own, `None` where it takes the launcher's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct AutoBackupSettings {
    pub launcher_on: bool,
    pub launcher_kept: BackupsKeptSetting,
    pub on: Option<bool>,
    pub kept: Option<u32>,
}

impl AutoBackupSettings {
    pub(crate) fn of(launcher: &LauncherSettings, own: &InstanceSettings) -> Self {
        Self {
            launcher_on: launcher.backups_on_exit,
            launcher_kept: launcher.backups_kept.into(),
            on: own.backups_on_exit,
            kept: own.backups_kept.map(BackupsKept::count),
        }
    }
}

/// Where an instance takes a switch from: the launcher, or a choice of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum SwitchChoice {
    Launcher,
    Custom { on: bool },
}

impl SwitchChoice {
    pub(crate) fn own(self) -> Option<bool> {
        match self {
            Self::Launcher => None,
            Self::Custom { on } => Some(on),
        }
    }
}

/// Where an instance takes the count of automatic backups it keeps from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum BackupsKeptChoice {
    Launcher,
    Custom { count: u32 },
}

impl BackupsKeptChoice {
    pub(crate) fn own(self) -> Option<BackupsKept> {
        match self {
            Self::Launcher => None,
            Self::Custom { count } => Some(BackupsKept::nearest(count.into())),
        }
    }
}

/// The automatic backups made once the game had ended, for the window to tell the player about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct BackupsMade {
    /// How many worlds were backed up.
    pub worlds: u32,
    /// How many were not. Zero with a `problem` when none could be tried.
    pub failed: u32,
    /// Why a world was not backed up, what the player reads. `None` when every world played was.
    pub problem: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_count_is_moved_into_the_range() {
        assert_eq!(BackupsKept::nearest(0).count(), 1);
        assert_eq!(BackupsKept::nearest(7).count(), 7);
        assert_eq!(BackupsKept::nearest(999).count(), 20);
        assert!(BackupsKept::nearest(5).is_default());
        assert_eq!(BackupsKeptChoice::Launcher.own(), None);
        assert_eq!(
            BackupsKeptChoice::Custom { count: 50 }.own(),
            Some(BackupsKept::nearest(20))
        );
        assert_eq!(SwitchChoice::Launcher.own(), None);
        assert_eq!(SwitchChoice::Custom { on: true }.own(), Some(true));
    }

    #[test]
    fn the_instances_own_choices_come_before_the_launchers() {
        let launcher = LauncherSettings {
            backups_on_exit: true,
            backups_kept: BackupsKept::nearest(3),
            ..LauncherSettings::default()
        };
        let none = InstanceSettings::default();
        assert_eq!(
            AutoBackups::of(&launcher, &none),
            AutoBackups { on: true, kept: 3 }
        );
        let own = InstanceSettings {
            backups_on_exit: Some(false),
            backups_kept: Some(BackupsKept::nearest(8)),
            ..InstanceSettings::default()
        };
        assert_eq!(
            AutoBackups::of(&launcher, &own),
            AutoBackups { on: false, kept: 8 }
        );
        assert_eq!(
            AutoBackups::of(&LauncherSettings::default(), &none),
            AutoBackups { on: false, kept: 5 }
        );

        let shown = AutoBackupSettings::of(&launcher, &own);
        assert!(shown.launcher_on);
        assert_eq!(shown.launcher_kept.count, 3);
        assert_eq!(shown.launcher_kept.max, 20);
        assert_eq!(shown.on, Some(false));
        assert_eq!(shown.kept, Some(8));
    }
}
