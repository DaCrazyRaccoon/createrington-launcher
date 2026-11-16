use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use launcher_api::{PackFile, PackFiles, ProjectSource};

use crate::{
    archive,
    cache::ProjectCache,
    content::{AddedFile, AddedSource},
    download::{is_in_place, Batch, Download},
    error::{InstallError, ManualFile},
    layout::safe_relative,
    marker::InstalledFile,
    pack::{
        content_path, is_launcher_file, is_pack_file, is_pack_override, key, toggled, Manifest,
        PackFileRecord, PackRecord, Swap, DEFAULT_OVERRIDES, MAX_OVERRIDES_BYTES, STAGING_DIR,
    },
    progress::Progress,
};

use super::{
    before, is_there, measure_overrides, named, overrides_of, placed_at, removals_of, served, sha1,
    Before, Custom, Moves, PackPlan, Placed, Rename, Suspected, Wanted,
};

/// Compares a release in a zip of CurseForge's export format with what the launcher put into the instance before: a file with the same CurseForge ID stays, a new one is downloaded, one that is gone is removed. Nothing in the instance changes yet. `release` is the record of the release without its files and overrides, `resolved` says where each listed file comes from: a required file nobody resolved fails the plan, one that ships disabled is skipped, and one no source serves is manual. `repair` is set for a full check: every file is hashed and counted into it, and every override goes back to what the pack ships. What the sources say about the projects of the files goes into `cache`.
#[expect(
    clippy::too_many_arguments,
    reason = "the parts of a release each caller holds separately, a struct would be built for one call"
)]
pub(crate) async fn plan_zip(
    instance: &Path,
    zip: &Path,
    shipped_manifest: Vec<u8>,
    mut manifest: Manifest,
    release: PackRecord,
    resolved: PackFiles,
    repair: Option<&Progress>,
    cache: &ProjectCache,
) -> Result<PackPlan, InstallError> {
    let mut listed = HashSet::new();
    manifest.files.retain(|file| listed.insert(file.file_id));
    cache.remember_files(&resolved).await;
    let resolved: HashMap<u64, PackFile> = resolved
        .files
        .into_iter()
        .map(|file| (file.file_id, file))
        .collect();

    let mut custom = Custom::read(instance).await?;
    if repair.is_some() && !custom.added.choices.is_empty() {
        log::info!(
            "the repair forgets the {} choices about the pack's own files",
            custom.added.choices.len()
        );
        custom.added.choices.clear();
        custom.changed = true;
    }
    let mut paths = HashSet::new();
    let wanted = wanted_files(
        instance,
        &manifest,
        &resolved,
        &release,
        &mut custom,
        &mut paths,
    )
    .await?;
    let custom_gone = take_custom_files(&wanted, &release.version, cache, &mut custom).await;

    let is_release = |record: &PackRecord| {
        record.version == release.version && record.zip_file_id == release.zip_file_id
    };
    let before = before(instance, &release.version, is_release).await?;
    let placed = place_files(instance, wanted, &before, repair, &paths).await;
    custom.note_incoming(&placed.incoming);

    let shipped = shipped_overrides(zip, &manifest, &mut paths).await?;
    let (overrides, recorded) = overrides_of(shipped, &before, repair.is_some());

    let files_before = before.files().filter(|path| is_pack_file(path));
    let overrides_before = before.overrides().filter(|path| is_pack_override(path));
    let candidates = files_before
        .chain(overrides_before)
        .cloned()
        .chain(custom_gone);
    let removals = removals_of(&mut paths, candidates);

    Ok(PackPlan {
        instance: instance.to_owned(),
        archive: zip.to_owned(),
        batch: Batch::new(placed.downloads),
        moves: Moves {
            incoming: placed.incoming,
            renames: placed.renames,
            removals,
        },
        overrides,
        manifest: Some(shipped_manifest),
        manual: placed.manual,
        swap: Swap {
            record: PackRecord {
                files: placed.files,
                overrides: recorded,
                ..release
            },
            replaces: before.bases,
        },
        custom,
    })
}

fn target_path(file: &PackFile, enabled: bool) -> Result<String, InstallError> {
    content_path(file.folder, &file.file_name, enabled)
}

