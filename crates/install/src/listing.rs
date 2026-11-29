use std::{
    collections::{HashMap, HashSet},
    path::Path,
};

use launcher_api::{PackFiles, PackSource, Project};
use launcher_content::ContentSource;
use launcher_core::{causes::with_causes, files::blocking_or_none};
use serde::Serialize;
use tokio::time::error::Elapsed;

use crate::{
    cache::{CachedFile, ProjectCache},
    cfpack,
    content::{
        self, AddedFile, AddedSource, ContentEntry, ContentItem, ContentOrigin, ContentPath,
    },
    error::InstallError,
    identify::{self, Matched},
    installer::{seconds_now, Installer, DETAILS_TIMEOUT, PROJECTS_FRESH_FOR_SECS},
    instance::Origin,
    project_key::ProjectKey,
};

/// What an instance holds, as `ContentsListing::contents` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contents {
    pub items: Vec<ContentItem>,
    /// Some pack files are named from a project the app last described over a day ago, and the app may be asked about them now: a call with `refresh` asks it, once a day per instance.
    pub stale: bool,
}

type Asked = Result<Result<PackFiles, String>, Elapsed>;

struct KnownPackFiles {
    files: Vec<CachedFile>,
    projects: HashMap<ProjectKey, Project>,
    wanted: Vec<u64>,
    aged: Vec<u64>,
}

async fn known_pack_files(cache: &ProjectCache, entries: &[ContentEntry]) -> KnownPackFiles {
    let pack_ids: Vec<u64> = entries
        .iter()
        .filter_map(ContentEntry::pack_file_id)
        .collect();
    let files = cache.lookup_files(pack_ids.clone()).await;
    let pack_keys: Vec<_> = files
        .iter()
        .filter_map(|file| file.project.clone())
        .collect();
    let mut projects: HashMap<ProjectKey, Project> = HashMap::new();
    let mut project_seen_at: HashMap<ProjectKey, u64> = HashMap::new();
    for cached in cache.lookup(pack_keys).await {
        let key = ProjectKey::of(&cached.project);
        project_seen_at.insert(key.clone(), cached.seen_at);
        projects.insert(key, cached.project);
    }
    let now = seconds_now();
    let known: HashMap<u64, &CachedFile> = files.iter().map(|file| (file.file_id, file)).collect();
    let mut wanted = Vec::new();
    let mut aged = Vec::new();
    for id in &pack_ids {
        match known.get(id) {
            None => wanted.push(*id),
            Some(file) => {
                let seen_at = match &file.project {
                    Some(key) => project_seen_at.get(key).copied().unwrap_or_default(),
                    None => file.seen_at,
                };
                if now.saturating_sub(seen_at) >= PROJECTS_FRESH_FOR_SECS {
                    aged.push(*id);
                }
            }
        }
    }
    KnownPackFiles {
        files,
        projects,
        wanted,
        aged,
    }
}

fn pack_projects_of(files: &[CachedFile], asked: Option<&Asked>) -> HashSet<ProjectKey> {
    let mut pack_projects: HashSet<ProjectKey> = files
        .iter()
        .filter_map(|file| file.project.clone())
        .collect();
    if let Some(Ok(Ok(answer))) = asked {
        for file in &answer.files {
            if let Some(project) = &file.project {
                pack_projects.insert(ProjectKey::of(project));
            }
        }
    }
    pack_projects
}

async fn stat_matched(
    instance: &Path,
    entries: &[ContentEntry],
    matched: &[Matched],
) -> Vec<Option<(u64, u64)>> {
    let root = instance.to_owned();
    let looked_at: Vec<ContentEntry> = matched
        .iter()
        .map(|found| entries[found.index].clone())
        .collect();
    blocking_or_none("the look at the matched files", move || {
        let stat = |entry| identify::stat(&root, entry);
        looked_at.iter().map(stat).collect()
    })
    .await
    .unwrap_or_default()
}

/// Every mod, resource pack and shader one instance holds, listed with what the cache, the app and the sites know about each.
#[derive(Clone, Copy)]
pub struct ContentsListing<'a> {
    installer: &'a Installer,
}

