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
    time::{SystemTime, UNIX_EPOCH},
};

use launcher_install::{Instance, InstanceId};
use serde::{Deserialize, Serialize};

use crate::{
    backups::{backups_in, is_zip, prune, stamp_now, zip_into},
    worlds::{list, read_world, saved_at, sizes, world_folders, worlds_before},
};

pub use error::{SavesError, SavesFailure, SavesFailureKind};
pub use level::NbtError;

/// The folder of an instance the game keeps its worlds in.
pub const SAVES_DIR: &str = "saves";
/// The folder of an instance the game writes its own world backups to, and the launcher too.
pub const BACKUPS_DIR: &str = "backups";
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
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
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
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct WorldsBefore {
    saved: HashMap<String, Option<SystemTime>>,
}

impl WorldsBefore {
    fn played(&self, folder: &str, saved: Option<SystemTime>) -> bool {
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

/// The worlds and the world backups of every instance, with at most one change at a time per instance.
#[derive(Debug, Default)]
pub struct Saves {
    changing: Mutex<HashSet<InstanceId>>,
    known_backups: Arc<Mutex<HashMap<PathBuf, KnownBackup>>>,
    known_sizes: Arc<Mutex<HashMap<PathBuf, KnownSize>>>,
}

/// A backup as it was read, kept while its zip keeps the same time and length.
#[derive(Debug, Clone)]
struct KnownBackup {
    modified: Option<SystemTime>,
    bytes: u64,
    backup: Backup,
}

/// A world's size, kept while its `level.dat` keeps the same time: the game writes it on every save.
#[derive(Debug, Clone, Copy)]
struct KnownSize {
    saved: SystemTime,
    bytes: u64,
}

/// Held while a change to a world of one instance runs.
struct Changing<'a> {
    saves: &'a Saves,
    id: InstanceId,
}

impl Drop for Changing<'_> {
    fn drop(&mut self) {
        self.saves.held().remove(&self.id);
    }
}

impl Saves {
    pub fn new() -> Self {
        Self::default()
    }

    /// Whether a world of this instance is being changed, so the game must not start on it.
    pub fn is_changing(&self, id: &InstanceId) -> bool {
        self.held().contains(id)
    }

    fn held(&self) -> std::sync::MutexGuard<'_, HashSet<InstanceId>> {
        self.changing.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Claims the instance, then asks whether its game runs: the game claims first and asks after, so one of the two always sees the other.
    fn change(
        &self,
        instance: &Instance,
        game_running: impl FnOnce() -> bool,
    ) -> Result<Changing<'_>, SavesError> {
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
        if !files::is_plain_name(folder) {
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
        if !files::is_plain_name(file) || !is_zip(file) {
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
        blocking(move || Ok(worlds_before(&folder)))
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
                .filter(|(folder, path)| before.played(folder, saved_at(path)))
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

    /// Brings the world of a backup back and answers its folder. A copy goes next to the world as `<folder> (1)`. A replacement sets the world there now aside, puts the backup in its place and only then sends the old one to the recycle bin; when the backup cannot be put in place, the world goes back.
    pub async fn restore(
        &self,
        instance: &Instance,
        file: &str,
        how: Restore,
        game_running: impl FnOnce() -> bool,
    ) -> Result<String, SavesError> {
        let zip = self.backup_file(instance, file).await?;
        let _changing = self.change(instance, game_running)?;
        let saves = Self::folder(instance);
        let stem = file[..file.len() - ZIP.len()].to_owned();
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
                files::unzip_world(&zip, layout.folder.as_deref(), &staging).map_err(|error| {
                    match error.kind() {
                        io::ErrorKind::InvalidData => SavesError::BadBackup(error),
                        _ => SavesError::Restore(error),
                    }
                });
            if let Err(error) = unpacked {
                let _ = fs::remove_dir_all(&staging);
                return Err(error);
            }
            let aside = files::hidden_next_to(&target, "replaced");
            let set_aside = target.exists();
            if set_aside {
                let _ = fs::remove_dir_all(&aside);
                if let Err(error) = fs::rename(&target, &aside) {
                    let _ = fs::remove_dir_all(&staging);
                    return Err(SavesError::Restore(error));
                }
            }
            if let Err(error) = fs::rename(&staging, &target) {
                if set_aside {
                    if let Err(back) = fs::rename(&aside, &target) {
                        log::error!("the world {wanted} waits in {}: {back}", aside.display());
                    }
                }
                let _ = fs::remove_dir_all(&staging);
                return Err(SavesError::Restore(error));
            }
            if set_aside {
                if let Err(error) = discard(&aside) {
                    log::warn!("the replaced world stays in {}: {error}", aside.display());
                }
            }
            let restored = name_of(&target);
            if how == Restore::Copy && target != existing {
                if let Some(name) = layout.level.name.as_deref() {
                    rename_quietly(&target, &suffixed(name, " (restored)"));
                }
            }
            log::info!("restored {} into the world {restored}", zip.display());
            Ok(restored)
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
        blocking(move || discard(&world)).await
    }

    /// Moves the backup to the recycle bin, never while a change to the instance's worlds runs: it may be restoring this backup.
    pub async fn delete_backup(&self, instance: &Instance, file: &str) -> Result<(), SavesError> {
        let path = self.backup_file(instance, file).await?;
        let _changing = self.change(instance, || false)?;
        blocking(move || discard(&path)).await
    }
}

#[cfg(not(test))]
fn discard(path: &Path) -> Result<(), SavesError> {
    trash::delete(path).map_err(SavesError::Delete)
}

#[cfg(test)]
fn discard(path: &Path) -> Result<(), SavesError> {
    match path.is_dir() {
        true => fs::remove_dir_all(path),
        false => fs::remove_file(path),
    }
    .map_err(SavesError::Restore)
}

/// The name with the suffix, cut so the whole stays within what the game's world screens take.
fn suffixed(name: &str, suffix: &str) -> String {
    let room = level::MAX_NAME_CHARS.saturating_sub(suffix.chars().count());
    let kept: String = name.chars().take(room).collect();
    format!("{}{suffix}", kept.trim_end())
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

fn modified_at(metadata: &fs::Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|since| since.as_secs())
        .unwrap_or(0)
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, SavesError> + Send + 'static,
) -> Result<T, SavesError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| SavesError::Read(io::Error::other(error)))?
}

#[cfg(test)]
mod tests;
