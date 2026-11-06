use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

use launcher_api::{
    ContentAge, ContentCategory, ContentDependency, ContentDownload, ContentEnvironment,
    ContentFile, ContentFiles, ContentKind, ContentLoader, ContentPage, ContentQuery,
    ContentSearch, ContentTarget, PackFileSource, Pagination, Project, ProjectHit, ProjectSource,
    ReleaseLevel, ReleaseType, CONTENT_CATEGORIES_MAX,
};
use reqwest::{Client, RequestBuilder, Response, StatusCode};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::{
    error::ContentError,
    source::{
        ContentSource, HashedFile, IdentifiedFile, InstalledContent, ModrinthPack, NewestFile,
        PackFit, ProjectDetails, ProjectLinks,
    },
};

/// Modrinth's public API.
pub const MODRINTH_API: &str = "https://api.modrinth.com/v2";
const SITE: &str = "https://modrinth.com";
/// As Modrinth asks: who is calling, which version, and where to reach us.
const USER_AGENT: &str = concat!(
    "matejhozlar/createrington-launcher/",
    env!("CARGO_PKG_VERSION"),
    " (createrington.com)"
);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
/// The most hits one search answers.
const SEARCH_MAX_LIMIT: u32 = 100;
/// Longer than this, and a request is refused instead of waiting for Modrinth's rate limit window.
const LONGEST_WAIT: Duration = Duration::from_secs(60);
/// Modrinth holds the client off this long at most, whatever its headers say: an absurd value would overflow the clock.
const LONGEST_HOLD: Duration = Duration::from_secs(60 * 60);
const WAIT_WHEN_NOT_TOLD: Duration = Duration::from_secs(1);
const LIMIT_REMAINING: &str = "x-ratelimit-remaining";
const LIMIT_RESET: &str = "x-ratelimit-reset";
const RETRY_AFTER: &str = "retry-after";
/// Modrinth lists a project's versions all at once, so the last listing is kept this long for the pages after the first.
const LISTING_FRESH_FOR: Duration = Duration::from_secs(5 * 60);
/// The longest ID or slug Modrinth gives out.
const LONGEST_ID: usize = 64;
const MODPACK_TYPE: &str = "modpack";
const SHA1_LENGTH: usize = 40;
/// How many versions are asked for by ID at once: Modrinth takes them in the query string, which stays short this way.
const VERSIONS_BATCH: usize = 100;

/// Modrinth, asked directly: it needs no key. The rate limit headers of every answer are respected, so a burst of requests waits for the window instead of being refused.
pub struct Modrinth {
    http: Client,
    base_url: String,
    not_before: Mutex<Option<Instant>>,
    listing: Mutex<Option<Listing>>,
}

/// The files of one project for one target, as last listed.
struct Listing {
    project_id: String,
    target: ContentTarget,
    files: Vec<ContentFile>,
    listed_at: Instant,
}

/// A file as a version lists it, with the dependencies the version names only by another version.
struct Listed {
    file: ContentFile,
    by_version: Vec<(String, bool)>,
}

#[derive(Deserialize)]
struct SearchAnswer {
    hits: Vec<Hit>,
    total_hits: u64,
}

#[derive(Deserialize)]
struct CategoryTag {
    name: String,
    project_type: String,
    header: String,
}

#[derive(Deserialize)]
struct Hit {
    project_id: String,
    project_type: String,
    slug: String,
    author: Option<String>,
    title: String,
    description: Option<String>,
    icon_url: Option<String>,
    #[serde(default)]
    downloads: u64,
}

#[derive(Deserialize)]
struct ProjectAnswer {
    id: String,
    slug: String,
    project_type: String,
    title: String,
    description: Option<String>,
    icon_url: Option<String>,
    body: Option<String>,
    downloads: Option<u64>,
    followers: Option<u64>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    additional_categories: Vec<String>,
    license: Option<License>,
    source_url: Option<String>,
    issues_url: Option<String>,
    wiki_url: Option<String>,
    discord_url: Option<String>,
    published: Option<String>,
    updated: Option<String>,
    #[serde(default)]
    gallery: Vec<Picture>,
}

#[derive(Deserialize)]
struct License {
    id: Option<String>,
    name: Option<String>,
}

#[derive(Deserialize)]
struct Picture {
    url: String,
}

/// What Modrinth is asked when it looks up the newest version of installed files by their hashes.
#[derive(Serialize)]
struct UpdateQuestion<'a> {
    hashes: Vec<&'a str>,
    algorithm: &'static str,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    loaders: Vec<&'a str>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    game_versions: Vec<&'a str>,
    version_types: &'static [&'static str],
}

#[derive(Serialize)]
struct HashesQuestion<'a> {
    hashes: Vec<&'a str>,
    algorithm: &'static str,
}

#[derive(Deserialize)]
struct Version {
    id: String,
    project_id: String,
    name: String,
    #[serde(default)]
    version_number: Option<String>,
    version_type: String,
    date_published: Option<String>,
    downloads: Option<u64>,
    changelog: Option<String>,
    #[serde(default)]
    game_versions: Vec<String>,
    #[serde(default)]
    loaders: Vec<String>,
    #[serde(default)]
    files: Vec<VersionFile>,
    #[serde(default)]
    dependencies: Vec<Dependency>,
}

#[derive(Clone, Deserialize)]
struct VersionFile {
    hashes: Hashes,
    url: String,
    filename: String,
    #[serde(default)]
    primary: bool,
    size: u64,
}

#[derive(Clone, Deserialize)]
struct Hashes {
    sha1: Option<String>,
}

#[derive(Deserialize)]
struct Dependency {
    project_id: Option<String>,
    version_id: Option<String>,
    dependency_type: String,
}

fn non_empty(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.trim().is_empty())
}

/// Modrinth's IDs and slugs are plain: letters, digits, `_`, `-` and `.`. Anything else goes nowhere there, and would change the path if it were sent.
fn well_formed(id: &str) -> bool {
    !id.is_empty()
        && id != "."
        && id != ".."
        && id.len() <= LONGEST_ID
        && id
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-' | b'.'))
}

fn not_found() -> ContentError {
    ContentError::NotFound {
        site: ProjectSource::Modrinth,
    }
}

fn site_path(kind: &ContentKind) -> Option<&'static str> {
    match kind {
        ContentKind::Mod => Some("mod"),
        ContentKind::Resourcepack => Some("resourcepack"),
        ContentKind::Shader => Some("shader"),
        ContentKind::Modpack => Some(MODPACK_TYPE),
        ContentKind::Other(_) => None,
    }
}

/// `None` for a project that is not a mod, a resource pack or a shader.
fn project_of(
    project_type: &str,
    id: String,
    slug: String,
    title: String,
    description: Option<String>,
    author: Option<String>,
    icon_url: Option<String>,
) -> Option<Project> {
    let kind = ContentKind::named(project_type);
    let path = site_path(&kind)?;
    Some(Project {
        source: ProjectSource::Modrinth,
        url: format!("{SITE}/{path}/{slug}"),
        id,
        slug,
        kind,
        name: title,
        summary: non_empty(description),
        author: non_empty(author),
        icon_url: non_empty(icon_url),
        latest_files: Vec::new(),
    })
}

fn hit_project(hit: Hit) -> Option<ProjectHit> {
    let project = project_of(
        &hit.project_type,
        hit.project_id,
        hit.slug,
        hit.title,
        hit.description,
        hit.author,
        hit.icon_url,
    )?;
    Some(ProjectHit {
        project,
        downloads: hit.downloads,
    })
}

fn answered_project(answer: ProjectAnswer, author: Option<String>) -> Option<Project> {
    project_of(
        &answer.project_type,
        answer.id,
        answer.slug,
        answer.title,
        answer.description,
        author,
        answer.icon_url,
    )
}

/// The file a version stands for: the one marked primary, else the first.
fn primary_file(version: &Version) -> Option<&VersionFile> {
    version
        .files
        .iter()
        .find(|file| file.primary)
        .or_else(|| version.files.first())
}

/// `None` for a version without a usable file.
fn file_of(version: Version) -> Option<Listed> {
    let file = primary_file(&version)?.clone();
    listed_of(version, file)
}

