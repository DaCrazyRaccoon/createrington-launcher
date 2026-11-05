use std::{
    collections::HashSet,
    ffi::OsStr,
    io,
    path::{Path, PathBuf},
};

use serde::Serialize;
use tokio::fs;

use crate::{
    disk::size_of,
    error::InstallError,
    installers::Shared,
    instance::{Instance, Origin},
    java,
    layout::safe_relative,
    loader::{self, GameVersion, LoaderKind},
    marker::{self, InstalledFile, Newer, Versioned},
    minecraft,
    pack::{key, PackRecord, Swap, RECORD_FILE, SWAP_FILE},
};

/// What a tidy of the shared folder removed, or what one would remove.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct Tidied {
    /// Each part as the shared folder names it, like `minecraft/1.20.1` or `java/java-runtime-gamma`.
    pub parts: Vec<String>,
    /// In bytes.
    pub freed: u64,
}

#[derive(Debug, Clone, Copy)]
enum Kind {
    Java,
    Minecraft,
    Loader(LoaderKind),
}

impl Kind {
    fn all() -> impl Iterator<Item = Self> {
        [Self::Java, Self::Minecraft]
            .into_iter()
            .chain(LoaderKind::ALL.iter().map(|kind| Self::Loader(*kind)))
    }

    fn dir(self) -> &'static str {
        match self {
            Self::Java => java::JAVA_DIR,
            Self::Minecraft => minecraft::MINECRAFT_DIR,
            Self::Loader(kind) => kind.family().id(),
        }
    }

    async fn listed(
        self,
        marker: &Path,
    ) -> Result<Option<marker::Shared<Vec<InstalledFile>>>, Newer> {
        match self {
            Self::Java => java::listed(marker).await,
            Self::Minecraft => minecraft::listed(marker).await,
            Self::Loader(kind) => kind.family().listed(marker).await,
        }
    }
}

struct Part {
    kind: Kind,
    name: String,
    marker: PathBuf,
    folder: PathBuf,
}

impl Part {
    fn paths(&self, files: Vec<InstalledFile>) -> Vec<String> {
        let base = match self.kind {
            Kind::Java => format!("{}/", self.name),
            Kind::Minecraft | Kind::Loader(_) => String::new(),
        };
        files
            .into_iter()
            .map(|file| format!("{base}{}", file.path))
            .collect()
    }
}

struct Doomed {
    part: Part,
    paths: Vec<String>,
}

/// The parts that go and the files that stay, worked out from the records.
struct Plan {
    doomed: Vec<Doomed>,
    kept: HashSet<String>,
}

/// Removes from the shared folder every part no instance of the channel runs on, with the files only those parts listed. A file a remaining part lists stays, and so does whatever no record lists. Nothing is removed when what an instance runs on cannot be read, or when a part that stays was recorded by a newer launcher in a way this one cannot read. The caller holds the lock on the shared folder and makes sure that nothing runs. No instance is made until the tidy ends: a new one could find a part ready that is about to go.
pub(crate) async fn tidy(installers: &Shared) -> Result<Tidied, InstallError> {
    let shared = installers.layout.shared();
    let _creations = installers.instances.hold_creations().await;
    let Some(Plan { doomed, kept }) = plan(installers, &shared, Run::Tidy).await? else {
        return Ok(Tidied::default());
    };
    let tidied = tokio::task::spawn_blocking(move || remove(&shared, doomed, &kept))
        .await
        .map_err(|error| InstallError::Disk(io::Error::other(error)))?;
    if !tidied.parts.is_empty() {
        log::info!(
            "removed {} from the shared folder, which no instance runs on anymore: {} MB freed",
            tidied.parts.join(", "),
            tidied.freed / 1_000_000
        );
    }
    Ok(tidied)
}

/// What `tidy` would remove, with the bytes it would free, without holding anything and without a word in the log: an estimate for the window, asked for again and again.
pub(crate) async fn unused(installers: &Shared) -> Result<Tidied, InstallError> {
    let shared = installers.layout.shared();
    let Some(Plan { doomed, kept }) = plan(installers, &shared, Run::Estimate).await? else {
        return Ok(Tidied::default());
    };
    tokio::task::spawn_blocking(move || measure(&shared, doomed, &kept))
        .await
        .map_err(|error| InstallError::Disk(io::Error::other(error)))
}

/// What a plan is made for: a tidy says in the log why a part stays, an estimate stays quiet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Run {
    Tidy,
    Estimate,
}

