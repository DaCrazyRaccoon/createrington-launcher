use std::{future::Future, time::Duration};

use reqwest::Url;
use serde::{Deserialize, Serialize};

use crate::{
    client::ApiClient,
    error::ApiError,
    pack::{PackFileSource, PackFolder, Pagination, Project, ProjectSource},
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

/// Where a content file is downloaded from. `url` is `None` when no source serves it and the player has to download it in the browser.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ContentDownload {
    pub served_by: PackFileSource,
    pub url: Option<String>,
}

/// Another project a file needs, or works with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ContentDependency {
    pub source: ProjectSource,
    pub project_id: String,
    pub required: bool,
}

/// One file of a project, with where to get it and what its site says about it. The same shape for every source; `sha1` is always the one the site publishes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ContentFile {
    pub source: ProjectSource,
    pub project_id: String,
    /// CurseForge's file ID, or Modrinth's version ID.
    pub id: String,
    pub file_name: String,
    pub size: u64,
    pub sha1: String,
    /// The file's page on its site.
    pub page_url: String,
    pub download: ContentDownload,
    /// What the author called the file.
    pub display_name: String,
    /// The version's number as the site keeps it apart from the name, like `2.4.10`: Modrinth has one, CurseForge does not.
    #[serde(default)]
    pub version: Option<String>,
    pub release_type: ReleaseType,
    /// As an ISO 8601 time.
    pub published_at: Option<String>,
    pub game_versions: Vec<String>,
    pub loaders: Vec<ContentLoader>,
    /// Every project the site names as needed or useful. One the site names only by a file that is gone is left out.
    pub dependencies: Vec<ContentDependency>,
    /// `None` when the site did not say.
    #[serde(default)]
    pub downloads: Option<u64>,
    /// What changed in this file, as the site holds it: Markdown from Modrinth, HTML from CurseForge. `None` when the site has none, or the app does not answer it yet.
    #[serde(default)]
    pub changelog: Option<String>,
}

/// A project as a search lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct ProjectHit {
    #[serde(flatten)]
    pub project: Project,
    pub downloads: u64,
}

/// One page of a search, most relevant first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentSearch {
    pub projects: Vec<ProjectHit>,
    pub pagination: Pagination,
}

/// The projects the app found by ID. An ID it does not know, or that is not a mod, a resource pack, a shader or a modpack, comes back in `unknown_project_ids`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentProjects {
    pub projects: Vec<Project>,
    #[serde(default)]
    pub unknown_project_ids: Vec<String>,
}

/// The files the app found by ID, in the order asked. An ID CurseForge does not know, or whose file `content_file` would not answer, comes back in `unknown_file_ids`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentFileBatch {
    pub files: Vec<ContentFile>,
    #[serde(default)]
    pub unknown_file_ids: Vec<String>,
}

/// Which project and file one CurseForge fingerprint is.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct FingerprintMatch {
    pub fingerprint: u32,
    pub project: Project,
    pub file: ContentFile,
}

/// What the app found by fingerprints. A fingerprint CurseForge does not know, or whose file is not a mod, a resource pack or a shader, comes back in `unmatched_fingerprints`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentFingerprints {
    pub matches: Vec<FingerprintMatch>,
    #[serde(default)]
    pub unmatched_fingerprints: Vec<u32>,
}

/// One page of a project's files, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentFiles {
    pub files: Vec<ContentFile>,
    pub pagination: Pagination,
}

/// Where a project links to beside its page, as CurseForge lists them. Each is `None` when the project names none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct ContentLinks {
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub issues: Option<String>,
    #[serde(default)]
    pub wiki: Option<String>,
}

/// One project in full, as the app answers it from CurseForge. A key the app does not answer is its default.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentProjectDetails {
    #[serde(flatten)]
    pub project: Project,
    /// CurseForge's HTML as it comes.
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub downloads: Option<u64>,
    /// Names, in CurseForge's order.
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub links: ContentLinks,
    /// As ISO 8601 times.
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    /// Full-size picture addresses, in order.
    #[serde(default)]
    pub gallery: Vec<String>,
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

/// The order of a search, always the most first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum ContentSort {
    /// CurseForge has no relevance order and answers its popularity order.
    Relevance,
    Downloads,
    Newest,
    Updated,
}

