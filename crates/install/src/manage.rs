use std::{
    collections::{HashMap, HashSet, VecDeque},
    io,
    path::{Path, PathBuf},
    time::Duration,
};

use launcher_api::{
    ContentFile, ContentFilters, ContentKind, ContentLoader, ContentPage, ContentQuery,
    ContentTarget, PackFolder, Pagination, Project, ProjectHit, ProjectSource,
};
use launcher_content::{
    latest_fitting, ContentSource, HashedFile, InstalledContent, NewestFile, ProjectDetails,
};
use serde::Serialize;
use tokio::fs;

use crate::{
    content::{
        self, Added, AddedFile, AddedSource, ContentEntry, ContentOrigin, EntryKind, Replacement,
        CONTENT_STAGING_DIR, FOLDERS,
    },
    download::{move_into_place, Download},
    error::{with_causes, InstallError},
    hash::Sha1,
    history::{DownloadAction, DownloadItem},
    inspect,
    installer::{seconds_now, Installer, Settled, Step, Stop, PROJECTS_FRESH_FOR_SECS},
    loader::{GameVersion, Loader},
    marker::InstalledFile,
    pack::{self, content_path, key, toggled, PackRecord},
    progress::Progress,
};

/// How many projects a plan follows into their own dependencies before it stops.
const DEPENDENCY_LIMIT: usize = 64;

/// How long another site gets to say whether it holds a file.
const ELSEWHERE_TIMEOUT: Duration = Duration::from_secs(5);

/// One page of a site's search, each result marked with the instance's file of the same project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentHits {
    pub projects: Vec<ContentHit>,
    pub pagination: Pagination,
    /// The Minecraft version and loader every result fits.
    pub target: ContentTarget,
}

/// A search result and what the instance holds of its project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentHit {
    #[serde(flatten)]
    pub hit: ProjectHit,
    /// The instance's file of the project: the same project on the same site, or the same slug on the other one.
    pub installed: Option<InstalledProject>,
}

/// The instance's file that holds a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstalledProject {
    pub path: String,
    /// The player added it; otherwise the pack ships it.
    pub custom: bool,
}

/// What installing one file brings along: the file, and every dependency its site names, down the required ones. For the player to confirm; `content_install` plans again from the IDs, so nothing of this comes back from the window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentPlan {
    pub file: ContentFile,
    pub project: Project,
    pub folder: PackFolder,
    /// The entry of the instance the file takes the place of: the installed file of the same project, as its path.
    pub replaces: Option<String>,
    pub dependencies: Vec<PlannedDependency>,
    /// The same file, byte for byte, on another site that serves it, when no source serves `file`. Filled by `look_elsewhere`; installing it is a plan of its own.
    pub elsewhere: Option<ContentFile>,
}

impl ContentPlan {
    /// Looks on `other` for the planned file when no source serves it, by its SHA-1 alone, and names the find in `elsewhere`. Nothing is asked when the file can be downloaded, when it is `other`'s own, or when it takes the place of an installed file, whose record belongs to its own site. A site that fails or takes longer than a few seconds leaves the plan as it is, which is logged.
    pub async fn look_elsewhere(&mut self, other: &impl ContentSource) {
        let site = other.site();
        if self.file.download.url.is_some() || self.file.source == site || self.replaces.is_some() {
            return;
        }
        let asked = [HashedFile {
            sha1: self.file.sha1.clone(),
            fingerprint: 0,
        }];
        let found = match tokio::time::timeout(ELSEWHERE_TIMEOUT, other.identify(&asked)).await {
            Ok(Ok(found)) => found,
            Ok(Err(error)) => {
                log::warn!(
                    "{} did not say whether it holds {}: {}",
                    site.name(),
                    self.file.file_name,
                    with_causes(&error)
                );
                return;
            }
            Err(_) => {
                log::warn!(
                    "{} took too long to say whether it holds {}",
                    site.name(),
                    self.file.file_name
                );
                return;
            }
        };
        self.elsewhere = found
            .into_iter()
            .map(|identified| identified.file)
            .find(|file| {
                file.source == site
                    && file.download.url.is_some()
                    && file.sha1.eq_ignore_ascii_case(&self.file.sha1)
            });
    }
}

/// One project a planned file needs or works with, and what the plan does about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedDependency {
    pub project_id: String,
    /// `None` when the site does not know the project.
    pub project: Option<Project>,
    /// Named as needed by the file or by another required dependency, not only as useful.
    pub required: bool,
    #[serde(flatten)]
    pub state: DependencyState,
}

/// What a plan does about one dependency.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "state",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum DependencyState {
    /// Installed with the file when the player keeps it ticked.
    Install { file: Box<ContentFile> },
    /// Already in the instance, as the pack's file or the player's.
    Present { path: String },
    /// No source serves it: the player downloads it from its page.
    Manual { file_name: String, page_url: String },
    /// The site knows no file of it for this modpack's Minecraft version and loader.
    Unfit,
}

/// What `content_install` did.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentInstalled {
    /// The paths of the files now in place, relative to the instance.
    pub installed: Vec<String>,
    /// Files left out after the download because a jar in the instance already carries their mod.
    pub skipped: Vec<String>,
}

/// What removing a file would leave behind, and what else could go with it. Only what is named as required counts; what merely works with a file does not.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovePlan {
    /// Paths of the files that need this one: jars that say they cannot run without its mod, and the player's files whose record names its project as required.
    pub needed_by: Vec<String>,
    /// Paths of the player's files that only this file required.
    pub only_needed: Vec<String>,
}

/// A newer file of an installed entry's project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentUpdate {
    pub path: String,
    #[serde(flatten)]
    pub newest: NewestFile,
}

/// What `content_updates` answers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentUpdates {
    pub updates: Vec<ContentUpdate>,
    /// Some answers are older than a day, or the site did not answer. A call with `refresh` asks again.
    pub stale: bool,
}