impl Run {
    fn note(self, message: impl FnOnce() -> String) {
        if self == Self::Tidy {
            log::info!("{}", message());
        }
    }
}

/// `None` when nothing is to go: no part is unused, or a record cannot be read and the folder stays as it is.
async fn plan(installers: &Shared, shared: &Path, run: Run) -> Result<Option<Plan>, InstallError> {
    let Some(needed) = needed(installers, shared, run).await? else {
        return Ok(None);
    };
    let (used, unused): (Vec<Part>, Vec<Part>) = parts(shared)
        .await?
        .into_iter()
        .partition(|part| needed.contains(&path_key(&part.marker)));
    if unused.is_empty() {
        return Ok(None);
    }

    let mut kept = HashSet::new();
    for part in &used {
        match part.kind.listed(&part.marker).await {
            Ok(Some(found)) => kept.extend(part.paths(found.record).iter().map(|path| key(path))),
            Ok(None) => {}
            Err(_) => {
                run.note(|| {
                    format!(
                        "the files of {} are not known to this launcher, the shared folder stays as it is",
                        part.name
                    )
                });
                return Ok(None);
            }
        }
    }
    let mut doomed = Vec::new();
    for part in unused {
        match part.kind.listed(&part.marker).await {
            Ok(Some(found)) if !found.newer => {
                let paths = part.paths(found.record);
                doomed.push(Doomed { part, paths });
            }
            Ok(Some(found)) => {
                run.note(|| {
                    format!(
                        "{} is no longer run on and stays, a newer launcher installed it",
                        part.name
                    )
                });
                kept.extend(part.paths(found.record).iter().map(|path| key(path)));
            }
            Ok(None) | Err(_) => run.note(|| {
                format!(
                    "{} is no longer run on and stays, its record cannot be read",
                    part.name
                )
            }),
        }
    }
    Ok(Some(Plan { doomed, kept }))
}

/// The markers of every part an instance of the channel runs on, as `path_key` gives them. `None` when what an instance runs on cannot be read.
async fn needed(
    installers: &Shared,
    shared: &Path,
    run: Run,
) -> Result<Option<HashSet<String>>, InstallError> {
    let snapshot = installers
        .instances
        .snapshot()
        .await
        .map_err(InstallError::Disk)?;
    let Some(instances) = snapshot else {
        run.note(|| "an instance file cannot be read, the shared folder stays as it is".to_owned());
        return Ok(None);
    };
    let mut needed = HashSet::new();
    for instance in instances {
        let markers = match runs_on(&instance).await {
            Some(games) => markers_of(shared, &games).await,
            None => None,
        };
        let Some(markers) = markers else {
            run.note(|| {
                format!(
                    "what {} runs on cannot be read, the shared folder stays as it is",
                    instance.folder().display()
                )
            });
            return Ok(None);
        };
        needed.extend(markers.iter().map(|marker| path_key(marker)));
    }
    Ok(Some(needed))
}

/// What the instance runs on: the release it holds and the ones an interrupted swap is between, or what an instance without a pack was made for. `None` when a record cannot be read.
async fn runs_on(instance: &Instance) -> Option<Vec<GameVersion>> {
    instance.usable().ok()?;
    let folder = instance.folder();
    let records = match &instance.origin {
        Origin::Custom {
            minecraft_version,
            loader,
        } => {
            return GameVersion::parse(minecraft_version, loader.as_deref())
                .ok()
                .map(|game| vec![game])
        }
        Origin::Createrington { .. } | Origin::Modrinth { .. } | Origin::Curseforge { .. } => {
            let mut records: Vec<PackRecord> = present(&folder.join(RECORD_FILE))
                .await?
                .into_iter()
                .collect();
            if let Some(swap) = present::<Swap>(&folder.join(SWAP_FILE)).await? {
                records.push(swap.record);
                records.extend(swap.replaces);
            }
            records
        }
    };
    records.iter().map(|record| record.game().ok()).collect()
}

/// The record at `path`: `Some(None)` when there is none, `None` when the file is there and cannot be read.
async fn present<T: Versioned>(path: &Path) -> Option<Option<T>> {
    match marker::read::<T>(path).await {
        Ok(Some(record)) => Some(Some(record)),
        Ok(None) if !fs::try_exists(path).await.unwrap_or(true) => Some(None),
        _ => None,
    }
}

