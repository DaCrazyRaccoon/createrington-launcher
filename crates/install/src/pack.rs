use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
};

use launcher_api::{
    Pack, PackFile, PackFileSource, PackFiles, PackFolder, PackSource, ProjectSource,
};
use serde::{Deserialize, Serialize};
use tokio::fs;

use crate::{
    archive::{self, Extract, Measured},
    cache::ProjectCache,
    content::{
        self, Added, AddedFile, AddedSource, EntryKind, ADDED_FILE, CONTENT_STAGING_DIR, FOLDERS,
    },
    download::{is_in_place, move_into_place, write_in_place, Batch, Download, Downloader, Hosts},
    error::{with_causes, InstallError, ManualFile},
    hash::Sha1,
    inspect,
    instance::INSTANCE_FILE,
    layout::safe_relative,
    loader::{GameVersion, Loader},
    marker::{self, InstalledFile, Versioned},
    mrpack::PACK_FILE,
    progress::Progress,
};

const RECORD_FILE: &str = "pack.json";
pub(crate) const ZIP_FILE: &str = "pack.zip";
pub(crate) const MANIFEST_ENTRY: &str = "manifest.json";
const MANIFEST_FILE: &str = "manifest.json";
const DEFAULT_OVERRIDES: &str = "overrides";
const APP_PROJECT_SOURCE: &str = "createrington";
pub(crate) const DISABLED_SUFFIX: &str = ".disabled";
const PLAYER_FILES: [&str; 2] = ["options.txt", "servers.dat"];
const SWAP_FILE: &str = "pack.installing.json";
const STAGING_DIR: &str = "pack.new";
/// What the overrides of one pack may hold together: its mods and resource packs are listed and downloaded, this is for what it ships next to them.
pub(crate) const MAX_OVERRIDES_BYTES: u64 = 4_000_000_000;
/// Marks an instance whose pack file is still being downloaded. One that carries it at the next start never got its pack and is removed.
pub(crate) const ADDING_FILE: &str = "pack.adding";
/// What a downloaded pack file is called next to the kept one until it takes the kept one's place.
const INCOMING_SUFFIX: &str = ".new";
const LAUNCHER_FILES: [&str; 13] = [
    RECORD_FILE,
    SWAP_FILE,
    ZIP_FILE,
    PACK_FILE,
    "pack.zip.new",
    "pack.mrpack.new",
    ADDING_FILE,
    STAGING_DIR,
    CONTENT_STAGING_DIR,
    MANIFEST_FILE,
    INSTANCE_FILE,
    ADDED_FILE,
    "launcher.json",
];

/// Where a pack file downloaded over the kept one at `kept` lands until it is read as a pack and takes the kept one's place.
pub(crate) fn incoming_pack_file(kept: &Path) -> PathBuf {
    let mut name = kept.file_name().unwrap_or_default().to_os_string();
    name.push(INCOMING_SUFFIX);
    kept.with_file_name(name)
}

/// Content of the player's that a pack install replaced with the pack's own copy, for the player to be told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Replaced {
    /// The project's name, else the file's.
    pub name: String,
    /// The path that is gone, relative to the instance.
    pub path: String,
}

/// What a pack install did beyond putting the release in place.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallOutcome {
    pub replaced: Vec<Replaced>,
}

/// The manifest of a pack zip in CurseForge's export format, as far as the install reads it.
#[derive(Deserialize)]
pub(crate) struct Manifest {
    #[serde(default)]
    pub(crate) name: String,
    #[serde(default)]
    pub(crate) version: String,
    pub(crate) minecraft: ManifestMinecraft,
    #[serde(default)]
    pub(crate) files: Vec<ManifestFile>,
    #[serde(default)]
    overrides: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct ManifestMinecraft {
    pub(crate) version: String,
    #[serde(rename = "modLoaders", default)]
    mod_loaders: Vec<ManifestLoader>,
}

#[derive(Deserialize)]
struct ManifestLoader {
    id: String,
    #[serde(default)]
    primary: bool,
}

#[derive(Deserialize)]
pub(crate) struct ManifestFile {
    #[serde(rename = "fileID")]
    pub(crate) file_id: u64,
    #[serde(default = "required_by_default")]
    pub(crate) required: bool,
}

fn required_by_default() -> bool {
    true
}

impl Manifest {
    /// The manifest of the zip at `path`, as shipped and as read. `Archive` when the zip cannot be read or has no manifest, `Response` for a manifest in a form this launcher does not read.
    pub(crate) async fn read(zip: &Path) -> Result<(Vec<u8>, Self), InstallError> {
        let shipped = archive::read(zip, &[MANIFEST_ENTRY]).await?.remove(0);
        let manifest = serde_json::from_slice(&shipped).map_err(InstallError::Response)?;
        Ok((shipped, manifest))
    }

    /// The loader the pack runs on, as the manifest names it: the primary one, else the first. `None` for plain Minecraft.
    pub(crate) fn loader(&self) -> Option<&str> {
        let loaders = &self.minecraft.mod_loaders;
        loaders
            .iter()
            .find(|loader| loader.primary)
            .or(loaders.first())
            .map(|loader| loader.id.as_str())
    }

    /// The IDs of the listed files, each once, in the manifest's order.
    pub(crate) fn file_ids(&self) -> Vec<u64> {
        let mut seen = HashSet::new();
        self.files
            .iter()
            .map(|file| file.file_id)
            .filter(|id| seen.insert(*id))
            .collect()
    }
}

/// The pack release an instance holds, with every file the launcher put there for it. Written last, so an instance with this record is completely installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PackRecord {
    pub version: String,
    /// The CurseForge ID of the release's zip. `None` for a release that came as a pack file the instance keeps, like a Modrinth pack.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub zip_file_id: Option<u64>,
    pub minecraft_version: String,
    /// The loader as the pack's manifest names it, like `neoforge-21.1.249`.
    pub loader: String,
    /// The player picked this release, so it stays when a newer one is out.
    #[serde(default)]
    pub kept: bool,
    /// Mods, resource packs and shaders, with paths relative to the instance.
    pub(crate) files: Vec<PackFileRecord>,
    /// The pack's overrides as it shipped them, whatever the player made of them since.
    overrides: Vec<InstalledFile>,
}

