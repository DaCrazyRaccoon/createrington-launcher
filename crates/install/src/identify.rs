use std::{
    collections::{HashMap, HashSet},
    path::Path,
    time::{Duration, Instant},
};

use launcher_api::{ContentDependency, Project, ProjectSource};
use launcher_content::{ContentSource, HashedFile};

use crate::{
    cache::{CachedHashes, CachedIdentity, CachedInspection, IdentityAnswer, ProjectCache},
    content::{ContentEntry, ContentItem, ContentOrigin, EntryKind, Identified},
    error::with_causes,
    hash::{self, Sha1},
    inspect::{self, FileInfo},
    pack::{key, toggled, PackRecord},
};

/// How long the listing waits for a site to say what the files are. Nothing the game needs depends on the answer.
const IDENTIFY_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a site's word that it does not know a hash is believed before the site is asked again: a file published later is found then.
pub(crate) const UNKNOWN_FOR_SECS: u64 = 24 * 60 * 60;

/// One file put there by hand that a site matched, with what to record about it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Matched {
    /// Of the entry among the entries that were given.
    pub index: usize,
    /// The size and modification time (nanoseconds since 1970) the file had when its hashes were read: it is recorded only while it still has them.
    pub size: u64,
    pub modified: u64,
    pub sha1: Sha1,
    pub identified: Identified,
    pub dependencies: Vec<ContentDependency>,
}

/// What matching the files put there by hand and the pack files listed by hash gave: the matches, the projects learned, and which site failed to answer.
#[derive(Debug, Default)]
pub(crate) struct Identification {
    pub matched: Vec<Matched>,
    /// The pack files a site matched, each by its index among the entries that were given.
    pub pack_files: Vec<(usize, Identified)>,
    pub projects: Vec<Project>,
    pub modrinth_failed: bool,
    pub app_failed: bool,
}

/// What `match_hashes` gave: each hash the cache or a site knows with its match and dependencies, the projects the sites described, and which site failed to answer.
#[derive(Debug, Default)]
pub(crate) struct HashMatches {
    pub found: HashMap<String, (Identified, Vec<ContentDependency>)>,
    pub projects: Vec<Project>,
    pub modrinth_failed: bool,
    pub app_failed: bool,
}

/// A hash to ask the sites about, with what is still believed about it.
struct Asking {
    file: HashedFile,
    /// The sites that said within the day that they do not know it.
    unknown_on: Vec<ProjectSource>,
    /// When the first of them said so, kept so their day does not start over.
    since: Option<u64>,
    /// A file put there by hand has the hash, so CurseForge may be asked about it too: a pack file's hash comes from the record and has no fingerprint.
    by_hand: bool,
}

impl Asking {
    fn needs(&self, site: &ProjectSource) -> bool {
        !self.unknown_on.contains(site)
    }

    fn may_ask(&self, site: &ProjectSource) -> bool {
        self.needs(site) && (*site != ProjectSource::Curseforge || self.by_hand)
    }
}

/// Which project and file each file put there by hand is, by its hashes: from the cache for a hash matched before, else from Modrinth first, since it answers for everyone, and CurseForge through the app only for what Modrinth said it does not know, now or within the day, each site only when `ask_modrinth` or `ask_app` allows and both within `IDENTIFY_TIMEOUT` together. The files of a pack that lists them by path and hash alone are matched the same way by the SHA-1 in `record`, on Modrinth only, without reading them. A match is kept by hash for good; a site's answer that it does not know a hash is kept for a day, and only that site is spared the question meanwhile. A site that fails or takes too long is logged and nothing is believed about the hashes it was asked about: while Modrinth is not answering, CurseForge is not asked either, so a file Modrinth publishes is never recorded as CurseForge's because of one outage. The hashes themselves are kept per file, so a file is read once until it changes. The entries are left as they are: the caller records the matches.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn identify_entries(
    instance: &Path,
    entries: &[ContentEntry],
    record: Option<&PackRecord>,
    cache: &ProjectCache,
    modrinth: &impl ContentSource,
    curseforge: &impl ContentSource,
    ask_modrinth: bool,
    ask_app: bool,
) -> Identification {
    let mut identification = Identification::default();
    let candidates: Vec<usize> = entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| entry.kind == EntryKind::File && entry.origin == ContentOrigin::ByHand)
        .map(|(index, _)| index)
        .collect();
    let pack_files = pack_files_by_hash(entries, record);
    if candidates.is_empty() && pack_files.is_empty() {
        return identification;
    }
    let hashed = match candidates.is_empty() {
        true => HashMap::new(),
        false => hash_entries(instance, entries, &candidates, cache).await,
    };
    let mut sha1s: Vec<String> = Vec::new();
    let pack_sha1s = pack_files.iter().map(|(_, sha1)| sha1);
    for sha1 in hashed.values().map(|hashes| &hashes.sha1).chain(pack_sha1s) {
        if !sha1s.contains(sha1) {
            sha1s.push(sha1.clone());
        }
    }
    let read: HashMap<String, u32> = hashed
        .values()
        .map(|hashes| (hashes.sha1.clone(), hashes.fingerprint))
        .collect();
    let matches = match_hashes(
        &sha1s,
        &read,
        cache,
        modrinth,
        curseforge,
        ask_modrinth,
        ask_app,
    )
    .await;
    identification.projects = matches.projects;
    identification.modrinth_failed = matches.modrinth_failed;
    identification.app_failed = matches.app_failed;
    let found = matches.found;

    for index in candidates {
        let Some(hashes) = hashed.get(&index) else {
            continue;
        };
        let Some((identified, dependencies)) = found.get(&hashes.sha1) else {
            continue;
        };
        let Ok(sha1) = hashes.sha1.parse::<Sha1>() else {
            continue;
        };
        identification.matched.push(Matched {
            index,
            size: hashes.size,
            modified: hashes.modified,
            sha1,
            identified: identified.clone(),
            dependencies: dependencies.clone(),
        });
    }
    for (index, sha1) in pack_files {
        if let Some((identified, _)) = found.get(&sha1) {
            identification.pack_files.push((index, identified.clone()));
        }
    }
    identification
}

