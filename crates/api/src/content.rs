use std::{future::Future, time::Duration};

use reqwest::Url;
use serde::{Deserialize, Serialize};

use crate::{error::ApiError, pack::PackFolder};

mod files;
mod projects;
mod search;

pub use files::{
    ContentDependency, ContentDownload, ContentFile, ContentFileBatch, ContentFiles,
    ContentFingerprints, FingerprintMatch,
};
pub use projects::{ContentLinks, ContentProjectDetails, ContentProjects};
pub use search::{
    ContentAge, ContentCategory, ContentEnvironment, ContentFilters, ContentQuery, ContentSearch,
    ContentSort, ProjectHit,
};

const SEARCH_PATH: &str = "/api/launcher/content/search";
const PROJECTS_PATH: &str = "/api/launcher/content/projects";
const FILES_PATH: &str = "/api/launcher/content/files";
const FINGERPRINTS_PATH: &str = "/api/launcher/content/fingerprints";
const CATEGORIES_PATH: &str = "/api/launcher/content/categories";
/// A lookup on CurseForge behind the app can take a while when CurseForge is slow.
const CONTENT_TIMEOUT: Duration = Duration::from_secs(20);

/// How many results a page of content holds when the caller does not say.
pub const CONTENT_PAGE_SIZE: u32 = 20;
/// The most results a page of content can hold.
pub const CONTENT_MAX_PAGE_SIZE: u32 = 50;
/// The most projects one lookup by ID may ask for.
pub const CONTENT_PROJECTS_MAX: usize = 100;
/// The most fingerprints one lookup may ask about.
pub const CONTENT_FINGERPRINTS_MAX: usize = 1000;
/// The most files one lookup by ID may ask for.
pub const CONTENT_FILES_MAX: usize = 1000;
/// The most categories one search may narrow to, CurseForge's own limit.
pub const CONTENT_CATEGORIES_MAX: usize = 10;

/// What a project is. A kind this launcher does not know is kept by its name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum ContentKind {
    Mod,
    Resourcepack,
    Shader,
    /// A whole pack, which becomes an instance of its own rather than content of one.
    Modpack,
    #[serde(untagged)]
    Other(String),
}

impl ContentKind {
    pub fn name(&self) -> &str {
        match self {
            Self::Mod => "mod",
            Self::Resourcepack => "resourcepack",
            Self::Shader => "shader",
            Self::Modpack => "modpack",
            Self::Other(name) => name,
        }
    }

    pub fn named(name: &str) -> Self {
        match name {
            "mod" => Self::Mod,
            "resourcepack" => Self::Resourcepack,
            "shader" => Self::Shader,
            "modpack" => Self::Modpack,
            other => Self::Other(other.to_owned()),
        }
    }

    /// The folder of the game that holds content of this kind. `None` for a kind this launcher does not place in a folder.
    pub fn folder(&self) -> Option<PackFolder> {
        match self {
            Self::Mod => Some(PackFolder::Mods),
            Self::Resourcepack => Some(PackFolder::Resourcepacks),
            Self::Shader => Some(PackFolder::Shaderpacks),
            Self::Modpack | Self::Other(_) => None,
        }
    }

    /// Whether a file of this kind is made for one mod loader: a resource pack or a shader runs on any.
    pub fn has_loader(&self) -> bool {
        matches!(self, Self::Mod | Self::Modpack)
    }
}

/// A mod loader as a content site names it. A loader this launcher does not know is kept by its name.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum ContentLoader {
    Neoforge,
    Forge,
    Fabric,
    Quilt,
    #[serde(untagged)]
    Other(String),
}

impl ContentLoader {
    pub fn name(&self) -> &str {
        match self {
            Self::Neoforge => "neoforge",
            Self::Forge => "forge",
            Self::Fabric => "fabric",
            Self::Quilt => "quilt",
            Self::Other(name) => name,
        }
    }

    pub fn named(name: &str) -> Self {
        match name {
            "neoforge" => Self::Neoforge,
            "forge" => Self::Forge,
            "fabric" => Self::Fabric,
            "quilt" => Self::Quilt,
            other => Self::Other(other.to_owned()),
        }
    }

