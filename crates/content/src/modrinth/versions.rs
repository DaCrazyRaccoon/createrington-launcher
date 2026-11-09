use std::{
    collections::HashMap,
    sync::PoisonError,
    time::{Duration, Instant},
};

use launcher_api::{
    ContentDependency, ContentDownload, ContentFile, ContentFiles, ContentLoader, ContentPage,
    ContentTarget, PackFileSource, ProjectSource, ReleaseType,
};
use serde::Deserialize;

use super::{json_list, non_empty, pagination, well_formed, Modrinth, SITE};
use crate::error::ContentError;

/// Modrinth lists a project's versions all at once, so the last listing is kept this long for the pages after the first.
const LISTING_FRESH_FOR: Duration = Duration::from_secs(5 * 60);
/// How many versions are asked for by ID at once: Modrinth takes them in the query string, which stays short this way.
pub(super) const VERSIONS_BATCH: usize = 100;

/// The files of one project for one target, as last listed.
pub(super) struct Listing {
    project_id: String,
    target: ContentTarget,
    files: Vec<ContentFile>,
    listed_at: Instant,
}

/// A file as a version lists it, with the dependencies the version names only by another version.
pub(super) struct Listed {
    pub(super) file: ContentFile,
    by_version: Vec<(String, bool)>,
}

#[derive(Deserialize)]
pub(super) struct Version {
    pub(super) id: String,
    pub(super) project_id: String,
    pub(super) name: String,
    #[serde(default)]
    pub(super) version_number: Option<String>,
    pub(super) version_type: String,
    pub(super) date_published: Option<String>,
    pub(super) downloads: Option<u64>,
    pub(super) changelog: Option<String>,
    #[serde(default)]
    pub(super) game_versions: Vec<String>,
    #[serde(default)]
    pub(super) loaders: Vec<String>,
    #[serde(default)]
    pub(super) files: Vec<VersionFile>,
    #[serde(default)]
    pub(super) dependencies: Vec<Dependency>,
}

#[derive(Clone, Deserialize)]
pub(super) struct VersionFile {
    pub(super) hashes: Hashes,
    pub(super) url: String,
    pub(super) filename: String,
    #[serde(default)]
    pub(super) primary: bool,
    pub(super) size: u64,
}