/// Which project and file each of `sha1s` is, as `identify_entries` says: from the cache, else Modrinth first and CurseForge through the app for the rest, within `IDENTIFY_TIMEOUT` together. `read` holds CurseForge's fingerprint of every hash read off a file: only those are asked on CurseForge, and only theirs come with the dependencies the cache keeps.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn match_hashes(
    sha1s: &[String],
    read: &HashMap<String, u32>,
    cache: &ProjectCache,
    modrinth: &impl ContentSource,
    curseforge: &impl ContentSource,
    ask_modrinth: bool,
    ask_app: bool,
) -> HashMatches {
    let mut matches = HashMatches::default();
    if sha1s.is_empty() {
        return matches;
    }
    let known: HashMap<String, CachedIdentity> = match cache.lookup_identities(sha1s.to_vec()).await
    {
        Ok(found) => found
            .into_iter()
            .map(|found| (found.sha1.clone(), found))
            .collect(),
        Err(error) => {
            log::warn!("the project cache did not answer: {error}");
            HashMap::new()
        }
    };
    let now = crate::installer::seconds_now();
    let found = &mut matches.found;
    let mut to_ask: Vec<Asking> = Vec::new();
    for sha1 in sha1s {
        match known.get(sha1) {
            Some(CachedIdentity {
                identified: Some(identified),
                ..
            }) => {
                let dependencies = match read.contains_key(sha1) {
                    true => cache
                        .lookup_dependencies(identified.source.clone(), &identified.file_id)
                        .await
                        .unwrap_or_else(|error| {
                            log::warn!("the project cache did not answer: {error}");
                            Vec::new()
                        }),
                    false => Vec::new(),
                };
                found.insert(sha1.clone(), (identified.clone(), dependencies));
            }
            other => {
                let fresh =
                    other.filter(|known| now.saturating_sub(known.seen_at) < UNKNOWN_FOR_SECS);
                let unknown_on = fresh
                    .map(|known| known.unknown_on.clone())
                    .unwrap_or_default();
                let fingerprint = read.get(sha1).copied();
                let asking = Asking {
                    file: HashedFile {
                        sha1: sha1.clone(),
                        fingerprint: fingerprint.unwrap_or_default(),
                    },
                    unknown_on,
                    since: fresh.map(|known| known.seen_at),
                    by_hand: fingerprint.is_some(),
                };
                if asking.may_ask(&ProjectSource::Modrinth)
                    || asking.may_ask(&ProjectSource::Curseforge)
                {
                    to_ask.push(asking);
                }
            }
        }
    }

    if !to_ask.is_empty() {
        let deadline = Instant::now() + IDENTIFY_TIMEOUT;
        let mut answered: Vec<ProjectSource> = Vec::new();
        let mut files: Vec<launcher_api::ContentFile> = Vec::new();
        let on_modrinth: Vec<HashedFile> = to_ask
            .iter()
            .filter(|asking| asking.needs(&ProjectSource::Modrinth))
            .map(|asking| asking.file.clone())
            .collect();
        if ask_modrinth && !on_modrinth.is_empty() {
            match ask_site(modrinth, &on_modrinth, deadline).await {
                Some(answers) => {
                    answered.push(ProjectSource::Modrinth);
                    learned(found, &mut matches.projects, &mut files, answers);
                }
                None => matches.modrinth_failed = true,
            }
        }
        let modrinth_answered = answered.contains(&ProjectSource::Modrinth);
        let modrinth_said =
            |asking: &Asking| !asking.needs(&ProjectSource::Modrinth) || modrinth_answered;
        let on_curseforge: Vec<HashedFile> = to_ask
            .iter()
            .filter(|asking| {
                asking.may_ask(&ProjectSource::Curseforge)
                    && !found.contains_key(&asking.file.sha1)
                    && modrinth_said(asking)
            })
            .map(|asking| asking.file.clone())
            .collect();
        if ask_app && !on_curseforge.is_empty() {
            match ask_site(curseforge, &on_curseforge, deadline).await {
                Some(answers) => {
                    answered.push(ProjectSource::Curseforge);
                    learned(found, &mut matches.projects, &mut files, answers);
                }
                None => matches.app_failed = true,
            }
        }
        let mut remembered = Vec::new();
        for asking in &to_ask {
            let sha1 = asking.file.sha1.clone();
            if let Some((identified, _)) = found.get(&sha1) {
                remembered.push(IdentityAnswer {
                    sha1,
                    identified: Some(identified.clone()),
                    unknown_on: Vec::new(),
                    since: None,
                });
                continue;
            }
            let mut unknown_on = asking.unknown_on.clone();
            for site in &answered {
                let asked = *site != ProjectSource::Curseforge || modrinth_said(asking);
                if asked && asking.may_ask(site) {
                    unknown_on.push(site.clone());
                }
            }
            if unknown_on.len() != asking.unknown_on.len() {
                remembered.push(IdentityAnswer {
                    sha1,
                    identified: None,
                    unknown_on,
                    since: asking.since,
                });
            }
        }
        cache.remember_identities(remembered).await;
        cache.remember_dependencies(&files).await;
        if let Err(error) = cache.remember(matches.projects.clone()).await {
            log::warn!("the project cache did not keep the matched projects: {error}");
        }
    }
    matches
}

