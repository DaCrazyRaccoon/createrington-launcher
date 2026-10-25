use std::{collections::HashSet, path::Path};

use crate::{
    content::AddedFile,
    download::{is_in_place, Batch, Download},
    error::InstallError,
    pack::{file_name, is_pack_override, key, toggled, PackFileRecord, Swap, STAGING_DIR},
    progress::Progress,
};

use super::{
    before, has_size, is_there, overrides_of, placed_at, removals_of, Before, Custom, ListedFile,
    Listing, Moves, PackPlan, Placed, Rename, Shipped,
};

/// Compares a release that names its files by path and hash with what the launcher put into the instance before, as `plan_release` does for a release the app announces: a file in place with its hash stays, a new one is downloaded, and one that is gone is removed. Nothing in the instance changes yet. A file the player switched off stays off, also when the release changes it, unless `repair` is set, which also hashes every file and counts it into the progress and puts every override back. A file of the player's at a listed path makes way for the pack's and is told in the outcome.
pub(crate) async fn plan_listed(
    instance: &Path,
    listing: Listing,
    repair: Option<&Progress>,
) -> Result<PackPlan, InstallError> {
    let Listing {
        mut record,
        archive,
        files,
        overrides,
    } = listing;
    let mut custom = Custom::read(instance).await?;
    let mut paths = HashSet::new();
    let wanted = wanted_files(files, &record.version, &mut custom, &mut paths);

    let version = record.version.clone();
    let before = before(instance, &version, |installed| {
        installed.version == version && installed.zip_file_id.is_none()
    })
    .await?;
    let placed = place_files(instance, wanted, &before, repair, &mut paths).await;
    record.files.extend(placed.files);

    let shipped = listed_overrides(overrides, &mut paths);
    let (overrides, recorded) = overrides_of(shipped, &before, repair.is_some());
    record.overrides.extend(recorded);

    let candidates = before
        .files()
        .chain(before.overrides())
        .filter(|path| is_pack_override(path))
        .cloned();
    let removals = removals_of(&mut paths, candidates);

    Ok(PackPlan {
        instance: instance.to_owned(),
        archive,
        batch: Batch::new(placed.downloads),
        moves: Moves {
            incoming: placed.incoming,
            renames: placed.renames,
            removals,
        },
        overrides,
        manifest: None,
        manual: Vec::new(),
        swap: Swap {
            record,
            replaces: before.bases,
        },
        custom,
    })
}

/// The listed files as the release wants them, each path once. A file of the player's at a listed path makes way for the pack's copy and is told in the outcome. `paths` takes the listed paths.
fn wanted_files(
    files: Vec<ListedFile>,
    version: &str,
    custom: &mut Custom,
    paths: &mut HashSet<String>,
) -> Vec<ListedFile> {
    let mut wanted = Vec::new();
    for file in files {
        if !paths.insert(key(&file.file.path)) {
            log::warn!(
                "{} is listed more than once, the first one is used",
                file.file.path
            );
            continue;
        }
        let taken: Vec<AddedFile> = custom
            .added
            .files
            .iter()
            .filter(|own| own.is_at(&file.file.path))
            .cloned()
            .collect();
        for own in taken {
            log::info!(
                "release {version} ships {}, the pack's copy takes the place of the player's {}",
                file.file.path,
                own.path
            );
            custom.take(&own.path, file_name(&file.file.path));
        }
        wanted.push(file);
    }
    wanted
}

/// Decides for each listed file where it comes from: one in place with its hash stays, and so does one the player switched off, under its switched off name, unless `repair` puts it back under its listed name; the rest are downloaded, a file that was switched off before straight to its switched off name. With `repair`, every file is hashed and counted into it. `paths` takes the switched off names the release keeps.
async fn place_files(
    instance: &Path,
    wanted: Vec<ListedFile>,
    before: &Before,
    repair: Option<&Progress>,
    paths: &mut HashSet<String>,
) -> Placed {
    let staging = instance.join(STAGING_DIR);
    if let Some(checked) = repair {
        checked.expect(wanted.iter().map(|file| file.file.size).sum());
        checked.expect_files(wanted.len());
    }
    let mut placed = Placed::default();
    for ListedFile { file, url, hosts } in wanted {
        let mut target = file;
        let live = placed_at(instance, &target.path, &target);
        let known = before
            .bases
            .iter()
            .any(|base| base.holds(&target.path, target.sha1));
        let there = is_there(&live, known, repair.is_some()).await;
        if let Some(checked) = repair {
            checked.advance(target.size);
            checked.advance_file();
        }
        if !there {
            let off = toggled(&target.path);
            let off_free = !paths.contains(&key(&off));
            let was_off = off_free
                && repair.is_none()
                && before
                    .bases
                    .iter()
                    .any(|base| base.files.iter().any(|file| file.file.path == off));
            let known_off = before
                .bases
                .iter()
                .any(|base| base.holds(&off, target.sha1));
            let switched_off = off_free
                && if known_off && repair.is_none() {
                    has_size(&instance.join(&off), target.size).await
                } else {
                    is_in_place(&placed_at(instance, &off, &target)).await
                };
            if switched_off && repair.is_none() {
                paths.insert(key(&off));
                target.path = off;
            } else if switched_off {
                placed.renames.push(Rename {
                    from: off,
                    to: target.path.clone(),
                });
            } else {
                if was_off {
                    paths.insert(key(&off));
                    target.path = off;
                }
                placed.incoming.push(target.path.clone());
                placed.downloads.push(Download {
                    url,
                    hosts,
                    ..placed_at(&staging, &target.path, &target)
                });
            }
        }
        placed.files.push(PackFileRecord {
            file_id: None,
            project_id: None,
            source: None,
            file: target,
        });
    }
    placed
}

/// The overrides the pack ships that it does not list already. `paths` takes their paths.
fn listed_overrides(overrides: Vec<Shipped>, paths: &mut HashSet<String>) -> Vec<Shipped> {
    let mut shipped = Vec::new();
    for file in overrides {
        if !paths.insert(key(&file.path)) {
            log::warn!(
                "skipping {} of the pack's overrides: the pack lists that file already",
                file.path
            );
            continue;
        }
        shipped.push(file);
    }
    shipped
}
