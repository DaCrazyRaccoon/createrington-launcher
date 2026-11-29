use std::future::Future;

use launcher_api::{
    ContentCategory, ContentFile, ContentFiles, ContentKind, ContentLoader, ContentPage,
    ContentQuery, ContentSearch, ContentTarget, Project, ProjectSource, ReleaseLevel,
};
use serde::{Deserialize, Serialize};

use crate::error::ContentError;

/// A file an instance holds, for asking its site whether the project has a newer one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstalledContent {
    pub project_id: String,
    /// CurseForge's file ID, or Modrinth's version ID.
    pub file_id: String,
    pub sha1: String,
    pub kind: ContentKind,
}

/// The newest file of a project that fits a target, when it is not the installed one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
#[serde(rename_all = "camelCase")]
pub struct NewestFile {
    pub project_id: String,
    /// The installed file this answers for, as `InstalledContent` named it.
    pub installed_id: String,
    pub file_id: String,
    pub file_name: String,
    /// The version as the author named it, when the site says it apart from the file name.
    pub version: Option<String>,
}

/// A file by its hashes, for asking a site which project and file it is. Nothing of the file itself travels.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HashedFile {
    /// As 40 hex characters, the hash Modrinth looks files up by.
    pub sha1: String,
    /// CurseForge's fingerprint of the file.
    pub fingerprint: u32,
}

/// What a site says a hashed file is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct IdentifiedFile {
    /// The `HashedFile` this answers for, by its SHA-1.
    pub sha1: String,
    pub project: Project,
    pub file: ContentFile,
    /// The version as the author named it, when the site says it apart from the file name.
    pub version: Option<String>,
}

/// A modpack as Modrinth publishes it, found by the hash of its pack file: the version the file is, and what the project shows of itself.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModrinthPack {
    pub project_id: String,
    pub version_id: String,
    pub name: String,
    pub summary: Option<String>,
    pub icon_url: Option<String>,
    /// The project's page.
    pub url: String,
}

/// What a modpack has to run on for this launcher to install it: one of these loaders, on one of these Minecraft versions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackFit {
    pub loaders: Vec<ContentLoader>,
    pub minecraft_versions: Vec<String>,
}

impl PackFit {
    /// Whether this launcher installs the pack version `file` is: it names a loader and a Minecraft version of the fit.
    pub fn fits(&self, file: &ContentFile) -> bool {
        file.loaders
            .iter()
            .any(|loader| self.loaders.contains(loader))
            && file
                .game_versions
                .iter()
                .any(|version| self.minecraft_versions.contains(version))
    }

    /// A modpack search for a site that narrows by one loader and one Minecraft version, as CurseForge does: the picked loader and version of the filters go into the target. `None` when a pick is outside the fit, so nothing the site would answer is installable. Without a pick the site is not narrowed, since it cannot be asked for several loaders at once: a pack on another loader is refused by its versions instead.
    pub(crate) fn narrowed(&self, query: &ContentQuery) -> Option<ContentQuery> {
        let loader = query.filters.loader.clone();
        if loader
            .as_ref()
            .is_some_and(|picked| !self.loaders.contains(picked))
        {
            return None;
        }
        let minecraft_version = query.filters.minecraft_version.clone();
        if minecraft_version
            .as_ref()
            .is_some_and(|picked| !self.minecraft_versions.contains(picked))
        {
            return None;
        }
        Some(ContentQuery {
            kind: ContentKind::Modpack,
            target: ContentTarget {
                minecraft_version,
                loader,
            },
            ..query.clone()
        })
    }
}

/// Where a project links to beside its own page.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ProjectLinks {
    pub source: Option<String>,
    pub issues: Option<String>,
    pub wiki: Option<String>,
    pub discord: Option<String>,
}

/// Everything a site tells about one project, for its detail. What the site does not answer is `None` or empty.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ProjectDetails {
    #[serde(flatten)]
    pub project: Project,
    /// The long description as the site holds it: Markdown from Modrinth, HTML from CurseForge.
    pub description: Option<String>,
    pub downloads: Option<u64>,
    pub followers: Option<u64>,
    pub categories: Vec<String>,
    pub license: Option<String>,
    pub links: ProjectLinks,
    /// As ISO 8601 times.
    pub created_at: Option<String>,
    pub updated_at: Option<String>,
    /// Addresses of the project's pictures.
    pub gallery: Vec<String>,
}

impl ProjectDetails {
    /// The details of a project whose site told nothing beyond the project itself.
    pub fn only(project: Project) -> Self {
        Self {
            project,
            description: None,
            downloads: None,
            followers: None,
            categories: Vec::new(),
            license: None,
            links: ProjectLinks::default(),
            created_at: None,
            updated_at: None,
            gallery: Vec::new(),
        }
    }
}

/// A site that lists mods, resource packs, shaders and modpacks: Modrinth asked directly, or CurseForge asked through the main app. Every answer has the same shape whichever site gave it.
pub trait ContentSource: Sync {
    fn site(&self) -> ProjectSource;