/// One mod, resource pack or shader the pack release shipped. The project and the source are the app's answer at the time they were recorded: for a file this install downloaded, the source that served the bytes; for a record completed later, or a file an update found in place, the source the app would pick now. A record from before the launcher kept them lacks both until the app is asked again. A file of a pack that lists its files by path and hash alone, like a Modrinth pack, has no CurseForge ID and no project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PackFileRecord {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub file_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub project_id: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source: Option<PackFileSource>,
    #[serde(flatten)]
    pub file: InstalledFile,
}

impl PackFileRecord {
    fn details_from(&mut self, file: &PackFile) {
        self.project_id = Some(file.project_id);
        self.source = file.source.clone();
    }
}

impl Versioned for PackRecord {
    const FORMAT: u32 = 1;
}

#[derive(Serialize, Deserialize)]
struct Swap {
    record: PackRecord,
    replaces: Vec<PackRecord>,
}

impl Versioned for Swap {
    const FORMAT: u32 = 1;
}

impl PackRecord {
    pub(crate) fn is_release(&self, pack: &Pack) -> bool {
        self.version == pack.version && self.zip_file_id == Some(pack.zip.file_id)
    }

    /// The record of a release that came as a pack file, before its files and overrides are known.
    pub(crate) fn of_pack_file(version: &str, game: &GameVersion) -> Self {
        Self {
            version: version.to_owned(),
            zip_file_id: None,
            minecraft_version: game.minecraft.clone(),
            loader: game.loader.as_ref().map(Loader::id).unwrap_or_default(),
            kept: false,
            files: Vec::new(),
            overrides: Vec::new(),
        }
    }

    /// The Minecraft version and loader the release runs on.
    pub(crate) fn game(&self) -> Result<GameVersion, InstallError> {
        GameVersion::parse(&self.minecraft_version, Some(&self.loader))
    }

    /// Whether the player picked this release over `newest`. A kept release that is the newest one itself is followed like any other.
    pub(crate) fn stays_behind(&self, newest: &Pack) -> bool {
        self.kept && self.version != newest.version
    }

    /// Whether every mod, resource pack and shader of the release is still there with its size. Overrides are not checked: the game and the player rewrite them.
    pub(crate) async fn intact(&self, instance: &Path) -> bool {
        let files = self.files.iter().map(|file| file.file.clone()).collect();
        marker::files_in_place(instance, files).await
    }

    fn lists(&self, file_id: u64, path: &str) -> bool {
        self.files
            .iter()
            .any(|file| file.file_id == Some(file_id) && file.file.path == path)
    }

    /// Whether the release put a file with this hash at `path`, as a listed file or as an override.
    fn holds(&self, path: &str, sha1: Sha1) -> bool {
        let files = self.files.iter().map(|file| &file.file);
        files
            .chain(&self.overrides)
            .any(|file| file.path == path && file.sha1 == sha1)
    }

    fn shipped(&self, path: &str) -> Option<Sha1> {
        let file = self.overrides.iter().find(|file| file.path == path)?;
        Some(file.sha1)
    }

    /// Whether a CurseForge file of the record is without its project or its source: the record was written before the launcher kept them, or the app could not place the file when it was asked last.
    pub(crate) fn lacks_details(&self) -> bool {
        self.files
            .iter()
            .filter(|file| file.file_id.is_some())
            .any(|file| file.project_id.is_none() || file.source.is_none())
    }
}

/// Asks the app about the files of the installed release again and writes the project and the source of each into the record. Only the record changes, no file is downloaded. An app that does not answer, or a file it cannot place, leaves the record as it was. What the app says about the projects goes into the cache.
pub(crate) async fn complete_details(
    instance: &Path,
    record: &PackRecord,
    source: &impl PackSource,
    cache: &ProjectCache,
) -> Result<(), InstallError> {
    let ids: Vec<u64> = record
        .files
        .iter()
        .filter(|file| file.project_id.is_none() || file.source.is_none())
        .filter_map(|file| file.file_id)
        .collect();
    let answer = source.resolve_pack_files(&ids).await?;
    cache.remember_files(&answer).await;
    let resolved: HashMap<u64, PackFile> = answer
        .files
        .into_iter()
        .map(|file| (file.file_id, file))
        .collect();
    let mut completed = record.clone();
    let mut filled = 0;
    for file in &mut completed.files {
        if let Some(answer) = file.file_id.and_then(|id| resolved.get(&id)) {
            file.details_from(answer);
            filled += 1;
        }
    }
    if filled == 0 {
        log::warn!(
            "the app placed none of the {} files of release {} that lack their project",
            ids.len(),
            record.version
        );
        return Ok(());
    }
    marker::write(&instance.join(RECORD_FILE), &completed)
        .await
        .map_err(InstallError::Disk)?;
    log::info!(
        "recorded the project and the source of {filled} of {} files of release {}",
        ids.len(),
        record.version
    );
    Ok(())
}

/// Puts the file the player chose into the record of the installed release, in the place of the pack's file with this ID. Only the record changes.
pub(crate) async fn replace_file(
    instance: &Path,
    file_id: u64,
    file: InstalledFile,
) -> Result<(), InstallError> {
    let mut record = record(instance).await?.ok_or(InstallError::NotInstalled)?;
    let entry = record
        .files
        .iter_mut()
        .find(|entry| entry.file_id == Some(file_id))
        .ok_or(InstallError::ContentMissing)?;
    entry.file = file;
    marker::write(&instance.join(RECORD_FILE), &record)
        .await
        .map_err(InstallError::Disk)
}

/// Takes the pack's files with these IDs out of the record of the installed release, so the release counts as complete without them. Only the record changes.
pub(crate) async fn forget_files(instance: &Path, file_ids: &[u64]) -> Result<(), InstallError> {
    let mut record = record(instance).await?.ok_or(InstallError::NotInstalled)?;
    record
        .files
        .retain(|file| !file.file_id.is_some_and(|id| file_ids.contains(&id)));
    marker::write(&instance.join(RECORD_FILE), &record)
        .await
        .map_err(InstallError::Disk)
}

/// The release the instance holds. An instance that a newer launcher installed, or began to install, is an error: this launcher neither starts it nor changes it.
pub(crate) async fn record(instance: &Path) -> Result<Option<PackRecord>, InstallError> {
    marker::refuse_newer::<Swap>(&instance.join(SWAP_FILE)).await?;
    Ok(marker::read(&instance.join(RECORD_FILE)).await?)
}

/// Takes the mark of a kept release off the record of the instance.
pub(crate) async fn unkeep(instance: &Path, record: &PackRecord) -> io::Result<()> {
    let record = PackRecord {
        kept: false,
        ..record.clone()
    };
    marker::write(&instance.join(RECORD_FILE), &record).await
}