async fn wanted_files<'a>(
    instance: &Path,
    manifest: &Manifest,
    resolved: &'a HashMap<u64, PackFile>,
    release: &PackRecord,
    custom: &mut Custom,
    paths: &mut HashSet<String>,
) -> Result<Vec<Wanted<'a>>, InstallError> {
    let mut wanted = Vec::new();
    let mut missing = Vec::new();
    for listed in &manifest.files {
        let Some(file) = resolved.get(&listed.file_id) else {
            if listed.required {
                log::error!(
                    "nobody could place file {} of pack {}",
                    listed.file_id,
                    release.version
                );
                missing.push(listed.file_id);
            } else {
                log::warn!(
                    "skipping file {}, which ships disabled and which nobody could place",
                    listed.file_id
                );
            }
            continue;
        };
        let project = (ProjectSource::Curseforge, file.project_id.to_string());
        let choice = custom
            .added
            .choice_for(Some(&project), file.file_id)
            .cloned();
        if custom.added.has_removed(&project, file.file_id) {
            log::info!("leaving out {}, which the player deleted", file.file_name);
            continue;
        }
        let enabled = choice
            .as_ref()
            .and_then(|choice| choice.enabled)
            .unwrap_or(listed.required);
        let mut target = InstalledFile {
            path: target_path(file, enabled)?,
            size: file.size,
            sha1: sha1(&file.sha1)?,
        };
        if let Some(replacement) = choice.and_then(|choice| choice.replaced_by) {
            let chosen = InstalledFile {
                path: content_path(file.folder, &replacement.file_name, enabled)?,
                size: replacement.size,
                sha1: replacement.sha1,
            };
            let pack_wins = replacement.pack_file_id != file.file_id
                && replacement
                    .file_id
                    .parse::<u64>()
                    .is_ok_and(|chosen_id| chosen_id <= file.file_id);
            let in_place = is_in_place(&placed_at(instance, &chosen.path, &chosen)).await
                || is_in_place(&placed_at(instance, &toggled(&chosen.path), &chosen)).await;
            if pack_wins {
                log::info!(
                    "release {} ships {} as file {}, which takes the place of the chosen file {}",
                    release.version,
                    file.file_name,
                    file.file_id,
                    replacement.file_id
                );
                custom.replaced.push(crate::pack::Replaced {
                    name: named(file),
                    path: chosen.path.clone(),
                });
            } else if !in_place {
                log::warn!(
                    "the chosen file {} is gone, the pack's file {} takes its place",
                    chosen.path,
                    file.file_name
                );
            } else {
                target = chosen;
            }
            if pack_wins || !in_place {
                custom.added.choose(Some(project), file.file_id, |choice| {
                    choice.replaced_by = None;
                });
                custom.changed = true;
            }
        }
        if !paths.insert(key(&target.path)) {
            log::warn!(
                "{} is listed more than once, the first one is used",
                target.path
            );
            continue;
        }
        wanted.push(Wanted {
            file,
            required: enabled,
            target,
        });
    }

    if !missing.is_empty() {
        return Err(match release.zip_file_id {
            Some(_) => InstallError::Pack,
            None => InstallError::PackFilesUnresolved(
                missing.iter().map(|id| format!("file {id}")).collect(),
            ),
        });
    }
    Ok(wanted)
}

