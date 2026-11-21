use std::{
    collections::{hash_map::Entry, HashMap, HashSet},
    io,
    path::{Path, PathBuf},
    time::Instant,
};

use launcher_api::{Pack, PackFile, PackFiles, PackSource, ProjectSource};
use tokio::fs;

use crate::{
    archive::{self, Extract, Measured},
    cache::ProjectCache,
    content::{self, Added, AddedFile},
    download::{is_in_place, move_into_place, write_in_place, Batch, Download, Downloader, Hosts},
    error::{InstallError, ManualFile},
    hash::Sha1,
    layout::safe_relative,
    marker::{self, InstalledFile},
    pack::{
        is_launcher_file, key, mod_id_of, record, toggled, InstallOutcome, Manifest,
        PackFileRecord, PackRecord, Replaced, Swap, APP_PROJECT_SOURCE, MANIFEST_FILE,
        PLAYER_FILES, RECORD_FILE, STAGING_DIR, SWAP_FILE, ZIP_FILE,
    },
    progress::Progress,
};

mod listed;
mod zip;

pub(crate) use listed::plan_listed;
pub(crate) use zip::plan_zip;

/// What the instance holds of releases before the one planned: the installed one, and what an interrupted install left.
#[derive(Default)]
pub(crate) struct Before {
    bases: Vec<PackRecord>,
    strays: Vec<String>,
}

impl Before {
    fn files(&self) -> impl Iterator<Item = &String> {
        self.bases
            .iter()
            .flat_map(|base| base.files.iter().map(|file| &file.file.path))
            .chain(&self.strays)
    }

    fn overrides(&self) -> impl Iterator<Item = &String> {
        self.bases
            .iter()
            .flat_map(|base| base.overrides.iter().map(|file| &file.path))
    }

    fn is_shipped_by_all(&self, path: &str, sha1: Sha1) -> bool {
        !self.bases.is_empty()
            && self
                .bases
                .iter()
                .all(|base| base.shipped(path) == Some(sha1))
    }
}

/// A listed file the release wants in the instance: the app's word on it, whether it is required, and where it goes.
pub(crate) struct Wanted<'a> {
    file: &'a PackFile,
    required: bool,
    target: InstalledFile,
}

