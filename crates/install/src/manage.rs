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
pub(crate) mod tests {
    use std::sync::Mutex;

    use launcher_api::{
        ContentCategory, ContentDependency, ContentDownload, ContentFiles, ContentQuery,
        ContentSearch, LatestFile, PackFileSource, Pagination, ReleaseType,
    };
    use launcher_content::{ContentError, HashedFile, IdentifiedFile, PackFit, ProjectDetails};

    use super::*;
    use crate::{
        content::{ContentItem, Identified, UNKNOWN_FOR_SECS},
        hash::Sha1,
        installer::tests::{custom_installer, installer, pack, pack_file_installer, pack_of},
        pack::tests::{Listed, MODS},
        testing::{archive_of, Site},
    };

    /// Stands in for a content site: answers the projects and files it was given, newest file first per project, matches a hashed file by the SHA-1 of a file it was given, and notes what it was asked.
    pub(crate) struct FakeContent {
        site: ProjectSource,
        projects: Vec<Project>,
        files: Vec<ContentFile>,
        down: bool,
        asked: Mutex<Vec<String>>,
    }

    impl FakeContent {
        pub(crate) fn new(site: ProjectSource) -> Self {
            Self {
                site,
                projects: Vec::new(),
                files: Vec::new(),
                down: false,
                asked: Mutex::default(),
            }
        }

        /// A site that answers nothing but a server error.
        pub(crate) fn down(mut self) -> Self {
            self.down = true;
            self
        }

        pub(crate) fn project(mut self, id: &str, slug: &str, kind: ContentKind) -> Self {
            self.projects.push(Project {
                source: self.site.clone(),
                id: id.into(),
                slug: slug.into(),
                kind,
                name: format!("Project {slug}"),
                summary: None,
                author: Some("author".into()),
                icon_url: None,
                url: format!("https://site.example/{slug}"),
                latest_files: Vec::new(),
            });
            self
        }

        /// Lists the file with `file_id` next to its project for 1.21.1 and `loader`, as a CurseForge project lists its latest files.
        pub(crate) fn latest(
            mut self,
            project_id: &str,
            file_id: &str,
            loader: Option<ContentLoader>,
        ) -> Self {
            let project = self
                .projects
                .iter_mut()
                .find(|project| project.id == project_id)
                .expect("a listed project");
            project.latest_files.push(LatestFile {
                file_id: file_id.into(),
                file_name: format!("{file_id}.jar"),
                game_version: "1.21.1".into(),
                loader,
                release_type: ReleaseType::Release,
            });
            self
        }

        /// A file served by `site` at `/content/<name>`, or by nobody when `contents` is `None`.
        pub(crate) fn file(
            mut self,
            site: &Site,
            project_id: &str,
            id: &str,
            name: &str,
            contents: Option<&[u8]>,
            dependencies: &[(&str, bool)],
        ) -> Self {
            let page = format!("/content/{name}");
            if let Some(contents) = contents {
                site.page(&page, contents);
            }
            let bytes = contents.unwrap_or(b"unserved");
            self.files.push(ContentFile {
                source: self.site.clone(),
                project_id: project_id.into(),
                id: id.into(),
                file_name: name.into(),
                size: bytes.len() as u64,
                sha1: Sha1::of(bytes).to_string(),
                page_url: format!("https://site.example/files/{id}"),
                download: ContentDownload {
                    served_by: match contents {
                        Some(_) => PackFileSource::Curseforge,
                        None => PackFileSource::Manual,
                    },
                    url: contents.map(|_| site.url(&page)),
                },
                display_name: name.into(),
                version: None,
                release_type: ReleaseType::Release,
                published_at: None,
                game_versions: vec!["1.21.1".into()],
                loaders: vec![ContentLoader::Neoforge],
                dependencies: dependencies
                    .iter()
                    .map(|(project_id, required)| ContentDependency {
                        source: self.site.clone(),
                        project_id: (*project_id).into(),
                        required: *required,
                    })
                    .collect(),
                downloads: None,
                changelog: None,
            });
            self
        }

        pub(crate) fn asked(&self) -> Vec<String> {
            self.asked.lock().unwrap().clone()
        }

        fn note(&self, what: String) {
            self.asked.lock().unwrap().push(what);
        }
    }

    fn not_found(site: &ProjectSource) -> ContentError {
        ContentError::NotFound { site: site.clone() }
    }

    impl ContentSource for FakeContent {
        fn site(&self) -> ProjectSource {
            self.site.clone()
        }

        async fn search(&self, query: &ContentQuery) -> Result<ContentSearch, ContentError> {
            let categories = if query.filters.categories.is_empty() {
                String::new()
            } else {
                format!(" in {:?}", query.filters.categories)
            };
            self.note(format!(
                "search {:?} {} for {:?} {:?} page {}{categories}",
                query.text,
                query.kind.name(),
                query.target.minecraft_version,
                query.target.loader,
                query.page.page
            ));
            let projects: Vec<ProjectHit> = self
                .projects
                .iter()
                .filter(|project| project.kind == query.kind)
                .map(|project| ProjectHit {
                    project: project.clone(),
                    downloads: 1000,
                })
                .collect();
            let total = projects.len() as u32;
            Ok(ContentSearch {
                projects,
                pagination: Pagination {
                    page: query.page.page,
                    limit: query.page.limit,
                    total,
                    total_pages: 1,
                },
            })
        }

        async fn search_packs(
            &self,
            query: &ContentQuery,
            fit: &PackFit,
        ) -> Result<ContentSearch, ContentError> {
            self.note(format!("search packs on {} loaders", fit.loaders.len()));
            let query = ContentQuery {
                kind: ContentKind::Modpack,
                ..query.clone()
            };
            self.search(&query).await
        }

        async fn categories(
            &self,
            kind: &ContentKind,
        ) -> Result<Vec<ContentCategory>, ContentError> {
            self.note(format!("categories {}", kind.name()));
            Ok(Vec::new())
        }

        async fn projects(&self, ids: &[&str]) -> Result<Vec<Project>, ContentError> {
            self.note(format!("projects {ids:?}"));
            Ok(ids
                .iter()
                .filter_map(|id| self.projects.iter().find(|project| project.id == *id))
                .cloned()
                .collect())
        }

        async fn project_details(&self, id: &str) -> Result<ProjectDetails, ContentError> {
            let project = self.projects(&[id]).await?.pop();
            project
                .map(ProjectDetails::only)
                .ok_or_else(|| not_found(&self.site))
        }

        async fn files(
            &self,
            project_id: &str,
            _target: &ContentTarget,
            page: ContentPage,
        ) -> Result<ContentFiles, ContentError> {
            self.note(format!("files {project_id}"));
            if !self.projects.iter().any(|project| project.id == project_id) {
                return Err(not_found(&self.site));
            }
            let files: Vec<ContentFile> = self
                .files
                .iter()
                .filter(|file| file.project_id == project_id)
                .take(page.limit as usize)
                .cloned()
                .collect();
            let total = files.len() as u32;
            Ok(ContentFiles {
                files,
                pagination: Pagination {
                    page: 0,
                    limit: page.limit,
                    total,
                    total_pages: 1,
                },
            })
        }

        async fn file(&self, id: &str) -> Result<ContentFile, ContentError> {
            self.note(format!("file {id}"));
            self.files
                .iter()
                .find(|file| file.id == id)
                .cloned()
                .ok_or_else(|| not_found(&self.site))
        }

        async fn files_by_id(&self, ids: &[&str]) -> Result<Vec<ContentFile>, ContentError> {
            self.note(format!("files by id {ids:?}"));
            if self.down {
                return Err(ContentError::Unavailable {
                    site: self.site.clone(),
                    status: 503,
                });
            }
            Ok(ids
                .iter()
                .filter_map(|id| self.files.iter().find(|file| file.id == *id))
                .cloned()
                .collect())
        }

        async fn changelog(
            &self,
            project_id: &str,
            file_id: &str,
        ) -> Result<Option<String>, ContentError> {
            self.note(format!("changelog {project_id} {file_id}"));
            self.files
                .iter()
                .find(|file| file.id == file_id && file.project_id == project_id)
                .map(|file| file.changelog.clone())
                .ok_or_else(|| not_found(&self.site))
        }

        async fn newest(
            &self,
            installed: &[InstalledContent],
            _target: &ContentTarget,
        ) -> Result<Vec<NewestFile>, ContentError> {
            self.note(format!("newest {}", installed.len()));
            if self.down {
                return Err(ContentError::Unavailable {
                    site: self.site.clone(),
                    status: 503,
                });
            }
            Ok(installed
                .iter()
                .filter_map(|file| {
                    let newest = self
                        .files
                        .iter()
                        .find(|candidate| candidate.project_id == file.project_id)?;
                    (newest.id != file.file_id).then(|| NewestFile {
                        project_id: file.project_id.clone(),
                        installed_id: file.file_id.clone(),
                        file_id: newest.id.clone(),
                        file_name: newest.file_name.clone(),
                        version: None,
                    })
                })
                .collect())
        }

        async fn identify(
            &self,
            files: &[HashedFile],
        ) -> Result<Vec<IdentifiedFile>, ContentError> {
            self.note(format!("identify {}", files.len()));
            if self.down {
                return Err(ContentError::Unavailable {
                    site: self.site.clone(),
                    status: 503,
                });
            }
            Ok(files
                .iter()
                .filter_map(|hashed| {
                    let file = self.files.iter().find(|file| file.sha1 == hashed.sha1)?;
                    let project = self
                        .projects
                        .iter()
                        .find(|project| project.id == file.project_id)?;
                    Some(IdentifiedFile {
                        sha1: hashed.sha1.clone(),
                        project: project.clone(),
                        file: file.clone(),
                        version: Some(format!("v-{}", file.id)),
                    })
                })
                .collect())
        }
    }

    #[tokio::test]
    async fn fabric_and_quilt_instances_ask_for_mods_of_their_loader() {
        for (test, loader, asked) in [
            (
                "manage-custom-fabric",
                "fabric-0.16.5",
                ContentLoader::Fabric,
            ),
            ("manage-custom-quilt", "quilt-0.29.2", ContentLoader::Quilt),
        ] {
            let (installer, site, _root, _) = custom_installer(test, "1.21.1", Some(loader)).await;
            let modrinth = FakeContent::new(ProjectSource::Modrinth)
                .project("sodium", "sodium", ContentKind::Mod)
                .file(
                    &site,
                    "sodium",
                    "sodium-v1",
                    "sodium.jar",
                    Some(b"sodium"),
                    &[],
                );
            let page = ContentPage { page: 0, limit: 20 };

            let mods = installer
                .content_search(
                    &modrinth,
                    ContentKind::Mod,
                    "",
                    ContentFilters::default(),
                    page,
                )
                .await
                .unwrap();

            assert_eq!(
                mods.target,
                ContentTarget {
                    minecraft_version: Some("1.21.1".into()),
                    loader: Some(asked),
                }
            );
        }
    }