impl<'a> ContentsListing<'a> {
    pub(crate) fn new(installer: &'a Installer) -> Self {
        Self { installer }
    }

    /// Every mod, resource pack and shader the instance holds, where each came from and what is known about it: the app's word on its project from the cache, else what the file says about itself. The app is asked, once and for `DETAILS_TIMEOUT` at most, about the pack files the cache has never heard of; a file the app knows no project for is remembered as such and not asked about again for a day. Which project a pack file belongs to never changes, so a file the cache places is not asked about again; the project itself ages: a file whose project the app last described over a day ago is shown from the cache and, when the app may be asked, reported as stale. With `refresh`, or in the same batch as files the cache has never heard of, the app is asked about those files too, once a day per instance and run of the launcher, whether it answers or not. When the app does not answer, the files are shown by what they say themselves and it is left alone for a minute. At the same time every file put there by hand is matched to its project by its hash, on `modrinth` first and on `curseforge` for the rest, as `identify::identify_entries` says, and a matched file is recorded as if it had been added through the launcher. The files of a pack that lists them by path and hash alone are matched on `modrinth` by the hash the record has, and shown with the project found.
    pub async fn contents(
        self,
        source: &impl PackSource,
        modrinth: &impl ContentSource,
        curseforge: &impl ContentSource,
        refresh: bool,
    ) -> Result<Contents, InstallError> {
        let installer = self.installer;
        let cache = &installer.shared.cache;
        let record = installer.record().await?;
        let instance = installer.instance.folder();
        let added = content::added(instance).await?;
        let mut entries = content::list(instance, record.as_ref(), &added)
            .await
            .map_err(InstallError::Disk)?;

        let KnownPackFiles {
            files,
            mut projects,
            mut wanted,
            aged,
        } = known_pack_files(cache, &entries).await;
        let ask_app = installer.may_ask_about_projects();
        let refreshing = (refresh || !wanted.is_empty())
            && !aged.is_empty()
            && ask_app
            && installer.begin_contents_refresh();
        if refreshing {
            log::info!(
                "asking the app anew about {} pack files whose projects aged",
                aged.len()
            );
            wanted.extend(aged.iter().copied());
        }
        let stale = !aged.is_empty() && !refreshing && ask_app && installer.may_refresh_contents();
        let sites = installer.sites(modrinth, curseforge);
        let identifying = identify::identify_entries(instance, &entries, record.as_ref(), &sites);
        let asking = async {
            match wanted.is_empty() || !ask_app {
                true => None,
                false => Some(self.ask_about(source, curseforge, &wanted).await),
            }
        };
        let (identification, asked) = tokio::join!(identifying, asking);
        if identification.modrinth_failed {
            installer.modrinth_failed();
        }
        if identification.app_failed {
            installer.fingerprints_failed();
        }
        let pack_projects = pack_projects_of(&files, asked.as_ref());
        for (index, found) in identification.pack_files {
            if let ContentOrigin::Pack { matched, .. } = &mut entries[index].origin {
                *matched = Some(found);
            }
        }
        self.record_matched(&mut entries, identification.matched, &pack_projects)
            .await;

        let keys: Vec<_> = entries
            .iter()
            .filter_map(ContentEntry::project_key)
            .filter(|key| !projects.contains_key(key))
            .collect();
        for cached in cache.lookup(keys).await {
            projects.insert(ProjectKey::of(&cached.project), cached.project);
        }
        let mut by_file_id: HashMap<u64, Project> = files
            .iter()
            .filter_map(|file| {
                let project = projects.get(file.project.as_ref()?)?;
                Some((file.file_id, project.clone()))
            })
            .collect();
        for project in identification.projects {
            projects.insert(ProjectKey::of(&project), project);
        }
        if let Some(answer) = self.answer_or_back_off(asked) {
            cache.remember_files(&answer).await;
            for file in answer.files {
                if let Some(project) = file.project {
                    projects.insert(ProjectKey::of(&project), project.clone());
                    by_file_id.insert(file.file_id, project);
                }
            }
        }
        let inspected = identify::inspect_entries(instance, entries, cache).await;
        Ok(Contents {
            items: identify::describe(inspected, projects, by_file_id),
            stale,
        })
    }