    fn search(
        &self,
        query: &ContentQuery,
    ) -> impl Future<Output = Result<ContentSearch, ContentError>> + Send;

    /// The modpacks this launcher can install that match the query, narrowed by the query's `filters.loader` and `filters.minecraft_version` within `fit`. A pick outside the fit answers nothing.
    fn search_packs(
        &self,
        query: &ContentQuery,
        fit: &PackFit,
    ) -> impl Future<Output = Result<ContentSearch, ContentError>> + Send;

    /// How many projects `search` finds for the query, whatever its page: asked as one page of a single result.
    fn count(
        &self,
        query: &ContentQuery,
    ) -> impl Future<Output = Result<u32, ContentError>> + Send {
        async move { Ok(self.search(&counting(query)).await?.pagination.total) }
    }

    /// How many modpacks `search_packs` finds for the query, whatever its page: asked as one page of a single result.
    fn count_packs(
        &self,
        query: &ContentQuery,
        fit: &PackFit,
    ) -> impl Future<Output = Result<u32, ContentError>> + Send {
        async move {
            Ok(self
                .search_packs(&counting(query), fit)
                .await?
                .pagination
                .total)
        }
    }

    /// The categories a search of this kind can narrow to, as the site lists them. Empty for a kind the site does not have.
    fn categories(
        &self,
        kind: &ContentKind,
    ) -> impl Future<Output = Result<Vec<ContentCategory>, ContentError>> + Send;

    /// The projects with these IDs, in the order asked. One the site does not know, or of a kind this launcher does not know, is left out.
    fn projects(
        &self,
        ids: &[&str],
    ) -> impl Future<Output = Result<Vec<Project>, ContentError>> + Send;

    /// Everything the site tells about one project. `NotFound` when the site does not know it.
    fn project_details(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<ProjectDetails, ContentError>> + Send;

    /// One page of a project's files that fit the target, newest first. `NotFound` when the site does not know the project.
    fn files(
        &self,
        project_id: &str,
        target: &ContentTarget,
        page: ContentPage,
    ) -> impl Future<Output = Result<ContentFiles, ContentError>> + Send;

    /// One file with its address, hash and dependencies. `NotFound` when the site does not know it. A file alone does not say what its project is, so a site cannot refuse a modpack's file here: take IDs from `files` or from the instance's records.
    fn file(&self, id: &str) -> impl Future<Output = Result<ContentFile, ContentError>> + Send;

    /// The file with this ID that carries this SHA-1, for a file that was offered by its hash. `None` when the ID names no file with it. An ID is one file on most sites, so this is `file` held to the hash; a site whose ID names several files answers the one that carries it.
    fn file_carrying(
        &self,
        id: &str,
        sha1: &str,
    ) -> impl Future<Output = Result<Option<ContentFile>, ContentError>> + Send {
        async move {
            let file = self.file(id).await?;
            Ok(Some(file).filter(|file| file.sha1.eq_ignore_ascii_case(sha1)))
        }
    }

    /// The files with these IDs, each as `file` answers it, in the order asked, for the files a pack manifest lists. One the site does not know is left out. As few requests as the site allows, never one per file.
    fn files_by_id(
        &self,
        ids: &[&str],
    ) -> impl Future<Output = Result<Vec<ContentFile>, ContentError>> + Send;

    /// The few files with these IDs that a dependency plan needs, as `files_by_id` answers them. A plan asks this every time a player picks content, so a site whose batch is scarcer than its single questions asks for a handful one at a time, all at once: the app lets a player send ten batches in fifteen minutes and sixty single questions a minute.
    fn few_files_by_id(
        &self,
        ids: &[&str],
    ) -> impl Future<Output = Result<Vec<ContentFile>, ContentError>> + Send {
        self.files_by_id(ids)
    }

    /// What changed in the file with this ID, as the site holds it: Markdown from Modrinth, HTML from CurseForge. `None` when the site has none. `NotFound` when the site does not know the file, or it is not a file of the project. Asked for one file at a time, when the player wants to read it.
    fn changelog(
        &self,
        project_id: &str,
        file_id: &str,
    ) -> impl Future<Output = Result<Option<String>, ContentError>> + Send;

    /// For each installed file whose project has a newer file that fits the target and is finished enough for `level`, that file, naming the installed file it answers for. A project the site does not know, or without a fitting file, is left out. As few requests as the site allows, never one per file.
    fn newest(
        &self,
        installed: &[InstalledContent],
        target: &ContentTarget,
        level: ReleaseLevel,
    ) -> impl Future<Output = Result<Vec<NewestFile>, ContentError>> + Send;

    /// Which project and file each of these files is, by its hashes. A file the site does not know, or that is not a mod, a resource pack or a shader, is left out. As few requests as the site allows, never one per file.
    fn identify(
        &self,
        files: &[HashedFile],
    ) -> impl Future<Output = Result<Vec<IdentifiedFile>, ContentError>> + Send;
}

pub(crate) fn counting(query: &ContentQuery) -> ContentQuery {
    ContentQuery {
        page: ContentPage { page: 0, limit: 1 },
        ..query.clone()
    }
}
