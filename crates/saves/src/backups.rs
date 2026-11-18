use std::{
    collections::HashMap,
    fs, io,
    path::{Path, PathBuf},
    sync::{Mutex, PoisonError},
};

use launcher_core::files::{is_plain_name, modified_at};

use crate::{files, Backup, KnownBackup, SavesError, AUTO_SUFFIX, ZIP};

pub(crate) fn is_zip(file: &str) -> bool {
    file.to_ascii_lowercase().ends_with(ZIP)
}

fn is_automatic(file: &str, folder: &str) -> bool {
    let named = file
        .len()
        .checked_sub(AUTO_SUFFIX.len())
        .and_then(|at| file.split_at_checked(at))
        .filter(|(_, ending)| ending.eq_ignore_ascii_case(AUTO_SUFFIX));
    let Some((stem, _)) = named else {
        return false;
    };
    [stem, without_count(stem)].iter().any(|stem| {
        stem.strip_suffix(folder)
            .is_some_and(|date| date.ends_with('_'))
    })
}

fn without_count(stem: &str) -> &str {
    stem.strip_suffix(')')
        .and_then(|counted| counted.rsplit_once(" ("))
        .filter(|(_, count)| !count.is_empty() && count.bytes().all(|byte| byte.is_ascii_digit()))
        .map_or(stem, |(name, _)| name)
}

pub(crate) fn stamp_now() -> String {
    jiff::ZonedDateTime::now()
        .strftime("%Y-%m-%d_%H-%M-%S")
        .to_string()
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
            if !is_zip(&file) || !is_plain_name(&file) || !entry.file_type().ok()?.is_file() {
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
    let automatic = layout
        .as_ref()
        .and_then(|layout| layout.folder.as_deref())
        .is_some_and(|folder| is_automatic(&file, folder));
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
        automatic,
        file,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_name_the_launcher_gives_a_backup_of_that_world_is_automatic() {
        for (file, folder) in [
            ("2026-11-15_10-00-00_Base.auto.zip", "Base"),
            ("2026-11-15_10-00-00_Base (1).auto.zip", "Base"),
            ("2026-11-15_10-00-00_Base (1).auto.zip", "Base (1)"),
            ("2026-11-15_10-00-00_Base (1) (2).auto.zip", "Base (1)"),
            ("2026-11-15_10-00-00_Base.auto.auto.zip", "Base.auto"),
            ("2026-11-15_10-00-00_Base.AUTO.ZIP", "Base"),
            ("2026-11-15_10-00-00_Žula.auto.zip", "Žula"),
        ] {
            assert!(is_automatic(file, folder), "{file} of {folder}");
        }
        for (file, folder) in [
            ("2026-11-15_10-00-00_Base.zip", "Base"),
            ("2026-11-15_10-00-00_Base.auto.zip", "Base.auto"),
            ("2026-11-15_10-00-00_Base.auto (1).zip", "Base.auto"),
            ("2026-11-15_10-00-00_Base.auto.zip", "Other"),
            ("2026-11-15_10-00-00_Base (x).auto.zip", "Base"),
            ("Base.auto.zip", "Base"),
            (".auto.zip", ""),
            ("auto.zip", "Base"),
            ("Ž.zip", "Base"),
        ] {
            assert!(!is_automatic(file, folder), "{file} of {folder}");
        }
    }
}
