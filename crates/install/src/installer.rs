use std::{
    collections::{HashMap, HashSet},
    future::Future,
    io,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc, Mutex, PoisonError,
    },
    time::{Duration, Instant},
};

use launcher_api::{
    ApiError, AppContent, ContentFile, ContentFilters, ContentKind, ContentLoader, ContentPage,
    ContentQuery, ContentTarget, ErrorCode, Pack, PackSource, Pagination, Project, ProjectHit,
    ProjectSource, CONTENT_MAX_PAGE_SIZE,
};
use launcher_content::{
    ContentSource, Curseforge, CurseforgeKey, HashedFile, Modrinth, PackFit, ProjectDetails,
};
use launcher_core::busy::{Busy, Claimed};
use serde::Serialize;
use tokio::sync::watch;

use crate::{
    archive,
    cache::{CacheError, CachedFile, ProjectCache},
    cfpack::{self, PackManifest},
    content::{self, AddedFile, AddedSource, ContentEntry, ContentItem, ContentOrigin},
    disk,
    download::{AppHost, ContentDownloadError, Download, Downloader, Hosts},
    error::{with_causes, InstallError},
    fabric, forge,
    hash::{self, Sha1},
    history::{DownloadAction, DownloadHistory, DownloadItem, DownloadKind, Ending, HistoryError},
    instance::{Instance, InstanceId, InstanceProject, Instances, Named, Origin},
    java::{self, JavaPlan},
    layout::Layout,
    loader::{self, GameVersion, Loader, LoaderKind, LoaderPlan, LoaderSources, LoaderVersion},
    lock::SharedLock,
    manage,
    marker::Recorded,
    minecraft::{self, ClientPlan},
    mojang::{Mojang, Releases},
    mrpack::{self, PackIndex},
    pack::{self, InstallOutcome, PackRecord},
    profile::{self, LaunchProfile},
    progress::{Progress, ProgressSnapshot},
};

/// The part of the install that is running.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Step {
    /// A repair is hashing what is installed.
    Verify,
    Java,
    Minecraft,
    Loader,
    Pack,
    /// The game folder of the modpack is being deleted.
    Remove,
    /// Content the player picked is being downloaded.
    Content,
}

/// What an install is doing right now, for the UI to show.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct InstallStatus {
    pub running: bool,
    /// `None` before the first step of a run has started.
    pub step: Option<Step>,
    /// Another install is putting Java, Minecraft or the loader in place and this one waits for it. `None` while nothing is waited for.
    pub waiting: Option<Waiting>,
    /// `cancel` would stop the run. No longer the case once the run replaces the installed release.
    pub cancellable: bool,
    /// Counts every step of the run. The total is known before the first step starts.
    pub progress: ProgressSnapshot,
}

/// Whose install a run waits for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Waiting {
    /// The install of another instance of this launcher.
    Modpack,
    /// A launcher of another channel, or one this launcher cannot see into.
    Launcher,
}

impl InstallStatus {
    fn idle() -> Self {
        Self {
            running: false,
            step: None,
            waiting: None,
            cancellable: false,
            progress: ProgressSnapshot { done: 0, total: 0 },
        }
    }
}

/// What the main action does to the modpack.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum PackAction {
    Install,
    Update,
    Play,
}

/// The release that is installed next to the newest one, for the UI to name its main action.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackState {
    pub action: PackAction,
    pub installed: Option<String>,
    /// `None` while the app could not be asked.
    pub latest: Option<String>,
    /// The player picked the installed release of our pack, and it stays although it is not the newest.
    pub kept: bool,
    /// A newer release than the installed one is out: our pack's update, or a version of another pack's site that the Versions tab offers while the instance keeps playing what it has.
    pub behind: bool,
    /// What the installed release runs on, or the newest one while nothing is installed.
    pub game: Option<ReleaseGame>,
}

/// One page of the modpacks of a site this launcher can install, each marked with the instance that already holds its pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackHits {
    pub projects: Vec<PackHit>,
    pub pagination: Pagination,
}

/// A modpack a search found, and the instance made from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackHit {
    #[serde(flatten)]
    pub hit: ProjectHit,
    /// The first instance made from this pack, when one exists.
    pub instance: Option<InstanceId>,
}

/// One page of a modpack's versions, newest first, each marked whether this launcher installs it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackVersions {
    pub files: Vec<PackVersion>,
    pub pagination: Pagination,
    /// The version the first instance made from this pack holds, when one exists.
    pub held: Option<String>,
    /// The newest version that runs on the game the instance has installed, when the list is an instance's and the site named one.
    pub newest: Option<String>,
}

/// A version of a modpack as its site lists it, and whether this launcher installs it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackVersion {
    #[serde(flatten)]
    pub file: ContentFile,
    pub fits: bool,
}

/// What a pack file says of itself, for the player to see before the file becomes an instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PackFilePreview {
    /// Whose format the file is in: Modrinth's, or CurseForge's.
    pub site: ProjectSource,
    pub name: String,
    pub version: String,
    pub game: ReleaseGame,
    /// How many files the pack brings for the game on this computer.
    pub files: usize,
}

/// The Minecraft version an instance runs and the loader it runs on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReleaseGame {
    pub minecraft_version: String,
    /// `None` for plain Minecraft, and for a loader this launcher does not install.
    pub loader: Option<LoaderKind>,
    /// The loader's own version, like `21.1.249`. `None` whenever `loader` is.
    pub loader_version: Option<String>,
}

impl ReleaseGame {
    /// `loader` is the name a pack manifest gives the loader.
    fn of(minecraft_version: &str, loader: Option<&str>) -> Self {
        let loader = loader.and_then(|loader| Loader::parse(loader).ok());
        Self::of_loader(minecraft_version, loader.as_ref())
    }

    fn of_game(game: &GameVersion) -> Self {
        Self::of_loader(&game.minecraft, game.loader.as_ref())
    }

    fn of_loader(minecraft_version: &str, loader: Option<&Loader>) -> Self {
        Self {
            minecraft_version: minecraft_version.to_owned(),
            loader: loader.map(Loader::kind),
            loader_version: loader.map(|loader| loader.version().to_owned()),
        }
    }
}

impl PackState {
    fn of(installed: Option<PackRecord>, latest: Option<Pack>) -> Self {
        let game = match (&installed, &latest) {
            (Some(record), _) => Some(ReleaseGame::of(
                &record.minecraft_version,
                Some(&record.loader),
            )),
            (None, Some(pack)) => Some(ReleaseGame::of(
                &pack.minecraft_version,
                Some(&pack.mod_loader.id),
            )),
            (None, None) => None,
        };
        let kept = installed.as_ref().is_some_and(|record| match &latest {
            Some(pack) => record.stays_behind(pack),
            None => record.kept,
        });
        let behind = match (&installed, &latest) {
            (Some(record), Some(pack)) => !record.is_release(pack),
            _ => false,
        };
        let action = match &installed {
            None => PackAction::Install,
            Some(_) if behind && !kept => PackAction::Update,
            Some(_) => PackAction::Play,
        };
        Self {
            action,
            kept,
            behind,
            installed: installed.map(|record| record.version),
            latest: latest.map(|pack| pack.version),
            game,
        }
    }

    /// The state of an instance that installs from the pack file it keeps: the file's release is the newest there is, and one newer than the installed release is an update, since the file already holds it. `None` for the file when it is gone.
    fn of_pack_file(installed: Option<PackRecord>, kept: Option<&KeptPack>) -> Self {
        let game = match (&installed, kept) {
            (Some(record), _) => Some(ReleaseGame::of(
                &record.minecraft_version,
                Some(&record.loader),
            )),
            (None, Some(kept)) => Some(ReleaseGame::of_game(kept.game())),
            (None, None) => None,
        };
        let action = match (&installed, kept) {
            (None, _) => PackAction::Install,
            (Some(record), Some(kept)) if record.version != kept.version() => PackAction::Update,
            (Some(_), _) => PackAction::Play,
        };
        Self {
            action,
            installed: installed.map(|record| record.version),
            latest: kept.map(|kept| kept.version().to_owned()),
            kept: false,
            behind: action == PackAction::Update,
            game,
        }
    }

    /// The state of an instance without a pack: it has no releases, and it plays once what it runs on is in place.
    fn of_game(minecraft_version: &str, loader: Option<&str>, ready: bool) -> Self {
        Self {
            action: match ready {
                true => PackAction::Play,
                false => PackAction::Install,
            },
            installed: None,
            latest: None,
            kept: false,
            behind: false,
            game: Some(ReleaseGame::of(minecraft_version, loader)),
        }
    }
}

/// A run that said what it downloads, for the UI to list while it is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RunningDownload {
    pub instance: InstanceId,
    /// The first thing the run downloads: the modpack, or the file the player picked.
    #[serde(flatten)]
    pub item: DownloadItem,
    /// How many more files the run brings with it.
    pub more: usize,
    #[serde(flatten)]
    pub status: InstallStatus,
}

#[derive(Default)]
struct State {
    step: Option<Step>,
    waiting: Option<Waiting>,
    repair: bool,
    progress: Progress,
    declared: Option<Declared>,
}

#[derive(Clone)]
struct Declared {
    run: String,
    items: Vec<DownloadItem>,
    settled: Vec<Option<Settled>>,
    /// Whether the run enters the history when it ends.
    recorded: bool,
}

/// What became of one declared file on its own, whatever its run ends with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Settled {
    /// It is in place, also when a later file of the run fails.
    Placed,
    /// The run decided not to bring it, so it is no download.
    LeftOut,
}

#[derive(Clone, Copy)]
enum Wanted<'a> {
    Followed,
    Newest,
    Release(&'a str),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Stop {
    Possible,
    Asked,
    TooLate,
}

struct Plans {
    java: Option<JavaPlan>,
    java_component: String,
    client: Option<ClientPlan>,
    loader: Option<LoaderPlan>,
}

impl Plans {
    fn size(&self) -> u64 {
        self.java.as_ref().map_or(0, JavaPlan::size)
            + self.client.as_ref().map_or(0, ClientPlan::size)
            + self.loader.as_ref().map_or(0, LoaderPlan::size)
    }

    fn space(&self) -> u64 {
        let loader_work = match self.loader {
            Some(_) => LOADER_WORK_BYTES,
            None => 0,
        };
        self.size() + loader_work
    }
}

const LOADER_WORK_BYTES: u64 = 200_000_000;
/// What a pack file whose index names no pack is called.
const UNNAMED_PACK: &str = "Modpack";
/// How long Mojang's list of versions is taken without asking again. A release comes out a few times a year.
const RELEASES_FRESH_FOR: Duration = Duration::from_secs(60 * 60);
/// How long the app's word on the newest release of a pack serves again before the app is asked anew. The app keeps its own answer for a minute, so asking sooner would not see a newer release either.
const LATEST_FRESH_FOR: Duration = Duration::from_secs(60);
const SPARE_BYTES: u64 = 100_000_000;
/// How long the check before the game, and the listing of the contents, wait for the app to place the installed files. Nothing the game needs depends on the answer.
const DETAILS_TIMEOUT: Duration = Duration::from_secs(10);
/// How long the listing of the contents leaves the app, or Modrinth, alone after it did not answer.
const PROJECTS_RETRY_AFTER: Duration = Duration::from_secs(60);
/// How long the listing of the contents leaves the app alone after it asked anew about pack files whose projects had aged, whether the app answered or not: once a day per instance and run of the launcher. A refresh is a file batch the app allows few of.
const CONTENTS_REFRESH_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// How long the cache's word on a project is taken without asking the app again. A logo's address changes when its author uploads a new one.
pub(crate) const PROJECTS_FRESH_FOR_SECS: u64 = 24 * 60 * 60;

pub(crate) fn seconds_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// A search of a site's modpacks: no target of its own, the fit narrows it.
fn pack_query(text: &str, filters: ContentFilters, page: ContentPage) -> ContentQuery {
    ContentQuery {
        text: text.to_owned(),
        kind: ContentKind::Modpack,
        target: ContentTarget::default(),
        filters,
        page,
    }
}

/// The first instance made from the modpack with this project ID on `site`.
fn instance_of_pack<'a>(
    instances: &'a [Instance],
    site: &ProjectSource,
    project_id: &str,
) -> Option<&'a Instance> {
    instances.iter().find(|instance| {
        matches!(
            instance.origin.pack_site(),
            Some((of, Some(id))) if of == *site && id == project_id
        )
    })
}

