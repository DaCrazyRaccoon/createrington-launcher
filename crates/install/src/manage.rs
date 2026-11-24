use std::{collections::HashMap, io, path::PathBuf};

use launcher_api::{
    ContentFile, ContentFiles, ContentFilters, ContentKind, ContentLoader, ContentPage,
    ContentQuery, ContentSort, ContentTarget, PackFolder, Pagination, Project, ProjectHit,
    ProjectSource, ReleaseLevel, CONTENT_MAX_PAGE_SIZE,
};
use launcher_content::{ContentSource, InstalledContent, NewestFile, ProjectDetails};
use launcher_core::{causes::with_causes, files::blocking_or_none};
use serde::Serialize;
use tokio::fs;

use crate::{
    content::{self, Added, AddedFile, ContentEntry, ContentOrigin, ContentPath, EntryKind},
    download::move_into_place,
    error::InstallError,
    hash::Sha1,
    identify, inspect,
    installer::{seconds_now, Installer, PROJECTS_FRESH_FOR_SECS},
    loader::{GameVersion, Loader, LoaderKind},
    pack::{self, key, toggled, PackRecord},
    project_key::ProjectKey,
};

/// One page of a site's search, each result marked with the instance's file of the same project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ContentHits {
    pub projects: Vec<ContentHit>,
    pub pagination: Pagination,
    /// The Minecraft version and loader every result fits.
    pub target: ContentTarget,
    /// The order the results come in: the picked one, or the one a search without a pick comes in.
    pub sort: ContentSort,
}

/// A search result and what the instance holds of its project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ContentHit {
    #[serde(flatten)]
    pub hit: ProjectHit,
    /// The instance's file of the project: the same project on the same site, or the same slug on the other one.
    pub installed: Option<InstalledProject>,
}

/// The instance's file that holds a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct InstalledProject {
    pub path: String,
    /// The player added it; otherwise the pack ships it.
    pub custom: bool,
}

/// What removing a file would leave behind, and what else could go with it. Only what is named as required counts; what merely works with a file does not.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct RemovePlan {
    /// Paths of the files that need this one: jars that say they cannot run without its mod, and the player's files whose record names its project as required.
    pub needed_by: Vec<String>,
    /// Paths of the player's files that only this file required.
    pub only_needed: Vec<String>,
}

/// A newer file of an installed entry's project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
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

/// A newer file of an installed entry's project, and the site it is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ContentUpdateRow {
    pub source: ProjectSource,
    #[serde(flatten)]
    pub update: ContentUpdate,
}

/// What `content_updates_of_both` answers.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ContentUpdateRows {
    pub updates: Vec<ContentUpdateRow>,
    /// The answers of one site or of both are older than a day, or it did not answer.
    pub stale: bool,
}

/// One page of a project's files that fit the instance's modpack, newest first, for the Versions tab of its detail.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ContentVersions {
    pub files: Vec<ContentFile>,
    pub pagination: Pagination,
    /// The Minecraft version and loader every file fits.
    pub target: ContentTarget,
    /// The ID of the instance's file of the project on this site, when it holds one.
    pub installed: Option<String>,
    /// The file Install or Update means, whichever page this is: the installed one when no newer file is finished enough for the player's release level. `None` when the site lists no fitting file, and when nothing finished enough is newer than an installed file the site no longer lists among its newest.
    pub newest: Option<ContentFile>,
}

fn kind_of(folder: PackFolder) -> ContentKind {
    match folder {
        PackFolder::Mods => ContentKind::Mod,
        PackFolder::Resourcepacks => ContentKind::Resourcepack,
        PackFolder::Shaderpacks => ContentKind::Shader,
    }
}

