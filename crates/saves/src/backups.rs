use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use crate::{files, modified_at, Backup, KnownBackup, SavesError, AUTO_SUFFIX, ZIP};

pub(crate) fn is_zip(file: &str) -> bool {
    file.to_ascii_lowercase().ends_with(ZIP)
}

fn is_automatic(file: &str) -> bool {
    file.to_ascii_lowercase().ends_with(AUTO_SUFFIX)
}

pub(crate) fn stamp_now() -> String {
    chrono::Local::now().format("%Y-%m-%d_%H-%M-%S").to_string()
}

pub(crate) fn zip_into(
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

pub(crate) fn prune(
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

pub(crate) fn backups_in(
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
