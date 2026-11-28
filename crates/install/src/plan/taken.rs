use std::{
    collections::{hash_map::Entry, HashMap, HashSet},
    io,
    path::Path,
};

use crate::{
    error::{blocking, InstallError},
    pack::{key, world_of},
};

use super::{Moves, Override};

/// Refuses, before the record is taken away, a release that cannot take every place it writes: `FolderInTheWay` for a folder that keeps files at the path of a file, `FileInTheWay` for a file that stays where the release needs a folder. Answers the paths of folders that hold no file once the release is in, which make way for its files (`make_way`).
pub(super) async fn refuse_taken_places(
    instance: &Path,
    moves: &Moves,
    overrides: &[Override],
    kept: &HashSet<&str>,
) -> Result<HashSet<String>, InstallError> {
    let renamed: Vec<String> = moves
        .renames
        .iter()
        .map(|rename| rename.to.clone())
        .collect();
    let written = overrides
        .iter()
        .map(|file| &file.path)
        .filter(|path| world_of(path).is_none() && !kept.contains(path.as_str()));
    let placed: Vec<String> = moves.incoming.iter().chain(written).cloned().collect();
    let moved_away = moves.renames.iter().map(|rename| &rename.from);
    let removed: HashSet<String> = moves
        .removals
        .iter()
        .chain(moved_away)
        .map(|path| key(path))
        .collect();
    let instance = instance.to_owned();
    blocking(move || {
        let mut taken = Taken {
            instance: &instance,
            listings: HashMap::new(),
            emptied: HashSet::new(),
        };
        taken.refuse(&renamed, &HashSet::new())?;
        taken.refuse(&placed, &removed)?;
        Ok(taken.emptied)
    })
    .await
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Held {
    Folder,
    File,
    Other,
}

struct Taken<'a> {
    instance: &'a Path,
    listings: HashMap<String, HashMap<String, Held>>,
    emptied: HashSet<String>,
}

impl Taken<'_> {
    fn refuse(&mut self, places: &[String], removed: &HashSet<String>) -> Result<(), InstallError> {
        for path in places {
            let mut parent = "";
            let ends = path.match_indices('/').map(|(end, _)| end);
            for end in ends.chain([path.len()]) {
                let here = &path[..end];
                let name = here.rsplit('/').next().unwrap_or(here);
                let held = self.held(parent, name).map_err(InstallError::Disk)?;
                parent = here;
                if end < path.len() {
                    if held == Some(Held::File) && !removed.contains(&key(here)) {
                        log::error!(
                            "{path} of the release goes into {here}, a file the release does not remove, the release is refused"
                        );
                        return Err(InstallError::FileInTheWay(here.to_owned()));
                    }
                    continue;
                }
                if held != Some(Held::Folder) {
                    continue;
                }
                let folder = self.instance.join(path);
                let left = file_left_in(&folder, path, removed).map_err(InstallError::Disk)?;
                if let Some(left) = left {
                    log::error!(
                        "{path} of the release is a folder that still holds {left}, the release is refused"
                    );
                    return Err(InstallError::FolderInTheWay(path.clone()));
                }
                self.emptied.insert(key(path));
            }
        }
        Ok(())
    }

    fn held(&mut self, folder: &str, name: &str) -> io::Result<Option<Held>> {
        let listing = match self.listings.entry(key(folder)) {
            Entry::Occupied(known) => known.into_mut(),
            Entry::Vacant(free) => free.insert(listing_of(&self.instance.join(folder))?),
        };
        Ok(listing.get(&key(name)).copied())
    }
}

fn listing_of(folder: &Path) -> io::Result<HashMap<String, Held>> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error)
            if matches!(
                error.kind(),
                io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
            ) =>
        {
            return Ok(HashMap::new());
        }
        Err(error) => return Err(error),
    };
    let mut listing = HashMap::new();
    for entry in entries {
        let entry = entry?;
        let kind = entry.file_type()?;
        let held = match (kind.is_dir(), kind.is_file()) {
            (true, _) => Held::Folder,
            (_, true) => Held::File,
            _ => Held::Other,
        };
        listing.insert(key(&entry.file_name().to_string_lossy()), held);
    }
    Ok(listing)
}

fn file_left_in(
    folder: &Path,
    path: &str,
    removed: &HashSet<String>,
) -> io::Result<Option<String>> {
    let mut folders = vec![(folder.to_owned(), format!("{path}/"))];
    while let Some((folder, prefix)) = folders.pop() {
        for entry in std::fs::read_dir(&folder)? {
            let entry = entry?;
            let inside = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if entry.file_type()?.is_dir() {
                folders.push((entry.path(), format!("{inside}/")));
            } else if !removed.contains(&key(&inside)) {
                return Ok(Some(inside));
            }
        }
    }
    Ok(None)
}

/// Clears the folder at `target` when the check of taken places found it holds no file once the release is in, so the file at `path` can move in.
pub(super) async fn make_way(
    path: &str,
    target: &Path,
    emptied: &HashSet<String>,
) -> Result<(), InstallError> {
    if !emptied.contains(&key(path)) {
        return Ok(());
    }
    log::info!(
        "{path} is a folder that holds no file once the release is in, it makes way for a file"
    );
    let folder = target.to_owned();
    blocking(move || remove_empty_folders(&folder).map_err(InstallError::Disk)).await
}

fn remove_empty_folders(folder: &Path) -> io::Result<()> {
    let mut found = vec![folder.to_owned()];
    let mut next = 0;
    while let Some(folder) = found.get(next).cloned() {
        for entry in std::fs::read_dir(&folder)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                found.push(entry.path());
            }
        }
        next += 1;
    }
    for folder in found.iter().rev() {
        std::fs::remove_dir(folder)?;
    }
    Ok(())
}