/// The pack files among the entries that the record names by path and hash alone, each by its index with the SHA-1 the record has for it.
fn pack_files_by_hash(
    entries: &[ContentEntry],
    record: Option<&PackRecord>,
) -> Vec<(usize, String)> {
    let recorded: HashMap<String, Sha1> = record
        .map(|record| record.files.as_slice())
        .unwrap_or_default()
        .iter()
        .filter(|file| file.file_id.is_none())
        .map(|file| (key(&file.file.path), file.file.sha1))
        .collect();
    entries
        .iter()
        .enumerate()
        .filter(|(_, entry)| {
            entry.kind == EntryKind::File
                && matches!(entry.origin, ContentOrigin::Pack { file_id: None, .. })
        })
        .filter_map(|(index, entry)| {
            let sha1 = recorded
                .get(&key(&entry.path))
                .or_else(|| recorded.get(&key(&toggled(&entry.path))))?;
            Some((index, sha1.to_string()))
        })
        .collect()
}

/// One site asked until the deadline. `None` when it failed or took too long, which is logged.
async fn ask_site(
    site: &impl ContentSource,
    files: &[HashedFile],
    deadline: Instant,
) -> Option<Vec<launcher_content::IdentifiedFile>> {
    let name = site.site();
    let left = deadline.saturating_duration_since(Instant::now());
    match tokio::time::timeout(left, site.identify(files)).await {
        Ok(Ok(answers)) => {
            log::debug!(
                "{} matched {} of {} files by their hashes",
                name.name(),
                answers.len(),
                files.len()
            );
            Some(answers)
        }
        Ok(Err(error)) => {
            log::warn!(
                "{} did not say what the files are by their hashes: {}",
                name.name(),
                with_causes(&error)
            );
            None
        }
        Err(_) => {
            log::warn!(
                "{} did not say what the files are by their hashes within {} s",
                name.name(),
                IDENTIFY_TIMEOUT.as_secs()
            );
            None
        }
    }
}

fn learned(
    found: &mut HashMap<String, (Identified, Vec<ContentDependency>)>,
    projects: &mut Vec<Project>,
    files: &mut Vec<launcher_api::ContentFile>,
    answers: Vec<launcher_content::IdentifiedFile>,
) {
    for answer in answers {
        if found.contains_key(&answer.sha1) {
            continue;
        }
        let identified = Identified {
            source: answer.project.source.clone(),
            project_id: answer.project.id.clone(),
            file_id: answer.file.id.clone(),
        };
        found.insert(answer.sha1, (identified, answer.file.dependencies.clone()));
        files.push(answer.file);
        if !projects
            .iter()
            .any(|known| known.source == answer.project.source && known.id == answer.project.id)
        {
            projects.push(answer.project);
        }
    }
}

