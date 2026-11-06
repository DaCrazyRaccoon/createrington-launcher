mod error;
mod files;
mod level;

use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::{SystemTime, UNIX_EPOCH},
};

use launcher_install::{Instance, InstanceId};
use serde::{Deserialize, Serialize};

pub use error::{SavesError, SavesFailure, SavesFailureKind};
pub use level::NbtError;

/// The folder of an instance the game keeps its worlds in.
pub const SAVES_DIR: &str = "saves";
/// The folder of an instance the game writes its own world backups to, and the launcher too.
pub const BACKUPS_DIR: &str = "backups";
const ZIP: &str = ".zip";
/// What a backup the launcher made by itself ends with, so it is told apart from one the player made.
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

fn is_zip(file: &str) -> bool {
    file.to_ascii_lowercase().ends_with(ZIP)
}

fn is_automatic(file: &str) -> bool {
    file.to_ascii_lowercase().ends_with(AUTO_SUFFIX)
}

fn stamp_now() -> String {
    chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string()
}

/// When the world was last saved: the game writes `level.dat` on every save. `None` for a world without one.
fn saved_at(world: &Path) -> Option<SystemTime> {
    fs::metadata(world.join(files::LEVEL_DAT))
        .and_then(|metadata| metadata.modified())
        .ok()
}

fn worlds_before(saves: &Path) -> WorldsBefore {
    let saved = world_folders(saves)
        .unwrap_or_default()
        .into_iter()
        .map(|(folder, path)| {
            let saved = saved_at(&path);
            (folder, saved)
        })
        .collect();
    WorldsBefore { saved }
}

/// Zips the world into the backups folder as `<stamp>_<folder><suffix>`, a name nothing has yet, and answers the backup.
fn zip_into(
    backups: &Path,
    world: &Path,
    folder: &str,
    stamp: &str,
    suffix: &str,
) -> Result<Backup, SavesError> {
    let file = format!(
        "{}{suffix}",
        files::free_name(backups, &format!("{stamp}_{folder}"), suffix)
    );
    let path = backups.join(&file);
    files::zip_world(world, folder, &path).map_err(SavesError::BackUp)?;
    log::info!("backed up the world {folder} as {file}");
    backup_of(&path, file).ok_or_else(|| SavesError::BackUp(io::ErrorKind::NotFound.into()))
}

/// Deletes the automatic backups of the world beyond the newest `kept`. Answers the names of the ones that went.
fn prune(
    backups: &Path,
    folder: &str,
    kept: u32,
    known: &Mutex<HashMap<PathBuf, KnownBackup>>,
) -> Vec<String> {
    let listed = match backups_in(backups, known) {
        Ok(listed) => listed,
        Err(error) => {
            log::warn!("the older backups of {folder} stay: {error}");
            return Vec::new();
        }
    };
    listed
        .into_iter()
        .filter(|backup| backup.automatic && backup.folder.as_deref() == Some(folder))
        .skip(kept as usize)
        .filter_map(|backup| match fs::remove_file(backups.join(&backup.file)) {
            Ok(()) => {
                log::info!("removed the automatic backup {}", backup.file);
                Some(backup.file)
            }
            Err(error) => {
                log::warn!("the automatic backup {} stays: {error}", backup.file);
                None
            }
        })
        .collect()
}

fn list(saves: &Path, game_running: bool) -> Result<Vec<World>, SavesError> {
    let mut worlds: Vec<World> = world_folders(saves)?
        .into_iter()
        .map(|(folder, path)| world_of(&path, folder, game_running))
        .collect();
    worlds.sort_by(|one, other| {
        other
            .last_played_ms
            .cmp(&one.last_played_ms)
            .then_with(|| one.name.to_lowercase().cmp(&other.name.to_lowercase()))
    });
    Ok(worlds)
}

/// The folders under `saves` that hold a `level.dat`, by their name. A missing folder holds none.
fn world_folders(saves: &Path) -> Result<Vec<(String, PathBuf)>, SavesError> {
    let entries = match fs::read_dir(saves) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(SavesError::Folder(error)),
    };
    Ok(entries
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
        .filter_map(|entry| {
            let name = entry.file_name().into_string().ok()?;
            let path = entry.path();
            (files::is_plain_name(&name) && path.join(files::LEVEL_DAT).is_file())
                .then_some((name, path))
        })
        .collect())
}