/// The origin of an instance for the modpack `project_id` on `site`, as version `version_id` of it. `ContentNotFound` for a site this launcher takes no packs from.
fn pack_origin(
    site: ProjectSource,
    project_id: Option<String>,
    version_id: Option<String>,
) -> Result<Origin, InstallError> {
    match site {
        ProjectSource::Modrinth => Ok(Origin::Modrinth {
            project_id,
            version_id,
        }),
        ProjectSource::Curseforge => Ok(Origin::Curseforge {
            project_id,
            file_id: version_id,
        }),
        other @ ProjectSource::Other(_) => Err(InstallError::ContentNotFound(other)),
    }
}

/// The pack file an instance installs from, read.
pub(crate) enum KeptPack {
    Modrinth(PackIndex),
    Curseforge(PackManifest),
}

impl KeptPack {
    /// Reads the pack file at `path` in whichever format it is, told apart by the entry it has: a Modrinth pack by its index, a CurseForge zip by its manifest. `NotAPack` for a file in neither format, or that is no zip at all.
    async fn read(path: &Path) -> Result<Self, InstallError> {
        match tokio::fs::metadata(path).await {
            Ok(found) if found.is_file() => {}
            Ok(_) => return Err(InstallError::NotAPack),
            Err(error) => return Err(InstallError::Disk(error)),
        }
        let entries = match archive::entries(path).await {
            Ok(entries) => entries,
            Err(InstallError::Archive(error)) => {
                log::warn!("{} is not a zip file: {error}", path.display());
                return Err(InstallError::NotAPack);
            }
            Err(error) => return Err(error),
        };
        if entries.iter().any(|entry| entry == mrpack::INDEX_ENTRY) {
            mrpack::read_index(path).await.map(Self::Modrinth)
        } else if entries.iter().any(|entry| entry == pack::MANIFEST_ENTRY) {
            cfpack::read_manifest(path).await.map(Self::Curseforge)
        } else {
            log::warn!(
                "{} has neither {} nor {}",
                path.display(),
                mrpack::INDEX_ENTRY,
                pack::MANIFEST_ENTRY
            );
            Err(InstallError::NotAPack)
        }
    }

    /// Reads the pack file the instance with `origin` keeps. `None` for an instance that installs from no pack file; `PackFileGone` when the file is gone.
    async fn read_kept(origin: &Origin, instance: &Path) -> Result<Option<Self>, InstallError> {
        match origin {
            Origin::Modrinth { .. } => mrpack::read_kept_index(instance)
                .await
                .map(|index| Some(Self::Modrinth(index))),
            Origin::Curseforge { .. } => cfpack::read_kept_manifest(instance)
                .await
                .map(|manifest| Some(Self::Curseforge(manifest))),
            Origin::Createrington { .. } | Origin::Custom { .. } => Ok(None),
        }
    }

    /// The site whose format the file is in.
    fn site(&self) -> ProjectSource {
        match self {
            Self::Modrinth(_) => ProjectSource::Modrinth,
            Self::Curseforge(_) => ProjectSource::Curseforge,
        }
    }

    /// What the pack file is called in the instance.
    fn file_name(&self) -> &'static str {
        match self {
            Self::Modrinth(_) => mrpack::PACK_FILE,
            Self::Curseforge(_) => cfpack::PACK_ZIP,
        }
    }

    fn name(&self) -> &str {
        match self {
            Self::Modrinth(index) => &index.name,
            Self::Curseforge(manifest) => manifest.name(),
        }
    }

    fn version(&self) -> &str {
        match self {
            Self::Modrinth(index) => &index.version,
            Self::Curseforge(manifest) => manifest.version(),
        }
    }

    fn game(&self) -> &GameVersion {
        match self {
            Self::Modrinth(index) => &index.game,
            Self::Curseforge(manifest) => &manifest.game,
        }
    }

    /// How many files the pack brings for the game on this computer.
    fn file_count(&self) -> usize {
        match self {
            Self::Modrinth(index) => index.file_count(),
            Self::Curseforge(manifest) => manifest.file_ids().len(),
        }
    }

    /// What the Downloads page calls the pack file of the release.
    fn download_name(&self) -> String {
        match self {
            Self::Modrinth(index) => mrpack::download_name(index),
            Self::Curseforge(manifest) => cfpack::download_name(manifest),
        }
    }
}

/// What a modpack has to run on for this launcher to install it: NeoForge, Forge, Fabric or Quilt, on one of these releases.
fn pack_fit_of(releases: &Releases) -> PackFit {
    PackFit {
        loaders: vec![
            ContentLoader::Neoforge,
            ContentLoader::Forge,
            ContentLoader::Fabric,
            ContentLoader::Quilt,
        ],
        minecraft_versions: releases.offered().to_vec(),
    }
}

/// Whether `file` names the loader and the Minecraft version of `target`, each when the target has one.
fn fits_target(file: &ContentFile, target: &ContentTarget) -> bool {
    target
        .loader
        .as_ref()
        .is_none_or(|loader| file.loaders.contains(loader))
        && target
            .minecraft_version
            .as_ref()
            .is_none_or(|version| file.game_versions.contains(version))
}

/// The newest version of the modpack with this ID on `site` that fits `target` and `within`, read page by page as the site lists them, the newest first. `None` when the pack has none.
async fn newest_fitting(
    site: &impl ContentSource,
    project_id: &str,
    target: &ContentTarget,
    within: impl Fn(&ContentFile) -> bool,
) -> Result<Option<ContentFile>, InstallError> {
    let mut page = ContentPage {
        page: 0,
        limit: CONTENT_MAX_PAGE_SIZE,
    };
    loop {
        let listed = site.files(project_id, target, page).await?;
        let found = listed
            .files
            .into_iter()
            .find(|file| fits_target(file, target) && within(file));
        if found.is_some() {
            return Ok(found);
        }
        page.page += 1;
        if page.page >= listed.pagination.total_pages {
            return Ok(None);
        }
    }
}

/// The pack file an instance with `origin` keeps, by name. `None` for an instance that installs from no pack file.
fn kept_pack_file(origin: &Origin) -> Option<&'static str> {
    match origin {
        Origin::Modrinth { .. } => Some(mrpack::PACK_FILE),
        Origin::Curseforge { .. } => Some(cfpack::PACK_ZIP),
        Origin::Createrington { .. } | Origin::Custom { .. } => None,
    }
}

/// The sites the installers ask about the modpacks that are not the app's: Modrinth for a byte-identical copy of a file CurseForge blocks, and the player's CurseForge key when one is set.
#[derive(Clone)]
pub struct PackSites {
    pub modrinth: Arc<Modrinth>,
    pub curseforge_key: Option<Arc<CurseforgeKey>>,
}

/// What an instance holds, as `Installer::contents` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Contents {
    pub items: Vec<ContentItem>,
    /// Some pack files are named from a project the app last described over a day ago, and the app may be asked about them now: a call with `refresh` asks it, once a day per instance.
    pub stale: bool,
}

/// Why the installers could not be set up.
#[derive(Debug, thiserror::Error)]
pub enum SetupError {
    #[error("the HTTP client could not be made")]
    Client(#[from] reqwest::Error),
    #[error(transparent)]
    Cache(#[from] CacheError),
    #[error(transparent)]
    History(#[from] HistoryError),
}

/// The lock on the shared folder, counted among the ones this launcher holds for as long as it is held.
struct Held {
    _lock: SharedLock,
    holding: Arc<AtomicUsize>,
}

impl Drop for Held {
    fn drop(&mut self) {
        self.holding.fetch_sub(1, Ordering::AcqRel);
    }
}

/// `name` without the space around it, when anything is left.
fn named(name: &str) -> Option<String> {
    match name.trim() {
        "" => None,
        name => Some(name.to_owned()),
    }
}

/// The newest release of each of the app's packs as the app last said, and the newest version of each other modpack that runs on a game as its site last said, shared by the installers of every instance: a Library full of instances, a check on every window focus and the check right before the game ask once a minute per pack, not once per look. While a pack or a version is being asked about, a second asker waits for that answer instead of asking too.
struct LatestPacks {
    fresh_for: Duration,
    packs: Mutex<HashMap<String, (Instant, Pack)>>,
    /// The packs the app is being asked about right now. A receiver closes once its asker is done.
    asking: Mutex<HashMap<String, watch::Receiver<()>>>,
    /// By site, project and game: the site's answer, also when nothing fits, since that answer costs every page of the pack's files.
    versions: Mutex<HashMap<String, (Instant, Option<ContentFile>)>>,
}

impl LatestPacks {
    fn new(fresh_for: Duration) -> Self {
        Self {
            fresh_for,
            packs: Mutex::default(),
            asking: Mutex::default(),
            versions: Mutex::default(),
        }
    }

    fn remembered(&self, slug: &str) -> Option<Pack> {
        let packs = self.packs.lock().unwrap_or_else(PoisonError::into_inner);
        let (asked_at, pack) = packs.get(slug)?;
        (asked_at.elapsed() < self.fresh_for).then(|| pack.clone())
    }

    fn remember(&self, slug: &str, pack: &Pack) {
        self.packs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(slug.to_owned(), (Instant::now(), pack.clone()));
    }

    fn remembered_version(&self, key: &str) -> Option<Option<ContentFile>> {
        let versions = self.versions.lock().unwrap_or_else(PoisonError::into_inner);
        let (asked_at, newest) = versions.get(key)?;
        (asked_at.elapsed() < self.fresh_for).then(|| newest.clone())
    }

    fn remember_version(&self, key: &str, newest: &Option<ContentFile>) {
        self.versions
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .insert(key.to_owned(), (Instant::now(), newest.clone()));
    }

    /// Claims the asking about `slug`, or hands out what to wait on while another asker holds it.
    fn ask(&self, slug: &str) -> Result<Asking<'_>, watch::Receiver<()>> {
        let mut asking = self.asking.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(waiting) = asking.get(slug) {
            return Err(waiting.clone());
        }
        let (sender, receiver) = watch::channel(());
        asking.insert(slug.to_owned(), receiver);
        Ok(Asking {
            latest: self,
            slug: slug.to_owned(),
            _sender: sender,
        })
    }
}

/// One asking of the app about a pack. Dropping it, with or without an answer, lets the waiters go on.
struct Asking<'a> {
    latest: &'a LatestPacks,
    slug: String,
    _sender: watch::Sender<()>,
}

impl Drop for Asking<'_> {
    fn drop(&mut self) {
        self.latest
            .asking
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.slug);
    }
}

/// Hands out the installer of each instance. Every instance has one of its own, so an install into one instance runs next to an install into another.
pub struct Installers {
    layout: Layout,
    instances: Instances,
    downloader: Arc<Downloader>,
    mojang: Arc<Mojang>,
    loaders: Arc<LoaderSources>,
    cache: ProjectCache,
    history: DownloadHistory,
    holding: Arc<AtomicUsize>,
    installers: Mutex<HashMap<InstanceId, Arc<Installer>>>,
    /// Mojang's releases as last read, and when.
    releases: Mutex<Option<(Instant, Releases)>>,
    latest: Arc<LatestPacks>,
    sites: PackSites,
}

impl Installers {
    /// `root` is the launcher's local data folder and `instances` the instances in it. The project cache and the download history are opened in their folders there; one that cannot be opened lives in memory for this run. `app` is where the files the app serves itself are downloaded from, `sites` what the installs of modpacks that are not the app's ask.
    pub fn new(
        root: impl Into<PathBuf>,
        instances: Instances,
        app: AppHost,
        sites: PackSites,
    ) -> Result<Self, SetupError> {
        let layout = Layout::new(root);
        for folder in [layout.data(), layout.cache()] {
            if let Err(error) = std::fs::create_dir_all(&folder) {
                log::warn!("could not make {}: {error}", folder.display());
            }
        }
        let cache = ProjectCache::open(&layout.projects())?;
        let history = DownloadHistory::open(&layout.downloads())?;
        Ok(Self::with(
            layout,
            instances,
            Downloader::new(app)?,
            Mojang::default(),
            LoaderSources::default(),
            cache,
            history,
            sites,
        ))
    }

