mod backups;
mod error;
mod files;
mod level;
mod worlds;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::SystemTime,
};

use launcher_core::files::{blocking_or_none, is_plain_name};
use launcher_install::{Instance, InstanceId};
use serde::{Deserialize, Serialize};

use crate::{
    backups::{backups_in, is_zip, prune, stamp_now, zip_into},
    error::blocking,
    worlds::{list, read_world, saved_at, sizes, world_folders, worlds_before},
};

pub use error::{SavesError, SavesFailure, SavesFailureKind};

const SAVES_DIR: &str = "saves";
const BACKUPS_DIR: &str = "backups";
const ZIP: &str = ".zip";
const AUTO_SUFFIX: &str = ".auto.zip";
const ICON: &str = "icon.png";
const STATS_DIR: &str = "stats";
const MAX_ICON_BYTES: u64 = 4 * 1024 * 1024;
const MAX_STATS_BYTES: u64 = 16 * 1024 * 1024;
const TICKS_PER_SECOND: u64 = 20;

/// The game mode a world was made with, as `level.dat` numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum GameMode {
    Survival,
    Creative,
    Adventure,
    Spectator,
}

impl GameMode {
    fn of(number: i32) -> Option<Self> {
        match number {
            0 => Some(Self::Survival),
            1 => Some(Self::Creative),
            2 => Some(Self::Adventure),
            3 => Some(Self::Spectator),
            _ => None,
        }
    }
}

/// One world of an instance, as the page lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct World {
    /// The folder under `saves`, which tells the worlds of one instance apart and which the game opens it by.
    pub folder: String,
    /// The name the player gave it, the folder's when `level.dat` names none.
    pub name: String,
    /// In milliseconds since 1970, as the game writes it.
    pub last_played_ms: Option<u64>,
    pub mode: Option<GameMode>,
    pub hardcore: bool,
    pub cheats: bool,
    /// The Minecraft version the world was last saved by.
    pub version: Option<String>,
    /// The longest any player of this folder played in it.
    pub played_seconds: Option<u64>,
    /// The seed the world was made with, as text: it does not fit a number of the window.
    pub seed: Option<String>,
    /// When `icon.png` was last written, in seconds since 1970. `None` without an icon.
    pub icon_at: Option<u64>,
    /// Whether the running game has this world open.
    pub in_game: bool,
    /// Whether `level.dat` could not be read, so only the folder is known.
    pub damaged: bool,
}

/// One zip in the instance's backups folder.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Backup {
    /// The file name, which tells the backups of one instance apart.
    pub file: String,
    /// The world folder it was made of. `None` when the zip holds no world.
    pub folder: Option<String>,
    /// The world's name as it was when the backup was made.
    pub name: Option<String>,
    /// When the zip was written, in seconds since 1970.
    pub made_at: u64,
    pub bytes: u64,
    /// Made by the launcher once the game had ended. Only these are removed to keep the last few.
    pub automatic: bool,
}

/// The worlds of an instance as they were when its game started: when each was last saved. Tells after the game which were played.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorldsBefore {
    #[serde(serialize_with = "noted_times")]
    saved: HashMap<String, Option<SystemTime>>,
}

fn noted_times<S: serde::Serializer>(
    saved: &HashMap<String, Option<SystemTime>>,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let can_be_noted = |at: &Option<SystemTime>| at.is_none_or(|at| at >= SystemTime::UNIX_EPOCH);
    serializer.collect_map(saved.iter().filter(|(_, at)| can_be_noted(at)))
}

impl WorldsBefore {
    fn was_played(&self, folder: &str, saved: Option<SystemTime>) -> bool {
        self.saved.get(folder) != Some(&saved)
    }
}

/// What backing up the worlds played came to.
#[derive(Debug, Default)]
pub struct BackedUp {
    pub backups: Vec<Backup>,
    /// The older automatic backups that went, by file name.
    pub removed: Vec<String>,
    /// The worlds that were not backed up, by folder. The others were still tried.
    pub failed: Vec<String>,
    /// Why the first of them was not.
    pub problem: Option<SavesError>,
}

/// How a backup comes back.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum Restore {
    /// Next to the world it was made of, in a folder of its own.
    Copy,
    /// In place of the world, which goes to the recycle bin.
    Replace,
}