fn read_world(path: &Path) -> Result<level::Level, SavesError> {
    let packed = fs::read(path.join(files::LEVEL_DAT)).map_err(SavesError::Read)?;
    let bytes = level::unpack(&packed).map_err(SavesError::Read)?;
    level::read(&bytes).map_err(SavesError::Level)
}

fn world_of(path: &Path, folder: String, game_running: bool) -> World {
    let level = read_world(path);
    if let Err(error) = &level {
        log::warn!("the world {folder} is listed by its folder: {error}");
    }
    let damaged = level.is_err();
    let level = level.unwrap_or_default();
    World {
        name: level
            .name
            .filter(|name| !name.trim().is_empty())
            .unwrap_or_else(|| folder.clone()),
        last_played_ms: level
            .last_played_ms
            .and_then(|at| u64::try_from(at).ok())
            .filter(|at| *at > 0),
        mode: level.game_type.and_then(GameMode::of),
        hardcore: level.hardcore,
        cheats: level.cheats,
        version: level.version,
        seed: level.seed.map(|seed| seed.to_string()),
        played_seconds: played_seconds(&path.join(STATS_DIR)),
        icon_at: fs::metadata(path.join(ICON))
            .ok()
            .filter(fs::Metadata::is_file)
            .map(|metadata| modified_at(&metadata)),
        in_game: game_running && launcher_install::world_open(path),
        damaged,
        folder,
    }
}

/// The longest play time among the players' statistics of the world: in a world of one's own, the player's.
fn played_seconds(stats: &Path) -> Option<u64> {
    let entries = fs::read_dir(stats).ok()?;
    entries
        .flatten()
        .filter(|entry| entry.path().extension().is_some_and(|ext| ext == "json"))
        .filter(|entry| {
            entry
                .metadata()
                .is_ok_and(|metadata| metadata.is_file() && metadata.len() <= MAX_STATS_BYTES)
        })
        .filter_map(|entry| {
            let text = fs::read(entry.path()).ok()?;
            let value: serde_json::Value = serde_json::from_slice(&text).ok()?;
            let custom = value.get("stats")?.get("minecraft:custom")?;
            custom
                .get("minecraft:play_time")
                .or_else(|| custom.get("minecraft:play_one_minute"))?
                .as_u64()
        })
        .max()
        .map(|ticks| ticks / TICKS_PER_SECOND)
}

fn sizes(
    saves: &Path,
    known: &Mutex<HashMap<PathBuf, KnownSize>>,
) -> Result<BTreeMap<String, u64>, SavesError> {
    let folders = world_folders(saves)?;
    let mut known = known.lock().unwrap_or_else(PoisonError::into_inner);
    let mut seen = HashMap::new();
    let measured = folders
        .into_iter()
        .map(|(name, path)| {
            let saved = fs::metadata(path.join(files::LEVEL_DAT))
                .and_then(|metadata| metadata.modified())
                .ok();
            let bytes = match (saved, known.get(&path)) {
                (Some(saved), Some(size)) if size.saved == saved => size.bytes,
                _ => files::size_of(&path),
            };
            if let Some(saved) = saved {
                seen.insert(path, KnownSize { saved, bytes });
            }
            (name, bytes)
        })
        .collect();
    known.retain(|path, _| path.parent() != Some(saves));
    known.extend(seen);
    Ok(measured)
}

fn backups_in(
    folder: &Path,
    known: &Mutex<HashMap<PathBuf, KnownBackup>>,
) -> Result<Vec<Backup>, SavesError> {
    let entries = match fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(SavesError::Folder(error)),
    };
    let mut known = known.lock().unwrap_or_else(PoisonError::into_inner);
    let mut seen = HashMap::new();
    let mut found: Vec<Backup> = entries
        .flatten()
        .filter_map(|entry| {
            let file = entry.file_name().into_string().ok()?;
            if !is_zip(&file) || !files::is_plain_name(&file) || !entry.file_type().ok()?.is_file()
            {
                return None;
            }
            let path = entry.path();
            let metadata = entry.metadata().ok()?;
            let modified = metadata.modified().ok();
            let backup = match known.get(&path) {
                Some(read) if read.modified == modified && read.bytes == metadata.len() => {
                    read.backup.clone()
                }
                _ => backup_of(&path, file)?,
            };
            seen.insert(
                path,
                KnownBackup {
                    modified,
                    bytes: metadata.len(),
                    backup: backup.clone(),
                },
            );
            Some(backup)
        })
        .collect();
    known.retain(|path, _| path.parent() != Some(folder));
    known.extend(seen);
    found.sort_by(|one, other| {
        other
            .made_at
            .cmp(&one.made_at)
            .then_with(|| other.file.cmp(&one.file))
    });
    Ok(found)
}