/// The hashes of these entries, by index: from the cache for a file at the same size and modification time, read off the disk for the rest and kept for next time. A file that could not be read is left out.
async fn hash_entries(
    instance: &Path,
    entries: &[ContentEntry],
    candidates: &[usize],
    cache: &ProjectCache,
) -> HashMap<usize, CachedHashes> {
    let key = instance.to_string_lossy().into_owned();
    let known: HashMap<String, CachedHashes> = match cache.lookup_hashes(&key).await {
        Ok(found) => found
            .into_iter()
            .map(|found| (found.path.clone(), found))
            .collect(),
        Err(error) => {
            log::warn!("the project cache did not answer: {error}");
            HashMap::new()
        }
    };
    let root = instance.to_owned();
    let to_hash: Vec<(usize, ContentEntry)> = candidates
        .iter()
        .map(|&index| (index, entries[index].clone()))
        .collect();
    let hashed = tokio::task::spawn_blocking(move || {
        let mut hashed = HashMap::new();
        let mut read = Vec::new();
        for (index, entry) in to_hash {
            let Some((size, modified)) = stat(&root, &entry) else {
                continue;
            };
            let cached = known
                .get(&entry.path)
                .filter(|found| found.size == size && found.modified == modified);
            if let Some(found) = cached {
                hashed.insert(index, found.clone());
                continue;
            }
            match hash::hashes_of(&root.join(&entry.path)) {
                Ok((sha1, fingerprint)) => {
                    let hashes = CachedHashes {
                        path: entry.path.clone(),
                        size,
                        modified,
                        sha1: sha1.to_string(),
                        fingerprint,
                    };
                    read.push(hashes.clone());
                    hashed.insert(index, hashes);
                }
                Err(error) => {
                    log::debug!("{} could not be hashed: {error}", entry.path);
                }
            }
        }
        (hashed, read)
    })
    .await;
    let (hashed, read) = match hashed {
        Ok(hashed) => hashed,
        Err(_) => {
            log::warn!("hashing the files put there by hand failed");
            return HashMap::new();
        }
    };
    if !read.is_empty() {
        log::debug!("hashed {} files put there by hand", read.len());
    }
    let listed: HashSet<String> = candidates
        .iter()
        .map(|&index| entries[index].path.clone())
        .collect();
    cache.remember_hashes(&key, read, listed).await;
    hashed
}

/// What every entry says about itself: from the cache for a file it holds at the same size and modification time, read off the disk for the rest, in parallel, and kept for next time. A folder is read every time, and a file that could not be read is not kept, so the next listing tries it again. Blocking work runs off the runtime.
pub(crate) async fn inspect_entries(
    instance: &Path,
    entries: Vec<ContentEntry>,
    cache: &ProjectCache,
) -> Vec<(ContentEntry, FileInfo)> {
    let key = instance.to_string_lossy().into_owned();
    let root = instance.to_owned();
    let stats = {
        let entries = entries.clone();
        tokio::task::spawn_blocking(move || {
            entries
                .iter()
                .map(|entry| {
                    (entry.kind == EntryKind::File)
                        .then(|| stat(&root, entry))
                        .flatten()
                })
                .collect::<Vec<Option<(u64, u64)>>>()
        })
        .await
        .unwrap_or_default()
    };
    let known: HashMap<String, CachedInspection> = match cache.lookup_inspections(&key).await {
        Ok(found) => found
            .into_iter()
            .map(|found| (found.path.clone(), found))
            .collect(),
        Err(error) => {
            log::warn!("the project cache did not answer: {error}");
            HashMap::new()
        }
    };
    let mut infos: Vec<Option<FileInfo>> = vec![None; entries.len()];
    let mut unread = Vec::new();
    for (index, entry) in entries.iter().enumerate() {
        let cached = stats
            .get(index)
            .copied()
            .flatten()
            .and_then(|(size, modified)| {
                let found = known.get(&entry.path)?;
                (found.size == size && found.modified == modified).then(|| found.info.clone())
            });
        match cached {
            Some(info) => infos[index] = Some(info),
            None => unread.push(index),
        }
    }
    let mut remembered = Vec::new();
    if !unread.is_empty() {
        let root = instance.to_owned();
        let to_read: Vec<ContentEntry> =
            unread.iter().map(|&index| entries[index].clone()).collect();
        let read = tokio::task::spawn_blocking(move || inspect_all(&root, &to_read))
            .await
            .unwrap_or_default();
        for (&index, (_, info)) in unread.iter().zip(read) {
            if let (Some((size, modified)), Some(info)) =
                (stats.get(index).copied().flatten(), &info)
            {
                remembered.push(CachedInspection {
                    path: entries[index].path.clone(),
                    size,
                    modified,
                    info: info.clone(),
                });
            }
            infos[index] = info;
        }
        log::debug!(
            "read {} of {} files of the instance, the rest from the cache",
            unread.len(),
            entries.len()
        );
    }
    let listed: HashSet<String> = entries.iter().map(|entry| entry.path.clone()).collect();
    cache.remember_inspections(&key, remembered, listed).await;
    entries
        .into_iter()
        .zip(infos)
        .map(|(entry, info)| (entry, info.unwrap_or_default()))
        .collect()
}

