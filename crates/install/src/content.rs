use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use launcher_api::{ContentDependency, PackFileSource, PackFolder, Project, ProjectSource};
use launcher_content::{ContentSource, HashedFile};
use serde::{Deserialize, Serialize};

use crate::{
    cache::{CachedHashes, CachedIdentity, CachedInspection, IdentityAnswer, ProjectCache},
    error::{with_causes, InstallError},
    hash::{self, Sha1},
    inspect::{self, FileInfo},
    layout::safe_relative,
    marker::{self, Versioned},
    pack::{key, toggled, PackRecord, DISABLED_SUFFIX},
};

pub(crate) const ADDED_FILE: &str = "added.json";
/// Where content is downloaded to before it is moved into its folder.
pub(crate) const CONTENT_STAGING_DIR: &str = "content.new";
/// The folders of the instance that hold content.
pub(crate) const FOLDERS: [PackFolder; 3] = [
    PackFolder::Mods,
    PackFolder::Resourcepacks,
    PackFolder::Shaderpacks,
];

/// Where content a player added through the launcher comes from, with the IDs to look it up again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "source",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub enum AddedSource {
    Curseforge {
        project_id: u64,
        file_id: u64,
    },
    Modrinth {
        project_id: String,
        version_id: String,
    },
}

/// One mod, resource pack or shader the player added through the launcher, as the instance records it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddedFile {
    #[serde(flatten)]
    pub source: AddedSource,
    /// Relative to the instance, with forward slashes, as the launcher put the file there.
    pub path: String,
    pub size: u64,
    pub sha1: Sha1,
    /// In seconds since 1970.
    pub added_at: u64,
    /// What the file's site said the file needs or works with, when it was installed.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dependencies: Vec<ContentDependency>,
}

impl AddedFile {
    pub(crate) fn project_key(&self) -> (ProjectSource, String) {
        match &self.source {
            AddedSource::Curseforge { project_id, .. } => {
                (ProjectSource::Curseforge, project_id.to_string())
            }
            AddedSource::Modrinth { project_id, .. } => {
                (ProjectSource::Modrinth, project_id.clone())
            }
        }
    }

    pub(crate) fn file_id(&self) -> String {
        match &self.source {
            AddedSource::Curseforge { file_id, .. } => file_id.to_string(),
            AddedSource::Modrinth { version_id, .. } => version_id.clone(),
        }
    }

    pub(crate) fn is_at(&self, path: &str) -> bool {
        let key_of = key(path);
        key(&self.path) == key_of || key(&toggled(&self.path)) == key_of
    }
}

/// Which of the pack's files a choice is about: its project, so a release that replaces the file keeps the choice, or the file itself when the app knows no project for it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(untagged, rename_all_fields = "camelCase")]
pub enum ChoiceOf {
    Project {
        source: ProjectSource,
        project_id: String,
    },
    File {
        file_id: u64,
    },
}

/// Another file of the same project that the player put in the place of the pack's file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Replacement {
    /// CurseForge's file ID, or Modrinth's version ID.
    pub file_id: String,
    /// The pack's file it took the place of. A release that ships that same file leaves the choice alone, whichever is newer.
    pub pack_file_id: u64,
    pub file_name: String,
    pub size: u64,
    pub sha1: Sha1,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dependencies: Vec<ContentDependency>,
    /// In seconds since 1970.
    pub replaced_at: u64,
}

/// What the player chose for one of the pack's own files. The check before the game keeps to it, a pack update keeps it, Repair forgets it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Choice {
    #[serde(flatten)]
    pub of: ChoiceOf,
    /// Switched on or off, whatever the pack ships.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaced_by: Option<Replacement>,
    /// The player deleted the file. Kept by project, it covers every file of the project a release ships, so a newer file stays deleted too; a file of a project the pack ships several files of is kept by the file itself, and a newer file of it comes back.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub removed: bool,
}

impl Choice {
    fn is_about(&self, project: Option<&(ProjectSource, String)>, file_id: u64) -> bool {
        match &self.of {
            ChoiceOf::Project { source, project_id } => {
                project.is_some_and(|(of_source, of_id)| of_source == source && of_id == project_id)
            }
            ChoiceOf::File { file_id: of } => *of == file_id,
        }
    }

    fn says_nothing(&self) -> bool {
        self.enabled.is_none() && self.replaced_by.is_none() && !self.removed
    }
}

/// The instance's record of what the player did to its content: the files added through the launcher, and the choices about the pack's own files.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Added {
    pub files: Vec<AddedFile>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub choices: Vec<Choice>,
}

impl Versioned for Added {
    const FORMAT: u32 = 1;
}

impl Added {
    /// The choice about a pack file: by its project when one is known, else by the file itself.
    pub(crate) fn choice_for(
        &self,
        project: Option<&(ProjectSource, String)>,
        file_id: u64,
    ) -> Option<&Choice> {
        self.choices
            .iter()
            .find(|choice| choice.is_about(project, file_id))
    }

