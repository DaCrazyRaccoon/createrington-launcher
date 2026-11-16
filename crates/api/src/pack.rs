use std::{future::Future, time::Duration};

use percent_encoding::{utf8_percent_encode, AsciiSet, CONTROLS};
use serde::{Deserialize, Deserializer, Serialize};

use crate::{
    client::ApiClient,
    content::{ContentKind, ContentLoader, ReleaseType},
    error::ApiError,
};

const PACKS_PATH: &str = "/api/launcher/packs";
const PATH_SEGMENT: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'%')
    .add(b'/')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'\\')
    .add(b'`')
    .add(b'{')
    .add(b'}');
const RELEASES_MAX_LIMIT: u32 = 25;
const RESOLVE_PATH: &str = "/api/launcher/packs/files/resolve";
const RESOLVE_MAX_FILES: usize = 1000;
const RESOLVE_TIMEOUT: Duration = Duration::from_secs(90);

/// The newest release of the modpack that is ready for the launcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Pack {
    /// The modpack itself as its site publishes it: name, icon, summary, page. Its source decides which hosts the zip may come from when the zip does not say who serves it. `None` from an app that does not identify it yet, and when the app describes it in a way this launcher cannot read: such a zip is then only taken from CurseForge's CDN.
    #[serde(default, deserialize_with = "readable_project")]
    pub project: Option<Project>,
    pub version: String,
    pub minecraft_version: String,
    pub mod_loader: PackLoader,
    /// The Java the app recommends for the pack. A cross-check, Minecraft's own metadata decides.
    pub java_major_version: u32,
    pub zip: PackZip,
}

fn readable_project<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Project>, D::Error> {
    let Some(described) = Option::<serde_json::Value>::deserialize(deserializer)? else {
        return Ok(None);
    };
    Ok(serde_json::from_value(described)
        .inspect_err(|error| {
            log::warn!("the app describes the pack in a way this launcher cannot read: {error}")
        })
        .ok())
}

fn blank_as_none<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<String>, D::Error> {
    let text = Option::<String>::deserialize(deserializer)?;
    Ok(text.filter(|text| !text.trim().is_empty()))
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct PackLoader {
    /// The loader as the pack's manifest names it, like `neoforge-21.1.249`.
    pub id: String,
}

/// The pack zip, in CurseForge's export format.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PackZip {
    pub file_id: u64,
    pub file_name: String,
    pub url: String,
    pub size: u64,
    pub sha1: String,
    /// Which source serves the zip. `None` from an app that does not say it yet.
    #[serde(default)]
    pub served_by: Option<PackFileSource>,
}

/// The folder of the game a pack file belongs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum PackFolder {
    Mods,
    Resourcepacks,
    Shaderpacks,
}

impl PackFolder {
    pub fn name(self) -> &'static str {
        match self {
            Self::Mods => "mods",
            Self::Resourcepacks => "resourcepacks",
            Self::Shaderpacks => "shaderpacks",
        }
    }
}

/// Which source serves a pack file, as the app picks it. A source this launcher does not know yet is kept by its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum PackFileSource {
    Curseforge,
    /// Modrinth's CDN: for a pack file, a byte-identical copy of one that CurseForge blocks.
    Modrinth,
    /// CurseForge's CDN, reached without its API.
    CurseforgeCdn,
    /// The app's own storage.
    Storage,
    /// No source: the player downloads the file in the browser.
    Manual,
    #[serde(untagged)]
    Other(String),
}

/// Where a project lives. A name this launcher does not know yet is kept as it came.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum ProjectSource {
    Curseforge,
    Modrinth,
    #[serde(untagged)]
    Other(String),
}

impl ProjectSource {
    pub fn name(&self) -> &str {
        match self {
            Self::Curseforge => "curseforge",
            Self::Modrinth => "modrinth",
            Self::Other(name) => name,
        }
    }
}

/// What the app knows about the project a file belongs to, for showing the file. The same shape for every source.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Project {
    pub source: ProjectSource,
    pub id: String,
    pub slug: String,
    pub kind: ContentKind,
    pub name: String,
    pub summary: Option<String>,
    pub author: Option<String>,
    /// `None` when the site has no picture, also when the app passes on an empty address.
    #[serde(default, deserialize_with = "blank_as_none")]
    pub icon_url: Option<String>,
    /// The project's page.
    pub url: String,
    /// The newest file of the project per Minecraft version and loader, as CurseForge lists them through the app. Empty when the source does not answer them: Modrinth, the search, and the pack files answer.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub latest_files: Vec<LatestFile>,
}

/// The newest file of a project for one Minecraft version and loader, as its site lists it next to the project. Enough to tell that a newer file exists; the file itself is asked for by its ID.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct LatestFile {
    pub file_id: String,
    pub file_name: String,
    pub game_version: String,
    /// `None` for a resource pack or a shader, and for a loader the site does not name.
    #[serde(default)]
    pub loader: Option<ContentLoader>,
    #[serde(default = "ReleaseType::release")]
    pub release_type: ReleaseType,
}