/// A file's size and modification time in nanoseconds since 1970, as the cache keys what it said.
pub(crate) fn stat(instance: &Path, entry: &ContentEntry) -> Option<(u64, u64)> {
    let metadata = std::fs::metadata(instance.join(&entry.path)).ok()?;
    let modified = metadata
        .modified()
        .ok()?
        .duration_since(std::time::UNIX_EPOCH)
        .ok()?
        .as_nanos();
    Some((metadata.len(), u64::try_from(modified).unwrap_or(u64::MAX)))
}

/// Puts what every entry says about itself together with what the app said about its project.
pub(crate) fn describe(
    inspected: Vec<(ContentEntry, FileInfo)>,
    projects: HashMap<(ProjectSource, String), Project>,
    by_file_id: HashMap<u64, Project>,
) -> Vec<ContentItem> {
    inspected
        .into_iter()
        .map(|(entry, info)| {
            let project = entry
                .pack_file_id()
                .and_then(|id| by_file_id.get(&id))
                .or_else(|| entry.project_key().and_then(|key| projects.get(&key)));
            let title = project
                .map(|project| project.name.clone())
                .or_else(|| info.name.clone())
                .unwrap_or_else(|| without_ending(&entry.name));
            ContentItem {
                title,
                version: info.version,
                author: project
                    .and_then(|project| project.author.clone())
                    .or(info.author),
                summary: project
                    .and_then(|project| project.summary.clone())
                    .or(info.summary),
                icon_url: project.and_then(|project| project.icon_url.clone()),
                logo: info.logo,
                page_url: project
                    .map(|project| project.url.clone())
                    .or(info.homepage)
                    .filter(|url| launcher_core::link::is_web_link(url)),
                entry,
            }
        })
        .collect()
}

fn inspect_all(instance: &Path, entries: &[ContentEntry]) -> Vec<(ContentEntry, Option<FileInfo>)> {
    let threads = std::thread::available_parallelism().map_or(4, |count| count.get().min(8));
    let chunk = entries.len().div_ceil(threads).max(1);
    let mut inspected = Vec::with_capacity(entries.len());
    std::thread::scope(|scope| {
        let workers: Vec<_> = entries
            .chunks(chunk)
            .map(|chunk| {
                let worker = scope.spawn(move || {
                    chunk
                        .iter()
                        .map(|entry| (entry.clone(), inspect_one(instance, entry)))
                        .collect::<Vec<_>>()
                });
                (chunk, worker)
            })
            .collect();
        for (chunk, worker) in workers {
            match worker.join() {
                Ok(done) => inspected.extend(done),
                Err(_) => {
                    log::warn!(
                        "reading {} files of the instance failed, they are listed by their names",
                        chunk.len()
                    );
                    inspected.extend(chunk.iter().map(|entry| (entry.clone(), None)));
                }
            }
        }
    });
    inspected
}

fn inspect_one(instance: &Path, entry: &ContentEntry) -> Option<FileInfo> {
    let path = instance.join(&entry.path);
    let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        inspect::inspect(&path, entry.folder, entry.kind)
    }));
    match read {
        Ok(Some(info)) => Some(info),
        Ok(None) => {
            log::debug!("{} could not be read, it is listed by its name", entry.path);
            None
        }
        Err(_) => {
            log::warn!("reading {} failed, it is listed by its name", entry.path);
            None
        }
    }
}

pub(crate) fn without_ending(name: &str) -> String {
    let lower = name.to_lowercase();
    for ending in [".jar", ".zip"] {
        if lower.ends_with(ending) {
            return name[..name.len() - ending.len()].to_owned();
        }
    }
    name.to_owned()
}
