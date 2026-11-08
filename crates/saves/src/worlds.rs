use std::{
    collections::{BTreeMap, HashMap},
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
    time::SystemTime,
};

use crate::{
    files, level, modified_at, GameMode, KnownSize, SavesError, World, WorldsBefore, ICON,
    MAX_STATS_BYTES, STATS_DIR, TICKS_PER_SECOND,
};

pub(crate) fn saved_at(world: &Path) -> Option<SystemTime> {
    fs::metadata(world.join(files::LEVEL_DAT))
        .and_then(|metadata| metadata.modified())
        .ok()
}

pub(crate) fn worlds_before(saves: &Path) -> WorldsBefore {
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

pub(crate) fn list(saves: &Path, game_running: bool) -> Result<Vec<World>, SavesError> {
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
pub(crate) fn world_folders(saves: &Path) -> Result<Vec<(String, PathBuf)>, SavesError> {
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

pub(crate) fn read_world(path: &Path) -> Result<level::Level, SavesError> {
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

pub(crate) fn sizes(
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
