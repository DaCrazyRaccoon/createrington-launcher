use std::collections::{HashMap, HashSet};

use launcher_api::{PackSource, Project, ProjectSource};
use launcher_content::ContentSource;
use serde::Serialize;

use crate::{
    cache::CachedFile,
    cfpack,
    content::{self, AddedFile, AddedSource, ContentEntry, ContentItem, ContentOrigin},
    error::{with_causes, InstallError},
    identify::{self, Matched},
    installer::{seconds_now, Installer, DETAILS_TIMEOUT, PROJECTS_FRESH_FOR_SECS},
    instance::Origin,
};

/// What an instance holds, as `ContentsListing::contents` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contents {
    pub items: Vec<ContentItem>,
    /// Some pack files are named from a project the app last described over a day ago, and the app may be asked about them now: a call with `refresh` asks it, once a day per instance.
    pub stale: bool,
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

    /// Every mod, resource pack and shader the instance holds, where each came from and what is known about it: the app's word on its project from the cache, else what the file says about itself. The app is asked, once and for `DETAILS_TIMEOUT` at most, about the pack files the cache has never heard of; a file the app knows no project for is remembered as such and not asked about again for a day. Which project a pack file belongs to never changes, so a file the cache places is not asked about again; the project itself ages: a file whose project the app last described over a day ago is shown from the cache and, when the app may be asked, reported as stale. With `refresh`, or in the same batch as files the cache has never heard of, the app is asked about those files too, once a day per instance and run of the launcher, whether it answers or not. When the app does not answer, the files are shown by what they say themselves and it is left alone for a minute. At the same time every file put there by hand is matched to its project by its hash, on `modrinth` first and on `curseforge` for the rest, as `content::identify_entries` says, and a matched file is recorded as if it had been added through the launcher. The files of a pack that lists them by path and hash alone are matched on `modrinth` by the hash the record has, and shown with the project found.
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

        let pack_ids: Vec<u64> = entries
            .iter()
            .filter_map(ContentEntry::pack_file_id)
            .collect();
        let files = match cache.lookup_files(pack_ids.clone()).await {
            Ok(files) => files,
            Err(error) => {
                log::warn!("the project cache did not answer: {error}");
                Vec::new()
            }
        };
        let pack_keys: Vec<_> = files
            .iter()
            .filter_map(|file| file.project.clone())
            .collect();
        let mut projects: HashMap<(ProjectSource, String), Project> = HashMap::new();
        let mut project_seen_at: HashMap<(ProjectSource, String), u64> = HashMap::new();
        let cache_answered = match cache.lookup(pack_keys).await {
            Ok(cached) => {
                for cached in cached {
                    let key = (cached.project.source.clone(), cached.project.id.clone());
                    project_seen_at.insert(key.clone(), cached.seen_at);
                    projects.insert(key, cached.project);
                }
                true
            }
            Err(error) => {
                log::warn!("the project cache did not answer: {error}");
                false
            }
        };
        let now = seconds_now();
        let known: HashMap<u64, &CachedFile> =
            files.iter().map(|file| (file.file_id, file)).collect();
        let mut wanted = Vec::new();
        let mut aged = Vec::new();
        for id in &pack_ids {
            match known.get(id) {
                None => wanted.push(*id),
                Some(file) => {
                    let seen_at = match &file.project {
                        Some(key) if cache_answered => {
                            project_seen_at.get(key).copied().unwrap_or_default()
                        }
                        _ => file.seen_at,
                    };
                    if now.saturating_sub(seen_at) >= PROJECTS_FRESH_FOR_SECS {
                        aged.push(*id);
                    }
                }
            }
        }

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
        let identifying = identify::identify_entries(
            instance,
            &entries,
            record.as_ref(),
            cache,
            modrinth,
            curseforge,
            installer.may_ask_modrinth(),
            installer.may_ask_fingerprints(),
        );
        let asking = async {
            if wanted.is_empty() || !ask_app {
                return None;
            }
            let answer = match &installer.instance.origin {
                Origin::Curseforge { .. } => tokio::time::timeout(
                    DETAILS_TIMEOUT,
                    cfpack::resolve(&wanted, curseforge, None),
                )
                .await
                .map(|answer| answer.map_err(|error| with_causes(&error))),
                _ => tokio::time::timeout(DETAILS_TIMEOUT, source.resolve_pack_files(&wanted))
                    .await
                    .map(|answer| answer.map_err(|error| with_causes(&error))),
            };
            Some(answer)
        };
        let (identification, asked) = tokio::join!(identifying, asking);
        if identification.modrinth_failed {
            installer.modrinth_failed();
        }
        if identification.app_failed {
            installer.fingerprints_failed();
        }
        let mut pack_projects: HashSet<(ProjectSource, String)> = files
            .iter()
            .filter_map(|file| file.project.clone())
            .collect();
        if let Some(Ok(Ok(answer))) = &asked {
            for file in &answer.files {
                if let Some(project) = &file.project {
                    pack_projects.insert((project.source.clone(), project.id.clone()));
                }
            }
        }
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
        match cache.lookup(keys).await {
            Ok(cached) => {
                for cached in cached {
                    let key = (cached.project.source.clone(), cached.project.id.clone());
                    projects.insert(key, cached.project);
                }
            }
            Err(error) => log::warn!("the project cache did not answer: {error}"),
        }
        let mut by_file_id: HashMap<u64, Project> = files
            .iter()
            .filter_map(|file| {
                let project = projects.get(file.project.as_ref()?)?;
                Some((file.file_id, project.clone()))
            })
            .collect();
        for project in identification.projects {
            let key = (project.source.clone(), project.id.clone());
            projects.insert(key, project);
        }

        match asked {
            None => {}
            Some(Ok(Ok(answer))) => {
                cache.remember_files(&answer).await;
                for file in answer.files {
                    if let Some(project) = file.project {
                        let key = (project.source.clone(), project.id.clone());
                        projects.insert(key, project.clone());
                        by_file_id.insert(file.file_id, project);
                    }
                }
            }
            Some(Ok(Err(error))) => {
                log::warn!("nobody said what the installed files are: {error}");
                installer.projects_failed();
            }
            Some(Err(_)) => {
                log::warn!(
                    "the app did not say what the installed files are within {} s",
                    DETAILS_TIMEOUT.as_secs()
                );
                installer.projects_failed();
            }
        }
        let inspected = identify::inspect_entries(instance, entries, cache).await;
        Ok(Contents {
            items: identify::describe(inspected, projects, by_file_id),
            stale,
        })
    }

    /// Records every file put there by hand that a site matched as if it had been added through the launcher, with the file's dependencies as the site named them, so it is updated, replaced and removed like one from now on. A match whose project another entry already holds (a file of the pack, a file added before, or an earlier match of this listing) is left alone: the rest of the crate keeps one entry per project, and the pack's copy would take the place of the player's on the next install. Skipped while the instance is busy: the next listing records it from the cache. A file that changed or went while the sites were asked is left for the next listing too. The entries of recorded files are told as added.
    async fn record_matched(
        self,
        entries: &mut [ContentEntry],
        matched: Vec<Matched>,
        pack_projects: &HashSet<(ProjectSource, String)>,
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
        let mut held: HashSet<(ProjectSource, String)> = entries
            .iter()
            .filter_map(ContentEntry::project_key)
            .collect();
        held.extend(added.files.iter().map(AddedFile::project_key));
        held.extend(pack_projects.iter().cloned());
        let added_at = seconds_now();
        let mut recorded: Vec<(usize, AddedSource)> = Vec::new();
        for found in matched {
            let entry = &entries[found.index];
            if added.files.iter().any(|file| file.is_at(&entry.path)) {
                continue;
            }
            let key = (
                found.identified.source.clone(),
                found.identified.project_id.clone(),
            );
            if held.contains(&key) {
                log::info!(
                    "{} was put there by hand and is a file of {} on {}, which the modpack holds already: left as it is",
                    entry.path,
                    key.1,
                    key.0.name()
                );
                continue;
            }
            let unchanged = identify::stat(instance, entry)
                .is_some_and(|(size, modified)| size == found.size && modified == found.modified);
            if !unchanged {
                log::debug!(
                    "{} changed while the sites were asked, it is looked at again next time",
                    entry.path
                );
                continue;
            }
            let identified = found.identified;
            let source = match identified.source {
                ProjectSource::Curseforge => {
                    match (identified.project_id.parse(), identified.file_id.parse()) {
                        (Ok(project_id), Ok(file_id)) => AddedSource::Curseforge {
                            project_id,
                            file_id,
                        },
                        _ => continue,
                    }
                }
                ProjectSource::Modrinth => AddedSource::Modrinth {
                    project_id: identified.project_id,
                    version_id: identified.file_id,
                },
                ProjectSource::Other(_) => continue,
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