    #[allow(clippy::too_many_arguments)]
    fn with(
        layout: Layout,
        instances: Instances,
        downloader: Downloader,
        mojang: Mojang,
        loaders: LoaderSources,
        cache: ProjectCache,
        history: DownloadHistory,
        sites: PackSites,
    ) -> Self {
        instances.remove_unfinished_adds();
        Self {
            layout,
            instances,
            downloader: Arc::new(downloader),
            mojang: Arc::new(mojang),
            loaders: Arc::new(loaders),
            cache,
            history,
            holding: Arc::default(),
            installers: Mutex::default(),
            releases: Mutex::default(),
            latest: Arc::new(LatestPacks::new(LATEST_FRESH_FOR)),
            sites,
        }
    }

    /// The versions of Minecraft an instance can be made for, the newest first: Mojang's full releases from 1.19 on.
    pub async fn minecraft_versions(&self) -> Result<Vec<String>, InstallError> {
        Ok(self.releases().await?.offered().to_vec())
    }

    /// The versions of a loader an instance for Minecraft `minecraft_version` can be made with, the stable ones first and each group the newest first: NeoForge and Forge as their Mavens publish them for that Minecraft version, Fabric and Quilt as their meta servers list them (a version of those runs on every Minecraft version the server has mappings for).
    pub async fn loader_versions(
        &self,
        kind: LoaderKind,
        minecraft_version: &str,
    ) -> Result<Vec<LoaderVersion>, InstallError> {
        let downloader = &self.downloader;
        let maven = |family| async move {
            let url = self.loaders.maven_url(family);
            forge::versions(downloader, url, family, minecraft_version).await
        };
        let meta =
            |family| fabric::versions(downloader, self.loaders.meta_url(family), minecraft_version);
        match kind {
            LoaderKind::NeoForge => maven(forge::Family::NeoForge).await,
            LoaderKind::Forge => maven(forge::Family::Forge).await,
            LoaderKind::Fabric => meta(fabric::Family::Fabric).await,
            LoaderKind::Quilt => meta(fabric::Family::Quilt).await,
        }
    }

    /// What a modpack has to run on for this launcher to install it: NeoForge, Forge, Fabric or Quilt, on a version among `minecraft_versions`.
    pub async fn pack_fit(&self) -> Result<PackFit, InstallError> {
        Ok(pack_fit_of(&self.releases().await?))
    }

    /// One page of the modpacks on `site` this launcher can install that match `text`, narrowed by `filters`; without a sort, the most downloaded first when `text` is empty. Each is marked with the instance that already holds its pack.
    pub async fn search_packs(
        &self,
        site: &impl ContentSource,
        text: &str,
        filters: ContentFilters,
        page: ContentPage,
    ) -> Result<PackHits, InstallError> {
        let fit = self.pack_fit().await?;
        let found = site
            .search_packs(&pack_query(text, filters, page), &fit)
            .await?;
        let instances = self.instances.list().await?;
        let of = site.site();
        let projects = found
            .projects
            .into_iter()
            .map(|hit| {
                let instance = instance_of_pack(&instances, &of, &hit.project.id)
                    .map(|instance| instance.id.clone());
                PackHit { hit, instance }
            })
            .collect();
        Ok(PackHits {
            projects,
            pagination: found.pagination,
        })
    }

    /// How many modpacks `search_packs` would find, as the site counts them.
    pub async fn count_packs(
        &self,
        site: &impl ContentSource,
        text: &str,
        filters: ContentFilters,
    ) -> Result<u32, InstallError> {
        let fit = self.pack_fit().await?;
        let query = pack_query(text, filters, ContentPage::default());
        Ok(site.count_packs(&query, &fit).await?)
    }

    /// Everything `site` tells about the modpack with this ID. `ContentNotFound` for a project that is not a modpack.
    pub async fn pack_details(
        &self,
        site: &impl ContentSource,
        project_id: &str,
    ) -> Result<ProjectDetails, InstallError> {
        let details = site.project_details(project_id).await?;
        if details.project.kind != ContentKind::Modpack {
            return Err(InstallError::ContentNotFound(site.site()));
        }
        Ok(details)
    }

    /// One page of the versions of the modpack with this ID on `site`, newest first, each marked whether this launcher installs it, naming the version an instance of the pack holds.
    pub async fn pack_versions(
        &self,
        site: &impl ContentSource,
        project_id: &str,
        page: ContentPage,
    ) -> Result<PackVersions, InstallError> {
        let fit = self.pack_fit().await?;
        let listed = site
            .files(project_id, &ContentTarget::default(), page)
            .await?;
        let instances = self.instances.list().await?;
        let held = instance_of_pack(&instances, &site.site(), project_id)
            .and_then(|instance| instance.origin.pack_version_id().map(str::to_owned));
        let files = listed
            .files
            .into_iter()
            .map(|file| PackVersion {
                fits: fit.fits(&file),
                file,
            })
            .collect();
        Ok(PackVersions {
            files,
            pagination: listed.pagination,
            held,
            newest: None,
        })
    }

    /// One page of the versions of the modpack `instance` installs from, as `pack_versions` lists them, with the version the instance holds and the newest one that runs on its game. The first page names the newest one itself, and what it says is kept for the next check; a later page asks `newest_pack_version`. `NoPack` for an instance whose pack no site knows. CurseForge is asked with the player's key when one is set, through `app` otherwise.
    pub async fn instance_pack_versions(
        &self,
        instance: &Instance,
        app: &impl AppContent,
        page: ContentPage,
    ) -> Result<PackVersions, InstallError> {
        let Some((site, Some(project_id))) = instance.origin.pack_site() else {
            return Err(InstallError::NoPack);
        };
        let installer = self.of(instance);
        let fit = self.pack_fit().await?;
        let game = installer.pack_game().await?;
        let target = game.as_ref().map(manage::target_of).unwrap_or_default();
        let listed = match site {
            ProjectSource::Modrinth => self.sites.modrinth.files(project_id, &target, page).await?,
            ProjectSource::Curseforge => {
                installer
                    .curseforge(app)
                    .files(project_id, &target, page)
                    .await?
            }
            other @ ProjectSource::Other(_) => return Err(InstallError::ContentNotFound(other)),
        };
        let newest = match &game {
            Some(game) if page.page == 0 => {
                let on_page = listed
                    .files
                    .iter()
                    .find(|file| fits_target(file, &target))
                    .cloned();
                match on_page {
                    None if listed.pagination.total_pages > 1 => {
                        installer.newest_pack_version(app, game).await?
                    }
                    found => {
                        installer.remember_newest_pack_version(game, found.as_ref());
                        found
                    }
                }
            }
            Some(game) => installer.newest_pack_version(app, game).await?,
            None => None,
        };
        let files = listed
            .files
            .into_iter()
            .filter(|file| fits_target(file, &target))
            .map(|file| PackVersion {
                fits: fit.fits(&file),
                file,
            })
            .collect();
        Ok(PackVersions {
            files,
            pagination: listed.pagination,
            held: instance.origin.pack_version_id().map(str::to_owned),
            newest: newest.map(|file| file.id),
        })
    }

    /// The newest version of the modpack with this ID on `site` that this launcher installs, on `loader` and `minecraft_version` when they are given. `PackUnfit` when the pack has none.
    pub async fn pack_newest(
        &self,
        site: &impl ContentSource,
        project_id: &str,
        loader: Option<ContentLoader>,
        minecraft_version: Option<String>,
    ) -> Result<ContentFile, InstallError> {
        let fit = self.pack_fit().await?;
        let target = ContentTarget {
            minecraft_version,
            loader,
        };
        newest_fitting(site, project_id, &target, |file| fit.fits(file))
            .await?
            .ok_or(InstallError::PackUnfit)
    }

    /// A new instance for the modpack version with this ID on `site`, named and described after its project as `import_pack_file` names one the site knows. The instance is made first and the version's pack file is downloaded straight into it as the instance's run: listed among the downloads with its size and progress and cancellable. The file is checked against the hash the site publishes and read as a pack; a download that fails, is cancelled or brings no pack takes the instance away again, and one the launcher does not see the end of is removed at the next start. `PackUnfit` for a version this launcher does not install, `ContentNotFound` for a file of something other than a modpack, and `ContentManual` for a pack zip its author does not let a launcher download: the player downloads it from its page and imports it.
    pub async fn add_pack_version(
        &self,
        site: &impl ContentSource,
        version_id: &str,
    ) -> Result<Instance, InstallError> {
        let file = site.file(version_id).await?;
        if !self.pack_fit().await?.fits(&file) {
            return Err(InstallError::PackUnfit);
        }
        let hosts = Hosts::of(Some(&file.download.served_by));
        if file.download.url.is_none() || hosts == Hosts::Unknown {
            return Err(InstallError::content_download(
                &file,
                ContentDownloadError::Manual,
            ));
        }
        let project = site
            .projects(&[&file.project_id])
            .await?
            .into_iter()
            .next()
            .filter(|project| project.kind == ContentKind::Modpack)
            .ok_or(InstallError::ContentNotFound(site.site()))?;
        let name = named(&project.name).unwrap_or_else(|| UNNAMED_PACK.to_owned());
        let described = InstanceProject {
            name: name.clone(),
            summary: project.summary,
            icon_url: project.icon_url,
            url: project.url,
        };
        let origin = pack_origin(site.site(), Some(project.id), Some(file.id.clone()))?;
        let instance = self
            .instances
            .create_pack(&name, origin, Some(described))
            .await?;
        let adding = instance.folder().join(pack::ADDING_FILE);
        let fetched = match tokio::fs::write(&adding, b"").await {
            Ok(()) => self.of(&instance).fetch_pack_file(&file).await,
            Err(error) => Err(InstallError::Disk(error)),
        };
        let fetched = fetched.and(
            tokio::fs::remove_file(&adding)
                .await
                .map_err(InstallError::Disk),
        );
        if let Err(error) = fetched {
            if let Err(removal) = self.remove(&instance).await {
                log::warn!(
                    "the instance {} that got no pack file stays: {}",
                    instance.id,
                    with_causes(&removal)
                );
            }
            return Err(error);
        }
        log::info!(
            "the instance {} holds version {} of {} from {}",
            instance.id,
            file.id,
            name,
            site.site().name()
        );
        Ok(instance)
    }

    /// What the pack file at `path` holds, read the way `import_pack_file` reads it, with the same refusals.
    pub async fn peek_pack_file(&self, path: &Path) -> Result<PackFilePreview, InstallError> {
        let kept = KeptPack::read(path).await?;
        Ok(PackFilePreview {
            site: kept.site(),
            game: ReleaseGame::of_game(kept.game()),
            files: kept.file_count(),
            name: kept.name().to_owned(),
            version: kept.version().to_owned(),
        })
    }

    /// A new instance without a pack, as `Instances::create_custom` makes it, for a version among `minecraft_versions`: an older release is refused as too old, a version Mojang does not list as not existing.
    pub async fn create_custom(
        &self,
        name: &str,
        minecraft_version: &str,
        loader: Option<&str>,
    ) -> Result<Instance, InstallError> {
        self.releases().await?.check(minecraft_version)?;
        self.instances
            .create_custom(name, minecraft_version, loader)
            .await
    }

    /// A new instance for the modpack in the pack file at `path`, with a copy of the file. The file is read first, so one that is not a pack, or a pack this launcher cannot install, makes no instance. The site whose format the file is in is asked which modpack the file is, by its hash: Modrinth for a Modrinth pack, `curseforge` for a CurseForge zip. A known one names the instance after its project and keeps the project's summary, icon and page; one the site does not know is named as the file names itself and has no IDs. The site not answering at all is an error, and the player can try again.
    pub async fn import_pack_file(
        &self,
        path: &Path,
        modrinth: &Modrinth,
        curseforge: &impl ContentSource,
    ) -> Result<Instance, InstallError> {
        let kept = KeptPack::read(path).await?;
        let known = match &kept {
            KeptPack::Modrinth(_) => {
                let sha1 = Sha1::of_file(path).await.map_err(InstallError::Disk)?;
                modrinth.pack_of(&sha1.to_string()).await?.map(|pack| {
                    let project = Project {
                        source: ProjectSource::Modrinth,
                        id: pack.project_id,
                        slug: String::new(),
                        kind: ContentKind::Modpack,
                        name: pack.name,
                        summary: pack.summary,
                        author: None,
                        icon_url: pack.icon_url,
                        url: pack.url,
                        latest_files: Vec::new(),
                    };
                    (project, pack.version_id)
                })
            }
            KeptPack::Curseforge(_) => {
                let hashed = path.to_owned();
                let (sha1, fingerprint) =
                    tokio::task::spawn_blocking(move || hash::hashes_of(&hashed))
                        .await
                        .map_err(|error| InstallError::Disk(io::Error::other(error)))?
                        .map_err(InstallError::Disk)?;
                let hashed = HashedFile {
                    sha1: sha1.to_string(),
                    fingerprint,
                };
                curseforge
                    .identify(&[hashed])
                    .await?
                    .into_iter()
                    .find(|found| found.project.kind == ContentKind::Modpack)
                    .map(|found| (found.project, found.file.id))
            }
        };
        self.import_pack(path, kept, known).await
    }