fn content_loader(loader: &Loader) -> ContentLoader {
    match loader.kind {
        LoaderKind::NeoForge => ContentLoader::Neoforge,
        LoaderKind::Forge => ContentLoader::Forge,
        LoaderKind::Fabric => ContentLoader::Fabric,
        LoaderKind::Quilt => ContentLoader::Quilt,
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
pub(crate) fn fits(game: &GameVersion, kind: &ContentKind) -> Result<(), InstallError> {
    match (kind, &game.loader) {
        (ContentKind::Mod, None) => Err(InstallError::NoLoader),
        _ => Ok(()),
    }
}

/// The target for content of a kind: a mod must fit the loader too, a resource pack or a shader only the Minecraft version.
pub(crate) fn target_for(
    game: &GameVersion,
    kind: &ContentKind,
) -> Result<ContentTarget, InstallError> {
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

pub(crate) fn is_gone(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound
}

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

/// The file Install means among `files`, a project's files newest first: the first one newer than the `installed` one that `fits` and is `finished` enough; without one the installed file itself, so nothing newer is offered, or no file when the installed one is not among `files`. For a project the instance does not hold it is the first that fits, finished or not, since what counts as finished narrows updates, not whether a project can be installed.
pub(crate) fn newest_among<'a>(
    files: &'a [ContentFile],
    installed: Option<&str>,
    fits: impl Fn(&ContentFile) -> bool,
    finished: impl Fn(&ContentFile) -> bool,
) -> Option<&'a ContentFile> {
    let installed_at = installed.and_then(|id| files.iter().position(|file| file.id == id));
    let ahead = &files[..installed_at.unwrap_or(files.len())];
    ahead
        .iter()
        .find(|file| fits(file) && finished(file))
        .or_else(|| installed_at.map(|at| &files[at]))
        .or_else(|| match installed {
            Some(_) => None,
            None => files.iter().find(|file| fits(file)),
        })
}

fn settles_newest(listed: &ContentFiles, installed: Option<&str>, level: ReleaseLevel) -> bool {
    let installed_at = installed.and_then(|id| listed.files.iter().position(|file| file.id == id));
    let ahead = &listed.files[..installed_at.unwrap_or(listed.files.len())];
    installed_at.is_some()
        || listed.pagination.total_pages <= 1
        || ahead.iter().any(|file| level.admits(&file.release_type))
}

/// The file Install or Update means for the project with this ID on `source`, as `newest_among` picks it among the first files that fit `target`, as many as a site hands out at once: one rule for a search row and for the project's detail.
pub(crate) async fn newest_file(
    source: &impl ContentSource,
    project_id: &str,
    target: &ContentTarget,
    installed: Option<&str>,
    level: ReleaseLevel,
) -> Result<Option<ContentFile>, InstallError> {
    let page = ContentPage {
        page: 0,
        limit: CONTENT_MAX_PAGE_SIZE,
    };
    let files = source.files(project_id, target, page).await?.files;
    let finished = |file: &ContentFile| level.admits(&file.release_type);
    Ok(newest_among(&files, installed, |_| true, finished).cloned())
}

/// The entry at `path` among `entries`, by the path's key.
pub(crate) fn entry_at<'a>(entries: &'a [ContentEntry], path: &str) -> Option<&'a ContentEntry> {
    let wanted = key(path);
    entries.iter().find(|entry| key(&entry.path) == wanted)
}

/// The entries that hold a project, by project key, and the slug of each known project, for telling what is present.
pub(crate) struct Present {
    by_project: HashMap<ProjectKey, String>,
    by_slug: HashMap<String, String>,
}

impl Present {
    pub(crate) fn path_of(&self, project: &Project) -> Option<&String> {
        self.by_project
            .get(&ProjectKey::of(project))
            .or_else(|| self.by_slug.get(&project.slug))
    }
}

/// The content one instance holds: switched off and on, searched for against what is present, removed, and checked for newer files.
#[derive(Clone, Copy)]
pub struct ContentManager<'a> {
    installer: &'a Installer,
}

impl<'a> ContentManager<'a> {
    pub(crate) fn new(installer: &'a Installer) -> Self {
        Self { installer }
    }