/// Puts the manifest of the installed release into the game folder when it is missing there, from the pack zip the instance keeps. The pack's menus read the installed version from that file. A zip that belongs to another release is not used, and a failure only leaves the file missing.
pub(crate) async fn restore_manifest(instance: &Path, record: &PackRecord) {
    let target = instance.join(MANIFEST_FILE);
    if fs::try_exists(&target).await.unwrap_or(true) {
        return;
    }
    let restore = async {
        let (shipped, manifest) = Manifest::read(&instance.join(ZIP_FILE)).await?;
        if manifest.version != record.version {
            log::warn!(
                "the manifest in the pack zip names release {:?} and release {} is installed, the game folder stays without its manifest",
                manifest.version,
                record.version
            );
            return Ok(false);
        }
        write_in_place(&target, &shipped)
            .await
            .map_err(InstallError::Disk)?;
        Ok::<_, InstallError>(true)
    };
    match restore.await {
        Ok(true) => log::info!(
            "put the manifest of release {} back into the game folder",
            record.version
        ),
        Ok(false) => {}
        Err(error) => log::warn!(
            "could not put the manifest of release {} into the game folder: {}",
            record.version,
            with_causes(&error)
        ),
    }
}

/// Whether an install or an update of the instance was started and never finished: its journal or its downloads are still there, and only a plan cleans them up.
pub(crate) async fn under_way(instance: &Path) -> bool {
    for left in [SWAP_FILE, STAGING_DIR] {
        if fs::try_exists(instance.join(left)).await.unwrap_or(true) {
            return true;
        }
    }
    false
}

/// Deletes an instance with everything in it. The record goes first, so an instance that could only be deleted in part counts as not installed. What the launcher had put there stays noted in the journal until the last file is gone, so the next install clears away what was left of the release. The instance file goes after everything else: a folder that could only be deleted in part is still the instance it was. Once that file is gone the instance is removed, also when the emptied folder itself cannot be deleted.
pub(crate) async fn remove(instance: &Path) -> Result<(), InstallError> {
    retire(instance).await.map_err(InstallError::Remove)?;
    delete(instance).await.map_err(InstallError::Remove)
}

async fn retire(instance: &Path) -> io::Result<()> {
    let journal = instance.join(SWAP_FILE);
    if let Ok(Some(record)) = record(instance).await {
        if !fs::try_exists(&journal).await? {
            let swap = Swap {
                record: record.clone(),
                replaces: vec![record],
            };
            marker::write(&journal, &swap).await?;
        }
    }
    marker::remove(&instance.join(RECORD_FILE)).await
}

async fn delete(instance: &Path) -> io::Result<()> {
    let mut entries = match fs::read_dir(instance).await {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(error) => return Err(error),
    };
    let mut failed = None;
    while let Some(entry) = entries.next_entry().await? {
        if entry.file_name() == SWAP_FILE || entry.file_name() == INSTANCE_FILE {
            continue;
        }
        let path = entry.path();
        let kind = entry.file_type().await?;
        let removed = if kind.is_dir() {
            fs::remove_dir_all(&path).await
        } else {
            match fs::remove_file(&path).await {
                Err(_) if kind.is_symlink() => fs::remove_dir(&path).await,
                removed => removed,
            }
        };
        if let Err(error) = removed {
            log::warn!("could not remove {}: {error}", path.display());
            failed.get_or_insert(error);
        }
    }
    if let Some(error) = failed {
        return Err(error);
    }
    marker::remove(&instance.join(SWAP_FILE)).await?;
    marker::remove(&instance.join(INSTANCE_FILE)).await?;
    match fs::remove_dir(instance).await {
        Err(error) if error.kind() != io::ErrorKind::NotFound => log::warn!(
            "the emptied folder {} could not be removed: {error}",
            instance.display()
        ),
        _ => {}
    }
    Ok(())
}

#[derive(Default)]
struct Before {
    bases: Vec<PackRecord>,
    strays: Vec<String>,
}

struct Wanted<'a> {
    file: &'a PackFile,
    required: bool,
    target: InstalledFile,
}

fn served(file: &PackFile) -> Option<(&String, Hosts)> {
    let hosts = Hosts::of(file.source.as_ref());
    file.url
        .as_ref()
        .filter(|_| hosts != Hosts::Unknown)
        .map(|url| (url, hosts))
}

struct Rename {
    from: String,
    to: String,
}

/// An override of the release: `entry` of the plan's archive, going to `path` of the instance.
struct Override {
    path: String,
    entry: String,
    size: u64,
    sha1: Sha1,
    changed: bool,
}

impl Override {
    /// Whether the file in the instance stays as it is: one the release did not change, or one of the player's own files, that is there.
    async fn is_kept(&self, instance: &Path) -> bool {
        let there = fs::try_exists(instance.join(&self.path))
            .await
            .unwrap_or(false);
        there && (!self.changed || PLAYER_FILES.contains(&self.path.as_str()))
    }

    fn extract(&self, staging: &Path) -> Extract {
        Extract {
            entry: self.entry.clone(),
            target: staging.join(&self.path),
            measured: Some(Measured {
                size: self.size,
                sha1: self.sha1,
            }),
        }
    }
}

/// Everything a pack release still needs in an instance, worked out before the first mod is downloaded.
pub(crate) struct PackPlan {
    instance: PathBuf,
    /// The pack file the overrides are taken out of.
    archive: PathBuf,
    batch: Batch,
    incoming: Vec<String>,
    renames: Vec<Rename>,
    removals: Vec<String>,
    overrides: Vec<Override>,
    /// The CurseForge manifest to put into the game folder, which the pack's menus read. A pack file of another format brings none.
    manifest: Option<Vec<u8>>,
    manual: Vec<ManualFile>,
    swap: Swap,
    /// The player's record as it is after this install, and whether the install changes it.
    added: Added,
    added_changed: bool,
    replaced: Vec<Replaced>,
    /// The player's files whose project may be one the release ships, judged by slug alone. Taken only when the jars agree on their mod.
    suspected: Vec<Suspected>,
}

struct Suspected {
    custom: AddedFile,
    pack_path: String,
    pack_incoming: bool,
    name: String,
}

pub(crate) fn key(path: &str) -> String {
    if cfg!(windows) {
        path.to_lowercase()
    } else {
        path.to_owned()
    }
}