    /// The loaders whose mods run on this one: its own, and Fabric's on Quilt, which loads Fabric mods too.
    pub fn loads(&self) -> Vec<ContentLoader> {
        match self {
            Self::Quilt => vec![Self::Quilt, Self::Fabric],
            other => vec![other.clone()],
        }
    }
}

/// How finished a file is, as its author marked it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum ReleaseType {
    Release,
    Beta,
    Alpha,
    #[serde(untagged)]
    Other(String),
}

impl ReleaseType {
    pub(crate) fn release() -> Self {
        Self::Release
    }

    pub fn named(name: &str) -> Self {
        match name {
            "release" => Self::Release,
            "beta" => Self::Beta,
            "alpha" => Self::Alpha,
            other => Self::Other(other.to_owned()),
        }
    }
}

/// The least finished files that count as a project's newest: releases only, betas too, or alphas too. Travels as `release`, `beta` or `alpha`. Everything counts until chosen otherwise.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum ReleaseLevel {
    Release,
    Beta,
    #[default]
    Alpha,
}

impl ReleaseLevel {
    /// Whether a file marked `release_type` counts at this level. A mark neither site names counts only when everything does.
    pub fn admits(self, release_type: &ReleaseType) -> bool {
        matches!(
            (self, release_type),
            (_, ReleaseType::Release)
                | (Self::Beta | Self::Alpha, ReleaseType::Beta)
                | (Self::Alpha, _)
        )
    }

    /// The release types that count at this level, as the sites name them.
    pub fn names(self) -> &'static [&'static str] {
        match self {
            Self::Release => &["release"],
            Self::Beta => &["release", "beta"],
            Self::Alpha => &["release", "beta", "alpha"],
        }
    }

    /// The level's name as it travels: `release`, `beta` or `alpha`. Stable, for keys kept on disk.
    pub fn name(self) -> &'static str {
        match self {
            Self::Release => "release",
            Self::Beta => "beta",
            Self::Alpha => "alpha",
        }
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Which files of a project fit: those for a Minecraft version, those for a loader, or all of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ContentTarget {
    pub minecraft_version: Option<String>,
    /// Only mods have a loader. For a resource pack or a shader it is ignored.
    pub loader: Option<ContentLoader>,
}

/// Which page of a list. `page` counts from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ContentPage {
    pub page: u32,
    pub limit: u32,
}

impl Default for ContentPage {
    fn default() -> Self {
        Self {
            page: 0,
            limit: CONTENT_PAGE_SIZE,
        }
    }
}

impl ContentPage {
    /// The same page with a limit a site accepts: at least one, at most `CONTENT_MAX_PAGE_SIZE`.
    pub fn clamped(self) -> Self {
        Self {
            page: self.page,
            limit: self.limit.clamp(1, CONTENT_MAX_PAGE_SIZE),
        }
    }

    /// How many results come before this page.
    pub fn offset(self) -> u64 {
        u64::from(self.page) * u64::from(self.limit)
    }
}

/// Answers what the launcher asks the main app about content on CurseForge, as the signed-in player.
pub trait AppContent: Sync {
    fn search_content(
        &self,
        query: &ContentQuery,
    ) -> impl Future<Output = Result<ContentSearch, ApiError>> + Send;

    fn content_projects(
        &self,
        project_ids: &[u64],
    ) -> impl Future<Output = Result<ContentProjects, ApiError>> + Send;

    /// One page of a project's files that fit the target. `ProjectNotFound` when CurseForge has no such project.
    fn content_files(
        &self,
        project_id: u64,
        target: &ContentTarget,
        page: ContentPage,
    ) -> impl Future<Output = Result<ContentFiles, ApiError>> + Send;

    /// One file with its address, hash and dependencies. `FileNotFound` when CurseForge has no such file.
    fn content_file(
        &self,
        file_id: u64,
    ) -> impl Future<Output = Result<ContentFile, ApiError>> + Send;