/// The version as one of its files, `None` when that file has no SHA-1.
fn listed_of(version: Version, file: VersionFile) -> Option<Listed> {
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

fn page_of(files: &[ContentFile], page: ContentPage) -> ContentFiles {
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

/// One page's pagination for a list of `total` items.
pub(crate) fn pagination(page: u32, limit: u32, total: u64) -> Pagination {
    let total = u32::try_from(total).unwrap_or(u32::MAX);
    Pagination {
        page,
        limit,
        total,
        total_pages: total.div_ceil(limit),
    }
}

fn json_list(items: &[String]) -> String {
    serde_json::to_string(items).unwrap_or_default()
}

fn loaders_of(kind: &ContentKind, loader: &ContentLoader) -> Vec<ContentLoader> {
    match kind {
        ContentKind::Mod => loader.loads(),
        _ => vec![loader.clone()],
    }
}

fn environment_facets(environment: ContentEnvironment) -> [Vec<String>; 2] {
    let (needed, other) = match environment {
        ContentEnvironment::Client => ("client_side", "server_side"),
        ContentEnvironment::Server => ("server_side", "client_side"),
    };
    [
        vec![format!("{needed}:required"), format!("{needed}:optional")],
        vec![format!("{other}:optional"), format!("{other}:unsupported")],
    ]
}

fn updated_facet(age: ContentAge, now: SystemTime) -> String {
    let now = now
        .duration_since(UNIX_EPOCH)
        .map(|since| since.as_secs())
        .unwrap_or_default();
    format!("modified_timestamp>={}", now.saturating_sub(age.seconds()))
}

fn category_name(tag: &str) -> String {
    match tag {
        "worldgen" => "World Generation".to_owned(),
        "vanilla-like" => "Vanilla-like".to_owned(),
        "semi-realistic" => "Semi-realistic".to_owned(),
        _ => tag
            .split('-')
            .map(|word| {
                let mut letters = word.chars();
                letters
                    .next()
                    .map(|first| first.to_uppercase().chain(letters).collect::<String>())
                    .unwrap_or_default()
            })
            .collect::<Vec<_>>()
            .join(" "),
    }
}

fn header_seconds(response: &Response, name: &str) -> Option<u64> {
    response
        .headers()
        .get(name)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
}

impl Modrinth {
    /// Asks Modrinth's public API.
    pub fn new() -> Result<Self, reqwest::Error> {
        Self::at(MODRINTH_API)
    }

    /// Asks a Modrinth API at `base_url`, for a stand-in in tests.
    pub fn at(base_url: &str) -> Result<Self, reqwest::Error> {
        let http = Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .user_agent(USER_AGENT)
            .build()?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            not_before: Mutex::new(None),
            listing: Mutex::new(None),
        })
    }

    async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<T, ContentError> {
        self.ask(path, |http, url| http.get(url).query(query)).await
    }

    async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl Serialize,
    ) -> Result<T, ContentError> {
        self.ask(path, |http, url| http.post(url).json(body)).await
    }

    async fn ask<T: DeserializeOwned>(
        &self,
        path: &str,
        request: impl Fn(&Client, &str) -> RequestBuilder,
    ) -> Result<T, ContentError> {
        let site = ProjectSource::Modrinth;
        let url = format!("{}{path}", self.base_url);
        let mut retried = false;
        loop {
            self.wait_for_window().await?;
            let response =
                request(&self.http, &url)
                    .send()
                    .await
                    .map_err(|source| ContentError::Network {
                        site: site.clone(),
                        source,
                    })?;
            self.note_window(&response);
            let status = response.status();
            if status == StatusCode::TOO_MANY_REQUESTS && !retried {
                retried = true;
                let wait = header_seconds(&response, LIMIT_RESET)
                    .or_else(|| header_seconds(&response, RETRY_AFTER))
                    .map(Duration::from_secs)
                    .unwrap_or(WAIT_WHEN_NOT_TOLD)
                    .min(LONGEST_HOLD);
                log::info!("Modrinth refused {path} for its rate limit, asking again in {wait:?}");
                self.hold(wait);
                continue;
            }
            if status.is_success() {
                return response
                    .json()
                    .await
                    .map_err(|source| ContentError::Response { site, source });
            }
            if status == StatusCode::NOT_FOUND {
                return Err(ContentError::NotFound { site });
            }
            let status = status.as_u16();
            if status == 429 || status >= 500 {
                log::warn!("Modrinth answered {path} with {status}");
                return Err(ContentError::Unavailable { site, status });
            }
            let message = response.text().await.unwrap_or_default();
            log::warn!("Modrinth refused {path} with {status}: {message}");
            return Err(ContentError::Refused {
                site,
                status,
                message,
            });
        }
    }

    fn note_window(&self, response: &Response) {
        if header_seconds(response, LIMIT_REMAINING) != Some(0) {
            return;
        }
        if let Some(seconds) = header_seconds(response, LIMIT_RESET) {
            self.hold(Duration::from_secs(seconds));
        }
    }

    fn hold(&self, wait: Duration) {
        let until = Instant::now() + wait.min(LONGEST_HOLD);
        let mut not_before = self
            .not_before
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if not_before.is_none_or(|held| held < until) {
            *not_before = Some(until);
        }
    }

    async fn wait_for_window(&self) -> Result<(), ContentError> {
        let until = *self
            .not_before
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let Some(until) = until else {
            return Ok(());
        };
        let wait = until.saturating_duration_since(Instant::now());
        if wait.is_zero() {
            return Ok(());
        }
        if wait > LONGEST_WAIT {
            return Err(ContentError::Unavailable {
                site: ProjectSource::Modrinth,
                status: 429,
            });
        }
        log::info!("waiting {wait:?} for Modrinth's rate limit window");
        tokio::time::sleep(wait).await;
        Ok(())
    }

    /// Fills in the dependencies a version named only by another version, by asking for those versions' projects in one batch. One whose version is gone is left out and logged.
    async fn with_dependencies(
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

    fn remembered_listing(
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

    fn remember_listing(&self, project_id: &str, target: &ContentTarget, files: &[ContentFile]) {
        let listing = Listing {
            project_id: project_id.to_owned(),
            target: target.clone(),
            files: files.to_vec(),
            listed_at: Instant::now(),
        };
        *self.listing.lock().unwrap_or_else(PoisonError::into_inner) = Some(listing);
    }

    /// The modpack whose pack file has this SHA-1, as Modrinth publishes it: the version the file belongs to and its project. `None` when Modrinth does not know the hash, knows it as a file of something other than a modpack, or no longer has the project.
    pub async fn pack_of(&self, sha1: &str) -> Result<Option<ModrinthPack>, ContentError> {
        let plain = sha1.len() == SHA1_LENGTH && sha1.bytes().all(|byte| byte.is_ascii_hexdigit());
        if !plain {
            return Ok(None);
        }
        let query = [("algorithm", "sha1".to_owned())];
        let version: Version = match self.get(&format!("/version_file/{sha1}"), &query).await {
            Ok(version) => version,
            Err(ContentError::NotFound { .. }) => return Ok(None),
            Err(error) => return Err(error),
        };
        if !well_formed(&version.project_id) {
            return Ok(None);
        }
        let project: ProjectAnswer = match self
            .get(&format!("/project/{}", version.project_id), &[])
            .await
        {
            Ok(project) => project,
            Err(ContentError::NotFound { .. }) => {
                log::info!(
                    "the pack file is a version of {}, which is gone from Modrinth",
                    version.project_id
                );
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        if project.project_type != MODPACK_TYPE {
            log::info!(
                "the pack file is a file of {}, which is a {} on Modrinth, not a modpack",
                project.title,
                project.project_type
            );
            return Ok(None);
        }
        Ok(Some(ModrinthPack {
            project_id: project.id,
            version_id: version.id,
            name: project.title,
            summary: non_empty(project.description),
            icon_url: non_empty(project.icon_url),
            url: format!("{SITE}/{MODPACK_TYPE}/{}", project.slug),
        }))
    }

    /// A search of the query's kind, with `facets` in front of the ones the query's filters make. A hit of another kind than asked is left out.
    async fn search_within(
        &self,
        query: &ContentQuery,
        facets: Vec<Vec<String>>,
    ) -> Result<ContentSearch, ContentError> {
        let page = query.page.clamped();
        let mut facets = facets;
        facets.insert(0, vec![format!("project_type:{}", query.kind.name())]);
        for category in query.filters.categories.iter().take(CONTENT_CATEGORIES_MAX) {
            facets.push(vec![format!("categories:{category}")]);
        }
        if query.kind == ContentKind::Mod {
            if let Some(environment) = query.filters.environment {
                facets.extend(environment_facets(environment));
            }
        }
        if let Some(license) = &query.filters.license {
            facets.push(vec![format!("license:{license}")]);
        }
        if query.filters.open_source {
            facets.push(vec!["open_source:true".to_owned()]);
        }
        if let Some(age) = query.filters.updated_within {
            facets.push(vec![updated_facet(age, SystemTime::now())]);
        }
        let index = match query.filters.sort {
            Some(sort) => sort.name(),
            None if query.text.trim().is_empty() => "downloads",
            None => "relevance",
        };
        let parameters = [
            ("query", query.text.clone()),
            ("facets", serde_json::to_string(&facets).unwrap_or_default()),
            ("index", index.to_owned()),
            ("offset", page.offset().to_string()),
            ("limit", page.limit.to_string()),
        ];
        let answer: SearchAnswer = self.get("/search", &parameters).await?;
        Ok(ContentSearch {
            projects: answer
                .hits
                .into_iter()
                .filter_map(hit_project)
                .filter(|hit| hit.project.kind == query.kind)
                .collect(),
            pagination: pagination(page.page, page.limit, answer.total_hits),
        })
    }

    /// The projects a search finds by ID, those Modrinth lists. An unlisted project is not among them.
    async fn listed(&self, ids: &[&str]) -> Result<HashMap<String, Project>, ContentError> {
        let facet: Vec<String> = ids.iter().map(|id| format!("project_id:{id}")).collect();
        let query = [
            ("facets", format!("[{}]", json_list(&facet))),
            ("limit", ids.len().to_string()),
        ];
        let answer: SearchAnswer = self.get("/search", &query).await?;
        Ok(answer
            .hits
            .into_iter()
            .filter_map(hit_project)
            .map(|hit| (hit.project.id.clone(), hit.project))
            .collect())
    }
}

impl ContentSource for Modrinth {
    fn site(&self) -> ProjectSource {
        ProjectSource::Modrinth
    }

    async fn search(&self, query: &ContentQuery) -> Result<ContentSearch, ContentError> {
        let mut facets = Vec::new();
        if let Some(version) = &query.target.minecraft_version {
            facets.push(vec![format!("versions:{version}")]);
        }
        if query.kind.has_loader() {
            if let Some(loader) = &query.target.loader {
                let loaders = loaders_of(&query.kind, loader)
                    .iter()
                    .map(|loader| format!("categories:{}", loader.name()))
                    .collect();
                facets.push(loaders);
            }
        }
        self.search_within(query, facets).await
    }

    /// Modpacks on the loaders this launcher installs, narrowed like content: `filters.loader` picks one loader within `fit` (a facet group is an OR on Modrinth, so without it one group names every loader of the fit), and `filters.minecraft_version` picks one version within `fit`. Without a picked version no version facet is sent: a group naming every version of the fit makes Modrinth's search take many seconds, and a pack for older versions only is refused by its detail and at install instead.
    async fn search_packs(
        &self,
        query: &ContentQuery,
        fit: &PackFit,
    ) -> Result<ContentSearch, ContentError> {
        let loaders: Vec<String> = fit
            .loaders
            .iter()
            .filter(|loader| {
                query
                    .filters
                    .loader
                    .as_ref()
                    .is_none_or(|wanted| wanted == *loader)
            })
            .map(|loader| format!("categories:{}", loader.name()))
            .collect();
        let version = query
            .filters
            .minecraft_version
            .as_deref()
            .map(|wanted| fit.minecraft_versions.iter().any(|known| known == wanted));
        if loaders.is_empty() || version == Some(false) {
            let page = query.page.clamped();
            return Ok(ContentSearch {
                projects: Vec::new(),
                pagination: pagination(page.page, page.limit, 0),
            });
        }
        let mut facets = vec![loaders];
        if let Some(wanted) = &query.filters.minecraft_version {
            facets.push(vec![format!("versions:{wanted}")]);
        }
        let query = ContentQuery {
            kind: ContentKind::Modpack,
            ..query.clone()
        };
        self.search_within(&query, facets).await
    }

    /// Only the tags Modrinth heads "categories": the features, resolutions and performance tags of packs and shaders are left out.
    async fn categories(&self, kind: &ContentKind) -> Result<Vec<ContentCategory>, ContentError> {
        let tags: Vec<CategoryTag> = self.get("/tag/category", &[]).await?;
        Ok(tags
            .into_iter()
            .filter(|tag| tag.project_type == kind.name() && tag.header == "categories")
            .map(|tag| ContentCategory {
                name: category_name(&tag.name),
                id: tag.name,
                parent_id: None,
            })
            .collect())
    }

    async fn projects(&self, ids: &[&str]) -> Result<Vec<Project>, ContentError> {
        let mut asked: Vec<&str> = Vec::new();
        for id in ids {
            if well_formed(id) && !asked.contains(id) {
                asked.push(id);
            }
        }
        let mut found = HashMap::new();
        for ids in asked.chunks(SEARCH_MAX_LIMIT as usize) {
            found.extend(self.listed(ids).await?);
            let missing: Vec<String> = ids
                .iter()
                .filter(|id| !found.contains_key(**id))
                .map(|id| (*id).to_owned())
                .collect();
            if missing.is_empty() {
                continue;
            }
            let answers: Vec<ProjectAnswer> = self
                .get("/projects", &[("ids", json_list(&missing))])
                .await?;
            for answer in answers {
                if let Some(project) = answered_project(answer, None) {
                    found.insert(project.id.clone(), project);
                }
            }
        }
        Ok(asked.iter().filter_map(|id| found.remove(*id)).collect())
    }

    async fn project_details(&self, id: &str) -> Result<ProjectDetails, ContentError> {
        if !well_formed(id) {
            return Err(not_found());
        }
        let answer: ProjectAnswer = self.get(&format!("/project/{id}"), &[]).await?;
        let author = self
            .listed(&[&answer.id])
            .await?
            .remove(&answer.id)
            .and_then(|project| project.author);
        let description = non_empty(answer.body.clone());
        let license = answer.license.as_ref().and_then(|license| {
            non_empty(license.name.clone()).or_else(|| non_empty(license.id.clone()))
        });
        let mut categories = answer.categories.clone();
        categories.extend(answer.additional_categories.iter().cloned());
        let links = ProjectLinks {
            source: non_empty(answer.source_url.clone()),
            issues: non_empty(answer.issues_url.clone()),
            wiki: non_empty(answer.wiki_url.clone()),
            discord: non_empty(answer.discord_url.clone()),
        };
        let (downloads, followers) = (answer.downloads, answer.followers);
        let (created_at, updated_at) = (answer.published.clone(), answer.updated.clone());
        let gallery = answer
            .gallery
            .iter()
            .map(|picture| picture.url.clone())
            .collect();
        let project = answered_project(answer, author).ok_or_else(not_found)?;
        Ok(ProjectDetails {
            project,
            description,
            downloads,
            followers,
            categories,
            license,
            links,
            created_at,
            updated_at,
            gallery,
        })
    }

    async fn files(
        &self,
        project_id: &str,
        target: &ContentTarget,
        page: ContentPage,
    ) -> Result<ContentFiles, ContentError> {
        if !well_formed(project_id) {
            return Err(not_found());
        }
        if let Some(files) = self.remembered_listing(project_id, target) {
            return Ok(page_of(&files, page));
        }
        let project: ProjectAnswer = self.get(&format!("/project/{project_id}"), &[]).await?;
        let kind = ContentKind::named(&project.project_type);
        if site_path(&kind).is_none() {
            return Err(not_found());
        }
        let mut query = Vec::new();
        if let Some(version) = &target.minecraft_version {
            query.push(("game_versions", json_list(std::slice::from_ref(version))));
        }
        if kind.has_loader() {
            if let Some(loader) = &target.loader {
                let loaders: Vec<String> = loaders_of(&kind, loader)
                    .iter()
                    .map(|loader| loader.name().to_owned())
                    .collect();
                query.push(("loaders", json_list(&loaders)));
            }
        }
        let versions: Vec<Version> = self
            .get(&format!("/project/{}/version", project.id), &query)
            .await?;
        let listed = versions.into_iter().filter_map(file_of).collect();
        let files = self.with_dependencies(listed).await?;
        self.remember_listing(project_id, target, &files);
        Ok(page_of(&files, page))
    }

    async fn file(&self, id: &str) -> Result<ContentFile, ContentError> {
        if !well_formed(id) {
            return Err(not_found());
        }
        let version: Version = self.get(&format!("/version/{id}"), &[]).await?;
        let listed = file_of(version).ok_or_else(not_found)?;
        self.with_dependencies(vec![listed])
            .await?
            .pop()
            .ok_or_else(not_found)
    }

    /// Modrinth answers many versions at once by their IDs, in no set order.
    async fn files_by_id(&self, ids: &[&str]) -> Result<Vec<ContentFile>, ContentError> {
        let mut asked: Vec<String> = Vec::new();
        for id in ids {
            if well_formed(id) && !asked.iter().any(|known| known == id) {
                asked.push((*id).to_owned());
            }
        }
        let mut listed = Vec::new();
        for chunk in asked.chunks(VERSIONS_BATCH) {
            let versions: Vec<Version> =
                self.get("/versions", &[("ids", json_list(chunk))]).await?;
            listed.extend(versions.into_iter().filter_map(file_of));
        }
        let mut files = self.with_dependencies(listed).await?;
        let mut ordered = Vec::new();
        for id in asked {
            if let Some(index) = files.iter().position(|file| file.id == id) {
                ordered.push(files.swap_remove(index));
            }
        }
        Ok(ordered)
    }

    /// The version alone, without its dependencies: Modrinth sends the changelog with it.
    async fn changelog(
        &self,
        project_id: &str,
        file_id: &str,
    ) -> Result<Option<String>, ContentError> {
        if !well_formed(project_id) || !well_formed(file_id) {
            return Err(not_found());
        }
        let version: Version = self.get(&format!("/version/{file_id}"), &[]).await?;
        if version.project_id != project_id {
            return Err(not_found());
        }
        Ok(non_empty(version.changelog))
    }

    /// One request by hash for the mods, one for the rest: Modrinth answers the newest version for every hash at once.
    async fn newest(
        &self,
        installed: &[InstalledContent],
        target: &ContentTarget,
        level: ReleaseLevel,
    ) -> Result<Vec<NewestFile>, ContentError> {
        let mut newest = Vec::new();
        for mods in [true, false] {
            let group: Vec<&InstalledContent> = installed
                .iter()
                .filter(|file| (file.kind == ContentKind::Mod) == mods)
                .filter(|file| !file.sha1.is_empty())
                .collect();
            if group.is_empty() {
                continue;
            }
            let loaders = target
                .loader
                .as_ref()
                .filter(|_| mods)
                .map(ContentLoader::loads)
                .unwrap_or_default();
            let question = UpdateQuestion {
                hashes: group.iter().map(|file| file.sha1.as_str()).collect(),
                algorithm: "sha1",
                loaders: loaders.iter().map(ContentLoader::name).collect(),
                game_versions: target
                    .minecraft_version
                    .as_deref()
                    .map(|version| vec![version])
                    .unwrap_or_default(),
                version_types: level.names(),
            };
            let answer: HashMap<String, Version> =
                self.post("/version_files/update", &question).await?;
            let known: HashMap<String, Version> = if level == ReleaseLevel::Alpha {
                HashMap::new()
            } else {
                let hashes = HashesQuestion {
                    hashes: group.iter().map(|file| file.sha1.as_str()).collect(),
                    algorithm: "sha1",
                };
                self.post("/version_files", &hashes).await?
            };
            for file in group {
                let Some(version) = answer.get(&file.sha1) else {
                    continue;
                };
                if version.id == file.file_id {
                    continue;
                }
                if let Some(installed) = known.get(&file.sha1) {
                    if let (Some(newer), Some(older)) =
                        (&version.date_published, &installed.date_published)
                    {
                        if newer <= older {
                            continue;
                        }
                    }
                }
                let Some(primary) = primary_file(version) else {
                    continue;
                };
                newest.push(NewestFile {
                    project_id: version.project_id.clone(),
                    installed_id: file.file_id.clone(),
                    file_id: version.id.clone(),
                    file_name: primary.filename.clone(),
                    version: non_empty(version.version_number.clone()),
                });
            }
        }
        Ok(newest)
    }

    /// One request with every hash, then one for the projects of the versions it named. A version is taken as the file of it that carries the asked hash, never as another file of the same version.
    async fn identify(&self, files: &[HashedFile]) -> Result<Vec<IdentifiedFile>, ContentError> {
        let mut hashes: Vec<&str> = Vec::new();
        for file in files {
            if !file.sha1.is_empty() && !hashes.contains(&file.sha1.as_str()) {
                hashes.push(&file.sha1);
            }
        }
        if hashes.is_empty() {
            return Ok(Vec::new());
        }
        let question = HashesQuestion {
            hashes,
            algorithm: "sha1",
        };
        let answer: HashMap<String, Version> = self.post("/version_files", &question).await?;
        let mut versions: Vec<(String, Option<String>)> = Vec::new();
        let mut listed = Vec::new();
        for (sha1, version) in answer {
            let Some(file) = version
                .files
                .iter()
                .find(|file| file.hashes.sha1.as_deref() == Some(sha1.as_str()))
                .cloned()
            else {
                continue;
            };
            let version_number = non_empty(version.version_number.clone());
            if let Some(entry) = listed_of(version, file) {
                versions.push((sha1, version_number));
                listed.push(entry);
            }
        }
        let found = self.with_dependencies(listed).await?;
        let ids: Vec<&str> = found.iter().map(|file| file.project_id.as_str()).collect();
        let projects = self.projects(&ids).await?;
        let by_id: HashMap<&str, &Project> = projects
            .iter()
            .map(|project| (project.id.as_str(), project))
            .collect();
        let mut identified = Vec::new();
        for file in files {
            let Some(index) = versions.iter().position(|(sha1, _)| *sha1 == file.sha1) else {
                continue;
            };
            let Some(project) = by_id.get(found[index].project_id.as_str()) else {
                continue;
            };
            identified.push(IdentifiedFile {
                sha1: file.sha1.clone(),
                project: (*project).clone(),
                file: found[index].clone(),
                version: versions[index].1.clone(),
            });
        }
        Ok(identified)
    }
}

#[cfg(test)]
mod tests {
    use launcher_api::{ContentFilters, ContentSort};

    use super::*;
    use crate::testing::Site;

    const SEARCH: &str = r#"{"hits":[
        {"project_id":"AANobbMI","project_type":"mod","slug":"sodium","author":"jellysquid3","title":"Sodium","description":"A high-performance rendering engine.","categories":["neoforge","optimization"],"downloads":238232231,"icon_url":"https://cdn.modrinth.com/data/AANobbMI/icon_96.webp"},
        {"project_id":"1KVo5zza","project_type":"modpack","slug":"fabulously-optimized","author":"robotkoer","title":"Fabulously Optimized","description":"","downloads":1,"icon_url":null}
    ],"offset":40,"limit":20,"total_hits":21169}"#;
    const PROJECT: &str = r#"{"id":"AANobbMI","slug":"sodium","project_type":"mod","team":"4reLOAKe","title":"Sodium","description":"A high-performance rendering engine.","body":"**Latest News**","published":"2021-01-03T00:53:34.185936Z","updated":"2026-09-20T21:27:09.277251Z","license":{"id":"LicenseRef-Polyform-Shield-1.0.0","name":"","url":"https://example.com/LICENSE.md"},"downloads":238575528,"followers":41513,"categories":["optimization"],"additional_categories":["utility"],"icon_url":"https://cdn.modrinth.com/data/AANobbMI/icon_96.webp","issues_url":"https://github.com/CaffeineMC/sodium/issues","source_url":"https://github.com/CaffeineMC/sodium","wiki_url":null,"discord_url":"https://caffeinemc.net/discord","gallery":[{"url":"https://cdn.modrinth.com/data/AANobbMI/images/one.webp","featured":true},{"url":"https://cdn.modrinth.com/data/AANobbMI/images/two.webp","featured":false}]}"#;
    const PACK_PROJECT: &str = r#"{"id":"HVnmMxH1","slug":"faithful","project_type":"resourcepack","title":"Faithful 32x","description":"Double resolution","icon_url":null,"categories":[],"gallery":[]}"#;
    const MODPACK_PROJECT: &str = r#"{"id":"1KVo5zza","slug":"fabulously-optimized","project_type":"modpack","title":"Fabulously Optimized","description":"","icon_url":null,"categories":[],"gallery":[]}"#;
    const DEPENDENCY_VERSION: &str = r#"{"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"someVers","project_id":"ByVersio","name":"Needed 1.0","version_number":"1.0","changelog":null,"date_published":null,"downloads":1,"version_type":"release","files":[],"dependencies":[]}"#;
    const VERSIONS: &str = r#"[
        {"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"uMOpc5uV","project_id":"AANobbMI","name":"Sodium 0.8.13 for NeoForge 1.21.1","version_number":"mc1.21.1-0.8.13-neoforge","changelog":"Fixes.","date_published":"2026-08-28T20:55:02.593669Z","downloads":984336,"version_type":"release","files":[
            {"hashes":{"sha512":"4f53","sha1":"1757289be21ed18db5b0d90703fa3db1b2de5693"},"url":"https://cdn.modrinth.com/data/AANobbMI/versions/uMOpc5uV/sodium-neoforge-0.8.13%2Bmc1.21.1.jar","filename":"sodium-neoforge-0.8.13+mc1.21.1.jar","primary":true,"size":1292934},
            {"hashes":{"sha512":"0000","sha1":"0000000000000000000000000000000000000000"},"url":"https://cdn.modrinth.com/sources.jar","filename":"sodium-sources.jar","primary":false,"size":1}
        ],"dependencies":[
            {"version_id":null,"project_id":"P7dR8mSH","file_name":null,"dependency_type":"required"},
            {"version_id":null,"project_id":"EE4vxUHj","file_name":null,"dependency_type":"optional"},
            {"version_id":null,"project_id":"Bh37bMuy","file_name":null,"dependency_type":"embedded"},
            {"version_id":"someVers","project_id":null,"file_name":null,"dependency_type":"required"}
        ]},
        {"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"jfHZ5pyN","project_id":"AANobbMI","name":"Sodium 0.8.13-beta.2","version_number":"beta","changelog":"","date_published":"2026-08-07T00:00:00Z","downloads":10,"version_type":"beta","files":[
            {"hashes":{"sha512":"4f53","sha1":"af462fb82fb1f565397aa2709076413382578bc7"},"url":"https://cdn.modrinth.com/beta.jar","filename":"sodium-beta.jar","primary":false,"size":7}
        ],"dependencies":[]},
        {"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"noFiles0","project_id":"AANobbMI","name":"Broken","version_number":"x","changelog":null,"date_published":null,"downloads":0,"version_type":"alpha","files":[],"dependencies":[]}
    ]"#;

    fn modrinth(site: &Site) -> Modrinth {
        Modrinth::at(&site.url()).unwrap()
    }

    fn query(text: &str, kind: ContentKind) -> ContentQuery {
        ContentQuery {
            text: text.into(),
            kind,
            target: ContentTarget {
                minecraft_version: Some("1.21.1".into()),
                loader: Some(ContentLoader::Neoforge),
            },
            filters: ContentFilters::default(),
            page: ContentPage { page: 2, limit: 20 },
        }
    }

    #[tokio::test]
    async fn search_asks_with_facets_and_names_the_launcher() {
        let site = Site::open().await;
        site.page("/search", SEARCH);

        let found = modrinth(&site)
            .search(&query("sodium", ContentKind::Mod))
            .await
            .unwrap();

        assert_eq!(found.projects.len(), 1, "the modpack is not content");
        let sodium = &found.projects[0];
        assert_eq!(sodium.project.source, ProjectSource::Modrinth);
        assert_eq!(sodium.project.id, "AANobbMI");
        assert_eq!(sodium.project.slug, "sodium");
        assert_eq!(sodium.project.kind, ContentKind::Mod);
        assert_eq!(sodium.project.name, "Sodium");
        assert_eq!(
            sodium.project.summary.as_deref(),
            Some("A high-performance rendering engine.")
        );
        assert_eq!(sodium.project.author.as_deref(), Some("jellysquid3"));
        assert!(sodium
            .project
            .icon_url
            .as_deref()
            .unwrap()
            .ends_with(".webp"));
        assert_eq!(sodium.project.url, "https://modrinth.com/mod/sodium");
        assert_eq!(sodium.downloads, 238232231);
        assert_eq!(
            found.pagination,
            Pagination {
                page: 2,
                limit: 20,
                total: 21169,
                total_pages: 1059
            }
        );
        let targets = site.targets();
        assert_eq!(
            targets,
            [
                r#"GET /search?query=sodium&facets=[["project_type:mod"],["versions:1.21.1"],["categories:neoforge"]]&index=relevance&offset=40&limit=20"#
            ]
        );
        let head = &site.requests()[0];
        let user_agent = head
            .lines()
            .find_map(|line| line.strip_prefix("user-agent: "))
            .expect("a User-Agent is sent");
        assert!(
            user_agent.starts_with("matejhozlar/createrington-launcher/0.")
                && user_agent.ends_with(" (createrington.com)"),
            "{user_agent}"
        );
    }

    #[tokio::test]
    async fn search_without_text_lists_the_most_downloaded_and_a_pack_has_no_loader() {
        let site = Site::open().await;
        site.page("/search", SEARCH);

        modrinth(&site)
            .search(&query("", ContentKind::Resourcepack))
            .await
            .unwrap();

        assert_eq!(
            site.targets(),
            [
                r#"GET /search?query=&facets=[["project_type:resourcepack"],["versions:1.21.1"]]&index=downloads&offset=40&limit=20"#
            ]
        );
    }

    fn fit() -> PackFit {
        PackFit {
            loaders: vec![ContentLoader::Neoforge, ContentLoader::Fabric],
            minecraft_versions: vec!["1.21.1".into(), "1.20.1".into()],
        }
    }

    #[tokio::test]
    async fn pack_search_names_every_loader_of_the_fit_in_one_group_and_no_version() {
        let site = Site::open().await;
        site.page("/search", SEARCH);
        let modrinth = modrinth(&site);
        let query = ContentQuery {
            text: "optimized".into(),
            kind: ContentKind::Mod,
            target: ContentTarget::default(),
            filters: ContentFilters {
                categories: vec!["optimization".into()],
                ..ContentFilters::default()
            },
            page: ContentPage::default(),
        };

        let found = modrinth.search_packs(&query, &fit()).await.unwrap();

        assert_eq!(found.projects.len(), 1, "the mod is not a pack");
        assert_eq!(found.projects[0].project.kind, ContentKind::Modpack);
        assert_eq!(
            found.projects[0].project.url,
            "https://modrinth.com/modpack/fabulously-optimized"
        );
        assert_eq!(
            site.targets(),
            [
                r#"GET /search?query=optimized&facets=[["project_type:modpack"],["categories:neoforge","categories:fabric"],["categories:optimization"]]&index=relevance&offset=0&limit=20"#
            ]
        );
    }

    #[tokio::test]
    async fn pack_search_narrows_to_the_picked_loader_and_version_within_the_fit() {
        let site = Site::open().await;
        site.page("/search", SEARCH);
        let modrinth = modrinth(&site);
        let query = ContentQuery {
            text: String::new(),
            kind: ContentKind::Modpack,
            target: ContentTarget::default(),
            filters: ContentFilters {
                loader: Some(ContentLoader::Fabric),
                minecraft_version: Some("1.20.1".into()),
                ..ContentFilters::default()
            },
            page: ContentPage::default(),
        };

        modrinth.search_packs(&query, &fit()).await.unwrap();

        assert_eq!(
            site.targets(),
            [
                r#"GET /search?query=&facets=[["project_type:modpack"],["categories:fabric"],["versions:1.20.1"]]&index=downloads&offset=0&limit=20"#
            ]
        );

        for filters in [
            ContentFilters {
                loader: Some(ContentLoader::Forge),
                ..ContentFilters::default()
            },
            ContentFilters {
                minecraft_version: Some("1.18.2".into()),
                ..ContentFilters::default()
            },
        ] {
            let outside = ContentQuery {
                filters,
                ..query.clone()
            };
            let found = modrinth.search_packs(&outside, &fit()).await.unwrap();
            assert!(found.projects.is_empty());
            assert_eq!(found.pagination.total, 0);
        }
        assert_eq!(
            site.targets().len(),
            1,
            "a loader or version outside the fit asks nothing"
        );
    }

    #[test]
    fn a_pack_version_fits_by_one_of_its_loaders_and_one_of_its_versions() {
        let version: Version = serde_json::from_str(DEPENDENCY_VERSION).unwrap();
        let mut file = file_of(Version {
            files: vec![VersionFile {
                hashes: Hashes {
                    sha1: Some("1757289be21ed18db5b0d90703fa3db1b2de5693".into()),
                },
                url: "https://cdn.modrinth.com/pack.mrpack".into(),
                filename: "pack.mrpack".into(),
                primary: true,
                size: 1,
            }],
            ..version
        })
        .unwrap()
        .file;
        assert!(fit().fits(&file));
        file.loaders = vec![ContentLoader::Forge, ContentLoader::Fabric];
        assert!(fit().fits(&file));
        file.loaders = vec![ContentLoader::Quilt];
        assert!(!fit().fits(&file));
        file.loaders = vec![ContentLoader::Fabric];
        file.game_versions = vec!["1.18.2".into()];
        assert!(!fit().fits(&file));
        file.game_versions = vec!["1.18.2".into(), "1.20.1".into()];
        assert!(fit().fits(&file));
    }

    #[tokio::test]
    async fn filters_become_facets_and_the_sort_its_index() {
        let site = Site::open().await;
        site.page("/search", SEARCH);
        let filtered = |kind, environment| ContentQuery {
            filters: ContentFilters {
                categories: vec!["storage".into(), "utility".into()],
                sort: Some(ContentSort::Newest),
                environment: Some(environment),
                ..ContentFilters::default()
            },
            ..query("chest", kind)
        };

        modrinth(&site)
            .search(&filtered(ContentKind::Mod, ContentEnvironment::Client))
            .await
            .unwrap();
        modrinth(&site)
            .search(&filtered(ContentKind::Mod, ContentEnvironment::Server))
            .await
            .unwrap();
        modrinth(&site)
            .search(&filtered(ContentKind::Shader, ContentEnvironment::Client))
            .await
            .unwrap();

        assert_eq!(
            site.targets(),
            [
                r#"GET /search?query=chest&facets=[["project_type:mod"],["versions:1.21.1"],["categories:neoforge"],["categories:storage"],["categories:utility"],["client_side:required","client_side:optional"],["server_side:optional","server_side:unsupported"]]&index=newest&offset=40&limit=20"#,
                r#"GET /search?query=chest&facets=[["project_type:mod"],["versions:1.21.1"],["categories:neoforge"],["categories:storage"],["categories:utility"],["server_side:required","server_side:optional"],["client_side:optional","client_side:unsupported"]]&index=newest&offset=40&limit=20"#,
                r#"GET /search?query=chest&facets=[["project_type:shader"],["versions:1.21.1"],["categories:storage"],["categories:utility"]]&index=newest&offset=40&limit=20"#,
            ]
        );
    }

    #[tokio::test]
    async fn a_license_open_source_and_an_age_become_facets_for_every_kind() {
        let site = Site::open().await;
        site.page("/search", SEARCH);
        let query = ContentQuery {
            filters: ContentFilters {
                license: Some("MIT".into()),
                open_source: true,
                updated_within: Some(ContentAge::Week),
                ..ContentFilters::default()
            },
            ..query("", ContentKind::Resourcepack)
        };

        modrinth(&site).search(&query).await.unwrap();

        let target = &site.targets()[0];
        assert!(
            target.starts_with(r#"GET /search?query=&facets=[["project_type:resourcepack"],["versions:1.21.1"],["license:MIT"],["open_source:true"],["modified_timestamp>="#),
            "{target}"
        );
    }

    #[tokio::test]
    async fn no_more_categories_are_sent_than_curseforge_takes() {
        let site = Site::open().await;
        site.page("/search", SEARCH);
        let query = ContentQuery {
            filters: ContentFilters {
                categories: (1..=12).map(|id| format!("c{id}")).collect(),
                ..ContentFilters::default()
            },
            ..query("", ContentKind::Shader)
        };

        modrinth(&site).search(&query).await.unwrap();

        let target = &site.targets()[0];
        assert!(target.contains(r#"["categories:c10"]"#), "{target}");
        assert!(!target.contains(r#"["categories:c11"]"#), "{target}");
    }

    #[test]
    fn an_age_counts_back_from_now() {
        let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
        assert_eq!(
            updated_facet(ContentAge::Week, now),
            "modified_timestamp>=1799395200"
        );
        assert_eq!(
            updated_facet(ContentAge::Year, UNIX_EPOCH),
            "modified_timestamp>=0"
        );
    }

    #[tokio::test]
    async fn categories_are_the_tags_headed_categories_of_the_kind_with_readable_names() {
        let site = Site::open().await;
        site.page(
            "/tag/category",
            r#"[
                {"icon":"<svg></svg>","name":"game-mechanics","project_type":"mod","header":"categories"},
                {"icon":"<svg></svg>","name":"worldgen","project_type":"mod","header":"categories"},
                {"icon":"<svg></svg>","name":"vanilla-like","project_type":"resourcepack","header":"categories"},
                {"icon":"<svg></svg>","name":"128x","project_type":"resourcepack","header":"resolutions"},
                {"icon":"<svg></svg>","name":"bloom","project_type":"shader","header":"features"}
            ]"#,
        );
        let modrinth = modrinth(&site);

        let mods = modrinth.categories(&ContentKind::Mod).await.unwrap();
        let packs = modrinth
            .categories(&ContentKind::Resourcepack)
            .await
            .unwrap();
        let shaders = modrinth.categories(&ContentKind::Shader).await.unwrap();

        let named = |found: &[ContentCategory]| -> Vec<(String, String)> {
            found
                .iter()
                .map(|category| (category.id.clone(), category.name.clone()))
                .collect()
        };
        assert_eq!(
            named(&mods),
            [
                ("game-mechanics".into(), "Game Mechanics".into()),
                ("worldgen".into(), "World Generation".into()),
            ]
        );
        assert_eq!(
            named(&packs),
            [("vanilla-like".into(), "Vanilla-like".into())]
        );
        assert!(shaders.is_empty());
        assert!(mods.iter().all(|category| category.parent_id.is_none()));
    }

    #[tokio::test]
    async fn projects_are_found_by_id_in_one_search_and_unlisted_ones_looked_up() {
        let site = Site::open().await;
        site.page("/search", SEARCH);
        site.page("/projects", &format!("[{PACK_PROJECT}]"));

        let found = modrinth(&site)
            .projects(&["HVnmMxH1", "AANobbMI", "1KVo5zza", "AANobbMI", "gone0000"])
            .await
            .unwrap();

        assert_eq!(found.len(), 3);
        assert_eq!(found[0].id, "HVnmMxH1");
        assert_eq!(found[0].kind, ContentKind::Resourcepack);
        assert_eq!(found[0].author, None);
        assert_eq!(found[0].url, "https://modrinth.com/resourcepack/faithful");
        assert_eq!(found[1].id, "AANobbMI");
        assert_eq!(found[1].author.as_deref(), Some("jellysquid3"));
        assert_eq!(found[2].id, "1KVo5zza");
        assert_eq!(found[2].kind, ContentKind::Modpack);
        assert_eq!(
            found[2].url,
            "https://modrinth.com/modpack/fabulously-optimized"
        );
        assert_eq!(
            site.targets(),
            [
                r#"GET /search?facets=[["project_id:HVnmMxH1","project_id:AANobbMI","project_id:1KVo5zza","project_id:gone0000"]]&limit=4"#,
                r#"GET /projects?ids=["HVnmMxH1","gone0000"]"#
            ]
        );
    }

    #[tokio::test]
    async fn no_project_is_asked_for_with_no_ids() {
        let site = Site::open().await;

        let found = modrinth(&site).projects(&["", " "]).await.unwrap();

        assert!(found.is_empty());
        assert!(site.requests().is_empty());
    }

    #[tokio::test]
    async fn details_hold_everything_the_site_tells_and_the_author_from_the_listing() {
        let site = Site::open().await;
        site.page("/project/sodium", PROJECT);
        site.page("/search", SEARCH);

        let details = modrinth(&site).project_details("sodium").await.unwrap();

        assert_eq!(details.project.id, "AANobbMI");
        assert_eq!(details.project.author.as_deref(), Some("jellysquid3"));
        assert_eq!(details.description.as_deref(), Some("**Latest News**"));
        assert_eq!(details.downloads, Some(238575528));
        assert_eq!(details.followers, Some(41513));
        assert_eq!(details.categories, ["optimization", "utility"]);
        assert_eq!(
            details.license.as_deref(),
            Some("LicenseRef-Polyform-Shield-1.0.0")
        );
        assert_eq!(
            details.links.source.as_deref(),
            Some("https://github.com/CaffeineMC/sodium")
        );
        assert_eq!(details.links.wiki, None);
        assert!(details.links.discord.is_some() && details.links.issues.is_some());
        assert_eq!(
            details.created_at.as_deref(),
            Some("2021-01-03T00:53:34.185936Z")
        );
        assert!(details.updated_at.is_some());
        assert_eq!(details.gallery.len(), 2);
        assert_eq!(
            site.targets(),
            [
                "GET /project/sodium",
                r#"GET /search?facets=[["project_id:AANobbMI"]]&limit=1"#
            ]
        );
    }

    #[tokio::test]
    async fn missing_project_is_not_found() {
        let site = Site::open().await;

        let error = modrinth(&site).project_details("nope").await.unwrap_err();

        assert!(matches!(error, ContentError::NotFound { .. }));
        assert_eq!(*error.site(), ProjectSource::Modrinth);
    }

    #[tokio::test]
    async fn files_are_filtered_by_the_target_paged_and_read_with_their_dependencies() {
        let site = Site::open().await;
        site.page("/project/AANobbMI", PROJECT);
        site.page("/project/AANobbMI/version", VERSIONS);
        site.page("/versions", &format!("[{DEPENDENCY_VERSION}]"));
        let target = ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: Some(ContentLoader::Neoforge),
        };
        let modrinth = modrinth(&site);

        let listed = modrinth
            .files("AANobbMI", &target, ContentPage { page: 0, limit: 1 })
            .await
            .unwrap();

        assert_eq!(listed.files.len(), 1);
        assert_eq!(
            listed.pagination,
            Pagination {
                page: 0,
                limit: 1,
                total: 2,
                total_pages: 2
            }
        );
        let file = &listed.files[0];
        assert_eq!(file.source, ProjectSource::Modrinth);
        assert_eq!(file.id, "uMOpc5uV");
        assert_eq!(file.project_id, "AANobbMI");
        assert_eq!(file.file_name, "sodium-neoforge-0.8.13+mc1.21.1.jar");
        assert_eq!(file.size, 1292934);
        assert_eq!(file.sha1, "1757289be21ed18db5b0d90703fa3db1b2de5693");
        assert_eq!(
            file.page_url,
            "https://modrinth.com/project/AANobbMI/version/uMOpc5uV"
        );
        assert_eq!(file.download.served_by, PackFileSource::Modrinth);
        assert!(file
            .download
            .url
            .as_deref()
            .unwrap()
            .ends_with("sodium-neoforge-0.8.13%2Bmc1.21.1.jar"));
        assert_eq!(file.display_name, "Sodium 0.8.13 for NeoForge 1.21.1");
        assert_eq!(file.release_type, ReleaseType::Release);
        assert_eq!(
            file.published_at.as_deref(),
            Some("2026-08-28T20:55:02.593669Z")
        );
        assert_eq!(file.game_versions, ["1.21.1"]);
        assert_eq!(file.loaders, [ContentLoader::Neoforge]);
        assert_eq!(file.downloads, Some(984336));
        assert_eq!(file.changelog.as_deref(), Some("Fixes."));
        assert_eq!(file.dependencies.len(), 3);
        assert_eq!(file.dependencies[0].project_id, "P7dR8mSH");
        assert!(file.dependencies[0].required);
        assert_eq!(file.dependencies[1].project_id, "EE4vxUHj");
        assert!(!file.dependencies[1].required);
        assert_eq!(
            file.dependencies[2].project_id, "ByVersio",
            "a dependency named by a version is looked up"
        );
        assert!(file.dependencies[2].required);
        assert_eq!(
            site.targets(),
            [
                "GET /project/AANobbMI",
                r#"GET /project/AANobbMI/version?game_versions=["1.21.1"]&loaders=["neoforge"]"#,
                r#"GET /versions?ids=["someVers"]"#
            ]
        );

        let second = modrinth
            .files("AANobbMI", &target, ContentPage { page: 1, limit: 1 })
            .await
            .unwrap();

        let beta = &second.files[0];
        assert_eq!(beta.id, "jfHZ5pyN");
        assert_eq!(beta.release_type, ReleaseType::Beta);
        assert_eq!(beta.file_name, "sodium-beta.jar", "the only file is taken");
        assert_eq!(beta.changelog, None);
        assert_eq!(
            site.requests().len(),
            3,
            "the next page comes from the last listing"
        );

        let other_target = ContentTarget::default();
        modrinth
            .files("AANobbMI", &other_target, ContentPage::default())
            .await
            .unwrap();
        assert_eq!(
            site.targets()[3..],
            [
                "GET /project/AANobbMI".to_owned(),
                "GET /project/AANobbMI/version".to_owned(),
                r#"GET /versions?ids=["someVers"]"#.to_owned(),
            ],
            "another target is listed anew"
        );
    }

    #[tokio::test]
    async fn a_dependency_whose_version_is_gone_is_left_out() {
        let site = Site::open().await;
        let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
        site.page("/version/uMOpc5uV", &versions[0].to_string());
        site.page("/versions", "[]");

        let file = modrinth(&site).file("uMOpc5uV").await.unwrap();

        assert_eq!(file.dependencies.len(), 2);
        assert_eq!(
            site.targets(),
            ["GET /version/uMOpc5uV", r#"GET /versions?ids=["someVers"]"#]
        );
    }

    #[tokio::test]
    async fn files_of_a_project_of_an_unknown_kind_are_not_listed_but_a_modpacks_are() {
        let site = Site::open().await;
        site.page(
            "/project/plugin00",
            &MODPACK_PROJECT
                .replace("1KVo5zza", "plugin00")
                .replace("\"modpack\"", "\"plugin\""),
        );
        site.page("/project/1KVo5zza", MODPACK_PROJECT);
        site.page("/project/1KVo5zza/version", "[]");

        let error = modrinth(&site)
            .files(
                "plugin00",
                &ContentTarget::default(),
                ContentPage::default(),
            )
            .await
            .unwrap_err();

        assert!(matches!(error, ContentError::NotFound { .. }));
        assert_eq!(site.requests().len(), 1);

        let listed = modrinth(&site)
            .files(
                "1KVo5zza",
                &ContentTarget::default(),
                ContentPage::default(),
            )
            .await
            .unwrap();

        assert!(listed.files.is_empty());
        assert_eq!(site.targets()[2], "GET /project/1KVo5zza/version");
    }

    #[tokio::test]
    async fn an_id_that_is_not_modrinths_names_nothing_without_a_request() {
        let site = Site::open().await;
        site.page("/search", SEARCH);
        let modrinth = modrinth(&site);

        for id in ["x/version", "a?b=c", "", ".", "..", "a#b", "%2F", "a b"] {
            let details = modrinth.project_details(id).await.unwrap_err();
            assert!(matches!(details, ContentError::NotFound { .. }), "{id:?}");
            let files = modrinth
                .files(id, &ContentTarget::default(), ContentPage::default())
                .await
                .unwrap_err();
            assert!(matches!(files, ContentError::NotFound { .. }), "{id:?}");
            let file = modrinth.file(id).await.unwrap_err();
            assert!(matches!(file, ContentError::NotFound { .. }), "{id:?}");
        }
        assert!(site.requests().is_empty());

        let found = modrinth.projects(&["a/b", "AANobbMI"]).await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(
            site.targets(),
            [r#"GET /search?facets=[["project_id:AANobbMI"]]&limit=1"#]
        );
    }

    #[tokio::test]
    async fn pages_are_asked_for_within_what_a_site_accepts() {
        let site = Site::open().await;
        site.page("/search", SEARCH);
        let mut query = query("sodium", ContentKind::Mod);
        query.page = ContentPage {
            page: 1,
            limit: 500,
        };

        let found = modrinth(&site).search(&query).await.unwrap();

        assert_eq!(found.pagination.limit, 50);
        assert!(site.targets()[0].ends_with("&offset=50&limit=50"));
    }

    #[tokio::test]
    async fn a_page_far_beyond_the_end_is_empty_instead_of_a_panic() {
        let site = Site::open().await;
        site.page("/project/AANobbMI", PROJECT);
        site.page("/project/AANobbMI/version", "[]");

        let listed = modrinth(&site)
            .files(
                "AANobbMI",
                &ContentTarget::default(),
                ContentPage {
                    page: u32::MAX,
                    limit: 50,
                },
            )
            .await
            .unwrap();

        assert!(listed.files.is_empty());
        assert_eq!(listed.pagination.page, u32::MAX);
    }

    #[tokio::test]
    async fn files_of_a_resource_pack_are_not_filtered_by_a_loader() {
        let site = Site::open().await;
        site.page("/project/faithful", PACK_PROJECT);
        site.page("/project/HVnmMxH1/version", "[]");
        let target = ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: Some(ContentLoader::Neoforge),
        };

        let listed = modrinth(&site)
            .files("faithful", &target, ContentPage::default())
            .await
            .unwrap();

        assert!(listed.files.is_empty());
        assert_eq!(listed.pagination.total_pages, 0);
        assert_eq!(
            site.targets()[1],
            r#"GET /project/HVnmMxH1/version?game_versions=["1.21.1"]"#
        );
    }

    #[tokio::test]
    async fn mods_for_quilt_are_asked_for_quilt_or_fabric_and_a_quilt_modpack_for_quilt_alone() {
        let site = Site::open().await;
        site.page("/search", SEARCH);
        site.page("/project/AANobbMI", PROJECT);
        site.page("/project/AANobbMI/version", "[]");
        site.page("/project/1KVo5zza", MODPACK_PROJECT);
        site.page("/project/1KVo5zza/version", "[]");
        let target = ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: Some(ContentLoader::Quilt),
        };
        let mut search = query("sodium", ContentKind::Mod);
        search.target = target.clone();
        let modrinth = modrinth(&site);

        modrinth.search(&search).await.unwrap();
        modrinth
            .files("AANobbMI", &target, ContentPage::default())
            .await
            .unwrap();
        modrinth
            .files("1KVo5zza", &target, ContentPage::default())
            .await
            .unwrap();

        let targets = site.targets();
        assert_eq!(
            targets[0],
            r#"GET /search?query=sodium&facets=[["project_type:mod"],["versions:1.21.1"],["categories:quilt","categories:fabric"]]&index=relevance&offset=40&limit=20"#
        );
        assert_eq!(
            targets[2],
            r#"GET /project/AANobbMI/version?game_versions=["1.21.1"]&loaders=["quilt","fabric"]"#
        );
        assert_eq!(
            targets[4],
            r#"GET /project/1KVo5zza/version?game_versions=["1.21.1"]&loaders=["quilt"]"#
        );
    }

    #[tokio::test]
    async fn files_of_a_missing_project_are_not_found() {
        let site = Site::open().await;

        let error = modrinth(&site)
            .files("nope", &ContentTarget::default(), ContentPage::default())
            .await
            .unwrap_err();

        assert!(matches!(error, ContentError::NotFound { .. }));
        assert_eq!(site.requests().len(), 1);
    }

    #[tokio::test]
    async fn one_file_is_read_by_its_version_id() {
        let site = Site::open().await;
        let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
        site.page("/version/uMOpc5uV", &versions[0].to_string());
        site.page("/version/noFiles0", &versions[2].to_string());

        let file = modrinth(&site).file("uMOpc5uV").await.unwrap();
        assert_eq!(file.id, "uMOpc5uV");
        assert_eq!(file.sha1, "1757289be21ed18db5b0d90703fa3db1b2de5693");

        let without_files = modrinth(&site).file("noFiles0").await.unwrap_err();
        assert!(matches!(without_files, ContentError::NotFound { .. }));
        let missing = modrinth(&site).file("zzzzzzzz").await.unwrap_err();
        assert!(matches!(missing, ContentError::NotFound { .. }));
    }

    #[tokio::test]
    async fn files_are_read_by_their_version_ids_at_once_and_answered_in_the_order_asked() {
        let site = Site::open().await;
        let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
        site.page(
            "/versions",
            &serde_json::Value::Array(vec![versions[2].clone(), versions[0].clone()]).to_string(),
        );

        let files = modrinth(&site)
            .files_by_id(&["uMOpc5uV", "noFiles0", "uMOpc5uV", "bad id!", "zzzzzzzz"])
            .await
            .unwrap();

        assert_eq!(files.len(), 1, "a version without a file is left out");
        assert_eq!(files[0].id, "uMOpc5uV");
        assert_eq!(files[0].dependencies.len(), 2);
        let requests = site.targets();
        assert_eq!(requests.len(), 2);
        assert_eq!(
            requests[0], r#"GET /versions?ids=["uMOpc5uV","noFiles0","zzzzzzzz"]"#,
            "each ID once, a malformed one never"
        );
        assert_eq!(requests[1], r#"GET /versions?ids=["someVers"]"#);
        assert!(modrinth(&site).files_by_id(&[]).await.unwrap().is_empty());
        assert_eq!(site.requests().len(), 2, "nothing is asked for no IDs");
    }

    #[tokio::test]
    async fn dependencies_named_by_version_are_looked_up_in_one_batch() {
        let site = Site::open().await;
        let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
        let naming = |id: &str, needed: &[&str]| {
            let mut version = versions[0].clone();
            version["id"] = id.into();
            version["dependencies"] = needed
                .iter()
                .map(|needed| {
                    serde_json::json!({
                        "version_id": needed,
                        "project_id": null,
                        "file_name": null,
                        "dependency_type": "required"
                    })
                })
                .collect();
            version
        };
        let listed = serde_json::Value::Array(vec![
            naming("aaaaaaaa", &["someVers", "gone0000"]),
            naming("bbbbbbbb", &["someVers", "otherVer"]),
            naming("cccccccc", &["otherVer", "bad id!"]),
        ]);
        let mut other: serde_json::Value = serde_json::from_str(DEPENDENCY_VERSION).unwrap();
        other["id"] = "otherVer".into();
        other["project_id"] = "OtherPrj".into();
        let needed: serde_json::Value = serde_json::from_str(DEPENDENCY_VERSION).unwrap();
        site.page(
            "/versions?ids=%5B%22aaaaaaaa%22%2C%22bbbbbbbb%22%2C%22cccccccc%22%5D",
            &listed.to_string(),
        );
        site.page(
            "/versions",
            &serde_json::Value::Array(vec![needed, other]).to_string(),
        );

        let files = modrinth(&site)
            .files_by_id(&["aaaaaaaa", "bbbbbbbb", "cccccccc"])
            .await
            .unwrap();

        let projects = |file: &ContentFile| {
            file.dependencies
                .iter()
                .map(|dependency| dependency.project_id.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(files.len(), 3);
        assert_eq!(
            projects(&files[0]),
            ["ByVersio"],
            "a gone version is left out"
        );
        assert_eq!(projects(&files[1]), ["ByVersio", "OtherPrj"]);
        assert_eq!(projects(&files[2]), ["OtherPrj"]);
        let requests = site.targets();
        assert_eq!(
            requests.len(),
            2,
            "the dependencies of every file are asked for at once"
        );
        assert_eq!(
            requests[1], r#"GET /versions?ids=["someVers","gone0000","otherVer"]"#,
            "each version once, a malformed one never"
        );
    }

    #[tokio::test]
    async fn a_changelog_is_read_from_the_version_of_its_project_alone() {
        let site = Site::open().await;
        let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
        site.page("/version/uMOpc5uV", &versions[0].to_string());
        site.page("/version/jfHZ5pyN", &versions[1].to_string());
        let modrinth = modrinth(&site);

        let changelog = modrinth.changelog("AANobbMI", "uMOpc5uV").await.unwrap();
        assert_eq!(changelog.as_deref(), Some("Fixes."));
        let empty = modrinth.changelog("AANobbMI", "jfHZ5pyN").await.unwrap();
        assert_eq!(empty, None);

        let of_another = modrinth
            .changelog("HVnmMxH1", "uMOpc5uV")
            .await
            .unwrap_err();
        assert!(matches!(of_another, ContentError::NotFound { .. }));
        let odd = modrinth.changelog("AANobbMI", "../x").await.unwrap_err();
        assert!(matches!(odd, ContentError::NotFound { .. }));
        let requests = site.requests();
        assert_eq!(
            requests
                .iter()
                .filter(|head| head.contains("/version/"))
                .count(),
            3,
            "no dependency is asked for, and an odd ID goes nowhere"
        );
    }

    #[tokio::test]
    async fn newest_versions_are_asked_by_hash_at_once_and_only_a_newer_one_is_named() {
        let site = Site::open().await;
        let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
        let answer = serde_json::json!({
            "aaaa": versions[0],
            "bbbb": versions[1],
            "cccc": versions[2],
        });
        site.page("/version_files/update", &answer.to_string());
        let installed = |file_id: &str, sha1: &str, kind: ContentKind| InstalledContent {
            project_id: "AANobbMI".into(),
            file_id: file_id.into(),
            sha1: sha1.into(),
            kind,
        };
        let target = ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: Some(ContentLoader::Neoforge),
        };

        let newest = modrinth(&site)
            .newest(
                &[
                    installed("oldVersi", "aaaa", ContentKind::Mod),
                    installed("jfHZ5pyN", "bbbb", ContentKind::Mod),
                    installed("older000", "cccc", ContentKind::Mod),
                    installed("unknown0", "dddd", ContentKind::Mod),
                    installed("packVers", "aaaa", ContentKind::Resourcepack),
                ],
                &target,
                ReleaseLevel::Alpha,
            )
            .await
            .unwrap();

        assert_eq!(
            newest,
            [
                NewestFile {
                    project_id: "AANobbMI".into(),
                    installed_id: "oldVersi".into(),
                    file_id: "uMOpc5uV".into(),
                    file_name: "sodium-neoforge-0.8.13+mc1.21.1.jar".into(),
                    version: Some("mc1.21.1-0.8.13-neoforge".into()),
                },
                NewestFile {
                    project_id: "AANobbMI".into(),
                    installed_id: "packVers".into(),
                    file_id: "uMOpc5uV".into(),
                    file_name: "sodium-neoforge-0.8.13+mc1.21.1.jar".into(),
                    version: Some("mc1.21.1-0.8.13-neoforge".into()),
                },
            ]
        );
        assert_eq!(
            site.targets(),
            ["POST /version_files/update", "POST /version_files/update"]
        );
        assert!(modrinth(&site)
            .newest(&[], &target, ReleaseLevel::Release)
            .await
            .unwrap()
            .is_empty());
        assert_eq!(site.targets().len(), 2);
    }

    #[tokio::test]
    async fn a_file_above_the_level_is_not_offered_an_older_one_that_meets_it() {
        let site = Site::open().await;
        let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
        let mut newer_beta = versions[1].clone();
        newer_beta["id"] = serde_json::json!("newBeta0");
        newer_beta["date_published"] = serde_json::json!("2026-09-01T00:00:00Z");
        site.page(
            "/version_files/update",
            &serde_json::json!({ "aaaa": versions[0], "bbbb": versions[0] }).to_string(),
        );
        site.page(
            "/version_files",
            &serde_json::json!({ "aaaa": newer_beta, "bbbb": versions[1] }).to_string(),
        );
        let installed = |file_id: &str, sha1: &str| InstalledContent {
            project_id: "AANobbMI".into(),
            file_id: file_id.into(),
            sha1: sha1.into(),
            kind: ContentKind::Mod,
        };
        let target = ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: Some(ContentLoader::Neoforge),
        };

        let newest = modrinth(&site)
            .newest(
                &[installed("newBeta0", "aaaa"), installed("jfHZ5pyN", "bbbb")],
                &target,
                ReleaseLevel::Release,
            )
            .await
            .unwrap();

        let offered: Vec<(&str, &str)> = newest
            .iter()
            .map(|file| (file.installed_id.as_str(), file.file_id.as_str()))
            .collect();
        assert_eq!(offered, [("jfHZ5pyN", "uMOpc5uV")]);
        assert_eq!(
            site.targets(),
            ["POST /version_files/update", "POST /version_files"]
        );
    }

    #[tokio::test]
    async fn files_are_identified_by_hash_at_once_as_the_file_that_carries_the_hash() {
        let site = Site::open().await;
        let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
        const PRIMARY: &str = "1757289be21ed18db5b0d90703fa3db1b2de5693";
        const SOURCES: &str = "0000000000000000000000000000000000000000";
        const BETA: &str = "af462fb82fb1f565397aa2709076413382578bc7";
        const STRAY: &str = "aaaa";
        let answer = serde_json::json!({
            PRIMARY: versions[0],
            SOURCES: versions[0],
            BETA: versions[1],
            STRAY: versions[2],
        });
        site.page("/version_files", &answer.to_string());
        site.page("/versions", &format!("[{DEPENDENCY_VERSION}]"));
        site.page("/search", SEARCH);
        let hashed = |sha1: &str| HashedFile {
            sha1: sha1.into(),
            fingerprint: 1,
        };

        let identified = modrinth(&site)
            .identify(&[
                hashed(PRIMARY),
                hashed("dddd"),
                hashed(SOURCES),
                hashed(BETA),
                hashed(STRAY),
                hashed(""),
            ])
            .await
            .unwrap();

        assert_eq!(identified.len(), 3);
        assert_eq!(identified[0].sha1, PRIMARY);
        assert_eq!(identified[0].project.name, "Sodium");
        assert_eq!(identified[0].file.id, "uMOpc5uV");
        assert_eq!(identified[0].file.sha1, PRIMARY);
        assert_eq!(
            identified[0].version.as_deref(),
            Some("mc1.21.1-0.8.13-neoforge")
        );
        assert_eq!(
            identified[0].file.dependencies.len(),
            3,
            "the dependency named by a version is resolved like for a listed file"
        );
        assert_eq!(identified[1].sha1, SOURCES);
        assert_eq!(identified[1].file.id, "uMOpc5uV");
        assert_eq!(
            identified[1].file.file_name, "sodium-sources.jar",
            "the file that carries the hash, not the primary one"
        );
        assert_eq!(identified[1].file.sha1, SOURCES);
        assert_eq!(identified[2].sha1, BETA);
        assert_eq!(identified[2].file.id, "jfHZ5pyN");
        assert_eq!(identified[2].version.as_deref(), Some("beta"));
        let requests = site.requests();
        assert!(requests[0].starts_with("POST /version_files "));
        assert!(
            requests[0].ends_with(&format!(
                r#"{{"hashes":["{PRIMARY}","dddd","{SOURCES}","{BETA}","{STRAY}"],"algorithm":"sha1"}}"#
            )),
            "{}",
            requests[0]
        );
        assert!(requests
            .iter()
            .any(|request| request.starts_with("GET /search?")));
        let before = site.requests().len();
        assert!(modrinth(&site)
            .identify(&[hashed("")])
            .await
            .unwrap()
            .is_empty());
        assert_eq!(
            site.requests().len(),
            before,
            "nothing is asked for no hashes"
        );
    }

    #[tokio::test]
    async fn server_errors_and_odd_answers_are_told_apart() {
        let site = Site::open().await;
        site.answer("/version/down", 503, "", "");
        site.answer("/version/odd", 200, "", "{\"id\":5}");
        site.answer("/version/no", 400, "", "{\"error\":\"invalid_input\"}");
        let modrinth = modrinth(&site);

        let down = modrinth.file("down").await.unwrap_err();
        assert!(matches!(
            down,
            ContentError::Unavailable { status: 503, .. }
        ));
        let odd = modrinth.file("odd").await.unwrap_err();
        assert!(matches!(odd, ContentError::Response { .. }));
        let no = modrinth.file("no").await.unwrap_err();
        assert!(matches!(
            no,
            ContentError::Refused { status: 400, ref message, .. } if message.contains("invalid_input")
        ));
    }

    #[tokio::test]
    async fn an_exhausted_window_is_waited_out_before_the_next_request() {
        let site = Site::open().await;
        let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
        site.answer(
            "/version/jfHZ5pyN",
            200,
            "X-Ratelimit-Limit: 300\r\nX-Ratelimit-Remaining: 0\r\nX-Ratelimit-Reset: 1\r\n",
            &versions[1].to_string(),
        );
        let modrinth = modrinth(&site);

        let started = Instant::now();
        modrinth.file("jfHZ5pyN").await.unwrap();
        assert!(started.elapsed() < Duration::from_millis(900));
        modrinth.file("jfHZ5pyN").await.unwrap();

        assert!(started.elapsed() >= Duration::from_secs(1));
        assert_eq!(site.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_refusal_for_the_rate_limit_is_asked_again_once() {
        let site = Site::open().await;
        let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
        site.once("/version/jfHZ5pyN", 429, "X-Ratelimit-Reset: 1\r\n", "");
        site.page("/version/jfHZ5pyN", &versions[1].to_string());
        let modrinth = modrinth(&site);

        let started = Instant::now();
        let file = modrinth.file("jfHZ5pyN").await.unwrap();

        assert_eq!(file.id, "jfHZ5pyN");
        assert!(started.elapsed() >= Duration::from_secs(1));
        assert_eq!(site.requests().len(), 2);

        site.once("/version/jfHZ5pyN", 429, "", "");
        site.once("/version/jfHZ5pyN", 429, "", "");
        let error = modrinth.file("jfHZ5pyN").await.unwrap_err();
        assert!(matches!(
            error,
            ContentError::Unavailable { status: 429, .. }
        ));
        assert_eq!(site.requests().len(), 4);
    }

    #[tokio::test]
    async fn a_window_that_is_too_long_to_wait_for_is_refused_at_once() {
        let site = Site::open().await;
        let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
        site.answer(
            "/version/jfHZ5pyN",
            200,
            "X-Ratelimit-Remaining: 0\r\nX-Ratelimit-Reset: 3600\r\n",
            &versions[1].to_string(),
        );
        let modrinth = modrinth(&site);

        modrinth.file("jfHZ5pyN").await.unwrap();
        let error = modrinth.file("jfHZ5pyN").await.unwrap_err();

        assert!(matches!(
            error,
            ContentError::Unavailable { status: 429, .. }
        ));
        assert_eq!(site.requests().len(), 1);
    }

    #[tokio::test]
    async fn an_absurd_reset_is_refused_instead_of_overflowing_the_clock() {
        let site = Site::open().await;
        let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
        site.once(
            "/version/jfHZ5pyN",
            429,
            "X-Ratelimit-Reset: 18446744073709551615\r\n",
            "",
        );
        site.answer(
            "/version/jfHZ5pyN",
            200,
            "X-Ratelimit-Remaining: 0\r\nX-Ratelimit-Reset: 18446744073709551615\r\n",
            &versions[1].to_string(),
        );
        let refused = modrinth(&site);

        let error = refused.file("jfHZ5pyN").await.unwrap_err();

        assert!(matches!(
            error,
            ContentError::Unavailable { status: 429, .. }
        ));
        assert_eq!(site.requests().len(), 1);

        let fresh = modrinth(&site);
        fresh.file("jfHZ5pyN").await.unwrap();
        let error = fresh.file("jfHZ5pyN").await.unwrap_err();
        assert!(matches!(
            error,
            ContentError::Unavailable { status: 429, .. }
        ));
        assert_eq!(site.requests().len(), 2);
    }

    #[tokio::test]
    async fn an_unreachable_site_is_a_network_error() {
        let modrinth = Modrinth::at("http://127.0.0.1:1").unwrap();

        let error = modrinth.file("x").await.unwrap_err();

        assert!(matches!(error, ContentError::Network { .. }));
    }

    const PACK_VERSION: &str = r#"{"game_versions":["1.21.1"],"loaders":["fabric"],"id":"packVers","project_id":"1KVo5zza","name":"Fabulously Optimized 6.0","version_number":"6.0.0","changelog":null,"date_published":null,"downloads":1,"version_type":"release","files":[{"hashes":{"sha512":"4f53","sha1":"af462fb82fb1f565397aa2709076413382578bc7"},"url":"https://cdn.modrinth.com/data/1KVo5zza/versions/packVers/fo.mrpack","filename":"fo.mrpack","primary":true,"size":7}],"dependencies":[]}"#;
    const MOD_VERSION_OF_PACK_HASH: &str = r#"{"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"uMOpc5uV","project_id":"AANobbMI","name":"Sodium","version_number":"1","changelog":null,"date_published":null,"downloads":1,"version_type":"release","files":[],"dependencies":[]}"#;

    #[tokio::test]
    async fn a_pack_file_is_known_by_its_hash_with_the_project_it_belongs_to() {
        let site = Site::open().await;
        const PACK: &str = "af462fb82fb1f565397aa2709076413382578bc7";
        const MOD: &str = "1757289be21ed18db5b0d90703fa3db1b2de5693";
        site.page(&format!("/version_file/{PACK}"), PACK_VERSION);
        site.page(&format!("/version_file/{MOD}"), MOD_VERSION_OF_PACK_HASH);
        site.page("/project/1KVo5zza", MODPACK_PROJECT);
        site.page("/project/AANobbMI", PROJECT);
        let modrinth = modrinth(&site);

        let pack = modrinth.pack_of(PACK).await.unwrap().unwrap();

        assert_eq!(
            pack,
            ModrinthPack {
                project_id: "1KVo5zza".into(),
                version_id: "packVers".into(),
                name: "Fabulously Optimized".into(),
                summary: None,
                icon_url: None,
                url: "https://modrinth.com/modpack/fabulously-optimized".into(),
            }
        );
        assert_eq!(
            site.targets()[0],
            format!("GET /version_file/{PACK}?algorithm=sha1")
        );

        assert_eq!(modrinth.pack_of(MOD).await.unwrap(), None, "a mod's file");
        const GONE: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
        site.page(
            &format!("/version_file/{GONE}"),
            &PACK_VERSION.replace("1KVo5zza", "goneProj"),
        );
        assert_eq!(
            modrinth.pack_of(GONE).await.unwrap(),
            None,
            "a version whose project is gone"
        );
        assert_eq!(
            modrinth
                .pack_of("0000000000000000000000000000000000000000")
                .await
                .unwrap(),
            None,
            "a hash Modrinth does not know"
        );
        let requests = site.requests().len();
        assert_eq!(modrinth.pack_of("../project/x").await.unwrap(), None);
        assert_eq!(modrinth.pack_of("").await.unwrap(), None);
        assert_eq!(
            site.requests().len(),
            requests,
            "a hash that is not one is not asked about"
        );
    }

    /// Asks the real Modrinth about Sodium. Run by hand with `--ignored` when the API or the mapping is in doubt.
    #[tokio::test]
    #[ignore = "asks the real Modrinth"]
    async fn the_real_modrinth_answers_sodium_in_the_shape() {
        let modrinth = Modrinth::new().unwrap();
        let target = ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: Some(ContentLoader::Neoforge),
        };

        let found = modrinth
            .search(&ContentQuery {
                text: "sodium".into(),
                kind: ContentKind::Mod,
                target: target.clone(),
                filters: ContentFilters::default(),
                page: ContentPage { page: 0, limit: 5 },
            })
            .await
            .unwrap();
        let sodium = found
            .projects
            .iter()
            .find(|hit| hit.project.slug == "sodium")
            .expect("Sodium is among the first hits");
        assert_eq!(sodium.project.id, "AANobbMI");
        assert_eq!(sodium.project.url, "https://modrinth.com/mod/sodium");
        assert!(sodium.project.author.is_some());

        let projects = modrinth.projects(&["AANobbMI", "nope0000"]).await.unwrap();
        assert_eq!(projects.len(), 1);
        assert_eq!(projects[0].name, "Sodium");

        let details = modrinth.project_details("sodium").await.unwrap();
        assert!(details.description.is_some());
        assert!(details.downloads.is_some());
        assert!(details.links.source.is_some());

        let files = modrinth
            .files("AANobbMI", &target, ContentPage { page: 0, limit: 3 })
            .await
            .unwrap();
        assert_eq!(files.files.len(), 3);
        assert!(files.pagination.total > 3);
        let newest = &files.files[0];
        assert_eq!(newest.loaders, [ContentLoader::Neoforge]);
        assert_eq!(newest.sha1.len(), 40);

        let file = modrinth.file(&newest.id).await.unwrap();
        assert_eq!(file.sha1, newest.sha1);
        assert!(file.download.url.is_some());
    }
}