fn is_pack_file(path: &str) -> bool {
    safe_relative(path).is_some()
        && FOLDERS
            .iter()
            .any(|folder| path.split('/').next() == Some(folder.name()))
}

/// Whether a path of the instance is one the launcher keeps for itself, which no pack writes.
pub(crate) fn is_launcher_file(path: &str) -> bool {
    let first = path.split('/').next().unwrap_or_default();
    LAUNCHER_FILES
        .iter()
        .any(|name| name.eq_ignore_ascii_case(first))
}

fn is_pack_override(path: &str) -> bool {
    safe_relative(path).is_some() && !is_launcher_file(path) && !PLAYER_FILES.contains(&path)
}

pub(crate) fn toggled(path: &str) -> String {
    match path.strip_suffix(DISABLED_SUFFIX) {
        Some(enabled) => enabled.to_owned(),
        None => format!("{path}{DISABLED_SUFFIX}"),
    }
}

async fn has_size(path: &Path, size: u64) -> bool {
    fs::metadata(path)
        .await
        .is_ok_and(|found| found.is_file() && found.len() == size)
}

/// What the instance holds of releases before `version`: the installed one, and what an interrupted install left. `is_release` says whether a record is of the release that is now installed.
async fn before(
    instance: &Path,
    version: &str,
    is_release: impl Fn(&PackRecord) -> bool,
) -> Result<Before, InstallError> {
    let installed = record(instance).await?;
    let unfinished = marker::read::<Swap>(&instance.join(SWAP_FILE)).await?;
    let abandoned = |record: &PackRecord| {
        let abandoned = !is_release(record);
        if abandoned {
            log::warn!(
                "release {} was never completely installed, its files make way for release {version}",
                record.version
            );
        }
        abandoned
    };
    Ok(match (installed, unfinished) {
        (Some(installed), unfinished) => {
            let strays = unfinished
                .map(|swap| swap.record)
                .filter(|record| *record != installed && abandoned(record))
                .map(|record| {
                    record
                        .files
                        .into_iter()
                        .map(|file| file.file.path)
                        .collect()
                })
                .unwrap_or_default();
            Before {
                bases: vec![installed],
                strays,
            }
        }
        (None, Some(swap)) => {
            let mut bases = swap.replaces;
            if abandoned(&swap.record) {
                bases.push(swap.record);
            }
            Before {
                bases,
                strays: Vec::new(),
            }
        }
        (None, None) => Before::default(),
    })
}

async fn clear_staging(staging: &Path, keep: HashSet<String>) -> io::Result<()> {
    let staging = staging.to_owned();
    let clear = move || {
        let mut folders = vec![(staging, String::new())];
        while let Some((folder, prefix)) = folders.pop() {
            let entries = match std::fs::read_dir(&folder) {
                Ok(entries) => entries,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            };
            for entry in entries {
                let entry = entry?;
                let path = format!("{prefix}{}", entry.file_name().to_string_lossy());
                if entry.file_type()?.is_dir() {
                    folders.push((entry.path(), format!("{path}/")));
                } else if !keep.contains(&key(&path)) {
                    std::fs::remove_file(entry.path())?;
                }
            }
        }
        Ok(())
    };
    tokio::task::spawn_blocking(clear)
        .await
        .map_err(io::Error::other)?
}

fn sha1(text: &str) -> Result<Sha1, InstallError> {
    text.parse().map_err(|_| {
        log::error!("the app answered with a hash that is not a SHA-1");
        InstallError::Pack
    })
}

fn target_path(file: &PackFile, enabled: bool) -> Result<String, InstallError> {
    content_path(file.folder, &file.file_name, enabled)
}

/// The path of a content file in the instance: its folder, its name, and the ending that switches it off when it is not enabled.
pub(crate) fn content_path(
    folder: PackFolder,
    file_name: &str,
    enabled: bool,
) -> Result<String, InstallError> {
    safe_relative(file_name)
        .filter(|name| name.components().count() == 1)
        .ok_or(InstallError::UnsafePath)?;
    let suffix = if enabled { "" } else { DISABLED_SUFFIX };
    Ok(format!("{}/{file_name}{suffix}", folder.name()))
}

fn named(file: &PackFile) -> String {
    file.project
        .as_ref()
        .map(|project| project.name.clone())
        .unwrap_or_else(|| file.file_name.clone())
}

fn zip_hosts(pack: &Pack) -> Hosts {
    if let Some(source) = &pack.zip.served_by {
        return Hosts::of(Some(source));
    }
    match pack.project.as_ref().map(|project| &project.source) {
        None => {
            log::warn!(
                "pack {} says neither who serves its zip nor a project this launcher can read, its zip is only taken from CurseForge's CDN",
                pack.version
            );
            Hosts::Curseforge
        }
        Some(ProjectSource::Curseforge) => Hosts::Curseforge,
        Some(ProjectSource::Modrinth) => Hosts::Modrinth,
        Some(ProjectSource::Other(name)) if name == APP_PROJECT_SOURCE => Hosts::Storage,
        Some(ProjectSource::Other(_)) => Hosts::Unknown,
    }
}

/// Downloads the zip of the release the app announces and plans it as `plan_zip` does, once its manifest agrees with the announcement. `kept` goes into the record of the release. The app resolves the files, and what it says about their projects goes into `cache`.
pub(crate) async fn plan(
    instance: &Path,
    downloader: &Downloader,
    source: &impl PackSource,
    pack: &Pack,
    kept: bool,
    repair: Option<&Progress>,
    cache: &ProjectCache,
) -> Result<PackPlan, InstallError> {
    let zip = instance.join(ZIP_FILE);
    let published = Download {
        url: pack.zip.url.clone(),
        hosts: zip_hosts(pack),
        path: zip.clone(),
        size: pack.zip.size,
        sha1: sha1(&pack.zip.sha1)?,
    };
    downloader.fetch(vec![published], &Progress::new()).await?;

    let (shipped_manifest, manifest) = Manifest::read(&zip).await?;
    if manifest.minecraft.version != pack.minecraft_version
        || manifest.loader() != Some(&pack.mod_loader.id)
    {
        log::error!(
            "pack {} is announced for Minecraft {} with {}, its manifest says otherwise",
            pack.version,
            pack.minecraft_version,
            pack.mod_loader.id
        );
        return Err(InstallError::Pack);
    }
    if manifest.version != pack.version {
        log::warn!(
            "pack {} is announced under that version, its manifest names {:?}: the game's menus read the installed release from the manifest",
            pack.version,
            manifest.version
        );
    }

    let ids = manifest.file_ids();
    let resolved = if ids.is_empty() {
        PackFiles::default()
    } else {
        source.resolve_pack_files(&ids).await?
    };
    let release = PackRecord {
        version: pack.version.clone(),
        zip_file_id: Some(pack.zip.file_id),
        minecraft_version: pack.minecraft_version.clone(),
        loader: pack.mod_loader.id.clone(),
        kept,
        files: Vec::new(),
        overrides: Vec::new(),
    };
    plan_zip(
        instance,
        &zip,
        shipped_manifest,
        manifest,
        release,
        resolved,
        repair,
        cache,
    )
    .await
}