    async fn ask_about(
        self,
        source: &impl PackSource,
        curseforge: &impl ContentSource,
        wanted: &[u64],
    ) -> Asked {
        match &self.installer.instance.origin {
            Origin::Curseforge { .. } => {
                tokio::time::timeout(DETAILS_TIMEOUT, cfpack::resolve(wanted, curseforge, None))
                    .await
                    .map(|answer| answer.map_err(|error| with_causes(&error)))
            }
            _ => tokio::time::timeout(DETAILS_TIMEOUT, source.resolve_pack_files(wanted))
                .await
                .map(|answer| answer.map_err(|error| with_causes(&error))),
        }
    }

    fn answer_or_back_off(self, asked: Option<Asked>) -> Option<PackFiles> {
        match asked? {
            Ok(Ok(answer)) => Some(answer),
            Ok(Err(error)) => {
                log::warn!("nobody said what the installed files are: {error}");
                self.installer.projects_failed();
                None
            }
            Err(_) => {
                log::warn!(
                    "the app did not say what the installed files are within {} s",
                    DETAILS_TIMEOUT.as_secs()
                );
                self.installer.projects_failed();
                None
            }
        }
    }

    async fn record_matched(
        self,
        entries: &mut [ContentEntry],
        matched: Vec<Matched>,
        pack_projects: &HashSet<ProjectKey>,
    ) {
        if matched.is_empty() {
            return;
        }
        let Ok(_running) = self.installer.claim() else {
            log::debug!("the instance is busy, the matched files are recorded next time");
            return;
        };
        let instance = self.installer.instance.folder();
        let mut added = match content::added(instance).await {
            Ok(added) => added,
            Err(error) => {
                log::warn!("the matched files could not be recorded: {error}");
                return;
            }
        };
        let mut held: HashSet<ProjectKey> = entries
            .iter()
            .filter_map(ContentEntry::project_key)
            .collect();
        held.extend(added.files.iter().map(AddedFile::project_key));
        held.extend(pack_projects.iter().cloned());
        let added_at = seconds_now();
        let stats = stat_matched(instance, entries, &matched).await;
        let mut recorded: Vec<(usize, AddedSource)> = Vec::new();
        for (found, stat) in matched.into_iter().zip(stats) {
            let entry = &entries[found.index];
            if added.files.iter().any(|file| file.is_at(&entry.path)) {
                continue;
            }
            if ContentPath::parse(&entry.path).is_none() {
                log::debug!(
                    "{} has a name the record of added content does not take, it stays put there by hand",
                    entry.path
                );
                continue;
            }
            let key = found.identified.project_key();
            if held.contains(&key) {
                log::info!(
                    "{} was put there by hand and is a file of {} on {}, which the modpack holds already: left as it is",
                    entry.path,
                    key.id,
                    key.source.name()
                );
                continue;
            }
            let unchanged = stat
                .is_some_and(|(size, modified)| size == found.size && modified == found.modified);
            if !unchanged {
                log::debug!(
                    "{} changed while the sites were asked, it is looked at again next time",
                    entry.path
                );
                continue;
            }
            let identified = &found.identified;
            let Some(source) = AddedSource::of(
                &identified.source,
                &identified.project_id,
                &identified.file_id,
            ) else {
                continue;
            };
            log::info!(
                "{} was put there by hand and is a file of {:?}, recorded as added",
                entry.path,
                source
            );
            added.files.push(AddedFile {
                source: source.clone(),
                path: entry.path.clone(),
                size: entry.size,
                sha1: found.sha1,
                added_at,
                dependencies: found.dependencies,
            });
            held.insert(key);
            recorded.push((found.index, source));
        }
        if recorded.is_empty() {
            return;
        }
        if let Err(error) = content::write_added(instance, &added).await {
            log::warn!("the matched files could not be recorded: {error}");
            return;
        }
        for (index, source) in recorded {
            entries[index].origin = ContentOrigin::Added { source, added_at };
        }
    }
}