    #[tokio::test]
    async fn a_custom_instance_takes_content_for_its_minecraft_version_without_a_pack() {
        let (installer, site, _root, _) = custom_installer("manage-custom", "1.21.1", None).await;
        let modrinth = FakeContent::new(ProjectSource::Modrinth)
            .project("sodium", "sodium", ContentKind::Mod)
            .project("faithful", "faithful", ContentKind::Resourcepack)
            .file(
                &site,
                "sodium",
                "sodium-v1",
                "sodium.jar",
                Some(b"sodium"),
                &[],
            )
            .file(
                &site,
                "faithful",
                "faithful-v1",
                "faithful.zip",
                Some(b"faithful"),
                &[],
            );
        let page = ContentPage { page: 0, limit: 20 };

        let mods = installer
            .content_search(
                &modrinth,
                ContentKind::Mod,
                "",
                ContentFilters::default(),
                page,
            )
            .await;
        assert!(
            matches!(mods, Err(InstallError::NoLoader)),
            "plain Minecraft loads no mods"
        );
        assert!(matches!(
            installer.content_plan_newest(&modrinth, "sodium").await,
            Err(InstallError::NoLoader)
        ));
        assert!(matches!(
            installer.content_plan(&modrinth, "sodium-v1").await,
            Err(InstallError::NoLoader)
        ));
        assert!(modrinth
            .asked()
            .iter()
            .all(|asked| !asked.starts_with("search")));

        let packs = installer
            .content_search(
                &modrinth,
                ContentKind::Resourcepack,
                "",
                ContentFilters::default(),
                page,
            )
            .await
            .unwrap();
        assert_eq!(packs.projects.len(), 1);
        assert_eq!(
            packs.target,
            ContentTarget {
                minecraft_version: Some("1.21.1".into()),
                loader: None,
            }
        );
        assert_eq!(packs.projects[0].installed, None);

        installer
            .content_install(&modrinth, "faithful-v1", &[])
            .await
            .unwrap();
        let versions = installer
            .content_versions(&modrinth, "faithful", page)
            .await
            .unwrap();
        assert_eq!(versions.installed.as_deref(), Some("faithful-v1"));
        assert_eq!(versions.target.minecraft_version.as_deref(), Some("1.21.1"));
        let updates = installer.content_updates(&modrinth, false).await.unwrap();
        assert!(updates.updates.is_empty());
        assert!(installer.record().await.unwrap().is_none());
    }

    #[tokio::test]
    async fn the_versions_of_a_project_fit_the_modpack_and_name_the_file_the_instance_holds() {
        let (installer, site, _root, _) = installer("manage-versions").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("1011", "create", ContentKind::Mod)
            .project("2020", "textures", ContentKind::Resourcepack)
            .file(
                &site,
                "1011",
                "7000",
                "create-7.jar",
                Some(b"create seven"),
                &[],
            )
            .file(&site, "1011", "11", "create.jar", Some(b"create mod"), &[])
            .file(&site, "2020", "500", "textures.zip", Some(b"zip"), &[]);
        let page = ContentPage { page: 0, limit: 20 };

        let versions = installer
            .content_versions(&curseforge, "1011", page)
            .await
            .unwrap();

        let ids: Vec<&str> = versions.files.iter().map(|file| file.id.as_str()).collect();
        assert_eq!(ids, ["7000", "11"]);
        assert_eq!(versions.installed.as_deref(), Some("11"));
        assert_eq!(
            versions.target,
            ContentTarget {
                minecraft_version: Some("1.21.1".into()),
                loader: Some(ContentLoader::Neoforge),
            }
        );
        assert_eq!(versions.pagination.total, 2);

        let textures = installer
            .content_versions(&curseforge, "2020", page)
            .await
            .unwrap();
        assert_eq!(textures.installed, None);
        assert_eq!(
            textures.target.loader, None,
            "a resource pack has no loader"
        );

        let missing = installer
            .content_versions(&curseforge, "9", page)
            .await
            .unwrap_err();
        assert!(matches!(missing, InstallError::ContentNotFound(_)));

        installer
            .content_install(&curseforge, "7000", &[])
            .await
            .unwrap();
        let versions = installer
            .content_versions(&curseforge, "1011", page)
            .await
            .unwrap();
        assert_eq!(
            versions.installed.as_deref(),
            Some("7000"),
            "the file in the pack's place counts as the installed one"
        );

        let details = installer
            .content_details(&curseforge, "1011")
            .await
            .unwrap();
        assert_eq!(details.project.name, "Project create");
        let cached = installer
            .cache
            .lookup(vec![(ProjectSource::Curseforge, "1011".into())])
            .await
            .unwrap();
        assert_eq!(cached[0].project.name, "Project create");
    }

    fn jar(mod_id: &str) -> Vec<u8> {
        let toml = format!(
            "modLoader = \"javafml\"\nloaderVersion = \"[4,)\"\n[[mods]]\nmodId = \"{mod_id}\"\nversion = \"1.0\"\n"
        );
        archive_of(&[("META-INF/neoforge.mods.toml", toml.as_bytes())])
    }