/// Compares a release in a zip of CurseForge's export format with what the launcher put into the instance before: a file with the same CurseForge ID stays, a new one is downloaded, one that is gone is removed. Nothing in the instance changes yet. `release` is the record of the release without its files and overrides, `resolved` says where each listed file comes from: a required file nobody resolved fails the plan, one that ships disabled is skipped, and one no source serves is manual. `repair` is set for a full check: every file is hashed and counted into it, and every override goes back to what the pack ships. What the sources say about the projects of the files goes into `cache`.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn plan_zip(
    instance: &Path,
    zip: &Path,
    shipped_manifest: Vec<u8>,
    mut manifest: Manifest,
    release: PackRecord,
    resolved: PackFiles,
    repair: Option<&Progress>,
    cache: &ProjectCache,
) -> Result<PackPlan, InstallError> {
    let mut listed = HashSet::new();
    manifest.files.retain(|file| listed.insert(file.file_id));
    cache.remember_files(&resolved).await;
    let resolved: HashMap<u64, PackFile> = resolved
        .files
        .into_iter()
        .map(|file| (file.file_id, file))
        .collect();

    let mut added = content::added(instance).await?;
    let mut added_changed = false;
    let mut replaced = Vec::new();
    if repair.is_some() && !added.choices.is_empty() {
        log::info!(
            "the repair forgets the {} choices about the pack's own files",
            added.choices.len()
        );
        added.choices.clear();
        added_changed = true;
    }
    let mut paths = HashSet::new();
    let mut wanted = Vec::new();
    let mut missing = Vec::new();
    for listed in &manifest.files {
        let Some(file) = resolved.get(&listed.file_id) else {
            if listed.required {
                log::error!(
                    "nobody could place file {} of pack {}",
                    listed.file_id,
                    release.version
                );
                missing.push(listed.file_id);
            } else {
                log::warn!(
                    "skipping file {}, which ships disabled and which nobody could place",
                    listed.file_id
                );
            }
            continue;
        };
        let project = (ProjectSource::Curseforge, file.project_id.to_string());
        let choice = added.choice_for(Some(&project), file.file_id).cloned();
        if added.has_removed(&project, file.file_id) {
            log::info!("leaving out {}, which the player deleted", file.file_name);
            continue;
        }
        let enabled = choice
            .as_ref()
            .and_then(|choice| choice.enabled)
            .unwrap_or(listed.required);
        let mut target = InstalledFile {
            path: target_path(file, enabled)?,
            size: file.size,
            sha1: sha1(&file.sha1)?,
        };
        if let Some(replacement) = choice.and_then(|choice| choice.replaced_by) {
            let chosen = InstalledFile {
                path: content_path(file.folder, &replacement.file_name, enabled)?,
                size: replacement.size,
                sha1: replacement.sha1,
            };
            let at = |path: &str| Download {
                url: String::new(),
                hosts: Hosts::Unknown,
                path: instance.join(path),
                size: chosen.size,
                sha1: chosen.sha1,
            };
            let pack_wins = replacement.pack_file_id != file.file_id
                && replacement
                    .file_id
                    .parse::<u64>()
                    .is_ok_and(|chosen_id| chosen_id <= file.file_id);
            let in_place = is_in_place(&at(&chosen.path)).await
                || is_in_place(&at(&toggled(&chosen.path))).await;
            if pack_wins {
                log::info!(
                    "release {} ships {} as file {}, which takes the place of the chosen file {}",
                    release.version,
                    file.file_name,
                    file.file_id,
                    replacement.file_id
                );
                replaced.push(Replaced {
                    name: named(file),
                    path: chosen.path.clone(),
                });
            } else if !in_place {
                log::warn!(
                    "the chosen file {} is gone, the pack's file {} takes its place",
                    chosen.path,
                    file.file_name
                );
            } else {
                target = chosen;
            }
            if pack_wins || !in_place {
                added.choose(Some(project), file.file_id, |choice| {
                    choice.replaced_by = None;
                });
                added_changed = true;
            }
        }
        if !paths.insert(key(&target.path)) {
            log::warn!(
                "{} is listed more than once, the first one is used",
                target.path
            );
            continue;
        }
        wanted.push(Wanted {
            file,
            required: enabled,
            target,
        });
    }

    if !missing.is_empty() {
        return Err(match release.zip_file_id {
            Some(_) => InstallError::Pack,
            None => InstallError::PackFilesUnresolved(
                missing.iter().map(|id| format!("file {id}")).collect(),
            ),
        });
    }

    let mut custom_gone = Vec::new();
    let mut suspected = Vec::new();
    if !added.files.is_empty() {
        let modrinth_keys: Vec<_> = added
            .files
            .iter()
            .map(AddedFile::project_key)
            .filter(|(source, _)| *source == ProjectSource::Modrinth)
            .collect();
        let slugs: HashMap<String, String> = match cache.lookup(modrinth_keys).await {
            Ok(cached) => cached
                .into_iter()
                .map(|cached| (cached.project.slug, cached.project.id))
                .collect(),
            Err(error) => {
                log::warn!("the project cache did not answer: {error}");
                HashMap::new()
            }
        };
        for wanted in &wanted {
            let file = wanted.file;
            let same_project = |custom: &AddedFile| match &custom.source {
                AddedSource::Curseforge { project_id, .. } => *project_id == file.project_id,
                AddedSource::Modrinth { .. } => false,
            };
            let same_slug = |custom: &AddedFile| match &custom.source {
                AddedSource::Curseforge { .. } => false,
                AddedSource::Modrinth { project_id, .. } => file
                    .project
                    .as_ref()
                    .and_then(|project| slugs.get(&project.slug))
                    .is_some_and(|id| id == project_id),
            };
            let taken: Vec<AddedFile> = added
                .files
                .iter()
                .filter(|custom| same_project(custom) || custom.is_at(&wanted.target.path))
                .cloned()
                .collect();
            for custom in taken {
                log::info!(
                    "release {} ships {}, the pack's copy takes the place of the player's {}",
                    release.version,
                    file.file_name,
                    custom.path
                );
                if !custom.is_at(&wanted.target.path) {
                    custom_gone.push(custom.path.clone());
                    custom_gone.push(toggled(&custom.path));
                }
                replaced.push(Replaced {
                    name: named(file),
                    path: custom.path.clone(),
                });
                added.forget_at(&custom.path);
                added_changed = true;
            }
            for custom in added.files.iter().filter(|custom| same_slug(custom)) {
                suspected.push(Suspected {
                    custom: custom.clone(),
                    pack_path: wanted.target.path.clone(),
                    pack_incoming: false,
                    name: named(file),
                });
            }
        }
    }

    let is_release = |record: &PackRecord| {
        record.version == release.version && record.zip_file_id == release.zip_file_id
    };
    let before = before(instance, &release.version, is_release).await?;
    let staging = instance.join(STAGING_DIR);
    if let Some(checked) = repair {
        checked.expect(wanted.iter().map(|file| file.target.size).sum());
    }
    let mut files = Vec::new();
    let mut downloads = Vec::new();
    let mut incoming = Vec::new();
    let mut renames = Vec::new();
    let mut manual = Vec::new();
    for Wanted {
        file,
        required,
        target,
    } in wanted
    {
        let at = |folder: &Path, path: &str| Download {
            url: String::new(),
            hosts: Hosts::Unknown,
            path: folder.join(path),
            size: target.size,
            sha1: target.sha1,
        };
        let live = at(instance, &target.path);
        let known = before
            .bases
            .iter()
            .any(|base| base.lists(file.file_id, &target.path));
        let there = if known && repair.is_none() {
            has_size(&live.path, live.size).await
        } else {
            is_in_place(&live).await
        };
        if let Some(checked) = repair {
            checked.advance(target.size);
        }
        if !there {
            let renamed = toggled(&target.path);
            let staged = at(&staging, &target.path);
            if !paths.contains(&key(&renamed)) && is_in_place(&at(instance, &renamed)).await {
                renames.push(Rename {
                    from: renamed,
                    to: target.path.clone(),
                });
            } else if let Some((url, hosts)) = served(file) {
                incoming.push(target.path.clone());
                downloads.push(Download {
                    url: url.clone(),
                    hosts,
                    ..staged
                });
            } else if is_in_place(&staged).await {
                incoming.push(target.path.clone());
            } else if required {
                manual.push(ManualFile {
                    name: file.file_name.clone(),
                    page_url: file.page_url.clone(),
                    folder: file.folder,
                });
            } else {
                continue;
            }
        }
        files.push(PackFileRecord {
            file_id: Some(file.file_id),
            project_id: Some(file.project_id),
            source: file.source.clone(),
            file: target,
        });
    }
    for suspect in &mut suspected {
        suspect.pack_incoming = incoming
            .iter()
            .any(|path| key(path) == key(&suspect.pack_path));
    }

    let folder = manifest.overrides.as_deref().unwrap_or(DEFAULT_OVERRIDES);
    let prefix = format!("{}/", folder.trim_end_matches('/'));
    let mut shipped = Vec::new();
    for entry in archive::entries(zip).await? {
        let Some(path) = entry.strip_prefix(&prefix).filter(|path| !path.is_empty()) else {
            continue;
        };
        safe_relative(path).ok_or(InstallError::UnsafePath)?;
        if is_launcher_file(path) {
            log::warn!("skipping {path} of the pack: the launcher keeps its own file there");
            continue;
        }
        if !paths.insert(key(path)) {
            log::warn!("skipping {path} of the pack's overrides: the pack lists that file already");
            continue;
        }
        let path = path.to_owned();
        shipped.push((path, entry));
    }
    let mut overrides = Vec::new();
    let mut recorded = Vec::new();
    for file in measure_overrides(zip, &manifest.name, shipped, MAX_OVERRIDES_BYTES).await? {
        let untouched = repair.is_none()
            && !before.bases.is_empty()
            && before
                .bases
                .iter()
                .all(|base| base.shipped(&file.path) == Some(file.sha1));
        recorded.push(file.installed());
        overrides.push(Override {
            path: file.path,
            entry: file.entry,
            size: file.size,
            sha1: file.sha1,
            changed: !untouched,
        });
    }

    let files_before = before
        .bases
        .iter()
        .flat_map(|base| base.files.iter().map(|file| &file.file.path))
        .chain(&before.strays)
        .filter(|path| is_pack_file(path));
    let overrides_before = before
        .bases
        .iter()
        .flat_map(|base| base.overrides.iter().map(|file| &file.path))
        .filter(|path| is_pack_override(path));
    let mut removals = Vec::new();
    for path in files_before.chain(overrides_before).chain(&custom_gone) {
        if paths.insert(key(path)) {
            removals.push(path.clone());
        }
    }

    Ok(PackPlan {
        instance: instance.to_owned(),
        archive: zip.to_owned(),
        batch: Batch::new(downloads),
        incoming,
        renames,
        removals,
        overrides,
        manifest: Some(shipped_manifest),
        manual,
        swap: Swap {
            record: PackRecord {
                files,
                overrides: recorded,
                ..release
            },
            replaces: before.bases,
        },
        added,
        added_changed,
        replaced,
        suspected,
    })
}