impl ContentSort {
    pub fn name(self) -> &'static str {
        match self {
            Self::Relevance => "relevance",
            Self::Downloads => "downloads",
            Self::Newest => "newest",
            Self::Updated => "updated",
        }
    }
}

/// The side a mod is for. Only Modrinth knows it: CurseForge ignores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum ContentEnvironment {
    /// Mods that work in the game without the server having them.
    Client,
    /// Mods that work on a server without the players having them.
    Server,
}

/// How recently a project was last changed. Only Modrinth knows it: CurseForge ignores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum ContentAge {
    Week,
    Month,
    Quarter,
    Year,
}

impl ContentAge {
    /// How far back the age reaches, in seconds.
    pub fn seconds(self) -> u64 {
        const DAY: u64 = 24 * 60 * 60;
        match self {
            Self::Week => 7 * DAY,
            Self::Month => 30 * DAY,
            Self::Quarter => 91 * DAY,
            Self::Year => 365 * DAY,
        }
    }
}

/// What narrows a search beyond its text, kind and target. The default narrows nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase", default)]
pub struct ContentFilters {
    /// IDs as the asked site's `ContentCategory::id`, at most `CONTENT_CATEGORIES_MAX`.
    pub categories: Vec<String>,
    /// `None` is the most relevant first with a text, the most downloaded first without one.
    pub sort: Option<ContentSort>,
    pub environment: Option<ContentEnvironment>,
    pub updated_within: Option<ContentAge>,
    /// An SPDX ID, as Modrinth names licenses. Only Modrinth knows it: CurseForge ignores it.
    pub license: Option<String>,
    /// Only Modrinth knows it: CurseForge ignores it.
    pub open_source: bool,
    /// Only a modpack search uses it: the loader the packs run on, within those this launcher installs.
    pub loader: Option<ContentLoader>,
    /// Only a modpack search uses it: the Minecraft version the packs run on, within those this launcher installs.
    pub minecraft_version: Option<String>,
}

/// A category a site sorts projects of a kind into.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ContentCategory {
    /// What a search takes: CurseForge's number, Modrinth's name.
    pub id: String,
    pub name: String,
    /// The category this one sits under, `None` for one right under its kind.
    #[serde(default)]
    pub parent_id: Option<String>,
}

/// What to search for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentQuery {
    /// Empty lists the most popular projects of the kind.
    pub text: String,
    pub kind: ContentKind,
    pub target: ContentTarget,
    pub filters: ContentFilters,
    pub page: ContentPage,
}

#[derive(Deserialize)]
struct FileAnswer {
    file: ContentFile,
}

#[derive(Deserialize)]
struct ProjectAnswer {
    project: ContentProjectDetails,
}

#[derive(Deserialize)]
struct CategoriesAnswer {
    categories: Vec<ContentCategory>,
}

#[derive(Deserialize)]
struct ChangelogAnswer {
    #[serde(default)]
    changelog: Option<String>,
}

/// The app validates CurseForge IDs as strings of digits, so they go as strings.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectsBody {
    project_ids: Vec<String>,
}

#[derive(Serialize)]
struct FingerprintsBody<'a> {
    fingerprints: &'a [u32],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FilesBody {
    file_ids: Vec<String>,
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

impl ApiClient {
    pub async fn search_content(
        &self,
        access_token: &str,
        query: &ContentQuery,
    ) -> Result<ContentSearch, ApiError> {
        let mut pairs = vec![
            ("query", query.text.clone()),
            ("kind", query.kind.name().to_owned()),
        ];
        pairs.extend(target_pairs(&query.target, &query.page));
        for category in query.filters.categories.iter().take(CONTENT_CATEGORIES_MAX) {
            pairs.push(("categoryId", category.clone()));
        }
        if let Some(sort) = query.filters.sort {
            pairs.push(("sort", sort.name().to_owned()));
        }
        let path = with_query(SEARCH_PATH, &borrowed(&pairs));
        self.get_as_within(&path, access_token, CONTENT_TIMEOUT)
            .await
    }

    /// The projects with these IDs, asked for in groups the app accepts.
    pub async fn content_projects(
        &self,
        access_token: &str,
        project_ids: &[u64],
    ) -> Result<ContentProjects, ApiError> {
        let mut found = ContentProjects::default();
        for project_ids in project_ids.chunks(CONTENT_PROJECTS_MAX) {
            let body = ProjectsBody {
                project_ids: project_ids.iter().map(u64::to_string).collect(),
            };
            let part: ContentProjects = self
                .post_as(PROJECTS_PATH, access_token, &body, CONTENT_TIMEOUT)
                .await?;
            found.projects.extend(part.projects);
            found.unknown_project_ids.extend(part.unknown_project_ids);
        }
        Ok(found)
    }

