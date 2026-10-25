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
pub(crate) mod tests {
    use std::{sync::Arc, time::Duration};

    use launcher_api::{ContentKind, PackFile, PackFileSource, PackFolder, Project, ProjectSource};
    use launcher_core::config::Channel;
    use serde_json::json;

    use super::*;
    use crate::{
        error::manual_names,
        forge::tests::{forge_parts, publish, publish_forge_installer, FORGE_VERSION, VERSION},
        history::DownloadStatus,
        instance::{
            tests::{another_instance, first_instance},
            Instances,
        },
        java::tests::{publish_runtime, COMPONENT},
        manage::tests::FakeContent,
        marker,
        minecraft::tests::{publish_versions, version, ASSETS},
        pack::tests::{
            listed_with, publish_pack, released_as, set_aside, FakeSource, Listed, MODS,
            MODS_BYTES, OVERRIDES, OVERRIDES_BYTES,
        },
        testing::{archive_of, scratch_dir, Site},
    };

    const JAVA_BYTES: u64 = 5;
    const CLIENT_BYTES: u64 = 58;

    /// Sites nobody answers at: a Modrinth on a closed port, and no CurseForge key.
    pub(crate) fn test_sites() -> PackSites {
        PackSites {
            modrinth: Arc::new(Modrinth::at("http://127.0.0.1:9/").unwrap()),
            curseforge_key: None,
        }
    }

    async fn installers(test: &str) -> (Installers, Site, PathBuf, u64) {
        let root = scratch_dir(test);
        let site = Site::open().await;
        let mojang = publish_runtime(&site, &[("bin/javaw.exe", b"javaw")]);
        publish_versions(&site, &[version(&site, "1.21.1", ASSETS)]);
        let maven = publish(&site, VERSION, "1.21.1", json!([]));
        let loaders = LoaderSources {
            forge_maven_url: maven.url.clone(),
            neoforge_maven_url: maven.url,
            fabric_meta_url: site.url("/meta"),
            quilt_meta_url: site.url("/quilt-meta"),
        };
        let sites = PackSites {
            modrinth: Arc::new(Modrinth::at(&site.url("")).unwrap()),
            curseforge_key: None,
        };
        let mut installers = Installers::with(
            Layout::new(&root),
            Instances::new(&root, Channel::Dev),
            Downloader::for_tests(),
            mojang,
            loaders,
            ProjectCache::in_memory().unwrap(),
            DownloadHistory::in_memory().unwrap(),
            sites,
        );
        installers.latest = Arc::new(LatestPacks::new(Duration::ZERO));
        (installers, site, root, maven.size)
    }

    /// `installers`, remembering the newest release of a pack for `fresh_for` as the launcher does.
    async fn installers_remembering(
        test: &str,
        fresh_for: Duration,
    ) -> (Installers, Site, PathBuf, u64) {
        let (mut installers, site, root, loader_bytes) = installers(test).await;
        installers.latest = Arc::new(LatestPacks::new(fresh_for));
        (installers, site, root, loader_bytes)
    }

    /// The slugs the fake app was asked about a release of, in order.
    fn asked_latest(source: &FakeSource) -> Vec<String> {
        source.slugs.lock().unwrap().clone()
    }

    pub(crate) async fn installer(test: &str) -> (Installer, Site, PathBuf, u64) {
        let (installers, site, root, loader_bytes) = installers(test).await;
        let instance = first_instance(&root).await;
        (installers.new_for(&instance), site, root, loader_bytes)
    }

    /// The installer of an instance without a pack, made for Minecraft `minecraft` with `loader` as a pack manifest names it.
    pub(crate) async fn custom_installer(
        test: &str,
        minecraft: &str,
        loader: Option<&str>,
    ) -> (Installer, Site, PathBuf, u64) {
        let (installers, site, root, loader_bytes) = installers(test).await;
        let instance = Instances::new(&root, Channel::Dev)
            .create_custom("Custom", minecraft, loader)
            .await
            .unwrap();
        (installers.new_for(&instance), site, root, loader_bytes)
    }

    fn custom_state(action: PackAction, loader: Option<&str>) -> PackState {
        PackState {
            action,
            installed: None,
            latest: None,
            kept: false,
            behind: false,
            game: Some(ReleaseGame::of("1.21.1", loader)),
        }
    }

    async fn until(condition: impl Fn() -> bool) {
        let waiting = async {
            while !condition() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(10), waiting)
            .await
            .expect("the condition must come true");
    }

    fn game(minecraft: &str, loader: Option<&Loader>) -> GameVersion {
        GameVersion {
            minecraft: minecraft.to_owned(),
            loader: loader.cloned(),
        }
    }

    fn idle(done: u64, total: u64) -> InstallStatus {
        InstallStatus {
            running: false,
            step: None,
            waiting: None,
            cancellable: false,
            progress: ProgressSnapshot { done, total },
        }
    }