    fn names(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    async fn added_record(instance: &Path) -> Added {
        content::added(instance).await.unwrap()
    }

    async fn paths_and_origins(installer: &Installer) -> Vec<(String, bool, String)> {
        let (record, added) = installer.record_and_added().await.unwrap();
        let entries = installer.entries(record.as_ref(), &added).await.unwrap();
        entries
            .iter()
            .map(|entry| {
                let origin = match &entry.origin {
                    ContentOrigin::Pack { replaced_by, .. } => match replaced_by {
                        Some(id) => format!("pack replaced by {id}"),
                        None => "pack".to_owned(),
                    },
                    ContentOrigin::Added { .. } => "added".to_owned(),
                    ContentOrigin::ByHand => "by hand".to_owned(),
                };
                (entry.path.clone(), entry.enabled, origin)
            })
            .collect()
    }

    #[tokio::test]
    async fn a_switched_pack_file_keeps_its_state_through_the_check_and_an_update_and_repair_resets_it(
    ) {
        let (installer, site, root, _) = installer("manage-switch").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        let mods = instance.join("mods");

        installer
            .content_switch("mods/create.jar", false)
            .await
            .unwrap();
        installer
            .content_switch("mods/optional.jar.disabled", true)
            .await
            .unwrap();

        assert_eq!(names(&mods), ["create.jar.disabled", "optional.jar"]);
        let added = added_record(&instance).await;
        assert_eq!(added.choices.len(), 2);
        let create = (ProjectSource::Curseforge, "1011".to_owned());
        assert_eq!(
            added.choice_for(Some(&create), 11).unwrap().enabled,
            Some(false)
        );
        let missing = installer.content_switch("mods/gone.jar", true).await;
        assert!(matches!(missing, Err(InstallError::ContentMissing)));
        let outside = installer.content_switch("config/x.toml", false).await;
        assert!(matches!(outside, Err(InstallError::ContentMissing)));
        installer
            .content_switch("mods/create.jar.disabled", false)
            .await
            .unwrap();
        assert_eq!(names(&mods), ["create.jar.disabled", "optional.jar"]);

        installer.install(&source).await.unwrap();
        assert_eq!(names(&mods), ["create.jar.disabled", "optional.jar"]);
        let record = pack::record(&instance).await.unwrap().unwrap();
        assert!(record
            .files
            .iter()
            .any(|file| file.file_id == Some(11) && file.file.path == "mods/create.jar.disabled"));
        assert!(record
            .files
            .iter()
            .any(|file| file.file_id == Some(12) && file.file.path == "mods/optional.jar"));

        let newer = [
            Listed::new(21, "create-2.jar", b"create mod two"),
            MODS[1],
            MODS[2],
            MODS[3],
        ];
        let mut newer = pack_of(&site, &newer, "1.3.4");
        for file in &mut newer.files {
            if file.file_id == 21 {
                file.project_id = 1011;
                if let Some(project) = &mut file.project {
                    project.id = "1011".into();
                }
            }
        }
        installer.install(&newer).await.unwrap();
        assert_eq!(names(&mods), ["create-2.jar.disabled", "optional.jar"]);
        assert_eq!(added_record(&instance).await.choices.len(), 2);

        installer.repair(&newer).await.unwrap();
        assert_eq!(names(&mods), ["create-2.jar", "optional.jar.disabled"]);
        assert_eq!(added_record(&instance).await, Added::default());
        assert!(!instance.join("added.json").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_deleted_pack_file_stays_deleted_through_the_check_and_an_update_and_repair_brings_it_back(
    ) {
        let (installer, site, root, _) = installer("manage-remove-pack").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        let mods = instance.join("mods");
        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("1099", "addon", ContentKind::Mod)
            .file(&site, "1099", "9000", "addon.jar", Some(&jar("addon")), &[]);
        installer
            .content_install(&curseforge, "9000", &[])
            .await
            .unwrap();

        installer
            .content_remove(&[
                "mods/create.jar".to_owned(),
                "shaderpacks/shader.zip".to_owned(),
            ])
            .await
            .unwrap();
        assert_eq!(names(&mods), ["addon.jar", "optional.jar.disabled"]);
        assert!(!instance.join("shaderpacks/shader.zip").exists());
        let added = added_record(&instance).await;
        let create = (ProjectSource::Curseforge, "1011".to_owned());
        assert_eq!(added.choices.len(), 2);
        assert!(added.choice_for(Some(&create), 11).unwrap().removed);
        let record = pack::record(&instance).await.unwrap().unwrap();
        assert!(record
            .files
            .iter()
            .all(|file| file.file_id != Some(11) && file.file_id != Some(14)));
        assert!(record.intact(&instance).await);
        let listed = paths_and_origins(&installer).await;
        assert!(listed
            .iter()
            .all(|(path, _, _)| path != "mods/create.jar" && path != "shaderpacks/shader.zip"));

        std::fs::remove_file(instance.join("resourcepacks/faithful.zip")).unwrap();
        installer.install(&source).await.unwrap();
        assert!(instance.join("resourcepacks/faithful.zip").exists());
        assert_eq!(names(&mods), ["addon.jar", "optional.jar.disabled"]);
        assert!(!instance.join("shaderpacks/shader.zip").exists());

        let newer = [
            Listed::new(21, "create-2.jar", b"create mod two"),
            MODS[1],
            MODS[2],
            MODS[3],
        ];
        let mut newer = pack_of(&site, &newer, "1.3.4");
        for file in &mut newer.files {
            if file.file_id == 21 {
                file.project_id = 1011;
                if let Some(project) = &mut file.project {
                    project.id = "1011".into();
                }
            }
        }
        installer.install(&newer).await.unwrap();
        assert_eq!(names(&mods), ["addon.jar", "optional.jar.disabled"]);
        assert!(!instance.join("shaderpacks/shader.zip").exists());
        assert_eq!(added_record(&instance).await.choices.len(), 2);

        installer.repair(&newer).await.unwrap();
        assert_eq!(
            names(&mods),
            ["addon.jar", "create-2.jar", "optional.jar.disabled"]
        );
        assert!(instance.join("shaderpacks/shader.zip").exists());
        let added = added_record(&instance).await;
        assert!(added.choices.is_empty());
        assert_eq!(added.files.len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn the_jars_that_cannot_run_without_a_jar_are_named_before_it_is_deleted() {
        let (installer, site, root, _) = installer("manage-remove-needed").await;
        installer.install(&pack(&site)).await.unwrap();
        let mods = root.join("instances/dev/mods");
        let requiring_create = |mod_id: &str| {
            let toml = format!(
                "modLoader = \"javafml\"\nloaderVersion = \"[4,)\"\n[[mods]]\nmodId = \"{mod_id}\"\n[[dependencies.{mod_id}]]\nmodId = \"create\"\ntype = \"required\"\n"
            );
            archive_of(&[("META-INF/neoforge.mods.toml", toml.as_bytes())])
        };
        std::fs::write(mods.join("create.jar"), jar("create")).unwrap();
        std::fs::write(mods.join("gears.jar"), requiring_create("gears")).unwrap();
        std::fs::write(mods.join("spare.jar.disabled"), requiring_create("spare")).unwrap();
        std::fs::write(mods.join("alone.jar"), jar("alone")).unwrap();

        let of_pack = installer
            .content_remove_plan("mods/create.jar")
            .await
            .unwrap();
        assert_eq!(
            of_pack.needed_by,
            ["mods/gears.jar"],
            "a jar that is switched off needs nothing"
        );
        assert!(of_pack.only_needed.is_empty());
        for path in ["mods/gears.jar", "mods/alone.jar", "shaderpacks/shader.zip"] {
            assert_eq!(
                installer.content_remove_plan(path).await.unwrap(),
                RemovePlan::default()
            );
        }

        installer
            .content_switch("mods/create.jar", false)
            .await
            .unwrap();
        assert_eq!(
            installer
                .content_remove_plan("mods/create.jar.disabled")
                .await
                .unwrap(),
            RemovePlan::default(),
            "nothing runs with a jar that is switched off, so deleting it takes nothing away"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn deleting_one_of_two_pack_files_of_a_project_leaves_the_other() {
        let (installer, site, root, _) = installer("manage-remove-twin").await;
        let listed = [
            MODS[0],
            Listed::new(15, "create-extras.jar", b"create extras"),
            MODS[2],
            MODS[3],
        ];
        let mut source = pack_of(&site, &listed, "1.3.3");
        for file in &mut source.files {
            if file.file_id == 15 {
                file.project_id = 1011;
                if let Some(project) = &mut file.project {
                    project.id = "1011".into();
                }
            }
        }
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        let mods = instance.join("mods");
        assert_eq!(names(&mods), ["create-extras.jar", "create.jar"]);

        installer
            .content_remove(&["mods/create.jar".to_owned()])
            .await
            .unwrap();
        let added = added_record(&instance).await;
        assert_eq!(added.choices.len(), 1);
        assert_eq!(added.choices[0].of, content::ChoiceOf::File { file_id: 11 });
        assert!(added.choices[0].removed);

        std::fs::remove_file(instance.join("resourcepacks/faithful.zip")).unwrap();
        installer.install(&source).await.unwrap();
        assert!(instance.join("resourcepacks/faithful.zip").exists());
        assert_eq!(names(&mods), ["create-extras.jar"]);
        let record = pack::record(&instance).await.unwrap().unwrap();
        assert!(record.files.iter().any(|file| file.file_id == Some(15)));
        assert!(record.files.iter().all(|file| file.file_id != Some(11)));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_switch_finds_its_file_by_the_name_from_before_an_earlier_switch() {
        let (installer, site, root, _) = installer("manage-switch-twice").await;
        installer.install(&pack(&site)).await.unwrap();
        let mods = root.join("instances/dev/mods");

        installer
            .content_switch("mods/create.jar", false)
            .await
            .unwrap();
        assert_eq!(
            names(&mods),
            ["create.jar.disabled", "optional.jar.disabled"]
        );
        installer
            .content_switch("mods/create.jar", true)
            .await
            .unwrap();
        assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);
        installer
            .content_switch("mods/optional.jar", true)
            .await
            .unwrap();
        assert_eq!(names(&mods), ["create.jar", "optional.jar"]);
        installer
            .content_switch("mods/optional.jar.disabled", false)
            .await
            .unwrap();
        assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);

        let missing = installer.content_switch("mods/gone.jar", true).await;
        assert!(matches!(missing, Err(InstallError::ContentMissing)));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_search_marks_what_the_instance_holds_and_a_project_plans_its_newest_fitting_file() {
        let (installer, site, _root, _) = installer("manage-search").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let modrinth = FakeContent::new(ProjectSource::Modrinth)
            .project("sodium", "sodium", ContentKind::Mod)
            .project("create-m", "create", ContentKind::Mod)
            .project("lithium", "lithium", ContentKind::Mod)
            .project("nofile", "nofile", ContentKind::Mod)
            .project("textures", "textures", ContentKind::Resourcepack)
            .project("prickle", "prickle", ContentKind::Mod)
            .project("iris", "iris", ContentKind::Mod)
            .file(
                &site,
                "sodium",
                "sodium-v2",
                "sodium-2.jar",
                Some(&jar("sodium")),
                &[("lithium", true), ("prickle", true), ("iris", false)],
            )
            .file(
                &site,
                "prickle",
                "prickle-v1",
                "prickle.jar",
                Some(&jar("prickle")),
                &[],
            )
            .file(
                &site,
                "iris",
                "iris-v1",
                "iris.jar",
                Some(&jar("iris")),
                &[],
            )
            .file(
                &site,
                "sodium",
                "sodium-v1",
                "sodium-1.jar",
                Some(&jar("sodium")),
                &[],
            )
            .file(
                &site,
                "lithium",
                "lithium-v1",
                "lithium.jar",
                Some(&jar("lithium")),
                &[],
            );
        installer
            .content_install(&modrinth, "lithium-v1", &[])
            .await
            .unwrap();

        let page = ContentPage { page: 0, limit: 20 };
        let mods = installer
            .content_search(
                &modrinth,
                ContentKind::Mod,
                "",
                ContentFilters::default(),
                page,
            )
            .await
            .unwrap();

        let marks: Vec<(String, Option<(String, bool)>)> = mods
            .projects
            .iter()
            .map(|hit| {
                (
                    hit.hit.project.id.clone(),
                    hit.installed
                        .as_ref()
                        .map(|installed| (installed.path.clone(), installed.custom)),
                )
            })
            .collect();
        assert_eq!(
            marks,
            [
                ("sodium".to_owned(), None),
                (
                    "create-m".to_owned(),
                    Some(("mods/create.jar".to_owned(), false))
                ),
                (
                    "lithium".to_owned(),
                    Some(("mods/lithium.jar".to_owned(), true))
                ),
                ("nofile".to_owned(), None),
                ("prickle".to_owned(), None),
                ("iris".to_owned(), None),
            ]
        );
        assert_eq!(mods.pagination.total, 6);
        assert_eq!(
            installer
                .content_count(&modrinth, ContentKind::Mod, "", ContentFilters::default())
                .await
                .unwrap(),
            6
        );
        assert_eq!(mods.target.minecraft_version.as_deref(), Some("1.21.1"));
        assert_eq!(mods.target.loader, Some(ContentLoader::Neoforge));

        let packs = installer
            .content_search(
                &modrinth,
                ContentKind::Resourcepack,
                "faith",
                ContentFilters {
                    categories: vec!["vanilla-like".into()],
                    ..ContentFilters::default()
                },
                page,
            )
            .await
            .unwrap();
        assert_eq!(packs.projects.len(), 1);
        assert_eq!(packs.target.loader, None, "only a mod needs the loader");
        assert_eq!(
            modrinth.asked().last().unwrap(),
            "search \"faith\" resourcepack for Some(\"1.21.1\") None page 0 in [\"vanilla-like\"]"
        );

        let plan = installer
            .content_plan_newest(&modrinth, "sodium")
            .await
            .unwrap();
        assert_eq!(plan.file.id, "sodium-v2", "the newest file is planned");
        assert_eq!(plan.project.id, "sodium");
        let unfit = installer.content_plan_newest(&modrinth, "nofile").await;
        assert!(matches!(unfit, Err(InstallError::ContentUnfit(name)) if name == "Project nofile"));
        let missing = installer.content_plan_newest(&modrinth, "none").await;
        assert!(matches!(
            missing,
            Err(InstallError::ContentNotFound(ProjectSource::Modrinth))
        ));

        let updated = installer
            .content_update(&modrinth, "sodium-v2")
            .await
            .unwrap();
        assert_eq!(
            updated.installed,
            ["mods/sodium-2.jar", "mods/prickle.jar"],
            "the required dependency that is missing comes along; the present one and the optional one do not"
        );
        assert!(updated.skipped.is_empty());
    }

    #[tokio::test]
    async fn a_plan_tells_what_is_present_and_the_install_brings_the_chosen_dependencies_and_their_records(
    ) {
        let (installer, site, root, _) = installer("manage-add").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        let modrinth = FakeContent::new(ProjectSource::Modrinth)
            .project("sodium", "sodium", ContentKind::Mod)
            .project("lithium", "lithium", ContentKind::Mod)
            .project("iris", "iris", ContentKind::Mod)
            .project("create-m", "create", ContentKind::Mod)
            .project("blocked", "blocked", ContentKind::Mod)
            .project("unfit", "unfit", ContentKind::Mod)
            .project("twin", "twin", ContentKind::Mod)
            .project(
                "pack-kind",
                "a-modpack",
                ContentKind::Other("modpack".into()),
            )
            .file(
                &site,
                "sodium",
                "sodium-v1",
                "sodium.jar",
                Some(&jar("sodium")),
                &[
                    ("lithium", true),
                    ("iris", false),
                    ("create-m", true),
                    ("blocked", true),
                    ("unfit", true),
                    ("nowhere", true),
                ],
            )
            .file(
                &site,
                "lithium",
                "lithium-v1",
                "lithium.jar",
                Some(&jar("lithium")),
                &[("iris", true)],
            )
            .file(
                &site,
                "iris",
                "iris-v1",
                "iris.jar",
                Some(&jar("iris")),
                &[],
            )
            .file(&site, "blocked", "blocked-v1", "blocked.jar", None, &[])
            .file(
                &site,
                "twin",
                "twin-v1",
                "twin.jar",
                Some(&jar("lithium")),
                &[],
            )
            .file(
                &site,
                "pack-kind",
                "pack-v1",
                "pack.mrpack",
                Some(b"zip"),
                &[],
            );

        let plan = installer
            .content_plan(&modrinth, "sodium-v1")
            .await
            .unwrap();

        assert_eq!(plan.folder, PackFolder::Mods);
        assert_eq!(plan.replaces, None);
        let states: Vec<(String, bool, String)> = plan
            .dependencies
            .iter()
            .map(|dependency| {
                let state = match &dependency.state {
                    DependencyState::Install { file } => format!("install {}", file.id),
                    DependencyState::Present { path } => format!("present {path}"),
                    DependencyState::Manual { file_name, .. } => format!("manual {file_name}"),
                    DependencyState::Unfit => "unfit".to_owned(),
                };
                (dependency.project_id.clone(), dependency.required, state)
            })
            .collect();
        let expected = [
            ("lithium", true, "install lithium-v1"),
            ("iris", false, "install iris-v1"),
            ("create-m", true, "present mods/create.jar"),
            ("blocked", true, "manual blocked.jar"),
            ("unfit", true, "unfit"),
            ("nowhere", true, "unfit"),
        ];
        let expected: Vec<(String, bool, String)> = expected
            .iter()
            .map(|(id, required, state)| (id.to_string(), *required, state.to_string()))
            .collect();
        assert_eq!(states, expected);
        assert!(plan.dependencies[2].project.is_some());
        assert!(plan.dependencies[5].project.is_none());
        let iris = &plan.dependencies[1];
        assert!(
            !iris.required,
            "iris is wanted by lithium, which brings it as optional for sodium"
        );
        let unfit = installer.content_plan(&modrinth, "pack-v1").await;
        assert!(
            matches!(unfit, Err(InstallError::ContentUnfit(name)) if name == "Project a-modpack")
        );
        let missing = installer.content_plan(&modrinth, "none").await;
        assert!(matches!(
            missing,
            Err(InstallError::ContentNotFound(ProjectSource::Modrinth))
        ));

        let installed = installer
            .content_install(&modrinth, "sodium-v1", &["lithium".to_owned()])
            .await
            .unwrap();

        assert_eq!(installed.installed, ["mods/sodium.jar", "mods/lithium.jar"]);
        assert!(installed.skipped.is_empty());
        assert!(!instance.join(CONTENT_STAGING_DIR).exists());
        let downloaded: Vec<_> = installer
            .history
            .entries()
            .await
            .unwrap()
            .into_iter()
            .filter(|entry| entry.item.kind == crate::history::DownloadKind::Mod)
            .map(|entry| (entry.item.name, entry.item.file, entry.item.action))
            .collect();
        assert_eq!(
            downloaded,
            [
                (
                    "Project sodium".to_owned(),
                    "sodium.jar".to_owned(),
                    DownloadAction::Install
                ),
                (
                    "Project lithium".to_owned(),
                    "lithium.jar".to_owned(),
                    DownloadAction::Install
                ),
            ]
        );
        let added = added_record(&instance).await;
        assert_eq!(added.files.len(), 2);
        assert_eq!(added.files[0].path, "mods/sodium.jar");
        assert_eq!(added.files[0].dependencies.len(), 6);
        assert_eq!(added.files[1].path, "mods/lithium.jar");
        assert_eq!(
            added.files[1].source,
            AddedSource::Modrinth {
                project_id: "lithium".into(),
                version_id: "lithium-v1".into()
            }
        );
        let listed = paths_and_origins(&installer).await;
        assert!(listed.contains(&("mods/sodium.jar".into(), true, "added".into())));
        assert!(listed.contains(&("mods/lithium.jar".into(), true, "added".into())));
        assert!(!listed.iter().any(|(path, _, _)| path == "mods/iris.jar"));
        let edges = installer
            .cache
            .lookup_dependencies(ProjectSource::Modrinth, "sodium-v1")
            .await
            .unwrap();
        assert_eq!(edges.len(), 6);
        let cached = installer
            .cache
            .lookup(vec![(ProjectSource::Modrinth, "lithium".into())])
            .await
            .unwrap();
        assert_eq!(cached.len(), 1);

        let again = installer
            .content_plan(&modrinth, "sodium-v1")
            .await
            .unwrap();
        assert_eq!(again.replaces.as_deref(), Some("mods/sodium.jar"));
        assert!(matches!(
            &again.dependencies[0].state,
            DependencyState::Present { path } if path == "mods/lithium.jar"
        ));

        let installed = installer
            .content_install(&modrinth, "twin-v1", &[])
            .await
            .unwrap();
        assert!(installed.installed.is_empty());
        assert_eq!(installed.skipped, ["twin.jar"]);
        assert!(!instance.join("mods/twin.jar").exists());
        assert_eq!(added_record(&instance).await.files.len(), 2);
        let downloaded = installer.history.entries().await.unwrap();
        assert!(
            !downloaded.iter().any(|entry| entry.item.file == "twin.jar"),
            "a file that was left out is no download"
        );

        let refused = installer
            .content_install(&modrinth, "blocked-v1", &[])
            .await;
        assert!(matches!(
            refused,
            Err(InstallError::ContentManual { name, page_url }) if name == "blocked.jar" && page_url.ends_with("/blocked-v1")
        ));

        installer
            .content_install(&modrinth, "iris-v1", &[])
            .await
            .unwrap();
        let remove = installer
            .content_remove_plan("mods/lithium.jar")
            .await
            .unwrap();
        assert_eq!(remove.needed_by, ["mods/sodium.jar"]);
        assert_eq!(remove.only_needed, ["mods/iris.jar"]);
        let remove = installer
            .content_remove_plan("mods/sodium.jar")
            .await
            .unwrap();
        assert!(remove.needed_by.is_empty());
        assert_eq!(remove.only_needed, ["mods/lithium.jar"]);
        let remove = installer
            .content_remove_plan("mods/iris.jar")
            .await
            .unwrap();
        assert_eq!(
            remove.needed_by,
            ["mods/lithium.jar"],
            "sodium only works with iris, it does not need it"
        );
        assert!(remove.only_needed.is_empty());
        assert_eq!(
            installer
                .content_remove_plan("mods/create.jar")
                .await
                .unwrap(),
            RemovePlan::default()
        );
        let missing = installer
            .content_remove(&["mods/sodium.jar".to_owned(), "mods/gone.jar".to_owned()])
            .await;
        assert!(matches!(missing, Err(InstallError::ContentMissing)));
        assert!(instance.join("mods/sodium.jar").exists());

        installer
            .content_switch("mods/lithium.jar", false)
            .await
            .unwrap();
        installer
            .content_remove(&[
                "mods/sodium.jar".to_owned(),
                "mods/lithium.jar.disabled".to_owned(),
                "mods/iris.jar".to_owned(),
            ])
            .await
            .unwrap();
        assert!(!instance.join("mods/sodium.jar").exists());
        assert!(!instance.join("mods/lithium.jar.disabled").exists());
        assert!(!instance.join("added.json").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn dependencies_a_project_lists_next_to_itself_are_read_in_one_request() {
        let (installer, site, _, _) = installer("manage-add-listed").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("1", "sodium", ContentKind::Mod)
            .project("2", "lithium", ContentKind::Mod)
            .project("3", "iris", ContentKind::Mod)
            .project("4", "architectury", ContentKind::Mod)
            .project("5", "unlisted", ContentKind::Mod)
            .project("6", "flywheel", ContentKind::Mod)
            .project("7", "jade", ContentKind::Mod)
            .project("1011", "create", ContentKind::Mod)
            .latest("2", "19", Some(ContentLoader::Neoforge))
            .latest("2", "20", Some(ContentLoader::Neoforge))
            .latest("3", "30", Some(ContentLoader::Neoforge))
            .latest("4", "40", Some(ContentLoader::Fabric))
            .latest("6", "60", Some(ContentLoader::Neoforge))
            .latest("7", "70", Some(ContentLoader::Neoforge))
            .latest("1011", "99", Some(ContentLoader::Neoforge))
            .file(
                &site,
                "1",
                "10",
                "sodium.jar",
                Some(&jar("sodium")),
                &[
                    ("2", true),
                    ("3", false),
                    ("4", true),
                    ("5", true),
                    ("7", true),
                    ("1011", true),
                ],
            )
            .file(
                &site,
                "2",
                "20",
                "lithium.jar",
                Some(&jar("lithium")),
                &[("3", true)],
            )
            .file(
                &site,
                "2",
                "19",
                "lithium-old.jar",
                Some(&jar("lithium-old")),
                &[],
            )
            .file(&site, "3", "30", "iris.jar", Some(&jar("iris")), &[])
            .file(
                &site,
                "4",
                "41",
                "architectury.jar",
                Some(&jar("architectury")),
                &[("6", true)],
            )
            .file(
                &site,
                "5",
                "50",
                "unlisted.jar",
                Some(&jar("unlisted")),
                &[],
            )
            .file(
                &site,
                "6",
                "60",
                "flywheel.jar",
                Some(&jar("flywheel")),
                &[],
            )
            .file(&site, "7", "71", "jade.jar", Some(&jar("jade")), &[]);

        let plan = installer.content_plan(&curseforge, "10").await.unwrap();

        let planned = |project_id: &str| {
            plan.dependencies
                .iter()
                .find(|dependency| dependency.project_id == project_id)
                .and_then(|dependency| match &dependency.state {
                    DependencyState::Install { file } => Some(file.id.clone()),
                    _ => None,
                })
        };
        assert_eq!(
            planned("2").as_deref(),
            Some("20"),
            "the newest listed file is taken"
        );
        assert_eq!(planned("3").as_deref(), Some("30"));
        assert_eq!(
            planned("4").as_deref(),
            Some("41"),
            "a project listing nothing for the loader is asked for its files"
        );
        assert_eq!(planned("5").as_deref(), Some("50"));
        assert_eq!(planned("6").as_deref(), Some("60"));
        assert_eq!(
            planned("7").as_deref(),
            Some("71"),
            "a project whose listed file the batch does not return is asked for its files"
        );
        let present = plan
            .dependencies
            .iter()
            .find(|dependency| dependency.project_id == "1011")
            .map(|dependency| matches!(dependency.state, DependencyState::Present { .. }));
        assert_eq!(present, Some(true));
        assert_eq!(
            curseforge.asked(),
            [
                "file 10",
                r#"projects ["1"]"#,
                r#"projects ["2", "3", "4", "5", "7", "1011"]"#,
                r#"files by id ["20", "30", "70"]"#,
                "files 4",
                "files 5",
                "files 7",
                r#"projects ["6"]"#,
                r#"files by id ["60"]"#,
            ],
            "the listed files of a level are read at once, a present one never, the rest one project at a time"
        );
    }

    #[tokio::test]
    async fn a_switched_off_jar_does_not_hide_a_chosen_dependency() {
        let (installer, site, root, _) = installer("manage-add-off").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        std::fs::write(
            instance.join("mods/lithium-by-hand.jar.disabled"),
            jar("lithium"),
        )
        .unwrap();
        let modrinth = FakeContent::new(ProjectSource::Modrinth)
            .project("sodium", "sodium", ContentKind::Mod)
            .project("lithium", "lithium", ContentKind::Mod)
            .file(
                &site,
                "sodium",
                "sodium-v1",
                "sodium.jar",
                Some(&jar("sodium")),
                &[("lithium", true)],
            )
            .file(
                &site,
                "lithium",
                "lithium-v1",
                "lithium.jar",
                Some(&jar("lithium")),
                &[],
            );

        let plan = installer
            .content_plan(&modrinth, "sodium-v1")
            .await
            .unwrap();
        assert!(matches!(
            &plan.dependencies[0].state,
            DependencyState::Install { file } if file.id == "lithium-v1"
        ));

        let installed = installer
            .content_install(&modrinth, "sodium-v1", &["lithium".to_owned()])
            .await
            .unwrap();
        assert_eq!(installed.installed, ["mods/sodium.jar", "mods/lithium.jar"]);
        assert!(installed.skipped.is_empty());
        assert!(instance.join("mods/lithium.jar").exists());
        assert!(instance.join("mods/lithium-by-hand.jar.disabled").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_jar_is_not_switched_on_while_a_switched_on_jar_carries_its_mod() {
        let (installer, site, root, _) = installer("manage-switch-twin").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        let mods = instance.join("mods");
        std::fs::write(mods.join("lithium.jar"), jar("lithium")).unwrap();
        std::fs::write(mods.join("lithium-twin.jar.disabled"), jar("lithium")).unwrap();

        let refused = installer
            .content_switch("mods/lithium-twin.jar.disabled", true)
            .await;
        assert!(matches!(
            refused,
            Err(InstallError::ContentDuplicateMod { mod_id, path })
                if mod_id == "lithium" && path == "mods/lithium.jar"
        ));
        assert!(mods.join("lithium-twin.jar.disabled").exists());
        assert!(!mods.join("lithium-twin.jar").exists());
        assert!(mods.join("lithium.jar").exists());

        installer
            .content_switch("mods/lithium.jar", false)
            .await
            .unwrap();
        installer
            .content_switch("mods/lithium-twin.jar.disabled", true)
            .await
            .unwrap();
        assert!(mods.join("lithium-twin.jar").exists());
        assert!(mods.join("lithium.jar.disabled").exists());
        installer
            .content_switch("mods/lithium-twin.jar", false)
            .await
            .unwrap();
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_file_no_source_serves_is_looked_for_on_the_other_site_by_its_hash() {
        let (installer, site, root, _) = installer("manage-elsewhere").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("11", "culling", ContentKind::Mod)
            .project("12", "served", ContentKind::Mod)
            .file(&site, "11", "1101", "culling.jar", None, &[])
            .file(&site, "12", "1202", "served-2.jar", None, &[])
            .file(
                &site,
                "12",
                "1201",
                "served-1.jar",
                Some(&jar("served")),
                &[],
            );
        let modrinth = FakeContent::new(ProjectSource::Modrinth)
            .project("culling-m", "culling", ContentKind::Mod)
            .file(
                &site,
                "culling-m",
                "culling-m-v1",
                "culling-m.jar",
                Some(b"unserved"),
                &[],
            );

        let mut blocked = installer.content_plan(&curseforge, "1101").await.unwrap();
        assert_eq!(blocked.file.download.url, None);
        assert_eq!(blocked.elsewhere, None);

        let mut same_site = blocked.clone();
        same_site.look_elsewhere(&curseforge).await;
        assert_eq!(same_site.elsewhere, None);
        assert!(
            !curseforge
                .asked()
                .iter()
                .any(|asked| asked.starts_with("identify")),
            "a site is not asked about its own file"
        );

        let mut unanswered = blocked.clone();
        unanswered
            .look_elsewhere(&FakeContent::new(ProjectSource::Modrinth).down())
            .await;
        assert_eq!(unanswered.elsewhere, None);

        let mut unknown = blocked.clone();
        unknown
            .look_elsewhere(&FakeContent::new(ProjectSource::Modrinth))
            .await;
        assert_eq!(unknown.elsewhere, None);

        blocked.look_elsewhere(&modrinth).await;
        let twin = blocked.elsewhere.expect("the same file on Modrinth");
        assert_eq!(twin.id, "culling-m-v1");
        assert_eq!(twin.source, ProjectSource::Modrinth);
        assert_eq!(twin.sha1, blocked.file.sha1);
        assert_eq!(modrinth.asked(), ["identify 1"]);

        let mut served = installer.content_plan(&curseforge, "1201").await.unwrap();
        served.look_elsewhere(&modrinth).await;
        assert_eq!(served.elsewhere, None);

        installer
            .content_install(&curseforge, "1201", &[])
            .await
            .unwrap();
        let mut update = installer.content_plan(&curseforge, "1202").await.unwrap();
        assert_eq!(update.replaces.as_deref(), Some("mods/served-1.jar"));
        update.look_elsewhere(&modrinth).await;
        assert_eq!(update.elsewhere, None);
        assert_eq!(
            modrinth.asked(),
            ["identify 1"],
            "only a file nothing serves and nothing is replaced by is asked about"
        );

        let installed = installer
            .content_install(&modrinth, &twin.id, &[])
            .await
            .unwrap();
        assert_eq!(installed.installed, ["mods/culling-m.jar"]);
        assert_eq!(
            std::fs::read(instance.join("mods/culling-m.jar")).unwrap(),
            b"unserved"
        );

        let folder = installer
            .content_folder(PackFolder::Shaderpacks)
            .await
            .unwrap();
        assert_eq!(folder, instance.join("shaderpacks"));
        assert!(folder.is_dir());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn an_install_that_cannot_place_every_file_places_none_and_records_nothing() {
        let (installer, site, root, _) = installer("manage-install-conflict").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        std::fs::write(instance.join("mods/lithium.jar"), b"dropped in by hand").unwrap();
        let modrinth = FakeContent::new(ProjectSource::Modrinth)
            .project("sodium", "sodium", ContentKind::Mod)
            .project("lithium", "lithium", ContentKind::Mod)
            .file(
                &site,
                "sodium",
                "sodium-v1",
                "sodium.jar",
                Some(&jar("sodium")),
                &[("lithium", true)],
            )
            .file(
                &site,
                "lithium",
                "lithium-v1",
                "lithium.jar",
                Some(&jar("lithium")),
                &[],
            );

        let refused = installer
            .content_install(&modrinth, "sodium-v1", &["lithium".to_owned()])
            .await;

        assert!(matches!(refused, Err(InstallError::ContentConflict)));
        assert!(!instance.join("mods/sodium.jar").exists());
        assert!(!instance.join(CONTENT_STAGING_DIR).exists());
        assert!(!instance.join("added.json").exists());
        assert_eq!(
            std::fs::read(instance.join("mods/lithium.jar")).unwrap(),
            b"dropped in by hand"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    async fn placing_create_7(
        installer: &Installer,
        site: &Site,
        instance: &Path,
        staged: bool,
    ) -> (Placement, Added, PathBuf) {
        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("1011", "create", ContentKind::Mod)
            .file(
                site,
                "1011",
                "7000",
                "create-7.jar",
                Some(b"create seven"),
                &[],
            );
        let plan = installer.content_plan(&curseforge, "7000").await.unwrap();
        let (record, added) = installer.record_and_added().await.unwrap();
        let entries = installer.entries(record.as_ref(), &added).await.unwrap();
        let replaced = Installer::entry_at(&entries, "mods/create.jar")
            .cloned()
            .unwrap();
        let sha1 = plan.file.sha1.parse().unwrap();
        let staging = instance.join(CONTENT_STAGING_DIR);
        std::fs::create_dir_all(&staging).unwrap();
        if staged {
            std::fs::write(staging.join("create-7.jar"), b"create seven").unwrap();
        }
        let placement = Placement {
            file: plan.file,
            folder: PackFolder::Mods,
            replaced: Some(replaced),
            path: "mods/create-7.jar".to_owned(),
            sha1,
        };
        (placement, added, staging)
    }

    async fn create_in_record(instance: &Path) -> String {
        let record = pack::record(instance).await.unwrap().unwrap();
        record
            .files
            .iter()
            .find(|file| file.file_id == Some(11))
            .unwrap()
            .file
            .path
            .clone()
    }

    #[tokio::test]
    async fn a_file_that_cannot_be_moved_in_leaves_the_one_it_replaces_and_its_record() {
        let (installer, site, root, _) = installer("manage-place-fails").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        let mods = instance.join("mods");
        let before = std::fs::read(mods.join("create.jar")).unwrap();
        let (placement, mut added, staging) =
            placing_create_7(&installer, &site, &instance, false).await;

        let failed = installer.place(&staging, placement, 1, &mut added).await;

        assert!(matches!(failed, Err(InstallError::Disk(_))));
        assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);
        assert_eq!(std::fs::read(mods.join("create.jar")).unwrap(), before);
        assert_eq!(added, Added::default());
        assert_eq!(create_in_record(&instance).await, "mods/create.jar");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_file_whose_predecessor_cannot_be_removed_is_taken_back_out() {
        let (installer, site, root, _) = installer("manage-place-remove-fails").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        let mods = instance.join("mods");
        std::fs::create_dir_all(mods.join("held.jar")).unwrap();
        std::fs::write(mods.join("held.jar/inside"), b"held").unwrap();
        let (mut placement, mut added, staging) =
            placing_create_7(&installer, &site, &instance, true).await;
        placement.replaced.as_mut().unwrap().path = "mods/held.jar".to_owned();

        let failed = installer.place(&staging, placement, 1, &mut added).await;

        assert!(matches!(failed, Err(InstallError::Disk(_))));
        assert_eq!(
            names(&mods),
            ["create.jar", "held.jar", "optional.jar.disabled"]
        );
        assert_eq!(
            std::fs::read(mods.join("held.jar/inside")).unwrap(),
            b"held"
        );
        assert_eq!(added, Added::default());
        assert_eq!(create_in_record(&instance).await, "mods/create.jar");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_pack_file_without_an_id_is_refused_before_the_disk_is_touched() {
        let (installer, site, root, _) = installer("manage-place-pack-file").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        let mods = instance.join("mods");
        let (mut placement, mut added, staging) =
            placing_create_7(&installer, &site, &instance, true).await;
        placement.replaced.as_mut().unwrap().origin = ContentOrigin::Pack {
            file_id: None,
            project_id: None,
            source: None,
            replaced_by: None,
            matched: None,
        };

        let refused = installer.place(&staging, placement, 1, &mut added).await;

        assert!(matches!(refused, Err(InstallError::PackFile(name)) if name == "create-7.jar"));
        assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);
        assert!(staging.join("create-7.jar").exists());
        assert_eq!(added, Added::default());
        assert_eq!(create_in_record(&instance).await, "mods/create.jar");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_site_that_does_not_answer_the_update_check_marks_the_answer_stale_instead_of_failing(
    ) {
        let (installer, site, root, _) = installer("manage-updates-site-down").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let down = FakeContent::new(ProjectSource::Curseforge).down();

        let updates = installer.content_updates(&down, false).await.unwrap();
        assert!(updates.updates.is_empty());
        assert!(
            updates.stale,
            "the files were asked about and nobody answered"
        );
        assert_eq!(down.asked(), ["newest 4"]);

        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("1011", "create", ContentKind::Mod)
            .file(
                &site,
                "1011",
                "7000",
                "create-7.jar",
                Some(b"create seven"),
                &[],
            );
        let updates = installer.content_updates(&curseforge, false).await.unwrap();
        assert!(
            updates
                .updates
                .iter()
                .any(|update| update.path == "mods/create.jar" && update.newest.file_id == "7000"),
            "a failed answer is not cached, the next check asks again"
        );
        assert!(!updates.stale);
        assert_eq!(
            curseforge.asked(),
            ["newest 4"],
            "every file is asked about again, none was left in the cache"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn two_installed_files_of_one_project_each_get_their_own_answer() {
        let (installer, site, root, _) = installer("manage-updates-twice").await;
        let files = [
            MODS[0],
            Listed::new(61, "create-addon.jar", b"create addon"),
            MODS[1],
            MODS[2],
            MODS[3],
        ];
        let mut source = pack_of(&site, &files, "1.3.3");
        for file in &mut source.files {
            if file.file_id == 61 {
                file.project_id = 1011;
                if let Some(project) = &mut file.project {
                    project.id = "1011".into();
                }
            }
        }
        installer.install(&source).await.unwrap();
        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("1011", "create", ContentKind::Mod)
            .file(
                &site,
                "1011",
                "7000",
                "create-7.jar",
                Some(b"create seven"),
                &[],
            );

        let updates = installer.content_updates(&curseforge, false).await.unwrap();

        let mut offered: Vec<(String, String, String)> = updates
            .updates
            .iter()
            .map(|update| {
                (
                    update.path.clone(),
                    update.newest.installed_id.clone(),
                    update.newest.file_id.clone(),
                )
            })
            .collect();
        offered.sort();
        assert_eq!(
            offered,
            [
                (
                    "mods/create-addon.jar".to_owned(),
                    "61".to_owned(),
                    "7000".to_owned()
                ),
                (
                    "mods/create.jar".to_owned(),
                    "11".to_owned(),
                    "7000".to_owned()
                ),
            ]
        );
        assert_eq!(
            curseforge.asked(),
            ["newest 5"],
            "every pack row is asked about once"
        );
        let again = installer.content_updates(&curseforge, false).await.unwrap();
        assert_eq!(again.updates.len(), 2);
        assert_eq!(curseforge.asked().len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_newer_file_of_a_pack_project_is_a_choice_the_check_keeps_until_a_release_ships_one_as_new(
    ) {
        let (installer, site, root, _) = installer("manage-pack-update").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        let mods = instance.join("mods");
        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("1011", "create", ContentKind::Mod)
            .file(
                &site,
                "1011",
                "7000",
                "create-7.jar",
                Some(b"create seven"),
                &[],
            );

        let plan = installer.content_plan(&curseforge, "7000").await.unwrap();
        assert_eq!(plan.replaces.as_deref(), Some("mods/create.jar"));
        installer
            .content_switch("mods/create.jar", false)
            .await
            .unwrap();
        let plan = installer.content_plan(&curseforge, "7000").await.unwrap();
        assert_eq!(plan.replaces.as_deref(), Some("mods/create.jar.disabled"));
        let installed = installer
            .content_install(&curseforge, "7000", &[])
            .await
            .unwrap();

        assert_eq!(installed.installed, ["mods/create-7.jar.disabled"]);
        assert_eq!(
            names(&mods),
            ["create-7.jar.disabled", "optional.jar.disabled"]
        );
        let record = pack::record(&instance).await.unwrap().unwrap();
        let create = record
            .files
            .iter()
            .find(|file| file.file_id == Some(11))
            .unwrap();
        assert_eq!(create.file.path, "mods/create-7.jar.disabled");
        assert_eq!(create.file.size, 12);
        let added = added_record(&instance).await;
        assert!(added.files.is_empty());
        let choice = added
            .choice_for(Some(&(ProjectSource::Curseforge, "1011".into())), 11)
            .unwrap();
        assert_eq!(choice.enabled, Some(false));
        let replacement = choice.replaced_by.as_ref().unwrap();
        assert_eq!(replacement.file_id, "7000");
        assert_eq!(replacement.pack_file_id, 11);
        let listed = paths_and_origins(&installer).await;
        assert!(listed.contains(&(
            "mods/create-7.jar.disabled".into(),
            false,
            "pack replaced by 7000".into()
        )));

        let before = site.requests().len();
        installer.install(&source).await.unwrap();
        assert_eq!(
            names(&mods),
            ["create-7.jar.disabled", "optional.jar.disabled"]
        );
        assert_eq!(pack::record(&instance).await.unwrap().unwrap(), record);
        let downloaded = site.requests()[before..]
            .iter()
            .filter(|path| path.starts_with("/files/"))
            .count();
        assert_eq!(downloaded, 0);

        installer
            .content_switch("mods/create-7.jar.disabled", true)
            .await
            .unwrap();
        installer.install(&source).await.unwrap();
        assert_eq!(names(&mods), ["create-7.jar", "optional.jar.disabled"]);

        let newer_still = FakeContent::new(ProjectSource::Curseforge)
            .project("1011", "create", ContentKind::Mod)
            .project("1012", "optional", ContentKind::Mod)
            .file(
                &site,
                "1011",
                "7500",
                "create-7.5.jar",
                Some(b"create seven five"),
                &[],
            )
            .file(
                &site,
                "1012",
                "12",
                "optional.jar",
                Some(b"optional mod"),
                &[],
            );
        let updates = installer
            .content_updates(&newer_still, false)
            .await
            .unwrap();
        assert!(!updates.stale);
        assert_eq!(updates.updates.len(), 1);
        assert_eq!(updates.updates[0].path, "mods/create-7.jar");
        assert_eq!(updates.updates[0].newest.file_id, "7500");
        assert_eq!(newer_still.asked(), ["newest 4"]);
        let again = installer
            .content_updates(&newer_still, false)
            .await
            .unwrap();
        assert_eq!(again, updates);
        assert_eq!(newer_still.asked().len(), 1);
        installer.cache.backdate(PROJECTS_FRESH_FOR_SECS + 1).await;
        let aged = installer
            .content_updates(&newer_still, false)
            .await
            .unwrap();
        assert!(aged.stale);
        assert_eq!(aged.updates, updates.updates);
        assert_eq!(newer_still.asked().len(), 1);
        let refreshed = installer.content_updates(&newer_still, true).await.unwrap();
        assert!(!refreshed.stale);
        assert_eq!(newer_still.asked().len(), 2);

        std::fs::remove_file(mods.join("create-7.jar")).unwrap();
        installer.install(&source).await.unwrap();
        assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);
        let added = added_record(&instance).await;
        let choice = added
            .choice_for(Some(&(ProjectSource::Curseforge, "1011".into())), 11)
            .unwrap();
        assert_eq!(choice.replaced_by, None);
        assert_eq!(choice.enabled, Some(true));

        installer
            .content_install(&curseforge, "7000", &[])
            .await
            .unwrap();
        assert_eq!(names(&mods), ["create-7.jar", "optional.jar.disabled"]);

        let older = FakeContent::new(ProjectSource::Curseforge)
            .project("1011", "create", ContentKind::Mod)
            .file(
                &site,
                "1011",
                "5",
                "create-5.jar",
                Some(b"create five"),
                &[],
            );
        installer.content_install(&older, "5", &[]).await.unwrap();
        assert_eq!(names(&mods), ["create-5.jar", "optional.jar.disabled"]);
        installer
            .content_switch("mods/optional.jar.disabled", true)
            .await
            .unwrap();
        let before = site.requests().len();
        installer.install(&source).await.unwrap();
        assert_eq!(
            names(&mods),
            ["create-5.jar", "optional.jar"],
            "a downgrade holds while the release still ships the file it replaced"
        );
        let downloaded = site.requests()[before..]
            .iter()
            .filter(|path| path.starts_with("/files/"))
            .count();
        assert_eq!(downloaded, 0);

        let release = [
            Listed::new(8000, "create-8.jar", b"create eight"),
            MODS[1],
            MODS[2],
            MODS[3],
        ];
        let mut release = pack_of(&site, &release, "1.3.4");
        for file in &mut release.files {
            if file.file_id == 8000 {
                file.project_id = 1011;
            }
        }
        let outcome = installer.install(&release).await.unwrap();
        assert_eq!(names(&mods), ["create-8.jar", "optional.jar"]);
        assert_eq!(
            outcome.replaced,
            [pack::Replaced {
                name: "Project create-8.jar".into(),
                path: "mods/create-5.jar".into(),
            }]
        );
        let added = added_record(&instance).await;
        let choice = added
            .choice_for(Some(&(ProjectSource::Curseforge, "1011".into())), 8000)
            .unwrap();
        assert_eq!(choice.replaced_by, None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn files_put_there_by_hand_are_matched_by_hash_on_modrinth_first_and_curseforge_for_the_rest(
    ) {
        let (installer, site, root, _) = installer("manage-identify").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        let alpha = jar("alpha");
        let beta = jar("beta");
        let shader = b"a shader somebody downloaded".to_vec();
        std::fs::write(instance.join("mods/alpha.jar"), &alpha).unwrap();
        std::fs::write(instance.join("mods/beta.jar"), &beta).unwrap();
        std::fs::write(instance.join("mods/gamma.jar"), jar("gamma")).unwrap();
        std::fs::write(instance.join("shaderpacks/Dropped.zip"), &shader).unwrap();
        let modrinth = FakeContent::new(ProjectSource::Modrinth)
            .project("AANobbMI", "alpha", ContentKind::Mod)
            .project("both-m", "beta", ContentKind::Mod)
            .file(
                &site,
                "AANobbMI",
                "alpha-v1",
                "alpha.jar",
                Some(&alpha),
                &[("libm", true)],
            );
        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("2000", "beta", ContentKind::Mod)
            .project("3000", "shader", ContentKind::Shader)
            .file(&site, "2000", "8001", "beta-newer.jar", Some(b"newer"), &[])
            .file(&site, "2000", "8000", "beta-cf.jar", Some(&beta), &[])
            .file(&site, "3000", "9000", "Shader.zip", Some(&shader), &[]);
        let by_hand = [
            "mods/alpha.jar",
            "mods/beta.jar",
            "mods/gamma.jar",
            "shaderpacks/Dropped.zip",
        ];

        let held = {
            let _running = installer.claim().unwrap();
            installer
                .contents(&source, &modrinth, &curseforge, false)
                .await
                .unwrap()
                .items
        };
        assert!(
            held.iter()
                .filter(|item| by_hand.contains(&item.entry.path.as_str()))
                .all(|item| item.entry.origin == ContentOrigin::ByHand),
            "while the instance is busy nothing is recorded"
        );
        assert_eq!(modrinth.asked(), ["identify 4"]);
        assert_eq!(curseforge.asked(), ["identify 3"]);
        assert!(added_record(&instance).await.files.is_empty());

        let listed = installer
            .contents(&source, &modrinth, &curseforge, false)
            .await
            .unwrap()
            .items;

        assert_eq!(modrinth.asked().len(), 1, "every answer was remembered");
        assert_eq!(curseforge.asked().len(), 1);
        let item = |path: &str| {
            listed
                .iter()
                .find(|item| item.entry.path == path)
                .unwrap_or_else(|| panic!("{path} is listed"))
        };
        let source_of = |path: &str| match &item(path).entry.origin {
            ContentOrigin::Added { source, .. } => Some(source.clone()),
            _ => None,
        };
        assert_eq!(
            source_of("mods/alpha.jar"),
            Some(AddedSource::Modrinth {
                project_id: "AANobbMI".into(),
                version_id: "alpha-v1".into(),
            }),
            "a matched file is recorded as added from the site that matched it"
        );
        assert_eq!(item("mods/alpha.jar").title, "Project alpha");
        assert_eq!(item("mods/alpha.jar").author.as_deref(), Some("author"));
        assert_eq!(item("mods/alpha.jar").version.as_deref(), Some("1.0"));
        assert_eq!(
            source_of("mods/beta.jar"),
            Some(AddedSource::Curseforge {
                project_id: 2000,
                file_id: 8000,
            }),
            "CurseForge answers for what Modrinth does not know"
        );
        assert_eq!(
            source_of("shaderpacks/Dropped.zip"),
            Some(AddedSource::Curseforge {
                project_id: 3000,
                file_id: 9000,
            })
        );
        assert_eq!(item("shaderpacks/Dropped.zip").title, "Project shader");
        assert_eq!(item("mods/gamma.jar").entry.origin, ContentOrigin::ByHand);
        assert_eq!(item("mods/gamma.jar").title, "gamma");
        let record = added_record(&instance).await;
        type Recorded = (String, u64, Sha1, Vec<(String, bool)>);
        let recorded: Vec<Recorded> = record
            .files
            .iter()
            .map(|file| {
                (
                    file.path.clone(),
                    file.size,
                    file.sha1,
                    file.dependencies
                        .iter()
                        .map(|dependency| (dependency.project_id.clone(), dependency.required))
                        .collect(),
                )
            })
            .collect();
        assert_eq!(
            recorded,
            [
                (
                    "mods/alpha.jar".to_owned(),
                    alpha.len() as u64,
                    Sha1::of(&alpha),
                    vec![("libm".to_owned(), true)]
                ),
                (
                    "mods/beta.jar".to_owned(),
                    beta.len() as u64,
                    Sha1::of(&beta),
                    Vec::new()
                ),
                (
                    "shaderpacks/Dropped.zip".to_owned(),
                    shader.len() as u64,
                    Sha1::of(&shader),
                    Vec::new()
                ),
            ],
            "the record holds the file as the site described it"
        );

        let plan = installer.content_plan(&modrinth, "alpha-v1").await.unwrap();
        assert_eq!(
            plan.replaces.as_deref(),
            Some("mods/alpha.jar"),
            "the recorded file is replaced by an install of its project like any added file"
        );
        let updates = installer.content_updates(&curseforge, false).await.unwrap();
        let newer: Vec<(String, String)> = updates
            .updates
            .iter()
            .map(|update| (update.path.clone(), update.newest.file_id.clone()))
            .collect();
        assert_eq!(
            newer,
            [("mods/beta.jar".to_owned(), "8001".to_owned())],
            "the recorded file is offered the newer file of its project"
        );

        installer.cache.backdate(UNKNOWN_FOR_SECS + 1).await;
        installer
            .contents(&source, &modrinth, &curseforge, false)
            .await
            .unwrap();
        let identifications = |asked: Vec<String>| -> Vec<String> {
            asked
                .into_iter()
                .filter(|asked| asked.starts_with("identify"))
                .collect()
        };
        assert_eq!(
            identifications(modrinth.asked()),
            ["identify 4", "identify 1"],
            "a hash no site knew is asked about again after a day, the recorded ones never"
        );
        assert_eq!(
            identifications(curseforge.asked()),
            ["identify 3", "identify 1"]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn files_of_a_pack_listed_by_hash_are_matched_on_modrinth_by_the_hash_of_the_record() {
        let (installer, site, root, _) =
            pack_file_installer("manage-identify-pack-file", "1.0.0").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = installer.instance.folder().to_owned();
        std::fs::rename(
            instance.join("mods/sodium.jar"),
            instance.join("mods/sodium.jar.disabled"),
        )
        .unwrap();
        let newer = jar("sodium");
        std::fs::write(instance.join("mods/sodium-newer.jar"), &newer).unwrap();
        let modrinth = FakeContent::new(ProjectSource::Modrinth)
            .project("AANobbMI", "sodium", ContentKind::Mod)
            .file(
                &site,
                "AANobbMI",
                "sodium-v1",
                "sodium.jar",
                Some(b"sodium mod"),
                &[],
            )
            .file(
                &site,
                "AANobbMI",
                "sodium-v2",
                "sodium-newer.jar",
                Some(&newer),
                &[],
            );
        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("4000", "faithful", ContentKind::Resourcepack)
            .file(
                &site,
                "4000",
                "9100",
                "faithful.zip",
                Some(b"textures"),
                &[],
            );

        let listed = installer
            .contents(&source, &modrinth, &curseforge, false)
            .await
            .unwrap()
            .items;

        assert_eq!(
            modrinth.asked(),
            ["identify 4"],
            "the pack's files are asked about together with the file put there by hand"
        );
        assert!(
            curseforge.asked().is_empty(),
            "a pack's file is asked about on Modrinth only"
        );
        let item = |items: &[ContentItem], path: &str| {
            items
                .iter()
                .find(|item| item.entry.path == path)
                .cloned()
                .unwrap_or_else(|| panic!("{path} is listed"))
        };
        let of_pack = |matched| ContentOrigin::Pack {
            file_id: None,
            project_id: None,
            source: None,
            replaced_by: None,
            matched,
        };
        let sodium = item(&listed, "mods/sodium.jar.disabled");
        assert_eq!(
            sodium.entry.origin,
            of_pack(Some(Identified {
                source: ProjectSource::Modrinth,
                project_id: "AANobbMI".into(),
                file_id: "sodium-v1".into(),
            })),
            "a file switched off is matched by the hash the record has for it"
        );
        assert_eq!(sodium.title, "Project sodium");
        assert_eq!(sodium.author.as_deref(), Some("author"));
        assert_eq!(
            item(&listed, "mods/lithium.jar").entry.origin,
            of_pack(None)
        );
        assert_eq!(item(&listed, "mods/lithium.jar").title, "lithium");
        assert_eq!(
            item(&listed, "resourcepacks/faithful.zip").entry.origin,
            of_pack(None)
        );
        assert_eq!(
            item(&listed, "mods/sodium-newer.jar").entry.origin,
            ContentOrigin::ByHand,
            "a file put there by hand of a project the pack holds is left as it is"
        );
        assert!(added_record(&instance).await.files.is_empty());

        let again = installer
            .contents(&source, &modrinth, &curseforge, false)
            .await
            .unwrap()
            .items;

        assert_eq!(
            modrinth.asked().len(),
            1,
            "the matches and Modrinth's word on the rest are remembered"
        );
        assert!(curseforge.asked().is_empty());
        assert_eq!(
            item(&again, "mods/sodium.jar.disabled").title,
            "Project sodium"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_site_that_does_not_answer_leaves_the_files_unmatched_until_it_does() {
        let (installer, site, root, _) = installer("manage-identify-failing").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        let alpha = jar("alpha");
        std::fs::write(instance.join("mods/alpha.jar"), &alpha).unwrap();
        std::fs::write(instance.join("mods/gamma.jar"), jar("gamma")).unwrap();
        let silent = FakeContent::new(ProjectSource::Modrinth).down();
        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("2000", "alpha", ContentKind::Mod)
            .file(&site, "2000", "8000", "alpha-cf.jar", Some(&alpha), &[]);
        let origin_of = |items: &[crate::content::ContentItem], path: &str| {
            items
                .iter()
                .find(|item| item.entry.path == path)
                .unwrap()
                .entry
                .origin
                .clone()
        };

        let listed = installer
            .contents(&source, &silent, &curseforge, false)
            .await
            .unwrap()
            .items;

        assert_eq!(
            origin_of(&listed, "mods/alpha.jar"),
            ContentOrigin::ByHand,
            "while Modrinth does not answer, CurseForge is not asked, so nothing is decided"
        );
        assert_eq!(silent.asked(), ["identify 2"]);
        assert!(curseforge.asked().is_empty());

        installer
            .contents(&source, &silent, &curseforge, false)
            .await
            .unwrap();
        assert_eq!(
            silent.asked(),
            ["identify 2"],
            "a site that failed is left alone for a while"
        );
        assert!(curseforge.asked().is_empty());

        *installer.modrinth_failed_at.lock().unwrap() = None;
        let blank = FakeContent::new(ProjectSource::Modrinth);
        let listed = installer
            .contents(&source, &blank, &curseforge, false)
            .await
            .unwrap()
            .items;
        assert!(
            matches!(
                origin_of(&listed, "mods/alpha.jar"),
                ContentOrigin::Added {
                    source: AddedSource::Curseforge { file_id: 8000, .. },
                    ..
                }
            ),
            "once Modrinth has answered, CurseForge answers for what Modrinth does not know"
        );
        assert_eq!(blank.asked(), ["identify 2"]);
        assert_eq!(curseforge.asked(), ["identify 2"]);
        installer
            .contents(&source, &blank, &curseforge, false)
            .await
            .unwrap();
        assert_eq!(blank.asked(), ["identify 2"], "the unknown one waits a day");
        assert_eq!(curseforge.asked(), ["identify 2"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_match_of_a_project_the_modpack_holds_already_is_left_as_it_is() {
        let (installer, site, root, _) = installer("manage-identify-held").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        let twin_a = jar("twin-a");
        let twin_b = jar("twin-b");
        std::fs::write(instance.join("mods/twin-a.jar"), &twin_a).unwrap();
        std::fs::write(instance.join("mods/twin-b.jar"), &twin_b).unwrap();
        std::fs::write(instance.join("mods/create-copy.jar"), b"create mod").unwrap();
        let modrinth = FakeContent::new(ProjectSource::Modrinth);
        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("2000", "twin", ContentKind::Mod)
            .project("1011", "create", ContentKind::Mod)
            .file(&site, "2000", "8000", "twin-a.jar", Some(&twin_a), &[])
            .file(&site, "2000", "8001", "twin-b.jar", Some(&twin_b), &[])
            .file(
                &site,
                "1011",
                "6000",
                "create.jar",
                Some(b"create mod"),
                &[],
            );

        let listed = installer
            .contents(&source, &modrinth, &curseforge, false)
            .await
            .unwrap()
            .items;

        let origin_of = |path: &str| {
            listed
                .iter()
                .find(|item| item.entry.path == path)
                .unwrap()
                .entry
                .origin
                .clone()
        };
        assert!(
            matches!(
                origin_of("mods/twin-a.jar"),
                ContentOrigin::Added {
                    source: AddedSource::Curseforge { file_id: 8000, .. },
                    ..
                }
            ),
            "the first file of a project is recorded"
        );
        assert_eq!(
            origin_of("mods/twin-b.jar"),
            ContentOrigin::ByHand,
            "a second file of the same project is not: one entry per project"
        );
        assert_eq!(
            origin_of("mods/create-copy.jar"),
            ContentOrigin::ByHand,
            "a copy of a file the pack ships is not recorded: the pack's copy would take its place"
        );
        assert!(matches!(
            origin_of("mods/create.jar"),
            ContentOrigin::Pack { .. }
        ));
        let paths: Vec<String> = added_record(&instance)
            .await
            .files
            .iter()
            .map(|file| file.path.clone())
            .collect();
        assert_eq!(paths, ["mods/twin-a.jar"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_release_that_ships_a_project_the_player_added_takes_its_place_and_says_so() {
        let (installer, site, root, _) = installer("manage-custom-replaced").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        let mods = instance.join("mods");
        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("1099", "extra", ContentKind::Mod)
            .project("394468", "sodium", ContentKind::Mod)
            .file(&site, "1099", "9000", "extra.jar", Some(b"extra"), &[])
            .file(
                &site,
                "394468",
                "6000",
                "sodium-cf.jar",
                Some(&jar("sodium")),
                &[],
            );
        let modrinth = FakeContent::new(ProjectSource::Modrinth)
            .project("AANobbMI", "sodium", ContentKind::Mod)
            .project("shader-m", "shader", ContentKind::Shader)
            .file(
                &site,
                "AANobbMI",
                "sodium-v1",
                "sodium-modrinth.jar",
                Some(&jar("sodium")),
                &[],
            )
            .file(
                &site,
                "shader-m",
                "shader-m-v1",
                "shader-m.zip",
                Some(b"another shader with the same slug"),
                &[],
            );
        for (fake, id) in [(&curseforge, "9000"), (&modrinth, "sodium-v1")] {
            installer.content_install(fake, id, &[]).await.unwrap();
        }
        let shader_refused = installer
            .content_install(&modrinth, "shader-m-v1", &[])
            .await;
        assert!(matches!(
            shader_refused,
            Err(InstallError::ContentInPack(name)) if name == "Project shader"
        ));
        let shader_bytes = b"another shader with the same slug";
        std::fs::write(instance.join("shaderpacks/shader-m.zip"), shader_bytes).unwrap();
        let mut added = added_record(&instance).await;
        added.files.push(AddedFile {
            source: AddedSource::Modrinth {
                project_id: "shader-m".into(),
                version_id: "shader-m-v1".into(),
            },
            path: "shaderpacks/shader-m.zip".into(),
            size: shader_bytes.len() as u64,
            sha1: Sha1::of(shader_bytes),
            added_at: 1,
            dependencies: Vec::new(),
        });
        content::write_added(&instance, &added).await.unwrap();
        installer
            .cache
            .remember(modrinth.projects.clone())
            .await
            .unwrap();
        assert_eq!(
            names(&mods),
            [
                "create.jar",
                "extra.jar",
                "optional.jar.disabled",
                "sodium-modrinth.jar"
            ]
        );
        assert_eq!(added_record(&instance).await.files.len(), 3);
        let in_pack = installer.content_plan(&curseforge, "9000").await.unwrap();
        assert_eq!(in_pack.replaces.as_deref(), Some("mods/extra.jar"));
        let elsewhere = installer.content_plan(&curseforge, "6000").await;
        assert!(matches!(
            elsewhere,
            Err(InstallError::ContentAddedFrom { name, site: ProjectSource::Modrinth }) if name == "Project sodium"
        ));

        let sodium_jar: &'static [u8] = Box::leak(jar("sodium").into_boxed_slice());
        let release = [
            MODS[0],
            MODS[1],
            MODS[2],
            MODS[3],
            Listed::new(99, "extra-1.1.jar", b"extra one one"),
            Listed::new(50, "sodium.jar", sodium_jar),
        ];
        let release = pack_of(&site, &release, "1.3.4");
        let outcome = installer.install(&release).await.unwrap();

        assert_eq!(
            names(&mods),
            [
                "create.jar",
                "extra-1.1.jar",
                "optional.jar.disabled",
                "sodium.jar"
            ]
        );
        assert_eq!(
            names(&instance.join("shaderpacks")),
            ["shader-m.zip", "shader.zip"],
            "a shader that only shares its slug stays"
        );
        let mut replaced = outcome.replaced.clone();
        replaced.sort_by(|one, other| one.path.cmp(&other.path));
        assert_eq!(
            replaced,
            [
                pack::Replaced {
                    name: "Project extra-1.1.jar".into(),
                    path: "mods/extra.jar".into(),
                },
                pack::Replaced {
                    name: "Project sodium.jar".into(),
                    path: "mods/sodium-modrinth.jar".into(),
                },
            ]
        );
        let added = added_record(&instance).await;
        assert_eq!(added.files.len(), 1);
        assert_eq!(added.files[0].path, "shaderpacks/shader-m.zip");
        let listed = paths_and_origins(&installer).await;
        assert!(listed.contains(&("mods/sodium.jar".into(), true, "pack".into())));
        assert!(listed.contains(&("shaderpacks/shader-m.zip".into(), true, "added".into())));
        let refused = installer.content_plan(&modrinth, "sodium-v1").await;
        assert!(
            matches!(refused, Err(InstallError::ContentInPack(name)) if name == "Project sodium")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The oldest instance of the real dev channel under `LAUNCHER_LIVE_ROOT`, with the channel's own cache.
    async fn live_installer() -> (crate::Installers, crate::Instance) {
        let root = std::path::PathBuf::from(
            std::env::var("LAUNCHER_LIVE_ROOT").expect("LAUNCHER_LIVE_ROOT is the data root"),
        );
        let instances = crate::Instances::new(&root, launcher_core::config::Channel::Dev);
        let installers = crate::Installers::new(
            &root,
            instances.clone(),
            crate::testing::no_app(),
            crate::installer::tests::test_sites(),
        )
        .unwrap();
        let instance = instances.list().await.unwrap().remove(0);
        (installers, instance)
    }

    /// Against the real dev instance and the real Modrinth: switches the pack file `LAUNCHER_LIVE_SWITCH` off and installs the Modrinth version `LAUNCHER_LIVE_VERSION` with its required dependencies. Run the launcher's check before Play after it, then `live_switch_on_and_remove`.
    #[tokio::test]
    #[ignore = "touches the dev instance: LAUNCHER_LIVE_ROOT, LAUNCHER_LIVE_SWITCH and LAUNCHER_LIVE_VERSION set, --nocapture"]
    async fn live_switch_off_and_add() {
        let (installers, instance) = live_installer().await;
        let installer = installers.of(&instance);
        let switch = std::env::var("LAUNCHER_LIVE_SWITCH").unwrap();
        installer.content_switch(&switch, false).await.unwrap();
        println!("switched off {switch}");

        let modrinth = launcher_content::Modrinth::new().unwrap();
        let version = std::env::var("LAUNCHER_LIVE_VERSION").unwrap();
        let plan = installer.content_plan(&modrinth, &version).await.unwrap();
        println!("plan: {}", serde_json::to_string_pretty(&plan).unwrap());
        let chosen: Vec<String> = plan
            .dependencies
            .iter()
            .filter(|dependency| {
                dependency.required && matches!(dependency.state, DependencyState::Install { .. })
            })
            .map(|dependency| dependency.project_id.clone())
            .collect();
        let installed = installer
            .content_install(&modrinth, &version, &chosen)
            .await
            .unwrap();
        println!("installed: {installed:?}");
        let updates = installer.content_updates(&modrinth, true).await.unwrap();
        println!("updates: {updates:?}");
        let record = std::fs::read_to_string(instance.folder().join("added.json")).unwrap();
        println!("added.json: {record}");
    }

    /// The second half: switches `LAUNCHER_LIVE_SWITCH` back on and removes what `live_switch_off_and_add` installed (`LAUNCHER_LIVE_REMOVE`, paths separated by `;`).
    #[tokio::test]
    #[ignore = "touches the dev instance: LAUNCHER_LIVE_ROOT, LAUNCHER_LIVE_SWITCH and LAUNCHER_LIVE_REMOVE set, --nocapture"]
    async fn live_switch_on_and_remove() {
        let (installers, instance) = live_installer().await;
        let installer = installers.of(&instance);
        let switch = std::env::var("LAUNCHER_LIVE_SWITCH").unwrap();
        installer.content_switch(&switch, true).await.unwrap();
        println!("switched on {switch}");
        let remove: Vec<String> = std::env::var("LAUNCHER_LIVE_REMOVE")
            .unwrap()
            .split(';')
            .map(str::to_owned)
            .collect();
        for path in &remove {
            let plan = installer.content_remove_plan(path).await.unwrap();
            println!("removing {path}: {plan:?}");
        }
        installer.content_remove(&remove).await.unwrap();
        let record = std::fs::read_to_string(instance.folder().join("added.json"));
        println!("added.json afterwards: {record:?}");
    }
}
