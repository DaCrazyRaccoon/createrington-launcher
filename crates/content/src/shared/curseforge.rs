use std::collections::HashMap;

use launcher_api::{
    ContentKind, ContentLoader, ContentProjectDetails, ContentTarget, FingerprintMatch, LatestFile,
    Project, ProjectSource, ReleaseLevel,
};

use super::{distinct, non_empty};
use crate::{
    error::ContentError,
    source::{
        HashedFile, IdentifiedFile, InstalledContent, NewestFile, ProjectDetails, ProjectLinks,
    },
};

/// A CurseForge ID is a positive number. Anything else names nothing there.
pub(crate) fn id_of(id: &str) -> Option<u64> {
    id.parse().ok().filter(|id| *id > 0)
}

/// The IDs among these that can name something on CurseForge, each once, in the order asked.
pub(crate) fn ids_of(ids: &[&str]) -> Vec<u64> {
    distinct(ids.iter().filter_map(|id| id_of(id)))
}

/// The fingerprints of these files, each once, in the order asked.
pub(crate) fn fingerprints_of(files: &[HashedFile]) -> Vec<u32> {
    distinct(files.iter().map(|file| file.fingerprint))
}

pub(crate) fn not_found() -> ContentError {
    ContentError::NotFound {
        site: ProjectSource::Curseforge,
    }
}

/// A project in full as the launcher shows it. CurseForge names no followers, no license and no Discord, and a blank description or link is none.
pub(crate) fn details_of(found: ContentProjectDetails) -> ProjectDetails {
    ProjectDetails {
        project: found.project,
        description: non_empty(found.description),
        downloads: found.downloads,
        followers: None,
        categories: found.categories,
        license: None,
        links: ProjectLinks {
            source: non_empty(found.links.source),
            issues: non_empty(found.links.issues),
            wiki: non_empty(found.links.wiki),
            discord: None,
        },
        created_at: found.created_at,
        updated_at: found.updated_at,
        gallery: found.gallery,
    }
}

/// The newest file by ID among the project's `latest_files` that fits the target and is finished enough for `level`, for content of this kind. A mod fits by the target's own loader first, like `files` asks: a file for the next loader it loads is taken only when the project lists none for its own. `None` when the project lists nothing fitting, as a Modrinth project never lists anything.
pub fn latest_fitting<'a>(
    project: &'a Project,
    kind: &ContentKind,
    target: &ContentTarget,
    level: ReleaseLevel,
) -> Option<&'a LatestFile> {
    let loaders: Vec<Option<ContentLoader>> = match &target.loader {
        Some(loader) if *kind == ContentKind::Mod => loader.loads().into_iter().map(Some).collect(),
        _ => vec![None],
    };
    let newest_for = |loader: &Option<ContentLoader>| {
        project
            .latest_files
            .iter()
            .filter(|latest| {
                target
                    .minecraft_version
                    .as_ref()
                    .is_none_or(|version| latest.game_version == *version)
            })
            .filter(|latest| loader.is_none() || latest.loader == *loader)
            .filter(|latest| level.admits(&latest.release_type))
            .filter_map(|latest| Some((id_of(&latest.file_id)?, latest)))
            .max_by_key(|(id, _)| *id)
            .map(|(_, latest)| latest)
    };
    loaders.iter().find_map(newest_for)
}

/// For each installed file whose project lists a newer file that fits the target and the level, that file: the newest by ID among the project's `latest_files`, when it is newer than the installed one.
pub(crate) fn newest_of(
    projects: &[Project],
    installed: &[InstalledContent],
    target: &ContentTarget,
    level: ReleaseLevel,
) -> Vec<NewestFile> {
    let by_id: HashMap<&str, &Project> = projects
        .iter()
        .map(|project| (project.id.as_str(), project))
        .collect();
    let mut newest = Vec::new();
    for file in installed {
        let Some(project) = by_id.get(file.project_id.as_str()) else {
            continue;
        };
        let Some(latest) = latest_fitting(project, &file.kind, target, level) else {
            continue;
        };
        let Some(id) = id_of(&latest.file_id) else {
            continue;
        };
        if id_of(&file.file_id).is_some_and(|installed| installed >= id) {
            continue;
        }
        newest.push(NewestFile {
            project_id: file.project_id.clone(),
            installed_id: file.file_id.clone(),
            file_id: latest.file_id.clone(),
            file_name: latest.file_name.clone(),
            version: None,
        });
    }
    newest
}

/// A fingerprint is 32 bits, so a match is taken only when the file's SHA-1 is the one CurseForge publishes for the matched file.
pub(crate) fn identified_of(
    files: &[HashedFile],
    matches: &[FingerprintMatch],
) -> Vec<IdentifiedFile> {
    files
        .iter()
        .filter_map(|file| {
            let mut same_fingerprint = matches
                .iter()
                .filter(|found| found.fingerprint == file.fingerprint)
                .peekable();
            let other = same_fingerprint
                .peek()
                .map(|found| found.file.file_name.clone());
            let Some(found) =
                same_fingerprint.find(|found| found.file.sha1.eq_ignore_ascii_case(&file.sha1))
            else {
                if let Some(other) = other {
                    log::info!(
                        "a file with the fingerprint of {other} is not that file by its hash, left alone"
                    );
                }
                return None;
            };
            Some(IdentifiedFile {
                sha1: file.sha1.clone(),
                project: found.project.clone(),
                file: found.file.clone(),
                version: None,
            })
        })
        .collect()
}