/// The markers of what `games` run on: the clients, the loaders, and the Java each stored client asks for. `None` when a name is not one the shared folder can hold, or when a client's stored metadata cannot be read.
async fn markers_of(shared: &Path, games: &[GameVersion]) -> Option<Vec<PathBuf>> {
    let mut markers = Vec::new();
    for game in games {
        markers.push(minecraft::marker_of(shared, &game.minecraft).ok()?);
        if let Some(loader) = &game.loader {
            markers.push(loader::marker_of(shared, loader, &game.minecraft).ok()?);
        }
        if let Some(component) = minecraft::java_of(shared, &game.minecraft).await.ok()? {
            markers.push(java::marker_of(shared, &component).ok()?);
        }
    }
    Some(markers)
}

async fn parts(shared: &Path) -> Result<Vec<Part>, InstallError> {
    let mut parts = Vec::new();
    for kind in Kind::all() {
        let dir = shared.join(kind.dir());
        let mut entries = match fs::read_dir(&dir).await {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(InstallError::Disk(error)),
        };
        while let Some(entry) = entries.next_entry().await.map_err(InstallError::Disk)? {
            let marker = entry.path();
            if marker.extension() != Some(OsStr::new("json")) {
                continue;
            }
            let Some(stem) = marker.file_stem().and_then(OsStr::to_str) else {
                continue;
            };
            if !entry
                .file_type()
                .await
                .map_err(InstallError::Disk)?
                .is_file()
            {
                continue;
            }
            parts.push(Part {
                kind,
                name: format!("{}/{stem}", kind.dir()),
                folder: dir.join(stem),
                marker,
            });
        }
    }
    Ok(parts)
}

fn path_key(path: &Path) -> String {
    key(&path.to_string_lossy())
}

fn remove(shared: &Path, doomed: Vec<Doomed>, kept: &HashSet<String>) -> Tidied {
    let mut tidied = Tidied::default();
    let mut emptied = Vec::new();
    for Doomed { part, paths } in doomed {
        if let Err(error) = marker_gone(&part.marker) {
            log::warn!(
                "{} stays, its record could not be removed: {error}",
                part.name
            );
            continue;
        }
        for path in paths {
            if kept.contains(&key(&path)) {
                continue;
            }
            let Some(relative) = safe_relative(&path) else {
                continue;
            };
            let file = shared.join(relative);
            tidied.freed += removed_file(&file);
            emptied.extend(file.parent().map(Path::to_owned));
        }
        let inside = key(&format!("{}/", part.name));
        if !kept.iter().any(|path| path.starts_with(&inside)) {
            tidied.freed += removed_folder(&part.folder);
        }
        tidied.parts.push(part.name);
    }
    for folder in emptied {
        remove_empty(shared, &folder);
    }
    tidied
}

/// What `remove` would free, measured instead of removed.
fn measure(shared: &Path, doomed: Vec<Doomed>, kept: &HashSet<String>) -> Tidied {
    let mut tidied = Tidied::default();
    let mut counted = HashSet::new();
    for Doomed { part, paths } in doomed {
        for path in paths {
            if kept.contains(&key(&path)) {
                continue;
            }
            let Some(relative) = safe_relative(&path) else {
                continue;
            };
            let file = shared.join(relative);
            if counted.contains(&file) {
                continue;
            }
            if std::fs::symlink_metadata(&file).is_ok_and(|found| !found.is_dir()) {
                tidied.freed += size_of(&file);
                counted.insert(file);
            }
        }
        let inside = key(&format!("{}/", part.name));
        if !kept.iter().any(|path| path.starts_with(&inside)) {
            tidied.freed += size_below(&part.folder, &counted);
        }
        tidied.parts.push(part.name);
    }
    tidied
}

/// The bytes under `path` that are not in `counted` already.
fn size_below(path: &Path, counted: &HashSet<PathBuf>) -> u64 {
    let Ok(found) = std::fs::symlink_metadata(path) else {
        return 0;
    };
    if !found.is_dir() {
        return if counted.contains(path) {
            0
        } else {
            found.len()
        };
    }
    std::fs::read_dir(path).map_or(0, |entries| {
        entries
            .flatten()
            .map(|entry| size_below(&entry.path(), counted))
            .sum()
    })
}