    /// The instance for the pack file at `path`, read as `kept`: named and described after `known`, the project and version ID its site answered, when the site knows the file, after the file otherwise.
    async fn import_pack(
        &self,
        path: &Path,
        kept: KeptPack,
        known: Option<(Project, String)>,
    ) -> Result<Instance, InstallError> {
        let site = kept.site();
        let (name, origin, project) = match known {
            Some((pack, version_id)) => {
                let name = named(&pack.name)
                    .or_else(|| named(kept.name()))
                    .unwrap_or_else(|| UNNAMED_PACK.to_owned());
                let project = InstanceProject {
                    name: name.clone(),
                    summary: pack.summary,
                    icon_url: pack.icon_url,
                    url: pack.url,
                };
                let origin = pack_origin(site, Some(pack.id), Some(version_id))?;
                (name, origin, Some(project))
            }
            None => {
                log::info!(
                    "{} does not know the pack file, the instance is named as the file names itself",
                    site.name()
                );
                let name = named(kept.name()).unwrap_or_else(|| UNNAMED_PACK.to_owned());
                (name, pack_origin(site, None, None)?, None)
            }
        };
        let instance = self.instances.create_pack(&name, origin, project).await?;
        let kept = instance.folder().join(kept.file_name());
        if let Err(error) = tokio::fs::copy(path, &kept).await {
            log::error!(
                "could not copy the pack file to {}: {error}",
                kept.display()
            );
            if let Err(removal) = tokio::fs::remove_dir_all(instance.folder()).await {
                log::warn!(
                    "the folder {} of the instance that got no pack file stays: {removal}",
                    instance.folder().display()
                );
            }
            return Err(InstallError::Disk(error));
        }
        log::info!(
            "the instance {} holds the pack file {} as {}",
            instance.id,
            path.display(),
            name
        );
        Ok(instance)
    }

    /// Mojang's releases, read once an hour. When Mojang cannot be reached, the last answer of this run serves.
    async fn releases(&self) -> Result<Releases, InstallError> {
        let kept = self
            .releases
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some((read_at, releases)) = &kept {
            if read_at.elapsed() < RELEASES_FRESH_FOR {
                return Ok(releases.clone());
            }
        }
        match self.mojang.releases(&self.downloader).await {
            Ok(releases) => {
                let mut cached = self.releases.lock().unwrap_or_else(PoisonError::into_inner);
                *cached = Some((Instant::now(), releases.clone()));
                Ok(releases)
            }
            Err(error) => match kept {
                Some((_, releases)) => {
                    log::warn!(
                        "Mojang's list of versions could not be read again, the one from before serves: {}",
                        with_causes(&error)
                    );
                    Ok(releases)
                }
                None => Err(error),
            },
        }
    }

    /// Whether a repair of any instance is on. It rewrites what the game runs on, so no game starts meanwhile.
    pub fn repairing(&self) -> bool {
        let installers: Vec<Arc<Installer>> = self.installers().values().cloned().collect();
        installers.iter().any(|installer| installer.repairing())
    }

    /// Whether the game of `instance` may start now. Refused with `InstallError::Repairing` while a repair of any instance rewrites what the game runs on, and with `InstallError::InProgress` while any run of this instance (an install, a content change, a removal) rewrites or deletes its folder. Ask it after the game counts as running, as `Game::play_when` does: a repair counts in `repairing` before it asks about the game, so of a repair and a game that start in the same moment one always loses. The other runs ask about the game before they claim the installer, so such a run and a game that start in the same moment can both get through.
    pub fn game_allowed(&self, instance: &Instance) -> Result<(), InstallError> {
        if self.repairing() {
            return Err(InstallError::Repairing);
        }
        let running = self
            .known(&instance.id)
            .is_some_and(|installer| installer.running.is_claimed());
        match running {
            true => Err(InstallError::InProgress),
            false => Ok(()),
        }
    }

    /// What the installers of every instance downloaded, and how it ended.
    pub fn history(&self) -> &DownloadHistory {
        &self.history
    }

    /// The runs of every instance that are on and said what they download, in the order of their instances.
    pub fn running(&self) -> Vec<RunningDownload> {
        let installers: Vec<Arc<Installer>> = self.installers().values().cloned().collect();
        let mut running: Vec<RunningDownload> = installers
            .iter()
            .filter_map(|installer| installer.download())
            .collect();
        running.sort_by_cached_key(|download| download.instance.to_string());
        running
    }

    /// The installer of this instance: the same one for as long as the instance stays in its folder, so what it is doing can be asked and stopped at any time. An instance whose folder was renamed gets a new one, for where it is now.
    pub fn of(&self, instance: &Instance) -> Arc<Installer> {
        let mut installers = self.installers();
        let known = installers
            .get(&instance.id)
            .filter(|known| known.instance.folder() == instance.folder());
        if let Some(known) = known {
            return Arc::clone(known);
        }
        let installer = Arc::new(self.new_for(instance));
        installers.insert(instance.id.clone(), Arc::clone(&installer));
        installer
    }

    /// What the installer of the instance with this ID is doing. Nothing, when the instance was never installed into or is gone.
    pub fn status(&self, id: &InstanceId) -> InstallStatus {
        self.known(id)
            .map_or_else(InstallStatus::idle, |installer| installer.status())
    }

    /// Stops the run of the instance with this ID, as `Installer::cancel` does.
    pub fn cancel(&self, id: &InstanceId) -> bool {
        self.known(id).is_some_and(|installer| installer.cancel())
    }

    /// Deletes the instance, as `Installer::remove` does. An instance that is gone no longer has an installer.
    pub async fn remove(&self, instance: &Instance) -> Result<(), InstallError> {
        let installer = self.of(instance);
        installer.remove().await?;
        let mut installers = self.installers();
        let still_this_one = installers
            .get(&instance.id)
            .is_some_and(|kept| Arc::ptr_eq(kept, &installer));
        if still_this_one {
            installers.remove(&instance.id);
        }
        Ok(())
    }

    fn new_for(&self, instance: &Instance) -> Installer {
        Installer {
            layout: self.layout.clone(),
            instances: self.instances.clone(),
            folder_waits: AtomicBool::new(instance.waits_for_its_name()),
            moved: AtomicBool::new(false),
            instance: instance.clone(),
            downloader: Arc::clone(&self.downloader),
            mojang: Arc::clone(&self.mojang),
            loaders: Arc::clone(&self.loaders),
            ask_free_space: disk::free_space,
            cache: self.cache.clone(),
            history: self.history.clone(),
            holding: Arc::clone(&self.holding),
            running: Busy::new(),
            state: Mutex::default(),
            stop: watch::Sender::new(Stop::Possible),
            details_asked: Mutex::default(),
            projects_failed_at: Mutex::default(),
            contents_refreshed_at: Mutex::default(),
            modrinth_failed_at: Mutex::default(),
            fingerprints_failed_at: Mutex::default(),
            describing: tokio::sync::Mutex::new(()),
            latest: Arc::clone(&self.latest),
            sites: self.sites.clone(),
        }
    }

    fn known(&self, id: &InstanceId) -> Option<Arc<Installer>> {
        self.installers().get(id).cloned()
    }

