use std::{
    collections::HashMap,
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use launcher_api::{
    ContentCategory, ContentDependency, ContentDownload, ContentFile, ContentFiles, ContentKind,
    ContentLoader, ContentPage, ContentQuery, ContentSearch, ContentSort, ContentTarget,
    LatestFile, PackFileSource, Project, ProjectHit, ProjectSource, ReleaseLevel, ReleaseType,
    CONTENT_CATEGORIES_MAX, CONTENT_FINGERPRINTS_MAX,
};
use reqwest::{
    header::{HeaderMap, HeaderValue, ACCEPT},
    Client, RequestBuilder, StatusCode,
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::{
    curseforge::{id_of, identified_of, newest_of, nothing_found, Matched},
    error::ContentError,
    key::KeyError,
    modrinth::pagination,
    source::{
        ContentSource, HashedFile, IdentifiedFile, InstalledContent, NewestFile, PackFit,
        ProjectDetails, ProjectLinks,
    },
};

/// CurseForge's public API, which answers only with a key.
pub const CURSEFORGE_API: &str = "https://api.curseforge.com/v1";
const SITE: &str = "https://www.curseforge.com/minecraft";
const MINECRAFT: u32 = 432;
const KEY_HEADER: &str = "x-api-key";
const USER_AGENT: &str = concat!(
    "matejhozlar/createrington-launcher/",
    env!("CARGO_PKG_VERSION"),
    " (createrington.com)"
);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(20);
/// CurseForge refuses a page that starts or ends beyond this many results.
const MOST_RESULTS: u64 = 10_000;
/// The most IDs the batch endpoints take in one request.
const BATCH: usize = 100;
const SORT_BY_POPULARITY: u32 = 2;
const SORT_BY_LAST_UPDATED: u32 = 3;
const SORT_BY_TOTAL_DOWNLOADS: u32 = 6;
const SORT_BY_RELEASED_DATE: u32 = 11;
/// A project is kept this long, so the files, the changelog and the identity of its files do not ask for it again.
const PROJECT_FRESH_FOR: Duration = Duration::from_secs(60 * 60);
/// A project CurseForge does not know, or that is no content, is kept this long.
const UNKNOWN_FRESH_FOR: Duration = Duration::from_secs(5 * 60);
/// Longer than this, and a request is refused instead of waiting for CurseForge's rate limit.
const LONGEST_WAIT: Duration = Duration::from_secs(60);
/// CurseForge holds the client off this long at most, whatever its headers say: a bogus value would keep the key idle for hours, or overflow the clock. Longer than `LONGEST_WAIT`, so a long hold is not waited out but refused at once.
const LONGEST_HOLD: Duration = Duration::from_secs(5 * 60);
/// After CurseForge could not be reached, questions are refused this long without a request, instead of each waiting out the connect timeout.
const UNREACHABLE_HOLD: Duration = Duration::from_secs(30);
const WAIT_WHEN_NOT_TOLD: Duration = Duration::from_secs(1);
const RETRY_AFTER: &str = "retry-after";
/// Past this many remembered projects, the stale ones are let go.
const REMEMBERED_AT_MOST: usize = 2000;

const CLASS_MODS: u64 = 6;
const CLASS_RESOURCE_PACKS: u64 = 12;
const CLASS_SHADERS: u64 = 6552;
const CLASS_MODPACKS: u64 = 4471;
const HASH_SHA1: u32 = 1;
const RELATION_OPTIONAL: u32 = 2;
const RELATION_REQUIRED: u32 = 3;
const LOADER_FORGE: u32 = 1;
const LOADER_FABRIC: u32 = 4;
const LOADER_QUILT: u32 = 5;
const LOADER_NEOFORGE: u32 = 6;

/// CurseForge, asked directly with the player's own key. Answers in the same shape as through the app, with the same rules: only mods, resource packs, shaders and modpacks of Minecraft, a file the author blocks is manual, and a project is remembered for an hour.
pub struct CurseforgeApi {
    http: Client,
    base_url: String,
    hold: Mutex<Option<Hold>>,
    projects: Mutex<HashMap<u64, Remembered>>,
}

/// Until when CurseForge is not asked, and why: the reason decides what a question gets meanwhile.
#[derive(Clone, Copy)]
struct Hold {
    until: Instant,
    reason: HoldReason,
}

#[derive(Clone, Copy)]
enum HoldReason {
    /// CurseForge asked for a pause. A short remainder is waited out, a long one refused.
    RateLimit,
    /// CurseForge could not be reached. Refused at once, so no question waits out the timeout again.
    Unreachable,
}

struct Remembered {
    project: Option<Project>,
    at: Instant,
}

impl Remembered {
    fn fresh(&self) -> bool {
        let keep = if self.project.is_some() {
            PROJECT_FRESH_FOR
        } else {
            UNKNOWN_FRESH_FOR
        };
        self.at.elapsed() < keep
    }
}

#[derive(Deserialize)]
struct Data<T> {
    data: T,
}

#[derive(Deserialize)]
struct Page<T> {
    data: Vec<T>,
    pagination: RawPagination,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawPagination {
    total_count: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawProject {
    id: u64,
    class_id: Option<u64>,
    slug: String,
    name: String,
    summary: Option<String>,
    links: Option<RawLinks>,
    logo: Option<RawLogo>,
    authors: Option<Vec<RawAuthor>>,
    categories: Option<Vec<RawCategory>>,
    screenshots: Option<Vec<RawPicture>>,
    download_count: Option<u64>,
    date_created: Option<String>,
    date_modified: Option<String>,
    latest_files_indexes: Option<Vec<RawIndex>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawLinks {
    website_url: Option<String>,
    wiki_url: Option<String>,
    issues_url: Option<String>,
    source_url: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawLogo {
    thumbnail_url: Option<String>,
    url: Option<String>,
}

#[derive(Deserialize)]
struct RawAuthor {
    name: String,
}

#[derive(Deserialize)]
struct RawCategory {
    name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawCategoryEntry {
    id: u64,
    name: String,
    class_id: Option<u64>,
    parent_category_id: Option<u64>,
    is_class: Option<bool>,
}

#[derive(Deserialize)]
struct RawPicture {
    url: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawIndex {
    game_version: String,
    file_id: u64,
    filename: String,
    release_type: Option<u32>,
    mod_loader: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawFile {
    id: u64,
    game_id: Option<u32>,
    mod_id: u64,
    display_name: Option<String>,
    file_name: Option<String>,
    file_date: Option<String>,
    release_type: Option<u32>,
    download_url: Option<String>,
    file_length: Option<u64>,
    download_count: Option<u64>,
    hashes: Option<Vec<RawHash>>,
    game_versions: Option<Vec<String>>,
    dependencies: Option<Vec<RawDependency>>,
    file_fingerprint: Option<u32>,
}

#[derive(Deserialize)]
struct RawHash {
    value: String,
    algo: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawDependency {
    mod_id: u64,
    relation_type: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct RawMatches {
    exact_matches: Option<Vec<RawMatch>>,
}

#[derive(Deserialize)]
struct RawMatch {
    file: RawFile,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ModIds<'a> {
    mod_ids: &'a [u64],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct FileIds<'a> {
    file_ids: &'a [u64],
}

#[derive(Serialize)]
struct Fingerprints<'a> {
    fingerprints: &'a [u32],
}

fn not_found() -> ContentError {
    ContentError::NotFound {
        site: ProjectSource::Curseforge,
    }
}

fn non_empty(text: Option<String>) -> Option<String> {
    text.filter(|text| !text.trim().is_empty())
}

fn class_of(kind: &ContentKind) -> Option<u64> {
    match kind {
        ContentKind::Mod => Some(CLASS_MODS),
        ContentKind::Resourcepack => Some(CLASS_RESOURCE_PACKS),
        ContentKind::Shader => Some(CLASS_SHADERS),
        ContentKind::Modpack => Some(CLASS_MODPACKS),
        ContentKind::Other(_) => None,
    }
}

/// The kind of a class and where its projects live on the site. `None` for a class this launcher does not know.
fn kind_of(class_id: u64) -> Option<(ContentKind, &'static str)> {
    match class_id {
        CLASS_MODS => Some((ContentKind::Mod, "mc-mods")),
        CLASS_RESOURCE_PACKS => Some((ContentKind::Resourcepack, "texture-packs")),
        CLASS_SHADERS => Some((ContentKind::Shader, "shaders")),
        CLASS_MODPACKS => Some((ContentKind::Modpack, "modpacks")),
        _ => None,
    }
}

fn sort_field(sort: Option<ContentSort>) -> u32 {
    match sort {
        None | Some(ContentSort::Relevance) => SORT_BY_POPULARITY,
        Some(ContentSort::Downloads) => SORT_BY_TOTAL_DOWNLOADS,
        Some(ContentSort::Newest) => SORT_BY_RELEASED_DATE,
        Some(ContentSort::Updated) => SORT_BY_LAST_UPDATED,
    }
}

fn loader_type(loader: &ContentLoader) -> Option<u32> {
    match loader {
        ContentLoader::Forge => Some(LOADER_FORGE),
        ContentLoader::Fabric => Some(LOADER_FABRIC),
        ContentLoader::Quilt => Some(LOADER_QUILT),
        ContentLoader::Neoforge => Some(LOADER_NEOFORGE),
        ContentLoader::Other(_) => None,
    }
}

fn loader_of(loader_type: u32) -> Option<ContentLoader> {
    match loader_type {
        LOADER_FORGE => Some(ContentLoader::Forge),
        LOADER_FABRIC => Some(ContentLoader::Fabric),
        LOADER_QUILT => Some(ContentLoader::Quilt),
        LOADER_NEOFORGE => Some(ContentLoader::Neoforge),
        _ => None,
    }
}

/// CurseForge numbers release types; one it has not named yet counts as a release, as through the app.
fn release_type_of(number: Option<u32>) -> ReleaseType {
    match number {
        Some(2) => ReleaseType::Beta,
        Some(3) => ReleaseType::Alpha,
        _ => ReleaseType::Release,
    }
}

/// A file's `gameVersions` mixes Minecraft versions with loader names: a version starts with two numbers.
fn is_game_version(entry: &str) -> bool {
    let Some((major, rest)) = entry.split_once('.') else {
        return false;
    };
    !major.is_empty()
        && major.bytes().all(|byte| byte.is_ascii_digit())
        && rest
            .bytes()
            .next()
            .is_some_and(|byte| byte.is_ascii_digit())
}

/// A project as the launcher shows it, `None` for one that is no content. A search hit may name no class: then `class` is the one searched.
fn project_of(raw: &RawProject, class: Option<u64>) -> Option<Project> {
    let (kind, site_path) = kind_of(raw.class_id.or(class)?)?;
    let url = raw
        .links
        .as_ref()
        .and_then(|links| links.website_url.as_deref())
        .map(|url| url.trim_end_matches('/'))
        .filter(|url| !url.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| format!("{SITE}/{site_path}/{}", raw.slug));
    Some(Project {
        source: ProjectSource::Curseforge,
        id: raw.id.to_string(),
        slug: raw.slug.clone(),
        kind,
        name: raw.name.clone(),
        summary: non_empty(raw.summary.clone()),
        author: raw
            .authors
            .as_ref()
            .and_then(|authors| authors.first())
            .map(|author| author.name.clone())
            .and_then(|name| non_empty(Some(name))),
        icon_url: raw.logo.as_ref().and_then(|logo| {
            non_empty(logo.thumbnail_url.clone()).or_else(|| non_empty(logo.url.clone()))
        }),
        url,
        latest_files: raw
            .latest_files_indexes
            .iter()
            .flatten()
            .map(|index| LatestFile {
                file_id: index.file_id.to_string(),
                file_name: index.filename.clone(),
                game_version: index.game_version.clone(),
                loader: index.mod_loader.and_then(loader_of),
                release_type: release_type_of(index.release_type),
            })
            .collect(),
    })
}

/// A file as the launcher shows it: `None` for one without a name, a size or a SHA-1, or of another game.
fn file_of(raw: RawFile, project: &Project) -> Option<ContentFile> {
    if raw.game_id.is_some_and(|game| game != MINECRAFT) {
        return None;
    }
    let file_name = non_empty(raw.file_name)?;
    let size = raw.file_length?;
    let sha1 = raw
        .hashes
        .iter()
        .flatten()
        .find(|hash| hash.algo == HASH_SHA1)
        .map(|hash| hash.value.to_ascii_lowercase())
        .filter(|sha1| !sha1.is_empty())?;
    let download = match non_empty(raw.download_url) {
        Some(url) => ContentDownload {
            served_by: PackFileSource::Curseforge,
            url: Some(url),
        },
        None => ContentDownload {
            served_by: PackFileSource::Manual,
            url: None,
        },
    };
    let game_versions = raw.game_versions.unwrap_or_default();
    let loaders = game_versions
        .iter()
        .map(|entry| ContentLoader::named(&entry.to_ascii_lowercase()))
        .filter(|loader| !matches!(loader, ContentLoader::Other(_)))
        .collect();
    let game_versions = game_versions
        .into_iter()
        .filter(|entry| is_game_version(entry))
        .collect();
    let dependencies = raw
        .dependencies
        .into_iter()
        .flatten()
        .filter_map(|dependency| {
            let required = match dependency.relation_type {
                RELATION_REQUIRED => true,
                RELATION_OPTIONAL => false,
                _ => return None,
            };
            Some(ContentDependency {
                source: ProjectSource::Curseforge,
                project_id: dependency.mod_id.to_string(),
                required,
            })
        })
        .collect();
    Some(ContentFile {
        source: ProjectSource::Curseforge,
        project_id: raw.mod_id.to_string(),
        id: raw.id.to_string(),
        page_url: format!("{}/files/{}", project.url, raw.id),
        display_name: non_empty(raw.display_name).unwrap_or_else(|| file_name.clone()),
        version: None,
        file_name,
        size,
        sha1,
        download,
        release_type: release_type_of(raw.release_type),
        published_at: raw.file_date,
        game_versions,
        loaders,
        dependencies,
        downloads: raw.download_count,
        changelog: None,
    })
}

/// The size of a page that ends within what CurseForge pages: the last page is cut short rather than refused.
fn page_size_within(page: ContentPage) -> u32 {
    let left = MOST_RESULTS.saturating_sub(page.offset());
    page.limit.min(u32::try_from(left).unwrap_or(u32::MAX))
}

fn empty(page: ContentPage) -> ContentFiles {
    ContentFiles {
        files: Vec::new(),
        pagination: pagination(page.page, page.limit, 0),
    }
}

fn header_seconds(response: &reqwest::Response, name: &str) -> Option<u64> {
    response
        .headers()
        .get(name)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()
}

impl CurseforgeApi {
    /// Asks CurseForge's public API with this key. The key is sent with every request and kept nowhere else.
    pub fn new(key: &str) -> Result<Self, KeyError> {
        Self::at(CURSEFORGE_API, key)
    }

    /// Asks a CurseForge API at `base_url`, for a stand-in in tests.
    pub fn at(base_url: &str, key: &str) -> Result<Self, KeyError> {
        if key.is_empty() || !key.bytes().all(|byte| byte.is_ascii_graphic()) {
            return Err(KeyError::Malformed);
        }
        let mut key = HeaderValue::from_str(key).map_err(|_| KeyError::Malformed)?;
        key.set_sensitive(true);
        let mut headers = HeaderMap::new();
        headers.insert(KEY_HEADER, key);
        headers.insert(ACCEPT, HeaderValue::from_static("application/json"));
        let http = Client::builder()
            .connect_timeout(CONNECT_TIMEOUT)
            .timeout(REQUEST_TIMEOUT)
            .user_agent(USER_AGENT)
            .default_headers(headers)
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .map_err(KeyError::Client)?;
        Ok(Self {
            http,
            base_url: base_url.trim_end_matches('/').to_owned(),
            hold: Mutex::new(None),
            projects: Mutex::new(HashMap::new()),
        })
    }

    /// Asks CurseForge the cheapest question that needs the key. `KeyRefused` when it does not accept the key.
    pub async fn check(&self) -> Result<(), ContentError> {
        self.get::<Data<serde::de::IgnoredAny>>(&format!("/games/{MINECRAFT}"), &[])
            .await?;
        Ok(())
    }

    async fn get<T: DeserializeOwned>(
        &self,
        path: &str,
        query: &[(&str, String)],
    ) -> Result<Option<T>, ContentError> {
        self.ask(path, |http, url| http.get(url).query(query)).await
    }

    async fn post<T: DeserializeOwned>(
        &self,
        path: &str,
        body: &impl Serialize,
    ) -> Result<Option<T>, ContentError> {
        self.ask(path, |http, url| http.post(url).json(body)).await
    }

    /// `None` when CurseForge answers 404: no such project or file, or none of the IDs asked for.
    async fn ask<T: DeserializeOwned>(
        &self,
        path: &str,
        request: impl Fn(&Client, &str) -> RequestBuilder,
    ) -> Result<Option<T>, ContentError> {
        let site = ProjectSource::Curseforge;
        let url = format!("{}{path}", self.base_url);
        let mut retried = false;
        loop {
            self.wait_for_window().await?;
            let response = match request(&self.http, &url).send().await {
                Ok(response) => response,
                Err(source) => {
                    log::warn!("CurseForge could not be reached for {path}: {source}");
                    self.hold(UNREACHABLE_HOLD, HoldReason::Unreachable);
                    return Err(ContentError::Network { site, source });
                }
            };
            let status = response.status();
            if status == StatusCode::TOO_MANY_REQUESTS && !retried {
                retried = true;
                let wait = header_seconds(&response, RETRY_AFTER)
                    .map(Duration::from_secs)
                    .unwrap_or(WAIT_WHEN_NOT_TOLD)
                    .min(LONGEST_HOLD);
                log::info!(
                    "CurseForge refused {path} for its rate limit, asking again in {wait:?}"
                );
                self.hold(wait, HoldReason::RateLimit);
                continue;
            }
            if status.is_success() {
                return response
                    .json()
                    .await
                    .map(Some)
                    .map_err(|source| ContentError::Response { site, source });
            }
            if status == StatusCode::NOT_FOUND {
                return Ok(None);
            }
            if status == StatusCode::UNAUTHORIZED || status == StatusCode::FORBIDDEN {
                log::warn!("CurseForge refused the key on {path} with {status}");
                return Err(ContentError::KeyRefused { site });
            }
            let status = status.as_u16();
            if status == 429 || status >= 500 {
                log::warn!("CurseForge answered {path} with {status}");
                return Err(ContentError::Unavailable { site, status });
            }
            let message = response.text().await.unwrap_or_default();
            log::warn!("CurseForge refused {path} with {status}: {message}");
            return Err(ContentError::Refused {
                site,
                status,
                message,
            });
        }
    }

    fn hold(&self, wait: Duration, reason: HoldReason) {
        let until = Instant::now() + wait.min(LONGEST_HOLD);
        let mut hold = self.hold.lock().unwrap_or_else(PoisonError::into_inner);
        if hold.is_none_or(|held| held.until < until) {
            *hold = Some(Hold { until, reason });
        }
    }

    async fn wait_for_window(&self) -> Result<(), ContentError> {
        let hold = *self.hold.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(hold) = hold else {
            return Ok(());
        };
        let wait = hold.until.saturating_duration_since(Instant::now());
        if wait.is_zero() {
            return Ok(());
        }
        let site = ProjectSource::Curseforge;
        match hold.reason {
            HoldReason::Unreachable => Err(ContentError::Unreachable { site }),
            HoldReason::RateLimit if wait > LONGEST_WAIT => {
                Err(ContentError::Unavailable { site, status: 429 })
            }
            HoldReason::RateLimit => {
                log::info!("waiting {wait:?} for CurseForge's rate limit window");
                tokio::time::sleep(wait).await;
                Ok(())
            }
        }
    }

    fn remember(&self, id: u64, project: Option<Project>) {
        let mut projects = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
        if projects.len() >= REMEMBERED_AT_MOST {
            projects.retain(|_, remembered| remembered.fresh());
        }
        projects.insert(
            id,
            Remembered {
                project,
                at: Instant::now(),
            },
        );
    }

    /// The projects with these IDs that are content, from memory while fresh, else asked for in batches. Every answer is remembered, a missing one as unknown.
    async fn projects_by_id(&self, ids: &[u64]) -> Result<HashMap<u64, Project>, ContentError> {
        let mut found = HashMap::new();
        let mut missing = Vec::new();
        {
            let projects = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
            for id in ids {
                match projects.get(id) {
                    Some(remembered) if remembered.fresh() => {
                        if let Some(project) = &remembered.project {
                            found.insert(*id, project.clone());
                        }
                    }
                    _ => {
                        if !missing.contains(id) {
                            missing.push(*id);
                        }
                    }
                }
            }
        }
        for batch in missing.chunks(BATCH) {
            let answer: Option<Data<Vec<RawProject>>> =
                self.post("/mods", &ModIds { mod_ids: batch }).await?;
            let mut answered: HashMap<u64, Project> = answer
                .map(|answer| answer.data)
                .unwrap_or_default()
                .iter()
                .filter_map(|raw| Some((raw.id, project_of(raw, None)?)))
                .collect();
            for id in batch {
                let project = answered.remove(id);
                self.remember(*id, project.clone());
                if let Some(project) = project {
                    found.insert(*id, project);
                }
            }
        }
        Ok(found)
    }

    async fn project(&self, id: u64) -> Result<Option<Project>, ContentError> {
        Ok(self.projects_by_id(&[id]).await?.remove(&id))
    }
}

impl ContentSource for CurseforgeApi {
    fn site(&self) -> ProjectSource {
        ProjectSource::Curseforge
    }

    /// Most popular first without a sort, as through the app. A kind CurseForge has no class for answers nothing.
    async fn search(&self, query: &ContentQuery) -> Result<ContentSearch, ContentError> {
        let page = query.page.clamped();
        let nothing = ContentSearch {
            projects: Vec::new(),
            pagination: pagination(page.page, page.limit, 0),
        };
        let Some(class) = class_of(&query.kind) else {
            return Ok(nothing);
        };
        if page.offset() >= MOST_RESULTS {
            return Ok(nothing);
        }
        let mut pairs = vec![
            ("gameId", MINECRAFT.to_string()),
            ("classId", class.to_string()),
            ("sortField", sort_field(query.filters.sort).to_string()),
            ("sortOrder", "desc".to_owned()),
            ("index", page.offset().to_string()),
            ("pageSize", page_size_within(page).to_string()),
        ];
        if !query.text.is_empty() {
            pairs.push(("searchFilter", query.text.clone()));
        }
        let categories: Vec<u64> = query
            .filters
            .categories
            .iter()
            .filter_map(|id| id_of(id))
            .take(CONTENT_CATEGORIES_MAX)
            .collect();
        if !categories.is_empty() {
            pairs.push((
                "categoryIds",
                serde_json::to_string(&categories).unwrap_or_default(),
            ));
        }
        if let Some(version) = &query.target.minecraft_version {
            pairs.push(("gameVersion", version.clone()));
        }
        if query.kind.has_loader() {
            if let Some(loader) = query.target.loader.as_ref().and_then(loader_type) {
                pairs.push(("modLoaderType", loader.to_string()));
            }
        }
        let Some(answer) = self.get::<Page<RawProject>>("/mods/search", &pairs).await? else {
            return Ok(nothing);
        };
        let projects: Vec<ProjectHit> = answer
            .data
            .iter()
            .filter_map(|raw| {
                let project = project_of(raw, Some(class))?;
                self.remember(raw.id, Some(project.clone()));
                if project.kind != query.kind {
                    return None;
                }
                Some(ProjectHit {
                    project,
                    downloads: raw.download_count.unwrap_or(0),
                })
            })
            .collect();
        Ok(ContentSearch {
            projects,
            pagination: pagination(
                page.page,
                page.limit,
                answer.pagination.total_count.min(MOST_RESULTS),
            ),
        })
    }

    /// CurseForge narrows a search by one loader and one version, which go as the target.
    async fn search_packs(
        &self,
        query: &ContentQuery,
        fit: &PackFit,
    ) -> Result<ContentSearch, ContentError> {
        match fit.narrowed(query) {
            Some(query) => self.search(&query).await,
            None => Ok(nothing_found(query.page)),
        }
    }

    /// A category right under its kind names the class as its parent: it gets none here.
    async fn categories(&self, kind: &ContentKind) -> Result<Vec<ContentCategory>, ContentError> {
        let Some(class) = class_of(kind) else {
            return Ok(Vec::new());
        };
        let pairs = [
            ("gameId", MINECRAFT.to_string()),
            ("classId", class.to_string()),
        ];
        let Some(answer) = self
            .get::<Data<Vec<RawCategoryEntry>>>("/categories", &pairs)
            .await?
        else {
            return Ok(Vec::new());
        };
        Ok(answer
            .data
            .into_iter()
            .filter(|entry| {
                entry.is_class != Some(true) && entry.class_id.is_none_or(|id| id == class)
            })
            .map(|entry| ContentCategory {
                id: entry.id.to_string(),
                name: entry.name,
                parent_id: entry
                    .parent_category_id
                    .filter(|parent| *parent != class)
                    .map(|parent| parent.to_string()),
            })
            .collect())
    }

    async fn projects(&self, ids: &[&str]) -> Result<Vec<Project>, ContentError> {
        let mut asked: Vec<u64> = Vec::new();
        for id in ids.iter().filter_map(|id| id_of(id)) {
            if !asked.contains(&id) {
                asked.push(id);
            }
        }
        if asked.is_empty() {
            return Ok(Vec::new());
        }
        let mut found = self.projects_by_id(&asked).await?;
        Ok(asked.iter().filter_map(|id| found.remove(id)).collect())
    }

    /// The project and its description, two questions. CurseForge names no followers, no license and no Discord.
    async fn project_details(&self, id: &str) -> Result<ProjectDetails, ContentError> {
        let id = id_of(id).ok_or_else(not_found)?;
        let answer: Option<Data<RawProject>> = self.get(&format!("/mods/{id}"), &[]).await?;
        let Some(raw) = answer.map(|answer| answer.data) else {
            self.remember(id, None);
            return Err(not_found());
        };
        let project = project_of(&raw, None);
        self.remember(id, project.clone());
        let project = project.ok_or_else(not_found)?;
        let description: Option<Data<Option<String>>> =
            self.get(&format!("/mods/{id}/description"), &[]).await?;
        Ok(ProjectDetails {
            project,
            description: non_empty(description.and_then(|answer| answer.data)),
            downloads: raw.download_count,
            followers: None,
            categories: raw
                .categories
                .into_iter()
                .flatten()
                .map(|category| category.name)
                .collect(),
            license: None,
            links: ProjectLinks {
                source: raw
                    .links
                    .as_ref()
                    .and_then(|links| non_empty(links.source_url.clone())),
                issues: raw
                    .links
                    .as_ref()
                    .and_then(|links| non_empty(links.issues_url.clone())),
                wiki: raw
                    .links
                    .as_ref()
                    .and_then(|links| non_empty(links.wiki_url.clone())),
                discord: None,
            },
            created_at: raw.date_created,
            updated_at: raw.date_modified,
            gallery: raw
                .screenshots
                .into_iter()
                .flatten()
                .map(|picture| picture.url)
                .collect(),
        })
    }

    /// The project is asked for first: its page names every file's page, and only a mod is filtered by loader.
    async fn files(
        &self,
        project_id: &str,
        target: &ContentTarget,
        page: ContentPage,
    ) -> Result<ContentFiles, ContentError> {
        let id = id_of(project_id).ok_or_else(not_found)?;
        let project = self.project(id).await?.ok_or_else(not_found)?;
        let page = page.clamped();
        if page.offset() >= MOST_RESULTS {
            return Ok(empty(page));
        }
        let mut pairs = vec![
            ("index", page.offset().to_string()),
            ("pageSize", page_size_within(page).to_string()),
        ];
        if let Some(version) = &target.minecraft_version {
            pairs.push(("gameVersion", version.clone()));
        }
        if project.kind.has_loader() {
            if let Some(loader) = target.loader.as_ref().and_then(loader_type) {
                pairs.push(("modLoaderType", loader.to_string()));
            }
        }
        let answer: Option<Page<RawFile>> = self.get(&format!("/mods/{id}/files"), &pairs).await?;
        let answer = answer.ok_or_else(not_found)?;
        Ok(ContentFiles {
            files: answer
                .data
                .into_iter()
                .filter_map(|raw| file_of(raw, &project))
                .collect(),
            pagination: pagination(
                page.page,
                page.limit,
                answer.pagination.total_count.min(MOST_RESULTS),
            ),
        })
    }

    async fn file(&self, id: &str) -> Result<ContentFile, ContentError> {
        let id = id_of(id).ok_or_else(not_found)?;
        let answer: Option<Data<Vec<RawFile>>> = self
            .post("/mods/files", &FileIds { file_ids: &[id] })
            .await?;
        let raw = answer
            .and_then(|answer| answer.data.into_iter().find(|raw| raw.id == id))
            .ok_or_else(not_found)?;
        let project = self.project(raw.mod_id).await?.ok_or_else(not_found)?;
        file_of(raw, &project).ok_or_else(not_found)
    }

    /// The files are asked for in batches, then their projects in batches: every file's page needs its project.
    async fn files_by_id(&self, ids: &[&str]) -> Result<Vec<ContentFile>, ContentError> {
        let mut asked: Vec<u64> = Vec::new();
        for id in ids.iter().filter_map(|id| id_of(id)) {
            if !asked.contains(&id) {
                asked.push(id);
            }
        }
        let mut raws: Vec<RawFile> = Vec::new();
        for chunk in asked.chunks(BATCH) {
            let answer: Option<Data<Vec<RawFile>>> = self
                .post("/mods/files", &FileIds { file_ids: chunk })
                .await?;
            raws.extend(answer.map(|answer| answer.data).unwrap_or_default());
        }
        let mut project_ids: Vec<u64> = Vec::new();
        for raw in &raws {
            if !project_ids.contains(&raw.mod_id) {
                project_ids.push(raw.mod_id);
            }
        }
        let projects = self.projects_by_id(&project_ids).await?;
        let mut files: Vec<ContentFile> = raws
            .into_iter()
            .filter_map(|raw| {
                let project = projects.get(&raw.mod_id)?;
                file_of(raw, project)
            })
            .collect();
        let mut ordered = Vec::new();
        for id in asked {
            if let Some(index) = files.iter().position(|file| file.id == id.to_string()) {
                ordered.push(files.swap_remove(index));
            }
        }
        Ok(ordered)
    }

    async fn changelog(
        &self,
        project_id: &str,
        file_id: &str,
    ) -> Result<Option<String>, ContentError> {
        let project_id = id_of(project_id).ok_or_else(not_found)?;
        let file_id = id_of(file_id).ok_or_else(not_found)?;
        self.project(project_id).await?.ok_or_else(not_found)?;
        let answer: Option<Data<Option<String>>> = self
            .get(
                &format!("/mods/{project_id}/files/{file_id}/changelog"),
                &[],
            )
            .await?;
        Ok(non_empty(answer.ok_or_else(not_found)?.data))
    }

    /// From the newest files CurseForge lists next to each project: no request per file.
    async fn newest(
        &self,
        installed: &[InstalledContent],
        target: &ContentTarget,
        level: ReleaseLevel,
    ) -> Result<Vec<NewestFile>, ContentError> {
        let ids: Vec<&str> = installed
            .iter()
            .map(|file| file.project_id.as_str())
            .collect();
        let projects = self.projects(&ids).await?;
        Ok(newest_of(&projects, installed, target, level))
    }

    /// CurseForge answers every fingerprint at once with the file behind each; the projects come in one more request. A match is taken only when the file's SHA-1 is the one CurseForge publishes.
    async fn identify(&self, files: &[HashedFile]) -> Result<Vec<IdentifiedFile>, ContentError> {
        let mut fingerprints: Vec<u32> = Vec::new();
        for file in files {
            if !fingerprints.contains(&file.fingerprint) {
                fingerprints.push(file.fingerprint);
            }
        }
        if fingerprints.is_empty() {
            return Ok(Vec::new());
        }
        let mut matches = Vec::new();
        for chunk in fingerprints.chunks(CONTENT_FINGERPRINTS_MAX) {
            let answer: Option<Data<RawMatches>> = self
                .post(
                    &format!("/fingerprints/{MINECRAFT}"),
                    &Fingerprints {
                        fingerprints: chunk,
                    },
                )
                .await?;
            let found = answer
                .and_then(|answer| answer.data.exact_matches)
                .unwrap_or_default();
            let mut project_ids: Vec<u64> = Vec::new();
            for found in &found {
                if !project_ids.contains(&found.file.mod_id) {
                    project_ids.push(found.file.mod_id);
                }
            }
            let projects = self.projects_by_id(&project_ids).await?;
            for found in found {
                let Some(fingerprint) = found.file.file_fingerprint else {
                    continue;
                };
                let Some(project) = projects.get(&found.file.mod_id) else {
                    continue;
                };
                let Some(file) = file_of(found.file, project) else {
                    continue;
                };
                matches.push(Matched {
                    fingerprint,
                    project: project.clone(),
                    file,
                });
            }
        }
        Ok(identified_of(files, &matches))
    }
}

#[cfg(test)]
mod tests {
    use launcher_api::{ContentAge, ContentEnvironment, ContentFilters, ContentLoader};

    use super::*;
    use crate::testing::Site;

    const KEY: &str = "$2a$10$abcdefghijklmnopqrstuv";
    const CREATE: &str = r#"{"id":328085,"gameId":432,"name":"Create","slug":"create","links":{"websiteUrl":"https://www.curseforge.com/minecraft/mc-mods/create/","wikiUrl":"https://github.com/Creators-of-Create/Create/wiki","issuesUrl":"https://github.com/Creators-of-Create/Create/issues","sourceUrl":"https://github.com/Creators-of-Create/Create"},"summary":"Building Tools and Aesthetic Technology","downloadCount":123456789,"classId":6,"categories":[{"id":412,"name":"Technology","slug":"technology"},{"id":424,"name":"Decoration","slug":"cosmetic"}],"authors":[{"id":1,"name":"simibubi","url":"https://www.curseforge.com/members/simibubi"}],"logo":{"thumbnailUrl":"https://media.forgecdn.net/avatars/thumbnails/201/311/64/64/create.png"},"screenshots":[{"title":"Hi","thumbnailUrl":"https://media.forgecdn.net/attachments/thumbnails/1.png","url":"https://media.forgecdn.net/attachments/1.png"}],"latestFilesIndexes":[{"gameVersion":"1.21.1","fileId":6641610,"filename":"create-1.21.1-6.0.6.jar","releaseType":1,"modLoader":6},{"gameVersion":"1.20.1","fileId":6000000,"filename":"create-1.20.1-0.5.1.jar","releaseType":2,"modLoader":1},{"gameVersion":"1.21.1","fileId":6600000,"filename":"create-1.21.1-6.0.5.jar","releaseType":1,"modLoader":null}],"dateCreated":"2019-01-01T00:00:00.000Z","dateModified":"2026-09-01T10:00:00.000Z","dateReleased":"2026-09-01T10:00:00.000Z","isAvailable":true}"#;
    const MODPACK: &str = r#"{"id":1,"gameId":432,"name":"A pack","slug":"a-pack","links":{"websiteUrl":"https://www.curseforge.com/minecraft/modpacks/a-pack"},"summary":"","downloadCount":5,"classId":4471,"categories":[],"authors":[],"logo":null,"latestFilesIndexes":[],"dateModified":"2026-09-01T10:00:00.000Z","dateReleased":"2026-09-01T10:00:00.000Z"}"#;
    const CREATE_FILE: &str = r#"{"id":6641610,"gameId":432,"modId":328085,"isAvailable":true,"displayName":"Create 6.0.6 for NeoForge 1.21.1","fileName":"create-1.21.1-6.0.6.jar","releaseType":1,"fileStatus":4,"hashes":[{"value":"A9993E364706816ABA3E25717850C26C9CD0D89D","algo":1},{"value":"deadbeef","algo":2}],"fileDate":"2026-09-01T10:00:00.000Z","fileLength":17654321,"downloadCount":42,"downloadUrl":"https://edge.forgecdn.net/files/6641/610/create-1.21.1-6.0.6.jar","gameVersions":["1.21.1","NeoForge","Client","Forge"],"dependencies":[{"modId":238222,"relationType":3},{"modId":1,"relationType":2},{"modId":2,"relationType":1}],"fileFingerprint":77}"#;
    const BLOCKED_FILE: &str = r#"{"id":5,"gameId":432,"modId":328085,"displayName":"","fileName":"create-old.jar","releaseType":3,"hashes":[{"value":"bbbb","algo":1}],"fileDate":null,"fileLength":10,"downloadUrl":null,"gameVersions":["1.20.1","Forge"],"dependencies":null,"fileFingerprint":78}"#;

    fn api(site: &Site) -> CurseforgeApi {
        CurseforgeApi::at(&site.url(), KEY).unwrap()
    }

    fn target() -> ContentTarget {
        ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: Some(ContentLoader::Neoforge),
        }
    }

    fn key_header_of(request: &str) -> Option<String> {
        request.lines().find_map(|line| {
            line.to_ascii_lowercase()
                .strip_prefix("x-api-key: ")
                .map(str::to_owned)
        })
    }

    #[tokio::test]
    async fn every_request_carries_the_key_and_asks_for_json() {
        let site = Site::open().await;
        site.page("/games/432", r#"{"data":{"id":432,"name":"Minecraft"}}"#);
        let api = api(&site);

        api.check().await.unwrap();

        let requests = site.requests();
        assert_eq!(requests.len(), 1);
        assert!(
            requests[0].starts_with("GET /games/432 "),
            "{}",
            requests[0]
        );
        assert_eq!(key_header_of(&requests[0]).as_deref(), Some(KEY));
        assert!(requests[0]
            .to_ascii_lowercase()
            .contains("accept: application/json"));
        assert!(requests[0].contains("createrington-launcher/"));
    }

    #[tokio::test]
    async fn a_refused_key_is_told_apart_from_other_refusals() {
        let site = Site::open().await;
        site.answer("/games/432", 403, "", r#"{"error":"forbidden"}"#);
        let api = api(&site);
        let error = api.check().await.unwrap_err();
        assert!(
            matches!(error, ContentError::KeyRefused { .. }),
            "{error:?}"
        );
        assert_eq!(*error.site(), ProjectSource::Curseforge);

        site.answer("/games/432", 401, "", "");
        assert!(matches!(
            api.check().await.unwrap_err(),
            ContentError::KeyRefused { .. }
        ));
        site.answer("/games/432", 400, "", "bad");
        assert!(matches!(
            api.check().await.unwrap_err(),
            ContentError::Refused { status: 400, .. }
        ));
        site.answer("/games/432", 503, "", "");
        assert!(matches!(
            api.check().await.unwrap_err(),
            ContentError::Unavailable { status: 503, .. }
        ));
    }

    #[test]
    fn a_key_with_characters_a_header_cannot_carry_is_refused_before_any_request() {
        for key in ["", "abc def", "key\n", "clé", "\u{7f}"] {
            assert!(
                matches!(CurseforgeApi::new(key), Err(KeyError::Malformed)),
                "{key:?}"
            );
        }
        assert!(CurseforgeApi::new(KEY).is_ok());
    }

    #[tokio::test]
    async fn filters_are_sent_as_categories_and_a_sort_field_and_nothing_only_modrinth_knows() {
        let site = Site::open().await;
        site.page(
            "/mods/search",
            r#"{"data":[],"pagination":{"index":0,"pageSize":20,"resultCount":0,"totalCount":0}}"#,
        );
        let api = api(&site);
        let sorted = |sort| ContentQuery {
            text: String::new(),
            kind: ContentKind::Mod,
            target: ContentTarget::default(),
            filters: ContentFilters {
                categories: vec!["412".into(), "storage".into(), "420".into()],
                sort,
                environment: Some(ContentEnvironment::Client),
                updated_within: Some(ContentAge::Month),
                license: Some("MIT".into()),
                open_source: true,
                loader: Some(ContentLoader::Fabric),
                minecraft_version: Some("1.20.1".into()),
            },
            page: ContentPage::default(),
        };

        for sort in [
            None,
            Some(ContentSort::Relevance),
            Some(ContentSort::Downloads),
            Some(ContentSort::Newest),
            Some(ContentSort::Updated),
        ] {
            api.search(&sorted(sort)).await.unwrap();
        }

        let asked: Vec<String> = site.targets();
        let fields: Vec<&str> = asked
            .iter()
            .map(|target| {
                target
                    .split('&')
                    .find_map(|pair| pair.strip_prefix("sortField="))
                    .unwrap()
            })
            .collect();
        assert_eq!(fields, ["2", "2", "6", "11", "3"]);
        assert!(
            asked
                .iter()
                .all(|target| target.ends_with("&categoryIds=[412,420]")),
            "{asked:?}"
        );
    }

    #[tokio::test]
    async fn categories_of_a_class_name_their_parent_but_not_the_class() {
        let site = Site::open().await;
        site.page(
            "/categories",
            r#"{"data":[
                {"id":6,"gameId":432,"name":"Mods","slug":"mc-mods","classId":null,"parentCategoryId":null,"isClass":true},
                {"id":412,"gameId":432,"name":"Technology","slug":"technology","classId":6,"parentCategoryId":6},
                {"id":417,"gameId":432,"name":"Energy","slug":"technology-energy","classId":6,"parentCategoryId":412},
                {"id":393,"gameId":432,"name":"16x","slug":"16x","classId":12,"parentCategoryId":12}
            ]}"#,
        );
        let api = api(&site);

        let found = api.categories(&ContentKind::Mod).await.unwrap();
        let other = api
            .categories(&ContentKind::Other("datapack".into()))
            .await
            .unwrap();

        assert_eq!(
            found,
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
        assert!(other.is_empty());
        assert_eq!(
            site.targets(),
            ["GET /categories?gameId=432&classId=6"],
            "a kind without a class is not asked"
        );
    }

    #[tokio::test]
    async fn a_search_is_asked_as_the_app_asks_it_and_read_into_the_launcher_shape() {
        let site = Site::open().await;
        site.page(
            "/mods/search",
            &format!(
                r#"{{"data":[{CREATE},{MODPACK}],"pagination":{{"index":0,"pageSize":2,"resultCount":2,"totalCount":50000}}}}"#
            ),
        );
        let api = api(&site);
        let query = ContentQuery {
            text: "create & co".into(),
            kind: ContentKind::Mod,
            target: target(),
            filters: ContentFilters::default(),
            page: ContentPage { page: 1, limit: 2 },
        };

        let found = api.search(&query).await.unwrap();

        assert_eq!(found.projects.len(), 1, "a hit of another kind is left out");
        let create = &found.projects[0];
        assert_eq!(create.project.id, "328085");
        assert_eq!(create.project.slug, "create");
        assert_eq!(create.project.kind, ContentKind::Mod);
        assert_eq!(create.project.author.as_deref(), Some("simibubi"));
        assert_eq!(
            create.project.url,
            "https://www.curseforge.com/minecraft/mc-mods/create"
        );
        assert!(create
            .project
            .icon_url
            .as_deref()
            .unwrap()
            .ends_with("create.png"));
        assert_eq!(create.downloads, 123456789);
        assert_eq!(create.project.latest_files.len(), 3);
        assert_eq!(
            create.project.latest_files[0].loader,
            Some(ContentLoader::Neoforge)
        );
        assert_eq!(
            create.project.latest_files[1].release_type,
            ReleaseType::Beta
        );
        assert_eq!(create.project.latest_files[2].loader, None);
        assert_eq!(
            found.pagination.total, 10000,
            "capped at what CurseForge pages"
        );
        assert_eq!(found.pagination.total_pages, 5000);
        assert_eq!(
            site.targets(),
            ["GET /mods/search?gameId=432&classId=6&sortField=2&sortOrder=desc&index=2&pageSize=2&searchFilter=create & co&gameVersion=1.21.1&modLoaderType=6"]
        );

        let shaders = ContentQuery {
            text: String::new(),
            kind: ContentKind::Shader,
            target: target(),
            filters: ContentFilters::default(),
            page: ContentPage::default(),
        };
        api.search(&shaders).await.unwrap();
        assert_eq!(
            site.targets()[1],
            "GET /mods/search?gameId=432&classId=6552&sortField=2&sortOrder=desc&index=0&pageSize=20&gameVersion=1.21.1",
            "no loader for a shader, no text when empty"
        );

        let unknown = ContentQuery {
            kind: ContentKind::Other("datapack".into()),
            ..shaders
        };
        assert!(api.search(&unknown).await.unwrap().projects.is_empty());
        assert_eq!(
            site.requests().len(),
            2,
            "a kind without a class is not asked"
        );
    }

    #[tokio::test]
    async fn projects_are_asked_for_in_one_batch_and_remembered() {
        let site = Site::open().await;
        site.page("/mods", &format!(r#"{{"data":[{MODPACK},{CREATE}]}}"#));
        let api = api(&site);

        let found = api.projects(&["1", "328085", "x", "1", "9"]).await.unwrap();

        assert_eq!(found.len(), 2, "in the order asked, a modpack among them");
        assert_eq!(found[0].name, "A pack");
        assert_eq!(found[1].name, "Create");
        let requests = site.requests();
        assert_eq!(requests.len(), 1);
        assert!(requests[0].starts_with("POST /mods "));
        assert!(
            requests[0].ends_with(r#"{"modIds":[1,328085,9]}"#),
            "{}",
            requests[0]
        );

        let again = api.projects(&["328085", "1", "9"]).await.unwrap();
        assert_eq!(again.len(), 2);
        assert_eq!(
            site.requests().len(),
            1,
            "every answer is remembered, the missing ones too"
        );
    }

    #[tokio::test]
    async fn a_logo_without_a_thumbnail_shows_its_full_picture() {
        let site = Site::open().await;
        let full = "https://media.forgecdn.net/avatars/1969/863/639217114177376898.webp";
        let pack = MODPACK.replace(
            r#""logo":null"#,
            &format!(r#""logo":{{"thumbnailUrl":"","url":"{full}"}}"#),
        );
        site.page("/mods", &format!(r#"{{"data":[{pack},{CREATE}]}}"#));
        let api = api(&site);

        let found = api.projects(&["1", "328085"]).await.unwrap();

        assert_eq!(found[0].icon_url.as_deref(), Some(full));
        assert!(
            found[1]
                .icon_url
                .as_deref()
                .unwrap()
                .ends_with("create.png"),
            "a thumbnail is preferred"
        );
    }

    #[tokio::test]
    async fn a_batch_nobody_knows_is_a_404_and_answers_nothing() {
        let site = Site::open().await;
        let api = api(&site);
        assert!(api.projects(&["7"]).await.unwrap().is_empty());
        assert_eq!(site.requests().len(), 1);
    }

    #[tokio::test]
    async fn details_take_the_project_and_its_description_in_two_questions() {
        let site = Site::open().await;
        site.page("/mods/328085", &format!(r#"{{"data":{CREATE}}}"#));
        site.page("/mods/328085/description", r#"{"data":"<p>Hi</p>"}"#);
        site.page("/mods/1", &format!(r#"{{"data":{MODPACK}}}"#));
        let api = api(&site);

        let details = api.project_details("328085").await.unwrap();

        assert_eq!(details.project.name, "Create");
        assert_eq!(details.description.as_deref(), Some("<p>Hi</p>"));
        assert_eq!(details.downloads, Some(123456789));
        assert_eq!(details.followers, None);
        assert_eq!(details.categories, ["Technology", "Decoration"]);
        assert_eq!(details.license, None);
        assert!(details
            .links
            .source
            .as_deref()
            .unwrap()
            .ends_with("/Create"));
        assert!(details.links.wiki.as_deref().unwrap().ends_with("/wiki"));
        assert_eq!(details.links.discord, None);
        assert_eq!(
            details.created_at.as_deref(),
            Some("2019-01-01T00:00:00.000Z")
        );
        assert_eq!(
            details.updated_at.as_deref(),
            Some("2026-09-01T10:00:00.000Z")
        );
        assert_eq!(
            details.gallery,
            ["https://media.forgecdn.net/attachments/1.png"]
        );
        assert_eq!(
            site.targets(),
            ["GET /mods/328085", "GET /mods/328085/description"]
        );

        let modpack = api.project_details("1").await.unwrap();
        assert_eq!(modpack.project.kind, ContentKind::Modpack);
        assert_eq!(modpack.description, None, "a pack without a description");
        let missing = api.project_details("2").await.unwrap_err();
        assert!(matches!(missing, ContentError::NotFound { .. }));
        let odd = api.project_details("AANobbMI").await.unwrap_err();
        assert!(matches!(odd, ContentError::NotFound { .. }));
        assert_eq!(site.requests().len(), 5);

        site.page("/mods/328085/description", r#"{"data":"  "}"#);
        let blank = api.project_details("328085").await.unwrap();
        assert_eq!(blank.description, None);
    }

    #[tokio::test]
    async fn files_are_listed_for_the_target_with_the_page_of_each_and_the_loader_only_for_a_mod() {
        let site = Site::open().await;
        site.page("/mods", &format!(r#"{{"data":[{CREATE}]}}"#));
        site.page(
            "/mods/328085/files",
            &format!(
                r#"{{"data":[{CREATE_FILE},{BLOCKED_FILE},{{"id":6,"modId":328085,"fileName":"no-hash.jar","fileLength":1,"hashes":[]}}],"pagination":{{"index":0,"pageSize":20,"resultCount":3,"totalCount":3}}}}"#
            ),
        );
        let api = api(&site);

        let listed = api
            .files("328085", &target(), ContentPage::default())
            .await
            .unwrap();

        assert_eq!(listed.files.len(), 2, "a file without a SHA-1 is left out");
        let file = &listed.files[0];
        assert_eq!(file.id, "6641610");
        assert_eq!(file.project_id, "328085");
        assert_eq!(file.file_name, "create-1.21.1-6.0.6.jar");
        assert_eq!(file.display_name, "Create 6.0.6 for NeoForge 1.21.1");
        assert_eq!(file.size, 17654321);
        assert_eq!(file.sha1, "a9993e364706816aba3e25717850c26c9cd0d89d");
        assert_eq!(
            file.page_url,
            "https://www.curseforge.com/minecraft/mc-mods/create/files/6641610"
        );
        assert_eq!(file.download.served_by, PackFileSource::Curseforge);
        assert!(file.download.url.as_deref().unwrap().ends_with("6.0.6.jar"));
        assert_eq!(file.release_type, ReleaseType::Release);
        assert_eq!(
            file.published_at.as_deref(),
            Some("2026-09-01T10:00:00.000Z")
        );
        assert_eq!(file.game_versions, ["1.21.1"]);
        assert_eq!(
            file.loaders,
            [ContentLoader::Neoforge, ContentLoader::Forge]
        );
        assert_eq!(
            file.dependencies.len(),
            2,
            "only required and optional relations"
        );
        assert!(file.dependencies[0].required);
        assert_eq!(file.dependencies[0].project_id, "238222");
        assert!(!file.dependencies[1].required);
        assert_eq!(file.downloads, Some(42));
        assert_eq!(file.changelog, None);
        let blocked = &listed.files[1];
        assert_eq!(
            blocked.display_name, "create-old.jar",
            "a blank display name is the file name"
        );
        assert_eq!(blocked.download.served_by, PackFileSource::Manual);
        assert_eq!(blocked.download.url, None);
        assert_eq!(blocked.release_type, ReleaseType::Alpha);
        assert_eq!(blocked.published_at, None);
        assert!(blocked.dependencies.is_empty());
        assert_eq!(listed.pagination.total, 3);
        assert_eq!(
            site.targets(),
            [
                "POST /mods",
                "GET /mods/328085/files?index=0&pageSize=20&gameVersion=1.21.1&modLoaderType=6"
            ]
        );

        let missing = api
            .files("2", &target(), ContentPage::default())
            .await
            .unwrap_err();
        assert!(matches!(missing, ContentError::NotFound { .. }));
    }

    #[tokio::test]
    async fn a_resource_pack_is_not_filtered_by_loader() {
        let site = Site::open().await;
        let faithful = CREATE.replace(r#""classId":6"#, r#""classId":12"#).replace(
            r#""websiteUrl":"https://www.curseforge.com/minecraft/mc-mods/create/""#,
            r#""websiteUrl":"""#,
        );
        site.page("/mods", &format!(r#"{{"data":[{faithful}]}}"#));
        site.page(
            "/mods/328085/files",
            r#"{"data":[],"pagination":{"index":0,"pageSize":20,"resultCount":0,"totalCount":0}}"#,
        );
        let api = api(&site);

        let listed = api
            .files(
                "328085",
                &target(),
                ContentPage {
                    page: 3,
                    limit: 500,
                },
            )
            .await
            .unwrap();

        assert!(listed.files.is_empty());
        assert_eq!(listed.pagination.limit, 50);
        assert_eq!(
            site.targets()[1],
            "GET /mods/328085/files?index=150&pageSize=50&gameVersion=1.21.1"
        );
        let project = api.projects(&["328085"]).await.unwrap().remove(0);
        assert_eq!(project.kind, ContentKind::Resourcepack);
        assert_eq!(
            project.url, "https://www.curseforge.com/minecraft/texture-packs/create",
            "a project without a page address gets one from its class and slug"
        );
    }

    #[tokio::test]
    async fn one_file_is_asked_for_by_its_number_and_needs_its_project() {
        let site = Site::open().await;
        site.page("/mods/files", &format!(r#"{{"data":[{CREATE_FILE}]}}"#));
        site.page("/mods", &format!(r#"{{"data":[{CREATE}]}}"#));
        let api = api(&site);

        let file = api.file("6641610").await.unwrap();

        assert_eq!(file.file_name, "create-1.21.1-6.0.6.jar");
        assert!(file.page_url.ends_with("/create/files/6641610"));
        let requests = site.requests();
        assert!(requests[0].starts_with("POST /mods/files "));
        assert!(requests[0].ends_with(r#"{"fileIds":[6641610]}"#));
        assert!(requests[1].ends_with(r#"{"modIds":[328085]}"#));

        let other = api.file("7").await.unwrap_err();
        assert!(
            matches!(other, ContentError::NotFound { .. }),
            "an answer for another file is no answer"
        );

        site.page(
            "/mods/files",
            &format!(
                r#"{{"data":[{}]}}"#,
                CREATE_FILE.replace(r#""gameId":432"#, r#""gameId":1"#)
            ),
        );
        let wrong_game = api.file("6641610").await.unwrap_err();
        assert!(matches!(wrong_game, ContentError::NotFound { .. }));
    }

    #[tokio::test]
    async fn files_are_asked_for_by_their_numbers_in_one_batch_with_their_projects_in_another() {
        let site = Site::open().await;
        site.page(
            "/mods/files",
            &format!(r#"{{"data":[{BLOCKED_FILE},{CREATE_FILE}]}}"#),
        );
        site.page("/mods", &format!(r#"{{"data":[{CREATE}]}}"#));
        let api = api(&site);

        let files = api
            .files_by_id(&["6641610", "x", "5", "6641610", "7"])
            .await
            .unwrap();

        assert_eq!(files.len(), 2, "answered in the order asked");
        assert_eq!(files[0].id, "6641610");
        assert_eq!(files[1].id, "5");
        assert_eq!(files[1].download.served_by, PackFileSource::Manual);
        let requests = site.requests();
        assert_eq!(requests.len(), 2);
        assert!(requests[0].ends_with(r#"{"fileIds":[6641610,5,7]}"#));
        assert!(requests[1].ends_with(r#"{"modIds":[328085]}"#));

        let projects = api.projects(&["328085"]).await.unwrap();
        assert_eq!(projects.len(), 1);
        assert_eq!(
            site.requests().len(),
            2,
            "the projects of the files are remembered: asking for them again costs nothing"
        );
    }

    #[tokio::test]
    async fn a_modpack_is_content_of_its_own_kind_and_searched_with_a_loader() {
        let site = Site::open().await;
        site.page(
            "/mods/search",
            &format!(
                r#"{{"data":[{MODPACK}],"pagination":{{"index":0,"pageSize":20,"resultCount":1,"totalCount":1}}}}"#
            ),
        );
        let api = api(&site);
        let fit = PackFit {
            loaders: vec![ContentLoader::Neoforge, ContentLoader::Fabric],
            minecraft_versions: vec!["1.21.1".into()],
        };
        let query = ContentQuery {
            text: String::new(),
            kind: ContentKind::Modpack,
            target: ContentTarget::default(),
            filters: ContentFilters {
                loader: Some(ContentLoader::Fabric),
                minecraft_version: Some("1.21.1".into()),
                ..ContentFilters::default()
            },
            page: ContentPage::default(),
        };

        let found = api.search_packs(&query, &fit).await.unwrap();

        assert_eq!(found.projects.len(), 1);
        assert_eq!(found.projects[0].project.kind, ContentKind::Modpack);
        assert_eq!(
            found.projects[0].project.url,
            "https://www.curseforge.com/minecraft/modpacks/a-pack"
        );
        assert_eq!(
            site.targets(),
            ["GET /mods/search?gameId=432&classId=4471&sortField=2&sortOrder=desc&index=0&pageSize=20&gameVersion=1.21.1&modLoaderType=4"]
        );
        let outside = ContentQuery {
            filters: ContentFilters {
                loader: Some(ContentLoader::Forge),
                ..ContentFilters::default()
            },
            ..query
        };
        assert!(api
            .search_packs(&outside, &fit)
            .await
            .unwrap()
            .projects
            .is_empty());
        assert_eq!(
            site.requests().len(),
            1,
            "a loader outside the fit asks nothing"
        );
    }

    #[tokio::test]
    async fn a_changelog_is_asked_for_a_file_of_a_known_project_only() {
        let site = Site::open().await;
        site.page("/mods", &format!(r#"{{"data":[{CREATE}]}}"#));
        site.page(
            "/mods/328085/files/6641610/changelog",
            r#"{"data":"<p>Fixed</p>"}"#,
        );
        site.page("/mods/328085/files/1/changelog", r#"{"data":""}"#);
        let api = api(&site);

        let changelog = api.changelog("328085", "6641610").await.unwrap();
        assert_eq!(changelog.as_deref(), Some("<p>Fixed</p>"));
        let none = api.changelog("328085", "1").await.unwrap();
        assert_eq!(none, None);
        let gone = api.changelog("328085", "2").await.unwrap_err();
        assert!(matches!(gone, ContentError::NotFound { .. }));
        let unknown_project = api.changelog("3", "2").await.unwrap_err();
        assert!(matches!(unknown_project, ContentError::NotFound { .. }));
        assert_eq!(
            site.targets(),
            [
                "POST /mods",
                "GET /mods/328085/files/6641610/changelog",
                "GET /mods/328085/files/1/changelog",
                "GET /mods/328085/files/2/changelog",
                "POST /mods"
            ]
        );
    }

    #[tokio::test]
    async fn the_newest_file_comes_from_what_curseforge_lists_next_to_the_project() {
        let site = Site::open().await;
        site.page("/mods", &format!(r#"{{"data":[{CREATE}]}}"#));
        let api = api(&site);
        let installed = |file_id: &str| InstalledContent {
            project_id: "328085".into(),
            file_id: file_id.into(),
            sha1: String::new(),
            kind: ContentKind::Mod,
        };

        let newest = api
            .newest(
                &[installed("6600000"), installed("6641610")],
                &target(),
                ReleaseLevel::Release,
            )
            .await
            .unwrap();

        assert_eq!(newest.len(), 1);
        assert_eq!(newest[0].installed_id, "6600000");
        assert_eq!(newest[0].file_id, "6641610");
        assert_eq!(newest[0].file_name, "create-1.21.1-6.0.6.jar");
        assert_eq!(site.requests().len(), 1);
    }

    #[tokio::test]
    async fn files_are_identified_by_their_fingerprints_and_confirmed_by_hash() {
        let site = Site::open().await;
        site.page(
            "/fingerprints/432",
            &format!(
                r#"{{"data":{{"isCacheBuilt":true,"exactMatches":[{{"id":328085,"file":{CREATE_FILE},"latestFiles":[]}},{{"id":328085,"file":{BLOCKED_FILE},"latestFiles":[]}}],"exactFingerprints":[77,78],"partialMatches":[],"partialMatchFingerprints":{{}},"unmatchedFingerprints":[5]}}}}"#
            ),
        );
        site.page("/mods", &format!(r#"{{"data":[{CREATE}]}}"#));
        let api = api(&site);
        let hashed = |sha1: &str, fingerprint: u32| HashedFile {
            sha1: sha1.into(),
            fingerprint,
        };
        const SHA1: &str = "a9993e364706816aba3e25717850c26c9cd0d89d";

        let identified = api
            .identify(&[
                hashed(SHA1, 77),
                hashed("cccc", 5),
                hashed("dddd", 78),
                hashed(SHA1, 77),
            ])
            .await
            .unwrap();

        assert_eq!(identified.len(), 2, "a fingerprint alone is no match");
        assert_eq!(identified[0].sha1, SHA1);
        assert_eq!(identified[0].project.name, "Create");
        assert_eq!(identified[0].file.id, "6641610");
        assert_eq!(identified[1].sha1, SHA1);
        let requests = site.requests();
        assert_eq!(requests.len(), 2);
        assert!(requests[0].starts_with("POST /fingerprints/432 "));
        assert!(
            requests[0].ends_with(r#"{"fingerprints":[77,5,78]}"#),
            "{}",
            requests[0]
        );
        assert!(requests[1].ends_with(r#"{"modIds":[328085]}"#));
        assert!(api.identify(&[]).await.unwrap().is_empty());
        assert_eq!(site.requests().len(), 2);
    }

    #[tokio::test]
    async fn after_curseforge_could_not_be_reached_it_is_left_alone_for_a_while() {
        let unreachable = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            format!("http://{}", listener.local_addr().unwrap())
        };
        let api = CurseforgeApi::at(&unreachable, KEY).unwrap();

        let error = api.check().await.unwrap_err();
        assert!(matches!(error, ContentError::Network { .. }), "{error:?}");

        let error = api.check().await.unwrap_err();
        assert!(
            matches!(error, ContentError::Unreachable { .. }),
            "the next question is refused without a request: {error:?}"
        );
    }

    #[tokio::test]
    async fn a_rate_limit_is_waited_out_once() {
        let site = Site::open().await;
        site.once("/games/432", 429, "Retry-After: 0\r\n", "");
        site.page("/games/432", r#"{"data":{"id":432}}"#);
        let api = api(&site);

        api.check().await.unwrap();

        assert_eq!(site.requests().len(), 2);
        site.answer("/games/432", 429, "", "");
        let error = api.check().await.unwrap_err();
        assert!(matches!(
            error,
            ContentError::Unavailable { status: 429, .. }
        ));
    }

    #[tokio::test]
    async fn an_absurd_retry_after_is_refused_instead_of_overflowing_the_clock() {
        let site = Site::open().await;
        site.answer(
            "/games/432",
            429,
            "Retry-After: 18446744073709551615\r\n",
            "",
        );
        let api = api(&site);

        let error = api.check().await.unwrap_err();

        assert!(matches!(
            error,
            ContentError::Unavailable { status: 429, .. }
        ));
        assert_eq!(site.requests().len(), 1);
        let error = api.check().await.unwrap_err();
        assert!(matches!(
            error,
            ContentError::Unavailable { status: 429, .. }
        ));
        assert_eq!(site.requests().len(), 1);
    }

    #[tokio::test]
    async fn the_last_page_curseforge_serves_is_cut_short_instead_of_refused() {
        let site = Site::open().await;
        site.page(
            "/mods/search",
            r#"{"data":[],"pagination":{"index":9990,"pageSize":10,"resultCount":0,"totalCount":50000}}"#,
        );
        site.page("/mods", &format!(r#"{{"data":[{CREATE}]}}"#));
        site.page(
            "/mods/328085/files",
            r#"{"data":[],"pagination":{"index":9990,"pageSize":10,"resultCount":0,"totalCount":20000}}"#,
        );
        let api = api(&site);
        let page = ContentPage {
            page: 333,
            limit: 30,
        };
        let query = ContentQuery {
            text: String::new(),
            kind: ContentKind::Mod,
            target: ContentTarget::default(),
            filters: ContentFilters::default(),
            page,
        };

        let found = api.search(&query).await.unwrap();
        assert_eq!(
            found.pagination.limit, 30,
            "the page keeps the size asked for"
        );
        let listed = api
            .files("328085", &ContentTarget::default(), page)
            .await
            .unwrap();
        assert_eq!(listed.pagination.total, 10000);
        let past = api
            .files(
                "328085",
                &ContentTarget::default(),
                ContentPage {
                    page: 334,
                    limit: 30,
                },
            )
            .await
            .unwrap();
        assert!(past.files.is_empty());

        assert_eq!(
            site.targets(),
            [
                "GET /mods/search?gameId=432&classId=6&sortField=2&sortOrder=desc&index=9990&pageSize=10",
                "POST /mods",
                "GET /mods/328085/files?index=9990&pageSize=10"
            ],
            "a page past the end is not asked for"
        );
    }

    #[tokio::test]
    async fn the_key_does_not_follow_a_redirect() {
        let site = Site::open().await;
        site.answer(
            "/games/432",
            302,
            "Location: http://127.0.0.1:1/elsewhere\r\n",
            "",
        );
        let api = api(&site);

        let error = api.check().await.unwrap_err();

        assert!(
            matches!(error, ContentError::Refused { status: 302, .. }),
            "{error:?}"
        );
        assert_eq!(site.requests().len(), 1);
    }

    #[test]
    fn a_game_version_starts_with_two_numbers() {
        assert!(is_game_version("1.21.1"));
        assert!(is_game_version("1.20"));
        assert!(!is_game_version("NeoForge"));
        assert!(!is_game_version("1.x"));
        assert!(!is_game_version("Client"));
        assert!(!is_game_version(".1"));
    }

    /// Needs `CURSEFORGE_API_KEY` in the environment; run with `cargo test -p launcher-content -- --ignored`.
    #[tokio::test]
    #[ignore]
    async fn the_real_curseforge_answers_create_in_the_shape() {
        let key = std::env::var("CURSEFORGE_API_KEY").expect("CURSEFORGE_API_KEY");
        let api = CurseforgeApi::new(&key).unwrap();
        api.check().await.unwrap();

        let query = ContentQuery {
            text: "create".into(),
            kind: ContentKind::Mod,
            target: target(),
            filters: ContentFilters::default(),
            page: ContentPage::default(),
        };
        let found = api.search(&query).await.unwrap();
        assert!(found
            .projects
            .iter()
            .any(|hit| hit.project.slug == "create"));

        let details = api.project_details("328085").await.unwrap();
        assert_eq!(details.project.slug, "create");
        assert!(details.description.is_some());
        assert!(!details.categories.is_empty());

        let listed = api
            .files("328085", &target(), ContentPage::default())
            .await
            .unwrap();
        assert!(!listed.files.is_empty());
        let file = &listed.files[0];
        assert_eq!(file.sha1.len(), 40);
        let same = api.file(&file.id).await.unwrap();
        assert_eq!(same.sha1, file.sha1);
        let changelog = api.changelog("328085", &file.id).await.unwrap();
        assert!(changelog.is_some());
    }
}
