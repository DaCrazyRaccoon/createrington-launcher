use std::{future::Future, time::Duration};

use serde::{Deserialize, Serialize};

use crate::{client::ApiClient, error::ApiError};

const LATEST_PATH: &str = "/api/launcher/pack/latest";
const RESOLVE_PATH: &str = "/api/launcher/pack/files/resolve";
const RESOLVE_MAX_FILES: usize = 1000;
const RESOLVE_TIMEOUT: Duration = Duration::from_secs(90);

/// The newest release of the modpack that is ready for the launcher.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Pack {
    pub version: String,
    pub minecraft_version: String,
    pub mod_loader: PackLoader,
    /// The Java the app recommends for the pack. A cross-check, Minecraft's own metadata decides.
    pub java_major_version: u32,
    pub zip: PackZip,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct PackLoader {
    /// The loader as the pack's manifest names it, like `neoforge-21.1.249`.
    pub id: String,
}

/// The pack zip as CurseForge publishes it.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackZip {
    pub file_id: u64,
    pub file_name: String,
    pub url: String,
    pub size: u64,
    pub sha1: String,
}

/// The folder of the game a pack file belongs in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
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
    /// `None` for a file no source serves: the player has to download it in the browser.
    pub url: Option<String>,
    /// The file's page on CurseForge.
    #[serde(default)]
    pub page_url: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PackFiles {
    pub files: Vec<PackFile>,
    /// File IDs the app could not place: not on CurseForge, without a hash, or neither a mod, a resource pack nor a shader.
    #[serde(default)]
    pub unresolved_file_ids: Vec<u64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ResolveBody<'a> {
    file_ids: &'a [u64],
}

/// Answers what the launcher asks the main app about the pack, as the signed-in player.
pub trait PackSource: Sync {
    fn latest_pack(&self) -> impl Future<Output = Result<Pack, ApiError>> + Send;

    /// Where to get the files of a pack manifest, by their CurseForge file IDs.
    fn resolve_pack_files(
        &self,
        file_ids: &[u64],
    ) -> impl Future<Output = Result<PackFiles, ApiError>> + Send;
}

impl ApiClient {
    pub async fn latest_pack(&self, access_token: &str) -> Result<Pack, ApiError> {
        self.get_as(LATEST_PATH, access_token).await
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
    use crate::{client::tests::serve, error::ErrorCode};

    const LATEST: &str = r#"{"success":true,"data":{"version":"1.3.3","releasedAt":"2026-09-29T15:57:50.123Z","minecraftVersion":"1.21.1","modLoader":{"id":"neoforge-21.1.249","name":"neoforge","version":"21.1.249"},"javaMajorVersion":21,"zip":{"fileId":9010443,"fileName":"cr-rails-n-sails-1.3.3.zip","url":"https://edge.forgecdn.net/files/9010/443/cr-rails-n-sails-1.3.3.zip","size":4521337,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d"}}}"#;
    const FILES: &str = r#"{"success":true,"data":{"files":[
        {"projectId":328085,"fileId":6641610,"fileName":"create-1.21.1-6.0.6.jar","size":17654321,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d","folder":"mods","source":"curseforge","url":"https://edge.forgecdn.net/files/6641/610/create-1.21.1-6.0.6.jar","pageUrl":"https://www.curseforge.com/minecraft/mc-mods/create/files/6641610"},
        {"projectId":1641004,"fileId":8584761,"fileName":"create-collision-fix-1.0.1.jar","size":4443,"sha1":"e96df283231368b7d7e5ab17d742bfba1647042e","folder":"resourcepacks","source":"manual","url":null,"pageUrl":"https://www.curseforge.com/minecraft/mc-mods/create-collision-fix/files/8584761"},
        {"projectId":1,"fileId":2,"fileName":"shader.zip","size":1,"sha1":"e96df283231368b7d7e5ab17d742bfba1647042e","folder":"shaderpacks","source":"a-new-source","url":"https://example.com/shader.zip"}
    ],"unresolvedFileIds":[77]}}"#;

    #[tokio::test]
    async fn latest_pack_is_asked_for_as_the_player_and_read() {
        let (api, request) = serve(200, LATEST).await;

        let pack = api.latest_pack("app-token").await.unwrap();

        assert_eq!(pack.version, "1.3.3");
        assert_eq!(pack.minecraft_version, "1.21.1");
        assert_eq!(pack.mod_loader.id, "neoforge-21.1.249");
        assert_eq!(pack.java_major_version, 21);
        assert_eq!(pack.zip.file_id, 9010443);
        assert_eq!(pack.zip.size, 4521337);
        let request = request.await.unwrap();
        assert!(request.starts_with("GET /api/launcher/pack/latest "));
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: bearer app-token"));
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
        let manual = &resolved.files[1];
        assert_eq!(manual.url, None);
        assert_eq!(manual.folder, PackFolder::Resourcepacks);
        assert!(manual.page_url.as_deref().unwrap().ends_with("/8584761"));
        assert_eq!(resolved.files[2].folder, PackFolder::Shaderpacks);
        assert_eq!(resolved.files[2].page_url, None);

        let request = request.await.unwrap();
        assert!(request.starts_with("POST /api/launcher/pack/files/resolve "));
        assert!(request
            .to_ascii_lowercase()
            .contains("authorization: bearer app-token"));
        assert!(request.ends_with(r#"{"fileIds":[6641610,8584761,2,77]}"#));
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

        let error = api.latest_pack("app-token").await.unwrap_err();

        assert_eq!(error.code(), Some(ErrorCode::PackUnavailable));
    }
}