    fn installers(&self) -> std::sync::MutexGuard<'_, HashMap<InstanceId, Arc<Installer>>> {
        self.installers
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// Installs what the game of one instance needs, one step after the other.
pub struct Installer {
    layout: Layout,
    instances: Instances,
    /// Whether the folder of the instance may still be named after its modpack.
    folder_waits: AtomicBool,
    /// Set once the instance moved into the folder named after its modpack: this installer is the one of the folder it left, and nothing is claimed through it anymore.
    moved: AtomicBool,
    pub(crate) instance: Instance,
    pub(crate) downloader: Arc<Downloader>,
    mojang: Arc<Mojang>,
    loaders: Arc<LoaderSources>,
    ask_free_space: fn(&Path) -> io::Result<u64>,
    pub(crate) cache: ProjectCache,
    pub(crate) history: DownloadHistory,
    /// How many installers of this launcher hold the lock on the shared folder: one at most, since the lock is a file lock that a second claim in this process does not get either.
    holding: Arc<AtomicUsize>,
    running: Busy,
    state: Mutex<State>,
    stop: watch::Sender<Stop>,
    /// The release the app was asked about for the project and the source of its files, so a file the app cannot place is asked about once per run of the launcher, not on every start.
    details_asked: Mutex<Option<String>>,
    /// When the app last failed to answer about the projects of the contents, so the listing does not wait for it again right away.
    projects_failed_at: Mutex<Option<Instant>>,
    /// When the listing last asked the app anew about pack files whose projects had aged, so it asks once a day for this instance, also when the app did not answer.
    contents_refreshed_at: Mutex<Option<Instant>>,
    /// When Modrinth last failed to say what the files put there by hand are, for the same reason.
    pub(crate) modrinth_failed_at: Mutex<Option<Instant>>,
    /// When the app's fingerprint lookup last failed: its own backoff, since that route depends on CurseForge answering and the pack files lookup does not.
    fingerprints_failed_at: Mutex<Option<Instant>>,
    /// Held while the instance file is rewritten with the pack's project, so a check and a run that learn of it at once do not write the file over each other.
    describing: tokio::sync::Mutex<()>,
    latest: Arc<LatestPacks>,
    sites: PackSites,
}

impl Installer {
    /// CurseForge for the files of a pack that is not the app's: asked with the player's key when one is set, through the app otherwise.
    fn curseforge<'a, S: AppContent>(&self, app: &'a S) -> Curseforge<&'a S> {
        match &self.sites.curseforge_key {
            Some(key) => Curseforge::with_key(app, Arc::clone(key)),
            None => Curseforge::new(app),
        }
    }

    fn may_ask_about_projects(&self) -> bool {
        Self::may_ask(&self.projects_failed_at)
    }

    fn projects_failed(&self) {
        Self::failed(&self.projects_failed_at);
    }

    fn may_refresh_contents(&self) -> bool {
        let refreshed_at = self
            .contents_refreshed_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        refreshed_at.is_none_or(|at| at.elapsed() >= CONTENTS_REFRESH_EVERY)
    }

    fn begin_contents_refresh(&self) -> bool {
        let mut refreshed_at = self
            .contents_refreshed_at
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if refreshed_at.is_some_and(|at| at.elapsed() < CONTENTS_REFRESH_EVERY) {
            return false;
        }
        *refreshed_at = Some(Instant::now());
        true
    }

    fn may_ask_modrinth(&self) -> bool {
        Self::may_ask(&self.modrinth_failed_at)
    }

    fn modrinth_failed(&self) {
        Self::failed(&self.modrinth_failed_at);
    }

    fn may_ask_fingerprints(&self) -> bool {
        Self::may_ask(&self.fingerprints_failed_at)
    }

    fn fingerprints_failed(&self) {
        Self::failed(&self.fingerprints_failed_at);
    }

    fn may_ask(failed_at: &Mutex<Option<Instant>>) -> bool {
        let failed_at = failed_at.lock().unwrap_or_else(PoisonError::into_inner);
        failed_at.is_none_or(|at| at.elapsed() >= PROJECTS_RETRY_AFTER)
    }

    fn failed(failed_at: &Mutex<Option<Instant>>) {
        let mut failed_at = failed_at.lock().unwrap_or_else(PoisonError::into_inner);
        *failed_at = Some(Instant::now());
    }

    fn asked_about(&self, version: &str) -> bool {
        let asked = self
            .details_asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        asked.as_deref() == Some(version)
    }

    fn remember_asked(&self, version: &str) {
        let mut asked = self
            .details_asked
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        *asked = Some(version.to_owned());
    }

    fn repairing(&self) -> bool {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.repair && self.running.is_claimed()
    }

    pub fn status(&self) -> InstallStatus {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let running = self.running.is_claimed();
        InstallStatus {
            running,
            step: state.step,
            waiting: state.waiting,
            cancellable: running && *self.stop.borrow() == Stop::Possible,
            progress: state.progress.snapshot(),
        }
    }

    /// What the run that is on downloads. `None` while nothing runs, and while a run has not said yet what it brings: it is still asking, or it found everything in place.
    pub fn download(&self) -> Option<RunningDownload> {
        let status = self.status();
        if !status.running {
            return None;
        }
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let declared = state.declared.as_ref()?;
        let (first, rest) = declared.items.split_first()?;
        Some(RunningDownload {
            instance: self.instance.id.clone(),
            item: first.clone(),
            more: rest.len(),
            status,
        })
    }

    /// Stops the running install or repair, which then ends with `InstallError::Cancelled`. What it has downloaded stays, and the next run continues from there. `false` when nothing is running or when the run is already replacing the installed release, which it finishes.
    pub fn cancel(&self) -> bool {
        if !self.running.is_claimed() {
            return false;
        }
        self.stop.send_if_modified(|stop| {
            let possible = *stop == Stop::Possible;
            if possible {
                *stop = Stop::Asked;
            }
            possible
        });
        *self.stop.borrow() == Stop::Asked
    }

    /// Downloads the pack file of the modpack version `file` into the instance as the run that gives the instance its pack: listed among the downloads with its size and progress and cancellable until the file is in place. It stays out of the history, where the install of the pack that follows is the run worth keeping. The file is read afterwards, so one that is not a pack fails the run. A run that does not end with the file in place leaves nothing behind.
    pub(crate) async fn fetch_pack_file(&self, file: &ContentFile) -> Result<(), InstallError> {
        let (_running, progress) = self.begin(Stop::Possible)?;
        self.declare_shown(
            vec![DownloadItem {
                kind: DownloadKind::Modpack,
                action: DownloadAction::Install,
                name: self.instance.name.clone(),
                file: file.file_name.clone(),
                icon_url: self.instance.icon_url(),
            }],
            false,
        )
        .await;
        let fetched = async {
            self.fetch_pack_file_within(file, &progress).await?;
            self.pass_the_last_stop()
        };
        let fetched = fetched.await;
        self.finish(fetched).await
    }

    /// Downloads the pack file of `file` next to the one the instance keeps, as part of the run `progress` belongs to, reads it as a pack, notes that the instance holds that version now, and only then puts it in the kept one's place. A download that fails, is cancelled, brings no pack or whose version the instance file does not take is removed and leaves the kept file as it was; a run that ends between the note and the move leaves the file next to the kept one, and `finish_pack_swap` moves it at the next run.
    async fn fetch_pack_file_within(
        &self,
        file: &ContentFile,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        let kept = kept_pack_file(&self.instance.origin).ok_or(InstallError::Pack)?;
        self.update(|state| state.step = Some(Step::Pack));
        let instance = self.instance.folder();
        let kept = instance.join(kept);
        let incoming = pack::incoming_pack_file(&kept);
        let download = Download {
            path: incoming.clone(),
            ..Download::of_content(file, instance)
                .map_err(|error| InstallError::content_download(file, error))?
        };
        let mut stop = self.stop.subscribe();
        let stopped = async move {
            let _ = stop.wait_for(|stop| *stop == Stop::Asked).await;
        };
        let fetched = async {
            self.downloader
                .fetch_unless(vec![download], progress, stopped)
                .await?;
            if *self.stop.borrow() == Stop::Asked {
                return Err(InstallError::Cancelled);
            }
            KeptPack::read(&incoming).await?;
            self.instance.hold_pack_version(&file.id).await.map(drop)
        };
        if let Err(error) = fetched.await {
            if let Err(removal) = tokio::fs::remove_file(&incoming).await {
                if removal.kind() != io::ErrorKind::NotFound {
                    log::warn!(
                        "the pack file that was not taken stays at {}: {removal}",
                        incoming.display()
                    );
                }
            }
            return Err(error);
        }
        tokio::fs::rename(&incoming, &kept).await.map_err(|error| {
            log::warn!(
                "the pack file stays at {} until the next run takes it: {error}",
                incoming.display()
            );
            InstallError::Disk(error)
        })
    }

    /// Takes a downloaded pack file that an earlier run did not get to put in the kept one's place: one that reads as a pack takes its place, one that does not is removed. Answers whether the kept file changed.
    async fn finish_pack_swap(&self) -> Result<bool, InstallError> {
        let Some(kept) = kept_pack_file(&self.instance.origin) else {
            return Ok(false);
        };
        let kept = self.instance.folder().join(kept);
        let incoming = pack::incoming_pack_file(&kept);
        if !tokio::fs::try_exists(&incoming).await.unwrap_or(false) {
            return Ok(false);
        }
        match KeptPack::read(&incoming).await {
            Ok(_) => {
                log::info!(
                    "a downloaded pack file was left at {}, it takes the kept file's place",
                    incoming.display()
                );
                tokio::fs::rename(&incoming, &kept)
                    .await
                    .map_err(InstallError::Disk)?;
                Ok(true)
            }
            Err(error) => {
                log::warn!(
                    "the file left at {} is not a pack and is removed: {}",
                    incoming.display(),
                    with_causes(&error)
                );
                tokio::fs::remove_file(&incoming)
                    .await
                    .map_err(InstallError::Disk)?;
                Ok(false)
            }
        }
    }

    /// What a modpack has to run on for this launcher to install it, as `Installers::pack_fit` answers it, read from Mojang each time.
    async fn pack_fit(&self) -> Result<PackFit, InstallError> {
        let releases = self.mojang.releases(&self.downloader).await?;
        Ok(pack_fit_of(&releases))
    }

    /// Puts the pack file of the version `file` is in place of the one the instance keeps, and notes that the instance holds that version now.
    async fn swap_pack_file(
        &self,
        file: &ContentFile,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        self.fetch_pack_file_within(file, progress).await?;
        log::info!("the pack file holds version {} of the modpack now", file.id);
        Ok(())
    }

    /// The ID of the pack file's version on its site as the instance file says right now, which a swapped pack file changes while this installer's copy of the instance keeps the ID it was made with. `None` when the site does not know the file, and for an instance that installs from no pack file.
    async fn held_version(&self) -> Result<Option<String>, InstallError> {
        let found = self.instances.find(&self.instance.id).await?;
        Ok(found.origin.pack_version_id().map(str::to_owned))
    }

    /// The Minecraft version and loader the instance runs: the installed release's, else what the pack file the instance keeps is made for. `None` for an instance without either.
    async fn pack_game(&self) -> Result<Option<GameVersion>, InstallError> {
        if let Some(game) = self.game().await? {
            return Ok(Some(game));
        }
        let kept = match KeptPack::read_kept(&self.instance.origin, self.instance.folder()).await {
            Ok(kept) => kept,
            Err(InstallError::PackFileGone) => None,
            Err(error) => return Err(error),
        };
        Ok(kept.map(|kept| kept.game().clone()))
    }

    /// What the newest version of the instance's modpack for `game` is remembered under: the site, the project and the game. `None` for an instance that installs from no pack file a site knows.
    fn newest_version_key(&self, game: &GameVersion) -> Option<String> {
        let (site, Some(project_id)) = self.instance.origin.pack_site()? else {
            return None;
        };
        let site_name = match site {
            ProjectSource::Modrinth => "modrinth",
            ProjectSource::Curseforge => "curseforge",
            ProjectSource::Other(_) => return None,
        };
        let target = manage::target_of(game);
        Some(format!(
            "{site_name}/{project_id}/{}",
            manage::target_key(&target)
        ))
    }

    /// Keeps `newest` as the site's word on the newest version of the instance's modpack for `game`, as `newest_pack_version` would have found it.
    fn remember_newest_pack_version(&self, game: &GameVersion, newest: Option<&ContentFile>) {
        if let Some(key) = self.newest_version_key(game) {
            self.latest.remember_version(&key, &newest.cloned());
        }
    }

    /// The newest version of the modpack on its site that runs on `game`, for an instance that installs from a pack file the site knows. `None` when the site has none, and for every other instance. CurseForge is asked with the player's key when one is set, through `app` otherwise. The site's answer is kept for a minute per pack and game, shared by every installer, since it costs every page of the pack's files until one fits. A second asker waits for the answer under way and takes it; when that answer does not come, it asks on its own.
    pub(crate) async fn newest_pack_version(
        &self,
        app: &impl AppContent,
        game: &GameVersion,
    ) -> Result<Option<ContentFile>, InstallError> {
        let Some((site, Some(project_id))) = self.instance.origin.pack_site() else {
            return Ok(None);
        };
        let Some(key) = self.newest_version_key(game) else {
            return Ok(None);
        };
        if let Some(newest) = self.latest.remembered_version(&key) {
            return Ok(newest);
        }
        let asking = match self.latest.ask(&format!("version:{key}")) {
            Ok(asking) => Some(asking),
            Err(mut waiting) => {
                let _ = waiting.changed().await;
                if let Some(newest) = self.latest.remembered_version(&key) {
                    return Ok(newest);
                }
                None
            }
        };
        let target = manage::target_of(game);
        let answer = match site {
            ProjectSource::Modrinth => {
                newest_fitting(&*self.sites.modrinth, project_id, &target, |_| true).await
            }
            ProjectSource::Curseforge => {
                newest_fitting(&self.curseforge(app), project_id, &target, |_| true).await
            }
            ProjectSource::Other(_) => Ok(None),
        };
        if let Ok(newest) = &answer {
            self.latest.remember_version(&key, newest);
        }
        drop(asking);
        answer
    }

    /// The version with this ID of the modpack the instance installs from, as its site describes it. `ContentNotFound` for a version of another project, `PackUnfit` for one this launcher does not install.
    async fn pack_version(
        &self,
        app: &impl AppContent,
        version_id: &str,
    ) -> Result<ContentFile, InstallError> {
        let Some((site, project_id)) = self.instance.origin.pack_site() else {
            return Err(InstallError::NoPack);
        };
        let file = match site {
            ProjectSource::Modrinth => self.sites.modrinth.file(version_id).await?,
            ProjectSource::Curseforge => self.curseforge(app).file(version_id).await?,
            other @ ProjectSource::Other(_) => return Err(InstallError::ContentNotFound(other)),
        };
        if project_id.is_some_and(|project| project != file.project_id) {
            return Err(InstallError::ContentNotFound(site));
        }
        if !self.pack_fit().await?.fits(&file) {
            return Err(InstallError::PackUnfit);
        }
        Ok(file)
    }

    /// Compares the installed release with the newest one and downloads nothing. For the app's pack the app is asked, for a pack of another site that site; when neither can be asked, an installed release is offered as it is. An instance that was created before the app said what its modpack is called is named here, and as long as nothing is installed its folder is named with it, once.
    pub async fn pack_state(
        &self,
        source: &(impl PackSource + AppContent),
    ) -> Result<PackState, InstallError> {
        let Origin::Createrington { slug } = &self.instance.origin else {
            return self.pack_file_state(source).await;
        };
        let installed = self.record().await?;
        let latest = match self.latest_pack(source, slug).await {
            Ok(pack) => {
                self.describe(&pack).await;
                if installed.is_none() {
                    self.name_folder().await;
                }
                Some(pack)
            }
            Err(error) if is_definite(&error) => return Err(error.into()),
            Err(error) => {
                log::warn!(
                    "the app did not say which release is the newest: {}",
                    with_causes(&error)
                );
                None
            }
        };
        Ok(PackState::of(installed, latest))
    }

    /// The newest release of the pack `slug`: what the app said within the last minute, or the app is asked now. A second asker waits for the answer under way and takes it; when that answer does not come, it asks on its own. An answer that is no answer is not kept.
    async fn latest_pack(&self, source: &impl PackSource, slug: &str) -> Result<Pack, ApiError> {
        if let Some(pack) = self.latest.remembered(slug) {
            return Ok(pack);
        }
        let asking = match self.latest.ask(slug) {
            Ok(asking) => Some(asking),
            Err(mut waiting) => {
                let _ = waiting.changed().await;
                if let Some(pack) = self.latest.remembered(slug) {
                    return Ok(pack);
                }
                None
            }
        };
        let answer = source.latest_pack(slug).await;
        if let Ok(pack) = &answer {
            self.latest.remember(slug, pack);
        }
        drop(asking);
        answer
    }

    async fn describe(&self, pack: &Pack) {
        let Some(project) = &pack.project else {
            return;
        };
        let _describing = self.describing.lock().await;
        if let Err(error) = self.instance.describe(project).await {
            log::warn!(
                "the instance could not be named after {}: {}",
                project.name,
                with_causes(&error)
            );
        }
    }

    async fn name_folder(&self) {
        if !self.folder_waits.load(Ordering::Acquire) {
            return;
        }
        let Ok(_claimed) = self.claim() else {
            return;
        };
        let _describing = self.describing.lock().await;
        let folder = self.instance.folder();
        if !matches!(pack::record(folder).await, Ok(None)) || pack::under_way(folder).await {
            return;
        }
        match self.instances.name_folder(&self.instance.id).await {
            Ok(Named::NotYet) => {}
            Ok(named) => {
                self.folder_waits.store(false, Ordering::Release);
                if named == Named::Moved {
                    self.moved.store(true, Ordering::Release);
                }
            }
            Err(error) => log::warn!(
                "the folder {} could not be named after its modpack: {error}",
                folder.display()
            ),
        }
    }

    async fn keep_folder(&self) {
        if !self.folder_waits.load(Ordering::Acquire) {
            return;
        }
        let _describing = self.describing.lock().await;
        match self.instance.keep_folder().await {
            Ok(_) => self.folder_waits.store(false, Ordering::Release),
            Err(error) => log::warn!(
                "the folder {} could not be noted as kept: {}",
                self.instance.folder().display(),
                with_causes(&error)
            ),
        }
    }

    /// `installed_state`, and for an instance that installs from a pack file its site knows, the site's word on the newest version that runs on the installed game: a newer one than the instance holds is noted as `behind` for the Versions tab, never forced, since nothing requires the newest version of another pack. A site that does not answer leaves the state as it is.
    async fn pack_file_state(&self, app: &impl AppContent) -> Result<PackState, InstallError> {
        let mut state = self.installed_state().await?;
        let (Some(record), Some(held)) = (self.record().await?, self.held_version().await?) else {
            return Ok(state);
        };
        let game = record.game()?;
        let newest = match self.newest_pack_version(app, &game).await {
            Ok(newest) => newest,
            Err(error) => {
                log::warn!(
                    "the site did not say which version of the modpack is the newest: {}",
                    with_causes(&error)
                );
                None
            }
        };
        if let Some(newest) = newest {
            if newest.id != held {
                state.behind = true;
            }
            state.latest = Some(newest.version.unwrap_or(newest.display_name));
        }
        Ok(state)
    }

    /// The main action for what is installed, without asking the app which release is the newest. For an instance that installs from the pack file it keeps, the file's release is the newest.
    pub async fn installed_state(&self) -> Result<PackState, InstallError> {
        match &self.instance.origin {
            Origin::Createrington { .. } => Ok(PackState::of(self.record().await?, None)),
            Origin::Custom {
                minecraft_version,
                loader,
            } => {
                self.instance.usable()?;
                let game = GameVersion::parse(minecraft_version, loader.as_deref())?;
                let ready = is_ready(&self.layout.shared(), &game).await?;
                Ok(PackState::of_game(
                    minecraft_version,
                    loader.as_deref(),
                    ready,
                ))
            }
            Origin::Modrinth { .. } | Origin::Curseforge { .. } => {
                let installed = self.record().await?;
                let kept = match KeptPack::read_kept(&self.instance.origin, self.instance.folder())
                    .await
                {
                    Ok(kept) => kept,
                    Err(InstallError::PackFileGone) => {
                        log::warn!("the instance {} has lost its pack file", self.instance.id);
                        None
                    }
                    Err(error) => return Err(error),
                };
                Ok(PackState::of_pack_file(installed, kept.as_ref()))
            }
        }
    }

    /// Installs the newest release of the modpack and whatever it runs on: Java, Minecraft and the loader. A release that is already installed is updated to the newest one, unless the player picked it with `install_release`: then it stays. Once all of it is installed, the only question left is which release is the newest. When the app cannot be asked, a release that is completely installed counts as ready.
    pub async fn install(
        &self,
        source: &(impl PackSource + AppContent),
    ) -> Result<InstallOutcome, InstallError> {
        let (_running, progress) = self.begin(Stop::Possible)?;
        let result = self
            .unless_cancelled(self.run(source, &progress, false, Wanted::Followed))
            .await;
        self.finish(result).await
    }

    /// Installs the release with this version in place of the installed one. A release older than the newest is kept from then on: `install` and `repair` stay on it until `install_newest`.
    pub async fn install_release(
        &self,
        source: &(impl PackSource + AppContent),
        version: &str,
    ) -> Result<InstallOutcome, InstallError> {
        let (_running, progress) = self.begin(Stop::Possible)?;
        let wanted = Wanted::Release(version);
        let result = self
            .unless_cancelled(self.run(source, &progress, false, wanted))
            .await;
        self.finish(result).await
    }

    /// Installs the newest release in place of the installed one, also when that one is kept.
    pub async fn install_newest(
        &self,
        source: &(impl PackSource + AppContent),
    ) -> Result<InstallOutcome, InstallError> {
        let (_running, progress) = self.begin(Stop::Possible)?;
        let result = self
            .unless_cancelled(self.run(source, &progress, false, Wanted::Newest))
            .await;
        self.finish(result).await
    }

    /// Checks every installed file against its hash and installs again whatever is damaged. The files the pack ships next to its mods go back to the pack's version, except the ones that belong to the player.
    pub async fn repair(
        &self,
        source: &(impl PackSource + AppContent),
    ) -> Result<InstallOutcome, InstallError> {
        self.repair_when(source, || Ok(())).await
    }

    /// Repairs as `repair` does, once `allowed` lets it. `allowed` is asked after the repair counts in `Installers::repairing`, so a game that asks `Installers::game_allowed` before it starts cannot start next to this repair.
    pub async fn repair_when(
        &self,
        source: &(impl PackSource + AppContent),
        allowed: impl FnOnce() -> Result<(), InstallError>,
    ) -> Result<InstallOutcome, InstallError> {
        let (_running, progress) = self.begin(Stop::Possible)?;
        self.update(|state| state.repair = true);
        if let Err(refused) = allowed() {
            self.update(|state| state.repair = false);
            return Err(refused);
        }
        let result = self
            .unless_cancelled(self.run(source, &progress, true, Wanted::Followed))
            .await;
        self.finish(result).await
    }

    /// Deletes the game folder of the modpack with everything in it: the pack's files and the player's own worlds, settings and screenshots. What the game runs on stays in the shared folder. Cannot be cancelled.
    pub async fn remove(&self) -> Result<(), InstallError> {
        let _running = self.begin(Stop::TooLate)?;
        self.update(|state| state.step = Some(Step::Remove));
        let result = pack::remove(self.instance.folder()).await;
        self.update(|state| state.step = None);
        match &result {
            Ok(()) => log::info!("removed the game folder of the modpack"),
            Err(error) => log::error!("removal failed: {}", with_causes(error)),
        }
        result
    }

    /// Every mod, resource pack and shader the instance holds, where each came from and what is known about it: the app's word on its project from the cache, else what the file says about itself. The app is asked, once and for `DETAILS_TIMEOUT` at most, about the pack files the cache has never heard of; a file the app knows no project for is remembered as such and not asked about again for a day. Which project a pack file belongs to never changes, so a file the cache places is not asked about again; the project itself ages: a file whose project the app last described over a day ago is shown from the cache and, when the app may be asked, reported as stale. With `refresh`, or in the same batch as files the cache has never heard of, the app is asked about those files too, once a day per instance and run of the launcher, whether it answers or not. When the app does not answer, the files are shown by what they say themselves and it is left alone for a minute. At the same time every file put there by hand is matched to its project by its hash, on `modrinth` first and on `curseforge` for the rest, as `content::identify_entries` says, and a matched file is recorded as if it had been added through the launcher. The files of a pack that lists them by path and hash alone are matched on `modrinth` by the hash the record has, and shown with the project found.
    pub async fn contents(
        &self,
        source: &impl PackSource,
        modrinth: &impl ContentSource,
        curseforge: &impl ContentSource,
        refresh: bool,
    ) -> Result<Contents, InstallError> {
        let record = self.record().await?;
        let instance = self.instance.folder();
        let added = content::added(instance).await?;
        let mut entries = content::list(instance, record.as_ref(), &added)
            .await
            .map_err(InstallError::Disk)?;

        let pack_ids: Vec<u64> = entries
            .iter()
            .filter_map(ContentEntry::pack_file_id)
            .collect();
        let files = match self.cache.lookup_files(pack_ids.clone()).await {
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
        let cache_answered = match self.cache.lookup(pack_keys).await {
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

        let ask_app = self.may_ask_about_projects();
        let refreshing = (refresh || !wanted.is_empty())
            && !aged.is_empty()
            && ask_app
            && self.begin_contents_refresh();
        if refreshing {
            log::info!(
                "asking the app anew about {} pack files whose projects aged",
                aged.len()
            );
            wanted.extend(aged.iter().copied());
        }
        let stale = !aged.is_empty() && !refreshing && ask_app && self.may_refresh_contents();
        let identifying = content::identify_entries(
            instance,
            &entries,
            record.as_ref(),
            &self.cache,
            modrinth,
            curseforge,
            self.may_ask_modrinth(),
            self.may_ask_fingerprints(),
        );
        let asking = async {
            if wanted.is_empty() || !ask_app {
                return None;
            }
            let answer = match &self.instance.origin {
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
            self.modrinth_failed();
        }
        if identification.app_failed {
            self.fingerprints_failed();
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
        match self.cache.lookup(keys).await {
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
                self.cache.remember_files(&answer).await;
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
                self.projects_failed();
            }
            Some(Err(_)) => {
                log::warn!(
                    "the app did not say what the installed files are within {} s",
                    DETAILS_TIMEOUT.as_secs()
                );
                self.projects_failed();
            }
        }
        let inspected = content::inspect_entries(instance, entries, &self.cache).await;
        Ok(Contents {
            items: content::describe(inspected, projects, by_file_id),
            stale,
        })
    }

    /// Records every file put there by hand that a site matched as if it had been added through the launcher, with the file's dependencies as the site named them, so it is updated, replaced and removed like one from now on. A match whose project another entry already holds (a file of the pack, a file added before, or an earlier match of this listing) is left alone: the rest of the crate keeps one entry per project, and the pack's copy would take the place of the player's on the next install. Skipped while the instance is busy: the next listing records it from the cache. A file that changed or went while the sites were asked is left for the next listing too. The entries of recorded files are told as added.
    async fn record_matched(
        &self,
        entries: &mut [ContentEntry],
        matched: Vec<content::Matched>,
        pack_projects: &HashSet<(ProjectSource, String)>,
    ) {
        if matched.is_empty() {
            return;
        }
        let Ok(_running) = self.claim() else {
            log::debug!("the instance is busy, the matched files are recorded next time");
            return;
        };
        let instance = self.instance.folder();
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
            let unchanged = content::stat(instance, entry)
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

    /// How to start the instance: the installed release of its modpack, or the game an instance without a pack was made for. Call `install` first, which also checks that no file went missing.
    pub async fn profile(&self) -> Result<LaunchProfile, InstallError> {
        let game = self.game().await?.ok_or(InstallError::NotInstalled)?;
        self.profile_of(&game).await
    }

    #[cfg(test)]
    async fn install_game(
        &self,
        minecraft_version: &str,
        loader: Option<&Loader>,
        expected_java: Option<u32>,
    ) -> Result<(), InstallError> {
        let (_running, progress) = self.begin(Stop::Possible)?;
        let game = GameVersion {
            minecraft: minecraft_version.to_owned(),
            loader: loader.cloned(),
        };
        let result = self
            .unless_cancelled(self.run_game(&game, &progress, false, expected_java))
            .await;
        self.finish(result).await.map(|_| ())
    }

    pub(crate) async fn record(&self) -> Result<Option<PackRecord>, InstallError> {
        self.instance.usable()?;
        pack::record(self.instance.folder()).await
    }

    /// What the instance runs: the Minecraft version and loader of the installed release, or what an instance without a pack was made for. `None` while no release is installed.
    pub(crate) async fn game(&self) -> Result<Option<GameVersion>, InstallError> {
        let record = self.record().await?;
        self.game_of(record.as_ref())
    }

    /// `game` for an instance whose record is read already.
    pub(crate) fn game_of(
        &self,
        record: Option<&PackRecord>,
    ) -> Result<Option<GameVersion>, InstallError> {
        match &self.instance.origin {
            Origin::Createrington { .. } | Origin::Modrinth { .. } | Origin::Curseforge { .. } => {
                record.map(PackRecord::game).transpose()
            }
            Origin::Custom {
                minecraft_version,
                loader,
            } => Ok(Some(GameVersion::parse(
                minecraft_version,
                loader.as_deref(),
            )?)),
        }
    }

    /// Claims the instance for a quick change that shows no progress. Refused while a run is on.
    pub(crate) fn claim(&self) -> Result<Claimed<'_>, InstallError> {
        self.instance.usable()?;
        self.claim_folder()
    }

    fn claim_folder(&self) -> Result<Claimed<'_>, InstallError> {
        let claimed = self.running.claim().ok_or(InstallError::InProgress)?;
        match self.moved.load(Ordering::Acquire) {
            true => Err(InstallError::InProgress),
            false => Ok(claimed),
        }
    }

    pub(crate) fn update_step(&self, step: Option<Step>) {
        self.update(|state| state.step = step);
    }

    pub(crate) fn begin(&self, stop: Stop) -> Result<(Claimed<'_>, Progress), InstallError> {
        let running = self.claim_folder()?;
        self.stop.send_replace(stop);
        let progress = Progress::new();
        self.update(|state| {
            *state = State {
                progress: progress.clone(),
                ..State::default()
            }
        });
        Ok((running, progress))
    }

    /// Says what this run downloads. From here on the run is listed as in progress, and when it ends its downloads enter the history. A run that finds everything in place says nothing and leaves no trace.
    pub(crate) async fn declare(&self, items: Vec<DownloadItem>) {
        self.declare_shown(items, true).await;
    }

    /// `declare`, with `recorded` saying whether the run enters the history when it ends or is only listed while it is on.
    async fn declare_shown(&self, items: Vec<DownloadItem>, recorded: bool) {
        if items.is_empty() {
            return;
        }
        let declared = Declared {
            run: uuid::Uuid::new_v4().to_string(),
            settled: vec![None; items.len()],
            items,
            recorded,
        };
        self.update(|state| state.declared = Some(declared.clone()));
        if recorded {
            self.history.started(&declared.run, &declared.items).await;
        }
    }

    /// Says what became of the declared file with this name, so the history does not give it the ending of the whole run: a file that is in place stays completed when a later one fails, and one the run left out leaves no entry.
    pub(crate) fn settle(&self, file: &str, settled: Settled) {
        self.update(|state| {
            let Some(declared) = state.declared.as_mut() else {
                return;
            };
            if let Some(at) = declared.items.iter().position(|item| item.file == file) {
                declared.settled[at] = Some(settled);
            }
        });
    }

    pub(crate) async fn finish<T>(
        &self,
        result: Result<T, InstallError>,
    ) -> Result<T, InstallError> {
        let declared = {
            let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.declared.clone()
        };
        if let Some(declared) = declared.filter(|declared| declared.recorded) {
            let of_run = Ending::of(&result);
            let ended = declared
                .items
                .into_iter()
                .zip(declared.settled)
                .map(|(item, settled)| {
                    let ending = match settled {
                        Some(Settled::Placed) => Some(Ending::Completed),
                        Some(Settled::LeftOut) => None,
                        None => Some(of_run),
                    };
                    (item, ending)
                });
            self.history.ended(&declared.run, ended.collect()).await;
        }
        self.update(|state| {
            state.step = None;
            state.waiting = None;
            state.repair = false;
            state.declared = None;
        });
        match &result {
            Ok(_) => {}
            Err(InstallError::Cancelled) => log::info!("install cancelled"),
            Err(error) => log::error!("install failed: {}", with_causes(error)),
        }
        result
    }

    pub(crate) async fn unless_cancelled<T>(
        &self,
        run: impl Future<Output = Result<T, InstallError>>,
    ) -> Result<T, InstallError> {
        let mut stop = self.stop.subscribe();
        tokio::select! {
            biased;
            _ = stop.wait_for(|stop| *stop == Stop::Asked) => Err(InstallError::Cancelled),
            result = run => result,
        }
    }

    pub(crate) fn pass_the_last_stop(&self) -> Result<(), InstallError> {
        let passed = self.stop.send_if_modified(|stop| {
            let possible = *stop == Stop::Possible;
            if possible {
                *stop = Stop::TooLate;
            }
            possible
        });
        if passed {
            Ok(())
        } else {
            Err(InstallError::Cancelled)
        }
    }

    async fn profile_of(&self, game: &GameVersion) -> Result<LaunchProfile, InstallError> {
        let shared = self.layout.shared();
        let version = minecraft::installed(&shared, &game.minecraft)
            .await?
            .ok_or(InstallError::NotInstalled)?;
        let java = java::installed(&shared, &version.java_version.component)
            .await?
            .ok_or(InstallError::NotInstalled)?;
        let loader = match &game.loader {
            Some(loader) => Some(
                loader::installed(&shared, loader, &game.minecraft)
                    .await?
                    .ok_or(InstallError::NotInstalled)?,
            ),
            None => None,
        };
        profile::build(&shared, &game.minecraft, &version, &java, loader.as_ref())
    }

    async fn free_space(&self) -> Option<u64> {
        let folder = self.layout.shared();
        let ask = self.ask_free_space;
        let asked = tokio::task::spawn_blocking(move || ask(&folder)).await;
        match asked.map_err(io::Error::other).and_then(|free| free) {
            Ok(free) => Some(free),
            Err(error) => {
                log::warn!("the free disk space is not known: {error}");
                None
            }
        }
    }

    async fn fits(&self, space: u64) -> Result<(), InstallError> {
        if space == 0 {
            return Ok(());
        }
        let needed = space + SPARE_BYTES;
        match self.free_space().await {
            Some(free) if free < needed => {
                log::warn!("the install needs {needed} bytes and the drive has {free} free");
                Err(InstallError::DiskFull { needed, free })
            }
            _ => Ok(()),
        }
    }

    async fn told_when_full<T>(
        &self,
        result: Result<T, InstallError>,
        progress: &Progress,
    ) -> Result<T, InstallError> {
        let error = match result {
            Err(InstallError::Disk(error)) if disk::is_full(&error) => error,
            result => return result,
        };
        let snapshot = progress.snapshot();
        let left = snapshot.total.saturating_sub(snapshot.done);
        if left == 0 {
            return Err(InstallError::Disk(error));
        }
        let needed = left + SPARE_BYTES;
        match self.free_space().await {
            Some(free) if free < needed => {
                log::warn!("the drive ran full during the install: {error}");
                Err(InstallError::DiskFull { needed, free })
            }
            _ => Err(InstallError::Disk(error)),
        }
    }

    async fn run(
        &self,
        source: &(impl PackSource + AppContent),
        progress: &Progress,
        repair: bool,
        wanted: Wanted<'_>,
    ) -> Result<InstallOutcome, InstallError> {
        let slug = match &self.instance.origin {
            Origin::Createrington { slug } => slug,
            Origin::Custom {
                minecraft_version,
                loader,
            } => {
                self.instance.usable()?;
                let game = GameVersion::parse(minecraft_version, loader.as_deref())?;
                return self.run_game(&game, progress, repair, None).await;
            }
            Origin::Modrinth { .. } | Origin::Curseforge { .. } => {
                return self.run_pack_file(source, progress, repair, wanted).await
            }
        };
        let shared = self.layout.shared();
        let instance = self.instance.folder();
        let installed = self.record().await?;
        let follows = matches!(wanted, Wanted::Followed);
        let latest = match self.latest_pack(source, slug).await {
            Ok(pack) => pack,
            Err(error) if is_definite(&error) => return Err(error.into()),
            Err(error) => {
                log::warn!(
                    "the app did not say which release is the newest: {}",
                    with_causes(&error)
                );
                if repair {
                    return Err(match InstallError::from(error) {
                        InstallError::AppUnavailable => InstallError::RepairUnavailable,
                        other => other,
                    });
                }
                if let Some(record) = installed.filter(|_| follows) {
                    if is_complete(&shared, instance, &record).await? {
                        log::warn!(
                            "release {} is installed and is started without asking the app",
                            record.version
                        );
                        pack::restore_manifest(instance, &record).await;
                        return Ok(InstallOutcome::default());
                    }
                }
                return Err(error.into());
            }
        };
        self.describe(&latest).await;
        self.keep_folder().await;
        let kept = match wanted {
            Wanted::Newest => None,
            Wanted::Release(version) => Some(version).filter(|version| *version != latest.version),
            Wanted::Followed => installed
                .as_ref()
                .filter(|record| record.stays_behind(&latest))
                .map(|record| record.version.as_str()),
        };
        let kept = kept.map(str::to_owned);
        if let Some(record) = installed.as_ref().filter(|_| !repair) {
            let there = match &kept {
                Some(version) => record.kept && record.version == *version,
                None => record.is_release(&latest),
            };
            if there
                && !pack::under_way(instance).await
                && is_complete(&shared, instance, record).await?
            {
                let mut record = record.clone();
                if record.kept && kept.is_none() {
                    log::info!(
                        "release {} is the newest again and no longer kept",
                        record.version
                    );
                    pack::unkeep(instance, &record)
                        .await
                        .map_err(InstallError::Disk)?;
                    record.kept = false;
                }
                pack::restore_manifest(instance, &record).await;
                if record.lacks_details() && !self.asked_about(&record.version) {
                    let completed = tokio::time::timeout(
                        DETAILS_TIMEOUT,
                        pack::complete_details(instance, &record, source, &self.cache),
                    )
                    .await;
                    match completed {
                        Ok(Ok(())) => self.remember_asked(&record.version),
                        Ok(Err(error)) => log::warn!(
                            "the project and the source of the installed files stay unknown: {}",
                            with_causes(&error)
                        ),
                        Err(_) => log::warn!(
                            "the app did not place the installed files within {} s, their project and source stay unknown until the next start",
                            DETAILS_TIMEOUT.as_secs()
                        ),
                    }
                }
                return Ok(InstallOutcome::default());
            }
            if !there {
                log::info!(
                    "release {} is installed and release {} is wanted",
                    record.version,
                    kept.as_deref().unwrap_or(&latest.version)
                );
            }
        }
        let pack = match &kept {
            None => latest,
            Some(version) => match source.pack_release(slug, version).await? {
                Some(pack) => pack,
                None => {
                    log::warn!("release {version} is no longer in the list of the app");
                    if let Some(record) = installed.filter(|_| follows && !repair) {
                        if is_complete(&shared, instance, &record).await? {
                            pack::restore_manifest(instance, &record).await;
                            return Ok(InstallOutcome::default());
                        }
                    }
                    return Err(InstallError::ReleaseUnavailable(version.clone()));
                }
            },
        };
        let game = GameVersion::parse(&pack.minecraft_version, Some(&pack.mod_loader.id))?;

        let action = match &installed {
            _ if repair => DownloadAction::Repair,
            None => DownloadAction::Install,
            Some(record) if record.version != pack.version => DownloadAction::Update,
            Some(_) => DownloadAction::Repair,
        };
        let (name, icon_url) = self.instance.shown_now().await;
        self.declare(vec![DownloadItem {
            kind: DownloadKind::Modpack,
            action,
            name,
            file: pack.zip.file_name.clone(),
            icon_url,
        }])
        .await;

        let lock = self.lock(&shared).await?;
        if repair {
            self.update(|state| state.step = Some(Step::Verify));
            self.check(&shared, &game, progress).await?;
        }
        let plans = self
            .plan(&shared, &game, Some(pack.java_major_version))
            .await?;
        if !repair {
            self.update(|state| state.step = Some(Step::Pack));
        }
        let checked = repair.then_some(progress);
        let kept = kept.is_some();
        let pack = pack::plan(
            instance,
            &self.downloader,
            source,
            &pack,
            kept,
            checked,
            &self.cache,
        )
        .await?;
        self.fits(plans.space() + pack.size()).await?;
        progress.expect(plans.size() + pack.size());
        let installed = async {
            self.execute(plans, &shared, progress).await?;
            drop(lock);
            self.update(|state| state.step = Some(Step::Pack));
            pack.install(&self.downloader, progress, || self.pass_the_last_stop())
                .await
        };
        self.told_when_full(installed.await, progress).await
    }

    /// Installs the release in the pack file the instance keeps and whatever it runs on. For a pack its site knows, the file is first brought to the version `wanted` names, as `follow_pack_version` does it; for any other, the file's release is the newest there is. A release that is installed completely is left as it is, also when the pack file is gone, unless the file holds another one, which takes its place, or `repair` checks every file. The files of a CurseForge pack are asked of CurseForge, with the player's key or through `app`.
    async fn run_pack_file(
        &self,
        app: &impl AppContent,
        progress: &Progress,
        repair: bool,
        wanted: Wanted<'_>,
    ) -> Result<InstallOutcome, InstallError> {
        self.instance.usable()?;
        let shared = self.layout.shared();
        let instance = self.instance.folder();
        let installed = self.record().await?;
        let finished = self.finish_pack_swap().await?;
        let read_kept = || KeptPack::read_kept(&self.instance.origin, instance);
        let mut kept = match read_kept().await {
            Ok(Some(kept)) => kept,
            Ok(None) => return Err(InstallError::Pack),
            Err(InstallError::PackFileGone) => {
                if let Some(record) = installed.as_ref().filter(|_| !repair) {
                    if !pack::under_way(instance).await
                        && is_complete(&shared, instance, record).await?
                    {
                        log::warn!(
                            "the pack file is gone and release {} is installed, it is started as it is",
                            record.version
                        );
                        return Ok(InstallOutcome::default());
                    }
                }
                return Err(InstallError::PackFileGone);
            }
            Err(error) => return Err(error),
        };
        let (keeps, downloaded) = match repair {
            true => (installed.as_ref().is_some_and(|record| record.kept), false),
            false => {
                let game = match &installed {
                    Some(record) => record.game()?,
                    None => kept.game().clone(),
                };
                let (keeps, downloaded) = self
                    .follow_pack_version(app, installed.as_ref(), &game, progress, wanted)
                    .await?;
                if downloaded {
                    kept = read_kept().await?.ok_or(InstallError::Pack)?;
                }
                (keeps, downloaded)
            }
        };
        let swapped = downloaded || finished;
        if let Some(record) = installed.as_ref().filter(|_| !repair) {
            if record.version == kept.version() && !swapped && record.kept == keeps {
                if !pack::under_way(instance).await
                    && is_complete(&shared, instance, record).await?
                {
                    return Ok(InstallOutcome::default());
                }
            } else if record.version != kept.version() {
                log::info!(
                    "release {} is installed and the pack file holds release {}",
                    record.version,
                    kept.version()
                );
            }
        }
        let game = kept.game().clone();
        if !downloaded {
            let action = match &installed {
                _ if repair => DownloadAction::Repair,
                None => DownloadAction::Install,
                Some(record) if record.version != kept.version() => DownloadAction::Update,
                Some(_) => DownloadAction::Repair,
            };
            let (name, icon_url) = self.instance.shown_now().await;
            self.declare(vec![DownloadItem {
                kind: DownloadKind::Modpack,
                action,
                name,
                file: kept.download_name(),
                icon_url,
            }])
            .await;
        }

        let lock = self.lock(&shared).await?;
        if repair {
            self.update(|state| state.step = Some(Step::Verify));
            self.check(&shared, &game, progress).await?;
        }
        let plans = self.plan(&shared, &game, None).await?;
        if !repair {
            self.update(|state| state.step = Some(Step::Pack));
        }
        let pack = match kept {
            KeptPack::Modrinth(index) => {
                let mut listing =
                    mrpack::listing(&instance.join(mrpack::PACK_FILE), index, &self.downloader)
                        .await?;
                listing.record.kept = keeps;
                pack::plan_listed(instance, listing, repair.then_some(progress)).await?
            }
            KeptPack::Curseforge(manifest) => {
                let curseforge = self.curseforge(app);
                let resolved = cfpack::resolve(
                    &manifest.file_ids(),
                    &curseforge,
                    Some(&self.sites.modrinth),
                )
                .await?;
                let mut release = PackRecord::of_pack_file(manifest.version(), &game);
                release.kept = keeps;
                pack::plan_zip(
                    instance,
                    &instance.join(cfpack::PACK_ZIP),
                    manifest.shipped,
                    manifest.manifest,
                    release,
                    resolved,
                    repair.then_some(progress),
                    &self.cache,
                )
                .await?
            }
        };
        self.fits(plans.space() + pack.size()).await?;
        progress.expect(plans.size() + pack.size());
        let installed = async {
            self.execute(plans, &shared, progress).await?;
            drop(lock);
            self.update(|state| state.step = Some(Step::Pack));
            pack.install(&self.downloader, progress, || self.pass_the_last_stop())
                .await
        };
        self.told_when_full(installed.await, progress).await
    }

    /// Brings the pack file of an instance whose pack its site knows to the version `wanted` names: the newest version that runs on `game`; or the version picked, whatever game it runs on, which is kept from then on. An installed release that is followed stays as it is, whatever its site has since: only the Versions tab moves such an instance. Answers whether the release is kept from now on, and whether the file was replaced. Nothing is done while no release is installed yet: the file holds the version the instance was made with.
    async fn follow_pack_version(
        &self,
        app: &impl AppContent,
        installed: Option<&PackRecord>,
        game: &GameVersion,
        progress: &Progress,
        wanted: Wanted<'_>,
    ) -> Result<(bool, bool), InstallError> {
        let was_kept = installed.is_some_and(|record| record.kept);
        let Some(held) = self.held_version().await? else {
            return Ok((was_kept, false));
        };
        let (keeps, file) = match wanted {
            Wanted::Followed => return Ok((was_kept, false)),
            Wanted::Newest => (false, self.newest_pack_version(app, game).await?),
            Wanted::Release(version_id) => {
                let file = self.pack_version(app, version_id).await?;
                if installed.is_some() && !fits_target(&file, &manage::target_of(game)) {
                    return Err(InstallError::PackForAnotherGame);
                }
                (true, Some(file))
            }
        };
        let Some(file) = file.filter(|file| file.id != held) else {
            return Ok((keeps, false));
        };
        log::info!(
            "the instance holds version {held} of its modpack and version {} is wanted",
            file.id
        );
        let (name, icon_url) = self.instance.shown_now().await;
        self.declare(vec![DownloadItem {
            kind: DownloadKind::Modpack,
            action: match installed {
                Some(_) => DownloadAction::Update,
                None => DownloadAction::Install,
            },
            name,
            file: file.file_name.clone(),
            icon_url,
        }])
        .await;
        self.swap_pack_file(&file, progress).await?;
        Ok((keeps, true))
    }

    /// Installs what `game` runs on, Java, Minecraft and the loader, and nothing into the instance. A game that is in place is left as it is, unless `repair` checks every installed file against its hash first. `expected_java` is the Java the pack recommends, a cross-check only.
    async fn run_game(
        &self,
        game: &GameVersion,
        progress: &Progress,
        repair: bool,
        expected_java: Option<u32>,
    ) -> Result<InstallOutcome, InstallError> {
        let shared = self.layout.shared();
        if !repair && is_ready(&shared, game).await? {
            return Ok(InstallOutcome::default());
        }
        let lock = self.lock(&shared).await?;
        if repair {
            self.update(|state| state.step = Some(Step::Verify));
            self.check(&shared, game, progress).await?;
        }
        let plans = self.plan(&shared, game, expected_java).await?;
        self.fits(plans.space()).await?;
        progress.expect(plans.size());
        let installed = self.execute(plans, &shared, progress).await;
        drop(lock);
        self.told_when_full(installed, progress).await?;
        Ok(InstallOutcome::default())
    }

    async fn check(
        &self,
        shared: &Path,
        game: &GameVersion,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        let mut parts = Vec::new();
        if let Some(version) = minecraft::installed(shared, &game.minecraft).await? {
            parts.extend(java::recorded(shared, &version.java_version.component).await?);
            parts.extend(minecraft::recorded(shared, &game.minecraft).await?);
        }
        if let Some(loader) = &game.loader {
            parts.extend(loader::recorded(shared, loader, &game.minecraft).await?);
        }
        progress.expect(parts.iter().map(Recorded::size).sum());
        for part in parts {
            part.check(progress).await?;
        }
        Ok(())
    }

    async fn lock(&self, shared: &Path) -> Result<Held, InstallError> {
        let lock = SharedLock::claim(shared, || {
            let waiting = match self.holding.load(Ordering::Acquire) {
                0 => Waiting::Launcher,
                _ => Waiting::Modpack,
            };
            self.update(|state| state.waiting = Some(waiting));
        })
        .await
        .map_err(InstallError::Disk)?;
        self.holding.fetch_add(1, Ordering::AcqRel);
        self.update(|state| state.waiting = None);
        Ok(Held {
            _lock: lock,
            holding: Arc::clone(&self.holding),
        })
    }

    async fn execute(
        &self,
        plans: Plans,
        shared: &Path,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        if let Some(java) = plans.java {
            self.update(|state| state.step = Some(Step::Java));
            java.install(&self.downloader, progress).await?;
        }
        if let Some(client) = plans.client {
            self.update(|state| state.step = Some(Step::Minecraft));
            client.install(&self.downloader, progress).await?;
        }
        if let Some(loader) = plans.loader {
            self.update(|state| state.step = Some(Step::Loader));
            let java = java::installed(shared, &plans.java_component)
                .await?
                .ok_or(InstallError::NotInstalled)?;
            loader
                .install(&self.downloader, &java.executable(), progress)
                .await?;
        }
        Ok(())
    }

    async fn plan(
        &self,
        shared: &Path,
        game: &GameVersion,
        expected_java: Option<u32>,
    ) -> Result<Plans, InstallError> {
        let minecraft_version = game.minecraft.as_str();
        let (version, metadata) = match minecraft::installed(shared, minecraft_version).await? {
            Some(version) => (version, None),
            None => {
                let (version, metadata) = self
                    .mojang
                    .version(&self.downloader, minecraft_version)
                    .await?;
                (version, Some(metadata))
            }
        };
        let needed = &version.java_version;
        if let Some(expected) = expected_java.filter(|expected| *expected != needed.major_version) {
            log::warn!(
                "the app recommends Java {expected} for the pack, Minecraft {minecraft_version} asks for Java {}",
                needed.major_version
            );
        }

        let java = java::plan(shared, &self.downloader, &self.mojang, &needed.component).await?;
        let client = match metadata {
            Some(metadata) => Some(
                minecraft::plan(
                    shared,
                    &self.downloader,
                    &self.mojang,
                    minecraft_version,
                    &version,
                    metadata,
                )
                .await?,
            ),
            None => None,
        };
        let loader = match &game.loader {
            Some(loader)
                if loader::installed(shared, loader, minecraft_version)
                    .await?
                    .is_none() =>
            {
                let plan = loader::plan(
                    shared,
                    &self.downloader,
                    &self.loaders,
                    loader,
                    minecraft_version,
                    &version,
                )
                .await?;
                Some(plan)
            }
            _ => None,
        };
        Ok(Plans {
            java,
            java_component: needed.component.clone(),
            client,
            loader,
        })
    }

    fn update(&self, change: impl FnOnce(&mut State)) {
        change(&mut self.state.lock().unwrap_or_else(PoisonError::into_inner));
    }
}

fn is_definite(error: &ApiError) -> bool {
    matches!(error, ApiError::SignedOut { .. })
        || matches!(
            error.code(),
            Some(
                ErrorCode::PackNotFound
                    | ErrorCode::PackUnavailable
                    | ErrorCode::AuthRequired
                    | ErrorCode::TokenExpired
                    | ErrorCode::InvalidToken
                    | ErrorCode::InvalidRefreshToken
                    | ErrorCode::NotAMember
                    | ErrorCode::Banned
                    | ErrorCode::UpdateRequired
            )
        )
}

async fn is_complete(
    shared: &Path,
    instance: &Path,
    record: &PackRecord,
) -> Result<bool, InstallError> {
    let game = record.game()?;
    Ok(record.intact(instance).await && is_ready(shared, &game).await?)
}

async fn is_ready(shared: &Path, game: &GameVersion) -> Result<bool, InstallError> {
    let Some(version) = minecraft::installed(shared, &game.minecraft).await? else {
        return Ok(false);
    };
    if java::installed(shared, &version.java_version.component)
        .await?
        .is_none()
    {
        return Ok(false);
    }
    match &game.loader {
        Some(loader) => Ok(loader::installed(shared, loader, &game.minecraft)
            .await?
            .is_some()),
        None => Ok(true),
    }
}

#[cfg(test)]
pub(crate) mod tests;