async fn take_custom_files(
    wanted: &[Wanted<'_>],
    version: &str,
    cache: &ProjectCache,
    custom: &mut Custom,
) -> Vec<String> {
    let mut custom_gone = Vec::new();
    if custom.added.files.is_empty() {
        return custom_gone;
    }
    let modrinth_keys: Vec<_> = custom
        .added
        .files
        .iter()
        .map(AddedFile::project_key)
        .filter(|(source, _)| *source == ProjectSource::Modrinth)
        .collect();
    let slugs: HashMap<String, String> = match cache.lookup(modrinth_keys).await {
        Ok(cached) => cached
            .into_iter()
            .map(|cached| (cached.project.slug, cached.project.id))
            .collect(),
        Err(error) => {
            log::warn!("the project cache did not answer: {error}");
            HashMap::new()
        }
    };
    for wanted in wanted {
        let file = wanted.file;
        let same_project = |custom: &AddedFile| match &custom.source {
            AddedSource::Curseforge { project_id, .. } => *project_id == file.project_id,
            AddedSource::Modrinth { .. } => false,
        };
        let same_slug = |custom: &AddedFile| match &custom.source {
            AddedSource::Curseforge { .. } => false,
            AddedSource::Modrinth { project_id, .. } => file
                .project
                .as_ref()
                .and_then(|project| slugs.get(&project.slug))
                .is_some_and(|id| id == project_id),
        };
        let taken: Vec<AddedFile> = custom
            .added
            .files
            .iter()
            .filter(|own| same_project(own) || own.is_at(&wanted.target.path))
            .cloned()
            .collect();
        for own in taken {
            log::info!(
                "release {version} ships {}, the pack's copy takes the place of the player's {}",
                file.file_name,
                own.path
            );
            if !own.is_at(&wanted.target.path) {
                custom_gone.push(own.path.clone());
                custom_gone.push(toggled(&own.path));
            }
            custom.take(&own.path, named(file));
        }
        for own in custom.added.files.iter().filter(|own| same_slug(own)) {
            custom.suspected.push(Suspected {
                custom: own.clone(),
                pack_path: wanted.target.path.clone(),
                pack_incoming: false,
                name: named(file),
            });
        }
    }
    custom_gone
}

async fn place_files(
    instance: &Path,
    wanted: Vec<Wanted<'_>>,
    before: &Before,
    repair: Option<&Progress>,
    paths: &HashSet<String>,
) -> Placed {
    let staging = instance.join(STAGING_DIR);
    if let Some(checked) = repair {
        checked.expect(wanted.iter().map(|file| file.target.size).sum());
        checked.expect_files(wanted.len());
    }
    let mut placed = Placed::default();
    for Wanted {
        file,
        required,
        target,
    } in wanted
    {
        let live = placed_at(instance, &target.path, &target);
        let known = before
            .bases
            .iter()
            .any(|base| base.lists(file.file_id, &target.path));
        let there = is_there(&live, known, repair.is_some()).await;
        if let Some(checked) = repair {
            checked.advance(target.size);
            checked.advance_file();
        }
        if !there {
            let renamed = toggled(&target.path);
            let staged = placed_at(&staging, &target.path, &target);
            if !paths.contains(&key(&renamed))
                && is_in_place(&placed_at(instance, &renamed, &target)).await
            {
                placed.renames.push(Rename {
                    from: renamed,
                    to: target.path.clone(),
                });
            } else if let Some((url, hosts)) = served(file) {
                placed.incoming.push(target.path.clone());
                placed.downloads.push(Download {
                    url: url.clone(),
                    hosts,
                    ..staged
                });
            } else if is_in_place(&staged).await {
                placed.incoming.push(target.path.clone());
            } else if required {
                placed.manual.push(ManualFile {
                    name: file.file_name.clone(),
                    page_url: file.page_url.clone(),
                    folder: file.folder,
                });
            } else {
                continue;
            }
        }
        placed.files.push(PackFileRecord {
            file_id: Some(file.file_id),
            project_id: Some(file.project_id),
            source: file.source.clone(),
            file: target,
        });
    }
    placed
}

async fn shipped_overrides(
    zip: &Path,
    manifest: &Manifest,
    paths: &mut HashSet<String>,
) -> Result<Vec<super::Shipped>, InstallError> {
    let folder = manifest.overrides.as_deref().unwrap_or(DEFAULT_OVERRIDES);
    let prefix = format!("{}/", folder.trim_end_matches('/'));
    let mut shipped = Vec::new();
    for entry in archive::entries(zip).await? {
        let Some(path) = entry.strip_prefix(&prefix).filter(|path| !path.is_empty()) else {
            continue;
        };
        safe_relative(path).ok_or(InstallError::UnsafePath)?;
        if is_launcher_file(path) {
            log::warn!("skipping {path} of the pack: the launcher keeps its own file there");
            continue;
        }
        if !paths.insert(key(path)) {
            log::warn!("skipping {path} of the pack's overrides: the pack lists that file already");
            continue;
        }
        let path = path.to_owned();
        shipped.push((path, entry));
    }
    measure_overrides(zip, &manifest.name, shipped, MAX_OVERRIDES_BYTES).await
}