/// One file of a pack, with where to get it. Size and SHA-1 are always the ones CurseForge publishes.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackFile {
    pub project_id: u64,
    pub file_id: u64,
    pub file_name: String,
    pub size: u64,
    pub sha1: String,
    pub folder: PackFolder,
    /// `None` when the app did not say which source serves the file.
    #[serde(default)]
    pub source: Option<PackFileSource>,
    /// `None` for a file no source serves: the player has to download it in the browser.
    pub url: Option<String>,
    /// The file's page on CurseForge.
    #[serde(default)]
    pub page_url: Option<String>,
    /// `None` when the app has no row for the project, or answered one in a form this launcher does not read: the project only names and pictures the file, so it never fails an install.
    #[serde(default, deserialize_with = "lenient_project")]
    pub project: Option<Project>,
}

fn lenient_project<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<Project>, D::Error> {
    let value = serde_json::Value::deserialize(deserializer)?;
    if value.is_null() {
        return Ok(None);
    }
    match serde_json::from_value(value) {
        Ok(project) => Ok(Some(project)),
        Err(error) => {
            log::warn!(
                "a project in the app's answer is in a form this launcher does not read: {error}"
            );
            Ok(None)
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackFiles {
    pub files: Vec<PackFile>,
    /// File IDs the app could not place: not on CurseForge, without a hash, or neither a mod, a resource pack nor a shader.
    #[serde(default)]
    pub unresolved_file_ids: Vec<u64>,
}

/// Where the app takes the releases of a pack from. A kind this launcher does not know yet is kept by its name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum PackOrigin {
    /// Releases published on CurseForge.
    Curseforge,
    /// Snapshots of the test server, taken on its starts and restarts.
    Sandbox,
    #[serde(untagged)]
    Other(String),
}

/// The Minecraft server a pack is played on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PackServer {
    pub id: u64,
    pub name: String,
    pub identifier: String,
}

/// A pack the app offers to the player, as its list names it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PackOffer {
    /// What the launcher asks for the pack by.
    pub slug: String,
    pub source: PackOrigin,
    pub name: String,
    pub summary: Option<String>,
    #[serde(default, deserialize_with = "blank_as_none")]
    pub icon_url: Option<String>,
    pub server: Option<PackServer>,
    /// `None` while no release is ready, and for one in a form this launcher cannot read.
    #[serde(default, deserialize_with = "readable_latest")]
    pub latest: Option<Pack>,
}

fn readable_latest<'de, D: Deserializer<'de>>(deserializer: D) -> Result<Option<Pack>, D::Error> {
    let Some(latest) = Option::<serde_json::Value>::deserialize(deserializer)? else {
        return Ok(None);
    };
    Ok(serde_json::from_value(latest)
        .inspect_err(|error| {
            log::warn!("the app offers a release in a form this launcher cannot read: {error}")
        })
        .ok())
}

#[derive(Deserialize)]
struct PackOffers {
    packs: Vec<PackOffer>,
}

/// One page of the releases a player can install, newest first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct PackReleases {
    pub releases: Vec<PackRelease>,
    pub pagination: Pagination,
}

/// A release in the list, with what it changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PackRelease {
    pub version: String,
    /// When the release was published, as an ISO 8601 time.
    pub released_at: Option<String>,
    pub minecraft_version: String,
    pub mod_loader: ReleaseLoader,
    pub changelog: PackChangelog,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct ReleaseLoader {
    /// The loader in lower case, like `neoforge`.
    pub name: String,
    pub version: String,
}

/// What a release changed against the one before it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PackChangelog {
    /// `None` for the first release, which has nothing to be compared with.
    pub previous_version: Option<String>,
    pub added: Vec<PackChange>,
    pub updated: Vec<PackChange>,
    pub removed: Vec<PackChange>,
    /// What the publisher wrote about the release, as Markdown.
    pub notes: Option<String>,
}

/// One mod, resource pack or shader a release added, updated or removed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PackChange {
    pub project_id: u64,
    pub name: String,
    /// The project's page on CurseForge.
    pub url: Option<String>,
    #[serde(default, deserialize_with = "blank_as_none")]
    pub icon_url: Option<String>,
    /// The file's name without its ending, or `Enabled` or `Disabled` when only that changed.
    pub label: String,
    /// The label in the release before. Set for an updated project.
    pub previous_label: Option<String>,
    /// The file ships switched off.
    pub disabled: bool,
}

/// Where a page sits in its list. `page` counts from 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Pagination {
    pub page: u32,
    pub limit: u32,
    pub total: u32,
    pub total_pages: u32,
}

#[derive(Deserialize)]
struct InstallableReleases {
    releases: Vec<Pack>,
    pagination: Pagination,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ResolveBody<'a> {
    file_ids: &'a [u64],
}