    /// Whether the player deleted this pack file: its whole project, or the file itself.
    pub(crate) fn has_removed(&self, project: &(ProjectSource, String), file_id: u64) -> bool {
        self.choices
            .iter()
            .any(|choice| choice.removed && choice.is_about(Some(project), file_id))
    }

    /// Changes the choice about a pack file, making it when there is none. A choice that then says nothing is dropped.
    pub(crate) fn choose(
        &mut self,
        project: Option<(ProjectSource, String)>,
        file_id: u64,
        change: impl FnOnce(&mut Choice),
    ) {
        let found = self
            .choices
            .iter()
            .position(|choice| choice.is_about(project.as_ref(), file_id));
        let index = match found {
            Some(index) => index,
            None => {
                let of = match project {
                    Some((source, project_id)) => ChoiceOf::Project { source, project_id },
                    None => ChoiceOf::File { file_id },
                };
                self.choices.push(Choice {
                    of,
                    enabled: None,
                    replaced_by: None,
                    removed: false,
                });
                self.choices.len() - 1
            }
        };
        change(&mut self.choices[index]);
        if self.choices[index].says_nothing() {
            self.choices.remove(index);
        }
    }

    /// Forgets every added file that is at `path`, switched on or off.
    pub(crate) fn forget_at(&mut self, path: &str) -> bool {
        let before = self.files.len();
        self.files.retain(|file| !file.is_at(path));
        self.files.len() != before
    }
}

/// Where a file of an instance came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "origin",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum ContentOrigin {
    /// The installed pack release shipped it. For a CurseForge file the project and the source are known once the app has been asked about the file; a file of a pack that lists its files by path and hash alone, like a Modrinth pack, has no ID and no project, and `matched` names the project a site matched its hash to while the contents are listed. `replaced_by` names the file the player put in the pack's place, by its ID on the project's site.
    Pack {
        file_id: Option<u64>,
        project_id: Option<u64>,
        source: Option<PackFileSource>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        replaced_by: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        matched: Option<Identified>,
    },
    /// The player added it through the launcher.
    Added {
        #[serde(flatten)]
        source: AddedSource,
        added_at: u64,
    },
    /// The player, or the game, put it into the folder, and no site has matched it to a project yet: once one does, the file is recorded as added.
    ByHand,
}

/// Which project and file a site matched a file to by its hash.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Identified {
    pub source: ProjectSource,
    pub project_id: String,
    /// CurseForge's file ID, or Modrinth's version ID.
    pub file_id: String,
}

/// What an entry of a content folder is on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum EntryKind {
    File,
    /// An unpacked resource pack or shader.
    Folder,
}

/// One mod, resource pack or shader an instance holds, as its folder has it right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentEntry {
    pub folder: PackFolder,
    pub kind: EntryKind,
    /// The name in the folder, without the ending that switches a file off.
    pub name: String,
    /// Relative to the instance, with forward slashes.
    pub path: String,
    /// Of the file, or of everything inside for a folder.
    pub size: u64,
    pub enabled: bool,
    pub origin: ContentOrigin,
}

/// One entry of the instance as the window shows it: the entry itself, and what the app, the cache and the file say about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentItem {
    #[serde(flatten)]
    pub entry: ContentEntry,
    /// The project's name, else what the file calls itself, else the file's name without its ending.
    pub title: String,
    pub version: Option<String>,
    pub author: Option<String>,
    pub summary: Option<String>,
    /// The project's picture, as the app gave its address.
    pub icon_url: Option<String>,
    /// The entry inside the file, or the file inside the folder, that holds the file's own logo.
    pub logo: Option<String>,
    pub page_url: Option<String>,
}

impl ContentEntry {
    /// The project the entry belongs to, when a record names one.
    pub fn project_key(&self) -> Option<(ProjectSource, String)> {
        match &self.origin {
            ContentOrigin::Pack {
                project_id: Some(id),
                ..
            } => Some((ProjectSource::Curseforge, id.to_string())),
            ContentOrigin::Pack {
                matched: Some(found),
                ..
            } => Some((found.source.clone(), found.project_id.clone())),
            ContentOrigin::Pack { .. } | ContentOrigin::ByHand => None,
            ContentOrigin::Added { source, .. } => Some(match source {
                AddedSource::Curseforge { project_id, .. } => {
                    (ProjectSource::Curseforge, project_id.to_string())
                }
                AddedSource::Modrinth { project_id, .. } => {
                    (ProjectSource::Modrinth, project_id.clone())
                }
            }),
        }
    }

