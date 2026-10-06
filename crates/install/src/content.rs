use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
};

use launcher_api::{PackFileSource, PackFolder, Project, ProjectSource};
use serde::{Deserialize, Serialize};

use crate::{
    error::InstallError,
    hash::Sha1,
    inspect::{self, FileInfo},
    layout::safe_relative,
    marker::{self, Versioned},
    pack::{key, toggled, PackRecord, DISABLED_SUFFIX},
};

pub(crate) const ADDED_FILE: &str = "added.json";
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
pub enum ContentSource {
    Curseforge {
        project_id: u64,
        file_id: u64,
    },
    Modrinth {
        project_id: String,
        version_id: String,
    },
}

/// One mod, resource pack or shader the player added through the launcher, as the instance records it. Nothing writes these records yet: the screen for added content will.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddedFile {
    #[serde(flatten)]
    pub source: ContentSource,
    /// Relative to the instance, with forward slashes, as the launcher put the file there.
    pub path: String,
    pub size: u64,
    pub sha1: Sha1,
    /// In seconds since 1970.
    pub added_at: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct Added {
    files: Vec<AddedFile>,
}

impl Versioned for Added {
    const FORMAT: u32 = 1;
}

/// Where a file of an instance came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "origin",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum ContentOrigin {
    /// The installed pack release shipped it. The project and the source are known once the app has been asked about the file.
    Pack {
        file_id: u64,
        project_id: Option<u64>,
        source: Option<PackFileSource>,
    },
    /// The player added it through the launcher.
    Added {
        #[serde(flatten)]
        source: ContentSource,
        added_at: u64,
    },
    /// The player, or the game, put it into the folder.
    ByHand,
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
            ContentOrigin::Pack { .. } | ContentOrigin::ByHand => None,
            ContentOrigin::Added { source, .. } => Some(match source {
                ContentSource::Curseforge { project_id, .. } => {
                    (ProjectSource::Curseforge, project_id.to_string())
                }
                ContentSource::Modrinth { project_id, .. } => {
                    (ProjectSource::Modrinth, project_id.clone())
                }
            }),
        }
    }

    /// The CurseForge file ID of a pack file.
    pub fn pack_file_id(&self) -> Option<u64> {
        match self.origin {
            ContentOrigin::Pack { file_id, .. } => Some(file_id),
            _ => None,
        }
    }
}

/// Reads what every entry says about itself, in parallel, and puts it together with what the app said about its project. Blocking work runs off the runtime.
pub(crate) async fn describe(
    instance: &Path,
    entries: Vec<ContentEntry>,
    projects: HashMap<(ProjectSource, String), Project>,
    by_file_id: HashMap<u64, Project>,
) -> Vec<ContentItem> {
    let instance = instance.to_owned();
    let inspected = tokio::task::spawn_blocking(move || inspect_all(&instance, &entries))
        .await
        .unwrap_or_default();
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

fn inspect_all(instance: &Path, entries: &[ContentEntry]) -> Vec<(ContentEntry, FileInfo)> {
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
                    inspected.extend(
                        chunk
                            .iter()
                            .map(|entry| (entry.clone(), FileInfo::default())),
                    );
                }
            }
        }
    });
    inspected
}

fn inspect_one(instance: &Path, entry: &ContentEntry) -> FileInfo {
    let path = instance.join(&entry.path);
    let read = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        inspect::inspect(&path, entry.folder, entry.kind)
    }));
    read.unwrap_or_else(|_| {
        log::warn!("reading {} failed, it is listed by its name", entry.path);
        FileInfo::default()
    })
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

/// The content the player added through the launcher, as the instance records it. An instance without the record holds none. A record a newer launcher wrote is an error.
pub(crate) async fn added(instance: &Path) -> Result<Vec<AddedFile>, InstallError> {
    let record: Option<Added> = marker::read(&instance.join(ADDED_FILE)).await?;
    Ok(record.map(|added| added.files).unwrap_or_default())
}

#[cfg(test)]
pub(crate) async fn write_added(instance: &Path, files: Vec<AddedFile>) -> io::Result<()> {
    marker::write(&instance.join(ADDED_FILE), &Added { files }).await
}

/// The content in the mods, resource packs and shaders folders of the instance, told apart by where it came from: a `.jar` in `mods`, a `.zip` or a folder in the other two, each with or without the ending that switches it off, and every file a record names whatever it is called. Hidden entries and what the game keeps next to the content (a loader's working folder, a shader's settings file) are left out. A file of the pack or of the added content is recognised whether the player switched it on or off since; when a file and its switched twin both answer to one recorded path, the one that matches the record by size, then by hash, is the recorded one and the other was put there by hand. An entry that vanishes while the folders are read is left out.
pub(crate) async fn list(
    instance: &Path,
    record: Option<&PackRecord>,
    added: &[AddedFile],
) -> io::Result<Vec<ContentEntry>> {
    let mut known = HashMap::new();
    for file in added {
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
        let origin = ContentOrigin::Pack {
            file_id: file.file_id,
            project_id: file.project_id,
            source: file.source.clone(),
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
        testing::{scratch_dir, Site},
    };

    const LOADER: &str = "neoforge-21.1.249";

    fn modrinth(path: &str, contents: &[u8]) -> AddedFile {
        AddedFile {
            source: ContentSource::Modrinth {
                project_id: "AANobbMI".into(),
                version_id: "mc1.21.1-0.6.0".into(),
            },
            path: path.to_owned(),
            size: contents.len() as u64,
            sha1: Sha1::of(contents),
            added_at: 1_790_000_000,
        }
    }

    fn curseforge(path: &str, contents: &[u8]) -> AddedFile {
        AddedFile {
            source: ContentSource::Curseforge {
                project_id: 238222,
                file_id: 5_900_000,
            },
            path: path.to_owned(),
            size: contents.len() as u64,
            sha1: Sha1::of(contents),
            added_at: 1_790_000_001,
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
        write_added(&instance, recorded.clone()).await.unwrap();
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
        assert_eq!(added, recorded);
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
                file_id: 11,
                project_id: Some(1011),
                source: Some(PackFileSource::Curseforge),
            }
        );
        assert_eq!(listed[1].name, "create.jar");
        assert_eq!(listed[4].name, "optional.jar");
        assert!(matches!(
            listed[4].origin,
            ContentOrigin::Pack { file_id: 12, .. }
        ));
        assert_eq!(
            listed[5].origin,
            ContentOrigin::Added {
                source: added[0].source.clone(),
                added_at: 1_790_000_000,
            }
        );
        assert_eq!(listed[7].size, 14);
        assert_eq!(listed[8].name, "stay-true.zip");
        assert_eq!(
            listed[8].origin,
            ContentOrigin::Added {
                source: added[1].source.clone(),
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

        let listed = list(&instance, Some(&record), &[]).await.unwrap();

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

        assert!(added.is_empty());
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].path, "mods/handmade.jar");
        assert_eq!(listed[0].origin, ContentOrigin::ByHand);
        assert!(list(&instance.join("missing"), None, &[])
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

        write_added(&instance, files.clone()).await.unwrap();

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
        assert_eq!(added(&instance).await.unwrap(), files);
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
                source: ContentSource::Modrinth {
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
            file_id: 11,
            project_id: None,
            source: None,
        };
        assert_eq!(
            serde_json::to_value(&pack).unwrap(),
            json!({"origin": "pack", "fileId": 11, "projectId": null, "source": null})
        );
        assert_eq!(
            serde_json::to_value(ContentOrigin::ByHand).unwrap(),
            json!({"origin": "by-hand"})
        );
    }
}