    #[tokio::test]
    async fn install_brings_java_and_the_client_and_then_asks_the_servers_nothing() {
        let (installer, site, root, _) = installer("installer-all").await;
        assert_eq!(installer.status(), idle(0, 0));

        installer
            .install_game("1.21.1", None, Some(21))
            .await
            .unwrap();

        let shared = root.join("shared");
        let javaw = shared.join("java").join(COMPONENT).join("bin/javaw.exe");
        assert_eq!(std::fs::read(javaw).unwrap(), b"javaw");
        assert!(shared.join("minecraft/1.21.1/client.jar").is_file());
        let all = JAVA_BYTES + CLIENT_BYTES;
        assert_eq!(installer.status(), idle(all, all));

        let requests = site.requests().len();
        installer.install_game("1.21.1", None, None).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert_eq!(installer.status(), idle(0, 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn only_the_missing_part_is_installed() {
        let (installer, site, root, _) = installer("installer-part").await;
        installer.install_game("1.21.1", None, None).await.unwrap();
        let shared = root.join("shared");
        std::fs::remove_file(shared.join("java").join(format!("{COMPONENT}.json"))).unwrap();
        let requests = site.requests().len();

        installer.install_game("1.21.1", None, None).await.unwrap();

        assert_eq!(installer.status(), idle(JAVA_BYTES, JAVA_BYTES));
        let asked: Vec<_> = site.requests().split_off(requests);
        assert_eq!(asked, ["/all.json", "/runtime/manifest.json"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn installed_game_has_a_launch_profile() {
        let (installer, _site, root, _) = installer("installer-profile").await;
        assert!(matches!(
            installer.profile_of(&game("1.21.1", None)).await,
            Err(InstallError::NotInstalled)
        ));

        installer.install_game("1.21.1", None, None).await.unwrap();
        let profile = installer.profile_of(&game("1.21.1", None)).await.unwrap();

        let shared = root.join("shared");
        assert!(profile
            .java
            .starts_with(shared.join("java").join(COMPONENT)));
        assert_eq!(profile.main_class, "net.minecraft.client.main.Main");
        assert_eq!(profile.jvm_arguments, ["-cp", "${classpath}"]);
        assert_eq!(profile.game_arguments, ["--version", "${version_name}"]);
        assert!(profile.values["classpath"].ends_with("client.jar"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn damaged_game_is_repaired_by_the_next_install() {
        let (installer, _site, root, _) = installer("installer-damaged").await;
        installer.install_game("1.21.1", None, None).await.unwrap();
        let client = root.join("shared/minecraft/1.21.1/client.jar");
        std::fs::remove_file(&client).unwrap();

        assert!(matches!(
            installer.profile_of(&game("1.21.1", None)).await,
            Err(InstallError::NotInstalled)
        ));
        installer.install_game("1.21.1", None, None).await.unwrap();

        assert!(client.is_file());
        assert!(installer.profile_of(&game("1.21.1", None)).await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn version_mojang_does_not_know_is_reported() {
        let (installer, _site, root, _) = installer("installer-unknown").await;

        let result = installer.install_game("1.99", None, None).await;

        assert!(matches!(result, Err(InstallError::UnknownVersion(id)) if id == "1.99"));
        assert_eq!(installer.status(), idle(0, 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn second_install_is_refused_while_one_runs() {
        let (installer, _site, root, _) = installer("installer-twice").await;
        let running = installer.running.claim().unwrap();

        let result = installer.install_game("1.21.1", None, None).await;

        assert!(matches!(result, Err(InstallError::InProgress)));
        assert!(installer.status().running);
        drop(running);
        assert!(!installer.status().running);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn install_waits_for_another_launcher_and_says_so() {
        let (installer, site, root, _) = installer("installer-wait").await;
        let installer = Arc::new(installer);
        let other = SharedLock::try_claim(&root.join("shared"))
            .unwrap()
            .unwrap();

        let install = tokio::spawn({
            let installer = installer.clone();
            async move { installer.install_game("1.21.1", None, None).await }
        });
        until(|| installer.status().waiting.is_some()).await;
        assert_eq!(
            installer.status(),
            InstallStatus {
                running: true,
                step: None,
                waiting: Some(Waiting::Launcher),
                cancellable: true,
                progress: ProgressSnapshot { done: 0, total: 0 },
            }
        );
        assert!(site.requests().is_empty());
        drop(other);

        install.await.unwrap().unwrap();
        let all = JAVA_BYTES + CLIENT_BYTES;
        assert_eq!(installer.status(), idle(all, all));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn install_that_waits_for_another_modpack_of_this_launcher_says_so() {
        let (installers, site, root, _) = installers("installer-wait-modpack").await;
        let first = installers.of(&first_instance(&root).await);
        let second = installers.of(&another_instance(&root, "Test server").await);
        site.hold("/all.json");

        let one = tokio::spawn({
            let first = first.clone();
            async move { first.install_game("1.21.1", None, None).await }
        });
        until(|| site.requests().iter().any(|path| path == "/all.json")).await;
        let two = tokio::spawn({
            let second = second.clone();
            async move { second.install_game("1.21.1", None, None).await }
        });
        until(|| second.status().waiting.is_some()).await;

        assert_eq!(second.status().waiting, Some(Waiting::Modpack));
        assert_eq!(first.status().waiting, None);
        site.release("/all.json");
        one.await.unwrap().unwrap();
        two.await.unwrap().unwrap();
        assert_eq!(second.status().waiting, None);
        assert_eq!(installers.holding.load(Ordering::Acquire), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_repair_of_any_instance_is_told_while_it_runs() {
        let (installers, _site, root, _) = installers("installer-repairing").await;
        let first = installers.of(&first_instance(&root).await);
        let second = installers.of(&another_instance(&root, "Test server").await);
        assert!(!installers.repairing());

        let running = second.begin(Stop::Possible).unwrap();
        assert!(!installers.repairing());
        second.update(|state| state.repair = true);
        assert!(installers.repairing());
        second.finish(Ok(())).await.unwrap();
        drop(running);

        assert!(!installers.repairing());
        assert!(!first.repairing());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn game_is_refused_while_its_instance_is_removed_and_while_any_instance_is_repaired() {
        let (installers, _site, root, _) = installers("installer-game-allowed").await;
        let ours = first_instance(&root).await;
        let other = another_instance(&root, "Test server").await;
        let (first, second) = (installers.of(&ours), installers.of(&other));
        assert!(installers.game_allowed(&ours).is_ok());

        let removing = first.begin(Stop::TooLate).unwrap();
        first.update_step(Some(Step::Remove));
        assert!(matches!(
            installers.game_allowed(&ours),
            Err(InstallError::InProgress)
        ));
        assert!(installers.game_allowed(&other).is_ok());
        drop(removing);
        assert!(installers.game_allowed(&ours).is_ok());

        let installing = second.begin(Stop::Possible).unwrap();
        assert!(installers.game_allowed(&ours).is_ok());
        second.update(|state| state.repair = true);
        assert!(matches!(
            installers.game_allowed(&ours),
            Err(InstallError::Repairing)
        ));
        second.finish(Ok(())).await.unwrap();
        drop(installing);

        assert!(installers.game_allowed(&ours).is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_repair_that_is_not_allowed_is_asked_about_while_it_counts_as_repairing() {
        let (installers, site, root, _) = installers("installer-repair-refused").await;
        let installer = installers.of(&first_instance(&root).await);
        let source = pack(&site);

        let result = installer
            .repair_when(&source, || {
                assert!(installers.repairing());
                Err(InstallError::GameRunning)
            })
            .await;

        assert!(matches!(result, Err(InstallError::GameRunning)));
        assert!(!installers.repairing());
        assert!(!installer.status().running);
        assert!(site.requests().is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn cancel_ends_an_install_that_waits_for_another_launcher() {
        let (installer, site, root, _) = installer("installer-cancel-wait").await;
        let other = SharedLock::try_claim(&root.join("shared"))
            .unwrap()
            .unwrap();
        assert!(!installer.cancel());

        let (result, cancelled) =
            tokio::join!(installer.install_game("1.21.1", None, None), async {
                until(|| installer.status().waiting.is_some()).await;
                assert!(installer.status().cancellable);
                installer.cancel()
            });

        assert!(cancelled);
        assert!(matches!(result, Err(InstallError::Cancelled)));
        assert_eq!(installer.status(), idle(0, 0));
        assert!(site.requests().is_empty());
        assert!(!installer.cancel());

        drop(other);
        installer.install_game("1.21.1", None, None).await.unwrap();
        let all = JAVA_BYTES + CLIENT_BYTES;
        assert_eq!(installer.status(), idle(all, all));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn cancel_is_refused_once_the_installed_release_is_being_replaced() {
        let (installer, _site, root, _) = installer("installer-cancel-late").await;
        {
            let _running = installer.begin(Stop::Possible).unwrap();
            assert!(installer.status().cancellable);
            installer.pass_the_last_stop().unwrap();

            assert!(!installer.status().cancellable);
            assert!(!installer.cancel());
            assert!(installer.status().running);
        }

        let _running = installer.begin(Stop::Possible).unwrap();
        assert!(installer.cancel());
        assert!(installer.cancel());
        assert!(!installer.status().cancellable);
        assert!(matches!(
            installer.pass_the_last_stop(),
            Err(InstallError::Cancelled)
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    fn neoforge() -> Loader {
        Loader::NeoForge(VERSION.into())
    }

    const PACK_BYTES: u64 = MODS_BYTES + OVERRIDES_BYTES;

    pub(crate) fn pack(site: &Site) -> FakeSource {
        let loader = format!("neoforge-{VERSION}");
        publish_pack(site, "1.21.1", &loader, &MODS, OVERRIDES)
    }

    /// The pack with these files instead, announced as the release `version`.
    pub(crate) fn pack_of(site: &Site, files: &[Listed], version: &str) -> FakeSource {
        let loader = format!("neoforge-{VERSION}");
        let source = publish_pack(site, "1.21.1", &loader, files, OVERRIDES);
        released_as(source, version, 9_010_443 + version.len() as u64)
    }

    fn asked(source: &FakeSource) -> usize {
        source.asked.load(std::sync::atomic::Ordering::SeqCst)
    }

    /// A content site that knows nothing, for listings that are not about matching files.
    fn no_site() -> FakeContent {
        FakeContent::new(ProjectSource::Modrinth)
    }

    fn unreachable(source: &FakeSource, unreachable: bool) {
        source
            .unreachable
            .store(unreachable, std::sync::atomic::Ordering::SeqCst);
    }

    fn instance_file(root: &Path) -> serde_json::Value {
        let file = root.join("instances/dev/instance.json");
        serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
    }

    #[tokio::test]
    async fn the_instance_is_named_after_the_project_the_app_answers() {
        let (installer, site, root, _) = installer("installer-project").await;
        let source = pack(&site);
        assert_eq!(instance_file(&root)["name"], "Createrington");
        assert_eq!(instance_file(&root).get("project"), None);

        installer.pack_state(&source).await.unwrap();

        let described = instance_file(&root);
        assert_eq!(described["name"], "Createrington Pack");
        assert_eq!(described["channel"], "dev");
        assert_eq!(
            described["project"]["iconUrl"],
            "https://media.example/pack.png"
        );
        let listed = crate::instance::Instances::new(&root, launcher_core::config::Channel::Dev)
            .list()
            .await
            .unwrap();
        assert_eq!(listed[0].name, "Createrington Pack");
        assert_eq!(
            listed[0].project.as_ref().unwrap().url,
            "https://www.curseforge.com/minecraft/modpacks/createrington-pack"
        );

        source.pack.lock().unwrap().project = None;
        installer.install(&source).await.unwrap();
        assert_eq!(instance_file(&root)["name"], "Createrington Pack");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn the_install_that_names_the_instance_is_listed_under_the_new_name_and_picture() {
        let (installer, site, root, _) = installer("installer-project-download").await;
        let source = pack(&site);
        assert_eq!(installer.instance.name, "Createrington");
        assert_eq!(installer.instance.icon_url(), None);

        installer.install(&source).await.unwrap();

        let entries = installer.history.entries().await.unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].item.kind, DownloadKind::Modpack);
        assert_eq!(entries[0].item.name, "Createrington Pack");
        assert_eq!(
            entries[0].item.icon_url.as_deref(),
            Some("https://media.example/pack.png")
        );
        assert_eq!(
            installer.instance.shown_now().await,
            (
                "Createrington Pack".to_owned(),
                Some("https://media.example/pack.png".to_owned())
            )
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_check_and_a_run_that_describe_the_instance_at_once_both_end_well() {
        let (installer, site, root, _) = installer("installer-project-at-once").await;
        let source = pack(&site);

        let (checked, also_checked, installed) = tokio::join!(
            installer.pack_state(&source),
            installer.pack_state(&source),
            installer.install(&source)
        );

        checked.unwrap();
        also_checked.unwrap();
        installed.unwrap();
        assert_eq!(instance_file(&root)["name"], "Createrington Pack");
        assert!(!root.join("instances/dev/instance.json.part").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The instances of `root` with the one a channel gets by itself, whose folder waits for its name.
    async fn created_instance(root: &Path) -> (Instances, Instance) {
        let instances = Instances::new(root, Channel::Dev);
        let created = instances.list().await.unwrap().remove(0);
        assert_eq!(created.folder(), root.join("instances/Createrington"));
        (instances, created)
    }

    #[tokio::test]
    async fn the_folder_of_the_created_instance_is_named_after_the_modpack_before_the_install() {
        let (installers, site, root, _) = installers("installer-name-folder").await;
        let source = pack(&site);
        let (instances, created) = created_instance(&root).await;
        let before = installers.of(&created);

        before.pack_state(&source).await.unwrap();

        let named = instances.find(&created.id).await.unwrap();
        let folder = root.join("instances/Createrington Pack");
        assert_eq!(named.folder(), folder);
        assert_eq!(named.name, "Createrington Pack");
        assert!(matches!(
            before.install(&source).await,
            Err(InstallError::InProgress)
        ));
        assert!(matches!(before.claim(), Err(InstallError::InProgress)));
        assert!(!created.folder().exists());

        let installer = installers.of(&named);
        assert!(!Arc::ptr_eq(&installer, &before));
        installer.install(&source).await.unwrap();
        installer.pack_state(&source).await.unwrap();

        assert!(folder.join("mods/create.jar").is_file());
        assert_eq!(instances.find(&created.id).await.unwrap(), named);
        assert_eq!(
            std::fs::read_dir(root.join("instances")).unwrap().count(),
            1
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_folder_that_was_installed_into_keeps_its_name() {
        let (installers, site, root, _) = installers("installer-name-installed").await;
        let source = pack(&site);
        let (instances, created) = created_instance(&root).await;
        assert!(created.waits_for_its_name());
        let installer = installers.of(&created);

        installer.install(&source).await.unwrap();
        installer.pack_state(&source).await.unwrap();

        let installed = instances.find(&created.id).await.unwrap();
        assert_eq!(installed.name, "Createrington Pack");
        assert_eq!(installed.folder(), created.folder());
        assert!(!installed.waits_for_its_name());
        assert!(created.folder().join("mods/create.jar").is_file());
        assert!(Arc::ptr_eq(&installer, &installers.of(&installed)));
        installer.repair(&source).await.unwrap();

        std::fs::remove_file(created.folder().join("pack.json")).unwrap();
        let started_again = Installers::with(
            Layout::new(&root),
            instances.clone(),
            Downloader::for_tests(),
            Mojang::default(),
            LoaderSources::default(),
            ProjectCache::in_memory().unwrap(),
            DownloadHistory::in_memory().unwrap(),
            test_sites(),
        );
        let without_record = started_again.of(&installed);
        without_record.pack_state(&source).await.unwrap();

        let still = instances.find(&created.id).await.unwrap();
        assert_eq!(still.folder(), created.folder());
        assert!(created.folder().join("mods/create.jar").is_file());
        assert!(without_record.claim().is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_folder_is_not_named_while_something_works_in_it() {
        let (installers, site, root, _) = installers("installer-name-claimed").await;
        let source = pack(&site);
        let (instances, created) = created_instance(&root).await;
        let installer = installers.of(&created);
        let folder_now = || async {
            instances
                .find(&created.id)
                .await
                .unwrap()
                .folder()
                .to_owned()
        };

        let running = installer.running.claim().unwrap();
        installer.pack_state(&source).await.unwrap();
        assert_eq!(folder_now().await, created.folder());
        drop(running);

        let staging = created.folder().join("pack.new");
        std::fs::create_dir_all(&staging).unwrap();
        installer.pack_state(&source).await.unwrap();
        assert_eq!(folder_now().await, created.folder());
        std::fs::remove_dir(&staging).unwrap();

        installer.pack_state(&source).await.unwrap();
        assert_eq!(
            folder_now().await,
            root.join("instances/Createrington Pack")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn pack_is_installed_with_what_it_runs_on_and_then_only_the_app_is_asked() {
        let (installer, site, root, loader_bytes) = installer("installer-pack").await;
        let source = pack(&site);
        assert!(matches!(
            installer.profile().await,
            Err(InstallError::NotInstalled)
        ));

        installer.install(&source).await.unwrap();

        let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes + PACK_BYTES;
        assert_eq!(installer.status(), idle(all, all));
        let instance = root.join("instances").join("dev");
        assert!(instance.join("mods/create.jar").is_file());
        assert!(instance.join("pack.json").is_file());
        let profile = installer.profile().await.unwrap();
        assert_eq!(
            profile.main_class,
            "cpw.mods.bootstraplauncher.BootstrapLauncher"
        );
        assert_eq!(
            profile.values["version_name"],
            format!("neoforge-{VERSION}")
        );

        let requests = site.requests().len();
        let questions = asked(&source);
        installer.install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert_eq!(asked(&source), questions + 1);
        assert_eq!(installer.status(), idle(0, 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn runs_that_download_enter_the_history_and_a_check_that_finds_all_in_place_does_not() {
        let (installer, site, root, _) = installer("installer-history").await;
        let source = pack(&site);
        let zip = source.pack.lock().unwrap().zip.file_name.clone();

        installer.install(&source).await.unwrap();
        installer.install(&source).await.unwrap();

        let entries = installer.history.entries().await.unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(
            entries[0].item,
            DownloadItem {
                kind: DownloadKind::Modpack,
                action: DownloadAction::Install,
                name: "Createrington Pack".into(),
                file: zip,
                icon_url: Some("https://media.example/pack.png".into()),
            }
        );
        assert_eq!(entries[0].status, DownloadStatus::Completed);

        let loader = format!("neoforge-{VERSION}");
        let files = [
            Listed::new(11, "create.jar", b"create mod"),
            Listed::new(41, "added.jar", b"added"),
        ];
        let newer = publish_pack(&site, "1.21.1", &loader, &files, OVERRIDES);
        let newer = released_as(newer, "1.3.4", 9020000);
        site.remove("/files/41");
        assert!(installer.install(&newer).await.is_err());
        site.page("/files/41", b"added");
        installer.install(&newer).await.unwrap();
        installer.repair(&newer).await.unwrap();

        let entries = installer.history.entries().await.unwrap();
        let listed: Vec<_> = entries
            .iter()
            .map(|entry| (entry.item.action, entry.status, entry.failure.as_deref()))
            .collect();
        assert_eq!(
            listed,
            [
                (DownloadAction::Repair, DownloadStatus::Completed, None),
                (DownloadAction::Update, DownloadStatus::Completed, None),
                (
                    DownloadAction::Update,
                    DownloadStatus::Failed,
                    Some("download")
                ),
                (DownloadAction::Install, DownloadStatus::Completed, None),
            ]
        );
        assert_eq!(installer.download(), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn file_that_is_in_place_stays_completed_when_its_run_fails_and_one_left_out_is_not_listed(
    ) {
        let (installer, _site, root, _) = installer("installer-settled").await;
        let item = |name: &str| DownloadItem {
            kind: DownloadKind::Mod,
            action: DownloadAction::Install,
            name: name.to_owned(),
            file: format!("{name}.jar"),
            icon_url: None,
        };

        let (running, _progress) = installer.begin(Stop::Possible).unwrap();
        installer
            .declare(vec![item("sodium"), item("lithium"), item("iris")])
            .await;
        installer.settle("sodium.jar", Settled::Placed);
        installer.settle("lithium.jar", Settled::LeftOut);
        installer.settle("unknown.jar", Settled::Placed);
        let failed: Result<(), InstallError> = Err(InstallError::ContentConflict);
        assert!(installer.finish(failed).await.is_err());
        drop(running);

        let entries = installer.history.entries().await.unwrap();
        let listed: Vec<_> = entries
            .iter()
            .map(|entry| {
                (
                    entry.item.file.as_str(),
                    entry.status,
                    entry.failure.as_deref(),
                )
            })
            .collect();
        assert_eq!(
            listed,
            [
                ("sodium.jar", DownloadStatus::Completed, None),
                ("iris.jar", DownloadStatus::Failed, Some("content-conflict")),
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn run_is_listed_as_running_from_when_it_says_what_it_downloads_until_it_ends() {
        let (installers, site, root, _) = installers("installer-running").await;
        let source = pack(&site);
        let instance = first_instance(&root).await;
        let installer = installers.of(&instance);
        assert!(installers.running().is_empty());
        site.hold("/files/13");

        let (result, ()) = tokio::join!(installer.install(&source), async {
            until(|| site.requests().iter().any(|request| request == "/files/13")).await;
            let running = installers.running();
            assert_eq!(running.len(), 1);
            assert_eq!(running[0].instance, instance.id);
            assert_eq!(running[0].item.kind, DownloadKind::Modpack);
            assert_eq!(running[0].item.action, DownloadAction::Install);
            assert_eq!(instance.name, "Createrington");
            assert_eq!(running[0].item.name, "Createrington Pack");
            assert_eq!(running[0].more, 0);
            assert!(running[0].status.running);
            assert_eq!(running[0].status.step, Some(Step::Pack));
            assert!(installers.history().entries().await.unwrap().is_empty());
            assert!(installers.cancel(&instance.id));
        });

        assert!(matches!(result, Err(InstallError::Cancelled)));
        assert!(installers.running().is_empty());
        let entries = installers.history().entries().await.unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].status, DownloadStatus::Cancelled);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn install_that_does_not_fit_on_the_drive_is_refused_before_its_downloads() {
        let (mut installer, site, root, loader_bytes) = installer("installer-disk-full").await;
        let source = pack(&site);
        let instance = root.join("instances/dev");
        let downloaded = |page: &str| site.requests().iter().any(|request| request == page);

        installer.ask_free_space = |_| Ok(250_000_000);
        let refused = installer.install(&source).await;

        let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes + PACK_BYTES;
        let expected = all + LOADER_WORK_BYTES + SPARE_BYTES;
        assert!(
            matches!(
                refused,
                Err(InstallError::DiskFull { needed, free: 250_000_000 }) if needed == expected
            ),
            "{refused:?}"
        );
        assert_eq!(installer.status(), idle(0, 0));
        assert!(!downloaded("/files/11"));
        assert!(!root.join("shared/minecraft/1.21.1/client.jar").exists());
        assert!(!instance.join("pack.new").exists());
        assert!(!instance.join("mods").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn install_goes_on_when_the_free_space_cannot_be_asked() {
        let (mut installer, site, root, loader_bytes) = installer("installer-disk-unknown").await;
        let source = pack(&site);

        installer.ask_free_space = |_| Err(io::ErrorKind::Unsupported.into());
        installer.install(&source).await.unwrap();

        let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes + PACK_BYTES;
        assert_eq!(installer.status(), idle(all, all));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn complete_install_is_ready_on_a_full_drive() {
        let (mut installer, site, root, _) = installer("installer-disk-full-ready").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();

        installer.ask_free_space = |_| Ok(0);
        installer.install(&source).await.unwrap();

        assert!(installer.profile().await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn lost_file_needs_its_own_room_and_the_spare() {
        let (mut installer, site, root, _) = installer("installer-disk-full-mend").await;
        let source = pack(&site);
        let instance = root.join("instances/dev");
        installer.install(&source).await.unwrap();

        std::fs::remove_file(instance.join("mods/create.jar")).unwrap();
        installer.ask_free_space = |_| Ok(50_000_000);
        let refused = installer.install(&source).await;
        let expected = 10 + OVERRIDES_BYTES + SPARE_BYTES;
        assert!(
            matches!(
                refused,
                Err(InstallError::DiskFull { needed, free: 50_000_000 }) if needed == expected
            ),
            "{refused:?}"
        );
        assert!(!instance.join("mods/create.jar").exists());

        installer.ask_free_space = |_| Ok(200_000_000);
        installer.install(&source).await.unwrap();
        assert!(instance.join("mods/create.jar").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn write_that_fails_on_a_full_drive_is_told_like_an_install_that_does_not_fit() {
        let (mut installer, _site, root, _) = installer("installer-disk-ran-full").await;
        let progress = Progress::new();
        progress.expect(500_000_000);
        progress.advance(200_000_000);
        let failed = |kind: io::ErrorKind| Err::<(), _>(InstallError::Disk(kind.into()));
        let full = || failed(io::ErrorKind::StorageFull);

        installer.ask_free_space = |_| Ok(4_096);
        assert!(matches!(
            installer.told_when_full(full(), &progress).await,
            Err(InstallError::DiskFull {
                needed: 400_000_000,
                free: 4_096
            })
        ));
        let denied = failed(io::ErrorKind::PermissionDenied);
        assert!(matches!(
            installer.told_when_full(denied, &progress).await,
            Err(InstallError::Disk(_))
        ));
        assert!(installer.told_when_full(Ok(()), &progress).await.is_ok());

        installer.ask_free_space = |_| Ok(400_000_000);
        assert!(matches!(
            installer.told_when_full(full(), &progress).await,
            Err(InstallError::Disk(_))
        ));
        installer.ask_free_space = |_| Err(io::ErrorKind::Unsupported.into());
        assert!(matches!(
            installer.told_when_full(full(), &progress).await,
            Err(InstallError::Disk(_))
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn full_drive_is_told_without_an_amount_while_nothing_is_left_to_download() {
        let (mut installer, _site, root, _) = installer("installer-disk-full-unplanned").await;
        installer.ask_free_space = |_| Ok(0);
        let full = || Err::<(), _>(InstallError::Disk(io::ErrorKind::StorageFull.into()));

        let unplanned = Progress::new();
        assert!(matches!(
            installer.told_when_full(full(), &unplanned).await,
            Err(InstallError::Disk(_))
        ));

        let checked = Progress::new();
        checked.expect(300_000_000);
        checked.advance(300_000_000);
        assert!(matches!(
            installer.told_when_full(full(), &checked).await,
            Err(InstallError::Disk(_))
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn cancelled_install_keeps_its_downloads_and_the_next_one_brings_only_the_rest() {
        let (installer, site, root, _) = installer("installer-cancel-download").await;
        let source = pack(&site);
        let instance = root.join("instances/dev");
        let staged = instance.join("pack.new");
        let asked_for = |page: &str| {
            let requests = site.requests();
            requests.iter().filter(|request| *request == page).count()
        };
        site.hold("/files/13");

        let (result, cancelled) = tokio::join!(installer.install(&source), async {
            until(|| {
                asked_for("/files/13") == 1
                    && staged.join("mods/create.jar").is_file()
                    && staged.join("mods/optional.jar.disabled").is_file()
                    && staged.join("shaderpacks/shader.zip").is_file()
            })
            .await;
            let status = installer.status();
            assert_eq!(status.step, Some(Step::Pack));
            assert!(status.cancellable);
            installer.cancel()
        });

        assert!(cancelled);
        assert!(matches!(result, Err(InstallError::Cancelled)));
        assert!(!installer.status().running);
        assert!(matches!(
            installer.profile().await,
            Err(InstallError::NotInstalled)
        ));
        assert!(staged.join("mods/create.jar").is_file());
        assert!(!instance.join("mods").exists());

        site.release("/files/13");
        let requests = site.requests().len();
        installer.install(&source).await.unwrap();

        assert_eq!(site.requests().split_off(requests), ["/files/13"]);
        assert!(instance.join("resourcepacks/faithful.zip").is_file());
        assert!(instance.join("mods/create.jar").is_file());
        assert!(!staged.exists());
        assert!(installer.profile().await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    fn written_by_a_newer_launcher(path: &Path) -> Vec<u8> {
        let mut record: serde_json::Value =
            serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
        record["format"] = json!(2);
        let newer = serde_json::to_vec(&record).unwrap();
        std::fs::write(path, &newer).unwrap();
        newer
    }

    #[tokio::test]
    async fn modpack_of_a_newer_launcher_is_neither_started_nor_changed_but_can_be_removed() {
        let (installer, site, root, _) = installer("installer-newer-pack").await;
        let source = two_releases(&site);
        installer.install_release(&source, "1.3.3").await.unwrap();
        let instance = root.join("instances/dev");
        let record = written_by_a_newer_launcher(&instance.join("pack.json"));
        let requests = site.requests().len();

        let refused = [
            installer.pack_state(&source).await.map(|_| ()),
            installer.installed_state().await.map(|_| ()),
            installer.profile().await.map(|_| ()),
            installer.install(&source).await.map(drop),
            installer.install_newest(&source).await.map(drop),
            installer.install_release(&source, "1.3.4").await.map(drop),
            installer.repair(&source).await.map(drop),
        ];

        for refusal in refused {
            assert!(
                matches!(refusal, Err(InstallError::NewerLauncher)),
                "{refusal:?}"
            );
        }
        assert_eq!(site.requests().len(), requests);
        assert_eq!(std::fs::read(instance.join("pack.json")).unwrap(), record);
        assert!(!instance.join("pack.installing.json").exists());
        assert!(!instance.join("pack.new").exists());
        assert_eq!(installer.status(), idle(0, 0));

        installer.remove().await.unwrap();
        assert!(!instance.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn unfinished_install_of_a_newer_launcher_is_left_alone() {
        let (installer, site, root, _) = installer("installer-newer-journal").await;
        let source = pack(&site);
        let instance = root.join("instances/dev");
        std::fs::create_dir_all(&instance).unwrap();
        let journal = br#"{"format":2,"installing":{"release":"1.4.0"}}"#;
        std::fs::write(instance.join("pack.installing.json"), journal).unwrap();
        let requests = site.requests().len();
        let questions = asked(&source);

        let refused = [
            installer.pack_state(&source).await.map(|_| ()),
            installer.installed_state().await.map(|_| ()),
            installer.profile().await.map(|_| ()),
            installer.install(&source).await.map(drop),
            installer.repair(&source).await.map(drop),
        ];

        for refusal in refused {
            assert!(
                matches!(refusal, Err(InstallError::NewerLauncher)),
                "{refusal:?}"
            );
        }
        assert_eq!(site.requests().len(), requests);
        assert_eq!(asked(&source), questions);
        assert_eq!(
            std::fs::read(instance.join("pack.installing.json")).unwrap(),
            journal
        );
        assert!(!instance.join("pack.json").exists());
        assert!(!instance.join("mods").exists());
        assert!(!root.join("shared").exists());

        installer.remove().await.unwrap();
        assert!(!instance.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn game_files_of_a_newer_launcher_are_used_and_never_installed_again() {
        let (installer, site, root, _) = installer("installer-newer-shared").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let shared = root.join("shared");
        let markers = [
            shared.join("java").join(format!("{COMPONENT}.json")),
            shared.join("minecraft/1.21.1.json"),
            shared.join("neoforge").join(format!("{VERSION}.json")),
        ];
        let newer = markers
            .each_ref()
            .map(|marker| written_by_a_newer_launcher(marker));
        let untouched = || {
            markers
                .iter()
                .zip(&newer)
                .all(|(marker, newer)| std::fs::read(marker).is_ok_and(|now| now == *newer))
        };
        let requests = site.requests().len();

        installer.install(&source).await.unwrap();
        assert!(installer.profile().await.is_ok());
        installer.repair(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert!(untouched());

        let java = shared.join("java").join(COMPONENT).join("bin/javaw.exe");
        std::fs::write(&java, b"JAVAW").unwrap();
        let damaged = installer.repair(&source).await;
        assert!(matches!(damaged, Err(InstallError::NewerLauncher)));

        std::fs::remove_file(&java).unwrap();
        let lost = installer.install(&source).await;
        assert!(matches!(lost, Err(InstallError::NewerLauncher)));
        assert_eq!(site.requests().len(), requests);
        assert!(untouched());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn removed_modpack_leaves_what_it_runs_on_and_is_installed_again_from_the_pack_alone() {
        let (installer, site, root, _) = installer("installer-remove").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        std::fs::create_dir_all(instance.join("saves/world")).unwrap();
        std::fs::write(instance.join("saves/world/level.dat"), b"a world").unwrap();

        installer.remove().await.unwrap();

        assert!(!instance.exists());
        assert_eq!(installer.status(), idle(0, 0));
        assert!(matches!(
            installer.profile().await,
            Err(InstallError::NotInstalled)
        ));
        assert_eq!(
            installer.installed_state().await.unwrap().action,
            PackAction::Install
        );
        assert!(root.join("shared/minecraft/1.21.1/client.jar").is_file());

        let requests = site.requests().len();
        installer.install(&source).await.unwrap();

        let asked = site.requests().split_off(requests);
        assert!(!asked.is_empty());
        assert!(
            asked
                .iter()
                .all(|page| page.starts_with("/files/") || page == "/pack/pack.zip"),
            "{asked:?}"
        );
        assert!(installer.profile().await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn remove_is_refused_while_an_install_runs_and_cannot_be_cancelled() {
        let (installer, _site, root, _) = installer("installer-remove-busy").await;
        {
            let _running = installer.running.claim().unwrap();
            assert!(matches!(
                installer.remove().await,
                Err(InstallError::InProgress)
            ));
        }

        let _running = installer.begin(Stop::TooLate).unwrap();
        assert!(!installer.status().cancellable);
        assert!(!installer.cancel());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn installed_release_is_ready_while_the_app_cannot_be_asked() {
        let (installer, site, root, _) = installer("installer-pack-offline").await;
        let source = pack(&site);

        unreachable(&source, true);
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::AppUnavailable)
        ));
        assert!(site.requests().is_empty());

        unreachable(&source, false);
        installer.install(&source).await.unwrap();
        let requests = site.requests().len();

        unreachable(&source, true);
        installer.install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert!(installer.profile().await.is_ok());

        unreachable(&source, false);
        for status in [502, 503, 429] {
            *source.refusal.lock().unwrap() = Some((status, None));
            installer.install(&source).await.unwrap();
        }
        assert_eq!(site.requests().len(), requests);

        std::fs::remove_file(root.join("instances/dev/mods/create.jar")).unwrap();
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::RateLimited { wait: None })
        ));
        *source.refusal.lock().unwrap() = Some((503, None));
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::App(_))
        ));
        *source.refusal.lock().unwrap() = None;
        unreachable(&source, true);
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::AppUnavailable)
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn pack_state_names_the_main_action_and_downloads_nothing() {
        let (installer, site, root, _) = installer("installer-pack-state").await;
        let source = pack(&site);
        let release = source.pack.lock().unwrap().version.clone();
        let state = |action, installed: Option<&str>, latest: Option<&str>| PackState {
            action,
            installed: installed.map(str::to_owned),
            latest: latest.map(str::to_owned),
            kept: false,
            behind: action == PackAction::Update,
            game: installed.or(latest).and(neoforge_game()),
        };

        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            state(PackAction::Install, None, Some(&release))
        );
        unreachable(&source, true);
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            state(PackAction::Install, None, None)
        );
        let questions = asked(&source);
        assert_eq!(
            installer.installed_state().await.unwrap(),
            state(PackAction::Install, None, None)
        );
        assert_eq!(asked(&source), questions);
        assert!(site.requests().is_empty());

        unreachable(&source, false);
        installer.install(&source).await.unwrap();
        let requests = site.requests().len();
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            state(PackAction::Play, Some(&release), Some(&release))
        );
        unreachable(&source, true);
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            state(PackAction::Play, Some(&release), None)
        );

        let questions = asked(&source);
        assert_eq!(
            installer.installed_state().await.unwrap(),
            state(PackAction::Play, Some(&release), None)
        );
        assert_eq!(asked(&source), questions);

        unreachable(&source, false);
        let source = released_as(source, &release, 9020000);
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            state(PackAction::Update, Some(&release), Some(&release))
        );
        let source = released_as(source, "1.3.4", 9020000);
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            state(PackAction::Update, Some(&release), Some("1.3.4"))
        );
        *source.refusal.lock().unwrap() = Some((404, Some(ErrorCode::PackUnavailable)));
        assert!(matches!(
            installer.pack_state(&source).await,
            Err(InstallError::NoPack)
        ));
        assert_eq!(site.requests().len(), requests);
        assert!(!root.join("instances/dev/pack.new").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn the_newest_release_is_asked_once_a_minute_and_shared_by_checks_and_runs() {
        let (installers, site, root, _) =
            installers_remembering("installer-latest-remembered", Duration::from_secs(60)).await;
        let source = pack(&site);
        let installer = installers.new_for(&first_instance(&root).await);
        let twin = installers.new_for(&another_instance(&root, "Twin").await);

        let first = installer.pack_state(&source).await.unwrap();
        installer.pack_state(&source).await.unwrap();
        twin.pack_state(&source).await.unwrap();
        installer.install(&source).await.unwrap();
        let after = installer.pack_state(&source).await.unwrap();

        assert_eq!(asked_latest(&source).len(), 1);
        assert_eq!(first.action, PackAction::Install);
        assert_eq!(after.action, PackAction::Play);
        assert_eq!(after.installed, first.latest);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_release_prepared_meanwhile_shows_once_the_last_answer_is_old() {
        let (installers, site, root, _) =
            installers_remembering("installer-latest-renewed", Duration::from_millis(500)).await;
        let installer = installers.new_for(&first_instance(&root).await);
        let source = pack(&site);
        let before = installer.pack_state(&source).await.unwrap();
        let source = released_as(source, "9.9.9", 9_099_999);

        let meanwhile = installer.pack_state(&source).await.unwrap();
        tokio::time::sleep(Duration::from_millis(600)).await;
        let after = installer.pack_state(&source).await.unwrap();

        assert_eq!(meanwhile.latest, before.latest);
        assert_eq!(after.latest.as_deref(), Some("9.9.9"));
        assert_eq!(asked_latest(&source).len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn an_app_that_did_not_answer_is_asked_again_right_away() {
        let (installers, site, root, _) =
            installers_remembering("installer-latest-unanswered", Duration::from_secs(60)).await;
        let installer = installers.new_for(&first_instance(&root).await);
        let source = pack(&site);
        unreachable(&source, true);

        let unanswered = installer.pack_state(&source).await.unwrap();
        unreachable(&source, false);
        let answered = installer.pack_state(&source).await.unwrap();
        installer.pack_state(&source).await.unwrap();

        assert_eq!(unanswered.latest, None);
        assert!(answered.latest.is_some());
        assert_eq!(asked_latest(&source).len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn checks_that_meet_on_an_empty_memo_ask_the_app_once() {
        let (installers, site, root, _) =
            installers_remembering("installer-latest-at-once", Duration::from_secs(60)).await;
        let source = pack(&site);
        source.slow.store(true, Ordering::SeqCst);
        let installer = installers.new_for(&first_instance(&root).await);
        let twin = installers.new_for(&another_instance(&root, "Twin").await);

        let (one, two, three) = tokio::join!(
            installer.pack_state(&source),
            twin.pack_state(&source),
            installer.pack_state(&source)
        );

        let latest = one.unwrap().latest;
        assert!(latest.is_some());
        assert_eq!(two.unwrap().latest, latest);
        assert_eq!(three.unwrap().latest, latest);
        assert_eq!(asked_latest(&source).len(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn an_answer_that_does_not_come_lets_each_asker_ask_on_its_own() {
        let (installers, site, root, _) = installers_remembering(
            "installer-latest-at-once-unanswered",
            Duration::from_secs(60),
        )
        .await;
        let source = pack(&site);
        source.slow.store(true, Ordering::SeqCst);
        unreachable(&source, true);
        let installer = installers.new_for(&first_instance(&root).await);
        let twin = installers.new_for(&another_instance(&root, "Twin").await);

        let (one, two) = tokio::join!(installer.pack_state(&source), twin.pack_state(&source));

        assert_eq!(one.unwrap().latest, None);
        assert_eq!(two.unwrap().latest, None);
        assert_eq!(asked_latest(&source).len(), 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn pack_is_asked_for_by_the_slug_of_its_instance_and_one_no_longer_offered_is_gone() {
        let (installers, site, root, _) = installers("installer-pack-slug").await;
        let mut instance = first_instance(&root).await;
        instance.origin = Origin::Createrington {
            slug: "test-server".into(),
        };
        let installer = installers.new_for(&instance);
        let source = pack(&site);

        installer.install(&source).await.unwrap();

        let slugs = source.slugs.lock().unwrap().clone();
        assert!(!slugs.is_empty());
        assert!(slugs.iter().all(|slug| slug == "test-server"), "{slugs:?}");

        *source.refusal.lock().unwrap() = Some((404, Some(ErrorCode::PackNotFound)));
        let requests = site.requests().len();
        assert!(matches!(
            installer.pack_state(&source).await,
            Err(InstallError::PackGone)
        ));
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::PackGone)
        ));
        assert_eq!(site.requests().len(), requests);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn newer_release_is_installed_over_the_one_that_is_there() {
        let (installer, site, root, _) = installer("installer-pack-update").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let mods = root.join("instances/dev/mods");

        let loader = format!("neoforge-{VERSION}");
        let files = [
            Listed::new(11, "create.jar", b"create mod"),
            Listed::new(41, "added.jar", b"added"),
        ];
        let source = publish_pack(&site, "1.21.1", &loader, &files, OVERRIDES);
        let source = released_as(source, "1.3.4", 9020000);
        site.remove("/files/41");
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::Downloads(names)) if names == ["added.jar"]
        ));
        assert!(!mods.join("added.jar").exists());

        unreachable(&source, true);
        installer.install(&source).await.unwrap();
        assert!(installer.profile().await.is_ok());
        assert!(mods.join("optional.jar.disabled").is_file());

        unreachable(&source, false);
        site.page("/files/41", b"added");
        installer.install(&source).await.unwrap();

        assert_eq!(
            installer.status(),
            idle(5 + OVERRIDES_BYTES, 5 + OVERRIDES_BYTES)
        );
        assert!(mods.join("added.jar").is_file());
        assert!(mods.join("create.jar").is_file());
        assert!(!mods.join("optional.jar.disabled").exists());
        assert!(installer.profile().await.is_ok());

        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        let _ = std::fs::remove_dir_all(&root);
    }

    fn two_releases(site: &Site) -> FakeSource {
        let older = pack(site);
        let zip = set_aside(site, &older);
        let loader = format!("neoforge-{VERSION}");
        let files = [
            Listed::new(11, "create.jar", b"create mod"),
            Listed::new(41, "added.jar", b"added"),
        ];
        let newer = publish_pack(site, "1.21.1", &loader, &files, OVERRIDES);
        listed_with(released_as(newer, "1.3.4", 9020000), &older, zip)
    }

    fn kept(installed: &str, latest: Option<&str>) -> PackState {
        PackState {
            action: PackAction::Play,
            installed: Some(installed.to_owned()),
            latest: latest.map(str::to_owned),
            kept: true,
            behind: latest.is_some(),
            game: neoforge_game(),
        }
    }

    fn neoforge_game() -> Option<ReleaseGame> {
        Some(ReleaseGame {
            minecraft_version: "1.21.1".into(),
            loader: Some(LoaderKind::NeoForge),
            loader_version: Some("21.1.249".into()),
        })
    }

    #[tokio::test]
    async fn older_release_replaces_the_newest_and_stays_until_the_newest_is_picked() {
        let (installer, site, root, _) = installer("installer-pack-older").await;
        let source = two_releases(&site);
        installer.install(&source).await.unwrap();
        let mods = root.join("instances/dev/mods");
        assert!(mods.join("added.jar").is_file());
        assert!(!mods.join("optional.jar.disabled").exists());

        let requests = site.requests().len();
        installer.install_release(&source, "1.3.3").await.unwrap();

        let mut asked = site.requests().split_off(requests);
        asked.sort();
        assert_eq!(
            asked,
            ["/files/12", "/files/13", "/files/14", "/pack/1.3.3.zip"]
        );
        assert!(mods.join("create.jar").is_file());
        assert!(mods.join("optional.jar.disabled").is_file());
        assert!(!mods.join("added.jar").exists());
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            kept("1.3.3", Some("1.3.4"))
        );
        assert_eq!(
            installer.installed_state().await.unwrap(),
            kept("1.3.3", None)
        );

        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        unreachable(&source, true);
        installer.install(&source).await.unwrap();
        unreachable(&source, false);
        assert_eq!(site.requests().len(), requests);
        assert!(installer.profile().await.is_ok());

        std::fs::remove_file(mods.join("create.jar")).unwrap();
        installer.install(&source).await.unwrap();
        assert!(mods.join("create.jar").is_file());
        installer.repair(&source).await.unwrap();
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            kept("1.3.3", Some("1.3.4"))
        );

        installer.install_newest(&source).await.unwrap();

        assert!(mods.join("added.jar").is_file());
        assert!(!mods.join("optional.jar.disabled").exists());
        let newest = PackState {
            action: PackAction::Play,
            installed: Some("1.3.4".into()),
            latest: Some("1.3.4".into()),
            kept: false,
            behind: false,
            game: neoforge_game(),
        };
        assert_eq!(installer.pack_state(&source).await.unwrap(), newest);
        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn kept_release_that_left_the_list_is_started_as_it_is_and_installed_no_more() {
        let (installer, site, root, _) = installer("installer-pack-archived").await;
        let source = two_releases(&site);
        installer.install_release(&source, "1.3.3").await.unwrap();
        let mods = root.join("instances/dev/mods");
        assert!(mods.join("optional.jar.disabled").is_file());
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            kept("1.3.3", Some("1.3.4"))
        );
        let unavailable = |result: Result<InstallOutcome, InstallError>, release: &str| matches!(result, Err(InstallError::ReleaseUnavailable(version)) if version == release);

        source.older.lock().unwrap().clear();
        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert!(unavailable(installer.repair(&source).await, "1.3.3"));
        assert!(unavailable(
            installer.install_release(&source, "1.3.2").await,
            "1.3.2"
        ));
        assert!(installer.profile().await.is_ok());

        std::fs::remove_file(mods.join("create.jar")).unwrap();
        assert!(unavailable(installer.install(&source).await, "1.3.3"));
        assert_eq!(site.requests().len(), requests);
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            kept("1.3.3", Some("1.3.4"))
        );

        installer.install_release(&source, "1.3.4").await.unwrap();

        assert!(mods.join("create.jar").is_file());
        assert!(mods.join("added.jar").is_file());
        assert!(!installer.pack_state(&source).await.unwrap().kept);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn release_installed_without_its_manifest_gets_it_from_the_check_before_the_game() {
        let (installer, site, root, _) = installer("installer-pack-manifest").await;
        let source = two_releases(&site);
        installer.install_release(&source, "1.3.3").await.unwrap();
        let manifest = root.join("instances/dev/manifest.json");
        let shipped = std::fs::read(&manifest).unwrap();
        let requests = site.requests().len();

        std::fs::remove_file(&manifest).unwrap();
        installer.install(&source).await.unwrap();
        assert_eq!(std::fs::read(&manifest).unwrap(), shipped);

        std::fs::remove_file(&manifest).unwrap();
        unreachable(&source, true);
        installer.install(&source).await.unwrap();
        assert_eq!(std::fs::read(&manifest).unwrap(), shipped);

        std::fs::remove_file(&manifest).unwrap();
        unreachable(&source, false);
        source.older.lock().unwrap().clear();
        installer.install(&source).await.unwrap();
        assert_eq!(std::fs::read(&manifest).unwrap(), shipped);
        assert_eq!(site.requests().len(), requests);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn kept_release_that_became_the_newest_is_followed_like_any_other() {
        let (installer, site, root, _) = installer("installer-pack-kept-newest").await;
        let source = two_releases(&site);
        installer.install_release(&source, "1.3.3").await.unwrap();
        let newer = source.pack();
        let older = source.older.lock().unwrap()[0].clone();
        let state = |action, latest: &str| PackState {
            action,
            installed: Some("1.3.3".into()),
            latest: Some(latest.to_owned()),
            kept: false,
            behind: action == PackAction::Update,
            game: neoforge_game(),
        };

        let mut republished = older.clone();
        republished.zip.file_id = 7;
        *source.pack.lock().unwrap() = republished;
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            state(PackAction::Update, "1.3.3")
        );

        *source.pack.lock().unwrap() = older;
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            state(PackAction::Play, "1.3.3")
        );
        assert!(installer.installed_state().await.unwrap().kept);
        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert!(!installer.installed_state().await.unwrap().kept);

        *source.pack.lock().unwrap() = Pack {
            version: "1.3.5".into(),
            ..newer
        };
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            state(PackAction::Update, "1.3.5")
        );
        installer.install(&source).await.unwrap();
        assert!(root.join("instances/dev/mods/added.jar").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    async fn forget_details(instance: &Path) {
        let mut record = pack::record(instance).await.unwrap().unwrap();
        for file in &mut record.files {
            file.project_id = None;
            file.source = None;
        }
        marker::write(&instance.join("pack.json"), &record)
            .await
            .unwrap();
        assert!(pack::record(instance)
            .await
            .unwrap()
            .unwrap()
            .lacks_details());
    }

    fn game_files(instance: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files = files_in(instance);
        files.retain(|(name, _)| name != Path::new("pack.json"));
        files
    }

    #[tokio::test]
    async fn check_before_the_game_records_the_projects_of_an_install_from_before_and_downloads_nothing(
    ) {
        let (installer, site, root, _) = installer("installer-pack-details").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        forget_details(&instance).await;
        let kept = game_files(&instance);
        let requests = site.requests().len();

        unreachable(&source, true);
        installer.install(&source).await.unwrap();
        assert!(pack::record(&instance)
            .await
            .unwrap()
            .unwrap()
            .lacks_details());

        unreachable(&source, false);
        let asked_before = asked(&source);
        installer.install(&source).await.unwrap();

        let after = pack::record(&instance).await.unwrap().unwrap();
        assert!(!after.lacks_details());
        let projects: Vec<_> = after.files.iter().map(|file| file.project_id).collect();
        assert_eq!(projects, [Some(1011), Some(1012), Some(1013), Some(1014)]);
        assert_eq!(asked(&source) - asked_before, 2);
        assert_eq!(site.requests().len(), requests);
        assert_eq!(game_files(&instance), kept);

        installer.install(&source).await.unwrap();
        assert_eq!(asked(&source) - asked_before, 3);

        let contents = installer
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap()
            .items;
        assert_eq!(asked(&source) - asked_before, 3);
        let listed: Vec<_> = contents
            .iter()
            .map(|item| {
                (
                    item.entry.path.as_str(),
                    item.entry.enabled,
                    item.entry.origin.clone(),
                )
            })
            .collect();
        let shipped = |file_id, project_id| ContentOrigin::Pack {
            file_id: Some(file_id),
            project_id: Some(project_id),
            source: Some(PackFileSource::Curseforge),
            replaced_by: None,
            matched: None,
        };
        assert_eq!(
            listed,
            [
                ("mods/create.jar", true, shipped(11, 1011)),
                ("mods/optional.jar.disabled", false, shipped(12, 1012)),
                ("resourcepacks/faithful.zip", true, shipped(13, 1013)),
                ("shaderpacks/shader.zip", true, shipped(14, 1014)),
            ]
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn file_the_app_cannot_place_is_asked_about_once_per_run_of_the_launcher() {
        let (installer, site, root, _) = installer("installer-pack-details-unplaced").await;
        let mut source = pack(&site);
        installer.install(&source).await.unwrap();
        let instance = root.join("instances/dev");
        forget_details(&instance).await;
        source.files.retain(|file| file.file_id != 13);
        let before = asked(&source);

        installer.install(&source).await.unwrap();

        assert_eq!(asked(&source) - before, 2);
        let record = pack::record(&instance).await.unwrap().unwrap();
        assert!(record.lacks_details());
        let placed = record
            .files
            .iter()
            .filter(|file| file.project_id.is_some())
            .count();
        assert_eq!(placed, 3);

        installer.install(&source).await.unwrap();
        assert_eq!(asked(&source) - before, 3);
        assert_eq!(pack::record(&instance).await.unwrap().unwrap(), record);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn kept_release_that_became_the_newest_again_loses_its_mark_and_gets_its_projects() {
        let (installer, site, root, _) = installer("installer-pack-kept-details").await;
        let source = two_releases(&site);
        installer.install_release(&source, "1.3.3").await.unwrap();
        let instance = root.join("instances/dev");
        forget_details(&instance).await;
        assert!(pack::record(&instance).await.unwrap().unwrap().kept);
        let older = source.older.lock().unwrap()[0].clone();
        *source.pack.lock().unwrap() = older;

        installer.install(&source).await.unwrap();

        let record = pack::record(&instance).await.unwrap().unwrap();
        assert!(!record.kept);
        assert!(!record.lacks_details());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn contents_of_an_empty_instance_are_what_the_player_put_there() {
        let (installer, site, root, _) = installer("installer-contents-empty").await;
        let source = pack(&site);
        let mods = root.join("instances/dev/mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("own.jar"), b"own").unwrap();
        let before = asked(&source);

        let contents = installer
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap();

        assert!(!contents.stale);
        let contents = contents.items;
        assert_eq!(contents.len(), 1);
        assert_eq!(contents[0].entry.path, "mods/own.jar");
        assert_eq!(contents[0].entry.origin, ContentOrigin::ByHand);
        assert_eq!(contents[0].title, "own");
        assert_eq!(contents[0].version, None);
        assert_eq!(asked(&source), before);
        let _ = std::fs::remove_dir_all(&root);
    }

    const HANDMADE_TOML: &[u8] = br#"
modLoader = "javafml"
loaderVersion = "[4,)"
[[mods]]
modId = "handmade"
version = "2.0.0"
displayName = "Handmade Mod"
authors = "The Player"
logoFile = "logo.png"
displayURL = "https://example.com/handmade"
"#;

    #[tokio::test]
    async fn contents_are_named_by_the_cache_the_app_and_the_files_themselves() {
        let (installers, site, root, _) = installers("installer-contents-named").await;
        let source = pack(&site);
        let instance = first_instance(&root).await;
        installers.of(&instance).install(&source).await.unwrap();
        let folder = instance.folder();
        std::fs::write(
            folder.join("mods/handmade.jar"),
            archive_of(&[
                ("META-INF/neoforge.mods.toml", HANDMADE_TOML),
                ("logo.png", b"\x89PNG\r\n\x1a\nfake"),
            ]),
        )
        .unwrap();
        std::fs::write(folder.join("mods/sodium.jar"), b"sodium").unwrap();
        let sodium = Project {
            source: ProjectSource::Modrinth,
            id: "AANobbMI".into(),
            slug: "sodium".into(),
            kind: ContentKind::Mod,
            name: "Sodium".into(),
            summary: Some("Fast".into()),
            author: Some("jellysquid3".into()),
            icon_url: Some("https://cdn.modrinth.com/sodium.png".into()),
            url: "https://modrinth.com/mod/sodium".into(),
            latest_files: Vec::new(),
        };
        content::write_added(
            folder,
            &content::Added {
                files: vec![AddedFile {
                    source: AddedSource::Modrinth {
                        project_id: "AANobbMI".into(),
                        version_id: "v1".into(),
                    },
                    path: "mods/sodium.jar".into(),
                    size: 6,
                    sha1: crate::hash::Sha1::of(b"sodium"),
                    added_at: 1,
                    dependencies: Vec::new(),
                }],
                choices: Vec::new(),
            },
        )
        .await
        .unwrap();
        installers
            .cache
            .remember(vec![sodium.clone()])
            .await
            .unwrap();
        let before = asked(&source);

        let contents = installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap()
            .items;

        assert_eq!(asked(&source), before);
        let titles: Vec<_> = contents
            .iter()
            .map(|item| (item.entry.path.as_str(), item.title.as_str()))
            .collect();
        assert_eq!(
            titles,
            [
                ("mods/create.jar", "Project create.jar"),
                ("mods/handmade.jar", "Handmade Mod"),
                ("mods/optional.jar.disabled", "Project optional.jar"),
                ("mods/sodium.jar", "Sodium"),
                ("resourcepacks/faithful.zip", "Project faithful.zip"),
                ("shaderpacks/shader.zip", "Project shader.zip"),
            ]
        );
        let create = &contents[0];
        assert_eq!(create.author.as_deref(), Some("author"));
        assert_eq!(
            create.icon_url.as_deref(),
            Some("https://media.example/11.png")
        );
        assert_eq!(
            create.page_url.as_deref(),
            Some("https://www.curseforge.com/minecraft/mc-mods/11")
        );
        assert_eq!(create.logo, None);
        let handmade = &contents[1];
        assert_eq!(handmade.version.as_deref(), Some("2.0.0"));
        assert_eq!(handmade.author.as_deref(), Some("The Player"));
        assert_eq!(handmade.logo.as_deref(), Some("logo.png"));
        assert_eq!(handmade.icon_url, None);
        assert_eq!(
            handmade.page_url.as_deref(),
            Some("https://example.com/handmade")
        );
        assert_eq!(handmade.entry.origin, ContentOrigin::ByHand);
        let sodium_item = &contents[3];
        assert_eq!(sodium_item.author.as_deref(), Some("jellysquid3"));
        assert_eq!(sodium_item.summary.as_deref(), Some("Fast"));
        assert_eq!(sodium_item.icon_url, sodium.icon_url);
        assert!(matches!(
            sodium_item.entry.origin,
            ContentOrigin::Added { .. }
        ));

        let fresh = Installers::with(
            Layout::new(&root),
            Instances::new(&root, Channel::Dev),
            Downloader::for_tests(),
            Mojang::default(),
            LoaderSources::default(),
            ProjectCache::in_memory().unwrap(),
            DownloadHistory::in_memory().unwrap(),
            test_sites(),
        );
        let contents = fresh
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap();
        assert_eq!(asked(&source), before + 1);
        assert!(!contents.stale);
        assert_eq!(contents.items[0].title, "Project create.jar");
        assert_eq!(contents.items[3].title, "sodium");
        fresh
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap();
        assert_eq!(asked(&source), before + 1);

        installers.cache.backdate(PROJECTS_FRESH_FOR_SECS + 1).await;
        let contents = installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap();
        assert_eq!(asked(&source), before + 1);
        assert!(contents.stale);
        assert_eq!(contents.items[0].title, "Project create.jar");
        let contents = installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), true)
            .await
            .unwrap();
        assert_eq!(asked(&source), before + 2);
        assert!(!contents.stale);
        let contents = installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap();
        assert_eq!(asked(&source), before + 2);
        assert!(!contents.stale);

        unreachable(&source, true);
        installers.cache.backdate(PROJECTS_FRESH_FOR_SECS + 1).await;
        let next_run = another_run(&installers, &root);
        let contents = next_run
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), true)
            .await
            .unwrap();
        assert_eq!(asked(&source), before + 3);
        assert!(!contents.stale);
        assert_eq!(contents.items[0].title, "Project create.jar");
        next_run
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), true)
            .await
            .unwrap();
        assert_eq!(asked(&source), before + 3);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The installers of a later run of the launcher: the same folders and cache, nothing remembered in memory.
    fn another_run(installers: &Installers, root: &Path) -> Installers {
        Installers::with(
            Layout::new(root),
            Instances::new(root, Channel::Dev),
            Downloader::for_tests(),
            Mojang::default(),
            LoaderSources::default(),
            installers.cache.clone(),
            DownloadHistory::in_memory().unwrap(),
            test_sites(),
        )
    }

    #[tokio::test]
    async fn aged_projects_are_asked_about_once_a_day_per_instance_and_run() {
        let (installers, site, root, _) = installers("installer-contents-refresh-daily").await;
        let source = pack(&site);
        let instance = first_instance(&root).await;
        installers.of(&instance).install(&source).await.unwrap();
        let before = asked(&source);

        installers.cache.backdate(PROJECTS_FRESH_FOR_SECS + 1).await;
        let listed = installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap();
        assert!(listed.stale);
        assert_eq!(asked(&source), before);
        let refreshed = installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), true)
            .await
            .unwrap();
        assert!(!refreshed.stale);
        assert_eq!(asked(&source), before + 1);

        installers.cache.backdate(PROJECTS_FRESH_FOR_SECS + 1).await;
        let listed = installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap();
        assert!(!listed.stale, "the day's refresh is spent");
        installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), true)
            .await
            .unwrap();
        assert_eq!(asked(&source), before + 1);

        let next_run = another_run(&installers, &root);
        let listed = next_run
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap();
        assert!(listed.stale);
        next_run
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), true)
            .await
            .unwrap();
        assert_eq!(asked(&source), before + 2);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn a_placed_pack_file_does_not_age_while_its_project_is_fresh() {
        let (installers, site, root, _) = installers("installer-contents-file-rows-keep").await;
        let source = pack(&site);
        let instance = first_instance(&root).await;
        installers.of(&instance).install(&source).await.unwrap();
        let before = asked(&source);

        installers.cache.backdate(PROJECTS_FRESH_FOR_SECS + 1).await;
        let projects: Vec<Project> = source
            .files
            .iter()
            .filter_map(|file| file.project.clone())
            .collect();
        installers.cache.remember(projects).await.unwrap();

        let listed = installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap();
        assert!(!listed.stale);
        installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), true)
            .await
            .unwrap();
        assert_eq!(asked(&source), before);
        assert_eq!(listed.items[0].title, "Project create.jar");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn aged_files_ride_along_with_files_the_cache_never_saw() {
        let (installers, site, root, _) = installers("installer-contents-ride-along").await;
        let source = pack(&site);
        let instance = first_instance(&root).await;
        installers.of(&instance).install(&source).await.unwrap();
        let before = asked(&source);

        installers.cache.backdate(PROJECTS_FRESH_FOR_SECS + 1).await;
        installers.cache.forget_file(source.files[0].file_id).await;
        let listed = installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap();
        assert_eq!(asked(&source), before + 1, "one batch for all of them");
        assert!(!listed.stale);
        assert_eq!(listed.items[0].title, "Project create.jar");

        installers.cache.backdate(PROJECTS_FRESH_FOR_SECS + 1).await;
        let listed = installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap();
        assert!(!listed.stale, "the day's refresh went with the batch");
        installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), true)
            .await
            .unwrap();
        assert_eq!(asked(&source), before + 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn file_the_app_knows_no_project_for_is_asked_about_once_a_day() {
        let (installers, site, root, _) = installers("installer-contents-no-project").await;
        let mut source = pack(&site);
        source.files[2].project = None;
        source.files[3].project = Some(Project {
            source: ProjectSource::Modrinth,
            id: "shader-on-modrinth".into(),
            slug: "shader".into(),
            kind: ContentKind::Shader,
            name: "Shader from Modrinth".into(),
            summary: None,
            author: None,
            icon_url: None,
            url: "https://modrinth.com/shader/shader".into(),
            latest_files: Vec::new(),
        });
        let instance = first_instance(&root).await;
        installers.of(&instance).install(&source).await.unwrap();
        let before = asked(&source);

        let contents = installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap();

        assert_eq!(asked(&source), before);
        assert!(!contents.stale);
        let titles: Vec<_> = contents
            .items
            .iter()
            .map(|item| item.title.as_str())
            .collect();
        assert_eq!(
            titles,
            [
                "Project create.jar",
                "Project optional.jar",
                "faithful",
                "Shader from Modrinth",
            ]
        );
        installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap();
        assert_eq!(asked(&source), before);

        installers.cache.backdate(PROJECTS_FRESH_FOR_SECS + 1).await;
        let contents = installers
            .of(&instance)
            .contents(&source, &no_site(), &no_site(), true)
            .await
            .unwrap();
        assert_eq!(asked(&source), before + 1);
        assert_eq!(contents.items[2].title, "faithful");
        assert_eq!(contents.items[3].title, "Shader from Modrinth");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn release_that_was_withdrawn_leaves_nothing_next_to_the_installed_one() {
        let (installer, site, root, _) = installer("installer-pack-withdrawn").await;
        installer.install(&pack(&site)).await.unwrap();
        let instance = root.join("instances/dev");

        let loader = format!("neoforge-{VERSION}");
        let files = [
            Listed::new(11, "create.jar", b"create mod"),
            Listed::new(41, "added.jar", b"added"),
            Listed {
                served: false,
                ..Listed::new(21, "blocked.jar", b"blocked mod")
            },
        ];
        let withdrawn = publish_pack(&site, "1.21.1", &loader, &files, OVERRIDES);
        let withdrawn = released_as(withdrawn, "1.3.4", 9020000);
        assert!(matches!(
            installer.install(&withdrawn).await,
            Err(InstallError::ManualFiles(_))
        ));
        std::fs::write(instance.join("mods/blocked.jar"), b"blocked mod").unwrap();
        assert!(instance.join("pack.new/mods/added.jar").is_file());

        let source = pack(&site);
        installer.install(&source).await.unwrap();

        assert!(!instance.join("mods/blocked.jar").exists());
        assert!(!instance.join("mods/added.jar").exists());
        assert!(!instance.join("pack.installing.json").exists());
        assert!(!instance.join("pack.new").exists());
        assert!(instance.join("mods/optional.jar.disabled").is_file());
        assert!(installer.profile().await.is_ok());

        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert_eq!(installer.status(), idle(0, 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn repair_finds_the_files_that_kept_their_size_in_every_part() {
        let (installer, site, root, _) = installer("installer-repair").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let javaw = root
            .join("shared/java")
            .join(COMPONENT)
            .join("bin/javaw.exe");
        let client = root.join("shared/minecraft/1.21.1/client.jar");
        let create = root.join("instances/dev/mods/create.jar");
        let sound: Vec<_> = [&javaw, &client, &create]
            .map(|file| std::fs::read(file).unwrap())
            .into();
        for (file, contents) in [&javaw, &client, &create].into_iter().zip(&sound) {
            std::fs::write(file, vec![b'x'; contents.len()]).unwrap();
        }

        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert_eq!(std::fs::read(&javaw).unwrap(), b"xxxxx");

        installer.repair(&source).await.unwrap();

        for (file, contents) in [&javaw, &client, &create].into_iter().zip(&sound) {
            assert_eq!(&std::fs::read(file).unwrap(), contents);
        }
        let status = installer.status();
        assert!(!status.running);
        assert_eq!(status.step, None);
        assert_eq!(status.progress.done, status.progress.total);
        assert!(status.progress.total > JAVA_BYTES + CLIENT_BYTES + PACK_BYTES);
        assert!(installer.profile().await.is_ok());

        let requests = site.requests().len();
        installer.repair(&source).await.unwrap();
        let asked: Vec<_> = site.requests().split_off(requests);
        assert!(asked.is_empty(), "{asked:?}");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn repair_needs_the_app_even_when_a_release_is_installed() {
        let (installer, site, root, _) = installer("installer-repair-offline").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();

        unreachable(&source, true);
        let result = installer.repair(&source).await;

        assert!(matches!(result, Err(InstallError::RepairUnavailable)));
        assert_eq!(result.unwrap_err().kind(), "app-unavailable");
        assert!(installer.profile().await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn installed_release_is_not_started_once_the_app_refuses_the_build() {
        let (installer, site, root, _) = installer("installer-pack-outdated").await;
        let source = pack(&site);
        installer.install(&source).await.unwrap();
        let requests = site.requests().len();

        *source.refusal.lock().unwrap() = Some((426, Some(ErrorCode::UpdateRequired)));
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::UpdateRequired)
        ));
        assert!(matches!(
            installer.pack_state(&source).await,
            Err(InstallError::UpdateRequired)
        ));
        assert!(matches!(
            installer.repair(&source).await,
            Err(InstallError::UpdateRequired)
        ));
        assert_eq!(site.requests().len(), requests);
        assert!(installer.profile().await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn refusal_of_the_app_is_told_apart_from_an_app_that_is_down() {
        let (installer, site, root, _) = installer("installer-pack-refused").await;
        let source = pack(&site);

        *source.refusal.lock().unwrap() = Some((401, Some(ErrorCode::AuthRequired)));
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::SignedOut)
        ));
        *source.refusal.lock().unwrap() = Some((403, Some(ErrorCode::Banned)));
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::Banned)
        ));
        *source.refusal.lock().unwrap() = Some((404, Some(ErrorCode::PackUnavailable)));
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::NoPack)
        ));
        *source.refusal.lock().unwrap() = None;

        source.pack.lock().unwrap().mod_loader.id = "liteloader-1.12.2".into();
        let result = installer.install(&source).await;
        assert!(
            matches!(result, Err(InstallError::UnsupportedLoader(name)) if name == "liteloader-1.12.2")
        );
        assert!(site.requests().is_empty());
        assert_eq!(installer.status(), idle(0, 0));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn file_the_player_has_to_fetch_stops_the_install_after_the_game_is_there() {
        let (installer, site, root, _) = installer("installer-pack-manual").await;
        let loader = format!("neoforge-{VERSION}");
        let files = [
            Listed::new(11, "create.jar", b"create mod"),
            Listed {
                served: false,
                ..Listed::new(21, "blocked.jar", b"blocked mod")
            },
        ];
        let source = publish_pack(&site, "1.21.1", &loader, &files, OVERRIDES);

        let result = installer.install(&source).await;

        assert!(
            matches!(&result, Err(InstallError::ManualFiles(files)) if manual_names(files) == "blocked.jar")
        );
        assert!(root.join("shared/minecraft/1.21.1/client.jar").is_file());
        assert!(matches!(
            installer.profile().await,
            Err(InstallError::NotInstalled)
        ));
        assert_eq!(installer.status().step, None);

        let mods = root.join("instances/dev/mods");
        std::fs::create_dir_all(&mods).unwrap();
        std::fs::write(mods.join("blocked.jar"), b"blocked mod").unwrap();
        installer.install(&source).await.unwrap();
        assert!(installer.profile().await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn loader_is_installed_after_the_game_and_changes_how_it_starts() {
        let (installer, site, root, loader_bytes) = installer("installer-loader").await;
        let loader = neoforge();

        installer
            .install_game("1.21.1", Some(&loader), None)
            .await
            .unwrap();

        let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes;
        assert_eq!(installer.status(), idle(all, all));
        assert!(root
            .join("shared/neoforge")
            .join(format!("{VERSION}.json"))
            .is_file());
        let with_loader = installer
            .profile_of(&game("1.21.1", Some(&loader)))
            .await
            .unwrap();
        assert_eq!(
            with_loader.main_class,
            "cpw.mods.bootstraplauncher.BootstrapLauncher"
        );
        assert_eq!(
            with_loader.values["version_name"],
            format!("neoforge-{VERSION}")
        );
        let plain = installer.profile_of(&game("1.21.1", None)).await.unwrap();
        assert_eq!(plain.main_class, "net.minecraft.client.main.Main");

        let requests = site.requests().len();
        installer
            .install_game("1.21.1", Some(&loader), None)
            .await
            .unwrap();
        assert_eq!(site.requests().len(), requests);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn loader_is_added_to_a_game_that_is_already_installed() {
        let (installer, site, root, loader_bytes) = installer("installer-loader-later").await;
        let loader = neoforge();
        installer.install_game("1.21.1", None, None).await.unwrap();
        assert!(matches!(
            installer.profile_of(&game("1.21.1", Some(&loader))).await,
            Err(InstallError::NotInstalled)
        ));
        let requests = site.requests().len();

        installer
            .install_game("1.21.1", Some(&loader), None)
            .await
            .unwrap();

        assert_eq!(installer.status(), idle(loader_bytes, loader_bytes));
        let asked: Vec<_> = site.requests().split_off(requests);
        assert!(asked.iter().all(|page| page.starts_with("/maven/")));
        assert!(installer
            .profile_of(&game("1.21.1", Some(&loader)))
            .await
            .is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn loader_made_for_another_minecraft_version_is_refused() {
        let (installer, site, root, _) = installer("installer-loader-mismatch").await;
        publish_versions(
            &site,
            &[
                version(&site, "1.21.1", ASSETS),
                version(&site, "1.21.4", ASSETS),
            ],
        );
        let loader = neoforge();

        let planned = installer.install_game("1.21.4", Some(&loader), None).await;
        assert!(matches!(
            planned,
            Err(InstallError::LoaderMismatch { loader, minecraft })
                if loader == format!("NeoForge {VERSION}") && minecraft == "1.21.4"
        ));

        installer
            .install_game("1.21.1", Some(&loader), None)
            .await
            .unwrap();
        installer.install_game("1.21.4", None, None).await.unwrap();
        let installed = installer.install_game("1.21.4", Some(&loader), None).await;
        assert!(matches!(
            installed,
            Err(InstallError::LoaderMismatch { .. })
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn custom_instance_installs_plain_minecraft_without_asking_the_app() {
        let (installer, site, root, _) = custom_installer("installer-custom", "1.21.1", None).await;
        let source = pack(&site);
        let instance = installer.instance.folder().to_owned();

        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            custom_state(PackAction::Install, None)
        );
        assert_eq!(
            installer.installed_state().await.unwrap(),
            custom_state(PackAction::Install, None)
        );
        assert!(matches!(
            installer.profile().await,
            Err(InstallError::NotInstalled)
        ));

        installer.install(&source).await.unwrap();

        assert_eq!(asked(&source), 0);
        assert!(source.slugs.lock().unwrap().is_empty());
        let all = JAVA_BYTES + CLIENT_BYTES;
        assert_eq!(installer.status(), idle(all, all));
        assert!(root.join("shared/minecraft/1.21.1/client.jar").is_file());
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            custom_state(PackAction::Play, None)
        );
        assert!(installer.record().await.unwrap().is_none());
        assert_eq!(
            std::fs::read_dir(&instance).unwrap().count(),
            1,
            "nothing but the instance file goes into the game folder"
        );
        let profile = installer.profile().await.unwrap();
        assert_eq!(profile.main_class, "net.minecraft.client.main.Main");
        assert_eq!(profile.values["version_name"], "1.21.1");
        assert!(profile.values["classpath"].ends_with("client.jar"));

        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert_eq!(installer.status(), idle(0, 0));

        std::fs::remove_file(root.join("shared/minecraft/1.21.1/client.jar")).unwrap();
        assert_eq!(
            installer.installed_state().await.unwrap().action,
            PackAction::Install
        );
        assert!(matches!(
            installer.profile().await,
            Err(InstallError::NotInstalled)
        ));
        installer.install(&source).await.unwrap();
        assert_eq!(
            installer.installed_state().await.unwrap().action,
            PackAction::Play
        );
        assert_eq!(asked(&source), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn custom_instance_with_a_loader_installs_it_and_a_repair_checks_everything() {
        let loader = format!("neoforge-{VERSION}");
        let (installer, site, root, loader_bytes) =
            custom_installer("installer-custom-loader", "1.21.1", Some(&loader)).await;
        let source = pack(&site);

        installer.install(&source).await.unwrap();

        let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes;
        assert_eq!(installer.status(), idle(all, all));
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            custom_state(PackAction::Play, Some(&loader))
        );
        let profile = installer.profile().await.unwrap();
        assert_eq!(
            profile.main_class,
            "cpw.mods.bootstraplauncher.BootstrapLauncher"
        );
        assert_eq!(profile.values["version_name"], loader);

        let requests = site.requests().len();
        installer.repair(&source).await.unwrap();
        let checked = installer.status().progress;
        assert_eq!(checked.done, checked.total);
        assert!(checked.total >= all, "every file was hashed: {checked:?}");
        assert_eq!(site.requests().len(), requests, "nothing was downloaded");
        assert_eq!(asked(&source), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn custom_instance_with_forge_installs_it_beside_neoforge_and_starts_through_its_bootstrap(
    ) {
        let loader = format!("forge-{FORGE_VERSION}");
        let (installer, site, root, _) =
            custom_installer("installer-custom-forge", "1.21.1", Some(&loader)).await;
        let (mut profile, mut version, size) = forge_parts(&site, "1.21.1");
        profile["processors"] = json!([]);
        version["libraries"].as_array_mut().unwrap().truncate(1);
        publish_forge_installer(&site, "1.21.1", &profile, &version);
        let source = pack(&site);

        installer.install(&source).await.unwrap();

        let all = JAVA_BYTES + CLIENT_BYTES + size;
        assert_eq!(installer.status(), idle(all, all));
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            custom_state(PackAction::Play, Some(&loader))
        );
        assert!(root.join("shared/forge/1.21.1-52.1.0.json").is_file());
        assert!(!root.join("shared/neoforge").exists());
        let profile = installer.profile().await.unwrap();
        assert_eq!(
            profile.main_class,
            "net.minecraftforge.bootstrap.ForgeBootstrap"
        );
        assert_eq!(profile.values["version_name"], "1.21.1-forge-52.1.0");
        assert!(profile.values["classpath"].contains("forge-1.21.1-52.1.0-universal.jar"));
        assert_eq!(asked(&source), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn custom_instance_with_fabric_installs_it_without_a_program_and_starts_through_knot() {
        let (installer, site, root, _) =
            custom_installer("installer-custom-fabric", "1.21.1", Some("fabric-0.16.5")).await;
        let meta = fabric::tests::publish(&site, "0.16.5", "1.21.1");
        let source = pack(&site);

        installer.install(&source).await.unwrap();

        let all = JAVA_BYTES + CLIENT_BYTES + meta.size;
        assert_eq!(installer.status(), idle(all, all));
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            custom_state(PackAction::Play, Some("fabric-0.16.5"))
        );
        assert!(root.join("shared/fabric/0.16.5-1.21.1.json").is_file());
        assert!(!root.join("shared/neoforge").exists());
        assert!(site
            .requests()
            .iter()
            .all(|page| !page.ends_with("installer.jar")));
        let profile = installer.profile().await.unwrap();
        assert_eq!(
            profile.main_class,
            "net.fabricmc.loader.impl.launch.knot.KnotClient"
        );
        assert_eq!(
            profile.values["version_name"],
            "fabric-loader-0.16.5-1.21.1"
        );
        assert!(profile
            .jvm_arguments
            .contains(&"-DFabricMcEmu= net.minecraft.client.main.Main ".to_owned()));
        assert!(profile.values["classpath"].contains("fabric-loader-0.16.5.jar"));
        assert!(profile.values["classpath"].contains("intermediary-1.21.1.jar"));

        let requests = site.requests().len();
        installer.repair(&source).await.unwrap();
        let checked = installer.status().progress;
        assert_eq!(checked.done, checked.total);
        assert!(checked.total >= all, "every file was hashed: {checked:?}");
        assert_eq!(site.requests().len(), requests, "nothing was downloaded");

        std::fs::remove_file(
            root.join(
                "shared/libraries/net/fabricmc/fabric-loader/0.16.5/fabric-loader-0.16.5.jar",
            ),
        )
        .unwrap();
        assert_eq!(
            installer.installed_state().await.unwrap().action,
            PackAction::Install
        );
        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert_eq!(installer.status(), idle(meta.size, meta.size));
        let asked_again: Vec<_> = site.requests().split_off(requests);
        assert!(
            asked_again
                .iter()
                .all(|page| page.ends_with("profile/json")
                    || page.ends_with("fabric-loader-0.16.5.jar")),
            "{asked_again:?}"
        );
        assert!(installer.profile().await.is_ok());
        assert_eq!(asked(&source), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn custom_instance_with_quilt_installs_it_beside_fabric_and_starts_through_its_knot() {
        let loader = format!("quilt-{}", fabric::tests::QUILT_VERSION);
        let (installer, site, root, _) =
            custom_installer("installer-custom-quilt", "1.21.1", Some(&loader)).await;
        let meta = fabric::tests::publish_quilt(&site, fabric::tests::QUILT_VERSION, "1.21.1");
        let source = pack(&site);

        installer.install(&source).await.unwrap();

        let all = JAVA_BYTES + CLIENT_BYTES + meta.size;
        assert_eq!(installer.status(), idle(all, all));
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            custom_state(PackAction::Play, Some(&loader))
        );
        assert!(root.join("shared/quilt/0.29.2-1.21.1.json").is_file());
        assert!(!root.join("shared/fabric").exists());
        let profile = installer.profile().await.unwrap();
        assert_eq!(profile.main_class, fabric::tests::QUILT_MAIN_CLASS);
        assert_eq!(profile.values["version_name"], "quilt-loader-0.29.2-1.21.1");
        assert!(profile.values["classpath"].contains("quilt-loader-0.29.2.jar"));
        assert!(profile.values["classpath"].contains("hashed-1.21.1.jar"));
        assert!(profile.values["classpath"].contains("intermediary-1.21.1.jar"));
        assert_eq!(asked(&source), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn fabric_made_for_another_minecraft_version_is_refused_by_name() {
        let (installer, site, root, _) = custom_installer(
            "installer-custom-fabric-mismatch",
            "1.21.1",
            Some("fabric-0.16.5"),
        )
        .await;
        fabric::tests::publish(&site, "0.16.5", "1.21.4");
        site.page(
            "/meta/versions/intermediary/1.21.1",
            &serde_json::to_vec(&json!([])).unwrap(),
        );
        let source = pack(&site);

        let result = installer.install(&source).await;

        assert!(matches!(
            result,
            Err(InstallError::LoaderMismatch { loader, minecraft })
                if loader == "Fabric 0.16.5" && minecraft == "1.21.1"
        ));
        assert_eq!(
            installer.installed_state().await.unwrap().action,
            PackAction::Install
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn fabric_and_quilt_versions_are_listed_from_their_meta_servers() {
        let (installers, site, root, _) = installers("installer-fabric-versions").await;
        site.page(
            "/meta/versions/intermediary/1.21.1",
            &serde_json::to_vec(&json!([{"version": "1.21.1"}])).unwrap(),
        );
        site.page(
            "/quilt-meta/versions/intermediary/1.21.1",
            &serde_json::to_vec(&json!([{"version": "1.21.1"}])).unwrap(),
        );
        site.page(
            "/meta/versions/loader",
            &serde_json::to_vec(&json!([
                {"version": "0.20.0", "stable": false},
                {"version": "0.19.5", "stable": true},
            ]))
            .unwrap(),
        );

        let listed = installers
            .loader_versions(LoaderKind::Fabric, "1.21.1")
            .await
            .unwrap();

        assert_eq!(
            listed,
            [
                LoaderVersion {
                    version: "0.19.5".into(),
                    stable: true
                },
                LoaderVersion {
                    version: "0.20.0".into(),
                    stable: false
                },
            ]
        );
        site.page(
            "/quilt-meta/versions/loader",
            &serde_json::to_vec(&json!([
                {"version": "0.30.2-beta.1"},
                {"version": "0.29.2"},
            ]))
            .unwrap(),
        );
        let listed = installers
            .loader_versions(LoaderKind::Quilt, "1.21.1")
            .await
            .unwrap();
        let names: Vec<_> = listed
            .iter()
            .map(|loader| (loader.version.as_str(), loader.stable))
            .collect();
        assert_eq!(names, [("0.29.2", true), ("0.30.2-beta.1", false)]);
        assert!(installers
            .loader_versions(LoaderKind::Quilt, "1.99")
            .await
            .unwrap()
            .is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn neoforge_and_forge_versions_are_listed_from_their_mavens_for_the_minecraft_version() {
        let (installers, site, root, _) = installers("installer-maven-versions").await;
        site.page(
            "/maven/net/neoforged/neoforge/maven-metadata.xml",
            b"<metadata><versioning><versions><version>21.1.0-beta</version><version>21.1.9</version><version>21.10.64</version><version>26.3.0.94</version><version>21.1.10</version></versions></versioning></metadata>",
        );
        site.page(
            "/maven/net/minecraftforge/forge/maven-metadata.xml",
            b"<metadata><versioning><versions><version>1.21.1-52.1.2</version><version>1.21.10-60.1.18</version><version>1.21.1-52.1.20</version></versions></versioning></metadata>",
        );

        let neoforge = installers
            .loader_versions(LoaderKind::NeoForge, "1.21.1")
            .await
            .unwrap();
        let forge = installers
            .loader_versions(LoaderKind::Forge, "1.21.1")
            .await
            .unwrap();

        let names = |listed: &[LoaderVersion]| -> Vec<(String, bool)> {
            listed
                .iter()
                .map(|loader| (loader.version.clone(), loader.stable))
                .collect()
        };
        assert_eq!(
            names(&neoforge),
            [
                ("21.1.10".to_owned(), true),
                ("21.1.9".to_owned(), true),
                ("21.1.0-beta".to_owned(), false),
            ]
        );
        assert_eq!(
            names(&forge),
            [("52.1.20".to_owned(), true), ("52.1.2".to_owned(), true)]
        );
        assert!(installers
            .loader_versions(LoaderKind::NeoForge, "1.20.1")
            .await
            .unwrap()
            .is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn custom_instance_made_for_a_loader_this_launcher_does_not_install_is_reported() {
        let (installers, site, root, _) = installers("installer-custom-unsupported").await;
        let folder = root.join("instances").join("LiteLoader");
        std::fs::create_dir_all(&folder).unwrap();
        let stored = json!({
            "format": 1,
            "id": "liteloader-by-hand",
            "name": "LiteLoader",
            "channel": "dev",
            "origin": { "source": "custom", "minecraftVersion": "1.21.1", "loader": "liteloader-1.12.2" },
            "createdAt": 1_790_000_000,
        });
        std::fs::write(
            folder.join("instance.json"),
            serde_json::to_vec(&stored).unwrap(),
        )
        .unwrap();
        let instance = Instances::new(&root, Channel::Dev)
            .list()
            .await
            .unwrap()
            .remove(0);
        let installer = installers.new_for(&instance);
        let source = pack(&site);

        let refused = |result: Result<_, InstallError>| matches!(result, Err(InstallError::UnsupportedLoader(name)) if name == "liteloader-1.12.2");
        assert!(refused(installer.install(&source).await.map(|_| ())));
        assert!(refused(installer.pack_state(&source).await.map(|_| ())));
        assert!(refused(installer.profile().await.map(|_| ())));
        assert_eq!(asked(&source), 0);
        assert!(site.requests().is_empty());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn minecraft_versions_are_read_once_and_a_custom_instance_is_made_for_one_of_them() {
        let (installers, site, root, _) = installers("installer-versions").await;
        publish_versions(
            &site,
            &[
                version(&site, "1.21.1", ASSETS),
                version(&site, "1.19", &[]),
                version(&site, "1.18.2", &[]),
            ],
        );
        let manifests = || {
            site.requests()
                .iter()
                .filter(|page| page.as_str() == "/version_manifest_v2.json")
                .count()
        };

        assert_eq!(
            installers.minecraft_versions().await.unwrap(),
            ["1.21.1", "1.19"]
        );
        assert_eq!(
            installers.minecraft_versions().await.unwrap(),
            ["1.21.1", "1.19"]
        );
        assert_eq!(manifests(), 1, "the list is kept for the session");

        assert!(matches!(
            installers.create_custom("Old", "1.18.2", None).await,
            Err(InstallError::UnsupportedVersion(id)) if id == "1.18.2"
        ));
        assert!(matches!(
            installers.create_custom("Typo", "1.21.1.1", None).await,
            Err(InstallError::UnknownVersion(id)) if id == "1.21.1.1"
        ));
        assert!(matches!(
            installers
                .create_custom("LiteLoader", "1.21.1", Some("liteloader-1.12.2"))
                .await,
            Err(InstallError::UnsupportedLoader(_))
        ));
        assert!(std::fs::read_dir(root.join("instances"))
            .map(|folders| folders.count() == 0)
            .unwrap_or(true));

        let made = installers
            .create_custom("Vanilla", "1.21.1", None)
            .await
            .unwrap();
        assert_eq!(
            made.origin,
            Origin::Custom {
                minecraft_version: "1.21.1".into(),
                loader: None,
            }
        );
        assert_eq!(manifests(), 1);
        let _ = std::fs::remove_dir_all(&root);
    }

    /// The installer of an instance of a Modrinth modpack, with a pack file of `mrpack::tests::FILES` for Minecraft 1.21.1 with NeoForge as release `version`.
    pub(crate) async fn pack_file_installer(
        test: &str,
        version: &str,
    ) -> (Installer, Site, PathBuf, u64) {
        let (installers, site, root, loader_bytes) = installers(test).await;
        let origin = Origin::Modrinth {
            project_id: Some("1KVo5zza".into()),
            version_id: Some("packVers".into()),
        };
        let instance = Instances::new(&root, Channel::Dev)
            .create_pack("Fabulously Optimized", origin, None)
            .await
            .unwrap();
        mrpack::tests::write_pack_file(&site, instance.folder(), version);
        (installers.new_for(&instance), site, root, loader_bytes)
    }

    fn pack_file_state(
        action: PackAction,
        installed: Option<&str>,
        latest: Option<&str>,
    ) -> PackState {
        PackState {
            action,
            installed: installed.map(str::to_owned),
            latest: latest.map(str::to_owned),
            kept: false,
            behind: action == PackAction::Update,
            game: Some(ReleaseGame {
                minecraft_version: "1.21.1".into(),
                loader: Some(LoaderKind::NeoForge),
                loader_version: Some("21.1.249".into()),
            }),
        }
    }

    #[tokio::test]
    async fn pack_file_instance_installs_its_release_and_starts_without_asking_anyone() {
        let (installer, site, root, loader_bytes) =
            pack_file_installer("installer-pack-file", "1.0.0").await;
        let source = pack(&site);
        let instance = installer.instance.folder().to_owned();
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            pack_file_state(PackAction::Install, None, Some("1.0.0"))
        );
        assert_eq!(asked(&source), 0);

        let outcome = installer.install(&source).await.unwrap();

        assert_eq!(outcome, InstallOutcome::default());
        let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
        assert_eq!(read("mods/sodium.jar"), b"sodium mod");
        assert_eq!(read("mods/lithium.jar"), b"lithium mod");
        assert_eq!(read("resourcepacks/faithful.zip"), b"textures");
        assert_eq!(read("config/sodium.toml"), b"client settings");
        assert_eq!(read("options.txt"), b"pack options");
        assert!(!instance.join("server.properties").exists());
        assert!(!instance.join("manifest.json").exists());
        assert!(instance.join("pack.mrpack").is_file());
        let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes + mrpack::tests::FILES_BYTES + 15 + 12;
        assert_eq!(installer.status(), idle(all, all));
        let record = pack::record(&instance).await.unwrap().unwrap();
        assert_eq!(record.version, "1.0.0");
        assert_eq!(record.zip_file_id, None);
        assert_eq!(record.loader, "neoforge-21.1.249");
        assert!(record.files.iter().all(|file| file.file_id.is_none()));
        assert!(!record.lacks_details());
        let paths: Vec<_> = record
            .files
            .iter()
            .map(|file| file.file.path.as_str())
            .collect();
        assert_eq!(
            paths,
            [
                "mods/sodium.jar",
                "mods/lithium.jar",
                "resourcepacks/faithful.zip"
            ]
        );
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            pack_file_state(PackAction::Play, Some("1.0.0"), Some("1.0.0"))
        );
        assert_eq!(
            installer.installed_state().await.unwrap().action,
            PackAction::Play
        );
        let profile = installer.profile().await.unwrap();
        assert!(profile.values["classpath"].contains("client.jar"));

        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert!(
            site.requests().split_off(requests).is_empty(),
            "an install of what is installed asks nobody"
        );
        assert_eq!(asked(&source), 0);
        let history = installer.history.entries().await.unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].item.file, "Fabulously Optimized-1.0.0.mrpack");
        assert_eq!(history[0].item.kind, DownloadKind::Modpack);
        assert_eq!(history[0].item.action, DownloadAction::Install);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn newer_pack_file_updates_the_instance_and_keeps_what_the_player_switched_off() {
        let (installer, site, root, _) =
            pack_file_installer("installer-pack-file-update", "1.0.0").await;
        let source = pack(&site);
        let instance = installer.instance.folder().to_owned();
        installer.install(&source).await.unwrap();
        std::fs::rename(
            instance.join("mods/sodium.jar"),
            instance.join("mods/sodium.jar.disabled"),
        )
        .unwrap();
        std::fs::write(instance.join("options.txt"), b"my options").unwrap();
        std::fs::write(instance.join("mods/own.jar"), b"the player's own").unwrap();

        installer.install(&source).await.unwrap();
        assert!(instance.join("mods/sodium.jar.disabled").is_file());
        assert!(!instance.join("mods/sodium.jar").exists());
        let record = pack::record(&instance).await.unwrap().unwrap();
        assert!(record
            .files
            .iter()
            .any(|file| file.file.path == "mods/sodium.jar.disabled"));

        let iris = mrpack::tests::Shipped {
            path: "mods/iris.jar",
            contents: b"iris mod",
            page: "/pack/iris.jar",
        };
        let sodium_two = mrpack::tests::Shipped {
            path: "mods/sodium.jar",
            contents: b"sodium mod two",
            page: "/pack/sodium-two.jar",
        };
        let files = vec![
            mrpack::tests::file_entry(&site, &sodium_two, None),
            mrpack::tests::file_entry(&site, &iris, None),
        ];
        let dependencies = mrpack::tests::dependencies("1.21.1", Some(("neoforge", "21.1.249")));
        let index = mrpack::tests::index_json("1.1.0", dependencies, files);
        let newer = mrpack::tests::pack_file(
            &index,
            &[("overrides/config/sodium.toml", b"newer settings")],
        );
        std::fs::write(instance.join("pack.mrpack"), newer).unwrap();
        assert_eq!(
            installer.installed_state().await.unwrap(),
            pack_file_state(PackAction::Update, Some("1.0.0"), Some("1.1.0"))
        );

        installer.install(&source).await.unwrap();

        let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
        assert_eq!(read("mods/iris.jar"), b"iris mod");
        assert_eq!(
            read("mods/sodium.jar.disabled"),
            b"sodium mod two",
            "the changed file stays switched off"
        );
        assert!(!instance.join("mods/sodium.jar").exists());
        assert_eq!(read("mods/own.jar"), b"the player's own");
        assert_eq!(read("config/sodium.toml"), b"newer settings");
        assert_eq!(read("options.txt"), b"my options");
        assert!(!instance.join("mods/lithium.jar").exists());
        assert!(!instance.join("resourcepacks/faithful.zip").exists());
        let record = pack::record(&instance).await.unwrap().unwrap();
        assert_eq!(record.version, "1.1.0");
        assert_eq!(
            installer.installed_state().await.unwrap(),
            pack_file_state(PackAction::Play, Some("1.1.0"), Some("1.1.0"))
        );
        let history = installer.history.entries().await.unwrap();
        assert_eq!(history[0].item.action, DownloadAction::Update);
        assert_eq!(history[0].item.file, "Fabulously Optimized-1.1.0.mrpack");

        std::fs::remove_file(instance.join("mods/iris.jar")).unwrap();
        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert_eq!(read("mods/iris.jar"), b"iris mod");
        let asked_for: Vec<_> = site.requests().split_off(requests);
        assert_eq!(
            asked_for,
            ["/pack/iris.jar"],
            "the switched-off file is not asked for again"
        );

        installer.repair(&source).await.unwrap();
        assert_eq!(read("mods/sodium.jar"), b"sodium mod two");
        assert!(!instance.join("mods/sodium.jar.disabled").exists());
        assert_eq!(asked(&source), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn pack_file_with_a_wrong_hash_fails_with_the_file_named() {
        let (installer, site, root, _) =
            pack_file_installer("installer-pack-file-mismatch", "1.0.0").await;
        let source = pack(&site);
        site.page("/pack/lithium.jar", b"not the lithium the index names");

        let failed = installer.install(&source).await;

        assert!(
            matches!(&failed, Err(InstallError::Downloads(names)) if names == &["lithium.jar"]),
            "{failed:?}"
        );
        let instance = installer.instance.folder();
        assert_eq!(pack::record(instance).await.unwrap(), None);
        assert!(!instance.join("mods/lithium.jar").exists());
        assert_eq!(
            installer.installed_state().await.unwrap().action,
            PackAction::Install
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn pack_file_that_is_gone_is_reported_unless_its_release_is_installed() {
        let (installer, site, root, _) =
            pack_file_installer("installer-pack-file-gone", "1.0.0").await;
        let source = pack(&site);
        let instance = installer.instance.folder().to_owned();
        let kept = std::fs::read(instance.join("pack.mrpack")).unwrap();
        std::fs::remove_file(instance.join("pack.mrpack")).unwrap();

        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::PackFileGone)
        ));
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            PackState {
                action: PackAction::Install,
                installed: None,
                latest: None,
                kept: false,
                behind: false,
                game: None,
            }
        );
        assert!(matches!(
            installer.profile().await,
            Err(InstallError::NotInstalled)
        ));

        std::fs::write(instance.join("pack.mrpack"), kept).unwrap();
        installer.install(&source).await.unwrap();
        std::fs::remove_file(instance.join("pack.mrpack")).unwrap();

        installer.install(&source).await.unwrap();

        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            pack_file_state(PackAction::Play, Some("1.0.0"), None)
        );
        assert!(installer.profile().await.is_ok());
        std::fs::remove_file(instance.join("mods/lithium.jar")).unwrap();
        assert!(matches!(
            installer.install(&source).await,
            Err(InstallError::PackFileGone)
        ));
        assert!(matches!(
            installer.repair(&source).await,
            Err(InstallError::PackFileGone)
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn pack_file_with_fabric_installs_the_loader_and_starts_through_knot() {
        let (installers, site, root, _) = installers("installer-pack-file-fabric").await;
        fabric::tests::publish(&site, "0.16.5", "1.21.1");
        let origin = Origin::Modrinth {
            project_id: None,
            version_id: None,
        };
        let instance = Instances::new(&root, Channel::Dev)
            .create_pack("Fabric Pack", origin, None)
            .await
            .unwrap();
        let files = vec![mrpack::tests::file_entry(
            &site,
            &mrpack::tests::FILES[0],
            Some(json!({ "client": "optional", "server": "unsupported" })),
        )];
        let dependencies = mrpack::tests::dependencies("1.21.1", Some(("fabric-loader", "0.16.5")));
        let index = mrpack::tests::index_json("2.0.0", dependencies, files);
        std::fs::write(
            instance.folder().join("pack.mrpack"),
            mrpack::tests::pack_file(&index, &[]),
        )
        .unwrap();
        let installer = installers.new_for(&instance);
        let source = pack(&site);

        installer.install(&source).await.unwrap();

        assert!(instance.folder().join("mods/sodium.jar").is_file());
        let state = installer.installed_state().await.unwrap();
        assert_eq!(state.action, PackAction::Play);
        assert_eq!(state.game.unwrap().loader, Some(LoaderKind::Fabric));
        let profile = installer.profile().await.unwrap();
        assert_eq!(
            profile.main_class,
            "net.fabricmc.loader.impl.launch.knot.KnotClient"
        );
        assert_eq!(asked(&source), 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn pack_file_instance_lists_its_files_as_the_packs_and_switches_them_without_a_choice() {
        let (installer, site, root, _) =
            pack_file_installer("installer-pack-file-contents", "1.0.0").await;
        let source = pack(&site);
        let instance = installer.instance.folder().to_owned();
        installer.install(&source).await.unwrap();
        std::fs::write(instance.join("mods/own.jar"), b"the player's own").unwrap();

        let contents = installer
            .contents(&source, &no_site(), &no_site(), false)
            .await
            .unwrap();

        let origins: Vec<_> = contents
            .items
            .iter()
            .map(|item| (item.entry.path.as_str(), item.entry.origin.clone()))
            .collect();
        let of_pack = ContentOrigin::Pack {
            file_id: None,
            project_id: None,
            source: None,
            replaced_by: None,
            matched: None,
        };
        assert_eq!(
            origins,
            [
                ("mods/lithium.jar", of_pack.clone()),
                ("mods/own.jar", ContentOrigin::ByHand),
                ("mods/sodium.jar", of_pack.clone()),
                ("resourcepacks/faithful.zip", of_pack),
            ]
        );
        assert!(!contents.stale);
        assert_eq!(asked(&source), 0, "the app is not asked to place the files");

        installer
            .content_switch("mods/lithium.jar", false)
            .await
            .unwrap();
        assert!(instance.join("mods/lithium.jar.disabled").is_file());
        assert!(!instance.join("added.json").exists());
        installer.install(&source).await.unwrap();
        assert!(instance.join("mods/lithium.jar.disabled").is_file());

        let refused = installer
            .content_remove(&["mods/sodium.jar".to_owned()])
            .await;
        assert!(
            matches!(&refused, Err(InstallError::PackFile(name)) if name == "sodium.jar"),
            "{refused:?}"
        );
        assert!(instance.join("mods/sodium.jar").is_file());
        installer
            .content_remove(&["mods/own.jar".to_owned()])
            .await
            .unwrap();
        assert!(!instance.join("mods/own.jar").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    const PACK_VERSION_ON_MODRINTH: &str = r#"{"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"packVers","project_id":"1KVo5zza","name":"FO 1.0.0","version_number":"1.0.0","changelog":null,"date_published":null,"downloads":1,"version_type":"release","files":[],"dependencies":[]}"#;
    const PACK_PROJECT_ON_MODRINTH: &str = r#"{"id":"1KVo5zza","slug":"fabulously-optimized","project_type":"modpack","title":" FO on Modrinth ","description":"Fast","icon_url":"https://cdn.modrinth.com/data/1KVo5zza/icon.png","categories":[],"gallery":[]}"#;

    #[tokio::test]
    async fn pack_file_is_imported_as_an_instance_named_by_modrinth_or_by_its_index() {
        let (installers, site, root, _) = installers("installer-import").await;
        let picked = root.join("picked");
        let known = mrpack::tests::write_pack_file(&site, &picked, "1.0.0");
        let known_path = picked.join("pack.mrpack");
        let sha1 = Sha1::of(&known).to_string();
        site.page(
            &format!("/version_file/{sha1}?algorithm=sha1"),
            PACK_VERSION_ON_MODRINTH.as_bytes(),
        );
        site.page("/project/1KVo5zza", PACK_PROJECT_ON_MODRINTH.as_bytes());
        let modrinth = Modrinth::at(&site.url("")).unwrap();

        let imported = installers
            .import_pack_file(&known_path, &modrinth, &no_site())
            .await
            .unwrap();

        assert_eq!(imported.name, "FO on Modrinth");
        assert_eq!(
            imported.origin,
            Origin::Modrinth {
                project_id: Some("1KVo5zza".into()),
                version_id: Some("packVers".into()),
            }
        );
        assert_eq!(
            imported.project,
            Some(InstanceProject {
                name: "FO on Modrinth".into(),
                summary: Some("Fast".into()),
                icon_url: Some("https://cdn.modrinth.com/data/1KVo5zza/icon.png".into()),
                url: "https://modrinth.com/modpack/fabulously-optimized".into(),
            })
        );
        assert_eq!(imported.folder(), root.join("instances/FO on Modrinth"));
        assert_eq!(
            std::fs::read(imported.folder().join("pack.mrpack")).unwrap(),
            known
        );
        assert!(known_path.is_file(), "the picked file is left where it was");
        let installer = installers.of(&imported);
        assert_eq!(
            installer.installed_state().await.unwrap(),
            pack_file_state(PackAction::Install, None, Some("1.0.0"))
        );

        let own = mrpack::tests::pack_file(
            &mrpack::tests::index_json("0.1", mrpack::tests::dependencies("1.21.1", None), vec![]),
            &[],
        );
        let own_path = picked.join("own.mrpack");
        std::fs::write(&own_path, own).unwrap();
        let unknown = installers
            .import_pack_file(&own_path, &modrinth, &no_site())
            .await
            .unwrap();
        assert_eq!(unknown.name, "Fabulously Optimized");
        assert_eq!(
            unknown.origin,
            Origin::Modrinth {
                project_id: None,
                version_id: None,
            }
        );
        assert_eq!(unknown.project, None);
        assert_eq!(
            unknown.folder(),
            root.join("instances/Fabulously Optimized")
        );

        let folders = || std::fs::read_dir(root.join("instances")).unwrap().count();
        assert_eq!(folders(), 2);
        let text = picked.join("notes.txt");
        std::fs::write(&text, b"not a pack").unwrap();
        assert!(matches!(
            installers
                .import_pack_file(&text, &modrinth, &no_site())
                .await,
            Err(InstallError::NotAPack)
        ));
        let unsafe_loader = mrpack::tests::pack_file(
            &mrpack::tests::index_json(
                "1",
                mrpack::tests::dependencies("1.21.1", Some(("quilt-loader", "../0.29.2"))),
                vec![],
            ),
            &[],
        );
        let unsafe_path = picked.join("unsafe.mrpack");
        std::fs::write(&unsafe_path, unsafe_loader).unwrap();
        assert!(matches!(
            installers
                .import_pack_file(&unsafe_path, &modrinth, &no_site())
                .await,
            Err(InstallError::UnsupportedLoader(id)) if id == "quilt-../0.29.2"
        ));
        let unreachable = Modrinth::at("http://127.0.0.1:1").unwrap();
        assert!(matches!(
            installers
                .import_pack_file(&known_path, &unreachable, &no_site())
                .await,
            Err(InstallError::ContentSite(_))
        ));
        assert_eq!(folders(), 2, "a refused import makes no instance");
        let _ = std::fs::remove_dir_all(&root);
    }

    /// A CurseForge pack zip of `files` as release `version`, as a zip of `pack::tests::publish_pack` lists them, written into `folder` under the name the instance keeps it by.
    fn write_pack_zip(folder: &Path, version: &str, files: &[Listed]) -> Vec<u8> {
        let mut manifest =
            pack::tests::manifest_of("1.21.1", &format!("neoforge-{VERSION}"), files);
        manifest["version"] = json!(version);
        let zip = pack::tests::zip_of(&manifest, OVERRIDES);
        std::fs::create_dir_all(folder).unwrap();
        std::fs::write(folder.join("pack.zip"), &zip).unwrap();
        zip
    }

    /// The installer of an instance of a CurseForge modpack that is not the app's, with a pack zip of `files` as release `version`, and the app that resolves them.
    async fn curseforge_pack_installer(
        test: &str,
        version: &str,
        files: &[Listed],
    ) -> (Installer, FakeSource, Site, PathBuf) {
        let (installers, site, root, _) = installers(test).await;
        let source = publish_pack(
            &site,
            "1.21.1",
            &format!("neoforge-{VERSION}"),
            files,
            OVERRIDES,
        );
        let origin = Origin::Curseforge {
            project_id: Some("995001".into()),
            file_id: Some("9010443".into()),
        };
        let instance = Instances::new(&root, Channel::Dev)
            .create_pack("Createrington Pack", origin, None)
            .await
            .unwrap();
        write_pack_zip(instance.folder(), version, files);
        (installers.new_for(&instance), source, site, root)
    }

    #[tokio::test]
    async fn the_newest_version_of_a_pack_is_asked_for_once_a_minute_per_game() {
        let (installers, site, root, _) =
            installers_remembering("installer-cf-pack-newest-kept", LATEST_FRESH_FOR).await;
        let source = publish_pack(
            &site,
            "1.21.1",
            &format!("neoforge-{VERSION}"),
            &MODS,
            OVERRIDES,
        );
        let origin = Origin::Curseforge {
            project_id: Some("995001".into()),
            file_id: Some("9010443".into()),
        };
        let instance = Instances::new(&root, Channel::Dev)
            .create_pack("Createrington Pack", origin, None)
            .await
            .unwrap();
        let zip = write_pack_zip(instance.folder(), "2.0.0", &MODS);
        let installer = installers.new_for(&instance);
        site.page("/packs/old.zip", &zip);
        *source.versions.lock().unwrap() = vec![PackFile {
            project_id: 995001,
            file_id: 9_010_443,
            file_name: "pack-2.0.0.zip".into(),
            size: zip.len() as u64,
            sha1: Sha1::of(&zip).to_string(),
            folder: PackFolder::Mods,
            source: Some(PackFileSource::Curseforge),
            url: Some(site.url("/packs/old.zip")),
            page_url: None,
            project: None,
        }];
        let game = GameVersion::parse("1.21.1", Some(&format!("neoforge-{VERSION}"))).unwrap();
        let asked = || source.asked.load(std::sync::atomic::Ordering::SeqCst);

        let versions = installers
            .instance_pack_versions(&instance, &source, ContentPage::default())
            .await
            .unwrap();
        assert_eq!(versions.newest.as_deref(), Some("9010443"));
        assert_eq!(asked(), 1, "the first page names the newest version itself");
        let newest = installer.newest_pack_version(&source, &game).await.unwrap();
        assert_eq!(newest.map(|file| file.id), Some("9010443".to_owned()));
        assert_eq!(asked(), 1, "what the page said is kept for the next check");

        let other_game =
            GameVersion::parse("1.20.1", Some(&format!("neoforge-{VERSION}"))).unwrap();
        source.slow.store(true, std::sync::atomic::Ordering::SeqCst);
        let (first, second) = tokio::join!(
            installer.newest_pack_version(&source, &other_game),
            installer.newest_pack_version(&source, &other_game)
        );
        source
            .slow
            .store(false, std::sync::atomic::Ordering::SeqCst);
        assert_eq!(first.unwrap(), None, "nothing fits the other game");
        assert_eq!(second.unwrap(), None);
        assert_eq!(asked(), 2, "two askers at once share one listing");
        installer
            .newest_pack_version(&source, &other_game)
            .await
            .unwrap();
        assert_eq!(asked(), 2, "an answer that nothing fits is kept too");
    }

    #[tokio::test]
    async fn curseforge_pack_instance_follows_the_newest_file_the_app_lists_and_keeps_the_players_files(
    ) {
        let (installer, source, site, root) =
            curseforge_pack_installer("installer-cf-pack-update", "2.0.0", &MODS).await;
        publish_versions(
            &site,
            &[
                version(&site, "1.21.1", ASSETS),
                version(&site, "1.19", &[]),
            ],
        );
        let folder = installer.instance.folder().to_owned();
        installer.install(&source).await.unwrap();
        std::fs::write(folder.join("mods/own.jar"), b"the player's own").unwrap();
        let old = std::fs::read(folder.join("pack.zip")).unwrap();
        let fewer = [
            Listed::new(11, "create.jar", b"create mod"),
            Listed {
                folder: PackFolder::Shaderpacks,
                ..Listed::new(14, "shader.zip", b"shader")
            },
        ];
        let newer = write_pack_zip(&root.join("newer"), "2.1.0", &fewer);
        site.page("/packs/old.zip", &old);
        site.page("/packs/newer.zip", &newer);
        let listed = |file_id: u64, name: &str, page: &str, zip: &[u8]| PackFile {
            project_id: 995001,
            file_id,
            file_name: name.to_owned(),
            size: zip.len() as u64,
            sha1: Sha1::of(zip).to_string(),
            folder: PackFolder::Mods,
            source: Some(PackFileSource::Curseforge),
            url: Some(site.url(page)),
            page_url: None,
            project: None,
        };
        *source.versions.lock().unwrap() = vec![
            listed(9_010_500, "pack-2.1.0.zip", "/packs/newer.zip", &newer),
            listed(9_010_443, "pack-2.0.0.zip", "/packs/old.zip", &old),
        ];
        let expected = |action: PackAction, installed: &str, behind: bool| PackState {
            action,
            installed: Some(installed.into()),
            latest: Some("pack-2.1.0.zip".into()),
            kept: false,
            behind,
            game: Some(ReleaseGame {
                minecraft_version: "1.21.1".into(),
                loader: Some(LoaderKind::NeoForge),
                loader_version: Some("21.1.249".into()),
            }),
        };
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            expected(PackAction::Play, "2.0.0", true)
        );
        let read = |path: &str| std::fs::read(folder.join(path)).unwrap();

        installer.install(&source).await.unwrap();

        assert_eq!(
            read("pack.zip"),
            old,
            "an install keeps the version the instance holds"
        );
        assert!(folder.join("resourcepacks/faithful.zip").is_file());

        installer.install_newest(&source).await.unwrap();

        assert_eq!(read("mods/create.jar"), b"create mod");
        assert_eq!(read("shaderpacks/shader.zip"), b"shader");
        assert_eq!(read("mods/own.jar"), b"the player's own");
        assert!(!folder.join("resourcepacks/faithful.zip").exists());
        assert!(!folder.join("mods/optional.jar.disabled").exists());
        assert_eq!(read("pack.zip"), newer, "the zip is the newest file's");
        let record = pack::record(&folder).await.unwrap().unwrap();
        assert_eq!(record.version, "2.1.0");
        assert_eq!(pack::tests::file_ids(&record), [11, 14]);
        let found = installer
            .instances
            .find(&installer.instance.id)
            .await
            .unwrap();
        assert_eq!(
            found.origin,
            Origin::Curseforge {
                project_id: Some("995001".into()),
                file_id: Some("9010500".into()),
            }
        );
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            expected(PackAction::Play, "2.1.0", false)
        );

        installer.install_release(&source, "9010443").await.unwrap();

        assert_eq!(read("resourcepacks/faithful.zip"), b"textures");
        assert_eq!(read("mods/own.jar"), b"the player's own");
        let record = pack::record(&folder).await.unwrap().unwrap();
        assert_eq!(record.version, "2.0.0");
        assert!(record.kept);
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            expected(PackAction::Play, "2.0.0", true)
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn curseforge_pack_zip_instance_installs_its_files_through_the_app_and_starts() {
        let (installer, source, site, root) =
            curseforge_pack_installer("installer-cf-pack", "2.0.0", &MODS).await;
        let folder = installer.instance.folder().to_owned();
        let expected = |action: PackAction, installed: Option<&str>| PackState {
            action,
            installed: installed.map(str::to_owned),
            latest: Some("2.0.0".into()),
            kept: false,
            behind: false,
            game: Some(ReleaseGame {
                minecraft_version: "1.21.1".into(),
                loader: Some(LoaderKind::NeoForge),
                loader_version: Some("21.1.249".into()),
            }),
        };
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            expected(PackAction::Install, None)
        );
        assert_eq!(asked(&source), 0, "the state needs nobody");

        let outcome = installer.install(&source).await.unwrap();

        assert_eq!(outcome, InstallOutcome::default());
        let read = |path: &str| std::fs::read(folder.join(path)).unwrap();
        assert_eq!(read("mods/create.jar"), b"create mod");
        assert!(folder.join("mods/optional.jar.disabled").is_file());
        assert_eq!(read("resourcepacks/faithful.zip"), b"textures");
        assert_eq!(read("shaderpacks/shader.zip"), b"shader");
        assert_eq!(read("config/create.toml"), b"pack settings");
        assert!(
            folder.join("manifest.json").is_file(),
            "the pack's menus read the manifest from the game folder"
        );
        assert!(folder.join("pack.zip").is_file(), "the zip stays");
        let record = pack::record(&folder).await.unwrap().unwrap();
        assert_eq!(record.version, "2.0.0");
        assert_eq!(record.zip_file_id, None);
        assert_eq!(record.loader, format!("neoforge-{VERSION}"));
        assert_eq!(pack::tests::file_ids(&record), [11, 12, 13, 14]);
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            expected(PackAction::Play, Some("2.0.0"))
        );
        assert!(
            source.slugs.lock().unwrap().is_empty(),
            "the app's pack endpoints are for its own packs"
        );
        assert_eq!(
            asked(&source),
            2,
            "the files in one question, their projects in another"
        );
        assert!(installer.profile().await.is_ok());

        installer.install(&source).await.unwrap();
        assert_eq!(asked(&source), 2, "a complete release asks nothing again");
        assert!(site
            .requests()
            .iter()
            .all(|request| !request.contains("/version_files")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn curseforge_pack_zip_stops_before_a_blocked_file_and_names_its_page_and_folder() {
        let files = [
            Listed::new(11, "create.jar", b"create mod"),
            Listed {
                served: false,
                ..Listed::new(21, "blocked.jar", b"blocked mod")
            },
        ];
        let (installer, source, _, root) =
            curseforge_pack_installer("installer-cf-pack-manual", "1.0.0", &files).await;
        let folder = installer.instance.folder().to_owned();

        let held = installer.install(&source).await;

        let Err(InstallError::ManualFiles(manual)) = &held else {
            panic!("{held:?}");
        };
        assert_eq!(manual.len(), 1);
        assert_eq!(manual[0].name, "blocked.jar");
        assert_eq!(
            manual[0].page_url.as_deref(),
            Some("https://www.curseforge.com/files/21")
        );
        assert_eq!(manual[0].folder, PackFolder::Mods);
        assert!(folder.join("pack.new/mods/create.jar").is_file());
        assert_eq!(pack::record(&folder).await.unwrap(), None);

        std::fs::create_dir_all(folder.join("mods")).unwrap();
        std::fs::write(folder.join("mods/blocked.jar"), b"blocked mod").unwrap();
        installer.install(&source).await.unwrap();

        assert_eq!(
            std::fs::read(folder.join("mods/create.jar")).unwrap(),
            b"create mod"
        );
        let record = pack::record(&folder).await.unwrap().unwrap();
        assert_eq!(pack::tests::file_ids(&record), [11, 21]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn curseforge_pack_zip_that_lists_a_file_nobody_places_names_it_and_installs_nothing() {
        let (installers, site, root, _) = installers("installer-cf-pack-gone").await;
        let served = [Listed::new(11, "create.jar", b"create mod")];
        let source = publish_pack(
            &site,
            "1.21.1",
            &format!("neoforge-{VERSION}"),
            &served,
            OVERRIDES,
        );
        let origin = Origin::Curseforge {
            project_id: None,
            file_id: None,
        };
        let instance = Instances::new(&root, Channel::Dev)
            .create_pack("Old Export", origin, None)
            .await
            .unwrap();
        let listed = [
            served[0],
            Listed::new(99, "gone.jar", b"removed from curseforge"),
            Listed {
                required: false,
                ..Listed::new(98, "gone-optional.jar", b"removed too")
            },
        ];
        write_pack_zip(instance.folder(), "1.0.0", &listed);
        let installer = installers.new_for(&instance);

        let refused = installer.install(&source).await;

        assert!(
            matches!(&refused, Err(InstallError::PackFilesUnresolved(ids)) if ids == &["file 99"]),
            "{refused:?}"
        );
        assert!(!instance.folder().join("mods").exists());
        assert_eq!(pack::record(instance.folder()).await.unwrap(), None);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn file_curseforge_blocks_comes_from_modrinth_when_it_has_the_same_bytes() {
        let files = [
            Listed::new(11, "create.jar", b"create mod"),
            Listed {
                served: false,
                ..Listed::new(21, "blocked.jar", b"blocked mod")
            },
        ];
        let (installer, source, site, root) =
            curseforge_pack_installer("installer-cf-pack-mirror", "1.0.0", &files).await;
        let folder = installer.instance.folder().to_owned();
        let sha1 = Sha1::of(b"blocked mod").to_string();
        site.page("/mirror/blocked.jar", b"blocked mod");
        site.page(
            "/version_files",
            format!(
                r#"{{"{sha1}":{{"id":"mirrorV1","project_id":"mirrorP1","name":"Blocked 1.0","version_number":"1.0","version_type":"release","game_versions":["1.21.1"],"loaders":["neoforge"],"files":[{{"hashes":{{"sha1":"{sha1}"}},"url":"{}","filename":"blocked.jar","primary":true,"size":11}}],"dependencies":[]}}}}"#,
                site.url("/mirror/blocked.jar")
            )
            .as_bytes(),
        );
        site.page(
            "/search",
            br#"{"hits":[{"project_id":"mirrorP1","project_type":"mod","slug":"blocked","author":"someone","title":"Blocked","description":"","categories":["neoforge"],"downloads":1,"icon_url":null}],"offset":0,"limit":1,"total_hits":1}"#,
        );

        installer.install(&source).await.unwrap();

        assert_eq!(
            std::fs::read(folder.join("mods/blocked.jar")).unwrap(),
            b"blocked mod"
        );
        let record = pack::record(&folder).await.unwrap().unwrap();
        let blocked = record
            .files
            .iter()
            .find(|file| file.file_id == Some(21))
            .unwrap();
        assert_eq!(blocked.source, Some(PackFileSource::Modrinth));
        assert!(site
            .requests()
            .iter()
            .any(|request| request.starts_with("/version_files")));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn curseforge_pack_zip_is_imported_as_an_instance_named_by_curseforge_or_by_its_manifest()
    {
        let (installers, site, root, _) = installers("installer-cf-import").await;
        let picked = root.join("picked");
        let zip = write_pack_zip(&picked, "1.3.3", &MODS);
        let zip_path = picked.join("pack.zip");
        let modrinth = Modrinth::at(&site.url("")).unwrap();
        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("995001", "cr-pack", ContentKind::Modpack)
            .file(
                &site,
                "995001",
                "9010443",
                "cr-pack-1.3.3.zip",
                Some(&zip),
                &[],
            );

        let preview = installers.peek_pack_file(&zip_path).await.unwrap();
        assert_eq!(
            preview,
            PackFilePreview {
                site: ProjectSource::Curseforge,
                name: "Createrington".into(),
                version: "1.3.3".into(),
                game: ReleaseGame {
                    minecraft_version: "1.21.1".into(),
                    loader: Some(LoaderKind::NeoForge),
                    loader_version: Some("21.1.249".into()),
                },
                files: MODS.len(),
            }
        );

        let imported = installers
            .import_pack_file(&zip_path, &modrinth, &curseforge)
            .await
            .unwrap();

        assert_eq!(imported.name, "Project cr-pack");
        assert_eq!(
            imported.origin,
            Origin::Curseforge {
                project_id: Some("995001".into()),
                file_id: Some("9010443".into()),
            }
        );
        assert_eq!(
            imported
                .project
                .as_ref()
                .map(|project| project.url.as_str()),
            Some("https://site.example/cr-pack")
        );
        assert_eq!(
            std::fs::read(imported.folder().join("pack.zip")).unwrap(),
            zip
        );
        assert!(zip_path.is_file(), "the picked file is left where it was");
        assert_eq!(
            curseforge.asked(),
            ["identify 1"],
            "the zip is told apart by its hashes alone"
        );

        let unknown = installers
            .import_pack_file(&zip_path, &modrinth, &no_site())
            .await
            .unwrap();
        assert_eq!(unknown.name, "Createrington");
        assert_eq!(
            unknown.origin,
            Origin::Curseforge {
                project_id: None,
                file_id: None,
            }
        );
        assert_eq!(unknown.project, None);
        let folders = || std::fs::read_dir(root.join("instances")).unwrap().count();
        assert_eq!(folders(), 2);

        let down = FakeContent::new(ProjectSource::Curseforge).down();
        assert!(matches!(
            installers
                .import_pack_file(&zip_path, &modrinth, &down)
                .await,
            Err(InstallError::ContentSite(_))
        ));
        assert_eq!(folders(), 2, "a refused import makes no instance");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn curseforge_pack_version_is_added_from_its_zip_or_refused_when_its_author_blocks_it() {
        let (installers, site, root, _) = installers("installer-cf-add").await;
        publish_versions(
            &site,
            &[
                version(&site, "1.21.1", ASSETS),
                version(&site, "1.19", &[]),
            ],
        );
        let zip = write_pack_zip(&root.join("published"), "1.3.3", &MODS);
        let curseforge = FakeContent::new(ProjectSource::Curseforge)
            .project("995001", "cr-pack", ContentKind::Modpack)
            .file(
                &site,
                "995001",
                "9010443",
                "cr-pack-1.3.3.zip",
                Some(&zip),
                &[],
            )
            .file(&site, "995001", "9010444", "cr-pack-1.3.4.zip", None, &[]);

        let added = installers
            .add_pack_version(&curseforge, "9010443")
            .await
            .unwrap();

        assert_eq!(added.name, "Project cr-pack");
        assert_eq!(
            added.origin,
            Origin::Curseforge {
                project_id: Some("995001".into()),
                file_id: Some("9010443".into()),
            }
        );
        assert_eq!(std::fs::read(added.folder().join("pack.zip")).unwrap(), zip);
        assert!(!added.folder().join("pack.adding").exists());
        assert_eq!(
            installers
                .of(&added)
                .installed_state()
                .await
                .unwrap()
                .latest,
            Some("1.3.3".into())
        );

        let blocked = installers.add_pack_version(&curseforge, "9010444").await;
        assert!(
            matches!(&blocked, Err(InstallError::ContentManual { name, .. }) if name == "cr-pack-1.3.4.zip"),
            "{blocked:?}"
        );
        assert_eq!(
            std::fs::read_dir(root.join("instances")).unwrap().count(),
            1,
            "a zip the launcher cannot download makes no instance"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn pack_file_of_an_added_version_is_a_run_of_the_new_instance_and_can_be_cancelled() {
        let (installers, site, root, _) = installers("installer-add-pack-run").await;
        publish_versions(
            &site,
            &[
                version(&site, "1.21.1", ASSETS),
                version(&site, "1.19", &[]),
            ],
        );
        let picked = root.join("picked");
        let pack = mrpack::tests::write_pack_file(&site, &picked, "1.0.0");
        site.page("/files/fo.mrpack", &pack);
        let fitting = pack_version_on_modrinth(&site, "packVers", "neoforge", "1.21.1", &pack);
        site.page("/search", PACK_SEARCH_ON_MODRINTH.as_bytes());
        site.page("/project/1KVo5zza", PACK_PROJECT_ON_MODRINTH.as_bytes());
        site.page("/version/packVers", &serde_json::to_vec(&fitting).unwrap());
        let modrinth = Modrinth::at(&site.url("")).unwrap();
        installers
            .search_packs(
                &modrinth,
                "fab",
                ContentFilters::default(),
                ContentPage::default(),
            )
            .await
            .unwrap();
        let folders = || {
            std::fs::read_dir(root.join("instances"))
                .map(|entries| entries.count())
                .unwrap_or(0)
        };
        let history = || async { installers.history().entries().await.unwrap().len() };

        let before = folders();
        site.hold("/files/fo.mrpack");
        let (result, seen) =
            tokio::join!(installers.add_pack_version(&modrinth, "packVers"), async {
                until(|| {
                    installers
                        .running()
                        .first()
                        .is_some_and(|run| run.status.progress.total > 0)
                })
                .await;
                let run = installers.running().remove(0);
                assert!(installers.cancel(&run.instance));
                site.release("/files/fo.mrpack");
                run
            });

        assert!(matches!(result, Err(InstallError::Cancelled)), "{result:?}");
        assert_eq!(seen.item.kind, DownloadKind::Modpack);
        assert_eq!(seen.item.action, DownloadAction::Install);
        assert_eq!(seen.item.name, "Fabulously Optimized");
        assert_eq!(seen.item.file, "fo.mrpack");
        assert_eq!(seen.more, 0);
        assert_eq!(seen.status.step, Some(Step::Pack));
        assert!(seen.status.cancellable);
        assert_eq!(seen.status.progress.total, pack.len() as u64);
        assert_eq!(folders(), before, "a cancelled add leaves no instance");
        assert!(installers.running().is_empty());
        assert!(!root.join("cache/packs").exists());
        assert_eq!(history().await, 0, "the pack file run is not recorded");

        site.hold("/files/fo.mrpack");
        tokio::select! {
            biased;
            () = until(|| !installers.running().is_empty()) => {}
            _ = installers.add_pack_version(&modrinth, "packVers") => {
                panic!("the add must still be under way")
            }
        }
        site.release("/files/fo.mrpack");
        assert_eq!(folders(), before + 1, "the abandoned add left its folder");
        let left = std::fs::read_dir(root.join("instances"))
            .unwrap()
            .flatten()
            .map(|entry| entry.path())
            .find(|folder| folder.join("pack.adding").is_file())
            .expect("the abandoned instance is marked");
        let fresh = Installers::with(
            Layout::new(&root),
            Instances::new(&root, Channel::Dev),
            Downloader::for_tests(),
            Mojang::default(),
            LoaderSources::default(),
            ProjectCache::in_memory().unwrap(),
            DownloadHistory::in_memory().unwrap(),
            test_sites(),
        );
        assert!(
            !left.exists(),
            "the next start removes the abandoned instance"
        );
        assert_eq!(folders(), before);
        assert!(fresh
            .instances
            .list()
            .await
            .unwrap()
            .iter()
            .all(|instance| !matches!(instance.origin, Origin::Modrinth { .. })));

        let not_a_pack = b"not a pack";
        site.page("/files/fo.mrpack", not_a_pack);
        let wrong = pack_version_on_modrinth(&site, "notPack0", "neoforge", "1.21.1", not_a_pack);
        site.page("/version/notPack0", &serde_json::to_vec(&wrong).unwrap());
        let result = installers.add_pack_version(&modrinth, "notPack0").await;

        assert!(matches!(result, Err(InstallError::NotAPack)), "{result:?}");
        assert_eq!(
            folders(),
            before,
            "a file that is no pack leaves no instance"
        );
        assert_eq!(history().await, 0);

        site.page("/files/fo.mrpack", &pack);
        let added = installers
            .add_pack_version(&modrinth, "packVers")
            .await
            .unwrap();

        assert_eq!(folders(), before + 1);
        assert_eq!(
            std::fs::read(added.folder().join("pack.mrpack")).unwrap(),
            pack
        );
        assert!(installers.running().is_empty());
        assert!(!added.folder().join("pack.adding").exists());
        assert_eq!(history().await, 0);
        let _ = std::fs::remove_dir_all(&root);
    }

    const PACK_SEARCH_ON_MODRINTH: &str = r#"{"hits":[
        {"project_id":"1KVo5zza","project_type":"modpack","slug":"fabulously-optimized","author":"robotkoer","title":"Fabulously Optimized","description":"Fast","categories":["fabric","optimization"],"downloads":5,"icon_url":null},
        {"project_id":"AANobbMI","project_type":"mod","slug":"sodium","author":"jellysquid3","title":"Sodium","description":"","categories":[],"downloads":1,"icon_url":null}
    ],"offset":0,"limit":20,"total_hits":2}"#;

    fn pack_version_on_modrinth(
        site: &Site,
        id: &str,
        loader: &str,
        minecraft: &str,
        pack: &[u8],
    ) -> serde_json::Value {
        pack_version_at(site, id, loader, minecraft, "/files/fo.mrpack", pack)
    }

    /// A Modrinth version of the pack project whose file is `pack`, served at `page`.
    fn pack_version_at(
        site: &Site,
        id: &str,
        loader: &str,
        minecraft: &str,
        page: &str,
        pack: &[u8],
    ) -> serde_json::Value {
        let name = page.rsplit('/').next().unwrap();
        json!({
            "game_versions": [minecraft], "loaders": [loader], "id": id, "project_id": "1KVo5zza",
            "name": format!("FO {id}"), "version_number": id, "changelog": null, "date_published": null,
            "downloads": 1, "version_type": "release",
            "files": [{"hashes": {"sha1": Sha1::of(pack).to_string()}, "url": site.url(page), "filename": name, "primary": true, "size": pack.len()}],
            "dependencies": []
        })
    }

    #[tokio::test]
    async fn pack_file_instance_follows_the_newest_version_on_modrinth_and_keeps_the_players_files()
    {
        let (installer, site, root, _) =
            pack_file_installer("installer-pack-file-newest", "1.0.0").await;
        publish_versions(
            &site,
            &[
                version(&site, "1.21.1", ASSETS),
                version(&site, "1.19", &[]),
            ],
        );
        let source = pack(&site);
        let instance = installer.instance.folder().to_owned();
        let old = std::fs::read(instance.join("pack.mrpack")).unwrap();
        let iris = mrpack::tests::Shipped {
            path: "mods/iris.jar",
            contents: b"iris mod",
            page: "/pack/iris.jar",
        };
        let files = vec![
            mrpack::tests::file_entry(&site, &mrpack::tests::FILES[0], None),
            mrpack::tests::file_entry(&site, &iris, None),
        ];
        let dependencies = || mrpack::tests::dependencies("1.21.1", Some(("neoforge", "21.1.249")));
        let newer = mrpack::tests::pack_file(
            &mrpack::tests::index_json("1.1.0", dependencies(), files),
            &[("overrides/config/sodium.toml", b"newer settings")],
        );
        site.page("/files/fo.mrpack", &old);
        site.page("/files/fo-new.mrpack", &newer);
        let fabric = pack_version_at(
            &site,
            "fabVers0",
            "fabric",
            "1.21.1",
            "/files/fo-new.mrpack",
            &newer,
        );
        let newest = pack_version_at(
            &site,
            "newVers0",
            "neoforge",
            "1.21.1",
            "/files/fo-new.mrpack",
            &newer,
        );
        let held = pack_version_on_modrinth(&site, "packVers", "neoforge", "1.21.1", &old);
        site.page("/project/1KVo5zza", PACK_PROJECT_ON_MODRINTH.as_bytes());
        site.page(
            "/project/1KVo5zza/version",
            &serde_json::to_vec(&json!([fabric, newest, held])).unwrap(),
        );
        site.page("/version/newVers0", &serde_json::to_vec(&newest).unwrap());
        site.page("/version/packVers", &serde_json::to_vec(&held).unwrap());
        let expected = |action: PackAction, installed: &str, behind: bool| PackState {
            behind,
            ..pack_file_state(action, Some(installed), Some("newVers0"))
        };

        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            pack_file_state(PackAction::Install, None, Some("1.0.0")),
            "the version the instance was made with is installed first"
        );
        installer.install(&source).await.unwrap();
        let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
        assert_eq!(read("mods/lithium.jar"), b"lithium mod");
        std::fs::write(instance.join("mods/own.jar"), b"the player's own").unwrap();
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            expected(PackAction::Play, "1.0.0", true),
            "the Fabric version is not for this instance, the NeoForge one is the newer version"
        );
        let requests = site.requests().len();

        installer.install(&source).await.unwrap();

        assert_eq!(
            site.requests().len(),
            requests,
            "an install asks nobody and keeps the version the instance holds"
        );
        assert_eq!(read("mods/lithium.jar"), b"lithium mod");
        assert_eq!(read("pack.mrpack"), old);

        installer.install_newest(&source).await.unwrap();

        assert_eq!(read("mods/iris.jar"), b"iris mod");
        assert_eq!(read("mods/sodium.jar"), b"sodium mod");
        assert_eq!(read("mods/own.jar"), b"the player's own");
        assert_eq!(read("config/sodium.toml"), b"newer settings");
        assert_eq!(read("options.txt"), b"pack options");
        assert!(!instance.join("mods/lithium.jar").exists());
        assert!(!instance.join("resourcepacks/faithful.zip").exists());
        assert_eq!(
            read("pack.mrpack"),
            newer,
            "the pack file is the newest version's"
        );
        let record = pack::record(&instance).await.unwrap().unwrap();
        assert_eq!(record.version, "1.1.0");
        assert!(!record.kept);
        let held_now = |id: &str| Origin::Modrinth {
            project_id: Some("1KVo5zza".into()),
            version_id: Some(id.into()),
        };
        let found = installer
            .instances
            .find(&installer.instance.id)
            .await
            .unwrap();
        assert_eq!(found.origin, held_now("newVers0"));
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            expected(PackAction::Play, "1.1.0", false)
        );
        let history = installer.history.entries().await.unwrap();
        assert_eq!(history[0].item.action, DownloadAction::Update);
        assert_eq!(history[0].item.file, "fo-new.mrpack");

        installer
            .install_release(&source, "packVers")
            .await
            .unwrap();

        assert_eq!(read("mods/lithium.jar"), b"lithium mod");
        assert!(!instance.join("mods/iris.jar").exists());
        assert_eq!(read("mods/own.jar"), b"the player's own");
        assert_eq!(read("pack.mrpack"), old);
        let record = pack::record(&instance).await.unwrap().unwrap();
        assert_eq!(record.version, "1.0.0");
        assert!(record.kept, "a version picked over the newest is kept");
        let found = installer
            .instances
            .find(&installer.instance.id)
            .await
            .unwrap();
        assert_eq!(found.origin, held_now("packVers"));
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            expected(PackAction::Play, "1.0.0", true)
        );
        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert!(
            !site
                .requests()
                .split_off(requests)
                .contains(&"/files/fo-new.mrpack".to_owned()),
            "a kept release is not updated"
        );
        assert_eq!(
            pack::record(&instance).await.unwrap().unwrap().version,
            "1.0.0"
        );

        installer.install_newest(&source).await.unwrap();

        let record = pack::record(&instance).await.unwrap().unwrap();
        assert_eq!(record.version, "1.1.0");
        assert!(!record.kept);
        assert_eq!(
            installer.pack_state(&source).await.unwrap(),
            expected(PackAction::Play, "1.1.0", false)
        );
        assert!(matches!(
            installer.install_release(&source, "notPack0").await,
            Err(InstallError::ContentNotFound(ProjectSource::Modrinth))
        ));

        let same_files = vec![
            mrpack::tests::file_entry(&site, &mrpack::tests::FILES[0], None),
            mrpack::tests::file_entry(&site, &mrpack::tests::FILES[1], None),
        ];
        let same = mrpack::tests::pack_file(
            &mrpack::tests::index_json("1.1.0", dependencies(), same_files),
            &[],
        );
        site.page("/files/fo-same.mrpack", &same);
        let same_version = pack_version_at(
            &site,
            "sameVers",
            "neoforge",
            "1.21.1",
            "/files/fo-same.mrpack",
            &same,
        );
        site.page(
            "/version/sameVers",
            &serde_json::to_vec(&same_version).unwrap(),
        );
        installer
            .install_release(&source, "sameVers")
            .await
            .unwrap();
        assert_eq!(
            read("mods/lithium.jar"),
            b"lithium mod",
            "a swapped pack is installed although it names the same version"
        );
        assert!(!instance.join("mods/iris.jar").exists());
        let record = pack::record(&instance).await.unwrap().unwrap();
        assert_eq!(record.version, "1.1.0");
        assert!(record.kept);
        let found = installer
            .instances
            .find(&installer.instance.id)
            .await
            .unwrap();
        assert_eq!(found.origin, held_now("sameVers"));

        site.page("/files/not-a-pack.mrpack", b"not a zip");
        let broken = pack_version_at(
            &site,
            "brokenV0",
            "neoforge",
            "1.21.1",
            "/files/not-a-pack.mrpack",
            b"not a zip",
        );
        site.page("/version/brokenV0", &serde_json::to_vec(&broken).unwrap());
        assert!(matches!(
            installer.install_release(&source, "brokenV0").await,
            Err(InstallError::NotAPack)
        ));
        assert_eq!(read("pack.mrpack"), same, "the kept file stays");
        assert!(!instance.join("pack.mrpack.new").exists());
        let found = installer
            .instances
            .find(&installer.instance.id)
            .await
            .unwrap();
        assert_eq!(found.origin, held_now("sameVers"));

        let ancient = pack_version_at(
            &site,
            "oldVers0",
            "quilt",
            "1.18.2",
            "/files/fo.mrpack",
            &old,
        );
        site.page("/version/oldVers0", &serde_json::to_vec(&ancient).unwrap());
        assert!(matches!(
            installer.install_release(&source, "oldVers0").await,
            Err(InstallError::PackUnfit)
        ));
        site.page("/version/fabVers0", &serde_json::to_vec(&fabric).unwrap());
        assert!(matches!(
            installer.install_release(&source, "fabVers0").await,
            Err(InstallError::PackForAnotherGame)
        ));
        assert_eq!(read("pack.mrpack"), same);

        std::fs::write(instance.join("pack.mrpack.new"), &newer).unwrap();
        installer.install(&source).await.unwrap();
        assert_eq!(
            read("pack.mrpack"),
            newer,
            "a file left by an earlier run is taken"
        );
        assert!(!instance.join("pack.mrpack.new").exists());
        assert_eq!(read("mods/iris.jar"), b"iris mod");
        assert!(!instance.join("mods/lithium.jar").exists());
        assert_eq!(
            asked(&source),
            0,
            "the app is not asked about a Modrinth pack"
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn pack_swap_stops_before_the_rename_when_the_instance_file_cannot_be_read() {
        let (installer, site, root, _) =
            pack_file_installer("installer-pack-file-unreadable-instance", "1.0.0").await;
        let instance = installer.instance.folder().to_owned();
        let kept = instance.join("pack.mrpack");
        let old = std::fs::read(&kept).unwrap();
        let files = vec![mrpack::tests::file_entry(
            &site,
            &mrpack::tests::FILES[0],
            None,
        )];
        let dependencies = mrpack::tests::dependencies("1.21.1", Some(("neoforge", "21.1.249")));
        let newer = mrpack::tests::pack_file(
            &mrpack::tests::index_json("1.1.0", dependencies, files),
            &[],
        );
        site.page("/files/fo-new.mrpack", &newer);
        let newest = pack_version_at(
            &site,
            "newVers0",
            "neoforge",
            "1.21.1",
            "/files/fo-new.mrpack",
            &newer,
        );
        site.page("/version/newVers0", &serde_json::to_vec(&newest).unwrap());
        let file = installer.sites.modrinth.file("newVers0").await.unwrap();
        let instance_file = instance.join("instance.json");
        let written = std::fs::read(&instance_file).unwrap();
        std::fs::remove_file(&instance_file).unwrap();
        std::fs::create_dir(&instance_file).unwrap();

        let refused = installer.fetch_pack_file(&file).await;

        assert!(matches!(refused, Err(InstallError::Disk(_))), "{refused:?}");
        assert_eq!(
            std::fs::read(&kept).unwrap(),
            old,
            "the kept pack file stays"
        );
        assert!(
            !pack::incoming_pack_file(&kept).exists(),
            "the downloaded file is not left for the next run to take"
        );

        std::fs::remove_dir(&instance_file).unwrap();
        std::fs::write(&instance_file, &written).unwrap();
        installer.fetch_pack_file(&file).await.unwrap();

        assert_eq!(std::fs::read(&kept).unwrap(), newer);
        let found = installer
            .instances
            .find(&installer.instance.id)
            .await
            .unwrap();
        assert_eq!(found.origin.pack_version_id(), Some("newVers0"));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn packs_are_searched_within_the_fit_and_a_version_becomes_an_instance_from_its_downloaded_file(
    ) {
        let (installers, site, root, _) = installers("installer-add-pack").await;
        publish_versions(
            &site,
            &[
                version(&site, "1.21.1", ASSETS),
                version(&site, "1.19", &[]),
            ],
        );
        let picked = root.join("picked");
        let pack = mrpack::tests::write_pack_file(&site, &picked, "1.0.0");
        site.page("/files/fo.mrpack", &pack);
        let fitting = pack_version_on_modrinth(&site, "packVers", "neoforge", "1.21.1", &pack);
        let old = pack_version_on_modrinth(&site, "oldVers0", "quilt", "1.18.2", &pack);
        let fabric = pack_version_on_modrinth(&site, "fabVers0", "fabric", "1.19", &pack);
        site.page("/search", PACK_SEARCH_ON_MODRINTH.as_bytes());
        site.page("/project/1KVo5zza", PACK_PROJECT_ON_MODRINTH.as_bytes());
        site.page(
            "/project/1KVo5zza/version",
            &serde_json::to_vec(&json!([fitting, old, fabric])).unwrap(),
        );
        site.page("/version/packVers", &serde_json::to_vec(&fitting).unwrap());
        site.page("/version/oldVers0", &serde_json::to_vec(&old).unwrap());
        let modrinth = Modrinth::at(&site.url("")).unwrap();

        let found = installers
            .search_packs(
                &modrinth,
                "fab",
                ContentFilters::default(),
                ContentPage::default(),
            )
            .await
            .unwrap();

        assert_eq!(found.projects.len(), 1, "the mod is not a pack");
        assert_eq!(found.projects[0].hit.project.id, "1KVo5zza");
        assert_eq!(found.projects[0].hit.project.kind, ContentKind::Modpack);
        assert_eq!(found.projects[0].instance, None);
        assert_eq!(found.pagination.total, 2);
        let searches = || {
            site.requests()
                .iter()
                .filter(|page| page.starts_with("/search?"))
                .count()
        };
        assert_eq!(searches(), 1);
        assert_eq!(
            installers
                .count_packs(&modrinth, "", ContentFilters::default())
                .await
                .unwrap(),
            2
        );
        assert_eq!(searches(), 2);

        let details = installers
            .pack_details(&modrinth, "1KVo5zza")
            .await
            .unwrap();
        assert_eq!(details.project.kind, ContentKind::Modpack);
        assert_eq!(details.project.name.trim(), "FO on Modrinth");
        site.page(
            "/project/AANobbMI",
            PACK_PROJECT_ON_MODRINTH
                .replace("1KVo5zza", "AANobbMI")
                .replace("\"modpack\"", "\"mod\"")
                .as_bytes(),
        );
        assert!(matches!(
            installers.pack_details(&modrinth, "AANobbMI").await,
            Err(InstallError::ContentNotFound(ProjectSource::Modrinth))
        ));

        let versions = installers
            .pack_versions(&modrinth, "1KVo5zza", ContentPage::default())
            .await
            .unwrap();
        assert_eq!(versions.files.len(), 3);
        assert_eq!(versions.files[0].file.id, "packVers");
        assert!(versions.files[0].fits);
        assert_eq!(versions.files[1].file.id, "oldVers0");
        assert!(!versions.files[1].fits, "Quilt on 1.18.2 is not installed");
        assert!(versions.files[2].fits);
        assert_eq!(versions.held, None);

        let newest = |loader, version: Option<&str>| {
            installers.pack_newest(&modrinth, "1KVo5zza", loader, version.map(str::to_owned))
        };
        assert_eq!(newest(None, None).await.unwrap().id, "packVers");
        assert_eq!(
            newest(Some(ContentLoader::Fabric), None).await.unwrap().id,
            "fabVers0"
        );
        assert_eq!(newest(None, Some("1.19")).await.unwrap().id, "fabVers0");
        assert!(matches!(
            newest(Some(ContentLoader::Fabric), Some("1.21.1")).await,
            Err(InstallError::PackUnfit)
        ));
        assert!(matches!(
            newest(Some(ContentLoader::Quilt), None).await,
            Err(InstallError::PackUnfit)
        ));

        assert!(matches!(
            installers.add_pack_version(&modrinth, "oldVers0").await,
            Err(InstallError::PackUnfit)
        ));
        let before = site.requests().len();
        let added = installers
            .add_pack_version(&modrinth, "packVers")
            .await
            .unwrap();

        assert_eq!(
            added.name, "Fabulously Optimized",
            "named as the listing names the project"
        );
        assert_eq!(
            added.origin,
            Origin::Modrinth {
                project_id: Some("1KVo5zza".into()),
                version_id: Some("packVers".into()),
            }
        );
        assert_eq!(
            added.project.as_ref().map(|project| project.url.as_str()),
            Some("https://modrinth.com/modpack/fabulously-optimized")
        );
        assert_eq!(
            std::fs::read(added.folder().join("pack.mrpack")).unwrap(),
            pack
        );
        assert!(
            !root.join("cache/packs").exists(),
            "the pack file is downloaded straight into the instance"
        );
        let asked: Vec<String> = site.requests().split_off(before);
        assert!(
            asked.iter().any(|page| page == "/files/fo.mrpack"),
            "{asked:?}"
        );
        assert!(
            !asked.iter().any(|page| page.starts_with("/version_file/")),
            "the version is known, the file's hash is not looked up: {asked:?}"
        );

        let found = installers
            .search_packs(
                &modrinth,
                "fab",
                ContentFilters::default(),
                ContentPage::default(),
            )
            .await
            .unwrap();
        assert_eq!(found.projects[0].instance, Some(added.id.clone()));
        let versions = installers
            .pack_versions(&modrinth, "1KVo5zza", ContentPage::default())
            .await
            .unwrap();
        assert_eq!(versions.held.as_deref(), Some("packVers"));

        let preview = installers
            .peek_pack_file(&picked.join("pack.mrpack"))
            .await
            .unwrap();
        assert_eq!(
            preview,
            PackFilePreview {
                site: ProjectSource::Modrinth,
                name: "Fabulously Optimized".into(),
                version: "1.0.0".into(),
                game: ReleaseGame {
                    minecraft_version: "1.21.1".into(),
                    loader: Some(LoaderKind::NeoForge),
                    loader_version: Some("21.1.249".into()),
                },
                files: mrpack::tests::FILES.len(),
            }
        );
        let text = picked.join("notes.txt");
        std::fs::write(&text, b"not a pack").unwrap();
        assert!(matches!(
            installers.peek_pack_file(&text).await,
            Err(InstallError::NotAPack)
        ));
        let _ = std::fs::remove_dir_all(&root);
    }

    fn files_in(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files = Vec::new();
        let mut folders = vec![folder.to_owned()];
        while let Some(next) = folders.pop() {
            for entry in std::fs::read_dir(next).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let name = path.strip_prefix(folder).unwrap().to_owned();
                    files.push((name, std::fs::read(&path).unwrap()));
                }
            }
        }
        files.sort();
        files
    }

    #[tokio::test]
    async fn install_from_before_there_were_instances_is_started_without_a_download() {
        let (installers, site, root, _) = installers("installer-adopted").await;
        let source = pack(&site);
        let before = first_instance(&root).await;
        installers.of(&before).install(&source).await.unwrap();
        std::fs::remove_file(before.folder().join("instance.json")).unwrap();
        let kept = files_in(before.folder());

        let adopted = first_instance(&root).await;

        assert_eq!(adopted.folder(), before.folder());
        assert_ne!(adopted.id, before.id);
        let installer = installers.of(&adopted);
        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert!(installer.profile().await.is_ok());
        let mut now = files_in(adopted.folder());
        now.retain(|(name, _)| name != Path::new("instance.json"));
        assert_eq!(now, kept);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn two_instances_in_one_data_folder_do_not_touch_each_other() {
        let (installers, site, root, _) = installers("installer-two").await;
        let source = pack(&site);
        let first = first_instance(&root).await;
        let second = another_instance(&root, "Createrington").await;
        assert_eq!(second.folder(), root.join("instances/Createrington"));

        installers.of(&first).install(&source).await.unwrap();

        assert!(first.folder().join("mods/create.jar").is_file());
        assert_eq!(std::fs::read_dir(second.folder()).unwrap().count(), 1);
        let untouched = installers.of(&second);
        assert_eq!(
            untouched.installed_state().await.unwrap().action,
            PackAction::Install
        );
        assert!(matches!(
            untouched.profile().await,
            Err(InstallError::NotInstalled)
        ));

        std::fs::write(first.folder().join("mods/own.jar"), b"the player's own").unwrap();
        let before = files_in(first.folder());
        let requests = site.requests().len();
        installers.of(&second).install(&source).await.unwrap();

        let asked = site.requests().split_off(requests);
        assert!(
            asked
                .iter()
                .all(|page| page.starts_with("/files/") || page == "/pack/pack.zip"),
            "{asked:?}"
        );
        assert!(second.folder().join("mods/create.jar").is_file());
        assert!(!second.folder().join("mods/own.jar").exists());
        assert_eq!(files_in(first.folder()), before);

        let kept = files_in(second.folder());
        installers.remove(&first).await.unwrap();

        assert!(!first.folder().exists());
        assert_eq!(files_in(second.folder()), kept);
        let requests = site.requests().len();
        installers.of(&second).install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert!(installers.of(&second).profile().await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn two_instances_install_at_the_same_time_and_one_is_cancelled_alone() {
        let (installers, site, root, _) = installers("installer-two-running").await;
        let source = pack(&site);
        let first = first_instance(&root).await;
        let second = another_instance(&root, "Second").await;
        let (one, other) = (installers.of(&first), installers.of(&second));
        let asked_for = |page: &str| {
            let requests = site.requests();
            requests.iter().filter(|request| *request == page).count()
        };
        site.hold("/files/13");

        let (stopped, finished, ()) =
            tokio::join!(one.install(&source), other.install(&source), async {
                until(|| asked_for("/files/13") == 2).await;
                for id in [&first.id, &second.id] {
                    let status = installers.status(id);
                    assert!(status.running);
                    assert_eq!(status.waiting, None);
                    assert_eq!(status.step, Some(Step::Pack));
                }
                assert!(installers.cancel(&first.id));
                until(|| !installers.status(&first.id).running).await;
                assert!(installers.status(&second.id).running);
                site.release("/files/13");
            });

        assert!(matches!(stopped, Err(InstallError::Cancelled)));
        finished.unwrap();
        assert!(!first.folder().join("mods").exists());
        assert!(matches!(
            one.profile().await,
            Err(InstallError::NotInstalled)
        ));
        assert!(second.folder().join("mods/create.jar").is_file());
        assert!(other.profile().await.is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn an_instance_keeps_its_installer_until_it_is_removed() {
        let (installers, site, root, _) = installers("installer-of").await;
        let source = pack(&site);
        let instance = first_instance(&root).await;
        let other = another_instance(&root, "Other").await;
        assert_eq!(installers.status(&instance.id), idle(0, 0));
        assert!(!installers.cancel(&instance.id));

        let installer = installers.of(&instance);
        assert!(Arc::ptr_eq(&installer, &installers.of(&instance)));
        assert!(!Arc::ptr_eq(&installer, &installers.of(&other)));

        installer.install(&source).await.unwrap();
        assert_ne!(installers.status(&instance.id), idle(0, 0));
        assert_eq!(installers.status(&instance.id), installer.status());
        assert_eq!(installers.status(&other.id), idle(0, 0));

        installers.remove(&instance).await.unwrap();

        assert!(!instance.folder().exists());
        assert_eq!(installers.status(&instance.id), idle(0, 0));
        assert!(!Arc::ptr_eq(&installer, &installers.of(&instance)));
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn instance_whose_folder_was_renamed_is_installed_into_where_it_is_now() {
        let (installers, site, root, _) = installers("installer-renamed").await;
        let source = pack(&site);
        let instance = first_instance(&root).await;
        let before = installers.of(&instance);
        before.install(&source).await.unwrap();
        let renamed = root.join("instances").join("renamed by hand");
        std::fs::rename(instance.folder(), &renamed).unwrap();
        let instances = Instances::new(&root, Channel::Dev);
        let moved = instances.find(&instance.id).await.unwrap();
        assert_eq!(moved.folder(), renamed);

        let installer = installers.of(&moved);

        assert!(!Arc::ptr_eq(&installer, &before));
        assert!(Arc::ptr_eq(&installer, &installers.of(&moved)));
        assert_eq!(
            installer.installed_state().await.unwrap().action,
            PackAction::Play
        );
        let requests = site.requests().len();
        installer.install(&source).await.unwrap();
        assert_eq!(site.requests().len(), requests);
        assert!(installer.profile().await.is_ok());
        assert!(!root.join("instances/dev").exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn instance_of_a_newer_launcher_is_refused_before_anything_is_asked_and_can_be_removed() {
        let (installers, site, root, _) = installers("installer-newer-instance").await;
        let source = pack(&site);
        let folder = root.join("instances/dev");
        std::fs::create_dir_all(&folder).unwrap();
        let newer = json!({
            "format": 2,
            "id": "made-by-a-newer-launcher",
            "name": "Createrington",
            "channel": "dev",
            "origin": { "source": "createrington" },
            "createdAt": 1_790_000_000,
        });
        std::fs::write(folder.join("instance.json"), newer.to_string()).unwrap();
        let instances = Instances::new(&root, Channel::Dev);
        let instance = instances.list().await.unwrap().remove(0);
        let installer = installers.of(&instance);
        let requests = site.requests().len();

        let refused = [
            installer.install(&source).await,
            installer.install_newest(&source).await,
            installer.install_release(&source, "1.0.0").await,
            installer.repair(&source).await,
        ];

        for result in refused {
            assert!(matches!(result, Err(InstallError::NewerLauncher)));
        }
        assert!(matches!(
            installer.pack_state(&source).await,
            Err(InstallError::NewerLauncher)
        ));
        assert!(matches!(
            installer.installed_state().await,
            Err(InstallError::NewerLauncher)
        ));
        assert!(matches!(
            installer.profile().await,
            Err(InstallError::NewerLauncher)
        ));
        assert_eq!(asked(&source), 0);
        assert_eq!(site.requests().len(), requests);
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);

        installers.remove(&instance).await.unwrap();
        assert!(!folder.exists());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn status_serialises_for_the_ui() {
        let status = InstallStatus {
            running: true,
            step: Some(Step::Minecraft),
            waiting: Some(Waiting::Modpack),
            cancellable: true,
            progress: ProgressSnapshot { done: 1, total: 2 },
        };
        assert_eq!(
            serde_json::to_string(&status).unwrap(),
            r#"{"running":true,"step":"minecraft","waiting":"modpack","cancellable":true,"progress":{"done":1,"total":2}}"#
        );
        assert_eq!(
            serde_json::to_string(&Waiting::Launcher).unwrap(),
            r#""launcher""#
        );
        assert_eq!(serde_json::to_string(&idle(0, 0).waiting).unwrap(), "null");
        assert_eq!(serde_json::to_string(&Step::Loader).unwrap(), r#""loader""#);
        assert_eq!(serde_json::to_string(&Step::Verify).unwrap(), r#""verify""#);
        assert_eq!(serde_json::to_string(&Step::Pack).unwrap(), r#""pack""#);
        assert_eq!(serde_json::to_string(&Step::Remove).unwrap(), r#""remove""#);
    }
}