    /// The CurseForge file ID of a pack file.
    pub fn pack_file_id(&self) -> Option<u64> {
        match self.origin {
            ContentOrigin::Pack { file_id, .. } => file_id,
            _ => None,
        }
    }
}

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
    let known: HashMap<String, CachedIdentity> = match cache.lookup_identities(sha1s.clone()).await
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
    let mut found: HashMap<String, (Identified, Vec<ContentDependency>)> = HashMap::new();
    let mut to_ask: Vec<Asking> = Vec::new();
    for sha1 in &sha1s {
        match known.get(sha1) {
            Some(CachedIdentity {
                identified: Some(identified),
                ..
            }) => {
                let by_hand = hashed.values().any(|hashes| hashes.sha1 == *sha1);
                let dependencies = match by_hand {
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
                let read = hashed.values().find(|hashes| hashes.sha1 == *sha1);
                let asking = Asking {
                    file: HashedFile {
                        sha1: sha1.clone(),
                        fingerprint: read.map_or(0, |hashes| hashes.fingerprint),
                    },
                    unknown_on,
                    since: fresh.map(|known| known.seen_at),
                    by_hand: read.is_some(),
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
                    learned(
                        &mut found,
                        &mut identification.projects,
                        &mut files,
                        answers,
                    );
                }
                None => identification.modrinth_failed = true,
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
                    learned(
                        &mut found,
                        &mut identification.projects,
                        &mut files,
                        answers,
                    );
                }
                None => identification.app_failed = true,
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
        if let Err(error) = cache.remember(identification.projects.clone()).await {
            log::warn!("the project cache did not keep the matched projects: {error}");
        }
    }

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

fn without_ending(name: &str) -> String {
    let lower = name.to_lowercase();
    for ending in [".jar", ".zip"] {
        if lower.ends_with(ending) {
            return name[..name.len() - ending.len()].to_owned();
        }
    }
    name.to_owned()
}

/// The logo of the entry at `path` in the instance, for the window. `path` is a content folder and a name, `entry` the logo the file names. Anything else is refused before the disk is touched.
pub async fn logo(
    instance: &Path,
    path: &str,
    entry: &str,
) -> io::Result<Option<(Vec<u8>, &'static str)>> {
    let (folder, name) = path
        .split_once('/')
        .ok_or_else(|| io::Error::other("no folder"))?;
    let known_folder = FOLDERS.iter().any(|known| known.name() == folder);
    let plain_name = !name.is_empty()
        && !name.contains(['/', '\\'])
        && safe_relative(name).is_some_and(|safe| safe.components().count() == 1);
    if !known_folder || !plain_name || safe_relative(entry).is_none() {
        return Err(io::Error::other("not a logo of this instance"));
    }
    let on_disk = instance.join(folder).join(name);
    let entry = entry.to_owned();
    tokio::task::spawn_blocking(move || {
        let kind = match std::fs::symlink_metadata(&on_disk) {
            Ok(found) if found.is_dir() => EntryKind::Folder,
            Ok(_) => EntryKind::File,
            Err(error) => return Err(error),
        };
        inspect::logo(&on_disk, kind, &entry)
    })
    .await
    .map_err(io::Error::other)?
}

struct Known {
    origin: ContentOrigin,
    size: u64,
    sha1: Sha1,
}

struct Claim {
    entry: usize,
    on_disk: PathBuf,
    exact: bool,
}

fn is_content(folder: PackFolder, kind: EntryKind, name: &str) -> bool {
    if name.starts_with('.') {
        return false;
    }
    let lower = name.to_lowercase();
    match (folder, kind) {
        (PackFolder::Mods, EntryKind::File) => lower.ends_with(".jar"),
        (PackFolder::Mods, EntryKind::Folder) => false,
        (_, EntryKind::File) => lower.ends_with(".zip"),
        (_, EntryKind::Folder) => true,
    }
}

fn is_gone(error: &io::Error) -> bool {
    error.kind() == io::ErrorKind::NotFound
}

/// Of two files that both answer to one recorded path, the one that is the recorded file: by size, then by hash, then the one at the recorded path itself.
fn recorded_one(claims: &[Claim], known: &Known) -> usize {
    let by_size: Vec<&Claim> = claims
        .iter()
        .filter(|claim| {
            std::fs::metadata(&claim.on_disk).is_ok_and(|found| found.len() == known.size)
        })
        .collect();
    let candidates = match by_size.len() {
        0 => claims.iter().collect(),
        _ => by_size,
    };
    if candidates.len() == 1 {
        return candidates[0].entry;
    }
    let by_hash: Vec<&Claim> = candidates
        .iter()
        .copied()
        .filter(|claim| Sha1::read(&claim.on_disk).is_ok_and(|sha1| sha1 == known.sha1))
        .collect();
    let candidates = match by_hash.len() {
        0 => candidates,
        _ => by_hash,
    };
    candidates
        .iter()
        .copied()
        .find(|claim| claim.exact)
        .unwrap_or(candidates[0])
        .entry
}

/// The player's record of the instance's content: what was added through the launcher and what was chosen about the pack's files. An instance without the record has neither. A record a newer launcher wrote is an error.
pub(crate) async fn added(instance: &Path) -> Result<Added, InstallError> {
    let record: Option<Added> = marker::read(&instance.join(ADDED_FILE)).await?;
    Ok(record.unwrap_or_default())
}

/// Writes the record, or removes it when it says nothing.
pub(crate) async fn write_added(instance: &Path, added: &Added) -> io::Result<()> {
    let path = instance.join(ADDED_FILE);
    if added.files.is_empty() && added.choices.is_empty() {
        return marker::remove(&path).await;
    }
    marker::write(&path, added).await
}

/// The content in the mods, resource packs and shaders folders of the instance, told apart by where it came from: a `.jar` in `mods`, a `.zip` or a folder in the other two, each with or without the ending that switches it off, and every file a record names whatever it is called. Hidden entries and what the game keeps next to the content (a loader's working folder, a shader's settings file) are left out. A file of the pack or of the added content is recognised whether the player switched it on or off since; when a file and its switched twin both answer to one recorded path, the one that matches the record by size, then by hash, is the recorded one and the other was put there by hand. An entry that vanishes while the folders are read is left out.
pub(crate) async fn list(
    instance: &Path,
    record: Option<&PackRecord>,
    added: &Added,
) -> io::Result<Vec<ContentEntry>> {
    let mut known = HashMap::new();
    for file in &added.files {
        let origin = ContentOrigin::Added {
            source: file.source.clone(),
            added_at: file.added_at,
        };
        let known_file = Known {
            origin,
            size: file.size,
            sha1: file.sha1,
        };
        known.insert(key(&file.path), known_file);
    }
    for file in record
        .map(|record| record.files.as_slice())
        .unwrap_or_default()
    {
        let project = file
            .project_id
            .map(|id| (ProjectSource::Curseforge, id.to_string()));
        let replaced_by = file
            .file_id
            .and_then(|file_id| added.choice_for(project.as_ref(), file_id))
            .and_then(|choice| choice.replaced_by.as_ref())
            .map(|replacement| replacement.file_id.clone());
        let origin = ContentOrigin::Pack {
            file_id: file.file_id,
            project_id: file.project_id,
            source: file.source.clone(),
            replaced_by,
            matched: None,
        };
        let known_file = Known {
            origin,
            size: file.file.size,
            sha1: file.file.sha1,
        };
        known.insert(key(&file.file.path), known_file);
    }
    let instance = instance.to_owned();
    let scan = move || {
        let mut entries: Vec<ContentEntry> = Vec::new();
        let mut claims: HashMap<String, Vec<Claim>> = HashMap::new();
        for folder in FOLDERS {
            let found = match std::fs::read_dir(instance.join(folder.name())) {
                Ok(found) => found,
                Err(error) if is_gone(&error) => continue,
                Err(error) => return Err(error),
            };
            for entry in found {
                let entry = entry?;
                let on_disk = entry.path();
                let found = entry.file_name().to_string_lossy().into_owned();
                let (kind, size) = match looked_at(&on_disk) {
                    Ok(looked) => looked,
                    Err(error) if is_gone(&error) => continue,
                    Err(error) => return Err(error),
                };
                let path = format!("{}/{found}", folder.name());
                let (name, enabled) = match found.strip_suffix(DISABLED_SUFFIX) {
                    Some(name) => (name.to_owned(), false),
                    None => (found.clone(), true),
                };
                let exact = key(&path);
                let twin = key(&toggled(&path));
                let recorded = [(&exact, true), (&twin, false)]
                    .into_iter()
                    .find(|(record_key, _)| known.contains_key(*record_key));
                if recorded.is_none() && !is_content(folder, kind, &name) {
                    continue;
                }
                let origin = match recorded {
                    Some((record_key, exact)) => {
                        let claim = Claim {
                            entry: entries.len(),
                            on_disk,
                            exact,
                        };
                        claims.entry(record_key.clone()).or_default().push(claim);
                        known[record_key].origin.clone()
                    }
                    None => ContentOrigin::ByHand,
                };
                entries.push(ContentEntry {
                    folder,
                    kind,
                    name,
                    path,
                    size,
                    enabled,
                    origin,
                });
            }
        }
        for (record_key, claims) in claims.iter().filter(|(_, claims)| claims.len() > 1) {
            let recorded = recorded_one(claims, &known[record_key]);
            for claim in claims.iter().filter(|claim| claim.entry != recorded) {
                entries[claim.entry].origin = ContentOrigin::ByHand;
            }
        }
        entries.sort_by_cached_key(|entry| {
            (
                entry.folder.name(),
                entry.name.to_lowercase(),
                entry.path.clone(),
            )
        });
        Ok(entries)
    };
    tokio::task::spawn_blocking(scan)
        .await
        .map_err(io::Error::other)?
}

fn looked_at(on_disk: &Path) -> io::Result<(EntryKind, u64)> {
    let found = std::fs::symlink_metadata(on_disk)?;
    match found.is_dir() {
        true => Ok((EntryKind::Folder, size_of_folder(on_disk.to_owned())?)),
        false => Ok((EntryKind::File, found.len())),
    }
}

fn size_of_folder(folder: PathBuf) -> io::Result<u64> {
    let mut folders = vec![folder];
    let mut size = 0;
    while let Some(folder) = folders.pop() {
        let entries = match std::fs::read_dir(folder) {
            Ok(entries) => entries,
            Err(error) if is_gone(&error) => continue,
            Err(error) => return Err(error),
        };
        for entry in entries {
            let entry = entry?;
            match std::fs::symlink_metadata(entry.path()) {
                Ok(found) if found.is_dir() => folders.push(entry.path()),
                Ok(found) => size += found.len(),
                Err(error) if is_gone(&error) => {}
                Err(error) => return Err(error),
            }
        }
    }
    Ok(size)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::{
        download::Downloader,
        pack::{
            self,
            tests::{publish_pack, MODS, OVERRIDES},
        },
        progress::Progress,
        testing::{archive_of, scratch_dir, Site},
    };

    const LOADER: &str = "neoforge-21.1.249";

    fn modrinth(path: &str, contents: &[u8]) -> AddedFile {
        AddedFile {
            source: AddedSource::Modrinth {
                project_id: "AANobbMI".into(),
                version_id: "mc1.21.1-0.6.0".into(),
            },
            path: path.to_owned(),
            size: contents.len() as u64,
            sha1: Sha1::of(contents),
            added_at: 1_790_000_000,
            dependencies: Vec::new(),
        }
    }

    fn only_files(files: Vec<AddedFile>) -> Added {
        Added {
            files,
            choices: Vec::new(),
        }
    }

    fn curseforge(path: &str, contents: &[u8]) -> AddedFile {
        AddedFile {
            source: AddedSource::Curseforge {
                project_id: 238222,
                file_id: 5_900_000,
            },
            path: path.to_owned(),
            size: contents.len() as u64,
            sha1: Sha1::of(contents),
            added_at: 1_790_000_001,
            dependencies: Vec::new(),
        }
    }

    fn write(instance: &Path, path: &str, contents: &[u8]) {
        let target = instance.join(path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, contents).unwrap();
    }

    async fn install_pack(instance: &Path, site: &Site) -> PackRecord {
        let source = publish_pack(site, "1.21.1", LOADER, &MODS, OVERRIDES);
        let downloader = Downloader::for_tests();
        let progress = Progress::new();
        let plan = pack::plan(
            instance,
            &downloader,
            &source,
            &source.pack(),
            false,
            None,
            &pack::tests::cache(),
        )
        .await
        .unwrap();
        progress.expect(plan.size());
        plan.install(&downloader, &progress, || Ok(()))
            .await
            .unwrap();
        pack::record(instance).await.unwrap().unwrap()
    }

    fn summary(entry: &ContentEntry) -> (String, bool, &'static str) {
        let origin = match entry.origin {
            ContentOrigin::Pack { .. } => "pack",
            ContentOrigin::Added { .. } => "added",
            ContentOrigin::ByHand => "by hand",
        };
        (entry.path.clone(), entry.enabled, origin)
    }

    #[tokio::test]
    async fn a_file_is_read_once_and_then_believed_from_the_cache_until_it_changes() {
        let instance = scratch_dir("content-inspection-cache");
        let toml = |version: &str| {
            format!(
                "modLoader = \"javafml\"\nloaderVersion = \"[4,)\"\n[[mods]]\nmodId = \"create\"\ndisplayName = \"Create\"\nversion = \"{version}\"\n"
            )
        };
        let jar = archive_of(&[("META-INF/neoforge.mods.toml", toml("6.0.6").as_bytes())]);
        write(&instance, "mods/create.jar", &jar);
        write(&instance, "mods/broken.jar", b"not a zip");
        let cache = ProjectCache::in_memory().unwrap();
        let entries = || async { list(&instance, None, &Added::default()).await.unwrap() };
        let version_of = |read: &[(ContentEntry, FileInfo)], path: &str| {
            read.iter()
                .find(|(entry, _)| entry.path == path)
                .and_then(|(_, info)| info.version.clone())
        };
        let listed = || {
            ["mods/broken.jar", "mods/create.jar"]
                .map(String::from)
                .into()
        };

        let read = inspect_entries(&instance, entries().await, &cache).await;
        assert_eq!(read.len(), 2);
        assert_eq!(
            version_of(&read, "mods/create.jar").as_deref(),
            Some("6.0.6")
        );
        assert_eq!(version_of(&read, "mods/broken.jar"), None);

        let key = instance.to_string_lossy().into_owned();
        let on_disk = cache.lookup_inspections(&key).await.unwrap();
        assert_eq!(on_disk.len(), 1, "what the file said is kept");
        assert_eq!(
            on_disk[0].path, "mods/create.jar",
            "a file that could not be read is not kept, so it is tried again"
        );
        let believed = CachedInspection {
            info: FileInfo {
                version: Some("from the cache".into()),
                ..on_disk[0].info.clone()
            },
            ..on_disk[0].clone()
        };
        cache
            .remember_inspections(&key, vec![believed.clone()], listed())
            .await;
        let again = inspect_entries(&instance, entries().await, &cache).await;
        assert_eq!(
            version_of(&again, "mods/create.jar").as_deref(),
            Some("from the cache"),
            "a file of the same size and time is not read again"
        );

        let changed = CachedInspection {
            size: believed.size + 1,
            ..believed
        };
        cache
            .remember_inspections(&key, vec![changed], listed())
            .await;
        let reread = inspect_entries(&instance, entries().await, &cache).await;
        assert_eq!(
            version_of(&reread, "mods/create.jar").as_deref(),
            Some("6.0.6"),
            "a file of another size is read again and replaces the row"
        );
        let kept = cache.lookup_inspections(&key).await.unwrap();
        assert_eq!(kept.len(), 1);
        assert_eq!(kept[0].info.version.as_deref(), Some("6.0.6"));

        std::fs::remove_file(instance.join("mods/broken.jar")).unwrap();
        let ghost = CachedInspection {
            path: "mods/ghost.jar".into(),
            ..kept[0].clone()
        };
        cache
            .remember_inspections(&key, vec![ghost], listed())
            .await;
        let settled = inspect_entries(&instance, entries().await, &cache).await;
        assert_eq!(settled.len(), 1);
        assert_eq!(
            cache
                .lookup_inspections(&key)
                .await
                .unwrap()
                .iter()
                .map(|row| row.path.clone())
                .collect::<Vec<_>>(),
            ["mods/create.jar"],
            "a listing that read nothing still forgets a file that is gone"
        );
    }

    #[tokio::test]
    async fn the_three_origins_are_told_apart_whatever_the_player_switched_since() {
        let instance = scratch_dir("content-origins");
        let site = Site::open().await;
        let record = install_pack(&instance, &site).await;
        let mods = instance.join("mods");
        std::fs::rename(
            mods.join("optional.jar.disabled"),
            mods.join("optional.jar"),
        )
        .unwrap();
        std::fs::rename(mods.join("create.jar"), mods.join("create.jar.disabled")).unwrap();
        write(&instance, "mods/sodium.jar", b"sodium");
        write(
            &instance,
            "resourcepacks/stay-true.zip.disabled",
            b"stay true",
        );
        let recorded = vec![
            modrinth("mods/sodium.jar", b"sodium"),
            curseforge("resourcepacks/stay-true.zip", b"stay true"),
        ];
        write_added(&instance, &only_files(recorded.clone()))
            .await
            .unwrap();
        write(&instance, "mods/Handmade.jar", b"by hand");
        write(&instance, "mods/old.jar.disabled", b"old");
        write(&instance, "mods/create.jar", b"create mod");
        write(
            &instance,
            "resourcepacks/faithful.zip.disabled",
            b"other textures",
        );
        write(&instance, "resourcepacks/unpacked/pack.mcmeta", b"{}");
        write(&instance, "resourcepacks/unpacked/assets/a.png", b"png");
        write(&instance, "mods/.connector/index", b"loader");
        write(&instance, "mods/readme.txt", b"not a mod");
        write(&instance, "shaderpacks/shader.zip.txt", b"shader settings");
        write(&instance, "shaderpacks/.hidden.zip", b"hidden");

        let added = added(&instance).await.unwrap();
        assert_eq!(added.files, recorded);
        let listed = list(&instance, Some(&record), &added).await.unwrap();

        let summaries: Vec<_> = listed.iter().map(summary).collect();
        let expected = [
            ("mods/create.jar", true, "pack"),
            ("mods/create.jar.disabled", false, "by hand"),
            ("mods/Handmade.jar", true, "by hand"),
            ("mods/old.jar.disabled", false, "by hand"),
            ("mods/optional.jar", true, "pack"),
            ("mods/sodium.jar", true, "added"),
            ("resourcepacks/faithful.zip", true, "pack"),
            ("resourcepacks/faithful.zip.disabled", false, "by hand"),
            ("resourcepacks/stay-true.zip.disabled", false, "added"),
            ("resourcepacks/unpacked", true, "by hand"),
            ("shaderpacks/shader.zip", true, "pack"),
        ];
        let expected: Vec<_> = expected
            .iter()
            .map(|(path, enabled, origin)| (path.to_string(), *enabled, *origin))
            .collect();
        assert_eq!(summaries, expected);

        let create = &listed[0];
        assert_eq!(create.folder, PackFolder::Mods);
        assert_eq!(create.kind, EntryKind::File);
        assert_eq!(create.name, "create.jar");
        assert_eq!(create.size, 10);
        assert_eq!(
            create.origin,
            ContentOrigin::Pack {
                file_id: Some(11),
                project_id: Some(1011),
                source: Some(PackFileSource::Curseforge),
                replaced_by: None,
                matched: None,
            }
        );
        assert_eq!(listed[1].name, "create.jar");
        assert_eq!(listed[4].name, "optional.jar");
        assert!(matches!(
            listed[4].origin,
            ContentOrigin::Pack {
                file_id: Some(12),
                ..
            }
        ));
        assert_eq!(
            listed[5].origin,
            ContentOrigin::Added {
                source: added.files[0].source.clone(),
                added_at: 1_790_000_000,
            }
        );
        assert_eq!(listed[7].size, 14);
        assert_eq!(listed[8].name, "stay-true.zip");
        assert_eq!(
            listed[8].origin,
            ContentOrigin::Added {
                source: added.files[1].source.clone(),
                added_at: 1_790_000_001,
            }
        );
        let unpacked = &listed[9];
        assert_eq!(unpacked.folder, PackFolder::Resourcepacks);
        assert_eq!(unpacked.kind, EntryKind::Folder);
        assert_eq!(unpacked.size, 2 + 3);
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn of_two_twins_the_one_that_matches_the_record_is_the_recorded_file() {
        let instance = scratch_dir("content-twins");
        let site = Site::open().await;
        let record = install_pack(&instance, &site).await;
        let mods = instance.join("mods");
        std::fs::rename(mods.join("create.jar"), mods.join("create.jar.disabled")).unwrap();
        write(
            &instance,
            "mods/create.jar",
            b"the player's build of create",
        );
        write(&instance, "shaderpacks/shader.zip.disabled", b"shadeX");
        write(
            &instance,
            "resourcepacks/faithful.zip.disabled",
            b"textures",
        );

        let listed = list(&instance, Some(&record), &Added::default())
            .await
            .unwrap();

        let summaries: Vec<_> = listed.iter().map(summary).collect();
        let expected = [
            ("mods/create.jar", true, "by hand"),
            ("mods/create.jar.disabled", false, "pack"),
            ("mods/optional.jar.disabled", false, "pack"),
            ("resourcepacks/faithful.zip", true, "pack"),
            ("resourcepacks/faithful.zip.disabled", false, "by hand"),
            ("shaderpacks/shader.zip", true, "pack"),
            ("shaderpacks/shader.zip.disabled", false, "by hand"),
        ];
        let expected: Vec<_> = expected
            .iter()
            .map(|(path, enabled, origin)| (path.to_string(), *enabled, *origin))
            .collect();
        assert_eq!(summaries, expected);
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn logo_is_served_only_from_a_content_folder_of_the_instance() {
        let instance = scratch_dir("content-logo");
        let png = b"\x89PNG\r\n\x1a\nfake";
        write(
            &instance,
            "mods/handmade.jar",
            &crate::testing::archive_of(&[("logo.png", png), ("readme.txt", b"text")]),
        );
        write(&instance, "resourcepacks/unpacked/pack.png", png);
        write(
            &instance,
            "config/secret.jar",
            &crate::testing::archive_of(&[("logo.png", png)]),
        );

        let served = logo(&instance, "mods/handmade.jar", "logo.png")
            .await
            .unwrap();
        assert_eq!(served, Some((png.to_vec(), "image/png")));
        let served = logo(&instance, "resourcepacks/unpacked", "pack.png")
            .await
            .unwrap();
        assert_eq!(served, Some((png.to_vec(), "image/png")));
        assert_eq!(
            logo(&instance, "mods/handmade.jar", "readme.txt")
                .await
                .unwrap(),
            None
        );
        assert_eq!(
            logo(&instance, "mods/handmade.jar", "missing.png")
                .await
                .unwrap(),
            None
        );
        for (path, entry) in [
            ("config/secret.jar", "logo.png"),
            ("mods/../config/secret.jar", "logo.png"),
            ("mods/handmade.jar", "../pack.json"),
            ("mods", "logo.png"),
            ("mods/", "logo.png"),
            ("handmade.jar", "logo.png"),
            ("mods/sub/handmade.jar", "logo.png"),
        ] {
            assert!(
                logo(&instance, path, entry).await.is_err(),
                "{path} {entry}"
            );
        }
        assert!(logo(&instance, "mods/gone.jar", "logo.png").await.is_err());
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn without_a_pack_and_a_record_everything_was_put_there_by_hand() {
        let instance = scratch_dir("content-by-hand");
        write(&instance, "mods/handmade.jar", b"by hand");

        let added = added(&instance).await.unwrap();
        let listed = list(&instance, None, &added).await.unwrap();

        assert_eq!(added, Added::default());
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].path, "mods/handmade.jar");
        assert_eq!(listed[0].origin, ContentOrigin::ByHand);
        assert!(list(&instance.join("missing"), None, &Added::default())
            .await
            .unwrap()
            .is_empty());
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn added_record_is_written_as_the_other_records_and_read_back() {
        let instance = scratch_dir("content-added-record");
        let files = vec![
            modrinth("mods/sodium.jar", b"sodium"),
            curseforge("shaderpacks/bsl.zip", b"bsl"),
        ];

        write_added(&instance, &only_files(files.clone()))
            .await
            .unwrap();

        let written: serde_json::Value =
            serde_json::from_slice(&std::fs::read(instance.join(ADDED_FILE)).unwrap()).unwrap();
        assert_eq!(
            written,
            json!({
                "format": 1,
                "files": [
                    {"source": "modrinth", "projectId": "AANobbMI", "versionId": "mc1.21.1-0.6.0", "path": "mods/sodium.jar", "size": 6, "sha1": Sha1::of(b"sodium").to_string(), "addedAt": 1_790_000_000},
                    {"source": "curseforge", "projectId": 238222, "fileId": 5_900_000, "path": "shaderpacks/bsl.zip", "size": 3, "sha1": Sha1::of(b"bsl").to_string(), "addedAt": 1_790_000_001}
                ]
            })
        );
        assert_eq!(added(&instance).await.unwrap().files, files);

        write_added(&instance, &Added::default()).await.unwrap();
        assert!(!instance.join(ADDED_FILE).exists());
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn choices_are_kept_per_project_or_per_file_and_an_empty_one_is_dropped() {
        let instance = scratch_dir("content-choices");
        let create = (ProjectSource::Curseforge, "1011".to_owned());
        let mut added = Added::default();
        added.choose(Some(create.clone()), 11, |choice| {
            choice.enabled = Some(false);
        });
        added.choose(None, 99, |choice| {
            choice.enabled = Some(true);
        });
        added.choose(Some(create.clone()), 11, |choice| {
            choice.replaced_by = Some(Replacement {
                file_id: "7000".into(),
                pack_file_id: 11,
                file_name: "create-7.jar".into(),
                size: 3,
                sha1: Sha1::of(b"new"),
                dependencies: Vec::new(),
                replaced_at: 5,
            });
        });
        added.choose(None, 77, |choice| choice.removed = true);
        write_added(&instance, &added).await.unwrap();

        let written: serde_json::Value =
            serde_json::from_slice(&std::fs::read(instance.join(ADDED_FILE)).unwrap()).unwrap();
        assert_eq!(
            written["choices"],
            json!([
                {"source": "curseforge", "projectId": "1011", "enabled": false, "replacedBy": {"fileId": "7000", "packFileId": 11, "fileName": "create-7.jar", "size": 3, "sha1": Sha1::of(b"new").to_string(), "replacedAt": 5}},
                {"fileId": 99, "enabled": true},
                {"fileId": 77, "removed": true}
            ])
        );
        let read = super::added(&instance).await.unwrap();
        assert_eq!(read, added);
        assert_eq!(
            read.choice_for(Some(&create), 5).unwrap().enabled,
            Some(false)
        );
        assert!(read.choice_for(None, 11).is_none());
        assert_eq!(read.choice_for(None, 99).unwrap().enabled, Some(true));

        added.choose(None, 99, |choice| choice.enabled = None);
        added.choose(None, 77, |choice| choice.removed = false);
        added.choose(Some(create), 11, |choice| {
            choice.enabled = None;
            choice.replaced_by = None;
        });
        assert!(added.choices.is_empty());
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn added_record_of_a_newer_launcher_is_refused() {
        let instance = scratch_dir("content-added-newer");
        std::fs::write(
            instance.join(ADDED_FILE),
            br#"{"format":2,"files":[],"groups":[]}"#,
        )
        .unwrap();

        let result = added(&instance).await;

        assert!(matches!(result, Err(InstallError::NewerLauncher)));
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[test]
    fn an_entry_is_told_to_the_ui_with_its_origin_flat() {
        let entry = ContentEntry {
            folder: PackFolder::Mods,
            kind: EntryKind::File,
            name: "sodium.jar".into(),
            path: "mods/sodium.jar.disabled".into(),
            size: 6,
            enabled: false,
            origin: ContentOrigin::Added {
                source: AddedSource::Modrinth {
                    project_id: "AANobbMI".into(),
                    version_id: "mc1.21.1-0.6.0".into(),
                },
                added_at: 1_790_000_000,
            },
        };
        assert_eq!(
            serde_json::to_value(&entry).unwrap(),
            json!({
                "folder": "mods",
                "kind": "file",
                "name": "sodium.jar",
                "path": "mods/sodium.jar.disabled",
                "size": 6,
                "enabled": false,
                "origin": {"origin": "added", "source": "modrinth", "projectId": "AANobbMI", "versionId": "mc1.21.1-0.6.0", "addedAt": 1_790_000_000}
            })
        );

        let pack = ContentOrigin::Pack {
            file_id: Some(11),
            project_id: None,
            source: None,
            replaced_by: None,
            matched: None,
        };
        assert_eq!(
            serde_json::to_value(&pack).unwrap(),
            json!({"origin": "pack", "fileId": 11, "projectId": null, "source": null})
        );
        let listed = ContentOrigin::Pack {
            file_id: None,
            project_id: None,
            source: None,
            replaced_by: None,
            matched: None,
        };
        assert_eq!(
            serde_json::to_value(&listed).unwrap(),
            json!({"origin": "pack", "fileId": null, "projectId": null, "source": null})
        );
        let matched = ContentOrigin::Pack {
            file_id: None,
            project_id: None,
            source: None,
            replaced_by: None,
            matched: Some(Identified {
                source: ProjectSource::Modrinth,
                project_id: "AANobbMI".into(),
                file_id: "mc1.21.1-0.6.0".into(),
            }),
        };
        assert_eq!(
            serde_json::to_value(&matched).unwrap(),
            json!({
                "origin": "pack",
                "fileId": null,
                "projectId": null,
                "source": null,
                "matched": {"source": "modrinth", "projectId": "AANobbMI", "fileId": "mc1.21.1-0.6.0"}
            })
        );
        assert_eq!(
            serde_json::to_value(ContentOrigin::ByHand).unwrap(),
            json!({"origin": "by-hand"})
        );
    }
}
