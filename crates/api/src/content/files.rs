use serde::{Deserialize, Serialize};

use super::{
    borrowed, target_pairs, with_query, ContentLoader, ContentPage, ContentTarget, ReleaseType,
    CONTENT_FILES_MAX, CONTENT_FINGERPRINTS_MAX, CONTENT_TIMEOUT, FILES_PATH, FINGERPRINTS_PATH,
    PROJECTS_PATH,
};
use crate::{
    client::ApiClient,
    error::ApiError,
    pack::{PackFileSource, Pagination, Project, ProjectSource},
};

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

#[derive(Deserialize)]
struct FileAnswer {
    file: ContentFile,
}

#[derive(Deserialize)]
struct ChangelogAnswer {
    #[serde(default)]
    changelog: Option<String>,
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

impl ApiClient {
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
}