/// What restoring a backup came to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Restored {
    /// The folder the world of the backup is in now.
    pub folder: String,
    /// Why the world the backup took the place of is still there and where, in words for the player: the restore itself went through, and the recycle bin did not take the world.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub replaced_stays: Option<String>,
}

/// The worlds and the world backups of every instance, with at most one change at a time per instance.
#[derive(Debug)]
pub struct Saves {
    discard: fn(&Path) -> io::Result<()>,
    ask_free_space: fn(&Path) -> io::Result<u64>,
    changing: Mutex<HashSet<InstanceId>>,
    known_backups: Arc<Mutex<HashMap<PathBuf, KnownBackup>>>,
    known_sizes: Arc<Mutex<HashMap<PathBuf, KnownSize>>>,
}

#[derive(Debug, Clone)]
struct KnownBackup {
    modified: Option<SystemTime>,
    bytes: u64,
    backup: Backup,
}

#[derive(Debug, Clone, Copy)]
struct KnownSize {
    saved: SystemTime,
    bytes: u64,
}

/// Held while the worlds of one instance belong to one change: no other change of them starts, and no game on them.
pub struct Changing<'a> {
    saves: &'a Saves,
    id: InstanceId,
}

impl Drop for Changing<'_> {
    fn drop(&mut self) {
        self.saves.held().remove(&self.id);
    }
}

impl Saves {
    /// `discard` takes a world or a backup the player deletes: the launcher passes the recycle bin.
    pub fn new(discard: fn(&Path) -> io::Result<()>) -> Self {
        Self {
            discard,
            ask_free_space: launcher_install::free_space,
            changing: Mutex::default(),
            known_backups: Arc::default(),
            known_sizes: Arc::default(),
        }
    }

    /// Whether a world of this instance is being changed, so the game must not start on it.
    pub fn is_changing(&self, id: &InstanceId) -> bool {
        self.held().contains(id)
    }

    /// Whether a world of any instance is being changed, backed up or held, which ending the launcher would cut off.
    pub fn is_any_changing(&self) -> bool {
        !self.held().is_empty()
    }