    pub(crate) async fn record_and_added(
        self,
    ) -> Result<(Option<PackRecord>, Added), InstallError> {
        let record = self.installer.record().await?;
        let added = content::added(self.installer.instance.folder()).await?;
        Ok((record, added))
    }

    pub(crate) async fn entries(
        self,
        record: Option<&PackRecord>,
        added: &Added,
    ) -> Result<Vec<ContentEntry>, InstallError> {
        content::list(self.installer.instance.folder(), record, added)
            .await
            .map_err(InstallError::Disk)
    }

    pub(crate) async fn present(self, entries: &[ContentEntry]) -> Present {
        let mut by_project = HashMap::new();
        for entry in entries {
            if let Some(project) = entry.project_key() {
                by_project
                    .entry(project)
                    .or_insert_with(|| entry.path.clone());
            }
        }
        let keys: Vec<_> = by_project.keys().cloned().collect();
        let cached = self.installer.shared.cache.lookup(keys).await;
        let by_slug = cached
            .into_iter()
            .filter_map(|cached| {
                let project = &cached.project;
                let path = by_project.get(&ProjectKey::of(project))?;
                Some((project.slug.clone(), path.clone()))
            })
            .collect();
        Present {
            by_project,
            by_slug,
        }
    }

    /// Switches the file at `path` off or on by renaming it. A `path` from before an earlier switch of the same file still names it. A jar is not switched on while another switched on jar carries its mod. For a file the pack ships, the choice goes into the instance's record so the check before the game and a pack update keep to it. Refused while the instance is busy.
    pub async fn content_switch(self, path: &str, enabled: bool) -> Result<(), InstallError> {
        let _running = self.installer.claim()?;
        if ContentPath::parse(path).is_none() {
            return Err(InstallError::ContentMissing);
        }
        let (record, mut added) = self.record_and_added().await?;
        let entries = self.entries(record.as_ref(), &added).await?;
        let entry = entry_at(&entries, path)
            .or_else(|| entry_at(&entries, &toggled(path)))
            .ok_or(InstallError::ContentMissing)?;
        let instance = self.installer.instance.folder();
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
            let project = project_id.map(ProjectKey::curseforge);
            added.choose(project, *file_id, |choice| choice.enabled = Some(enabled));
            content::write_added(instance, &added)
                .await
                .map_err(InstallError::Disk)?;
        }
        Ok(())
    }

    /// One page of what `source` lists of a kind for this modpack's Minecraft version and loader (no loader for a resource pack or a shader), narrowed by `filters`, in the order the answer names. Each result is marked with the instance's file of the same project.
    pub async fn content_search(
        self,
        source: &impl ContentSource,
        kind: ContentKind,
        text: &str,
        filters: ContentFilters,
        page: ContentPage,
    ) -> Result<ContentHits, InstallError> {
        let (record, added) = self.record_and_added().await?;
        let game = self
            .installer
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
        let sort = query.sort_on(&source.site());
        let found = source.search(&query).await?;
        let entries = self.entries(record.as_ref(), &added).await?;
        let present = self.present(&entries).await;
        let projects = found
            .projects
            .into_iter()
            .map(|hit| {
                let installed = present
                    .path_of(&hit.project)
                    .and_then(|path| entry_at(&entries, path))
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
            sort,
        })
    }

    /// How many projects `content_search` would find with these filters, as the source counts them. CurseForge counts no further than 10,000.
    pub async fn content_count(
        self,
        source: &impl ContentSource,
        kind: ContentKind,
        text: &str,
        filters: ContentFilters,
    ) -> Result<u32, InstallError> {
        let game = self
            .installer
            .game()
            .await?
            .ok_or(InstallError::NotInstalled)?;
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

    /// The instance's folder for one kind of content, made when it is not there yet, for the player to put a file into by hand.
    pub async fn content_folder(self, folder: PackFolder) -> Result<PathBuf, InstallError> {
        let path = self.installer.instance.folder().join(folder.name());
        fs::create_dir_all(&path)
            .await
            .map_err(InstallError::Disk)?;
        Ok(path)
    }

    /// The path of every switched on jar in `mods` by the mod ID it carries, read off the runtime.
    pub(crate) async fn enabled_jars_by_mod_id(
        self,
        entries: &[ContentEntry],
    ) -> HashMap<String, String> {
        let instance = self.installer.instance.folder().to_owned();
        let jars: Vec<String> = entries
            .iter()
            .filter(|entry| {
                entry.folder == PackFolder::Mods && entry.kind == EntryKind::File && entry.enabled
            })
            .map(|entry| entry.path.clone())
            .collect();
        blocking_or_none("the read of the mod IDs", move || {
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
    pub async fn content_remove_plan(self, path: &str) -> Result<RemovePlan, InstallError> {
        let (record, added) = self.record_and_added().await?;
        let entries = self.entries(record.as_ref(), &added).await?;
        let entry = entry_at(&entries, path).ok_or(InstallError::ContentMissing)?;
        let removed = added.files.iter().find(|file| file.is_at(&entry.path));
        let others: Vec<&AddedFile> = added
            .files
            .iter()
            .filter(|file| !file.is_at(&entry.path))
            .collect();
        let needs = |file: &AddedFile, key: &ProjectKey| {
            file.dependencies.iter().any(|dependency| {
                dependency.required
                    && dependency.source == key.source
                    && dependency.project_id == key.id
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

    async fn jars_requiring(self, entries: &[ContentEntry], entry: &ContentEntry) -> Vec<String> {
        let is_jar = |entry: &ContentEntry| {
            entry.folder == PackFolder::Mods && entry.kind == EntryKind::File
        };
        if !is_jar(entry) || !entry.enabled {
            return Vec::new();
        }
        let inspected = identify::inspect_entries(
            self.installer.instance.folder(),
            entries.to_vec(),
            &self.installer.shared.cache,
        )
        .await;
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
    pub async fn content_remove(self, paths: &[String]) -> Result<(), InstallError> {
        let _running = self.installer.claim()?;
        let (record, mut added) = self.record_and_added().await?;
        let entries = self.entries(record.as_ref(), &added).await?;
        let mut removing = Vec::new();
        for path in paths {
            let entry = entry_at(&entries, path).ok_or(InstallError::ContentMissing)?;
            if let ContentOrigin::Pack { file_id: None, .. } = &entry.origin {
                return Err(InstallError::PackFile(entry.name.clone()));
            }
            removing.push(entry);
        }
        let instance = self.installer.instance.folder();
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
                    let project = project_id.map(ProjectKey::curseforge);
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
        self,
        source: &impl ContentSource,
        project_id: &str,
    ) -> Result<ProjectDetails, InstallError> {
        let details = source.project_details(project_id).await?;
        let cache = &self.installer.shared.cache;
        cache.remember(vec![details.project.clone()]).await;
        Ok(details)
    }

    /// One page of the files of the project with this ID that fit this modpack, newest first, naming the one the instance holds and the one Install or Update means at `level`, as `newest_file` picks it. The first page mostly says that by itself; a later page, and a first page of files that are all less finished than `level`, cost one more request.
    pub async fn content_versions(
        self,
        source: &impl ContentSource,
        project_id: &str,
        page: ContentPage,
        level: ReleaseLevel,
    ) -> Result<ContentVersions, InstallError> {
        let site = source.site();
        let cached = self
            .installer
            .shared
            .cache
            .lookup(vec![ProjectKey {
                source: site.clone(),
                id: project_id.to_owned(),
            }])
            .await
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
            .installer
            .game_of(record.as_ref())?
            .ok_or(InstallError::NotInstalled)?;
        let target = target_for(&game, &project.kind)?;
        let listed = source.files(project_id, &target, page).await?;
        let entries = self.entries(record.as_ref(), &added).await?;
        let wanted = ProjectKey {
            source: site,
            id: project.id.clone(),
        };
        let installed = entries
            .iter()
            .filter(|entry| entry.project_key().as_ref() == Some(&wanted))
            .find_map(|entry| installed_file_id(entry, &added));
        let held = installed.as_deref();
        let newest = if page.page == 0 && settles_newest(&listed, held, level) {
            let finished = |file: &ContentFile| level.admits(&file.release_type);
            newest_among(&listed.files, held, |_| true, finished).cloned()
        } else {
            newest_file(source, project_id, &target, held, level).await?
        };
        Ok(ContentVersions {
            files: listed.files,
            pagination: listed.pagination,
            target,
            installed,
            newest,
        })
    }

    /// For every entry whose project lives on `source`'s site, the newer file finished enough for `level` when there is one: from the cache first, asked of the site for entries the cache has never answered for at this level or, with `refresh`, answered more than a day ago. A site that does not answer leaves the cached answers and marks them stale.
    pub(crate) async fn content_updates(
        self,
        source: &impl ContentSource,
        refresh: bool,
        level: ReleaseLevel,
    ) -> Result<ContentUpdates, InstallError> {
        let cache = &self.installer.shared.cache;
        let (record, added) = self.record_and_added().await?;
        let Some(game) = self.installer.game_of(record.as_ref())? else {
            return Ok(ContentUpdates::default());
        };
        let target = target_of(&game);
        let target_key = format!("{}/{}", target_key(&target), level.name());
        let site = source.site();
        let entries = self.entries(record.as_ref(), &added).await?;
        let installed = installed_on(&site, &entries, record.as_ref(), &added);
        if installed.is_empty() {
            return Ok(ContentUpdates::default());
        }

        let cached = cache
            .lookup_updates(
                site.clone(),
                &target_key,
                installed.iter().map(|(_, file)| file.clone()).collect(),
            )
            .await;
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
            match source.newest(&wanted, &target, level).await {
                Ok(newest) => {
                    let learned = learn(wanted, newest, &mut answers);
                    cache.remember_updates(site, &target_key, learned).await;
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

    /// `content_updates` of two sites, asked at the same time: the updates of `first` and then of `second`, each with its site.
    pub async fn content_updates_of_both(
        self,
        first: &impl ContentSource,
        second: &impl ContentSource,
        refresh: bool,
        level: ReleaseLevel,
    ) -> Result<ContentUpdateRows, InstallError> {
        let (from_first, from_second) = tokio::join!(
            self.content_updates(first, refresh, level),
            self.content_updates(second, refresh, level),
        );
        let mut rows = ContentUpdateRows::default();
        for (source, answer) in [(first.site(), from_first?), (second.site(), from_second?)] {
            rows.stale |= answer.stale;
            let updates = answer.updates.into_iter();
            rows.updates.extend(updates.map(|update| ContentUpdateRow {
                source: source.clone(),
                update,
            }));
        }
        Ok(rows)
    }
}

fn installed_on(
    site: &ProjectSource,
    entries: &[ContentEntry],
    record: Option<&PackRecord>,
    added: &Added,
) -> Vec<(String, InstalledContent)> {
    let hashes: HashMap<String, Sha1> = record
        .into_iter()
        .flat_map(|record| record.files.iter())
        .map(|file| (key(&file.file.path), file.file.sha1))
        .collect();
    let mut installed: Vec<(String, InstalledContent)> = Vec::new();
    for entry in entries {
        let Some(ProjectKey {
            source: entry_site,
            id: project_id,
        }) = entry.project_key()
        else {
            continue;
        };
        if entry_site != *site {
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
    installed
}

fn learn(
    wanted: Vec<InstalledContent>,
    newest: Vec<NewestFile>,
    answers: &mut HashMap<(String, String), Option<NewestFile>>,
) -> Vec<(InstalledContent, Option<NewestFile>)> {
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
    learned
}

#[cfg(test)]
pub(crate) mod tests;