    pub async fn content_files(
        &self,
        access_token: &str,
        project_id: u64,
        target: &ContentTarget,
        page: ContentPage,
    ) -> Result<ContentFiles, ApiError> {
        let pairs = target_pairs(target, &page);
        let path = with_query(
            &format!("{PROJECTS_PATH}/{project_id}/files"),
            &borrowed(&pairs),
        );
        self.get_as_within(&path, access_token, CONTENT_TIMEOUT)
            .await
    }

    pub async fn content_file(
        &self,
        access_token: &str,
        file_id: u64,
    ) -> Result<ContentFile, ApiError> {
        let path = format!("{FILES_PATH}/{file_id}");
        let answer: FileAnswer = self
            .get_as_within(&path, access_token, CONTENT_TIMEOUT)
            .await?;
        Ok(answer.file)
    }

    /// The files with these IDs, asked for in groups the app accepts. One batch can cost the app many CurseForge calls, so the app lets few through per player: a pack's files are asked for once per install, never per file.
    pub async fn content_files_by_id(
        &self,
        access_token: &str,
        file_ids: &[u64],
    ) -> Result<ContentFileBatch, ApiError> {
        let mut found = ContentFileBatch::default();
        for file_ids in file_ids.chunks(CONTENT_FILES_MAX) {
            let body = FilesBody {
                file_ids: file_ids.iter().map(u64::to_string).collect(),
            };
            let part: ContentFileBatch = self
                .post_as(FILES_PATH, access_token, &body, CONTENT_TIMEOUT)
                .await?;
            found.files.extend(part.files);
            found.unknown_file_ids.extend(part.unknown_file_ids);
        }
        Ok(found)
    }

    pub async fn content_project(
        &self,
        access_token: &str,
        project_id: u64,
    ) -> Result<ContentProjectDetails, ApiError> {
        let path = format!("{PROJECTS_PATH}/{project_id}");
        let answer: ProjectAnswer = self
            .get_as_within(&path, access_token, CONTENT_TIMEOUT)
            .await?;
        Ok(answer.project)
    }

    /// The project goes along so the app asks CurseForge once instead of looking the file up first.
    pub async fn content_changelog(
        &self,
        access_token: &str,
        project_id: u64,
        file_id: u64,
    ) -> Result<Option<String>, ApiError> {
        let project_id = project_id.to_string();
        let path = with_query(
            &format!("{FILES_PATH}/{file_id}/changelog"),
            &[("projectId", project_id.as_str())],
        );
        let answer: ChangelogAnswer = self
            .get_as_within(&path, access_token, CONTENT_TIMEOUT)
            .await?;
        Ok(answer.changelog)
    }

    /// The projects and files behind these fingerprints, asked for in groups the app accepts.
    pub async fn identify_fingerprints(
        &self,
        access_token: &str,
        fingerprints: &[u32],
    ) -> Result<ContentFingerprints, ApiError> {
        let mut found = ContentFingerprints::default();
        for fingerprints in fingerprints.chunks(CONTENT_FINGERPRINTS_MAX) {
            let body = FingerprintsBody { fingerprints };
            let part: ContentFingerprints = self
                .post_as(FINGERPRINTS_PATH, access_token, &body, CONTENT_TIMEOUT)
                .await?;
            found.matches.extend(part.matches);
            found
                .unmatched_fingerprints
                .extend(part.unmatched_fingerprints);
        }
        Ok(found)
    }

    pub async fn content_categories(
        &self,
        access_token: &str,
        kind: &ContentKind,
    ) -> Result<Vec<ContentCategory>, ApiError> {
        let path = with_query(CATEGORIES_PATH, &[("kind", kind.name())]);
        let answer: CategoriesAnswer = self
            .get_as_within(&path, access_token, CONTENT_TIMEOUT)
            .await?;
        Ok(answer.categories)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        client::tests::{serve, serve_all},
        error::ErrorCode,
        pack::LatestFile,
    };