    fn held(&self) -> std::sync::MutexGuard<'_, HashSet<InstanceId>> {
        self.changing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Keeps the worlds of the instance as they are until the guard is dropped, for something that reads all of them, as a copy of the instance does: no world is changed and `is_changing` says so meanwhile. Refused as a change of a world is.
    pub fn hold(
        &self,
        instance: &Instance,
        game_running: impl FnOnce() -> bool,
    ) -> Result<Changing<'_>, SavesError> {
        self.change(instance, game_running)
    }

    fn change(
        &self,
        instance: &Instance,
        game_running: impl FnOnce() -> bool,
    ) -> Result<Changing<'_>, SavesError> {
        // Claimed before the question, as the game claims before it asks here: the other way round a game and a change could both start on one world.
        if !self.held().insert(instance.id.clone()) {
            return Err(SavesError::Busy);
        }
        let changing = Changing {
            saves: self,
            id: instance.id.clone(),
        };
        if game_running() {
            return Err(SavesError::GameRunning);
        }
        Ok(changing)
    }

    /// The saves folder of an instance, whether it exists or not.
    pub fn folder(instance: &Instance) -> PathBuf {
        instance.folder().join(SAVES_DIR)
    }

    /// The backups folder of an instance, whether it exists or not.
    pub fn backups_folder(instance: &Instance) -> PathBuf {
        instance.folder().join(BACKUPS_DIR)
    }

    /// The saves or the backups folder, made when it is missing, so it can be opened.
    pub async fn folder_made(instance: &Instance, backups: bool) -> Result<PathBuf, SavesError> {
        let folder = match backups {
            true => Self::backups_folder(instance),
            false => Self::folder(instance),
        };
        tokio::fs::create_dir_all(&folder)
            .await
            .map_err(SavesError::Folder)?;
        Ok(folder)
    }

    /// The worlds of the instance, most recently played first, read fresh from their files. With `game_running`, each is asked whether the game holds it open.
    pub async fn list(
        &self,
        instance: &Instance,
        game_running: bool,
    ) -> Result<Vec<World>, SavesError> {
        let folder = Self::folder(instance);
        blocking(move || list(&folder, game_running)).await
    }

    /// The size on disk of every world, by its folder. A world is measured again once the game saved it since the last time.
    pub async fn sizes(&self, instance: &Instance) -> Result<BTreeMap<String, u64>, SavesError> {
        let folder = Self::folder(instance);
        let known = Arc::clone(&self.known_sizes);
        blocking(move || sizes(&folder, &known)).await
    }

    /// The zips in the backups folder, newest first. A zip is read again only once its time or length changed.
    pub async fn backups(&self, instance: &Instance) -> Result<Vec<Backup>, SavesError> {
        let folder = Self::backups_folder(instance);
        let known = Arc::clone(&self.known_backups);
        blocking(move || backups_in(&folder, &known)).await
    }

    /// The world's `icon.png`, the picture the game shows in its world list.
    pub async fn icon(&self, instance: &Instance, folder: &str) -> Result<Vec<u8>, SavesError> {
        let path = self.world(instance, folder).await?.join(ICON);
        let metadata = tokio::fs::metadata(&path)
            .await
            .map_err(|_| SavesError::UnknownWorld)?;
        if !metadata.is_file() || metadata.len() > MAX_ICON_BYTES {
            return Err(SavesError::UnknownWorld);
        }
        let bytes = tokio::fs::read(&path).await.map_err(SavesError::Read)?;
        match bytes.starts_with(b"\x89PNG") {
            true => Ok(bytes),
            false => Err(SavesError::UnknownWorld),
        }
    }

    /// The folder of a world of the instance, once the name is a plain folder name and the folder holds a world.
    pub async fn world(&self, instance: &Instance, folder: &str) -> Result<PathBuf, SavesError> {
        if !is_plain_name(folder) {
            return Err(SavesError::UnknownWorld);
        }
        let path = Self::folder(instance).join(folder);
        match tokio::fs::metadata(path.join(files::LEVEL_DAT)).await {
            Ok(metadata) if metadata.is_file() => Ok(path),
            _ => Err(SavesError::UnknownWorld),
        }
    }

    /// A zip of the backups folder, once the name is a plain zip name and the file is there.
    pub async fn backup_file(
        &self,
        instance: &Instance,
        file: &str,
    ) -> Result<PathBuf, SavesError> {
        if !is_plain_name(file) || !is_zip(file) {
            return Err(SavesError::UnknownBackup);
        }
        let path = Self::backups_folder(instance).join(file);
        match tokio::fs::metadata(&path).await {
            Ok(metadata) if metadata.is_file() => Ok(path),
            _ => Err(SavesError::UnknownBackup),
        }
    }

    /// Zips the world into the backups folder as `<date>_<folder>.zip`, the name the game gives its own backups.
    pub async fn back_up(
        &self,
        instance: &Instance,
        folder: &str,
        game_running: impl FnOnce() -> bool,
    ) -> Result<Backup, SavesError> {
        let world = self.world(instance, folder).await?;
        let _changing = self.change(instance, game_running)?;
        let backups = Self::backups_folder(instance);
        let folder = folder.to_owned();
        blocking(move || {
            fs::create_dir_all(&backups).map_err(SavesError::BackUp)?;
            zip_into(&backups, &world, &folder, &stamp_now(), ZIP)
        })
        .await
    }

    /// When each world of the instance was last saved, taken before its game starts. A missing saves folder holds no worlds.
    pub async fn worlds_before(&self, instance: &Instance) -> WorldsBefore {
        let folder = Self::folder(instance);
        blocking_or_none("the look at the worlds before the game", move || {
            worlds_before(&folder)
        })
        .await
        .unwrap_or_default()
    }

    /// Zips every world the game saved since `before`, as `<date>_<folder>.auto.zip`, and then removes the oldest automatic backups of that world beyond `kept`; with `None` every older backup stays, for a run whose last save may be damaged. The player's own backups always stay. `starting` is told how many worlds there are to back up, before the first zip, and not at all when there is none. For once the game has ended: it does not ask whether the game runs.
    pub async fn back_up_played(
        &self,
        instance: &Instance,
        before: WorldsBefore,
        kept: Option<u32>,
        starting: impl FnOnce(usize) + Send + 'static,
    ) -> Result<BackedUp, SavesError> {
        let _changing = self.change(instance, || false)?;
        let saves = Self::folder(instance);
        let backups = Self::backups_folder(instance);
        let known = Arc::clone(&self.known_backups);
        blocking(move || {
            let played: Vec<(String, PathBuf)> = world_folders(&saves)?
                .into_iter()
                .filter(|(folder, path)| before.was_played(folder, saved_at(path)))
                .collect();
            if played.is_empty() {
                return Ok(BackedUp::default());
            }
            starting(played.len());
            fs::create_dir_all(&backups).map_err(SavesError::BackUp)?;
            let stamp = stamp_now();
            let mut made = BackedUp::default();
            for (folder, world) in played {
                match zip_into(&backups, &world, &folder, &stamp, AUTO_SUFFIX) {
                    Ok(backup) => made.backups.push(backup),
                    Err(error) => {
                        log::warn!("the world {folder} was not backed up: {error}");
                        made.problem.get_or_insert(error);
                        made.failed.push(folder);
                        continue;
                    }
                }
                if let Some(kept) = kept {
                    made.removed.extend(prune(&backups, &folder, kept, &known));
                }
            }
            Ok(made)
        })
        .await
    }

    /// Brings the world of a backup back and answers its folder. A copy goes next to the world as `<folder> (1)`. A replacement sets the world there now aside, puts the backup in its place and only then sends the old one to the recycle bin; when the backup cannot be put in place, the world goes back. The world that is replaced is never deleted: one the recycle bin does not take stays as a world of its own, `<folder> (1)` named `<name> (replaced)`, and the answer says so. One that could not go back either fails the restore as `SetAside`, which names the folder it is in.
    pub async fn restore(
        &self,
        instance: &Instance,
        file: &str,
        how: Restore,
        game_running: impl FnOnce() -> bool,
    ) -> Result<Restored, SavesError> {
        let zip = self.backup_file(instance, file).await?;
        let _changing = self.change(instance, game_running)?;
        let saves = Self::folder(instance);
        let stem = file[..file.len() - ZIP.len()].to_owned();
        let (discard, ask_free_space) = (self.discard, self.ask_free_space);
        blocking(move || {
            let layout = files::backup_layout(&zip)
                .map_err(SavesError::BadBackup)?
                .ok_or_else(|| SavesError::BadBackup(io::ErrorKind::InvalidData.into()))?;
            let wanted = match &layout.folder {
                Some(folder) => folder.clone(),
                None => stem,
            };
            fs::create_dir_all(&saves).map_err(SavesError::Restore)?;
            let existing = saves.join(&wanted);
            let target = match how {
                Restore::Replace => existing.clone(),
                Restore::Copy => saves.join(files::free_name(&saves, &wanted, "")),
            };
            let staging = files::staging_next_to(&target);
            let _ = fs::remove_dir_all(&staging);
            let unpacked =
                files::unzip_world(&zip, layout.folder.as_deref(), &staging, ask_free_space)
                    .map_err(|error| match error.kind() {
                        io::ErrorKind::InvalidData => SavesError::BadBackup(error),
                        _ => SavesError::Restore(error),
                    });
            if let Err(error) = unpacked {
                let _ = fs::remove_dir_all(&staging);
                return Err(error);
            }
            let aside = files::free_hidden_next_to(&target, "replaced");
            let set_aside = target.exists();
            if set_aside {
                if let Err(error) = fs::rename(&target, &aside) {
                    let _ = fs::remove_dir_all(&staging);
                    return Err(SavesError::Restore(error));
                }
            }
            if let Err(error) = fs::rename(&staging, &target) {
                let _ = fs::remove_dir_all(&staging);
                let back = match set_aside {
                    true => fs::rename(&aside, &target).err(),
                    false => None,
                };
                return Err(match back {
                    None => SavesError::Restore(error),
                    Some(back) => {
                        log::error!("the world {wanted} waits in {}: {back}", aside.display());
                        SavesError::SetAside {
                            folder: name_of(&aside),
                            source: error,
                        }
                    }
                });
            }
            let replaced_stays = match set_aside {
                true => kept_when_refused(discard, &aside, &saves, &wanted),
                false => None,
            };
            let restored = name_of(&target);
            if how == Restore::Copy && target != existing {
                if let Some(name) = layout.level.name.as_deref() {
                    rename_quietly(&target, &suffixed(name, " (restored)"));
                }
            }
            log::info!("restored {} into the world {restored}", zip.display());
            Ok(Restored {
                folder: restored,
                replaced_stays,
            })
        })
        .await
    }

    /// Copies the world into `<folder> (1)` and names the copy `<name> (copy)`. Answers the new folder.
    pub async fn duplicate(
        &self,
        instance: &Instance,
        folder: &str,
        game_running: impl FnOnce() -> bool,
    ) -> Result<String, SavesError> {
        let world = self.world(instance, folder).await?;
        let _changing = self.change(instance, game_running)?;
        let saves = Self::folder(instance);
        let folder = folder.to_owned();
        blocking(move || {
            let copy = saves.join(files::free_name(&saves, &folder, ""));
            let staging = files::staging_next_to(&copy);
            let _ = fs::remove_dir_all(&staging);
            if let Err(error) = files::copy_world(&world, &staging) {
                let _ = fs::remove_dir_all(&staging);
                return Err(SavesError::Copy(error));
            }
            fs::rename(&staging, &copy).map_err(SavesError::Copy)?;
            let name = read_world(&world)
                .ok()
                .and_then(|level| level.name)
                .unwrap_or_else(|| folder.clone());
            rename_quietly(&copy, &suffixed(&name, " (copy)"));
            Ok(name_of(&copy))
        })
        .await
    }

    /// Gives the world another name, as the game's Edit World screen does: the folder stays.
    pub async fn rename(
        &self,
        instance: &Instance,
        folder: &str,
        name: &str,
        game_running: impl FnOnce() -> bool,
    ) -> Result<(), SavesError> {
        let name = name.trim().to_owned();
        let count = name.chars().count();
        if count == 0 || count > level::MAX_NAME_CHARS || name.chars().any(char::is_control) {
            return Err(SavesError::Name);
        }
        let world = self.world(instance, folder).await?;
        let _changing = self.change(instance, game_running)?;
        blocking(move || files::rename_level(&world, &name).map_err(SavesError::Write)).await
    }

    /// Moves the world to the recycle bin.
    pub async fn delete(
        &self,
        instance: &Instance,
        folder: &str,
        game_running: impl FnOnce() -> bool,
    ) -> Result<(), SavesError> {
        let world = self.world(instance, folder).await?;
        let _changing = self.change(instance, game_running)?;
        let discard = self.discard;
        blocking(move || discard(&world).map_err(SavesError::Delete)).await
    }

    /// Moves the backup to the recycle bin, never while a change to the instance's worlds runs: it may be restoring this backup.
    pub async fn delete_backup(&self, instance: &Instance, file: &str) -> Result<(), SavesError> {
        let path = self.backup_file(instance, file).await?;
        let _changing = self.change(instance, || false)?;
        let discard = self.discard;
        blocking(move || discard(&path).map_err(SavesError::Delete)).await
    }
}