/// A file a pack lists by its path and hash, with the one address it is taken from.
pub(crate) struct ListedFile {
    pub file: InstalledFile,
    pub url: String,
    pub hosts: Hosts,
}

/// A file a pack ships next to the listed ones, measured in the pack file and left there until the install: `entry` of the pack file, going to `path` of the instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Shipped {
    pub path: String,
    pub entry: String,
    pub size: u64,
    pub sha1: Sha1,
}

impl Shipped {
    fn installed(&self) -> InstalledFile {
        InstalledFile {
            path: self.path.clone(),
            size: self.size,
            sha1: self.sha1,
        }
    }
}

/// Measures the overrides of the pack `name` in the pack file at `archive`, each given as `(path, entry)`, without keeping any of them: they are hashed as they stream out of the file. Together they may hold `budget` bytes as they decompress, whatever the file claims, and the one that takes them past it fails the plan as `OversizedPack`.
pub(crate) async fn measure_overrides(
    archive: &Path,
    name: &str,
    entries: Vec<(String, String)>,
    budget: u64,
) -> Result<Vec<Shipped>, InstallError> {
    let names: Vec<&str> = entries.iter().map(|(_, entry)| entry.as_str()).collect();
    let pack = match name.trim() {
        "" => "This modpack".to_owned(),
        name => name.to_owned(),
    };
    let over = move |entry: String| {
        log::error!(
            "{entry} takes the overrides of the pack past {budget} bytes, the pack is refused"
        );
        InstallError::OversizedPack {
            pack: pack.clone(),
            entry,
            limit: budget,
        }
    };
    let measured = archive::measure(archive, &names, budget, over).await?;
    Ok(entries
        .into_iter()
        .zip(measured)
        .map(|((path, entry), measured)| Shipped {
            path,
            entry,
            size: measured.size,
            sha1: measured.sha1,
        })
        .collect())
}