/// One page of a project's files that fit the instance's modpack, newest first, for the Versions tab of its detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentVersions {
    pub files: Vec<ContentFile>,
    pub pagination: Pagination,
    /// The Minecraft version and loader every file fits.
    pub target: ContentTarget,
    /// The ID of the instance's file of the project on this site, when it holds one.
    pub installed: Option<String>,
}

fn kind_of(folder: PackFolder) -> ContentKind {
    match folder {
        PackFolder::Mods => ContentKind::Mod,
        PackFolder::Resourcepacks => ContentKind::Resourcepack,
        PackFolder::Shaderpacks => ContentKind::Shader,
    }
}

fn content_loader(loader: &Loader) -> ContentLoader {
    match loader {
        Loader::NeoForge(_) => ContentLoader::Neoforge,
        Loader::Forge(_) => ContentLoader::Forge,
        Loader::Fabric(_) => ContentLoader::Fabric,
        Loader::Quilt(_) => ContentLoader::Quilt,
    }
}

/// The Minecraft version and loader the instance runs, for asking a site about files that fit.
pub(crate) fn target_of(game: &GameVersion) -> ContentTarget {
    ContentTarget {
        minecraft_version: Some(game.minecraft.clone()),
        loader: game.loader.as_ref().map(content_loader),
    }
}

/// Whether the instance can take content of this kind: a mod needs a loader to load it, plain Minecraft has none.
fn fits(game: &GameVersion, kind: &ContentKind) -> Result<(), InstallError> {
    match (kind, &game.loader) {
        (ContentKind::Mod, None) => Err(InstallError::NoLoader),
        _ => Ok(()),
    }
}

/// The target for content of a kind: a mod must fit the loader too, a resource pack or a shader only the Minecraft version.
fn target_for(game: &GameVersion, kind: &ContentKind) -> Result<ContentTarget, InstallError> {
    fits(game, kind)?;
    let mut target = target_of(game);
    if *kind != ContentKind::Mod {
        target.loader = None;
    }
    Ok(target)
}

/// The target as the cache keys answers by it, so an answer given for one release is not served for another.
pub(crate) fn target_key(target: &ContentTarget) -> String {
    format!(
        "{}/{}",
        target.minecraft_version.as_deref().unwrap_or_default(),
        target
            .loader
            .as_ref()
            .map(ContentLoader::name)
            .unwrap_or_default()
    )
}

fn is_content_path(path: &str) -> bool {
    let mut parts = path.split('/');
    let folder = parts.next().unwrap_or_default();
    let name = parts.next().unwrap_or_default();
    parts.next().is_none()
        && FOLDERS.iter().any(|known| known.name() == folder)
        && !name.is_empty()
        && !name.contains(['\\', ':'])
        && name != "."
        && name != ".."
}

fn is_gone(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound
}

/// The ID, on its site, of the file an entry holds: the pack's file or the one the player put in its place, or the file the player added. `None` for a file no record names.
fn installed_file_id(entry: &ContentEntry, added: &Added) -> Option<String> {
    match &entry.origin {
        ContentOrigin::Pack {
            file_id,
            replaced_by,
            ..
        } => replaced_by
            .clone()
            .or_else(|| file_id.map(|id| id.to_string())),
        ContentOrigin::Added { .. } => added
            .files
            .iter()
            .find(|file| file.is_at(&entry.path))
            .map(AddedFile::file_id),
        ContentOrigin::ByHand => None,
    }
}

/// One file of an install, with everything decided before the first file moves.
struct Placement {
    file: ContentFile,
    folder: PackFolder,
    /// The entry the file takes the place of.
    replaced: Option<ContentEntry>,
    path: String,
    sha1: Sha1,
}

/// The entries that hold a project, by project key, and the slug of each known project, for telling what is present.
struct Present {
    by_project: HashMap<(ProjectSource, String), String>,
    by_slug: HashMap<String, String>,
}

impl Present {
    fn path_of(&self, project: &Project) -> Option<&String> {
        self.by_project
            .get(&(project.source.clone(), project.id.clone()))
            .or_else(|| self.by_slug.get(&project.slug))
    }
}

impl Installer {
    async fn record_and_added(&self) -> Result<(Option<PackRecord>, Added), InstallError> {
        let record = self.record().await?;
        let added = content::added(self.instance.folder()).await?;
        Ok((record, added))
    }

    async fn entries(
        &self,
        record: Option<&PackRecord>,
        added: &Added,
    ) -> Result<Vec<ContentEntry>, InstallError> {
        content::list(self.instance.folder(), record, added)
            .await
            .map_err(InstallError::Disk)
    }

