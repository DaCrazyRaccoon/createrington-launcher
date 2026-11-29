use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
};

use launcher_api::{Pack, PackFile, PackFileSource, PackFolder, PackSource};
use launcher_core::{
    causes::with_causes,
    files::{blocking_or_none, windows_name_of},
};
use serde::{Deserialize, Serialize};
use tokio::fs;

use crate::{
    archive,
    cache::ProjectCache,
    carry::{CARRY_FILE, SAVES},
    content::{folder_of, ContentPath, EntryKind, ADDED_FILE, CONTENT_STAGING_DIR},
    download::write_in_place,
    error::InstallError,
    hash::Sha1,
    inspect,
    instance::{InstanceId, INSTANCE_FILE},
    layout::safe_relative,
    loader::{GameVersion, Loader},
    marker::{self, InstalledFile, Versioned},
    mrpack::PACK_FILE,
};

pub(crate) const RECORD_FILE: &str = "pack.json";
pub(crate) const ZIP_FILE: &str = "pack.zip";
pub(crate) const MANIFEST_ENTRY: &str = "manifest.json";
pub(crate) const MANIFEST_FILE: &str = "manifest.json";
pub(crate) const DEFAULT_OVERRIDES: &str = "overrides";
pub(crate) const APP_PROJECT_SOURCE: &str = "createrington";
pub(crate) const DISABLED_SUFFIX: &str = ".disabled";
const PLAYER_FILES: [&str; 2] = ["options.txt", "servers.dat"];
/// The journal of a release being swapped in, written before the installed record goes and removed after the new one is written.
pub(crate) const SWAP_FILE: &str = "pack.installing.json";
/// Where a release's files are downloaded to before they are swapped in.
pub(crate) const STAGING_DIR: &str = "pack.new";
/// What the overrides of one pack may hold together: its mods and resource packs are listed and downloaded, this is for what it ships next to them.
pub(crate) const MAX_OVERRIDES_BYTES: u64 = 4_000_000_000;
/// Marks an instance that is still being made: its pack file is being downloaded, or its folder is being copied from another instance. One that carries it at the next start was never finished and is removed.
pub(crate) const ADDING_FILE: &str = "pack.adding";
const INCOMING_SUFFIX: &str = ".new";
const LAUNCHER_FILES: [&str; 14] = [
    CARRY_FILE,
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

/// Opens the pack file at `path` and reads the first of `entries` it has: which one that is, and what it holds. `NotAPack` for what is no file, no zip, or a zip with none of them; `Disk` for a file that cannot be read.
pub(crate) async fn open_pack<'a>(
    path: &Path,
    entries: &[&'a str],
) -> Result<(&'a str, Vec<u8>), InstallError> {
    match fs::metadata(path).await {
        Ok(found) if found.is_file() => {}
        Ok(_) => return Err(InstallError::NotAPack),
        Err(error) => return Err(InstallError::Disk(error)),
    }
    let held = match archive::entries(path).await {
        Ok(held) => held,
        Err(InstallError::Archive(error)) => {
            log::warn!("{} is not a zip file: {error}", path.display());
            return Err(InstallError::NotAPack);
        }
        Err(error) => return Err(error),
    };
    let Some(entry) = entries
        .iter()
        .find(|entry| held.iter().any(|name| name == *entry))
    else {
        log::warn!("{} has no {}", path.display(), entries.join(" and no "));
        return Err(InstallError::NotAPack);
    };
    let contents = archive::read(path, &[entry]).await?.remove(0);
    Ok((entry, contents))
}

/// Content of the player's that a pack install replaced with the pack's own copy, for the player to be told.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Replaced {
    /// The project's name, else the file's.
    pub name: String,
    /// The path that is gone, relative to the instance.
    pub path: String,
}

/// What a pack install did beyond putting the release in place.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct InstallOutcome {
    pub replaced: Vec<Replaced>,
    /// The instance this one takes the place of, when the files of an import that was to replace it were just copied in: the caller removes it. Not told to the window.
    #[serde(skip)]
    #[cfg_attr(feature = "bindings", ts(skip))]
    pub replaces_instance: Option<InstanceId>,
    /// Why the instance this one was to replace is still there, in words for the player: the install itself went through, and the caller that could not remove that instance says so here.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub instance_stays: Option<String>,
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
    /// The folder of the zip the overrides are under, when it is not the usual one.
    #[serde(default)]
    pub(crate) overrides: Option<String>,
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
    pub(crate) overrides: Vec<InstalledFile>,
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

/// The journal of a release being swapped in: the release, and the releases whose files it takes the place of.
#[derive(Serialize, Deserialize)]
pub(crate) struct Swap {
    pub(crate) record: PackRecord,
    pub(crate) replaces: Vec<PackRecord>,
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
    pub(crate) async fn is_intact(&self, instance: &Path) -> Result<bool, InstallError> {
        let files = self.files.iter().map(|file| file.file.clone()).collect();
        marker::are_files_in_place(instance, files).await
    }

    /// Whether the release put the CurseForge file with this ID at `path`.
    pub(crate) fn lists(&self, file_id: u64, path: &str) -> bool {
        self.files
            .iter()
            .any(|file| file.file_id == Some(file_id) && file.file.path == path)
    }