/// A release of a pack that names its files by path and hash, as a Modrinth pack does, with its overrides measured: the paths are the caller's to check, and a path listed twice is taken once.
pub(crate) struct Listing {
    /// The record of the release, without its files and overrides.
    pub record: PackRecord,
    /// The pack file, which holds the overrides until the install.
    pub archive: PathBuf,
    pub files: Vec<ListedFile>,
    /// Every file the pack ships next to the listed ones.
    pub overrides: Vec<Shipped>,
}

/// Compares a release that names its files by path and hash with what the launcher put into the instance before, as `plan` does for a release the app announces: a file in place with its hash stays, a new one is downloaded, and one that is gone is removed. Nothing in the instance changes yet. A file the player switched off stays off, also when the release changes it, unless `repair` is set, which also hashes every file and counts it into the progress and puts every override back. A file of the player's at a listed path makes way for the pack's and is told in the outcome.
pub(crate) async fn plan_listed(
    instance: &Path,
    listing: Listing,
    repair: Option<&Progress>,
) -> Result<PackPlan, InstallError> {
    let Listing {
        mut record,
        archive,
        files,
        overrides,
    } = listing;
    let mut added = content::added(instance).await?;
    let mut added_changed = false;
    let mut replaced = Vec::new();
    let mut paths = HashSet::new();
    let mut wanted = Vec::new();
    for file in files {
        if !paths.insert(key(&file.file.path)) {
            log::warn!(
                "{} is listed more than once, the first one is used",
                file.file.path
            );
            continue;
        }
        let taken: Vec<AddedFile> = added
            .files
            .iter()
            .filter(|custom| custom.is_at(&file.file.path))
            .cloned()
            .collect();
        for custom in taken {
            log::info!(
                "release {} ships {}, the pack's copy takes the place of the player's {}",
                record.version,
                file.file.path,
                custom.path
            );
            replaced.push(Replaced {
                name: file_name(&file.file.path),
                path: custom.path.clone(),
            });
            added.forget_at(&custom.path);
            added_changed = true;
        }
        wanted.push(file);
    }

    let version = record.version.clone();
    let before = before(instance, &version, |installed| {
        installed.version == version && installed.zip_file_id.is_none()
    })
    .await?;
    let staging = instance.join(STAGING_DIR);
    if let Some(checked) = repair {
        checked.expect(wanted.iter().map(|file| file.file.size).sum());
    }
    let mut downloads = Vec::new();
    let mut incoming = Vec::new();
    let mut renames = Vec::new();
    for ListedFile { file, url, hosts } in wanted {
        let (size, sha1) = (file.size, file.sha1);
        let at = move |folder: &Path, path: &str| Download {
            url: String::new(),
            hosts: Hosts::Unknown,
            path: folder.join(path),
            size,
            sha1,
        };
        let mut target = file;
        let live = at(instance, &target.path);
        let known = before
            .bases
            .iter()
            .any(|base| base.holds(&target.path, target.sha1));
        let there = if known && repair.is_none() {
            has_size(&live.path, live.size).await
        } else {
            is_in_place(&live).await
        };
        if let Some(checked) = repair {
            checked.advance(target.size);
        }
        if !there {
            let off = toggled(&target.path);
            let off_free = !paths.contains(&key(&off));
            let was_off = off_free
                && repair.is_none()
                && before
                    .bases
                    .iter()
                    .any(|base| base.files.iter().any(|file| file.file.path == off));
            let known_off = before.bases.iter().any(|base| base.holds(&off, sha1));
            let switched_off = off_free
                && if known_off && repair.is_none() {
                    has_size(&instance.join(&off), size).await
                } else {
                    is_in_place(&at(instance, &off)).await
                };
            if switched_off && repair.is_none() {
                paths.insert(key(&off));
                target.path = off;
            } else if switched_off {
                renames.push(Rename {
                    from: off,
                    to: target.path.clone(),
                });
            } else {
                if was_off {
                    paths.insert(key(&off));
                    target.path = off;
                }
                incoming.push(target.path.clone());
                downloads.push(Download {
                    url,
                    hosts,
                    ..at(&staging, &target.path)
                });
            }
        }
        record.files.push(PackFileRecord {
            file_id: None,
            project_id: None,
            source: None,
            file: target,
        });
    }

    let mut shipped = Vec::new();
    for file in overrides {
        if !paths.insert(key(&file.path)) {
            log::warn!(
                "skipping {} of the pack's overrides: the pack lists that file already",
                file.path
            );
            continue;
        }
        let untouched = repair.is_none()
            && !before.bases.is_empty()
            && before
                .bases
                .iter()
                .all(|base| base.shipped(&file.path) == Some(file.sha1));
        record.overrides.push(file.installed());
        shipped.push(Override {
            path: file.path,
            entry: file.entry,
            size: file.size,
            sha1: file.sha1,
            changed: !untouched,
        });
    }

    let files_before = before
        .bases
        .iter()
        .flat_map(|base| base.files.iter().map(|file| &file.file.path))
        .chain(&before.strays);
    let overrides_before = before
        .bases
        .iter()
        .flat_map(|base| base.overrides.iter().map(|file| &file.path));
    let mut removals = Vec::new();
    for path in files_before.chain(overrides_before) {
        if is_pack_override(path) && paths.insert(key(path)) {
            removals.push(path.clone());
        }
    }

    Ok(PackPlan {
        instance: instance.to_owned(),
        archive,
        batch: Batch::new(downloads),
        incoming,
        renames,
        removals,
        overrides: shipped,
        manifest: None,
        manual: Vec::new(),
        swap: Swap {
            record,
            replaces: before.bases,
        },
        added,
        added_changed,
        replaced,
        suspected: Vec::new(),
    })
}

