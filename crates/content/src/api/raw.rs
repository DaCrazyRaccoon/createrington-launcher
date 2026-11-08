use launcher_api::{
    ContentDependency, ContentDownload, ContentFile, ContentKind, ContentLoader, ContentSort,
    LatestFile, PackFileSource, Project, ProjectSource, ReleaseType,
};
use serde::{Deserialize, Serialize};

use super::{non_empty, MINECRAFT};

const SITE: &str = "https://www.curseforge.com/minecraft";
const SORT_BY_POPULARITY: u32 = 2;
const SORT_BY_LAST_UPDATED: u32 = 3;
const SORT_BY_TOTAL_DOWNLOADS: u32 = 6;
const SORT_BY_RELEASED_DATE: u32 = 11;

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

#[derive(Deserialize)]
pub(super) struct Data<T> {
    pub(super) data: T,
}

#[derive(Deserialize)]
pub(super) struct Page<T> {
    pub(super) data: Vec<T>,
    pub(super) pagination: RawPagination,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RawPagination {
    pub(super) total_count: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RawProject {
    pub(super) id: u64,
    class_id: Option<u64>,
    slug: String,
    name: String,
    summary: Option<String>,
    pub(super) links: Option<RawLinks>,
    logo: Option<RawLogo>,
    authors: Option<Vec<RawAuthor>>,
    pub(super) categories: Option<Vec<RawCategory>>,
    pub(super) screenshots: Option<Vec<RawPicture>>,
    pub(super) download_count: Option<u64>,
    pub(super) date_created: Option<String>,
    pub(super) date_modified: Option<String>,
    latest_files_indexes: Option<Vec<RawIndex>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RawLinks {
    website_url: Option<String>,
    pub(super) wiki_url: Option<String>,
    pub(super) issues_url: Option<String>,
    pub(super) source_url: Option<String>,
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
pub(super) struct RawCategory {
    pub(super) name: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct RawCategoryEntry {
    pub(super) id: u64,
    pub(super) name: String,
    pub(super) class_id: Option<u64>,
    pub(super) parent_category_id: Option<u64>,
    pub(super) is_class: Option<bool>,
}

#[derive(Deserialize)]
pub(super) struct RawPicture {
    pub(super) url: String,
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
pub(super) struct RawFile {
    pub(super) id: u64,
    game_id: Option<u32>,
    pub(super) mod_id: u64,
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
    pub(super) file_fingerprint: Option<u32>,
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
pub(super) struct RawMatches {
    pub(super) exact_matches: Option<Vec<RawMatch>>,
}

#[derive(Deserialize)]
pub(super) struct RawMatch {
    pub(super) file: RawFile,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ModIds<'a> {
    pub(super) mod_ids: &'a [u64],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct FileIds<'a> {
    pub(super) file_ids: &'a [u64],
}

#[derive(Serialize)]
pub(super) struct Fingerprints<'a> {
    pub(super) fingerprints: &'a [u32],
}

pub(super) fn class_of(kind: &ContentKind) -> Option<u64> {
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

pub(super) fn sort_field(sort: Option<ContentSort>) -> u32 {
    match sort {
        None | Some(ContentSort::Relevance) => SORT_BY_POPULARITY,
        Some(ContentSort::Downloads) => SORT_BY_TOTAL_DOWNLOADS,
        Some(ContentSort::Newest) => SORT_BY_RELEASED_DATE,
        Some(ContentSort::Updated) => SORT_BY_LAST_UPDATED,
    }
}

pub(super) fn loader_type(loader: &ContentLoader) -> Option<u32> {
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
pub(super) fn is_game_version(entry: &str) -> bool {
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
pub(super) fn project_of(raw: &RawProject, class: Option<u64>) -> Option<Project> {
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
pub(super) fn file_of(raw: RawFile, project: &Project) -> Option<ContentFile> {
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
