use std::{collections::HashSet, path::Path};

use crate::{
    content::AddedFile,
    download::{is_in_place, Batch, Download},
    error::InstallError,
    pack::{
        file_name, is_pack_override, key, toggled, world_of, PackFileRecord, Swap, STAGING_DIR,
    },
    progress::Progress,
};

use super::{
    before, expect_checks, has_size, is_new_world, is_placed, new_worlds, overrides_of, placed_at,
    removals_of, unlisted, Before, Custom, ListedFile, Listing, Moves, PackPlan, Placed, Rename,
};

/// Compares a release that names its files by path and hash with what the launcher put into the instance before, as `plan_release` does for a release the app announces: a file in place with its hash stays, a new one is downloaded, and one that is gone is removed. Nothing in the instance changes yet. A file the player switched off stays off, also when the release changes it, unless `repair` is set, which also hashes every file and counts it into the progress and puts every override back. A listed file or an override inside a world (`world_of`) comes in with the world when the instance has none by that name, and is left out when it has one: such a listed file is not in the record. A file of the player's at a listed path makes way for the pack's and is told in the outcome.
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
    let shipped_paths = overrides.iter().map(|file| file.path.as_str());
    let listed_paths = wanted.iter().map(|file| file.file.path.as_str());
    let worlds = new_worlds(instance, listed_paths.chain(shipped_paths)).await;
    let (in_worlds, wanted): (Vec<_>, Vec<_>) = wanted
        .into_iter()
        .partition(|file| world_of(&file.file.path).is_some());
    let mut placed = place_files(instance, wanted, &before, repair, &mut paths).await;
    let in_new_worlds: Vec<ListedFile> = in_worlds
        .into_iter()
        .filter(|file| world_of(&file.file.path).is_some_and(|world| is_new_world(world, &worlds)))
        .collect();
    let listed_in_worlds = in_new_worlds
        .iter()
        .map(|file| file.file.path.clone())
        .collect();
    placed
        .downloads
        .extend(staged_downloads(instance, in_new_worlds));
    record.files.extend(placed.files);

    let shipped = unlisted(overrides, |file| file.path.as_str(), &mut paths);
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
            worlds,
            listed_in_worlds,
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

fn staged_downloads(instance: &Path, files: Vec<ListedFile>) -> Vec<Download> {
    let staging = instance.join(STAGING_DIR);
    files
        .into_iter()
        .map(|ListedFile { file, url, hosts }| Download {
            url,
            hosts,
            ..placed_at(&staging, &file.path, &file)
        })
        .collect()
}

async fn place_files(
    instance: &Path,
    wanted: Vec<ListedFile>,
    before: &Before,
    repair: Option<&Progress>,
    paths: &mut HashSet<String>,
) -> Placed {
    let staging = instance.join(STAGING_DIR);
    expect_checks(repair, wanted.iter().map(|file| &file.file));
    let mut placed = Placed::default();
    for ListedFile { file, url, hosts } in wanted {
        let mut target = file;
        let known = before
            .bases
            .iter()
            .any(|base| base.holds(&target.path, target.sha1));
        if !is_placed(instance, &target, known, repair).await {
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