    /// Whether the release put a file with this hash at `path`, as a listed file or as an override.
    pub(crate) fn holds(&self, path: &str, sha1: Sha1) -> bool {
        let files = self.files.iter().map(|file| &file.file);
        files
            .chain(&self.overrides)
            .any(|file| file.path == path && file.sha1 == sha1)
    }

    /// The hash the release shipped the override at `path` with, when it shipped one there.
    pub(crate) fn shipped(&self, path: &str) -> Option<Sha1> {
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
pub(crate) async fn is_under_way(instance: &Path) -> bool {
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

/// A path as the plans compare it: without case on Windows, whose file system has none.
pub(crate) fn key(path: &str) -> String {
    if cfg!(windows) {
        path.to_lowercase()
    } else {
        path.to_owned()
    }
}

/// Whether a path of the instance is a listed file of a pack: in one of the content folders.
pub(crate) fn is_pack_file(path: &str) -> bool {
    safe_relative(path).is_some() && folder_of(path).is_some()
}

/// Whether a path of the instance is one the launcher keeps for itself, which no pack writes. The name is compared as Windows opens it, on every system: without case, and `launcher.json.` is `launcher.json`.
pub(crate) fn is_launcher_file(path: &str) -> bool {
    let first = windows_name_of(path.split('/').next().unwrap_or_default());
    LAUNCHER_FILES
        .iter()
        .any(|name| name.eq_ignore_ascii_case(first))
}

/// Whether the file a path of the instance names is on the disk one the launcher keeps for itself: the disk is asked for the name the file really has. A short name Windows made for the file (`LAUNCH~1.JSO`) is found this way, which no rule for names knows. A path nothing is at is none.
pub(crate) async fn is_launcher_file_on_disk(instance: &Path, path: &str) -> bool {
    let first = path.split('/').next().unwrap_or_default();
    match fs::canonicalize(instance.join(first)).await {
        Ok(real) => real
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(is_launcher_file),
        Err(error) if error.kind() == io::ErrorKind::NotFound => false,
        Err(error) => {
            log::warn!("could not ask what {first} of the instance really is: {error}");
            false
        }
    }
}

/// Whether a path of the instance is a file of a pack's overrides that belongs to the player once the game wrote it, which an update and a repair leave alone. Compared like `is_launcher_file`, without case on every system: Windows and macOS have none by default, and where a file system has it a pack's `Options.txt` is only left alone.
pub(crate) fn is_player_file(path: &str) -> bool {
    let name = windows_name_of(path);
    PLAYER_FILES
        .iter()
        .any(|kept| kept.eq_ignore_ascii_case(name))
}

/// The world a path of the instance lies in, as `saves/<world>` in the path's own spelling. `None` for a path that is no file inside a world, like `saves/readme.txt`. A world is the player's once it is in the instance: a release brings in a world that is missing, whole, and neither writes into one that is there nor takes anything out of it. `saves` is known in every case on every system, as `is_player_file` knows its names.
pub(crate) fn world_of(path: &str) -> Option<&str> {
    let mut parts = path.splitn(3, '/');
    let (saves, world, inside) = (parts.next()?, parts.next()?, parts.next()?);
    let named = saves.eq_ignore_ascii_case(SAVES) && !world.is_empty() && !inside.is_empty();
    named.then(|| &path[..saves.len() + 1 + world.len()])
}

/// Whether a path of the instance is one a pack's overrides may write over and take away: not the launcher's, not the player's, and not inside a world.
pub(crate) fn is_pack_override(path: &str) -> bool {
    safe_relative(path).is_some()
        && !is_launcher_file(path)
        && !is_player_file(path)
        && world_of(path).is_none()
}

/// The path of a file switched the other way: the switched off name of an enabled file, the enabled name of a switched off one.
pub(crate) fn toggled(path: &str) -> String {
    match path.strip_suffix(DISABLED_SUFFIX) {
        Some(enabled) => enabled.to_owned(),
        None => format!("{path}{DISABLED_SUFFIX}"),
    }
}

/// The path of a content file in the instance: its folder, its name, and the ending that switches it off when it is not enabled.
pub(crate) fn content_path(
    folder: PackFolder,
    file_name: &str,
    enabled: bool,
) -> Result<String, InstallError> {
    let entry = ContentPath::named(folder, file_name).ok_or(InstallError::UnsafePath)?;
    let suffix = if enabled { "" } else { DISABLED_SUFFIX };
    Ok(format!("{}/{}{suffix}", entry.folder.name(), entry.name))
}

/// The last part of a path with forward slashes.
pub(crate) fn file_name(path: &str) -> String {
    path.rsplit('/').next().unwrap_or(path).to_owned()
}

/// The mod ID inside the jar at `path`, read off the runtime. `None` for anything that is not a jar with one.
pub(crate) async fn mod_id_of(path: PathBuf) -> Option<String> {
    blocking_or_none("the read of a mod ID", move || {
        inspect::inspect(&path, PackFolder::Mods, EntryKind::File)?.mod_id
    })
    .await
    .flatten()
}

#[cfg(test)]
pub(crate) mod tests;
