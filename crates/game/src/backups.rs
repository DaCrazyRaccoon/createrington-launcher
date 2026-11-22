use launcher_install::Instance;
use launcher_saves::{Saves, WorldsBefore};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    overridable::in_effect,
    stored::{InstanceSettings, LauncherSettings},
};

/// How many automatic backups of one world stay, within the range a player can choose. A count outside the range is moved to its nearest end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct BackupsKept(u32);

impl BackupsKept {
    /// The count a launcher starts with.
    pub(crate) const DEFAULT: u32 = 5;
    /// The fewest automatic backups of a world a player can keep.
    pub(crate) const LEAST: u32 = 1;
    /// The most automatic backups of a world a player can keep.
    pub(crate) const MOST: u32 = 20;

    /// The count within the range nearest to `wanted`.
    pub(crate) fn nearest(wanted: u64) -> Self {
        Self(wanted.clamp(Self::LEAST.into(), Self::MOST.into()) as u32)
    }

    pub(crate) fn count(self) -> u32 {
        self.0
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
            on: in_effect(own.backups_on_exit, launcher.preferences.backups_on_exit),
            kept: in_effect(own.backups_kept, launcher.backups_kept).count(),
        }
    }
}

impl AutoBackups {
    /// Backs up the worlds of `instance` the game saved since `before` when the backups are on, and says what came of it for the exit of the run: `None` when they are off or no world was played. After a run that `ended_badly` every older backup stays, since its last save may be damaged. `starting` is told how many worlds there are, before the first is zipped.
    pub async fn take(
        self,
        saves: &Saves,
        instance: &Instance,
        before: WorldsBefore,
        ended_badly: bool,
        starting: impl FnOnce(u32) + Send + 'static,
    ) -> Option<BackupsMade> {
        if !self.on {
            return None;
        }
        let kept = (!ended_badly).then_some(self.kept);
        let starting = move |worlds: usize| starting(counted(worlds));
        match saves.back_up_played(instance, before, kept, starting).await {
            Ok(made) if made.backups.is_empty() && made.problem.is_none() => None,
            Ok(made) => Some(BackupsMade {
                worlds: counted(made.backups.len()),
                failed: counted(made.failed.len()),
                problem: made.problem.map(|error| error.to_string()),
            }),
            Err(error) => Some(BackupsMade {
                worlds: 0,
                failed: 0,
                problem: Some(error.to_string()),
            }),
        }
    }
}

fn counted(worlds: usize) -> u32 {
    u32::try_from(worlds).unwrap_or(u32::MAX)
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
            launcher_on: launcher.preferences.backups_on_exit,
            launcher_kept: launcher.backups_kept.into(),
            on: own.backups_on_exit,
            kept: own.backups_kept.map(BackupsKept::count),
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
    use std::{
        fs,
        path::{Path, PathBuf},
        sync::mpsc,
        time::{Duration, UNIX_EPOCH},
    };

    use launcher_testing::{remove, Scratch};

    use super::*;
    use crate::{preferences::Preferences, testing::instance_in};

    const ON: AutoBackups = AutoBackups { on: true, kept: 1 };

    fn world_in(instance: &Instance, folder: &str) -> PathBuf {
        let path = Saves::folder(instance).join(folder);
        fs::create_dir_all(&path).unwrap();
        let level = path.join("level.dat");
        fs::write(&level, b"level").unwrap();
        save_at(&level, 1_000);
        level
    }

    fn save_at(level: &Path, seconds: u64) {
        fs::File::options()
            .write(true)
            .open(level)
            .unwrap()
            .set_modified(UNIX_EPOCH + Duration::from_secs(seconds))
            .unwrap();
    }

    fn never(_: u32) {
        panic!("no world is backed up");
    }

    #[tokio::test]
    async fn the_worlds_played_are_backed_up_and_the_exit_says_how_many() {
        let dir = Scratch::new("after-game-backups");
        let instance = instance_in(dir.path()).await;
        let level = world_in(&instance, "New World");
        world_in(&instance, "Other");
        let saves = Saves::new(remove);
        let before = saves.worlds_before(&instance).await;

        let unplayed = ON.take(&saves, &instance, before.clone(), false, never);
        assert_eq!(unplayed.await, None);

        save_at(&level, 2_000);
        let off = AutoBackups { on: false, kept: 1 };
        let made = off.take(&saves, &instance, before.clone(), false, never);
        assert_eq!(made.await, None);
        assert!(saves.backups(&instance).await.unwrap().is_empty());

        let (sender, told) = mpsc::channel();
        let starting = move |worlds| sender.send(worlds).unwrap();
        let made = ON.take(&saves, &instance, before, false, starting).await;
        assert_eq!(
            made,
            Some(BackupsMade {
                worlds: 1,
                failed: 0,
                problem: None,
            })
        );
        assert_eq!(told.recv().unwrap(), 1);
        assert_eq!(saves.backups(&instance).await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_run_that_ended_badly_keeps_every_older_backup() {
        let dir = Scratch::new("after-game-kept");
        let instance = instance_in(dir.path()).await;
        let level = world_in(&instance, "New World");
        let saves = Saves::new(remove);
        let before = saves.worlds_before(&instance).await;

        let rounds = [(1, false, 1), (2, false, 1), (3, true, 2), (4, false, 1)];
        for (round, ended_badly, stay) in rounds {
            save_at(&level, 1_000 + round);
            let made = ON.take(&saves, &instance, before.clone(), ended_badly, |_| {});
            assert_eq!(made.await.map(|made| made.worlds), Some(1), "round {round}");
            let backups = saves.backups(&instance).await.unwrap();
            assert_eq!(backups.len(), stay, "round {round}");
        }
    }

    #[tokio::test]
    async fn backups_that_cannot_be_made_are_a_problem_on_the_exit() {
        let dir = Scratch::new("after-game-problem");
        let instance = instance_in(dir.path()).await;
        let level = world_in(&instance, "New World");
        let saves = Saves::new(remove);
        let before = saves.worlds_before(&instance).await;
        save_at(&level, 2_000);
        fs::write(Saves::backups_folder(&instance), b"in the way").unwrap();

        let made = ON.take(&saves, &instance, before, false, |_| {}).await;
        assert_eq!(
            made,
            Some(BackupsMade {
                worlds: 0,
                failed: 0,
                problem: Some(
                    "The backup could not be made. Check that the disk is not full.".to_owned()
                ),
            })
        );
    }

    #[test]
    fn a_count_is_moved_into_the_range() {
        assert_eq!(BackupsKept::nearest(0).count(), 1);
        assert_eq!(BackupsKept::nearest(7).count(), 7);
        assert_eq!(BackupsKept::nearest(999).count(), 20);
        assert_eq!(BackupsKept::nearest(5), BackupsKept::default());
    }

    #[test]
    fn the_instances_own_choices_come_before_the_launchers() {
        let launcher = LauncherSettings {
            backups_kept: BackupsKept::nearest(3),
            preferences: Preferences {
                backups_on_exit: true,
                ..Preferences::default()
            },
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
