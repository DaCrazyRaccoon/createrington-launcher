use std::path::Path;

use launcher_api::PackFolder;
use tokio::fs;

use crate::{
    content::ContentEntry,
    download::move_into_place,
    error::InstallError,
    manage::is_gone,
    pack::{content_path, key, toggled},
};

/// Empties the folder content waits in before it is moved into its place. One that is not there is empty.
pub(crate) async fn clear_content_staging(staging: &Path) -> Result<(), InstallError> {
    match fs::remove_dir_all(staging).await {
        Ok(()) => Ok(()),
        Err(error) if is_gone(&error) => Ok(()),
        Err(error) => Err(InstallError::Disk(error)),
    }
}

/// Where a file called `file_name` goes in `folder` of the instance: switched on, or as the entry it replaces is switched. `ContentConflict` when another entry than the replaced one holds that place, switched on or off.
pub(crate) async fn free_path(
    instance: &Path,
    folder: PackFolder,
    file_name: &str,
    replaced: Option<&ContentEntry>,
) -> Result<String, InstallError> {
    let enabled = replaced.is_none_or(|entry| entry.enabled);
    let path = content_path(folder, file_name, enabled)?;
    let same_place = replaced.is_some_and(|entry| key(&entry.path) == key(&path));
    let taken = fs::try_exists(instance.join(&path)).await.unwrap_or(false)
        || fs::try_exists(instance.join(toggled(&path)))
            .await
            .unwrap_or(false);
    match taken && !same_place {
        true => Err(InstallError::ContentConflict),
        false => Ok(path),
    }
}

/// Moves `staged` to `path` in the instance, then takes the entry it replaces out. The new file goes in first (a rename over the same path replaces it), so a move that fails leaves the instance as it was, and a replaced entry that cannot be removed takes the new file back out. The record is the caller's to change.
pub(crate) async fn swap_in(
    instance: &Path,
    staged: &Path,
    folder: PackFolder,
    path: &str,
    replaced: Option<&ContentEntry>,
) -> Result<(), InstallError> {
    let target = instance.join(path);
    fs::create_dir_all(instance.join(folder.name()))
        .await
        .map_err(InstallError::Disk)?;
    move_into_place(staged, &target)
        .await
        .map_err(InstallError::Disk)?;
    let Some(entry) = replaced.filter(|entry| key(&entry.path) != key(path)) else {
        return Ok(());
    };
    match fs::remove_file(instance.join(&entry.path)).await {
        Ok(()) => Ok(()),
        Err(error) if is_gone(&error) => Ok(()),
        Err(error) => {
            log::warn!(
                "{} could not be removed, taking {path} back out: {error}",
                entry.path
            );
            if let Err(undo) = fs::remove_file(&target).await {
                log::warn!("{path} stays: {undo}");
            }
            Err(InstallError::Disk(error))
        }
    }
}