fn backup_of(path: &Path, file: String) -> Option<Backup> {
    let metadata = fs::metadata(path).ok()?;
    let layout = files::backup_layout(path).unwrap_or_else(|error| {
        log::debug!("the backup {file} is not a zip the launcher can read: {error}");
        None
    });
    let folder = layout.as_ref().map(|layout| {
        layout
            .folder
            .clone()
            .unwrap_or_else(|| file[..file.len() - ZIP.len()].to_owned())
    });
    Some(Backup {
        name: layout.and_then(|layout| layout.level.name),
        folder,
        made_at: modified_at(&metadata),
        bytes: metadata.len(),
        automatic: is_automatic(&file),
        file,
    })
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
mod tests {
    use std::io::Write;

    use launcher_core::config::Channel;
    use launcher_install::Instances;
    use zip::{write::SimpleFileOptions, ZipWriter};

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("launcher-saves-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    async fn instance_in(dir: &Path) -> Instance {
        Instances::new(dir, Channel::Dev)
            .list()
            .await
            .unwrap()
            .remove(0)
    }

    fn world(instance: &Instance, folder: &str, name: &str) -> PathBuf {
        let path = Saves::folder(instance).join(folder);
        fs::create_dir_all(path.join("region")).unwrap();
        fs::write(
            path.join(files::LEVEL_DAT),
            level::pack(&level::tests::level_dat(name)).unwrap(),
        )
        .unwrap();
        fs::write(path.join("region").join("r.0.0.mca"), vec![7u8; 4096]).unwrap();
        fs::write(path.join(files::SESSION_LOCK), "\u{2603}").unwrap();
        path
    }

    fn idle() -> bool {
        false
    }

    #[test]
    fn a_name_with_a_suffix_stays_within_the_limit() {
        assert_eq!(suffixed("Base", " (copy)"), "Base (copy)");
        let long = suffixed(&"x".repeat(30), " (restored)");
        assert_eq!(long.chars().count(), level::MAX_NAME_CHARS);
        assert!(long.ends_with(" (restored)"));
        assert_eq!(
            suffixed("Twenty one characters ok", " (copy)"),
            "Twenty one characters ok (copy)"
        );
        assert_eq!(
            suffixed("Base world with a space at cut", " (copy)"),
            "Base world with a space a (copy)"
        );
    }

    #[tokio::test]
    async fn lists_the_worlds_with_what_their_files_say() {
        let dir = scratch("list");
        let instance = instance_in(&dir).await;
        let base = world(&instance, "New World", "Rails 'n Sails base");
        fs::write(base.join(ICON), b"\x89PNG icon").unwrap();
        fs::create_dir_all(base.join(STATS_DIR)).unwrap();
        fs::write(
            base.join(STATS_DIR).join("a.json"),
            r#"{"stats":{"minecraft:custom":{"minecraft:play_time":72000}}}"#,
        )
        .unwrap();
        fs::write(
            base.join(STATS_DIR).join("b.json"),
            r#"{"stats":{"minecraft:custom":{"minecraft:play_one_minute":200}}}"#,
        )
        .unwrap();
        let broken = Saves::folder(&instance).join("Broken");
        fs::create_dir_all(&broken).unwrap();
        fs::write(broken.join(files::LEVEL_DAT), b"not gzip").unwrap();
        fs::create_dir_all(Saves::folder(&instance).join("Not a world")).unwrap();
        fs::create_dir_all(Saves::folder(&instance).join(".New World.restoring")).unwrap();
        let saves = Saves::new();

        let worlds = saves.list(&instance, false).await.unwrap();
        assert_eq!(worlds.len(), 2);
        let first = &worlds[0];
        assert_eq!(first.folder, "New World");
        assert_eq!(first.name, "Rails 'n Sails base");
        assert_eq!(first.last_played_ms, Some(1_761_400_000_000));
        assert_eq!(first.mode, Some(GameMode::Creative));
        assert!(first.cheats && !first.hardcore && !first.damaged && !first.in_game);
        assert_eq!(first.version.as_deref(), Some("1.21.1"));
        assert_eq!(first.played_seconds, Some(3600));
        assert_eq!(first.seed.as_deref(), Some("-4172144997902289642"));
        assert!(first.icon_at.is_some());
        assert_eq!(worlds[1].folder, "Broken");
        assert_eq!(worlds[1].name, "Broken");
        assert!(worlds[1].damaged);
        assert_eq!(worlds[1].icon_at, None);

        assert_eq!(
            saves.icon(&instance, "New World").await.unwrap(),
            b"\x89PNG icon"
        );
        assert!(saves.icon(&instance, "Broken").await.is_err());
        let sizes = saves.sizes(&instance).await.unwrap();
        assert!(sizes["New World"] > 4096);
        assert_eq!(sizes.len(), 2);
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_missing_saves_folder_holds_no_worlds_and_no_backups() {
        let dir = scratch("missing");
        let instance = instance_in(&dir).await;
        let saves = Saves::new();
        assert_eq!(saves.list(&instance, true).await.unwrap(), Vec::new());
        assert_eq!(saves.backups(&instance).await.unwrap(), Vec::new());
        assert!(Saves::folder_made(&instance, true).await.unwrap().is_dir());
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn names_from_the_window_never_leave_the_folders() {
        let dir = scratch("names");
        let instance = instance_in(&dir).await;
        world(&instance, "New World", "World");
        fs::write(dir.join("outside.zip"), b"x").unwrap();
        let saves = Saves::new();
        for bad in ["..", "../New World", "New World/..", "C:\\x", "", "missing"] {
            assert_eq!(
                saves.world(&instance, bad).await.unwrap_err().kind(),
                SavesFailureKind::UnknownWorld,
                "{bad}"
            );
        }
        for bad in [
            "../outside.zip",
            "..\\outside.zip",
            "missing.zip",
            "New World",
        ] {
            assert_eq!(
                saves.backup_file(&instance, bad).await.unwrap_err().kind(),
                SavesFailureKind::UnknownBackup,
                "{bad}"
            );
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_backup_comes_back_as_a_copy_and_in_place() {
        let dir = scratch("backup");
        let instance = instance_in(&dir).await;
        let base = world(&instance, "New World", "Base");
        let saves = Saves::new();

        let backup = saves.back_up(&instance, "New World", idle).await.unwrap();
        assert!(backup.file.ends_with("_New World.zip"), "{}", backup.file);
        assert_eq!(backup.folder.as_deref(), Some("New World"));
        assert_eq!(backup.name.as_deref(), Some("Base"));
        assert_eq!(
            saves.backups(&instance).await.unwrap(),
            vec![backup.clone()]
        );

        let copy = saves
            .restore(&instance, &backup.file, Restore::Copy, idle)
            .await
            .unwrap();
        assert_eq!(copy, "New World (1)");
        let copied = Saves::folder(&instance).join(&copy);
        assert_eq!(
            fs::read(copied.join("region").join("r.0.0.mca")).unwrap(),
            vec![7u8; 4096]
        );
        assert!(!copied.join(files::SESSION_LOCK).exists());
        let worlds = saves.list(&instance, false).await.unwrap();
        let restored = worlds.iter().find(|world| world.folder == copy).unwrap();
        assert_eq!(restored.name, "Base (restored)");

        fs::write(base.join("region").join("r.0.0.mca"), b"changed since").unwrap();
        let back = saves
            .restore(&instance, &backup.file, Restore::Replace, idle)
            .await
            .unwrap();
        assert_eq!(back, "New World");
        assert_eq!(
            fs::read(base.join("region").join("r.0.0.mca")).unwrap(),
            vec![7u8; 4096]
        );
        let hidden: Vec<String> = fs::read_dir(Saves::folder(&instance))
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .filter(|name| name.starts_with('.'))
            .collect();
        assert!(hidden.is_empty(), "{hidden:?}");
        let names: Vec<String> = saves
            .list(&instance, false)
            .await
            .unwrap()
            .into_iter()
            .map(|world| world.folder)
            .collect();
        assert_eq!(names.len(), 2, "{names:?}");
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn the_games_own_backup_is_listed_and_a_zip_without_a_world_is_not_restored() {
        let dir = scratch("games-backup");
        let instance = instance_in(&dir).await;
        let backups = Saves::backups_folder(&instance);
        fs::create_dir_all(&backups).unwrap();
        let options = SimpleFileOptions::default();
        let mut zip = ZipWriter::new(
            fs::File::create(backups.join("2026-10-12_19-02-50_Hardcore.zip")).unwrap(),
        );
        zip.start_file("Hardcore/level.dat", options).unwrap();
        zip.write_all(&level::pack(&level::tests::level_dat("One life")).unwrap())
            .unwrap();
        zip.start_file("Hardcore/data/raids.dat", options).unwrap();
        zip.write_all(b"raids").unwrap();
        zip.finish().unwrap();
        let mut escaping = ZipWriter::new(fs::File::create(backups.join("escaping.zip")).unwrap());
        escaping.start_file("level.dat", options).unwrap();
        escaping
            .write_all(&level::pack(&level::tests::level_dat("Bad")).unwrap())
            .unwrap();
        escaping.start_file("../outside.txt", options).unwrap();
        escaping.write_all(b"x").unwrap();
        escaping.finish().unwrap();
        fs::write(backups.join("notes.zip"), b"not a zip").unwrap();
        let saves = Saves::new();

        let listed = saves.backups(&instance).await.unwrap();
        assert_eq!(listed.len(), 3);
        let games = listed
            .iter()
            .find(|backup| backup.file.ends_with("_Hardcore.zip"))
            .unwrap();
        assert_eq!(games.folder.as_deref(), Some("Hardcore"));
        assert_eq!(games.name.as_deref(), Some("One life"));
        let notes = listed
            .iter()
            .find(|backup| backup.file == "notes.zip")
            .unwrap();
        assert_eq!(
            (notes.folder.as_deref(), notes.name.as_deref()),
            (None, None)
        );

        let restored = saves
            .restore(&instance, &games.file, Restore::Copy, idle)
            .await
            .unwrap();
        assert_eq!(restored, "Hardcore");
        assert_eq!(
            fs::read(Saves::folder(&instance).join("Hardcore/data/raids.dat")).unwrap(),
            b"raids"
        );

        let refused = saves
            .restore(&instance, "escaping.zip", Restore::Copy, idle)
            .await
            .unwrap_err();
        assert_eq!(refused.kind(), SavesFailureKind::BadBackup);
        assert!(!instance.folder().join("outside.txt").exists());
        assert!(!dir.join("outside.txt").exists());
        let unreadable = saves
            .restore(&instance, "notes.zip", Restore::Copy, idle)
            .await
            .unwrap_err();
        assert_eq!(unreadable.kind(), SavesFailureKind::BadBackup);
        let left: Vec<String> = fs::read_dir(Saves::folder(&instance))
            .unwrap()
            .flatten()
            .map(|entry| entry.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, ["Hardcore"]);
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_duplicate_and_a_rename_keep_the_world_and_change_its_name() {
        let dir = scratch("duplicate");
        let instance = instance_in(&dir).await;
        let base = world(&instance, "New World", "Base");
        let saves = Saves::new();

        let copy = saves.duplicate(&instance, "New World", idle).await.unwrap();
        assert_eq!(copy, "New World (1)");
        let copied = Saves::folder(&instance).join(&copy);
        assert!(copied.join("region").join("r.0.0.mca").is_file());
        assert!(!copied.join(files::SESSION_LOCK).exists());

        saves
            .rename(&instance, "New World", "  Main base ", idle)
            .await
            .unwrap();
        assert!(base.join("level.dat_old").is_file());
        let names: BTreeMap<String, String> = saves
            .list(&instance, false)
            .await
            .unwrap()
            .into_iter()
            .map(|world| (world.folder, world.name))
            .collect();
        assert_eq!(names["New World"], "Main base");
        assert_eq!(names["New World (1)"], "Base (copy)");

        for bad in ["", "   ", "a\nb", &"x".repeat(33)] {
            let error = saves
                .rename(&instance, "New World", bad, idle)
                .await
                .unwrap_err();
            assert_eq!(error.kind(), SavesFailureKind::Name, "{bad:?}");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn nothing_changes_while_the_game_runs_or_another_change_does() {
        let dir = scratch("guard");
        let instance = instance_in(&dir).await;
        world(&instance, "New World", "Base");
        let saves = Saves::new();

        let running = saves
            .back_up(&instance, "New World", || true)
            .await
            .unwrap_err();
        assert_eq!(running.kind(), SavesFailureKind::GameRunning);
        assert!(!saves.is_changing(&instance.id));
        let renamed = saves
            .rename(&instance, "New World", "X", || true)
            .await
            .unwrap_err();
        assert_eq!(renamed.kind(), SavesFailureKind::GameRunning);

        let backup = saves.back_up(&instance, "New World", idle).await.unwrap();
        let held = saves.change(&instance, idle).unwrap();
        assert!(saves.is_changing(&instance.id));
        let busy = saves
            .duplicate(&instance, "New World", idle)
            .await
            .unwrap_err();
        assert_eq!(busy.kind(), SavesFailureKind::Busy);
        let restoring = saves
            .delete_backup(&instance, &backup.file)
            .await
            .unwrap_err();
        assert_eq!(restoring.kind(), SavesFailureKind::Busy);
        drop(held);
        saves.delete_backup(&instance, &backup.file).await.unwrap();
        assert!(!saves.is_changing(&instance.id));
        assert!(saves.backups(&instance).await.unwrap().is_empty());
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn the_worlds_the_game_saved_are_backed_up_and_only_the_last_few_automatic_ones_stay() {
        let dir = scratch("auto-backups");
        let instance = instance_in(&dir).await;
        let played = world(&instance, "New World", "Base");
        let untouched = world(&instance, "Other", "Other world");
        let saves = Saves::new();
        let level = played.join(files::LEVEL_DAT);
        let saved_at = |seconds: u64| {
            fs::File::options()
                .write(true)
                .open(&level)
                .unwrap()
                .set_modified(UNIX_EPOCH + std::time::Duration::from_secs(seconds))
                .unwrap();
        };
        saved_at(1_000);
        let manual = saves.back_up(&instance, "New World", idle).await.unwrap();
        assert!(!manual.automatic);

        let before = saves.worlds_before(&instance).await;
        let nothing = saves
            .back_up_played(&instance, before.clone(), Some(2), |_| {
                panic!("nothing to back up")
            })
            .await
            .unwrap();
        assert!(nothing.backups.is_empty() && nothing.removed.is_empty());
        assert!(nothing.failed.is_empty() && nothing.problem.is_none());

        let mut told = Vec::new();
        for round in 1..=3u64 {
            saved_at(1_000 + round);
            let (sender, receiver) = std::sync::mpsc::channel();
            let made = saves
                .back_up_played(&instance, before.clone(), Some(2), move |count| {
                    sender.send(count).unwrap()
                })
                .await
                .unwrap();
            told.push(receiver.recv().unwrap());
            assert_eq!(made.backups.len(), 1, "round {round}");
            let backup = &made.backups[0];
            assert!(backup.automatic);
            assert!(
                backup.file.contains("_New World") && backup.file.ends_with(".auto.zip"),
                "{}",
                backup.file
            );
            assert_eq!(backup.folder.as_deref(), Some("New World"));
            assert_eq!(made.removed.len(), usize::from(round == 3));
            assert!(made.problem.is_none());
            assert!(!saves.is_changing(&instance.id));
        }
        assert_eq!(told, [1, 1, 1]);

        let listed = saves.backups(&instance).await.unwrap();
        let automatic: Vec<&Backup> = listed.iter().filter(|backup| backup.automatic).collect();
        assert_eq!(automatic.len(), 2, "{listed:?}");
        assert!(listed.iter().any(|backup| backup.file == manual.file));
        assert!(listed
            .iter()
            .all(|backup| backup.folder.as_deref() == Some("New World")));
        assert_eq!(listed.len(), 3);

        saved_at(1_010);
        let unpruned = saves
            .back_up_played(&instance, before.clone(), None, |_| {})
            .await
            .unwrap();
        assert_eq!(unpruned.backups.len(), 1);
        assert!(unpruned.removed.is_empty());
        assert_eq!(saves.backups(&instance).await.unwrap().len(), 4);

        fs::write(untouched.join("region").join("r.0.0.mca"), b"new chunk").unwrap();
        fs::remove_dir_all(&played).unwrap();
        let new = world(&instance, "Fresh", "Fresh world");
        let _ = new;
        let made = saves
            .back_up_played(&instance, before, Some(2), |_| {})
            .await
            .unwrap();
        let folders: Vec<Option<&str>> = made
            .backups
            .iter()
            .map(|backup| backup.folder.as_deref())
            .collect();
        assert_eq!(folders, [Some("Fresh")], "{made:?}");

        let held = saves.change(&instance, idle).unwrap();
        let busy = saves
            .back_up_played(&instance, WorldsBefore::default(), Some(2), |_| {})
            .await
            .unwrap_err();
        assert_eq!(busy.kind(), SavesFailureKind::Busy);
        drop(held);
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_size_is_measured_again_once_the_game_saved_the_world() {
        let dir = scratch("sizes");
        let instance = instance_in(&dir).await;
        let base = world(&instance, "New World", "Base");
        let saves = Saves::new();
        let level = base.join(files::LEVEL_DAT);
        let saved_at = |seconds: u64| {
            fs::File::options()
                .write(true)
                .open(&level)
                .unwrap()
                .set_modified(UNIX_EPOCH + std::time::Duration::from_secs(seconds))
                .unwrap();
        };
        saved_at(1_000);

        let first = saves.sizes(&instance).await.unwrap()["New World"];
        fs::write(base.join("region").join("r.1.0.mca"), vec![1u8; 8192]).unwrap();
        saved_at(1_000);
        assert_eq!(saves.sizes(&instance).await.unwrap()["New World"], first);
        saved_at(2_000);
        assert_eq!(
            saves.sizes(&instance).await.unwrap()["New World"],
            first + 8192
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_backup_is_read_again_once_its_zip_changed() {
        let dir = scratch("known-backups");
        let instance = instance_in(&dir).await;
        world(&instance, "New World", "Base");
        world(&instance, "Other", "Other world");
        let saves = Saves::new();
        let backup = saves.back_up(&instance, "New World", idle).await.unwrap();
        assert_eq!(
            saves.backups(&instance).await.unwrap()[0].name.as_deref(),
            Some("Base")
        );

        let path = Saves::backups_folder(&instance).join(&backup.file);
        files::zip_world(&Saves::folder(&instance).join("Other"), "Other", &path).unwrap();
        let listed = saves.backups(&instance).await.unwrap();
        assert_eq!(listed[0].name.as_deref(), Some("Other world"));
        assert_eq!(listed[0].folder.as_deref(), Some("Other"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_world_serialises_for_the_window() {
        let world = World {
            folder: "New World".to_owned(),
            name: "Base".to_owned(),
            last_played_ms: Some(5),
            mode: Some(GameMode::Survival),
            hardcore: true,
            cheats: false,
            version: Some("1.21.1".to_owned()),
            played_seconds: None,
            seed: Some("-4172144997902289642".to_owned()),
            icon_at: Some(9),
            in_game: false,
            damaged: false,
        };
        assert_eq!(
            serde_json::to_value(world).unwrap(),
            serde_json::json!({
                "folder": "New World",
                "name": "Base",
                "lastPlayedMs": 5,
                "mode": "survival",
                "hardcore": true,
                "cheats": false,
                "version": "1.21.1",
                "playedSeconds": null,
                "seed": "-4172144997902289642",
                "iconAt": 9,
                "inGame": false,
                "damaged": false
            })
        );
        let how: Restore = serde_json::from_value(serde_json::json!("replace")).unwrap();
        assert_eq!(how, Restore::Replace);
    }
}