    fn entry_at<'a>(entries: &'a [ContentEntry], path: &str) -> Option<&'a ContentEntry> {
        let wanted = key(path);
        entries.iter().find(|entry| key(&entry.path) == wanted)
    }

    async fn present(&self, entries: &[ContentEntry]) -> Present {
        let mut by_project = HashMap::new();
        for entry in entries {
            if let Some(project) = entry.project_key() {
                by_project
                    .entry(project)
                    .or_insert_with(|| entry.path.clone());
            }
        }
        let keys: Vec<_> = by_project.keys().cloned().collect();
        let by_slug = match self.cache.lookup(keys).await {
            Ok(cached) => cached
                .into_iter()
                .filter_map(|cached| {
                    let project = &cached.project;
                    let path = by_project.get(&(project.source.clone(), project.id.clone()))?;
                    Some((project.slug.clone(), path.clone()))
                })
                .collect(),
            Err(error) => {
                log::warn!("the project cache did not answer: {error}");
                HashMap::new()
            }
        };
        Present {
            by_project,
            by_slug,
        }
    }

    /// Switches the file at `path` off or on by renaming it. A `path` from before an earlier switch of the same file still names it. A jar is not switched on while another switched on jar carries its mod. For a file the pack ships, the choice goes into the instance's record so the check before the game and a pack update keep to it. Refused while the instance is busy.
    pub async fn content_switch(&self, path: &str, enabled: bool) -> Result<(), InstallError> {
        let _running = self.claim()?;
        if !is_content_path(path) {
            return Err(InstallError::ContentMissing);
        }
        let (record, mut added) = self.record_and_added().await?;
        let entries = self.entries(record.as_ref(), &added).await?;
        let entry = Self::entry_at(&entries, path)
            .or_else(|| Self::entry_at(&entries, &toggled(path)))
            .ok_or(InstallError::ContentMissing)?;
        let instance = self.instance.folder();
        if entry.enabled != enabled {
            let target = toggled(&entry.path);
            if fs::try_exists(instance.join(&target))
                .await
                .unwrap_or(false)
            {
                return Err(InstallError::ContentConflict);
            }
            if enabled && entry.folder == PackFolder::Mods && entry.kind == EntryKind::File {
                if let Some(mod_id) = pack::mod_id_of(instance.join(&entry.path)).await {
                    let mut carriers = self.enabled_jars_by_mod_id(&entries).await;
                    if let Some(path) = carriers.remove(&mod_id) {
                        return Err(InstallError::ContentDuplicateMod { mod_id, path });
                    }
                }
            }
            move_into_place(&instance.join(&entry.path), &instance.join(&target))
                .await
                .map_err(|error| match is_gone(&error) {
                    true => InstallError::ContentMissing,
                    false => InstallError::Disk(error),
                })?;
            log::info!(
                "switched {} {}",
                entry.path,
                if enabled { "on" } else { "off" }
            );
        }
        if let ContentOrigin::Pack {
            file_id: Some(file_id),
            project_id,
            ..
        } = &entry.origin
        {
            let project = project_id.map(|id| (ProjectSource::Curseforge, id.to_string()));
            added.choose(project, *file_id, |choice| choice.enabled = Some(enabled));
            content::write_added(instance, &added)
                .await
                .map_err(InstallError::Disk)?;
        }
        Ok(())
    }

    /// One page of what `source` lists of a kind for this modpack's Minecraft version and loader (no loader for a resource pack or a shader), narrowed by `filters`; without a sort, the most downloaded first when `text` is empty. Each result is marked with the instance's file of the same project.
    pub async fn content_search(
        &self,
        source: &impl ContentSource,
        kind: ContentKind,
        text: &str,
        filters: ContentFilters,
        page: ContentPage,
    ) -> Result<ContentHits, InstallError> {
        let (record, added) = self.record_and_added().await?;
        let game = self
            .game_of(record.as_ref())?
            .ok_or(InstallError::NotInstalled)?;
        let target = target_for(&game, &kind)?;
        let query = ContentQuery {
            text: text.to_owned(),
            kind,
            target: target.clone(),
            filters,
            page,
        };
        let found = source.search(&query).await?;
        let entries = self.entries(record.as_ref(), &added).await?;
        let present = self.present(&entries).await;
        let projects = found
            .projects
            .into_iter()
            .map(|hit| {
                let installed = present
                    .path_of(&hit.project)
                    .and_then(|path| Self::entry_at(&entries, path))
                    .map(|entry| InstalledProject {
                        path: entry.path.clone(),
                        custom: !matches!(entry.origin, ContentOrigin::Pack { .. }),
                    });
                ContentHit { hit, installed }
            })
            .collect();
        Ok(ContentHits {
            projects,
            pagination: found.pagination,
            target,
        })
    }

    /// How many projects `content_search` would find with these filters, as the source counts them. CurseForge counts no further than 10,000.
    pub async fn content_count(
        &self,
        source: &impl ContentSource,
        kind: ContentKind,
        text: &str,
        filters: ContentFilters,
    ) -> Result<u32, InstallError> {
        let game = self.game().await?.ok_or(InstallError::NotInstalled)?;
        let target = target_for(&game, &kind)?;
        let query = ContentQuery {
            text: text.to_owned(),
            kind,
            target,
            filters,
            page: ContentPage::default(),
        };
        Ok(source.count(&query).await?)
    }

    /// The plan for the newest file of the project with this ID that fits this modpack, as `content_plan` makes it. `ContentUnfit` when the site lists none.
    pub async fn content_plan_newest(
        &self,
        source: &impl ContentSource,
        project_id: &str,
    ) -> Result<ContentPlan, InstallError> {
        let project = source
            .projects(&[project_id])
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| InstallError::ContentNotFound(source.site()))?;
        let game = self.game().await?.ok_or(InstallError::NotInstalled)?;
        let target = target_for(&game, &project.kind)?;
        let page = ContentPage { page: 0, limit: 1 };
        let file = source
            .files(project_id, &target, page)
            .await?
            .files
            .into_iter()
            .next()
            .ok_or_else(|| InstallError::ContentUnfit(project.name.clone()))?;
        self.plan_of(source, file, project).await
    }

    /// What installing the file with this ID from `source` brings along, for the player to confirm. A file of a project the pack ships, or the player added, from the other site is refused; the same project on the same site is replaced instead and named in `replaces`.
    pub async fn content_plan(
        &self,
        source: &impl ContentSource,
        file_id: &str,
    ) -> Result<ContentPlan, InstallError> {
        let file = source.file(file_id).await?;
        let project = source
            .projects(&[&file.project_id])
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| InstallError::ContentNotFound(source.site()))?;
        self.plan_of(source, file, project).await
    }

    async fn plan_of(
        &self,
        source: &impl ContentSource,
        file: ContentFile,
        project: Project,
    ) -> Result<ContentPlan, InstallError> {
        let (record, added) = self.record_and_added().await?;
        let game = self
            .game_of(record.as_ref())?
            .ok_or(InstallError::NotInstalled)?;
        fits(&game, &project.kind)?;
        let target = target_of(&game);
        let folder = project
            .kind
            .folder()
            .ok_or_else(|| InstallError::ContentUnfit(project.name.clone()))?;
        let entries = self.entries(record.as_ref(), &added).await?;
        let present = self.present(&entries).await;

        let replaces = match present.path_of(&project) {
            Some(path) => {
                let entry = Self::entry_at(&entries, path).ok_or(InstallError::ContentMissing)?;
                match entry.project_key() {
                    Some((site, _)) if site == project.source => {}
                    Some((site, _)) if matches!(entry.origin, ContentOrigin::Added { .. }) => {
                        return Err(InstallError::ContentAddedFrom {
                            name: project.name.clone(),
                            site,
                        });
                    }
                    _ => return Err(InstallError::ContentInPack(project.name.clone())),
                }
                Some(path.clone())
            }
            None => None,
        };

        let mut dependencies = Vec::new();
        let mut seen: HashSet<String> = HashSet::from([file.project_id.clone()]);
        let mut queue: VecDeque<(String, bool)> = file
            .dependencies
            .iter()
            .filter(|dependency| dependency.source == source.site())
            .map(|dependency| (dependency.project_id.clone(), dependency.required))
            .collect();
        while !queue.is_empty() && seen.len() <= DEPENDENCY_LIMIT {
            let level: Vec<(String, bool)> = queue.drain(..).collect();
            let mut asked: Vec<String> = Vec::new();
            let mut required_of: HashMap<String, bool> = HashMap::new();
            for (id, required) in level {
                *required_of.entry(id.clone()).or_insert(false) |= required;
                if !asked.contains(&id) {
                    asked.push(id);
                }
            }
            asked.retain(|id| !seen.contains(id));
            if asked.is_empty() {
                break;
            }
            let ids: Vec<&str> = asked.iter().map(String::as_str).collect();
            let projects: HashMap<String, Project> = source
                .projects(&ids)
                .await?
                .into_iter()
                .map(|project| (project.id.clone(), project))
                .collect();
            let mut found = self
                .latest_fitting_files(source, &asked, &projects, &present, &target)
                .await?;
            for id in asked {
                seen.insert(id.clone());
                let required = required_of.get(&id).copied().unwrap_or(false);
                let Some(project) = projects.get(&id).cloned() else {
                    dependencies.push(PlannedDependency {
                        project_id: id,
                        project: None,
                        required,
                        state: DependencyState::Unfit,
                    });
                    continue;
                };
                if let Some(path) = present.path_of(&project) {
                    dependencies.push(PlannedDependency {
                        project_id: id,
                        project: Some(project),
                        required,
                        state: DependencyState::Present { path: path.clone() },
                    });
                    continue;
                }
                let fitting = match found.remove(&id) {
                    Some(file) => Some(file),
                    None => {
                        let page = ContentPage { page: 0, limit: 1 };
                        match source.files(&id, &target, page).await {
                            Ok(listed) => listed.files.into_iter().next(),
                            Err(launcher_content::ContentError::NotFound { .. }) => None,
                            Err(error) => return Err(error.into()),
                        }
                    }
                };
                let state = match fitting {
                    None => DependencyState::Unfit,
                    Some(found) if found.download.url.is_none() => DependencyState::Manual {
                        file_name: found.file_name,
                        page_url: found.page_url,
                    },
                    Some(found) => {
                        if required {
                            queue.extend(
                                found
                                    .dependencies
                                    .iter()
                                    .filter(|dependency| {
                                        dependency.required && dependency.source == source.site()
                                    })
                                    .map(|dependency| (dependency.project_id.clone(), true)),
                            );
                        }
                        DependencyState::Install {
                            file: Box::new(found),
                        }
                    }
                };
                dependencies.push(PlannedDependency {
                    project_id: id,
                    project: Some(project),
                    required,
                    state,
                });
            }
        }
        Ok(ContentPlan {
            file,
            project,
            folder,
            replaces,
            dependencies,
            elsewhere: None,
        })
    }

    /// For the dependencies among `asked` that are not present and whose project lists a file fitting the target next to it, that file, by project ID, read in one request. A project that lists none, as Modrinth's never do, is left for a `files` call.
    async fn latest_fitting_files(
        &self,
        source: &impl ContentSource,
        asked: &[String],
        projects: &HashMap<String, Project>,
        present: &Present,
        target: &ContentTarget,
    ) -> Result<HashMap<String, ContentFile>, InstallError> {
        let mut listed: Vec<(&String, &str)> = Vec::new();
        for id in asked {
            let Some(project) = projects.get(id) else {
                continue;
            };
            if present.path_of(project).is_some() {
                continue;
            }
            if let Some(latest) = latest_fitting(project, &project.kind, target) {
                listed.push((id, latest.file_id.as_str()));
            }
        }
        if listed.is_empty() {
            return Ok(HashMap::new());
        }
        let file_ids: Vec<&str> = listed.iter().map(|(_, file_id)| *file_id).collect();
        let mut files = match source.files_by_id(&file_ids).await {
            Ok(files) => files,
            Err(launcher_content::ContentError::NotFound { .. }) => Vec::new(),
            Err(error) => return Err(error.into()),
        };
        let mut found = HashMap::new();
        for (id, file_id) in listed {
            if let Some(index) = files.iter().position(|file| file.id == file_id) {
                found.insert(id.clone(), files.swap_remove(index));
            }
        }
        Ok(found)
    }

    /// The instance's folder for one kind of content, made when it is not there yet, for the player to put a file into by hand.
    pub async fn content_folder(&self, folder: PackFolder) -> Result<PathBuf, InstallError> {
        let path = self.instance.folder().join(folder.name());
        fs::create_dir_all(&path)
            .await
            .map_err(InstallError::Disk)?;
        Ok(path)
    }

    /// Installs the file with this ID from `source` and the dependencies among `chosen` (by project ID), planning again from the IDs: downloads them into a folder of their own, verifies them, and moves them into place once every target is checked. A jar whose mod an installed jar already carries is left out. The record is written after the files, also when a later file fails. Progress shows as a run of this instance, and it can be cancelled until the files move.
    pub async fn content_install(
        &self,
        source: &impl ContentSource,
        file_id: &str,
        chosen: &[String],
    ) -> Result<ContentInstalled, InstallError> {
        let (_running, progress) = self.begin(Stop::Possible)?;
        let run = async {
            let plan = self.content_plan(source, file_id).await?;
            self.install_planned(source, plan, chosen, &progress).await
        };
        let result = self.unless_cancelled(run).await;
        self.finish(result).await
    }

    /// Updates an installed file to the one with this ID from `source`: plans it and installs it with the required dependencies that need installing, as one run of this instance from the first request on.
    pub async fn content_update(
        &self,
        source: &impl ContentSource,
        file_id: &str,
    ) -> Result<ContentInstalled, InstallError> {
        let (_running, progress) = self.begin(Stop::Possible)?;
        let run = async {
            let plan = self.content_plan(source, file_id).await?;
            let required: Vec<String> = plan
                .dependencies
                .iter()
                .filter(|dependency| {
                    dependency.required
                        && matches!(dependency.state, DependencyState::Install { .. })
                })
                .map(|dependency| dependency.project_id.clone())
                .collect();
            self.install_planned(source, plan, &required, &progress)
                .await
        };
        let result = self.unless_cancelled(run).await;
        self.finish(result).await
    }

    async fn install_planned(
        &self,
        source: &impl ContentSource,
        plan: ContentPlan,
        chosen: &[String],
        progress: &Progress,
    ) -> Result<ContentInstalled, InstallError> {
        self.update_step(Some(Step::Content));
        let (record, mut added) = self.record_and_added().await?;
        self.game_of(record.as_ref())?
            .ok_or(InstallError::NotInstalled)?;
        let entries = self.entries(record.as_ref(), &added).await?;
        let instance = self.instance.folder();
        let replaced = plan
            .replaces
            .as_deref()
            .and_then(|path| Self::entry_at(&entries, path));
        if let Some(ContentOrigin::Pack { file_id: None, .. }) = replaced.map(|entry| &entry.origin)
        {
            return Err(InstallError::PackFile(plan.file.file_name.clone()));
        }

        let mut files: Vec<(ContentFile, PackFolder, Option<String>)> =
            vec![(plan.file.clone(), plan.folder, plan.replaces.clone())];
        let action = match plan.replaces {
            Some(_) => DownloadAction::Update,
            None => DownloadAction::Install,
        };
        let mut items = vec![DownloadItem::of_content(&plan.project, &plan.file, action)];
        for dependency in &plan.dependencies {
            let DependencyState::Install { file } = &dependency.state else {
                continue;
            };
            if !chosen.contains(&dependency.project_id) {
                continue;
            }
            let Some(project) = dependency.project.as_ref() else {
                continue;
            };
            let Some(folder) = project.kind.folder() else {
                continue;
            };
            files.push((file.as_ref().clone(), folder, None));
            items.push(DownloadItem::of_content(
                project,
                file,
                DownloadAction::Install,
            ));
        }

        let staging = instance.join(CONTENT_STAGING_DIR);
        let mut downloads = Vec::new();
        for (file, _, _) in &files {
            let download = Download::of_content(file, &staging)
                .map_err(|error| InstallError::content_download(file, error))?;
            downloads.push(download);
        }
        self.declare(items).await;
        self.clear_content_staging(&staging).await?;
        let fetched = self.downloader.fetch(downloads, progress).await;
        if let Err(error) = fetched {
            let _ = fs::remove_dir_all(&staging).await;
            return Err(error.into());
        }
        self.pass_the_last_stop()?;

        let mod_ids = self.installed_mod_ids(&entries, &files).await;
        let mut placements = Vec::new();
        let mut skipped = Vec::new();
        let mut taken: HashSet<String> = HashSet::new();
        for (file, folder, replaces) in files {
            if folder == PackFolder::Mods && replaces.is_none() {
                let found = pack::mod_id_of(staging.join(&file.file_name)).await;
                if found.is_some_and(|mod_id| mod_ids.contains(&mod_id)) {
                    log::info!(
                        "{} is left out, a jar of the instance already carries its mod",
                        file.file_name
                    );
                    self.settle(&file.file_name, Settled::LeftOut);
                    skipped.push(file.file_name.clone());
                    continue;
                }
            }
            let replaced = replaces
                .as_deref()
                .and_then(|path| Self::entry_at(&entries, path))
                .cloned();
            let enabled = replaced.as_ref().is_none_or(|entry| entry.enabled);
            let path = content_path(folder, &file.file_name, enabled)?;
            let same_place = replaced
                .as_ref()
                .is_some_and(|entry| key(&entry.path) == key(&path));
            let on_disk = fs::try_exists(instance.join(&path)).await.unwrap_or(false)
                || fs::try_exists(instance.join(toggled(&path)))
                    .await
                    .unwrap_or(false);
            if (!same_place && on_disk) || !taken.insert(key(&path)) {
                let _ = fs::remove_dir_all(&staging).await;
                return Err(InstallError::ContentConflict);
            }
            let sha1 = file.sha1.parse().map_err(|_| InstallError::Mismatch)?;
            placements.push(Placement {
                file,
                folder,
                replaced,
                path,
                sha1,
            });
        }

        let now = seconds_now();
        let mut installed = Vec::new();
        let mut fetched = Vec::new();
        let mut failed = None;
        for placement in placements {
            match self.place(&staging, placement, now, &mut added).await {
                Ok((path, file)) => {
                    log::info!("installed {path} from {}", source.site().name());
                    self.settle(&file.file_name, Settled::Placed);
                    installed.push(path);
                    fetched.push(file);
                }
                Err(error) => {
                    failed = Some(error);
                    break;
                }
            }
        }
        let written = content::write_added(instance, &added)
            .await
            .map_err(InstallError::Disk);
        let _ = fs::remove_dir_all(&staging).await;
        if let Some(error) = failed {
            return Err(error);
        }
        written?;

        let mut projects = vec![plan.project.clone()];
        projects.extend(
            plan.dependencies
                .iter()
                .filter_map(|dependency| dependency.project.clone()),
        );
        if let Err(error) = self.cache.remember(projects).await {
            log::warn!("the project cache did not keep the projects: {error}");
        }
        fetched.extend(
            plan.dependencies
                .iter()
                .filter_map(|dependency| match &dependency.state {
                    DependencyState::Install { file } => Some(file.as_ref().clone()),
                    _ => None,
                }),
        );
        self.cache.remember_dependencies(&fetched).await;
        Ok(ContentInstalled { installed, skipped })
    }

    /// Moves one downloaded file into place and puts it into the record: as a replacement of the pack's file, or as the player's own. The new file goes in before the one it replaces is removed (a rename over the same path replaces it), so a move that fails leaves the instance as it was. The record is the caller's to write.
    async fn place(
        &self,
        staging: &Path,
        placement: Placement,
        now: u64,
        added: &mut Added,
    ) -> Result<(String, ContentFile), InstallError> {
        let Placement {
            file,
            folder,
            replaced,
            path,
            sha1,
        } = placement;
        if let Some(ContentOrigin::Pack { file_id: None, .. }) =
            replaced.as_ref().map(|entry| &entry.origin)
        {
            return Err(InstallError::PackFile(file.file_name.clone()));
        }
        let instance = self.instance.folder();
        let target = instance.join(&path);
        fs::create_dir_all(instance.join(folder.name()))
            .await
            .map_err(InstallError::Disk)?;
        move_into_place(&staging.join(&file.file_name), &target)
            .await
            .map_err(InstallError::Disk)?;
        if let Some(entry) = replaced
            .as_ref()
            .filter(|entry| key(&entry.path) != key(&path))
        {
            match fs::remove_file(instance.join(&entry.path)).await {
                Ok(()) => {}
                Err(error) if is_gone(&error) => {}
                Err(error) => {
                    log::warn!(
                        "{} could not be removed, taking {path} back out: {error}",
                        entry.path
                    );
                    if let Err(undo) = fs::remove_file(&target).await {
                        log::warn!("{path} stays: {undo}");
                    }
                    return Err(InstallError::Disk(error));
                }
            }
        }
        match replaced.as_ref().map(|entry| &entry.origin) {
            Some(ContentOrigin::Pack {
                file_id: Some(file_id),
                project_id,
                ..
            }) => {
                let project = project_id.map(|id| (ProjectSource::Curseforge, id.to_string()));
                let replacement = Replacement {
                    file_id: file.id.clone(),
                    pack_file_id: *file_id,
                    file_name: file.file_name.clone(),
                    size: file.size,
                    sha1,
                    dependencies: file.dependencies.clone(),
                    replaced_at: now,
                };
                added.choose(project, *file_id, |choice| {
                    choice.replaced_by = Some(replacement);
                });
                pack::replace_file(
                    instance,
                    *file_id,
                    InstalledFile {
                        path: path.clone(),
                        size: file.size,
                        sha1,
                    },
                )
                .await?;
            }
            other => {
                if let Some(entry) = replaced.as_ref().filter(|_| other.is_some()) {
                    added.forget_at(&entry.path);
                }
                let source = match file.source {
                    ProjectSource::Curseforge => AddedSource::Curseforge {
                        project_id: file.project_id.parse().unwrap_or_default(),
                        file_id: file.id.parse().unwrap_or_default(),
                    },
                    _ => AddedSource::Modrinth {
                        project_id: file.project_id.clone(),
                        version_id: file.id.clone(),
                    },
                };
                added.files.push(AddedFile {
                    source,
                    path: path.clone(),
                    size: file.size,
                    sha1,
                    added_at: now,
                    dependencies: file.dependencies.clone(),
                });
            }
        }
        Ok((path, file))
    }

    async fn clear_content_staging(&self, staging: &Path) -> Result<(), InstallError> {
        match fs::remove_dir_all(staging).await {
            Ok(()) => Ok(()),
            Err(error) if is_gone(&error) => Ok(()),
            Err(error) => Err(InstallError::Disk(error)),
        }
    }

    /// The mod IDs of every switched on jar in `mods`, read off the runtime, when a jar is about to come in. Empty otherwise.
    async fn installed_mod_ids(
        &self,
        entries: &[ContentEntry],
        incoming: &[(ContentFile, PackFolder, Option<String>)],
    ) -> HashSet<String> {
        let new_jar = incoming
            .iter()
            .any(|(_, folder, replaces)| *folder == PackFolder::Mods && replaces.is_none());
        if !new_jar {
            return HashSet::new();
        }
        self.enabled_jars_by_mod_id(entries)
            .await
            .into_keys()
            .collect()
    }

    /// The path of every switched on jar in `mods` by the mod ID it carries, read off the runtime.
    async fn enabled_jars_by_mod_id(&self, entries: &[ContentEntry]) -> HashMap<String, String> {
        let instance = self.instance.folder().to_owned();
        let jars: Vec<String> = entries
            .iter()
            .filter(|entry| {
                entry.folder == PackFolder::Mods && entry.kind == EntryKind::File && entry.enabled
            })
            .map(|entry| entry.path.clone())
            .collect();
        tokio::task::spawn_blocking(move || {
            jars.into_iter()
                .filter_map(|path| {
                    let mod_id =
                        inspect::inspect(&instance.join(&path), PackFolder::Mods, EntryKind::File)?
                            .mod_id?;
                    Some((mod_id, path))
                })
                .collect()
        })
        .await
        .unwrap_or_default()
    }

    /// What removing the file at `path` would leave behind. Which files need it comes from what every switched on jar says it cannot run without, for any jar, and from what the sites named as required when the player added a file. Which files only it needed comes from that record alone, so only for a file the player added.
    pub async fn content_remove_plan(&self, path: &str) -> Result<RemovePlan, InstallError> {
        let (record, added) = self.record_and_added().await?;
        let entries = self.entries(record.as_ref(), &added).await?;
        let entry = Self::entry_at(&entries, path).ok_or(InstallError::ContentMissing)?;
        let removed = added.files.iter().find(|file| file.is_at(&entry.path));
        let others: Vec<&AddedFile> = added
            .files
            .iter()
            .filter(|file| !file.is_at(&entry.path))
            .collect();
        let needs = |file: &AddedFile, (source, id): &(ProjectSource, String)| {
            file.dependencies.iter().any(|dependency| {
                dependency.required && dependency.source == *source && dependency.project_id == *id
            })
        };
        let mut needed_by = Vec::new();
        let mut only_needed = Vec::new();
        if let Some(removed) = removed {
            let removed_key = removed.project_key();
            needed_by.extend(
                others
                    .iter()
                    .filter(|file| needs(file, &removed_key))
                    .map(|file| file.path.clone()),
            );
            only_needed.extend(
                others
                    .iter()
                    .filter(|candidate| {
                        let candidate_key = candidate.project_key();
                        needs(removed, &candidate_key)
                            && !others.iter().any(|file| {
                                !file.is_at(&candidate.path) && needs(file, &candidate_key)
                            })
                    })
                    .map(|file| file.path.clone()),
            );
        }
        for path in self.jars_requiring(&entries, entry).await {
            let wanted = key(&path);
            let known = needed_by
                .iter()
                .any(|known| key(known) == wanted || key(&toggled(known)) == wanted);
            if !known {
                needed_by.push(path);
            }
        }
        Ok(RemovePlan {
            needed_by,
            only_needed,
        })
    }

    /// The switched on jars in `mods` that say they cannot run without a mod the jar at `entry` holds.
    async fn jars_requiring(&self, entries: &[ContentEntry], entry: &ContentEntry) -> Vec<String> {
        let is_jar = |entry: &ContentEntry| {
            entry.folder == PackFolder::Mods && entry.kind == EntryKind::File
        };
        if !is_jar(entry) || !entry.enabled {
            return Vec::new();
        }
        let inspected =
            content::inspect_entries(self.instance.folder(), entries.to_vec(), &self.cache).await;
        let Some((_, removed)) = inspected.iter().find(|(other, _)| other.path == entry.path)
        else {
            return Vec::new();
        };
        inspected
            .iter()
            .filter(|(other, info)| {
                is_jar(other)
                    && other.enabled
                    && other.path != entry.path
                    && removed.provides_for(info)
            })
            .map(|(other, _)| other.path.clone())
            .collect()
    }

    /// Deletes the files at these paths. A file the player added goes with its record. For a file the pack ships, the choice goes into the instance's record, so the check before the game and a pack update leave it deleted, and Repair brings it back. A path that names no file is refused before anything is deleted; when a file cannot be deleted, the ones deleted before it stay deleted and recorded.
    pub async fn content_remove(&self, paths: &[String]) -> Result<(), InstallError> {
        let _running = self.claim()?;
        let (record, mut added) = self.record_and_added().await?;
        let entries = self.entries(record.as_ref(), &added).await?;
        let mut removing = Vec::new();
        for path in paths {
            let entry = Self::entry_at(&entries, path).ok_or(InstallError::ContentMissing)?;
            if let ContentOrigin::Pack { file_id: None, .. } = &entry.origin {
                return Err(InstallError::PackFile(entry.name.clone()));
            }
            removing.push(entry);
        }
        let instance = self.instance.folder();
        let mut of_pack = Vec::new();
        let mut failed = None;
        for entry in removing {
            let on_disk = instance.join(&entry.path);
            let removed = match entry.kind {
                EntryKind::Folder => fs::remove_dir_all(&on_disk).await,
                EntryKind::File => fs::remove_file(&on_disk).await,
            };
            match removed {
                Ok(()) => log::info!("removed {}", entry.path),
                Err(error) if is_gone(&error) => {}
                Err(error) => {
                    failed = Some(error);
                    break;
                }
            }
            match &entry.origin {
                ContentOrigin::Pack { file_id: None, .. } => {}
                ContentOrigin::Pack {
                    file_id: Some(file_id),
                    project_id,
                    ..
                } => {
                    let project = project_id.map(|id| (ProjectSource::Curseforge, id.to_string()));
                    let files_of_project = record.as_ref().map_or(0, |record| {
                        let files = record.files.iter();
                        files.filter(|file| file.project_id == *project_id).count()
                    });
                    if files_of_project <= 1 {
                        added.choose(project, *file_id, |choice| {
                            choice.removed = true;
                            choice.replaced_by = None;
                        });
                    } else {
                        added.choose(project, *file_id, |choice| {
                            let replaced = choice.replaced_by.as_ref();
                            if replaced.is_some_and(|by| by.pack_file_id == *file_id) {
                                choice.replaced_by = None;
                            }
                        });
                        added.choose(None, *file_id, |choice| choice.removed = true);
                    }
                    of_pack.push(*file_id);
                }
                ContentOrigin::Added { .. } | ContentOrigin::ByHand => {
                    added.forget_at(&entry.path);
                }
            }
        }
        content::write_added(instance, &added)
            .await
            .map_err(InstallError::Disk)?;
        if !of_pack.is_empty() {
            pack::forget_files(instance, &of_pack).await?;
        }
        match failed {
            Some(error) => Err(InstallError::Disk(error)),
            None => Ok(()),
        }
    }

    /// Everything `source` tells about the project with this ID, for its detail. The project goes into the cache on the way.
    pub async fn content_details(
        &self,
        source: &impl ContentSource,
        project_id: &str,
    ) -> Result<ProjectDetails, InstallError> {
        let details = source.project_details(project_id).await?;
        if let Err(error) = self.cache.remember(vec![details.project.clone()]).await {
            log::warn!("the project cache did not keep the project: {error}");
        }
        Ok(details)
    }

    /// One page of the files of the project with this ID that fit this modpack, newest first, naming the one the instance holds.
    pub async fn content_versions(
        &self,
        source: &impl ContentSource,
        project_id: &str,
        page: ContentPage,
    ) -> Result<ContentVersions, InstallError> {
        let site = source.site();
        let cached = self
            .cache
            .lookup(vec![(site.clone(), project_id.to_owned())])
            .await
            .unwrap_or_else(|error| {
                log::warn!("the project cache did not answer: {error}");
                Vec::new()
            })
            .into_iter()
            .next()
            .map(|cached| cached.project);
        let project = match cached {
            Some(project) => project,
            None => source
                .projects(&[project_id])
                .await?
                .into_iter()
                .next()
                .ok_or_else(|| InstallError::ContentNotFound(site.clone()))?,
        };
        let (record, added) = self.record_and_added().await?;
        let game = self
            .game_of(record.as_ref())?
            .ok_or(InstallError::NotInstalled)?;
        let target = target_for(&game, &project.kind)?;
        let listed = source.files(project_id, &target, page).await?;
        let entries = self.entries(record.as_ref(), &added).await?;
        let wanted = (site, project.id.clone());
        let installed = entries
            .iter()
            .filter(|entry| entry.project_key().as_ref() == Some(&wanted))
            .find_map(|entry| installed_file_id(entry, &added));
        Ok(ContentVersions {
            files: listed.files,
            pagination: listed.pagination,
            target,
            installed,
        })
    }

    /// For every entry whose project lives on `source`'s site, the newer file when there is one: from the cache first, asked of the site for entries the cache has never answered for or, with `refresh`, answered more than a day ago. A site that does not answer leaves the cached answers and marks them stale.
    pub async fn content_updates(
        &self,
        source: &impl ContentSource,
        refresh: bool,
    ) -> Result<ContentUpdates, InstallError> {
        let (record, added) = self.record_and_added().await?;
        let Some(game) = self.game_of(record.as_ref())? else {
            return Ok(ContentUpdates::default());
        };
        let target = target_of(&game);
        let target_key = target_key(&target);
        let site = source.site();
        let entries = self.entries(record.as_ref(), &added).await?;
        let hashes: HashMap<String, Sha1> = record
            .iter()
            .flat_map(|record| record.files.iter())
            .map(|file| (key(&file.file.path), file.file.sha1))
            .collect();
        let mut installed: Vec<(String, InstalledContent)> = Vec::new();
        for entry in &entries {
            let Some((entry_site, project_id)) = entry.project_key() else {
                continue;
            };
            if entry_site != site {
                continue;
            }
            let (file_id, sha1) = match &entry.origin {
                ContentOrigin::Pack {
                    file_id,
                    replaced_by,
                    ..
                } => {
                    let sha1 = hashes
                        .get(&key(&entry.path))
                        .or_else(|| hashes.get(&key(&toggled(&entry.path))))
                        .map(|sha1| sha1.to_string());
                    let Some(id) = replaced_by
                        .clone()
                        .or_else(|| file_id.map(|id| id.to_string()))
                    else {
                        continue;
                    };
                    (id, sha1.unwrap_or_default())
                }
                ContentOrigin::Added { .. } => {
                    let Some(file) = added.files.iter().find(|file| file.is_at(&entry.path)) else {
                        continue;
                    };
                    (file.file_id(), file.sha1.to_string())
                }
                ContentOrigin::ByHand => continue,
            };
            installed.push((
                entry.path.clone(),
                InstalledContent {
                    project_id,
                    file_id,
                    sha1,
                    kind: kind_of(entry.folder),
                },
            ));
        }
        if installed.is_empty() {
            return Ok(ContentUpdates::default());
        }

        let cached = self
            .cache
            .lookup_updates(
                site.clone(),
                &target_key,
                installed.iter().map(|(_, file)| file.clone()).collect(),
            )
            .await
            .unwrap_or_else(|error| {
                log::warn!("the project cache did not answer: {error}");
                Vec::new()
            });
        let mut answers: HashMap<(String, String), Option<NewestFile>> = HashMap::new();
        let now = seconds_now();
        let mut stale = false;
        let mut wanted = Vec::new();
        for (_, file) in &installed {
            let found = cached.iter().find(|update| {
                update.project_id == file.project_id && update.installed_id == file.file_id
            });
            match found {
                None => wanted.push(file.clone()),
                Some(update) => {
                    if now.saturating_sub(update.seen_at) >= PROJECTS_FRESH_FOR_SECS {
                        stale = true;
                        if refresh {
                            wanted.push(file.clone());
                        }
                    }
                    answers.insert(
                        (file.project_id.clone(), file.file_id.clone()),
                        update.newest.clone(),
                    );
                }
            }
        }
        if !wanted.is_empty() {
            match source.newest(&wanted, &target).await {
                Ok(newest) => {
                    let mut by_installed: HashMap<(String, String), NewestFile> = newest
                        .into_iter()
                        .map(|newest| {
                            let key = (newest.project_id.clone(), newest.installed_id.clone());
                            (key, newest)
                        })
                        .collect();
                    let mut learned = Vec::new();
                    for file in wanted {
                        let key = (file.project_id.clone(), file.file_id.clone());
                        let newest = by_installed
                            .remove(&key)
                            .filter(|newest| newest.file_id != file.file_id);
                        answers.insert(key, newest.clone());
                        learned.push((file, newest));
                    }
                    self.cache
                        .remember_updates(site, &target_key, learned)
                        .await;
                    if refresh {
                        stale = false;
                    }
                }
                Err(error) => {
                    log::warn!(
                        "{} did not say which files have a newer one: {}",
                        site.name(),
                        with_causes(&error)
                    );
                    stale = true;
                }
            }
        }
        let updates = installed
            .into_iter()
            .filter_map(|(path, file)| {
                let newest = answers
                    .get(&(file.project_id.clone(), file.file_id.clone()))?
                    .clone()?;
                Some(ContentUpdate { path, newest })
            })
            .collect();
        Ok(ContentUpdates { updates, stale })
    }
}

#[cfg(test)]
pub(crate) mod tests;