    pub(crate) const SEARCH: &str = r#"{"success":true,"data":{"projects":[
        {"source":"curseforge","id":"328085","slug":"create","kind":"mod","name":"Create","summary":"Building Tools and Aesthetic Technology","author":"simibubi","iconUrl":"https://media.forgecdn.net/avatars/thumbnails/201/311/64/64/create.png","url":"https://www.curseforge.com/minecraft/mc-mods/create","downloads":123456789},
        {"source":"curseforge","id":"1","slug":"new-kind","kind":"datapack","name":"New","summary":null,"author":null,"iconUrl":null,"url":"https://www.curseforge.com/minecraft/x/new-kind","downloads":0}
    ],"pagination":{"page":1,"limit":2,"total":40,"totalPages":20}}}"#;
    pub(crate) const FILE: &str = r#"{"source":"curseforge","projectId":"328085","id":"6641610","fileName":"create-1.21.1-6.0.6.jar","size":17654321,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d","pageUrl":"https://www.curseforge.com/minecraft/mc-mods/create/files/6641610","download":{"servedBy":"curseforge","url":"https://edge.forgecdn.net/files/6641/610/create-1.21.1-6.0.6.jar"},"displayName":"Create 6.0.6 for NeoForge 1.21.1","releaseType":"release","publishedAt":"2026-09-01T10:00:00.000Z","gameVersions":["1.21.1"],"loaders":["neoforge"],"dependencies":[{"source":"curseforge","projectId":"238222","required":true},{"source":"curseforge","projectId":"1","required":false}]}"#;

    fn query() -> ContentQuery {
        ContentQuery {
            text: "create & co".into(),
            kind: ContentKind::Mod,
            target: ContentTarget {
                minecraft_version: Some("1.21.1".into()),
                loader: Some(ContentLoader::Neoforge),
            },
            filters: ContentFilters::default(),
            page: ContentPage { page: 1, limit: 2 },
        }
    }

    #[tokio::test]
    async fn search_sends_each_category_and_the_sort_but_nothing_only_modrinth_knows() {
        let (api, request) = serve(200, SEARCH).await;
        let query = ContentQuery {
            filters: ContentFilters {
                categories: (1..=12).map(|id| id.to_string()).collect(),
                sort: Some(ContentSort::Updated),
                environment: Some(ContentEnvironment::Client),
                updated_within: Some(ContentAge::Week),
                license: Some("MIT".into()),
                open_source: true,
                loader: Some(ContentLoader::Fabric),
                minecraft_version: Some("1.20.1".into()),
            },
            ..query()
        };

        api.search_content("app-token", &query).await.unwrap();

        let request = request.await.unwrap();
        assert!(
            request.starts_with("GET /api/launcher/content/search?query=create+%26+co&kind=mod&minecraftVersion=1.21.1&loader=neoforge&page=1&limit=2&categoryId=1&categoryId=2&categoryId=3&categoryId=4&categoryId=5&categoryId=6&categoryId=7&categoryId=8&categoryId=9&categoryId=10&sort=updated "),
            "{request}"
        );
    }

    #[tokio::test]
    async fn categories_are_asked_for_by_kind_and_read() {
        let body = r#"{"success":true,"data":{"categories":[
            {"id":"412","name":"Technology","slug":"technology","iconUrl":"https://media.forgecdn.net/technology.png","parentId":null},
            {"id":"417","name":"Energy","slug":"technology-energy","iconUrl":null,"parentId":"412"}
        ]}}"#;
        let (api, request) = serve(200, body).await;

        let categories = api
            .content_categories("app-token", &ContentKind::Resourcepack)
            .await
            .unwrap();

        assert_eq!(
            categories,
            [
                ContentCategory {
                    id: "412".into(),
                    name: "Technology".into(),
                    parent_id: None,
                },
                ContentCategory {
                    id: "417".into(),
                    name: "Energy".into(),
                    parent_id: Some("412".into()),
                },
            ]
        );
        let request = request.await.unwrap();
        assert!(
            request.starts_with("GET /api/launcher/content/categories?kind=resourcepack "),
            "{request}"
        );
    }

    #[test]
    fn filters_come_from_the_window_with_every_key_optional() {
        let filters: ContentFilters =
            serde_json::from_str(r#"{"categories":["412"],"sort":"newest"}"#).unwrap();
        assert_eq!(
            filters,
            ContentFilters {
                categories: vec!["412".into()],
                sort: Some(ContentSort::Newest),
                ..ContentFilters::default()
            }
        );
        assert_eq!(
            serde_json::from_str::<ContentFilters>(
                r#"{"environment":"server","updatedWithin":"quarter","license":"MPL-2.0","openSource":true,"loader":"fabric","minecraftVersion":"1.21.1"}"#
            )
            .unwrap(),
            ContentFilters {
                environment: Some(ContentEnvironment::Server),
                updated_within: Some(ContentAge::Quarter),
                license: Some("MPL-2.0".into()),
                open_source: true,
                loader: Some(ContentLoader::Fabric),
                minecraft_version: Some("1.21.1".into()),
                ..ContentFilters::default()
            }
        );
        assert_eq!(ContentAge::Week.seconds(), 604_800);
        assert_eq!(
            serde_json::from_str::<ContentFilters>("{}").unwrap(),
            ContentFilters::default()
        );
    }

    #[tokio::test]
    async fn search_is_sent_as_the_player_with_every_filter_and_read() {
        let (api, request) = serve(200, SEARCH).await;

        let found = api.search_content("app-token", &query()).await.unwrap();

        assert_eq!(found.projects.len(), 2);
        let create = &found.projects[0];
        assert_eq!(create.project.id, "328085");
        assert_eq!(create.project.kind, ContentKind::Mod);
        assert_eq!(create.project.author.as_deref(), Some("simibubi"));
        assert_eq!(create.downloads, 123456789);
        assert_eq!(
            found.projects[1].project.kind,
            ContentKind::Other("datapack".into())
        );
        assert_eq!(found.pagination.total, 40);
        assert_eq!(found.pagination.total_pages, 20);
        let request = request.await.unwrap();
        assert!(
            request.starts_with("GET /api/launcher/content/search?query=create+%26+co&kind=mod&minecraftVersion=1.21.1&loader=neoforge&page=1&limit=2 "),
            "{request}"
        );
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: bearer app-token"));
    }

    #[tokio::test]
    async fn search_without_a_target_sends_no_filter_for_it() {
        let (api, request) = serve(200, SEARCH).await;
        let query = ContentQuery {
            text: String::new(),
            kind: ContentKind::Shader,
            target: ContentTarget::default(),
            filters: ContentFilters::default(),
            page: ContentPage::default(),
        };

        api.search_content("app-token", &query).await.unwrap();

        let request = request.await.unwrap();
        assert!(
            request.starts_with(
                "GET /api/launcher/content/search?query=&kind=shader&page=0&limit=20 "
            ),
            "{request}"
        );
    }

    #[tokio::test]
    async fn projects_are_asked_for_in_groups_of_a_hundred() {
        let first = r#"{"success":true,"data":{"projects":[{"source":"curseforge","id":"1","slug":"one","kind":"mod","name":"One","summary":null,"author":null,"iconUrl":null,"url":"https://www.curseforge.com/minecraft/mc-mods/one","latestFiles":[{"fileId":"77","fileName":"one-1.21.1-2.0.jar","gameVersion":"1.21.1","loader":"neoforge","releaseType":"beta"},{"fileId":"70","fileName":"one-1.20.1-1.9.jar","gameVersion":"1.20.1","loader":null}]}],"unknownProjectIds":["2"]}}"#;
        let second = r#"{"success":true,"data":{"projects":[],"unknownProjectIds":["101"]}}"#;
        let (api, requests) = serve_all(vec![first, second]).await;
        let ids: Vec<u64> = (1..=101).collect();

        let found = api.content_projects("app-token", &ids).await.unwrap();

        assert_eq!(found.projects.len(), 1);
        assert_eq!(found.projects[0].name, "One");
        assert_eq!(
            found.projects[0].latest_files,
            [
                LatestFile {
                    file_id: "77".into(),
                    file_name: "one-1.21.1-2.0.jar".into(),
                    game_version: "1.21.1".into(),
                    loader: Some(ContentLoader::Neoforge),
                    release_type: ReleaseType::Beta,
                },
                LatestFile {
                    file_id: "70".into(),
                    file_name: "one-1.20.1-1.9.jar".into(),
                    game_version: "1.20.1".into(),
                    loader: None,
                    release_type: ReleaseType::Release,
                },
            ]
        );
        assert_eq!(found.unknown_project_ids, ["2", "101"]);
        let requests = requests.await.unwrap();
        assert_eq!(requests.len(), 2);
        assert!(requests[0].starts_with("POST /api/launcher/content/projects "));
        assert!(requests[0].ends_with(r#""100"]}"#));
        assert!(requests[1].ends_with(r#"{"projectIds":["101"]}"#));
    }

    #[tokio::test]
    async fn files_are_asked_for_by_their_ids_in_groups_of_a_thousand_and_read() {
        let first =
            format!(r#"{{"success":true,"data":{{"files":[{FILE}],"unknownFileIds":["2"]}}}}"#);
        let first: &'static str = Box::leak(first.into_boxed_str());
        let second = r#"{"success":true,"data":{"files":[],"unknownFileIds":["1001"]}}"#;
        let (api, requests) = serve_all(vec![first, second]).await;
        let ids: Vec<u64> = (1..=1001).collect();

        let found = api.content_files_by_id("app-token", &ids).await.unwrap();

        assert_eq!(found.files.len(), 1);
        assert_eq!(found.files[0].id, "6641610");
        assert_eq!(found.files[0].file_name, "create-1.21.1-6.0.6.jar");
        assert_eq!(found.unknown_file_ids, ["2", "1001"]);
        let requests = requests.await.unwrap();
        assert_eq!(requests.len(), 2);
        assert!(requests[0].starts_with("POST /api/launcher/content/files "));
        assert!(requests[0].contains(r#"{"fileIds":["1","#));
        assert!(requests[0].ends_with(r#""1000"]}"#));
        assert!(requests[1].ends_with(r#"{"fileIds":["1001"]}"#));
    }

    #[tokio::test]
    async fn fingerprints_are_asked_about_in_groups_of_a_thousand_and_matched_to_a_project_and_a_file(
    ) {
        let first = format!(
            r#"{{"success":true,"data":{{"matches":[{{"fingerprint":4294967295,"project":{{"source":"curseforge","id":"328085","slug":"create","kind":"mod","name":"Create","summary":null,"author":"simibubi","iconUrl":null,"url":"https://www.curseforge.com/minecraft/mc-mods/create"}},"file":{FILE}}}],"unmatchedFingerprints":[7]}}}}"#
        );
        let first: &'static str = Box::leak(first.into_boxed_str());
        let second = r#"{"success":true,"data":{"matches":[],"unmatchedFingerprints":[1001]}}"#;
        let (api, requests) = serve_all(vec![first, second]).await;
        let fingerprints: Vec<u32> = (1..=1001).collect();

        let found = api
            .identify_fingerprints("app-token", &fingerprints)
            .await
            .unwrap();

        assert_eq!(found.matches.len(), 1);
        assert_eq!(found.matches[0].fingerprint, 4_294_967_295);
        assert_eq!(found.matches[0].project.name, "Create");
        assert_eq!(found.matches[0].file.id, "6641610");
        assert_eq!(found.unmatched_fingerprints, [7, 1001]);
        let requests = requests.await.unwrap();
        assert_eq!(requests.len(), 2);
        assert!(requests[0].starts_with("POST /api/launcher/content/fingerprints "));
        assert!(requests[0].ends_with(",1000]}"));
        assert!(requests[1].ends_with(r#"{"fingerprints":[1001]}"#));
    }

    #[tokio::test]
    async fn files_of_a_project_are_asked_for_with_the_target_and_read() {
        let body = format!(
            r#"{{"success":true,"data":{{"files":[{FILE}],"pagination":{{"page":0,"limit":20,"total":1,"totalPages":1}}}}}}"#
        );
        let body: &'static str = Box::leak(body.into_boxed_str());
        let (api, request) = serve(200, body).await;
        let target = ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: Some(ContentLoader::Neoforge),
        };

        let listed = api
            .content_files("app-token", 328085, &target, ContentPage::default())
            .await
            .unwrap();

        assert_eq!(listed.files.len(), 1);
        let file = &listed.files[0];
        assert_eq!(file.id, "6641610");
        assert_eq!(file.project_id, "328085");
        assert_eq!(file.download.served_by, PackFileSource::Curseforge);
        assert!(file.download.url.as_deref().unwrap().ends_with("6.0.6.jar"));
        assert_eq!(file.release_type, ReleaseType::Release);
        assert_eq!(file.loaders, [ContentLoader::Neoforge]);
        assert_eq!(file.game_versions, ["1.21.1"]);
        assert_eq!(file.dependencies.len(), 2);
        assert!(file.dependencies[0].required);
        assert_eq!(file.dependencies[0].project_id, "238222");
        assert_eq!(file.downloads, None);
        assert_eq!(file.changelog, None);
        assert_eq!(listed.pagination.total, 1);
        let request = request.await.unwrap();
        assert!(
            request.starts_with("GET /api/launcher/content/projects/328085/files?minecraftVersion=1.21.1&loader=neoforge&page=0&limit=20 "),
            "{request}"
        );
    }

    #[tokio::test]
    async fn one_file_is_read_with_what_a_newer_app_adds() {
        let body = format!(
            r#"{{"success":true,"data":{{"file":{}}}}}"#,
            FILE.replace(r#""releaseType":"release""#, r#""releaseType":"preview""#)
                .replace(
                    r#""dependencies":[{"source":"curseforge","projectId":"238222","required":true},{"source":"curseforge","projectId":"1","required":false}]"#,
                    r#""dependencies":[],"downloads":5,"changelog":"<p>Fixed</p>""#
                )
        );
        let body: &'static str = Box::leak(body.into_boxed_str());
        let (api, request) = serve(200, body).await;

        let file = api.content_file("app-token", 6641610).await.unwrap();

        assert_eq!(file.file_name, "create-1.21.1-6.0.6.jar");
        assert_eq!(file.downloads, Some(5));
        assert_eq!(file.changelog.as_deref(), Some("<p>Fixed</p>"));
        assert_eq!(file.release_type, ReleaseType::Other("preview".into()));
        let request = request.await.unwrap();
        assert!(request.starts_with("GET /api/launcher/content/files/6641610 "));
    }

    #[tokio::test]
    async fn one_project_is_read_in_full_with_defaults_for_what_the_app_leaves_out() {
        let body = r#"{"success":true,"data":{"project":{"source":"curseforge","id":"328085","slug":"create","kind":"mod","name":"Create","summary":"Building Tools","author":"simibubi","iconUrl":null,"url":"https://www.curseforge.com/minecraft/mc-mods/create","description":"<p>Hi</p>","downloads":123,"categories":["Technology","Decoration"],"links":{"source":"https://github.com/Creators-of-Create/Create","issues":null,"wiki":null},"createdAt":"2019-01-01T00:00:00.000Z","updatedAt":"2026-09-01T10:00:00.000Z","gallery":["https://media.forgecdn.net/attachments/1.png"]}}}"#;
        let (api, request) = serve(200, body).await;

        let project = api.content_project("app-token", 328085).await.unwrap();

        assert_eq!(project.project.name, "Create");
        assert!(project.project.latest_files.is_empty());
        assert_eq!(project.description.as_deref(), Some("<p>Hi</p>"));
        assert_eq!(project.downloads, Some(123));
        assert_eq!(project.categories, ["Technology", "Decoration"]);
        assert!(project
            .links
            .source
            .as_deref()
            .unwrap()
            .ends_with("/Create"));
        assert_eq!(project.links.issues, None);
        assert_eq!(
            project.created_at.as_deref(),
            Some("2019-01-01T00:00:00.000Z")
        );
        assert_eq!(project.gallery.len(), 1);
        let request = request.await.unwrap();
        assert!(request.starts_with("GET /api/launcher/content/projects/328085 "));

        let bare = r#"{"success":true,"data":{"project":{"source":"curseforge","id":"1","slug":"one","kind":"mod","name":"One","summary":null,"author":null,"iconUrl":null,"url":"https://www.curseforge.com/minecraft/mc-mods/one","description":null,"updatedAt":"2026-09-01T10:00:00.000Z"}}}"#;
        let (api, _request) = serve(200, bare).await;

        let project = api.content_project("app-token", 1).await.unwrap();

        assert_eq!(project.description, None);
        assert_eq!(project.downloads, None);
        assert!(project.categories.is_empty());
        assert_eq!(project.links, ContentLinks::default());
        assert_eq!(project.created_at, None);
        assert!(project.gallery.is_empty());
    }

    #[tokio::test]
    async fn a_changelog_is_asked_for_with_its_project_and_may_be_none() {
        let body = r#"{"success":true,"data":{"changelog":"<p>Fixed</p>"}}"#;
        let (api, request) = serve(200, body).await;

        let changelog = api
            .content_changelog("app-token", 328085, 6641610)
            .await
            .unwrap();

        assert_eq!(changelog.as_deref(), Some("<p>Fixed</p>"));
        let request = request.await.unwrap();
        assert!(
            request
                .starts_with("GET /api/launcher/content/files/6641610/changelog?projectId=328085 "),
            "{request}"
        );

        let none = r#"{"success":true,"data":{"changelog":null}}"#;
        let (api, _request) = serve(200, none).await;
        let changelog = api.content_changelog("app-token", 1, 2).await.unwrap();
        assert_eq!(changelog, None);
    }

    #[tokio::test]
    async fn missing_file_keeps_the_code_of_the_app() {
        let body = r#"{"success":false,"message":"CurseForge has no such file of a mod, resource pack or shader","error":{"message":"x","statusCode":404,"code":"FILE_NOT_FOUND"}}"#;
        let (api, _request) = serve(404, body).await;

        let error = api.content_file("app-token", 1).await.unwrap_err();

        assert_eq!(error.code(), Some(ErrorCode::FileNotFound));
    }

    #[test]
    fn kinds_loaders_and_release_types_round_trip_by_name() {
        for (kind, name) in [
            (ContentKind::Mod, "mod"),
            (ContentKind::Resourcepack, "resourcepack"),
            (ContentKind::Shader, "shader"),
            (ContentKind::Modpack, "modpack"),
            (ContentKind::Other("datapack".into()), "datapack"),
        ] {
            assert_eq!(ContentKind::named(name), kind);
            assert_eq!(kind.name(), name);
            assert_eq!(
                kind.has_loader(),
                matches!(kind, ContentKind::Mod | ContentKind::Modpack)
            );
            assert_eq!(
                kind.folder().is_some(),
                !matches!(kind, ContentKind::Modpack | ContentKind::Other(_))
            );
            assert_eq!(serde_json::to_string(&kind).unwrap(), format!("\"{name}\""));
            assert_eq!(
                serde_json::from_str::<ContentKind>(&format!("\"{name}\"")).unwrap(),
                kind
            );
        }
        for (loader, name) in [
            (ContentLoader::Neoforge, "neoforge"),
            (ContentLoader::Forge, "forge"),
            (ContentLoader::Fabric, "fabric"),
            (ContentLoader::Quilt, "quilt"),
            (ContentLoader::Other("liteloader".into()), "liteloader"),
        ] {
            assert_eq!(ContentLoader::named(name), loader);
            assert_eq!(loader.name(), name);
            assert_eq!(
                serde_json::from_str::<ContentLoader>(&format!("\"{name}\"")).unwrap(),
                loader
            );
        }
        assert_eq!(
            ContentLoader::Quilt.loads(),
            [ContentLoader::Quilt, ContentLoader::Fabric]
        );
        assert_eq!(ContentLoader::Fabric.loads(), [ContentLoader::Fabric]);
        for (release_type, name) in [
            (ReleaseType::Release, "release"),
            (ReleaseType::Beta, "beta"),
            (ReleaseType::Alpha, "alpha"),
            (ReleaseType::Other("preview".into()), "preview"),
        ] {
            assert_eq!(ReleaseType::named(name), release_type);
            assert_eq!(
                serde_json::from_str::<ReleaseType>(&format!("\"{name}\"")).unwrap(),
                release_type
            );
        }
    }

    #[test]
    fn page_is_clamped_to_what_a_site_accepts_and_knows_its_offset() {
        let page = ContentPage {
            page: 3,
            limit: 500,
        }
        .clamped();
        assert_eq!(page, ContentPage { page: 3, limit: 50 });
        assert_eq!(page.offset(), 150);
        assert_eq!(ContentPage { page: 0, limit: 0 }.clamped().limit, 1);
        assert_eq!(
            ContentPage {
                page: u32::MAX,
                limit: 50
            }
            .offset(),
            u64::from(u32::MAX) * 50
        );
    }

    #[test]
    fn query_values_are_encoded_for_the_address() {
        let path = with_query("/p", &[("query", "a b&c=d"), ("kind", "mod")]);
        assert_eq!(path, "/p?query=a+b%26c%3Dd&kind=mod");
        assert_eq!(with_query("/p", &[]), "/p");
    }
}
