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

use super::{is_well_formed, json_list, not_found, Modrinth, SITE};
use crate::{
    error::ContentError,
    requests::if_found,
    shared::{distinct, non_empty, pagination},
};

const LISTING_FRESH_FOR: Duration = Duration::from_secs(5 * 60);
/// How many versions are asked for by ID at once: Modrinth takes them in the query string, which stays short this way.
pub(super) const VERSIONS_BATCH: usize = 100;
const MOST_NAMED_BY_A_VERSION: usize = VERSIONS_BATCH;
const MOST_NAMED_ON_A_PAGE: usize = 3 * VERSIONS_BATCH;

/// The files of one project for one target, as last listed, their dependencies named by version not yet looked up.
pub(super) struct Listing {
    project_id: String,
    target: ContentTarget,
    files: Vec<Listed>,
    listed_at: Instant,
}

/// A file as a version lists it, with the dependencies the version names only by another version.
#[derive(Clone)]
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

/// The file of a version with this SHA-1, whether it is the primary one or not.
pub(super) fn file_carrying<'a>(version: &'a Version, sha1: &str) -> Option<&'a VersionFile> {
    version.files.iter().find(|file| {
        file.hashes
            .sha1
            .as_deref()
            .is_some_and(|own| own.eq_ignore_ascii_case(sha1))
    })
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

impl Modrinth {
    /// One page of a listing, the dependencies of its files alone looked up.
    pub(super) async fn page_of(
        &self,
        listed: &[Listed],
        page: ContentPage,
    ) -> Result<ContentFiles, ContentError> {
        let page = page.clamped();
        let offset = usize::try_from(page.offset()).unwrap_or(usize::MAX);
        let shown = listed
            .iter()
            .skip(offset)
            .take(page.limit as usize)
            .cloned()
            .collect();
        Ok(ContentFiles {
            files: self.with_dependencies(shown, MOST_NAMED_ON_A_PAGE).await?,
            pagination: pagination(page.page, page.limit, listed.len() as u64),
        })
    }

    /// The version with this ID, `NotFound` when Modrinth does not know it.
    pub(super) async fn version(&self, id: &str) -> Result<Version, ContentError> {
        if !is_well_formed(id) {
            return Err(not_found());
        }
        self.requests.get(&format!("/version/{id}"), &[]).await
    }

    /// One listed file, as `with_dependencies` answers it.
    pub(super) async fn with_its_dependencies(
        &self,
        listed: Listed,
    ) -> Result<ContentFile, ContentError> {
        self.with_dependencies(vec![listed], usize::MAX)
            .await?
            .pop()
            .ok_or_else(not_found)
    }

    /// Fills in the dependencies a version named only by another version, by asking for those versions' projects `VERSIONS_BATCH` at a time. One whose version is gone is left out and logged. So is every one a version names past its first `MOST_NAMED_BY_A_VERSION`, so that one version costs one request at most, and every one past the first `most_named` of the whole call, which a page of one project's files sets and a caller that brings its own files leaves at `usize::MAX`.
    pub(super) async fn with_dependencies(
        &self,
        mut listed: Vec<Listed>,
        most_named: usize,
    ) -> Result<Vec<ContentFile>, ContentError> {
        for entry in &mut listed {
            if entry.by_version.len() > MOST_NAMED_BY_A_VERSION {
                log::warn!(
                    "the version {} names {} dependencies by version, the first {MOST_NAMED_BY_A_VERSION} are looked up and the rest left out",
                    entry.file.id,
                    entry.by_version.len()
                );
                entry.by_version.truncate(MOST_NAMED_BY_A_VERSION);
            }
        }
        let by_version = listed.iter().flat_map(|entry| &entry.by_version);
        let named = distinct(by_version.map(|(version_id, _)| version_id.clone()));
        let well_formed: Vec<&String> = named
            .iter()
            .filter(|version_id| is_well_formed(version_id))
            .collect();
        if well_formed.len() > most_named {
            log::warn!(
                "{} dependencies are named by version, the first {most_named} are looked up and the rest left out",
                well_formed.len()
            );
        }
        let asked: Vec<String> = well_formed.into_iter().take(most_named).cloned().collect();
        let mut projects: HashMap<String, String> = HashMap::new();
        for chunk in asked.chunks(VERSIONS_BATCH) {
            let ids = [("ids", json_list(chunk))];
            let versions: Vec<Version> =
                if_found(self.requests.get("/versions", &ids).await)?.unwrap_or_default();
            projects.extend(
                versions
                    .into_iter()
                    .map(|version| (version.id, version.project_id)),
            );
        }
        for version_id in &asked {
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
    ) -> Option<Vec<Listed>> {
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
        files: &[Listed],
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