/// Answers what the launcher asks the main app about a pack, named by its slug, as the signed-in player.
pub trait PackSource: Sync {
    fn latest_pack(&self, slug: &str) -> impl Future<Output = Result<Pack, ApiError>> + Send;

    /// The release with this version. `None` when the player can no longer install it.
    fn pack_release(
        &self,
        slug: &str,
        version: &str,
    ) -> impl Future<Output = Result<Option<Pack>, ApiError>> + Send;

    /// Where to get the files of a pack manifest, by their CurseForge file IDs.
    fn resolve_pack_files(
        &self,
        file_ids: &[u64],
    ) -> impl Future<Output = Result<PackFiles, ApiError>> + Send;
}

fn pack_path(slug: &str, endpoint: &str) -> String {
    let mut path = PACKS_PATH.to_owned();
    for segment in [slug, endpoint] {
        if !matches!(segment, "." | "..") {
            path.push('/');
            path.extend(utf8_percent_encode(segment, PATH_SEGMENT));
        }
    }
    path
}

impl ApiClient {
    /// Every pack the app offers to the player, in the order its owner set.
    pub async fn packs(&self, access_token: &str) -> Result<Vec<PackOffer>, ApiError> {
        let offers: PackOffers = self.get_as(PACKS_PATH, access_token).await?;
        Ok(offers.packs)
    }

    /// `PackNotFound` when the app offers no pack by this slug, `PackUnavailable` when the pack has no release ready yet. The app marks its answer with an ETag and is asked with it from then on, so an unchanged answer costs it no body.
    pub async fn latest_pack(&self, access_token: &str, slug: &str) -> Result<Pack, ApiError> {
        self.get_as_validated(&pack_path(slug, "latest"), access_token)
            .await
    }

    /// One page of the installable releases. `page` counts from 0.
    pub async fn pack_releases(
        &self,
        access_token: &str,
        slug: &str,
        page: u32,
        limit: u32,
    ) -> Result<PackReleases, ApiError> {
        let path = format!("{}?page={page}&limit={limit}", pack_path(slug, "releases"));
        self.get_as(&path, access_token).await
    }

    /// The installable release with this version, looked up in the list of releases. The list is asked for with the version as a filter: an app that honours it answers the one release on the first page, one that does not is paged through until the version is found. `None` when the list does not hold it.
    pub async fn pack_release(
        &self,
        access_token: &str,
        slug: &str,
        version: &str,
    ) -> Result<Option<Pack>, ApiError> {
        let releases = pack_path(slug, "releases");
        let limit = RELEASES_MAX_LIMIT.to_string();
        let mut page = 0;
        loop {
            let page_number = page.to_string();
            let pairs = [
                ("version", version),
                ("page", page_number.as_str()),
                ("limit", limit.as_str()),
            ];
            let path = crate::content::with_query(&releases, &pairs);
            let listed: InstallableReleases = self.get_as(&path, access_token).await?;
            page += 1;
            let last = listed.releases.is_empty() || page >= listed.pagination.total_pages;
            let found = listed
                .releases
                .into_iter()
                .find(|pack| pack.version == version);
            if found.is_some() || last {
                return Ok(found);
            }
        }
    }

    pub async fn resolve_pack_files(
        &self,
        access_token: &str,
        file_ids: &[u64],
    ) -> Result<PackFiles, ApiError> {
        let mut resolved = PackFiles::default();
        for file_ids in file_ids.chunks(RESOLVE_MAX_FILES) {
            let body = ResolveBody { file_ids };
            let part: PackFiles = self
                .post_as(RESOLVE_PATH, access_token, &body, RESOLVE_TIMEOUT)
                .await?;
            resolved.files.extend(part.files);
            resolved
                .unresolved_file_ids
                .extend(part.unresolved_file_ids);
        }
        Ok(resolved)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        client::tests::{serve, serve_all, serve_each},
        error::ErrorCode,
    };

    fn if_none_match(request: &str) -> Option<&str> {
        request.lines().find_map(|line| {
            let (name, value) = line.split_once(':')?;
            name.eq_ignore_ascii_case("if-none-match")
                .then(|| value.trim())
        })
    }