fn suffixed(name: &str, suffix: &str) -> String {
    let room = level::MAX_NAME_CHARS.saturating_sub(suffix.chars().count());
    let kept: String = name.chars().take(room).collect();
    format!("{}{suffix}", kept.trim_end())
}

fn kept_when_refused(
    discard: fn(&Path) -> io::Result<()>,
    aside: &Path,
    saves: &Path,
    folder: &str,
) -> Option<String> {
    let refused = discard(aside).err()?;
    let kept = saves.join(files::free_name(saves, folder, ""));
    let stays = match fs::rename(aside, &kept) {
        Ok(()) => {
            let name = read_world(&kept).ok().and_then(|level| level.name);
            let name = name.unwrap_or_else(|| folder.to_owned());
            rename_quietly(&kept, &suffixed(&name, " (replaced)"));
            kept
        }
        Err(error) => {
            log::warn!("the replaced world keeps its hidden folder: {error}");
            aside.to_owned()
        }
    };
    log::warn!(
        "the recycle bin did not take the replaced world, it stays in {}: {refused}",
        stays.display()
    );
    Some(format!(
        "Could not move the replaced world to the recycle bin. It is kept in the saves folder as {}.",
        name_of(&stays)
    ))
}

fn rename_quietly(world: &Path, name: &str) {
    if let Err(error) = files::rename_level(world, name) {
        log::warn!("the world in {} keeps its name: {error}", world.display());
    }
}

fn name_of(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests;