fn marker_gone(marker: &Path) -> io::Result<()> {
    match std::fs::remove_file(marker) {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

fn removed_file(file: &Path) -> u64 {
    let Ok(found) = std::fs::symlink_metadata(file) else {
        return 0;
    };
    match std::fs::remove_file(file) {
        Ok(()) => found.len(),
        Err(error) => {
            log::warn!("could not remove {}: {error}", file.display());
            0
        }
    }
}

fn removed_folder(folder: &Path) -> u64 {
    let size = size_of(folder);
    match std::fs::remove_dir_all(folder) {
        Ok(()) => size,
        Err(error) if error.kind() == io::ErrorKind::NotFound => 0,
        Err(error) => {
            log::warn!("could not remove {}: {error}", folder.display());
            size.saturating_sub(size_of(folder))
        }
    }
}

/// Removes `folder` and each folder above it that is left empty, up to the folders right in the shared one.
fn remove_empty(shared: &Path, folder: &Path) {
    let mut at = folder;
    while let Some(parent) = at.parent() {
        if parent == shared || !at.starts_with(shared) || std::fs::remove_dir(at).is_err() {
            break;
        }
        at = parent;
    }
}

#[cfg(test)]
mod tests {
    use launcher_core::config::Channel;
    use serde_json::json;

    use super::*;
    use crate::{
        forge::tests::VERSION,
        hash::Sha1,
        installer::tests::installers,
        installers::Installers,
        instance::{tests::another_instance, Instances},
        java::tests::COMPONENT,
        lock::SharedLock,
        minecraft::tests::{publish_versions, version, ASSETS},
        testing::Site,
    };

    const OLD: &str = "1.20.6";
    const OLD_ASSETS: &[(&str, &[u8])] = &[
        ("icons/icon.png", b"icon"),
        ("minecraft/sounds/old.ogg", b"old sound"),
    ];
    const LWJGL: &str = "libraries/org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar";

    struct Setup {
        installers: Installers,
        _site: Site,
        root: PathBuf,
        shared: PathBuf,
        current: Instance,
        old: Instance,
    }

    /// Two instances without a pack, one on Minecraft 1.21.1 with NeoForge and one on `OLD`, both with their clients installed: the clients share their libraries, Java and an asset.
    async fn two_versions(test: &str) -> Setup {
        let (installers, site, root, _) = installers(test).await;
        publish_versions(
            &site,
            &[
                version(&site, "1.21.1", ASSETS),
                version(&site, OLD, OLD_ASSETS),
            ],
        );
        let instances = Instances::new(&root, Channel::Dev);
        let neoforge = format!("neoforge-{VERSION}");
        let current = instances
            .create_custom("Current", "1.21.1", Some(&neoforge))
            .await
            .unwrap();
        let old = instances.create_custom("Old", OLD, None).await.unwrap();
        for (instance, minecraft) in [(&current, "1.21.1"), (&old, OLD)] {
            installers
                .of(instance)
                .modpack()
                .install_game(minecraft, None, None)
                .await
                .unwrap();
        }
        Setup {
            installers,
            _site: site,
            shared: root.join("shared"),
            root,
            current,
            old,
        }
    }

    async fn tidy(installers: &Installers) -> Option<Tidied> {
        installers.tidy_shared(|| false).await.unwrap()
    }

    fn object(body: &[u8]) -> String {
        let hash = Sha1::of(body).to_string();
        format!("assets/objects/{}/{hash}", &hash[..2])
    }

    fn write_marker(shared: &Path, marker: &str, format: u32, files: &[&str]) {
        for path in files {
            let file = shared.join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            if !file.exists() {
                std::fs::write(&file, b"bytes").unwrap();
            }
        }
        let sha1 = Sha1::of(b"bytes").to_string();
        let files: Vec<_> = files
            .iter()
            .map(|path| json!({"path": path, "size": 5, "sha1": sha1}))
            .collect();
        let record = json!({"format": format, "files": files}).to_string();
        std::fs::write(shared.join(marker), record).unwrap();
    }

    fn is_empty(folder: &Path) -> bool {
        std::fs::read_dir(folder).unwrap().next().is_none()
    }

    #[tokio::test]
    async fn version_no_instance_runs_on_goes_with_the_files_only_it_listed() {
        let setup = two_versions("tidy-old-version").await;
        let shared = &setup.shared;
        assert_eq!(tidy(&setup.installers).await, Some(Tidied::default()));

        setup.installers.remove(&setup.old).await.unwrap();
        let unused = super::unused(&setup.installers.shared).await.unwrap();
        let tidied = tidy(&setup.installers).await.unwrap();

        assert_eq!(tidied.parts, [format!("minecraft/{OLD}")]);
        assert!(tidied.freed > 0);
        assert_eq!(unused, tidied);
        assert_eq!(
            super::unused(&setup.installers.shared).await.unwrap(),
            Tidied::default()
        );
        for gone in [
            format!("minecraft/{OLD}.json"),
            format!("minecraft/{OLD}"),
            format!("assets/indexes/index-{OLD}.json"),
            object(b"old sound"),
        ] {
            assert!(!shared.join(&gone).exists(), "{gone}");
        }
        for kept in [LWJGL, &object(b"icon"), "assets/indexes/index-1.21.1.json"] {
            assert!(shared.join(kept).is_file(), "{kept}");
        }
        assert!(minecraft::installed(shared, "1.21.1")
            .await
            .unwrap()
            .is_some());
        assert!(java::installed(shared, COMPONENT).await.unwrap().is_some());
        assert_eq!(tidy(&setup.installers).await, Some(Tidied::default()));
        let _ = std::fs::remove_dir_all(&setup.root);
    }

    #[tokio::test]
    async fn removing_every_instance_takes_java_and_every_client_with_it() {
        let setup = two_versions("tidy-everything").await;
        setup.installers.remove(&setup.old).await.unwrap();
        setup.installers.remove(&setup.current).await.unwrap();

        let unused = super::unused(&setup.installers.shared).await.unwrap();
        let mut tidied = tidy(&setup.installers).await.unwrap();

        assert_eq!(unused, tidied);
        tidied.parts.sort();
        assert_eq!(
            tidied.parts,
            [
                format!("java/{COMPONENT}"),
                format!("minecraft/{OLD}"),
                "minecraft/1.21.1".to_owned(),
            ]
        );
        for folder in ["java", "minecraft", "libraries", "assets"] {
            assert!(is_empty(&setup.shared.join(folder)), "{folder}");
        }
        assert!(is_empty(&setup.root.join("instances")));
        let _ = std::fs::remove_dir_all(&setup.root);
    }

    #[tokio::test]
    async fn a_file_among_the_instance_folders_is_no_instance() {
        let setup = two_versions("tidy-stray-file").await;
        setup.installers.remove(&setup.old).await.unwrap();
        std::fs::write(setup.root.join("instances/notes.txt"), b"notes").unwrap();

        let tidied = tidy(&setup.installers).await.unwrap();

        assert_eq!(tidied.parts, [format!("minecraft/{OLD}")]);
        let _ = std::fs::remove_dir_all(&setup.root);
    }

    #[tokio::test]
    async fn lock_that_cannot_be_claimed_is_an_error() {
        let (installers, _site, root, _) = installers("tidy-no-lock").await;
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("shared"), b"not a folder").unwrap();

        let tidied = installers.tidy_shared(|| false).await;

        assert!(matches!(tidied, Err(InstallError::Disk(_))));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn no_instance_is_made_while_creations_are_held() {
        let setup = two_versions("tidy-creations").await;
        let instances = setup.installers.shared.instances.clone();
        let held = instances.hold_creations().await;

        let create = tokio::spawn({
            let instances = instances.clone();
            async move { instances.create_custom("Later", OLD, None).await }
        });
        tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        assert!(!create.is_finished());
        let snapshot = instances.snapshot().await.unwrap().unwrap();
        assert_eq!(snapshot.len(), 2);

        drop(held);
        let made = tokio::time::timeout(std::time::Duration::from_secs(5), create).await;
        assert_eq!(made.unwrap().unwrap().unwrap().name, "Later");
        let _ = std::fs::remove_dir_all(&setup.root);
    }

    #[tokio::test]
    async fn nothing_goes_while_what_an_instance_runs_on_cannot_be_read() {
        let setup = two_versions("tidy-unreadable").await;
        let root = &setup.root;
        setup.installers.remove(&setup.old).await.unwrap();
        let marker = setup.shared.join(format!("minecraft/{OLD}.json"));

        let broken = root.join("instances/Broken");
        std::fs::create_dir_all(&broken).unwrap();
        std::fs::write(broken.join("instance.json"), b"{\"id\":").unwrap();
        assert_eq!(tidy(&setup.installers).await, Some(Tidied::default()));
        assert!(marker.is_file());
        std::fs::remove_dir_all(&broken).unwrap();

        let pack = another_instance(root, "Pack").await;
        let record = pack.folder().join(RECORD_FILE);
        std::fs::write(&record, b"{\"version\":").unwrap();
        assert_eq!(tidy(&setup.installers).await, Some(Tidied::default()));
        assert!(marker.is_file());
        std::fs::remove_file(&record).unwrap();

        let swap = pack.folder().join(SWAP_FILE);
        std::fs::write(&swap, b"{\"format\":99}").unwrap();
        assert_eq!(tidy(&setup.installers).await, Some(Tidied::default()));
        assert!(marker.is_file());
        std::fs::remove_file(&swap).unwrap();

        let tidied = tidy(&setup.installers).await.unwrap();
        assert_eq!(tidied.parts, [format!("minecraft/{OLD}")]);
        let _ = std::fs::remove_dir_all(root);
    }

    #[tokio::test]
    async fn nothing_goes_while_an_install_or_a_game_runs() {
        let setup = two_versions("tidy-busy").await;
        let installers = &setup.installers;
        installers.remove(&setup.old).await.unwrap();
        let marker = setup.shared.join(format!("minecraft/{OLD}.json"));

        let installer = installers.of(&setup.current);
        let claimed = installer.claim().unwrap();
        assert_eq!(tidy(installers).await, None);
        drop(claimed);
        let held = SharedLock::try_claim(&setup.shared).unwrap().unwrap();
        assert_eq!(tidy(installers).await, None);
        drop(held);
        assert_eq!(installers.tidy_shared(|| true).await.unwrap(), None);
        assert!(marker.is_file());

        let tidied = tidy(installers).await.unwrap();
        assert_eq!(tidied.parts, [format!("minecraft/{OLD}")]);
        let _ = std::fs::remove_dir_all(&setup.root);
    }

    #[tokio::test]
    async fn an_interrupted_swap_keeps_the_release_it_brings_and_the_one_it_replaces() {
        let setup = two_versions("tidy-swap").await;
        let installers = &setup.installers;
        installers.remove(&setup.old).await.unwrap();
        installers.remove(&setup.current).await.unwrap();
        let pack = another_instance(&setup.root, "Pack").await;
        let neoforge = format!("neoforge-{VERSION}");
        let game = |minecraft: &str| GameVersion::parse(minecraft, Some(&neoforge)).unwrap();
        let swap = Swap {
            record: PackRecord::of_pack_file("2", &game(OLD)),
            replaces: vec![PackRecord::of_pack_file("1", &game("1.21.1"))],
        };
        marker::write(&pack.folder().join(SWAP_FILE), &swap)
            .await
            .unwrap();

        assert_eq!(tidy(installers).await, Some(Tidied::default()));

        let record = PackRecord::of_pack_file("1", &game("1.21.1"));
        marker::write(&pack.folder().join(RECORD_FILE), &record)
            .await
            .unwrap();
        std::fs::remove_file(pack.folder().join(SWAP_FILE)).unwrap();
        let tidied = tidy(installers).await.unwrap();
        assert_eq!(tidied.parts, [format!("minecraft/{OLD}")]);
        let _ = std::fs::remove_dir_all(&setup.root);
    }

    #[tokio::test]
    async fn unused_loader_goes_and_files_a_remaining_part_lists_stay() {
        let setup = two_versions("tidy-loader").await;
        let shared = &setup.shared;
        let in_use = format!("neoforge/{VERSION}.json");
        std::fs::create_dir_all(shared.join("neoforge/21.1.1/install")).unwrap();
        std::fs::write(shared.join("neoforge/21.1.1/version.json"), b"{}").unwrap();
        write_marker(shared, &in_use, 1, &["libraries/net/neoforged/kept.jar"]);
        write_marker(
            shared,
            "neoforge/21.1.1.json",
            1,
            &[
                LWJGL,
                "libraries/net/neoforged/kept.jar",
                "libraries/net/neoforged/newer.jar",
                "libraries/net/neoforged/old/old.jar",
            ],
        );
        write_marker(
            shared,
            "neoforge/21.1.2.json",
            99,
            &["libraries/net/neoforged/newer.jar"],
        );

        let tidied = tidy(&setup.installers).await.unwrap();

        assert_eq!(tidied.parts, ["neoforge/21.1.1"]);
        for gone in [
            "neoforge/21.1.1.json",
            "neoforge/21.1.1",
            "libraries/net/neoforged/old",
        ] {
            assert!(!shared.join(gone).exists(), "{gone}");
        }
        for kept in [
            in_use.as_str(),
            "neoforge/21.1.2.json",
            LWJGL,
            "libraries/net/neoforged/kept.jar",
            "libraries/net/neoforged/newer.jar",
        ] {
            assert!(shared.join(kept).is_file(), "{kept}");
        }
        let _ = std::fs::remove_dir_all(&setup.root);
    }
}