    const LATEST: &str = r#"{"success":true,"data":{"version":"1.3.3","releasedAt":"2026-09-29T15:57:50.123Z","minecraftVersion":"1.21.1","modLoader":{"id":"neoforge-21.1.249","name":"neoforge","version":"21.1.249"},"project":{"source":"curseforge","id":"1234567","slug":"createrington","kind":"modpack","name":"Createrington","summary":"Rails and sails","author":"matejhozlar","iconUrl":"https://media.forgecdn.net/avatars/1/2/3.png","url":"https://www.curseforge.com/minecraft/modpacks/createrington"},"javaMajorVersion":21,"zip":{"fileId":9010443,"fileName":"cr-rails-n-sails-1.3.3.zip","url":"https://edge.forgecdn.net/files/9010/443/cr-rails-n-sails-1.3.3.zip","size":4521337,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d","servedBy":"curseforge"}}}"#;
    const FILES: &str = r#"{"success":true,"data":{"files":[
        {"projectId":328085,"fileId":6641610,"fileName":"create-1.21.1-6.0.6.jar","size":17654321,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d","folder":"mods","source":"curseforge","url":"https://edge.forgecdn.net/files/6641/610/create-1.21.1-6.0.6.jar","pageUrl":"https://www.curseforge.com/minecraft/mc-mods/create/files/6641610","project":{"source":"curseforge","id":"328085","slug":"create","kind":"mod","name":"Create","summary":"Building Tools and Aesthetic Technology","author":"simibubi","iconUrl":"https://media.forgecdn.net/avatars/thumbnails/201/311/64/64/636960535399509114.png","url":"https://www.curseforge.com/minecraft/mc-mods/create"},"file":{"source":"curseforge","projectId":"328085","id":"6641610","fileName":"create-1.21.1-6.0.6.jar","size":17654321,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d","pageUrl":"https://www.curseforge.com/minecraft/mc-mods/create/files/6641610","download":{"servedBy":"curseforge","url":"https://edge.forgecdn.net/files/6641/610/create-1.21.1-6.0.6.jar"}}},
        {"projectId":1641004,"fileId":8584761,"fileName":"create-collision-fix-1.0.1.jar","size":4443,"sha1":"e96df283231368b7d7e5ab17d742bfba1647042e","folder":"resourcepacks","source":"manual","url":null,"pageUrl":"https://www.curseforge.com/minecraft/mc-mods/create-collision-fix/files/8584761"},
        {"projectId":1,"fileId":2,"fileName":"shader.zip","size":1,"sha1":"e96df283231368b7d7e5ab17d742bfba1647042e","folder":"shaderpacks","source":"a-new-source","url":"https://example.com/shader.zip"}
    ],"unresolvedFileIds":[77]}}"#;

    #[tokio::test]
    async fn latest_pack_is_asked_for_as_the_player_and_read() {
        let (api, request) = serve(200, LATEST).await;

        let pack = api.latest_pack("app-token", "createrington").await.unwrap();

        assert_eq!(pack.version, "1.3.3");
        let project = pack.project.unwrap();
        assert_eq!(project.name, "Createrington");
        assert_eq!(project.kind, ContentKind::named("modpack"));
        assert_eq!(
            project.icon_url.as_deref(),
            Some("https://media.forgecdn.net/avatars/1/2/3.png")
        );
        assert_eq!(pack.minecraft_version, "1.21.1");
        assert_eq!(pack.mod_loader.id, "neoforge-21.1.249");
        assert_eq!(pack.java_major_version, 21);
        assert_eq!(pack.zip.file_id, 9010443);
        assert_eq!(pack.zip.size, 4521337);
        assert_eq!(pack.zip.served_by, Some(PackFileSource::Curseforge));
        let request = request.await.unwrap();
        assert!(request.starts_with("GET /api/launcher/packs/createrington/latest "));
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: bearer app-token"));
    }

    #[tokio::test]
    async fn packs_on_offer_are_asked_for_as_the_player_and_read() {
        let latest = LATEST
            .strip_prefix(r#"{"success":true,"data":"#)
            .and_then(|rest| rest.strip_suffix('}'))
            .unwrap();
        let body = format!(
            r#"{{"success":true,"data":{{"packs":[
                {{"slug":"createrington","source":"curseforge","name":"Createrington","summary":"Rails and sails","iconUrl":"https://media.example/cr.png","server":{{"id":1,"name":"Createrington","identifier":"cr"}},"latest":{latest}}},
                {{"slug":"test-server","source":"sandbox","name":"Test server","summary":null,"iconUrl":"","server":null,"latest":null}},
                {{"slug":"elsewhere","source":"a-new-source","name":"Elsewhere","summary":null,"iconUrl":null,"server":null,"latest":{{"version":7}}}}
            ]}}}}"#
        );
        let (api, request) = serve(200, body.leak()).await;

        let packs = api.packs("app-token").await.unwrap();

        let slugs: Vec<&str> = packs.iter().map(|pack| pack.slug.as_str()).collect();
        assert_eq!(slugs, ["createrington", "test-server", "elsewhere"]);
        let main = &packs[0];
        assert_eq!(main.source, PackOrigin::Curseforge);
        assert_eq!(main.server.as_ref().unwrap().identifier, "cr");
        assert_eq!(main.latest.as_ref().unwrap().version, "1.3.3");
        assert_eq!(packs[1].source, PackOrigin::Sandbox);
        assert_eq!(packs[1].latest, None);
        assert_eq!(packs[1].icon_url, None, "an empty address is no picture");
        assert_eq!(packs[2].source, PackOrigin::Other("a-new-source".into()));
        assert_eq!(packs[2].latest, None);
        let request = request.await.unwrap();
        assert!(request.starts_with("GET /api/launcher/packs "), "{request}");
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: bearer app-token"));
    }

    #[tokio::test]
    async fn slug_is_asked_for_as_one_part_of_the_path() {
        let (api, request) = serve(200, LATEST).await;

        api.latest_pack("app-token", "test server/../x?y")
            .await
            .unwrap();

        let request = request.await.unwrap();
        assert!(
            request.starts_with("GET /api/launcher/packs/test%20server%2F..%2Fx%3Fy/latest "),
            "{request}"
        );
    }

    #[tokio::test]
    async fn pack_is_read_without_a_project_and_with_one_this_launcher_cannot_read() {
        let project = r#""project":{"source":"curseforge","id":"1234567","slug":"createrington","kind":"modpack","name":"Createrington","summary":"Rails and sails","author":"matejhozlar","iconUrl":"https://media.forgecdn.net/avatars/1/2/3.png","url":"https://www.curseforge.com/minecraft/modpacks/createrington"},"#;
        assert!(LATEST.contains(project));
        let answers = [
            LATEST.replace(project, ""),
            LATEST.replace(project, r#""project":null,"#),
            LATEST.replace(project, r#""project":"createrington","#),
            LATEST.replace(
                project,
                r#""project":{"source":"curseforge","id":1234567,"slug":null,"name":"Createrington"},"#,
            ),
        ];

        for answer in answers {
            let answer: &'static str = answer.leak();
            let (api, _request) = serve(200, answer).await;

            let pack = api.latest_pack("app-token", "createrington").await.unwrap();

            assert_eq!(pack.project, None, "{answer}");
            assert_eq!(pack.version, "1.3.3");
            assert_eq!(pack.zip.file_id, 9010443);
        }
    }

    #[tokio::test]
    async fn latest_pack_is_asked_with_the_last_etag_and_an_unchanged_answer_is_read_again() {
        let newer: &'static str = LATEST
            .replace(r#""version":"1.3.3""#, r#""version":"1.3.4""#)
            .leak();
        let (api, requests) = serve_each(vec![
            (200, "ETag: \"first\"\r\n", LATEST),
            (304, "ETag: \"first\"\r\n", ""),
            (200, "ETag: \"second\"\r\n", newer),
            (304, "ETag: \"second\"\r\n", ""),
            (200, "", LATEST),
            (200, "", LATEST),
        ])
        .await;

        let mut versions = Vec::new();
        for _ in 0..6 {
            let pack = api.latest_pack("app-token", "createrington").await.unwrap();
            versions.push(pack.version);
        }

        assert_eq!(
            versions,
            ["1.3.3", "1.3.3", "1.3.4", "1.3.4", "1.3.3", "1.3.3"]
        );
        let requests = requests.await.unwrap();
        let tags: Vec<_> = requests
            .iter()
            .map(|request| if_none_match(request))
            .collect();
        assert_eq!(
            tags,
            [
                None,
                Some("\"first\""),
                Some("\"first\""),
                Some("\"second\""),
                Some("\"second\""),
                None
            ]
        );
    }

    #[tokio::test]
    async fn the_etag_of_one_pack_is_not_sent_for_another() {
        let (api, requests) = serve_each(vec![
            (200, "ETag: \"first\"\r\n", LATEST),
            (200, "ETag: \"other\"\r\n", LATEST),
            (304, "", ""),
        ])
        .await;

        api.latest_pack("app-token", "createrington").await.unwrap();
        api.latest_pack("app-token", "other").await.unwrap();
        api.latest_pack("app-token", "other").await.unwrap();

        let requests = requests.await.unwrap();
        let tags: Vec<_> = requests
            .iter()
            .map(|request| if_none_match(request))
            .collect();
        assert_eq!(tags, [None, None, Some("\"other\"")]);
    }

    #[tokio::test]
    async fn page_of_releases_is_asked_for_and_read_with_its_changelogs() {
        let body = r#"{"success":true,"data":{"releases":[
            {"version":"1.3.4","releasedAt":"2026-10-01T09:12:00.000Z","minecraftVersion":"1.21.1","modLoader":{"id":"neoforge-21.1.249","name":"neoforge","version":"21.1.249"},"javaMajorVersion":21,"zip":{"fileId":9010999,"fileName":"cr-rails-n-sails-1.3.4.zip","url":"https://edge.forgecdn.net/files/9010/999/cr-rails-n-sails-1.3.4.zip","size":4521999,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d"},
             "changelog":{"previousVersion":"1.3.3","notes":"**Sable** is back.","added":[
                {"projectId":1,"name":"Sable","url":"https://www.curseforge.com/minecraft/mc-mods/sable","iconUrl":"https://media.forgecdn.net/avatars/thumbnails/1/2/64/64/sable.png","label":"sable-1.21.1-0.4.2","previousLabel":null,"disabled":false}
             ],"updated":[
                {"projectId":328085,"name":"Create","url":null,"iconUrl":null,"label":"create-1.21.1-6.0.6","previousLabel":"create-1.21.1-6.0.4","disabled":false},
                {"projectId":455508,"name":"Iris Shaders","url":null,"iconUrl":null,"label":"Disabled","previousLabel":"Enabled","disabled":true}
             ],"removed":[]}},
            {"version":"1.0.0","releasedAt":null,"minecraftVersion":"1.21.1","modLoader":{"id":"neoforge-21.1.200","name":"neoforge","version":"21.1.200"},"javaMajorVersion":21,"zip":{"fileId":1,"fileName":"a.zip","url":"https://edge.forgecdn.net/a.zip","size":1,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d"},
             "changelog":{"previousVersion":null,"notes":null,"added":[],"updated":[],"removed":[]}}
        ],"pagination":{"page":2,"limit":2,"total":6,"totalPages":3}}}"#;
        let (api, request) = serve(200, body).await;

        let page = api
            .pack_releases("app-token", "createrington", 2, 2)
            .await
            .unwrap();

        assert_eq!(
            page.pagination,
            Pagination {
                page: 2,
                limit: 2,
                total: 6,
                total_pages: 3
            }
        );
        let newest = &page.releases[0];
        assert_eq!(newest.version, "1.3.4");
        assert_eq!(
            newest.released_at.as_deref(),
            Some("2026-10-01T09:12:00.000Z")
        );
        assert_eq!(newest.mod_loader.name, "neoforge");
        assert_eq!(newest.mod_loader.version, "21.1.249");
        assert_eq!(newest.changelog.previous_version.as_deref(), Some("1.3.3"));
        assert_eq!(
            newest.changelog.notes.as_deref(),
            Some("**Sable** is back.")
        );
        let sable = &newest.changelog.added[0];
        assert_eq!(sable.name, "Sable");
        assert!(sable.url.as_deref().unwrap().ends_with("/sable"));
        assert!(sable.icon_url.as_deref().unwrap().ends_with("sable.png"));
        assert_eq!(sable.previous_label, None);
        let create = &newest.changelog.updated[0];
        assert_eq!(create.label, "create-1.21.1-6.0.6");
        assert_eq!(
            create.previous_label.as_deref(),
            Some("create-1.21.1-6.0.4")
        );
        assert!(newest.changelog.updated[1].disabled);
        assert!(newest.changelog.removed.is_empty());

        let first = &page.releases[1];
        assert_eq!(first.released_at, None);
        assert_eq!(first.changelog.previous_version, None);
        assert_eq!(first.changelog.notes, None);

        let request = request.await.unwrap();
        assert!(
            request.starts_with("GET /api/launcher/packs/createrington/releases?page=2&limit=2 ")
        );
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: bearer app-token"));
    }

    const TWO_RELEASES: &str = r#"{"success":true,"data":{"releases":[
        {"version":"1.3.4","releasedAt":null,"minecraftVersion":"1.21.1","modLoader":{"id":"neoforge-21.1.249","name":"neoforge","version":"21.1.249"},"javaMajorVersion":21,"zip":{"fileId":9010999,"fileName":"b.zip","url":"https://edge.forgecdn.net/b.zip","size":2,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d"},"changelog":{"previousVersion":"1.3.3","notes":null,"added":[],"updated":[],"removed":[]}},
        {"version":"1.3.3","releasedAt":null,"minecraftVersion":"1.21.1","modLoader":{"id":"neoforge-21.1.200","name":"neoforge","version":"21.1.200"},"javaMajorVersion":21,"zip":{"fileId":9010443,"fileName":"a.zip","url":"https://edge.forgecdn.net/a.zip","size":1,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d"},"changelog":{"previousVersion":null,"notes":null,"added":[],"updated":[],"removed":[]}}
    ],"pagination":{"page":0,"limit":25,"total":2,"totalPages":1}}}"#;

    #[tokio::test]
    async fn named_release_is_found_in_the_list_with_its_zip() {
        let (api, request) = serve(200, TWO_RELEASES).await;

        let pack = api
            .pack_release("app-token", "createrington", "1.3.3")
            .await
            .unwrap();

        let pack = pack.expect("the release is listed");
        assert_eq!(pack.version, "1.3.3");
        assert_eq!(pack.mod_loader.id, "neoforge-21.1.200");
        assert_eq!(pack.zip.file_id, 9010443);
        assert_eq!(pack.zip.url, "https://edge.forgecdn.net/a.zip");
        assert_eq!(pack.zip.served_by, None);
        let request = request.await.unwrap();
        assert!(
            request.starts_with(
                "GET /api/launcher/packs/createrington/releases?version=1.3.3&page=0&limit=25 "
            ),
            "{request}"
        );
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: bearer app-token"));
    }

    #[tokio::test]
    async fn release_the_list_does_not_hold_is_not_found() {
        let (api, _request) = serve(200, TWO_RELEASES).await;

        let pack = api
            .pack_release("app-token", "createrington", "1.3.2")
            .await
            .unwrap();

        assert_eq!(pack, None);
    }

    const FIRST_OF_TWO_PAGES: &str = r#"{"success":true,"data":{"releases":[
        {"version":"1.3.4","releasedAt":null,"minecraftVersion":"1.21.1","modLoader":{"id":"neoforge-21.1.249","name":"neoforge","version":"21.1.249"},"javaMajorVersion":21,"zip":{"fileId":9010999,"fileName":"b.zip","url":"https://edge.forgecdn.net/b.zip","size":2,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d"},"changelog":{"previousVersion":"1.3.3","notes":null,"added":[],"updated":[],"removed":[]}}
    ],"pagination":{"page":0,"limit":25,"total":2,"totalPages":2}}}"#;
    const SECOND_OF_TWO_PAGES: &str = r#"{"success":true,"data":{"releases":[
        {"version":"1.3.3","releasedAt":null,"minecraftVersion":"1.21.1","modLoader":{"id":"neoforge-21.1.200","name":"neoforge","version":"21.1.200"},"javaMajorVersion":21,"zip":{"fileId":9010443,"fileName":"a.zip","url":"https://edge.forgecdn.net/a.zip","size":1,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d"},"changelog":{"previousVersion":null,"notes":null,"added":[],"updated":[],"removed":[]}}
    ],"pagination":{"page":1,"limit":25,"total":2,"totalPages":2}}}"#;

    fn asked_for_both_pages(requests: &[String], version: &str) -> bool {
        let releases = "GET /api/launcher/packs/createrington/releases";
        requests.len() == 2
            && requests[0].starts_with(&format!("{releases}?version={version}&page=0&limit=25 "))
            && requests[1].starts_with(&format!("{releases}?version={version}&page=1&limit=25 "))
    }

    #[tokio::test]
    async fn named_release_on_a_later_page_is_found_there() {
        let (api, requests) = serve_all(vec![FIRST_OF_TWO_PAGES, SECOND_OF_TWO_PAGES]).await;

        let pack = api
            .pack_release("app-token", "createrington", "1.3.3")
            .await
            .unwrap();

        assert_eq!(pack.map(|pack| pack.zip.file_id), Some(9010443));
        assert!(asked_for_both_pages(&requests.await.unwrap(), "1.3.3"));
    }

    #[tokio::test]
    async fn lookup_of_a_release_on_no_page_ends_with_the_last_page() {
        let (api, requests) = serve_all(vec![FIRST_OF_TWO_PAGES, SECOND_OF_TWO_PAGES]).await;

        let pack = api
            .pack_release("app-token", "createrington", "1.3.2")
            .await
            .unwrap();

        assert_eq!(pack, None);
        assert!(asked_for_both_pages(&requests.await.unwrap(), "1.3.2"));
    }

    #[tokio::test]
    async fn list_without_changelogs_is_not_read_as_a_page() {
        let body = r#"{"success":true,"data":{"releases":[{"version":"1.3.3","releasedAt":null,"minecraftVersion":"1.21.1","modLoader":{"id":"neoforge-21.1.249","name":"neoforge","version":"21.1.249"}}]}}"#;
        let (api, _request) = serve(200, body).await;

        let result = api.pack_releases("app-token", "createrington", 0, 10).await;

        assert!(matches!(result, Err(ApiError::Response(_))));
    }

    #[tokio::test]
    async fn files_are_resolved_by_their_ids() {
        let (api, request) = serve(200, FILES).await;

        let resolved = api
            .resolve_pack_files("app-token", &[6641610, 8584761, 2, 77])
            .await
            .unwrap();

        assert_eq!(resolved.files.len(), 3);
        assert_eq!(resolved.unresolved_file_ids, [77]);
        let create = &resolved.files[0];
        assert_eq!(create.file_id, 6641610);
        assert_eq!(create.folder, PackFolder::Mods);
        assert_eq!(create.folder.name(), "mods");
        assert!(create.url.as_deref().unwrap().ends_with("6.0.6.jar"));
        assert_eq!(create.source, Some(PackFileSource::Curseforge));
        let project = create.project.as_ref().unwrap();
        assert_eq!(project.source, ProjectSource::Curseforge);
        assert_eq!(project.id, "328085");
        assert_eq!(project.slug, "create");
        assert_eq!(project.kind, ContentKind::Mod);
        assert_eq!(project.name, "Create");
        assert_eq!(project.author.as_deref(), Some("simibubi"));
        assert!(project.icon_url.as_deref().unwrap().ends_with(".png"));
        assert!(project.url.ends_with("/create"));
        let manual = &resolved.files[1];
        assert_eq!(manual.project, None);
        assert_eq!(manual.url, None);
        assert_eq!(manual.folder, PackFolder::Resourcepacks);
        assert_eq!(manual.source, Some(PackFileSource::Manual));
        assert!(manual.page_url.as_deref().unwrap().ends_with("/8584761"));
        assert_eq!(resolved.files[2].folder, PackFolder::Shaderpacks);
        assert_eq!(resolved.files[2].page_url, None);
        assert_eq!(
            resolved.files[2].source,
            Some(PackFileSource::Other("a-new-source".into()))
        );

        let request = request.await.unwrap();
        assert!(request.starts_with("POST /api/launcher/packs/files/resolve "));
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: bearer app-token"));
        assert!(request.ends_with(r#"{"fileIds":[6641610,8584761,2,77]}"#));
    }

    #[test]
    fn project_sources_are_written_back_as_the_app_named_them() {
        for (source, json) in [
            (ProjectSource::Curseforge, "\"curseforge\""),
            (ProjectSource::Modrinth, "\"modrinth\""),
            (ProjectSource::Other("gitea".into()), "\"gitea\""),
        ] {
            assert_eq!(serde_json::to_string(&source).unwrap(), json);
            assert_eq!(serde_json::from_str::<ProjectSource>(json).unwrap(), source);
            assert_eq!(format!("\"{}\"", source.name()), json);
        }
    }

    #[test]
    fn every_source_is_written_back_as_the_app_named_it() {
        let sources = [
            (PackFileSource::Curseforge, "\"curseforge\""),
            (PackFileSource::Modrinth, "\"modrinth\""),
            (PackFileSource::CurseforgeCdn, "\"curseforge-cdn\""),
            (PackFileSource::Storage, "\"storage\""),
            (PackFileSource::Manual, "\"manual\""),
            (PackFileSource::Other("mirror".into()), "\"mirror\""),
        ];
        for (source, json) in sources {
            assert_eq!(serde_json::to_string(&source).unwrap(), json);
            assert_eq!(
                serde_json::from_str::<PackFileSource>(json).unwrap(),
                source
            );
        }
    }

    #[tokio::test]
    async fn file_with_a_project_this_launcher_does_not_read_is_still_placed() {
        let body = r#"{"success":true,"data":{"files":[
            {"projectId":1,"fileId":2,"fileName":"x.jar","size":1,"sha1":"e96df283231368b7d7e5ab17d742bfba1647042e","folder":"mods","source":"curseforge","url":"https://example.com/x.jar","project":{"source":"curseforge","id":1,"name":"X"}},
            {"projectId":3,"fileId":4,"fileName":"y.jar","size":1,"sha1":"e96df283231368b7d7e5ab17d742bfba1647042e","folder":"mods","source":"curseforge","url":"https://example.com/y.jar","project":null}
        ]}}"#;
        let (api, _request) = serve(200, body).await;

        let resolved = api.resolve_pack_files("app-token", &[2, 4]).await.unwrap();

        assert_eq!(resolved.files.len(), 2);
        assert_eq!(resolved.files[0].project, None);
        assert_eq!(resolved.files[0].file_id, 2);
        assert_eq!(resolved.files[1].project, None);
    }

    #[tokio::test]
    async fn file_without_a_source_is_still_placed() {
        let body = r#"{"success":true,"data":{"files":[{"projectId":1,"fileId":2,"fileName":"x.jar","size":1,"sha1":"e96df283231368b7d7e5ab17d742bfba1647042e","folder":"mods","url":"https://example.com/x.jar"}]}}"#;
        let (api, _request) = serve(200, body).await;

        let resolved = api.resolve_pack_files("app-token", &[2]).await.unwrap();

        assert_eq!(resolved.files.len(), 1);
        assert_eq!(resolved.files[0].source, None);
        assert_eq!(resolved.files[0].folder, PackFolder::Mods);
    }

    #[tokio::test]
    async fn folder_this_launcher_does_not_know_is_not_guessed() {
        let body = r#"{"success":true,"data":{"files":[{"projectId":1,"fileId":2,"fileName":"x.zip","size":1,"sha1":"e96df283231368b7d7e5ab17d742bfba1647042e","folder":"datapacks","url":null}]}}"#;
        let (api, _request) = serve(200, body).await;

        let result = api.resolve_pack_files("app-token", &[2]).await;

        assert!(matches!(result, Err(ApiError::Response(_))));
    }

    #[tokio::test]
    async fn missing_pack_keeps_the_code_of_the_app() {
        let body = r#"{"success":false,"message":"No pack release is ready","error":{"message":"No pack release is ready","statusCode":404,"code":"PACK_UNAVAILABLE"}}"#;
        let (api, _request) = serve(404, body).await;

        let error = api
            .latest_pack("app-token", "createrington")
            .await
            .unwrap_err();

        assert_eq!(error.code(), Some(ErrorCode::PackUnavailable));
    }

    #[tokio::test]
    async fn pack_the_app_no_longer_offers_keeps_the_code_of_the_app() {
        let body = r#"{"success":false,"message":"The launcher offers no pack by this name","error":{"message":"The launcher offers no pack by this name","statusCode":404,"code":"PACK_NOT_FOUND"}}"#;
        let (api, _request) = serve(404, body).await;

        let error = api.latest_pack("app-token", "gone").await.unwrap_err();

        assert_eq!(error.code(), Some(ErrorCode::PackNotFound));
    }
}