    /// The files with these IDs, as `content_file` answers each, for the files a pack manifest lists. An ID the app does not answer comes back in the batch's `unknown_file_ids`.
    fn content_files_by_id(
        &self,
        file_ids: &[u64],
    ) -> impl Future<Output = Result<ContentFileBatch, ApiError>> + Send;

    /// One project in full. `ProjectNotFound` when CurseForge has no such project, or it is not a mod, a resource pack, a shader or a modpack.
    fn content_project(
        &self,
        project_id: u64,
    ) -> impl Future<Output = Result<ContentProjectDetails, ApiError>> + Send;

    /// What changed in a file of a project, as CurseForge's HTML; `None` when it has none. `FileNotFound` when CurseForge has no such file, or it is not a file of the project.
    fn content_changelog(
        &self,
        project_id: u64,
        file_id: u64,
    ) -> impl Future<Output = Result<Option<String>, ApiError>> + Send;

    /// Which project and file each CurseForge fingerprint is. Only the fingerprints travel, nothing of the files.
    fn identify_fingerprints(
        &self,
        fingerprints: &[u32],
    ) -> impl Future<Output = Result<ContentFingerprints, ApiError>> + Send;

    /// CurseForge's categories of a kind, in its order, nested ones in the same list. An app without this answers `NotFound`.
    fn content_categories(
        &self,
        kind: &ContentKind,
    ) -> impl Future<Output = Result<Vec<ContentCategory>, ApiError>> + Send;
}

impl<A: AppContent + ?Sized> AppContent for &A {
    async fn search_content(&self, query: &ContentQuery) -> Result<ContentSearch, ApiError> {
        (**self).search_content(query).await
    }

    async fn content_projects(&self, project_ids: &[u64]) -> Result<ContentProjects, ApiError> {
        (**self).content_projects(project_ids).await
    }

    async fn content_files(
        &self,
        project_id: u64,
        target: &ContentTarget,
        page: ContentPage,
    ) -> Result<ContentFiles, ApiError> {
        (**self).content_files(project_id, target, page).await
    }

    async fn content_file(&self, file_id: u64) -> Result<ContentFile, ApiError> {
        (**self).content_file(file_id).await
    }

    async fn content_files_by_id(&self, file_ids: &[u64]) -> Result<ContentFileBatch, ApiError> {
        (**self).content_files_by_id(file_ids).await
    }

    async fn content_project(&self, project_id: u64) -> Result<ContentProjectDetails, ApiError> {
        (**self).content_project(project_id).await
    }

    async fn content_changelog(
        &self,
        project_id: u64,
        file_id: u64,
    ) -> Result<Option<String>, ApiError> {
        (**self).content_changelog(project_id, file_id).await
    }

    async fn identify_fingerprints(
        &self,
        fingerprints: &[u32],
    ) -> Result<ContentFingerprints, ApiError> {
        (**self).identify_fingerprints(fingerprints).await
    }

    async fn content_categories(
        &self,
        kind: &ContentKind,
    ) -> Result<Vec<ContentCategory>, ApiError> {
        (**self).content_categories(kind).await
    }
}

pub(crate) fn with_query(path: &str, pairs: &[(&str, &str)]) -> String {
    let mut url = Url::parse("http://app.invalid/").unwrap_or_else(|_| unreachable!());
    url.query_pairs_mut().extend_pairs(pairs);
    match url.query() {
        Some(query) if !query.is_empty() => format!("{path}?{query}"),
        _ => path.to_owned(),
    }
}

fn target_pairs(target: &ContentTarget, page: &ContentPage) -> Vec<(&'static str, String)> {
    let mut pairs = Vec::new();
    if let Some(version) = &target.minecraft_version {
        pairs.push(("minecraftVersion", version.clone()));
    }
    if let Some(loader) = &target.loader {
        pairs.push(("loader", loader.name().to_owned()));
    }
    pairs.push(("page", page.page.to_string()));
    pairs.push(("limit", page.limit.to_string()));
    pairs
}

fn borrowed<'a>(pairs: &'a [(&'static str, String)]) -> Vec<(&'a str, &'a str)> {
    pairs
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect()
}

#[cfg(test)]
mod tests;
