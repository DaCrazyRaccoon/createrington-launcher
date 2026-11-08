use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::Path,
    time::Duration,
};

use launcher_api::{
    ContentFile, ContentPage, ContentTarget, PackFolder, Project, ProjectSource, ReleaseLevel,
    CONTENT_MAX_PAGE_SIZE,
};
use launcher_content::{latest_fitting, ContentSource, HashedFile};
use serde::Serialize;
use tokio::fs;

use crate::{
    content::{
        self, Added, AddedFile, AddedSource, ContentEntry, ContentOrigin, Replacement,
        CONTENT_STAGING_DIR,
    },
    download::{move_into_place, Download},
    error::{with_causes, InstallError},
    hash::Sha1,
    history::{DownloadAction, DownloadItem},
    installer::{seconds_now, Installer, Settled, Step, Stop},
    manage::{entry_at, fits, is_gone, target_for, target_of, Present},
    marker::InstalledFile,
    pack::{self, content_path, key, toggled},
    progress::Progress,
};

/// How many projects a plan follows into their own dependencies before it stops.
const DEPENDENCY_LIMIT: usize = 64;

/// How long another site gets to say whether it holds a file.
const ELSEWHERE_TIMEOUT: Duration = Duration::from_secs(5);

/// What installing one file brings along: the file, and every dependency its site names, down the required ones. For the player to confirm; `content_install` plans again from the IDs, so nothing of this comes back from the window.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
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
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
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
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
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
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ContentInstalled {
    /// The paths of the files now in place, relative to the instance.
    pub installed: Vec<String>,
    /// Files left out after the download because a jar in the instance already carries their mod.
    pub skipped: Vec<String>,
}

/// One file of an install, with everything decided before the first file moves.
pub(crate) struct Placement {
    pub(crate) file: ContentFile,
    pub(crate) folder: PackFolder,
    /// The entry the file takes the place of.
    pub(crate) replaced: Option<ContentEntry>,
    pub(crate) path: String,
    pub(crate) sha1: Sha1,
}

/// Content the player brings into one instance from a site: planned with what it needs, then downloaded, verified and put into place as a run of the instance.
#[derive(Clone, Copy)]
pub struct ContentAdding<'a> {
    installer: &'a Installer,
}

impl<'a> ContentAdding<'a> {
    pub(crate) fn new(installer: &'a Installer) -> Self {
        Self { installer }
    }

    /// The plan for the newest file of the project with this ID that fits this modpack and is finished enough for `level`, as `content_plan` makes it. A project whose first page of fitting files holds none that finished gives its newest fitting file: the level narrows updates, not whether a project can be installed. `ContentUnfit` when the site lists nothing fitting.
    pub async fn content_plan_newest(
        self,
        source: &impl ContentSource,
        project_id: &str,
        level: ReleaseLevel,
    ) -> Result<ContentPlan, InstallError> {
        let project = source
            .projects(&[project_id])
            .await?
            .into_iter()
            .next()
            .ok_or_else(|| InstallError::ContentNotFound(source.site()))?;
        let game = self
            .installer
            .game()
            .await?
            .ok_or(InstallError::NotInstalled)?;
        let target = target_for(&game, &project.kind)?;
        let page = ContentPage {
            page: 0,
            limit: CONTENT_MAX_PAGE_SIZE,
        };
        let files = source.files(project_id, &target, page).await?.files;
        let admitted = files
            .iter()
            .position(|file| level.admits(&file.release_type))
            .unwrap_or_default();
        let file = files
            .into_iter()
            .nth(admitted)
            .ok_or_else(|| InstallError::ContentUnfit(project.name.clone()))?;
        self.plan_of(source, file, project).await
    }