/// The address a listed file is downloaded from and who serves it, when a source does.
pub(crate) fn served(file: &PackFile) -> Option<(&String, Hosts)> {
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

struct Override {
    path: String,
    entry: String,
    size: u64,
    sha1: Sha1,
    changed: bool,
}

impl Override {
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

struct Moves {
    incoming: Vec<String>,
    renames: Vec<Rename>,
    removals: Vec<String>,
}

struct Custom {
    added: Added,
    changed: bool,
    replaced: Vec<Replaced>,
    suspected: Vec<Suspected>,
}

impl Custom {
    async fn read(instance: &Path) -> Result<Self, InstallError> {
        Ok(Self {
            added: content::added(instance).await?,
            changed: false,
            replaced: Vec::new(),
            suspected: Vec::new(),
        })
    }

    fn take(&mut self, path: &str, name: String) {
        self.replaced.push(Replaced {
            name,
            path: path.to_owned(),
        });
        self.added.forget_at(path);
        self.changed = true;
    }

    fn note_incoming(&mut self, incoming: &[String]) {
        for suspect in &mut self.suspected {
            suspect.pack_incoming = incoming
                .iter()
                .any(|path| key(path) == key(&suspect.pack_path));
        }
    }
}

struct Suspected {
    custom: AddedFile,
    pack_path: String,
    pack_incoming: bool,
    name: String,
}

#[derive(Default)]
struct Placed {
    files: Vec<PackFileRecord>,
    downloads: Vec<Download>,
    incoming: Vec<String>,
    renames: Vec<Rename>,
    manual: Vec<ManualFile>,
}

/// Everything a pack release still needs in an instance, worked out before the first mod is downloaded.
pub(crate) struct PackPlan {
    instance: PathBuf,
    archive: PathBuf,
    batch: Batch,
    moves: Moves,
    overrides: Vec<Override>,
    manifest: Option<Vec<u8>>,
    manual: Vec<ManualFile>,
    swap: Swap,
    custom: Custom,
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

async fn has_size(path: &Path, size: u64) -> bool {
    fs::metadata(path)
        .await
        .is_ok_and(|found| found.is_file() && found.len() == size)
}

fn placed_at(folder: &Path, path: &str, file: &InstalledFile) -> Download {
    Download {
        url: String::new(),
        hosts: Hosts::Unknown,
        path: folder.join(path),
        size: file.size,
        sha1: file.sha1,
    }
}

fn expect_checks<'a>(repair: Option<&Progress>, targets: impl Iterator<Item = &'a InstalledFile>) {
    let Some(checked) = repair else {
        return;
    };
    let (files, bytes) = targets.fold((0, 0), |(files, bytes), target| {
        (files + 1, bytes + target.size)
    });
    checked.expect(bytes);
    checked.expect_files(files);
}

async fn is_placed(
    instance: &Path,
    target: &InstalledFile,
    known: bool,
    repair: Option<&Progress>,
) -> bool {
    let live = placed_at(instance, &target.path, target);
    let there = match repair {
        None if known => has_size(&live.path, live.size).await,
        _ => is_in_place(&live).await,
    };
    if let Some(checked) = repair {
        checked.advance(target.size);
        checked.advance_file();
    }
    there
}

/// What the instance holds of releases before `version`: the installed one, and what an interrupted install left. `is_release` says whether a record is of the release that is now installed.
pub(crate) async fn before(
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

fn overrides_of(
    shipped: Vec<Shipped>,
    before: &Before,
    repair: bool,
) -> (Vec<Override>, Vec<InstalledFile>) {
    let mut overrides = Vec::with_capacity(shipped.len());
    let mut recorded = Vec::with_capacity(shipped.len());
    for file in shipped {
        let untouched = !repair && before.is_shipped_by_all(&file.path, file.sha1);
        recorded.push(file.installed());
        overrides.push(Override {
            path: file.path,
            entry: file.entry,
            size: file.size,
            sha1: file.sha1,
            changed: !untouched,
        });
    }
    (overrides, recorded)
}

fn unlisted<T>(
    overrides: Vec<T>,
    path_of: impl Fn(&T) -> &str,
    paths: &mut HashSet<String>,
) -> Vec<T> {
    let mut free = Vec::with_capacity(overrides.len());
    for file in overrides {
        let path = path_of(&file);
        if !paths.insert(key(path)) {
            log::warn!("skipping {path} of the pack's overrides: the pack lists that file already");
            continue;
        }
        free.push(file);
    }
    free
}

fn removals_of(
    paths: &mut HashSet<String>,
    candidates: impl IntoIterator<Item = String>,
) -> Vec<String> {
    candidates
        .into_iter()
        .filter(|path| paths.insert(key(path)))
        .collect()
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

/// The hash the app gives a file, parsed. `Pack` for one that is no SHA-1.
pub(crate) fn sha1(text: &str) -> Result<Sha1, InstallError> {
    text.parse().map_err(|_| {
        log::error!("the app answered with a hash that is not a SHA-1");
        InstallError::Pack
    })
}

/// What a listed file is called to the player: its project's name, else the file's.
pub(crate) fn named(file: &PackFile) -> String {
    file.project
        .as_ref()
        .map(|project| project.name.clone())
        .unwrap_or_else(|| file.file_name.clone())
}

/// Who serves the zip of `pack`: whom the app names, else whom the pack's project is on.
pub(crate) fn zip_hosts(pack: &Pack) -> Hosts {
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

/// Downloads the zip of the release the app announces, counted into `progress` unless this is a `repair`, which counts only the installed files it checks, and plans it as `plan_zip` does, once its manifest agrees with the announcement. `kept` goes into the record of the release. The app resolves the files, and what it says about their projects goes into `cache`.
#[expect(
    clippy::too_many_arguments,
    reason = "the parts of a release each caller holds separately, a struct would be built for one call"
)]
pub(crate) async fn plan_release(
    instance: &Path,
    downloader: &Downloader,
    source: &impl PackSource,
    pack: &Pack,
    kept: bool,
    progress: &Progress,
    repair: bool,
    cache: &ProjectCache,
) -> Result<PackPlan, InstallError> {
    let started = Instant::now();
    let zip = instance.join(ZIP_FILE);
    let published = Download {
        url: pack.zip.url.clone(),
        hosts: zip_hosts(pack),
        path: zip.clone(),
        size: pack.zip.size,
        sha1: sha1(&pack.zip.sha1)?,
    };
    let counted = match repair {
        true => Progress::new(),
        false => progress.clone(),
    };
    downloader.fetch(vec![published], &counted).await?;
    let fetched = started.elapsed();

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
    let asked = Instant::now();
    let resolved = if ids.is_empty() {
        PackFiles::default()
    } else {
        source.resolve_pack_files(&ids).await?
    };
    let resolving = asked.elapsed();
    let release = PackRecord {
        version: pack.version.clone(),
        zip_file_id: Some(pack.zip.file_id),
        minecraft_version: pack.minecraft_version.clone(),
        loader: pack.mod_loader.id.clone(),
        kept,
        files: Vec::new(),
        overrides: Vec::new(),
    };
    let planned = plan_zip(
        instance,
        &zip,
        shipped_manifest,
        manifest,
        release,
        resolved,
        repair.then_some(progress),
        cache,
    )
    .await?;
    log::info!(
        "planned release {} in {:.1} s: the zip took {:.1} s, the app resolved {} files in {:.1} s",
        pack.version,
        started.elapsed().as_secs_f64(),
        fetched.as_secs_f64(),
        ids.len(),
        resolving.as_secs_f64()
    );
    Ok(planned)
}

/// The files the pack file at `archive` ships below `folders`, each named with its closing slash, as `(path, entry)`: where the file goes in the instance and the entry that holds it, in the order the pack file has them. A file below a later folder takes the place of the one at the same path below an earlier folder. A path that leaves the instance fails the walk as `UnsafePath`, and a file the launcher keeps for itself is left out.
pub(crate) async fn override_entries(
    archive: &Path,
    folders: &[&str],
) -> Result<Vec<(String, String)>, InstallError> {
    let mut shipped: Vec<(String, String, usize)> = Vec::new();
    let mut places: HashMap<String, usize> = HashMap::new();
    for entry in archive::entries(archive).await? {
        let below = folders
            .iter()
            .enumerate()
            .find_map(|(rank, folder)| Some((rank, entry.strip_prefix(folder)?)));
        let Some((rank, path)) = below.filter(|(_, path)| !path.is_empty()) else {
            continue;
        };
        safe_relative(path).ok_or(InstallError::UnsafePath)?;
        if is_launcher_file(path) {
            log::warn!("skipping {path} of the pack: the launcher keeps its own file there");
            continue;
        }
        let path = path.to_owned();
        match places.entry(key(&path)) {
            Entry::Vacant(free) => {
                free.insert(shipped.len());
                shipped.push((path, entry, rank));
            }
            Entry::Occupied(taken) if rank > shipped[*taken.get()].2 => {
                shipped[*taken.get()] = (path, entry, rank);
            }
            Entry::Occupied(_) => {}
        }
    }
    Ok(shipped
        .into_iter()
        .map(|(path, entry, _)| (path, entry))
        .collect())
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
        let Moves {
            incoming,
            renames,
            mut removals,
        } = self.moves;
        marker::write(&instance.join(SWAP_FILE), &self.swap)
            .await
            .map_err(InstallError::Disk)?;
        clear_staging(&staging, incoming.iter().map(|path| key(path)).collect())
            .await
            .map_err(InstallError::Disk)?;

        let brought = incoming.len() + renames.len();
        downloader.run(self.batch, progress).await?;
        let downloaded = Instant::now();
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

        let Custom {
            mut added,
            changed: mut added_changed,
            mut replaced,
            suspected,
        } = self.custom;
        for suspect in suspected {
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
        for rename in &renames {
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
        for path in &incoming {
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
            "installed modpack release {} with {} files: {brought} brought in, {removed} removed, {:.1} s after the last download",
            record.version,
            record.files.len(),
            downloaded.elapsed().as_secs_f64()
        );
        Ok(InstallOutcome { replaced })
    }
}
