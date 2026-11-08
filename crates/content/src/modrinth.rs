use std::{
    collections::HashMap,
    sync::Mutex,
    time::{Duration, Instant},
};

use launcher_api::{
    ContentCategory, ContentFile, ContentFiles, ContentKind, ContentLoader, ContentPage,
    ContentQuery, ContentSearch, ContentTarget, Pagination, Project, ProjectSource, ReleaseLevel,
};
use reqwest::Client;
use serde::{Deserialize, Serialize};

use self::versions::{file_of, listed_of, page_of, primary_file, Listing, Version, VERSIONS_BATCH};
use crate::{
    error::ContentError,
    source::{
        ContentSource, HashedFile, IdentifiedFile, InstalledContent, ModrinthPack, NewestFile,
        PackFit, ProjectDetails, ProjectLinks,
    },
};

mod requests;
mod search;
mod versions;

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
/// The longest ID or slug Modrinth gives out.
const LONGEST_ID: usize = 64;
const MODPACK_TYPE: &str = "modpack";
const SHA1_LENGTH: usize = 40;

/// Modrinth, asked directly: it needs no key. The rate limit headers of every answer are respected, so a burst of requests waits for the window instead of being refused.
pub struct Modrinth {
    http: Client,
    base_url: String,
    not_before: Mutex<Option<Instant>>,
    listing: Mutex<Option<Listing>>,
}

#[derive(Deserialize)]
struct CategoryTag {
    name: String,
    project_type: String,
    header: String,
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
mod tests;