    /// What installing the file with this ID from `source` brings along, for the player to confirm. A file of a project the pack ships, or the player added, from the other site is refused; the same project on the same site is replaced instead and named in `replaces`.
    pub async fn content_plan(
        self,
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
        self,
        source: &impl ContentSource,
        file: ContentFile,
        project: Project,
    ) -> Result<ContentPlan, InstallError> {
        let manager = self.installer.manage();
        let (record, added) = manager.record_and_added().await?;
        let game = self
            .installer
            .game_of(record.as_ref())?
            .ok_or(InstallError::NotInstalled)?;
        fits(&game, &project.kind)?;
        let target = target_of(&game);
        let folder = project
            .kind
            .folder()
            .ok_or_else(|| InstallError::ContentUnfit(project.name.clone()))?;
        let entries = manager.entries(record.as_ref(), &added).await?;
        let present = manager.present(&entries).await;

        let replaces = match present.path_of(&project) {
            Some(path) => {
                let entry = entry_at(&entries, path).ok_or(InstallError::ContentMissing)?;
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
            let mut found =
                latest_fitting_files(source, &asked, &projects, &present, &target).await?;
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

    /// Installs the file with this ID from `source` and the dependencies among `chosen` (by project ID), planning again from the IDs: downloads them into a folder of their own, verifies them, and moves them into place once every target is checked. A jar whose mod an installed jar already carries is left out. The record is written after the files, also when a later file fails. Progress shows as a run of this instance, and it can be cancelled until the files move.
    pub async fn content_install(
        self,
        source: &impl ContentSource,
        file_id: &str,
        chosen: &[String],
    ) -> Result<ContentInstalled, InstallError> {
        let (_running, progress) = self.installer.begin(Stop::Possible)?;
        let run = async {
            let plan = self.content_plan(source, file_id).await?;
            self.install_planned(source, plan, chosen, &progress).await
        };
        let result = self.installer.unless_cancelled(run).await;
        self.installer.finish(result).await
    }

    /// Updates an installed file to the one with this ID from `source`: plans it and installs it with the required dependencies that need installing, as one run of this instance from the first request on.
    pub async fn content_update(
        self,
        source: &impl ContentSource,
        file_id: &str,
    ) -> Result<ContentInstalled, InstallError> {
        let (_running, progress) = self.installer.begin(Stop::Possible)?;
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
        let result = self.installer.unless_cancelled(run).await;
        self.installer.finish(result).await
    }

    async fn install_planned(
        self,
        source: &impl ContentSource,
        plan: ContentPlan,
        chosen: &[String],
        progress: &Progress,
    ) -> Result<ContentInstalled, InstallError> {
        let installer = self.installer;
        let manager = installer.manage();
        installer.update_step(Some(Step::Content));
        let (record, mut added) = manager.record_and_added().await?;
        installer
            .game_of(record.as_ref())?
            .ok_or(InstallError::NotInstalled)?;
        let entries = manager.entries(record.as_ref(), &added).await?;
        let instance = installer.instance.folder();
        let replaced = plan
            .replaces
            .as_deref()
            .and_then(|path| entry_at(&entries, path));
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
        installer.declare(items).await;
        clear_content_staging(&staging).await?;
        let fetched = installer.shared.downloader.fetch(downloads, progress).await;
        if let Err(error) = fetched {
            let _ = fs::remove_dir_all(&staging).await;
            return Err(error.into());
        }
        installer.pass_the_last_stop()?;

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
                    installer.settle(&file.file_name, Settled::LeftOut);
                    skipped.push(file.file_name.clone());
                    continue;
                }
            }
            let replaced = replaces
                .as_deref()
                .and_then(|path| entry_at(&entries, path))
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
                    installer.settle(&file.file_name, Settled::Placed);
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
        if let Err(error) = installer.shared.cache.remember(projects).await {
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
        installer.shared.cache.remember_dependencies(&fetched).await;
        Ok(ContentInstalled { installed, skipped })
    }

    /// Moves one downloaded file into place and puts it into the record: as a replacement of the pack's file, or as the player's own. The new file goes in before the one it replaces is removed (a rename over the same path replaces it), so a move that fails leaves the instance as it was. The record is the caller's to write.
    pub(crate) async fn place(
        self,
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
        let instance = self.installer.instance.folder();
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

    /// The mod IDs of every switched on jar in `mods`, read off the runtime, when a jar is about to come in. Empty otherwise.
    async fn installed_mod_ids(
        self,
        entries: &[ContentEntry],
        incoming: &[(ContentFile, PackFolder, Option<String>)],
    ) -> HashSet<String> {
        let new_jar = incoming
            .iter()
            .any(|(_, folder, replaces)| *folder == PackFolder::Mods && replaces.is_none());
        if !new_jar {
            return HashSet::new();
        }
        self.installer
            .manage()
            .enabled_jars_by_mod_id(entries)
            .await
            .into_keys()
            .collect()
    }
}

/// For the dependencies among `asked` that are not present and whose project lists a file fitting the target next to it, that file, by project ID, read in one request. A project that lists none, as Modrinth's never do, is left for a `files` call.
async fn latest_fitting_files(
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
        if let Some(latest) = latest_fitting(project, &project.kind, target, ReleaseLevel::Alpha) {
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

async fn clear_content_staging(staging: &Path) -> Result<(), InstallError> {
    match fs::remove_dir_all(staging).await {
        Ok(()) => Ok(()),
        Err(error) if is_gone(&error) => Ok(()),
        Err(error) => Err(InstallError::Disk(error)),
    }
}