/// The last part of a path with forward slashes.
pub(crate) fn file_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_owned()
}

/// The mod ID inside the jar at `path`, read off the runtime. `None` for anything that is not a jar with one.
pub(crate) async fn mod_id_of(path: PathBuf) -> Option<String> {
    tokio::task::spawn_blocking(move || {
        inspect::inspect(&path, PackFolder::Mods, EntryKind::File)?.mod_id
    })
    .await
    .ok()
    .flatten()
}

impl PackPlan {
    pub(crate) fn size(&self) -> u64 {
        let overrides: u64 = self.overrides.iter().map(|file| file.size).sum();
        self.batch.size() + overrides
    }

    /// Downloads into a folder of its own while the installed release stays as it is. Only once every file is verified is the record taken away, are the files swapped, is the pack's manifest put into the game folder and is the new record written, last, with the player's record when the install changed it. A swap that is interrupted leaves no record, and the next plan finishes it. `before_swap` is asked right before the record is taken away, and its error leaves the installed release as it is.
    pub(crate) async fn install(
        self,
        downloader: &Downloader,
        progress: &Progress,
        before_swap: impl FnOnce() -> Result<(), InstallError>,
    ) -> Result<InstallOutcome, InstallError> {
        let instance = &self.instance;
        let staging = instance.join(STAGING_DIR);
        let record = &self.swap.record;
        marker::write(&instance.join(SWAP_FILE), &self.swap)
            .await
            .map_err(InstallError::Disk)?;
        let incoming = self.incoming.iter().map(|path| key(path));
        clear_staging(&staging, incoming.collect())
            .await
            .map_err(InstallError::Disk)?;

        let brought = self.incoming.len() + self.renames.len();
        downloader.run(self.batch, progress).await?;
        if !self.manual.is_empty() {
            return Err(InstallError::ManualFiles(self.manual));
        }
        let mut kept = HashSet::new();
        let mut extracts = Vec::new();
        for file in &self.overrides {
            if file.is_kept(instance).await {
                kept.insert(file.path.as_str());
                progress.advance(file.size);
            } else {
                extracts.push(file.extract(&staging));
            }
        }
        let advanced = progress.clone();
        archive::extract(&self.archive, extracts, move |bytes| {
            advanced.advance(bytes);
        })
        .await?;

        let mut added = self.added;
        let mut added_changed = self.added_changed;
        let mut replaced = self.replaced;
        let mut removals = self.removals;
        for suspect in self.suspected {
            let custom = &suspect.custom;
            if !custom.path.starts_with("mods/") || custom.is_at(&suspect.pack_path) {
                continue;
            }
            let pack_jar = match suspect.pack_incoming {
                true => staging.join(&suspect.pack_path),
                false => instance.join(&suspect.pack_path),
            };
            let mut custom_jar = instance.join(&custom.path);
            if !fs::try_exists(&custom_jar).await.unwrap_or(false) {
                custom_jar = instance.join(toggled(&custom.path));
            }
            let (pack_mod, custom_mod) = (mod_id_of(pack_jar).await, mod_id_of(custom_jar).await);
            match (pack_mod, custom_mod) {
                (Some(pack_mod), Some(custom_mod)) if pack_mod == custom_mod => {
                    log::info!(
                        "release {} ships the mod {pack_mod} as {}, the pack's copy takes the place of the player's {}",
                        record.version,
                        suspect.pack_path,
                        custom.path
                    );
                    removals.push(custom.path.clone());
                    removals.push(toggled(&custom.path));
                    replaced.push(Replaced {
                        name: suspect.name.clone(),
                        path: custom.path.clone(),
                    });
                    added.forget_at(&custom.path);
                    added_changed = true;
                }
                _ => log::info!(
                    "the player's {} shares its slug with {} of release {} but is not the same mod, it stays",
                    custom.path,
                    suspect.pack_path,
                    record.version
                ),
            }
        }

        before_swap()?;
        marker::remove(&instance.join(RECORD_FILE))
            .await
            .map_err(InstallError::Disk)?;
        for rename in &self.renames {
            move_into_place(&instance.join(&rename.from), &instance.join(&rename.to))
                .await
                .map_err(InstallError::Disk)?;
        }
        let mut removed = 0;
        for path in &removals {
            match fs::remove_file(instance.join(path)).await {
                Ok(()) => removed += 1,
                Err(error) if error.kind() == io::ErrorKind::NotFound => {}
                Err(error) => return Err(InstallError::Disk(error)),
            }
        }
        for path in &self.incoming {
            let target = instance.join(path);
            if let Some(folder) = target.parent() {
                fs::create_dir_all(folder)
                    .await
                    .map_err(InstallError::Disk)?;
            }
            move_into_place(&staging.join(path), &target)
                .await
                .map_err(InstallError::Disk)?;
        }
        for file in &self.overrides {
            let target = instance.join(&file.path);
            if kept.contains(file.path.as_str()) {
                if fs::try_exists(&target).await.unwrap_or(false) {
                    continue;
                }
                log::warn!(
                    "{} went missing while the release was installed, the pack's copy goes back",
                    file.path
                );
                archive::extract(&self.archive, vec![file.extract(&staging)], |_| {}).await?;
            }
            if let Some(folder) = target.parent() {
                fs::create_dir_all(folder)
                    .await
                    .map_err(InstallError::Disk)?;
            }
            move_into_place(&staging.join(&file.path), &target)
                .await
                .map_err(InstallError::Disk)?;
        }
        if let Some(manifest) = &self.manifest {
            write_in_place(&instance.join(MANIFEST_FILE), manifest)
                .await
                .map_err(InstallError::Disk)?;
        }

        marker::write(&instance.join(RECORD_FILE), record)
            .await
            .map_err(InstallError::Disk)?;
        if added_changed {
            content::write_added(instance, &added)
                .await
                .map_err(InstallError::Disk)?;
        }
        marker::remove(&instance.join(SWAP_FILE))
            .await
            .map_err(InstallError::Disk)?;
        match fs::remove_dir_all(&staging).await {
            Err(error) if error.kind() != io::ErrorKind::NotFound => {
                log::warn!("could not remove {}: {error}", staging.display());
            }
            _ => {}
        }
        log::info!(
            "installed modpack release {} with {} files: {brought} brought in, {removed} removed",
            record.version,
            record.files.len()
        );
        Ok(InstallOutcome { replaced })
    }
}

#[cfg(test)]
pub(crate) mod tests;