#[derive(Clone, Deserialize)]
pub(super) struct Hashes {
    pub(super) sha1: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Dependency {
    project_id: Option<String>,
    version_id: Option<String>,
    dependency_type: String,
}

/// The file a version stands for: the one marked primary, else the first.
pub(super) fn primary_file(version: &Version) -> Option<&VersionFile> {
    version
        .files
        .iter()
        .find(|file| file.primary)
        .or_else(|| version.files.first())
}

/// `None` for a version without a usable file.
pub(super) fn file_of(version: Version) -> Option<Listed> {
    let file = primary_file(&version)?.clone();
    listed_of(version, file)
}

/// The version as one of its files, `None` when that file has no SHA-1.
pub(super) fn listed_of(version: Version, file: VersionFile) -> Option<Listed> {
    let sha1 = file.hashes.sha1.clone()?;
    let mut dependencies = Vec::new();
    let mut by_version = Vec::new();
    for dependency in version.dependencies {
        let required = match dependency.dependency_type.as_str() {
            "required" => true,
            "optional" => false,
            _ => continue,
        };
        match (dependency.project_id, dependency.version_id) {
            (Some(project_id), _) => dependencies.push(ContentDependency {
                source: ProjectSource::Modrinth,
                project_id,
                required,
            }),
            (None, Some(version_id)) => by_version.push((version_id, required)),
            (None, None) => {}
        }
    }
    let file = ContentFile {
        source: ProjectSource::Modrinth,
        page_url: format!(
            "{SITE}/project/{}/version/{}",
            version.project_id, version.id
        ),
        project_id: version.project_id,
        id: version.id,
        file_name: file.filename.clone(),
        size: file.size,
        sha1,
        download: ContentDownload {
            served_by: PackFileSource::Modrinth,
            url: Some(file.url.clone()),
        },
        display_name: version.name,
        version: non_empty(version.version_number),
        release_type: ReleaseType::named(&version.version_type),
        published_at: version.date_published,
        game_versions: version.game_versions,
        loaders: version
            .loaders
            .iter()
            .map(|loader| ContentLoader::named(loader))
            .collect(),
        dependencies,
        downloads: version.downloads,
        changelog: non_empty(version.changelog),
    };
    Some(Listed { file, by_version })
}

pub(super) fn page_of(files: &[ContentFile], page: ContentPage) -> ContentFiles {
    let page = page.clamped();
    let offset = usize::try_from(page.offset()).unwrap_or(usize::MAX);
    ContentFiles {
        files: files
            .iter()
            .skip(offset)
            .take(page.limit as usize)
            .cloned()
            .collect(),
        pagination: pagination(page.page, page.limit, files.len() as u64),
    }
}

impl Modrinth {
    /// Fills in the dependencies a version named only by another version, by asking for those versions' projects in one batch. One whose version is gone is left out and logged.
    pub(super) async fn with_dependencies(
        &self,
        listed: Vec<Listed>,
    ) -> Result<Vec<ContentFile>, ContentError> {
        let mut named: Vec<String> = Vec::new();
        for (version_id, _) in listed.iter().flat_map(|entry| &entry.by_version) {
            if !named.contains(version_id) {
                named.push(version_id.clone());
            }
        }
        let asked: Vec<String> = named
            .iter()
            .filter(|version_id| well_formed(version_id))
            .cloned()
            .collect();
        let mut projects: HashMap<String, String> = HashMap::new();
        for chunk in asked.chunks(VERSIONS_BATCH) {
            let versions: Vec<Version> =
                match self.get("/versions", &[("ids", json_list(chunk))]).await {
                    Ok(versions) => versions,
                    Err(ContentError::NotFound { .. }) => Vec::new(),
                    Err(error) => return Err(error),
                };
            projects.extend(
                versions
                    .into_iter()
                    .map(|version| (version.id, version.project_id)),
            );
        }
        for version_id in &named {
            if !projects.contains_key(version_id) {
                log::warn!("a dependency named by the version {version_id} is gone from Modrinth and is left out");
            }
        }
        Ok(listed
            .into_iter()
            .map(|mut entry| {
                for (version_id, required) in entry.by_version {
                    let Some(project_id) = projects.get(&version_id) else {
                        continue;
                    };
                    if entry
                        .file
                        .dependencies
                        .iter()
                        .any(|dependency| dependency.project_id == *project_id)
                    {
                        continue;
                    }
                    entry.file.dependencies.push(ContentDependency {
                        source: ProjectSource::Modrinth,
                        project_id: project_id.clone(),
                        required,
                    });
                }
                entry.file
            })
            .collect())
    }

    pub(super) fn remembered_listing(
        &self,
        project_id: &str,
        target: &ContentTarget,
    ) -> Option<Vec<ContentFile>> {
        let listing = self.listing.lock().unwrap_or_else(PoisonError::into_inner);
        listing
            .as_ref()
            .filter(|listing| {
                listing.project_id == project_id
                    && listing.target == *target
                    && listing.listed_at.elapsed() < LISTING_FRESH_FOR
            })
            .map(|listing| listing.files.clone())
    }

    pub(super) fn remember_listing(
        &self,
        project_id: &str,
        target: &ContentTarget,
        files: &[ContentFile],
    ) {
        let listing = Listing {
            project_id: project_id.to_owned(),
            target: target.clone(),
            files: files.to_vec(),
            listed_at: Instant::now(),
        };
        *self.listing.lock().unwrap_or_else(PoisonError::into_inner) = Some(listing);
    }
}
