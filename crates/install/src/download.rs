use std::{
    collections::{hash_map::Entry, HashMap},
    fmt,
    future::Future,
    io, mem,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, Instant},
};

use launcher_api::{AppSession, Build, ContentFile, PackFileSource};
use reqwest::{redirect, Client, Url};
use sha1::Digest;
use tokio::{
    fs::{self, File},
    io::AsyncWriteExt,
    task::{JoinError, JoinSet},
};

use crate::{
    error::with_causes,
    hash::{InvalidSha1, Sha1},
    progress::Progress,
    retry::{self, Failed, Waits, RETRIES},
};

const PARALLEL_DOWNLOADS: usize = 8;
const FAILED_FILES_LIMIT: usize = 8;
/// A file that does not match its published hash or size is fetched once more, for a corrupted transfer, and then given up: a wrong publication does not mend itself.
const MISMATCH_RETRIES: u32 = 1;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const READ_TIMEOUT: Duration = Duration::from_secs(30);
/// A body that brings fewer bytes than this over one window is a trickle, and its attempt is cut. Low enough for a slow line shared by every worker.
const LEAST_PACE: u64 = 1024;
const PACE_WINDOW: Duration = Duration::from_secs(60);
const PART_SUFFIX: &str = ".part";
const MOVE_ATTEMPTS: u32 = 5;
const MOVE_WAIT: Duration = Duration::from_millis(200);
const REDIRECT_LIMIT: usize = 5;
const CURSEFORGE_HOSTS: [&str; 2] = ["edge.forgecdn.net", "mediafilez.forgecdn.net"];
const MODRINTH_HOSTS: [&str; 1] = ["cdn.modrinth.com"];
/// Where the app handed out its storage files before it served them itself. Dropped once no app emits it any more.
const SANDBOX_HOSTS: [&str; 1] = ["sandbox.createrington.com"];
/// The hosts Modrinth's modpack format allows a pack file's downloads from, and the hosts GitHub sends a release download on to.
const MODRINTH_PACK_HOSTS: [&str; 6] = [
    "cdn.modrinth.com",
    "github.com",
    "objects.githubusercontent.com",
    "release-assets.githubusercontent.com",
    "raw.githubusercontent.com",
    "gitlab.com",
];
const TEST_HOST: &str = "127.0.0.1";

/// Which hosts a file may be fetched from, by the source that serves it. A listed host is asked over `https` on its usual port only, and a redirect has to stay with the hosts of the source it started from. Every other address is refused before anything is asked of it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Hosts {
    /// CurseForge's CDN: for its own links, the addresses built on it, and the zip of a CurseForge pack.
    Curseforge,
    /// Modrinth's CDN.
    Modrinth,
    /// The app's own host, where it serves the files it keeps itself (its copies of the jars CurseForge will not serve, the zips of the test server's snapshots) to the signed-in player. Also the sandbox, for as long as the app still hands out its links.
    Storage,
    /// The hosts a Modrinth modpack may list for its files: Modrinth's CDN, GitHub and GitLab.
    ModrinthPack,
    /// Any host of Curseforge, Modrinth or the storage, for a file whose source the app did not say.
    Listed,
    /// No host at all: a source this launcher does not know.
    Unknown,
    /// Any address. Only for what Mojang's and NeoForge's own files name, which neither the app nor a content site has a say in.
    Any,
}

impl Hosts {
    /// The hosts of the source that the app, or a content site, says serves a file.
    pub fn of(source: Option<&PackFileSource>) -> Self {
        match source {
            None => Self::Listed,
            Some(PackFileSource::Curseforge | PackFileSource::CurseforgeCdn) => Self::Curseforge,
            Some(PackFileSource::Modrinth) => Self::Modrinth,
            Some(PackFileSource::Storage) => Self::Storage,
            Some(PackFileSource::Manual | PackFileSource::Other(_)) => Self::Unknown,
        }
    }

    fn serving(host: &str) -> Option<Self> {
        [
            Self::Curseforge,
            Self::Modrinth,
            Self::Storage,
            Self::ModrinthPack,
        ]
        .into_iter()
        .find(|hosts| hosts.lists(host))
    }

    fn lists(self, host: &str) -> bool {
        match self {
            Self::Curseforge => CURSEFORGE_HOSTS.contains(&host),
            Self::Modrinth => MODRINTH_HOSTS.contains(&host),
            Self::Storage => SANDBOX_HOSTS.contains(&host),
            Self::ModrinthPack => MODRINTH_PACK_HOSTS.contains(&host),
            Self::Listed => [Self::Curseforge, Self::Modrinth, Self::Storage]
                .into_iter()
                .any(|hosts| hosts.lists(host)),
            Self::Unknown => false,
            Self::Any => true,
        }
    }

    fn takes_the_app(self) -> bool {
        matches!(self, Self::Storage | Self::Listed)
    }
}

/// Decides which addresses are asked. Outside tests there is one answer: the list of `Hosts`, and the app's own address for its storage files. A test downloader also takes the test server on `127.0.0.1` for every known source.
#[derive(Debug, Clone, Default)]
struct Guard {
    /// Where the app this build talks to answers. A storage file is asked for there over the scheme and port of the app itself, which is `https` without a port outside development.
    app: Option<Url>,
    test_server: bool,
}

impl Guard {
    fn takes_test_server(&self, url: &Url) -> bool {
        cfg!(test) && self.test_server && url.host_str() == Some(TEST_HOST)
    }

    /// Whether `url` is on the app itself: same scheme, host and port.
    fn is_app(&self, url: &Url) -> bool {
        self.app
            .as_ref()
            .is_some_and(|app| app.origin() == url.origin())
    }

    fn allows(&self, hosts: Hosts, url: &Url) -> bool {
        if hosts == Hosts::Any {
            return true;
        }
        if self.takes_test_server(url) {
            return hosts != Hosts::Unknown;
        }
        if !url.username().is_empty() || url.password().is_some() {
            return false;
        }
        if hosts.takes_the_app() && self.is_app(url) {
            return true;
        }
        url.scheme() == "https"
            && url.port().is_none()
            && url.host_str().is_some_and(|host| hosts.lists(host))
    }

    fn follows(&self, first: &Url, next: &Url) -> bool {
        if self.takes_test_server(first) {
            return self.takes_test_server(next);
        }
        first
            .host_str()
            .and_then(Hosts::serving)
            .is_some_and(|hosts| self.allows(hosts, next))
    }

    fn admits(&self, download: &Download) -> bool {
        download.hosts == Hosts::Any
            || Url::parse(&download.url).is_ok_and(|url| self.allows(download.hosts, &url))
    }

    /// Whether `download` is a storage file on the app itself, to be asked for as the signed-in player.
    fn asks_the_app(&self, download: &Download) -> bool {
        download.hosts.takes_the_app()
            && Url::parse(&download.url).is_ok_and(|url| self.is_app(&url))
    }
}

/// The app this build of the launcher talks to. The files it serves itself are asked for from it as the signed-in player.
pub struct AppHost {
    pub base_url: String,
    pub build: Build,
    pub session: Arc<dyn AppSession>,
}

/// One file to bring into place, with what its source publishes about it.
#[derive(Clone)]
pub struct Download {
    pub url: String,
    pub hosts: Hosts,
    pub path: PathBuf,
    pub size: u64,
    pub sha1: Sha1,
}

impl fmt::Debug for Download {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Download")
            .field("hosts", &self.hosts)
            .field("path", &self.path)
            .field("size", &self.size)
            .field("sha1", &self.sha1)
            .finish_non_exhaustive()
    }
}

/// Why a content file cannot be brought into place.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum ContentDownloadError {
    #[error("no source serves the file, the player downloads it in the browser")]
    Manual,
    #[error("the site published no usable SHA-1 for the file")]
    Hash(#[from] InvalidSha1),
    #[error("the file's name is not a plain file name")]
    Name,
}

/// A name that is one plain file on every OS: no separators, no drive or stream colon, no control characters.
fn is_plain_file_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name
            .chars()
            .any(|character| matches!(character, '/' | '\\' | ':') || character.is_control())
}

impl Download {
    /// The download of a content file into `folder`, under the name its site gives it and checked against the SHA-1 its site publishes, whichever site that is. A file without an address is manual, and so is one of a source this launcher has no hosts for.
    pub fn of_content(file: &ContentFile, folder: &Path) -> Result<Self, ContentDownloadError> {
        let hosts = Hosts::of(Some(&file.download.served_by));
        let url = file
            .download
            .url
            .clone()
            .filter(|_| hosts != Hosts::Unknown)
            .ok_or(ContentDownloadError::Manual)?;
        if !is_plain_file_name(&file.file_name) {
            return Err(ContentDownloadError::Name);
        }
        Ok(Self {
            url,
            hosts,
            path: folder.join(&file.file_name),
            size: file.size,
            sha1: file.sha1.parse()?,
        })
    }
}

/// Files to bring into place, each target path once.
pub(crate) struct Batch {
    downloads: Vec<Download>,
}

impl Batch {
    pub(crate) fn new(mut downloads: Vec<Download>) -> Self {
        let mut listed = HashMap::new();
        downloads.retain(|download| match listed.entry(path_key(&download.path)) {
            Entry::Vacant(entry) => {
                entry.insert(download.sha1);
                true
            }
            Entry::Occupied(entry) => {
                if *entry.get() != download.sha1 {
                    log::warn!(
                        "{} is listed twice with different hashes, the first one is used",
                        download.path.display()
                    );
                }
                false
            }
        });
        Self { downloads }
    }

    pub(crate) fn size(&self) -> u64 {
        self.downloads.iter().map(|download| download.size).sum()
    }
}

/// Why a file could not be brought into place. Addresses are left out: some carry a signature.
#[derive(Debug, thiserror::Error)]
pub enum DownloadError {
    #[error("the server of {name} could not be reached")]
    Network {
        name: String,
        #[source]
        source: reqwest::Error,
    },
    #[error("the server answered {status} for {name}")]
    Status { name: String, status: u16 },
    #[error("{name} does not match its published size and hash")]
    Mismatch { name: String },
    /// The body stopped keeping pace: the connection trickled.
    #[error("{name} came in too slowly")]
    TooSlow { name: String },
    /// The address, or a redirect on the way, is outside the hosts of the file's source. Nothing was asked of it.
    #[error("{name} is not offered from a host of its source")]
    Address { name: String },
    /// Files of a batch that were refused or did not match.
    #[error("could not download {}", file_names(.0).join(", "))]
    Files(Vec<DownloadError>),
    #[error("could not write {}", path.display())]
    Io {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("a download stopped before it finished")]
    Stopped(#[source] JoinError),
    /// The caller gave the batch up. Nothing of the files under way is left.
    #[error("the download was cancelled")]
    Cancelled,
}

/// The client for the app itself: it names the build in every request, carries the player's session, and follows no redirect, so the session never leaves the app.
#[derive(Clone)]
struct AppClient {
    http: Client,
    session: Arc<dyn AppSession>,
}

#[derive(Clone)]
struct Clients {
    any: Client,
    listed: Client,
    app: Option<AppClient>,
    guard: Guard,
}

impl Clients {
    fn new(
        guard: Guard,
        app: Option<(Build, Arc<dyn AppSession>)>,
        builder: impl Fn() -> reqwest::ClientBuilder,
    ) -> reqwest::Result<Self> {
        let followed_by = guard.clone();
        let within = move |attempt: redirect::Attempt| {
            let followed = attempt.previous();
            let stays = followed.len() <= REDIRECT_LIMIT
                && followed
                    .first()
                    .is_some_and(|first| followed_by.follows(first, attempt.url()));
            if stays {
                attempt.follow()
            } else {
                attempt.error("the redirect leaves the hosts of the file's source")
            }
        };
        let app = match app {
            Some((build, session)) => Some(AppClient {
                http: builder()
                    .default_headers(build.headers())
                    .redirect(redirect::Policy::none())
                    .build()?,
                session,
            }),
            None => None,
        };
        Ok(Self {
            any: builder().build()?,
            listed: builder()
                .redirect(redirect::Policy::custom(within))
                .build()?,
            app,
            guard,
        })
    }

    fn of(&self, download: &Download) -> &Client {
        match download.hosts {
            Hosts::Any => &self.any,
            _ => &self.listed,
        }
    }

    /// The app's client, for a storage file on the app itself.
    fn app_for(&self, download: &Download) -> Option<&AppClient> {
        self.app
            .as_ref()
            .filter(|_| self.guard.asks_the_app(download))
    }
}

/// The least a file's body has to keep coming at once its head has arrived: fewer bytes than `least` over one `window`, and the attempt is cut as a trickle. A connection that brings nothing at all is cut by the read timeout.
#[derive(Clone, Copy)]
struct Pace {
    least: u64,
    window: Duration,
}

impl Pace {
    fn new() -> Self {
        Self {
            least: LEAST_PACE,
            window: PACE_WINDOW,
        }
    }

    #[cfg(test)]
    fn for_tests() -> Self {
        Self {
            least: LEAST_PACE,
            window: Duration::from_millis(500),
        }
    }
}

/// The bytes of a body that came in since the window was opened.
struct Window {
    opened: Instant,
    bytes: u64,
}

impl Window {
    fn open() -> Self {
        Self {
            opened: Instant::now(),
            bytes: 0,
        }
    }

    /// Whether the body keeps the pace: counts `length` more bytes, and once the window is over, judges it and opens the next.
    fn keeps(&mut self, pace: Pace, length: u64) -> bool {
        self.bytes += length;
        if self.opened.elapsed() < pace.window {
            return true;
        }
        let kept = self.bytes >= pace.least;
        *self = Self::open();
        kept
    }
}

/// Downloads files to disk and lets none into place that does not match its hash. A file of the app or of a content site is only asked for on the hosts of its source, see `Hosts`.
pub struct Downloader {
    clients: Clients,
    waits: Waits,
    pace: Pace,
}

impl Downloader {
    /// `app` is where this build's storage files come from. An address of it that cannot be read leaves the storage files to the sandbox alone.
    pub fn new(app: AppHost) -> Result<Self, reqwest::Error> {
        let builder = || {
            Client::builder()
                .connect_timeout(CONNECT_TIMEOUT)
                .read_timeout(READ_TIMEOUT)
                .user_agent(concat!("CreateringtonLauncher/", env!("CARGO_PKG_VERSION")))
        };
        let address = Url::parse(&app.base_url)
            .inspect_err(|error| {
                log::warn!(
                    "the app's address cannot be read ({error}), its storage files are only taken from the sandbox"
                )
            })
            .ok();
        let guard = Guard {
            app: address,
            test_server: false,
        };
        Ok(Self {
            clients: Clients::new(guard, Some((app.build, app.session)), builder)?,
            waits: Waits::new(),
            pace: Pace::new(),
        })
    }

    pub(crate) fn http(&self) -> &Client {
        &self.clients.any
    }

    pub(crate) fn waits(&self) -> Waits {
        self.waits
    }

    /// Whether a download from `url` would be asked for at all, as a file of a source with `hosts`: the same answer `fetch` gives before it asks, so a plan can refuse an address first.
    pub(crate) fn admits(&self, hosts: Hosts, url: &str) -> bool {
        hosts == Hosts::Any
            || Url::parse(url).is_ok_and(|url| self.clients.guard.allows(hosts, &url))
    }

    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        Self::guarded_for_tests(
            Guard {
                app: None,
                test_server: true,
            },
            None,
        )
    }

    #[cfg(test)]
    fn guarded_for_tests(guard: Guard, app: Option<(Build, Arc<dyn AppSession>)>) -> Self {
        Self {
            clients: Clients::new(guard, app, Client::builder).unwrap(),
            waits: Waits::for_tests(),
            pace: Pace::for_tests(),
        }
    }

    /// Brings every file into place. A file that is already there with the right hash is not downloaded again.
    pub async fn fetch(
        &self,
        downloads: Vec<Download>,
        progress: &Progress,
    ) -> Result<(), DownloadError> {
        self.fetch_unless(downloads, progress, std::future::pending())
            .await
    }

    /// Like `fetch`, and gives up as soon as `stop` completes: the files under way are dropped and their parts removed before the batch ends with `Cancelled`, so nothing of them is left when the caller goes on.
    pub async fn fetch_unless(
        &self,
        downloads: Vec<Download>,
        progress: &Progress,
        stop: impl Future<Output = ()>,
    ) -> Result<(), DownloadError> {
        let batch = Batch::new(downloads);
        progress.expect(batch.size());
        self.run_unless(batch, progress, stop).await
    }

    /// Like `fetch`, for a batch whose size the caller has already added to the progress. A file that is refused or does not match is left out and named in the error, and the rest of the batch is still downloaded. Anything else that fails stops the batch, and so do too many such files.
    pub(crate) async fn run(&self, batch: Batch, progress: &Progress) -> Result<(), DownloadError> {
        self.run_unless(batch, progress, std::future::pending())
            .await
    }

    async fn run_unless(
        &self,
        batch: Batch,
        progress: &Progress,
        stop: impl Future<Output = ()>,
    ) -> Result<(), DownloadError> {
        let workers = PARALLEL_DOWNLOADS.min(batch.downloads.len());
        let queue = Arc::new(Mutex::new(batch.downloads.into_iter()));
        let failed = Arc::new(Mutex::new(Vec::new()));
        let mut running = JoinSet::new();
        for _ in 0..workers {
            let (clients, queue, progress) =
                (self.clients.clone(), queue.clone(), progress.clone());
            let (failed, waits, pace) = (failed.clone(), self.waits, self.pace);
            running.spawn(async move {
                loop {
                    let next = queue.lock().unwrap_or_else(PoisonError::into_inner).next();
                    let Some(download) = next else {
                        return Ok(());
                    };
                    let error = match fetch_one(&clients, &download, &progress, waits, pace).await {
                        Ok(()) => continue,
                        Err(error) if error.file().is_none() => return Err(error),
                        Err(error) => error,
                    };
                    let mut failed = failed.lock().unwrap_or_else(PoisonError::into_inner);
                    failed.push(error);
                    if failed.len() == FAILED_FILES_LIMIT {
                        return Err(DownloadError::files(mem::take(&mut *failed)));
                    }
                }
            });
        }

        tokio::pin!(stop);
        loop {
            let finished = tokio::select! {
                biased;
                () = &mut stop => {
                    running.shutdown().await;
                    return Err(DownloadError::Cancelled);
                }
                finished = running.join_next() => finished,
            };
            let Some(finished) = finished else {
                break;
            };
            let finished = finished.map_err(DownloadError::Stopped);
            if let Err(error) = finished.and_then(|result| result) {
                running.shutdown().await;
                return Err(error);
            }
        }
        let failed = mem::take(&mut *failed.lock().unwrap_or_else(PoisonError::into_inner));
        if failed.is_empty() {
            Ok(())
        } else {
            Err(DownloadError::files(failed))
        }
    }
}

impl DownloadError {
    /// The file this error is about, when it says nothing about the other files of the batch.
    pub(crate) fn file(&self) -> Option<&str> {
        match self {
            Self::Status { name, .. }
            | Self::Mismatch { name }
            | Self::TooSlow { name }
            | Self::Address { name } => Some(name),
            _ => None,
        }
    }

    fn files(mut failed: Vec<Self>) -> Self {
        failed.sort_by(|one, other| one.file().cmp(&other.file()));
        Self::Files(failed)
    }

    fn is_worth_retrying(&self) -> bool {
        match self {
            Self::Network { .. } | Self::Mismatch { .. } | Self::TooSlow { .. } => true,
            Self::Status { status, .. } => retry::is_temporary(*status),
            Self::Address { .. }
            | Self::Files(_)
            | Self::Io { .. }
            | Self::Stopped(_)
            | Self::Cancelled => false,
        }
    }
}

/// The names of the files that failed, in order and each once: files in different folders can share a name.
pub(crate) fn file_names(failed: &[DownloadError]) -> Vec<&str> {
    let mut names: Vec<_> = failed.iter().filter_map(DownloadError::file).collect();
    names.sort_unstable();
    names.dedup();
    names
}

pub(crate) fn part_path(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(PART_SUFFIX);
    path.with_file_name(name)
}

pub(crate) async fn move_into_place(part: &Path, path: &Path) -> io::Result<()> {
    let mut attempt = 1;
    loop {
        match fs::rename(part, path).await {
            Err(error) if attempt < MOVE_ATTEMPTS => {
                log::warn!(
                    "could not move {} into place, trying again: {error}",
                    path.display()
                );
                attempt += 1;
                tokio::time::sleep(MOVE_WAIT).await;
            }
            result => return result,
        }
    }
}

/// Writes a whole file so that it is either complete at `path` or not there at all.
pub(crate) async fn write_in_place(path: &Path, contents: &[u8]) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).await?;
    }
    let part = part_path(path);
    fs::write(&part, contents).await?;
    move_into_place(&part, path).await
}

pub(crate) fn path_key(path: &Path) -> PathBuf {
    if cfg!(windows) {
        PathBuf::from(path.to_string_lossy().to_lowercase())
    } else {
        path.to_owned()
    }
}

fn name_of(download: &Download) -> String {
    download
        .path
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

async fn fetch_one(
    clients: &Clients,
    download: &Download,
    progress: &Progress,
    waits: Waits,
    pace: Pace,
) -> Result<(), DownloadError> {
    if is_in_place(download).await {
        progress.advance(download.size);
        return Ok(());
    }
    if !clients.guard.admits(download) {
        log::error!(
            "refused to download {}: its address is not on the hosts of its source ({:?})",
            download.path.display(),
            download.hosts
        );
        return Err(DownloadError::Address {
            name: name_of(download),
        });
    }

    let app = clients.app_for(download);
    let http = app.map_or_else(|| clients.of(download), |app| &app.http);
    let mut retry = 0;
    let mut mismatches = 0;
    let mut renewed = false;
    loop {
        let bearer = match app {
            Some(app) => app.session.bearer().await,
            None => None,
        };
        let via = Via {
            http,
            on_app: app.is_some(),
            bearer: bearer.as_deref(),
        };
        let attempted = attempt(via, download, progress, pace).await;
        let Failed { error, asked } = match attempted {
            Ok(()) => return Ok(()),
            Err(failed) => failed,
        };
        if let (Some(app), Some(bearer), DownloadError::Status { status: 401, .. }) =
            (app, &bearer, &error)
        {
            if !renewed {
                renewed = true;
                log::info!(
                    "the app did not take the session for {}, it is renewed once",
                    download.path.display()
                );
                app.session.refused(bearer).await;
                continue;
            }
        }
        if matches!(error, DownloadError::Address { .. }) {
            log::error!(
                "refused to download {}: a redirect left the hosts of its source ({:?})",
                download.path.display(),
                download.hosts
            );
            return Err(error);
        }
        let mismatched = matches!(error, DownloadError::Mismatch { .. });
        if mismatched {
            mismatches += 1;
        }
        if retry == RETRIES || mismatches > MISMATCH_RETRIES || !error.is_worth_retrying() {
            log::error!(
                "download of {} failed: {}",
                download.path.display(),
                with_causes(&error)
            );
            return Err(error);
        }
        retry += 1;
        let wait = waits.before(retry, asked);
        if mismatched {
            log::warn!(
                "{}, it is fetched once more in {} ms",
                with_causes(&error),
                wait.as_millis()
            );
        } else {
            log::warn!(
                "{}, retry {retry} of {RETRIES} follows in {} ms",
                with_causes(&error),
                wait.as_millis()
            );
        }
        tokio::time::sleep(wait).await;
    }
}

pub(crate) async fn is_in_place(download: &Download) -> bool {
    match fs::metadata(&download.path).await {
        Ok(found) if found.is_file() && found.len() == download.size => {}
        _ => return false,
    }
    matches!(Sha1::of_file(&download.path).await, Ok(sha1) if sha1 == download.sha1)
}

struct Attempt<'a> {
    part: PathBuf,
    progress: &'a Progress,
    received: u64,
    in_place: bool,
}

impl Drop for Attempt<'_> {
    fn drop(&mut self) {
        if !self.in_place {
            self.progress.retreat(self.received);
            let _ = std::fs::remove_file(&self.part);
        }
    }
}

/// Which client one request goes through, and as whom.
#[derive(Clone, Copy)]
struct Via<'a> {
    http: &'a Client,
    /// The request goes to the app itself, which answers no redirect: one that comes anyway is refused.
    on_app: bool,
    bearer: Option<&'a str>,
}

async fn attempt(
    via: Via<'_>,
    download: &Download,
    progress: &Progress,
    pace: Pace,
) -> Result<(), Failed<DownloadError>> {
    let mut attempt = Attempt {
        part: part_path(&download.path),
        progress,
        received: 0,
        in_place: false,
    };
    receive(via, download, &mut attempt, pace).await?;
    attempt.in_place = true;
    Ok(())
}

async fn receive(
    via: Via<'_>,
    download: &Download,
    attempt: &mut Attempt<'_>,
    pace: Pace,
) -> Result<(), Failed<DownloadError>> {
    let part = &attempt.part.clone();
    let network = |source: reqwest::Error| {
        if source.is_redirect() && download.hosts != Hosts::Any {
            DownloadError::Address {
                name: name_of(download),
            }
        } else {
            DownloadError::Network {
                name: name_of(download),
                source: source.without_url(),
            }
        }
    };
    let io = |path: &Path| {
        let path = path.to_owned();
        move |source| DownloadError::Io { path, source }
    };
    let mismatch = || DownloadError::Mismatch {
        name: name_of(download),
    };

    let mut request = via.http.get(&download.url);
    if let Some(bearer) = via.bearer {
        request = request.bearer_auth(bearer);
    }
    let mut response = request.send().await.map_err(network)?;
    let status = response.status();
    if status.is_redirection() && via.on_app {
        return Err(DownloadError::Address {
            name: name_of(download),
        }
        .into());
    }
    if !status.is_success() {
        return Err(Failed {
            error: DownloadError::Status {
                name: name_of(download),
                status: status.as_u16(),
            },
            asked: retry::asked_wait(&response),
        });
    }

    if let Some(parent) = download.path.parent() {
        fs::create_dir_all(parent).await.map_err(io(parent))?;
    }
    let mut file = File::create(part).await.map_err(io(part))?;
    let mut hasher = sha1::Sha1::new();
    let mut window = Window::open();
    while let Some(chunk) = response.chunk().await.map_err(network)? {
        let length = chunk.len() as u64;
        if attempt.received + length > download.size {
            return Err(mismatch().into());
        }
        file.write_all(&chunk).await.map_err(io(part))?;
        hasher.update(&chunk);
        attempt.received += length;
        attempt.progress.advance(length);
        if !window.keeps(pace, length) {
            log::warn!(
                "download of {} is cut at {} of {} bytes: fewer than {} bytes came in {} s",
                download.path.display(),
                attempt.received,
                download.size,
                pace.least,
                pace.window.as_secs_f32()
            );
            return Err(DownloadError::TooSlow {
                name: name_of(download),
            }
            .into());
        }
    }
    file.flush().await.map_err(io(part))?;
    drop(file);

    if attempt.received != download.size || Sha1::from(hasher) != download.sha1 {
        return Err(mismatch().into());
    }
    move_into_place(part, &download.path)
        .await
        .map_err(io(&download.path))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::{
        net::SocketAddr,
        sync::atomic::{AtomicBool, AtomicUsize, Ordering},
        time::Instant,
    };

    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::{TcpListener, TcpStream},
    };

    use launcher_api::{ContentDownload, PackFileSource, ProjectSource, ReleaseType};

    use super::*;
    use crate::{
        progress::ProgressSnapshot,
        testing::{build, scratch_dir, NoSession, Site},
    };

    const SERVER_DELAY: Duration = Duration::from_millis(50);
    const STALLED_SIZE: u64 = 200_000;

    struct Server {
        address: SocketAddr,
        hits: Arc<AtomicUsize>,
        peak: Arc<AtomicUsize>,
    }

    impl Server {
        fn hits(&self) -> usize {
            self.hits.load(Ordering::SeqCst)
        }

        fn download(&self, dir: &Path, name: &str, published: &[u8]) -> Download {
            Download {
                url: format!("http://{}/{name}", self.address),
                hosts: Hosts::Any,
                path: dir.join(name),
                size: published.len() as u64,
                sha1: Sha1::of(published),
            }
        }
    }

    async fn serve<F>(answer: F) -> Server
    where
        F: Fn(usize) -> (u16, Vec<u8>) + Send + Sync + 'static,
    {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let server = Server {
            address: listener.local_addr().unwrap(),
            hits: Arc::default(),
            peak: Arc::default(),
        };
        let (hits, peak) = (server.hits.clone(), server.peak.clone());
        let (answer, open) = (Arc::new(answer), Arc::new(AtomicUsize::new(0)));
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                let hit = hits.fetch_add(1, Ordering::SeqCst);
                peak.fetch_max(open.fetch_add(1, Ordering::SeqCst) + 1, Ordering::SeqCst);
                let (answer, open) = (answer.clone(), open.clone());
                tokio::spawn(async move {
                    read_head(&mut stream).await;
                    tokio::time::sleep(SERVER_DELAY).await;
                    let (status, body) = answer(hit);
                    let head = format!(
                        "HTTP/1.1 {status} Answer\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        body.len()
                    );
                    open.fetch_sub(1, Ordering::SeqCst);
                    let _ = stream.write_all(head.as_bytes()).await;
                    let _ = stream.write_all(&body).await;
                });
            }
        });
        server
    }

    async fn read_head(stream: &mut TcpStream) -> String {
        let mut request = Vec::new();
        let mut chunk = [0u8; 1024];
        while !request.windows(4).any(|window| window == b"\r\n\r\n") {
            let read = stream.read(&mut chunk).await.unwrap();
            if read == 0 {
                break;
            }
            request.extend_from_slice(&chunk[..read]);
        }
        String::from_utf8_lossy(&request).into_owned()
    }

    async fn stall_halfway(stream: &mut TcpStream) {
        let head = format!("HTTP/1.1 200 Answer\r\nContent-Length: {STALLED_SIZE}\r\n\r\n");
        stream.write_all(head.as_bytes()).await.unwrap();
        let half = vec![b'x'; STALLED_SIZE as usize / 2];
        stream.write_all(&half).await.unwrap();
        tokio::time::sleep(Duration::from_secs(60)).await;
    }

    fn stalled(address: SocketAddr, dir: &Path) -> Download {
        Download {
            url: format!("http://{address}/slow"),
            hosts: Hosts::Any,
            path: dir.join("slow"),
            size: STALLED_SIZE,
            sha1: Sha1::of(b"never reached"),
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

    fn downloader() -> Downloader {
        Downloader::for_tests()
    }

    fn snapshot(done: u64, total: u64) -> ProgressSnapshot {
        ProgressSnapshot { done, total }
    }

    fn failed_files(result: Result<(), DownloadError>) -> Vec<DownloadError> {
        match result {
            Err(DownloadError::Files(failed)) => failed,
            other => panic!("expected failed files, got {other:?}"),
        }
    }

    fn published(site: &Site, dir: &Path, name: &str) -> Download {
        Download {
            url: site.url(&format!("/{name}")),
            hosts: Hosts::Any,
            path: dir.join(name),
            size: name.len() as u64,
            sha1: Sha1::of(name.as_bytes()),
        }
    }

    fn asked_for(site: &Site, name: &str) -> usize {
        let page = format!("/{name}");
        site.requests()
            .iter()
            .filter(|request| **request == page)
            .count()
    }

    #[tokio::test]
    async fn downloaded_file_lands_in_place_and_counts_its_bytes() {
        let dir = scratch_dir("download-ok");
        let server = serve(|_| (200, b"minecraft".to_vec())).await;
        let download = server.download(&dir.join("libraries"), "client.jar", b"minecraft");
        let progress = Progress::new();

        downloader()
            .fetch(vec![download.clone()], &progress)
            .await
            .unwrap();

        assert_eq!(std::fs::read(&download.path).unwrap(), b"minecraft");
        assert!(!part_path(&download.path).exists());
        assert_eq!(progress.snapshot(), snapshot(9, 9));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn file_already_in_place_is_not_downloaded_again() {
        let dir = scratch_dir("download-skip");
        let server = serve(|_| (200, b"minecraft".to_vec())).await;
        let download = server.download(&dir, "client.jar", b"minecraft");
        std::fs::write(&download.path, b"minecraft").unwrap();
        let progress = Progress::new();

        downloader().fetch(vec![download], &progress).await.unwrap();

        assert_eq!(server.hits(), 0);
        assert_eq!(progress.snapshot(), snapshot(9, 9));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn wrong_file_in_place_is_replaced() {
        let dir = scratch_dir("download-replace");
        let server = serve(|_| (200, b"minecraft".to_vec())).await;
        let download = server.download(&dir, "client.jar", b"minecraft");
        std::fs::write(&download.path, b"minecrafT").unwrap();

        downloader()
            .fetch(vec![download.clone()], &Progress::new())
            .await
            .unwrap();

        assert_eq!(server.hits(), 1);
        assert_eq!(std::fs::read(&download.path).unwrap(), b"minecraft");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn file_that_never_matches_fails_after_one_retry_and_leaves_nothing() {
        let dir = scratch_dir("download-mismatch");
        let server = serve(|_| (200, b"tampered!".to_vec())).await;
        let download = server.download(&dir, "client.jar", b"minecraft");
        let progress = Progress::new();

        let result = downloader().fetch(vec![download.clone()], &progress).await;

        assert!(matches!(
            failed_files(result).as_slice(),
            [DownloadError::Mismatch { name }] if name == "client.jar"
        ));
        assert_eq!(server.hits(), 2);
        assert!(!download.path.exists());
        assert!(!part_path(&download.path).exists());
        assert_eq!(progress.snapshot(), snapshot(0, 9));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn second_mismatch_fails_the_file_even_after_a_passing_refusal_between() {
        let dir = scratch_dir("download-mismatch-apart");
        let server = serve(|hit| match hit {
            1 => (503, b"busy".to_vec()),
            _ => (200, b"tampered!".to_vec()),
        })
        .await;
        let download = server.download(&dir, "client.jar", b"minecraft");

        let result = downloader()
            .fetch(vec![download.clone()], &Progress::new())
            .await;

        assert!(matches!(
            failed_files(result).as_slice(),
            [DownloadError::Mismatch { name }] if name == "client.jar"
        ));
        assert_eq!(server.hits(), 3);
        assert!(!download.path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn file_corrupted_once_in_transfer_is_fetched_again() {
        let dir = scratch_dir("download-mismatch-once");
        let server = serve(|hit| match hit {
            0 => (200, b"tampered!".to_vec()),
            _ => (200, b"minecraft".to_vec()),
        })
        .await;
        let download = server.download(&dir, "client.jar", b"minecraft");
        let progress = Progress::new();

        downloader()
            .fetch(vec![download.clone()], &progress)
            .await
            .unwrap();

        assert_eq!(server.hits(), 2);
        assert_eq!(std::fs::read(&download.path).unwrap(), b"minecraft");
        assert_eq!(progress.snapshot(), snapshot(9, 9));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn answer_longer_than_published_is_cut_off() {
        let dir = scratch_dir("download-too-long");
        let server = serve(|_| (200, b"minecraft and more".to_vec())).await;
        let download = server.download(&dir, "client.jar", b"minecraft");

        let result = downloader()
            .fetch(vec![download.clone()], &Progress::new())
            .await;

        assert!(matches!(
            failed_files(result).as_slice(),
            [DownloadError::Mismatch { .. }]
        ));
        assert!(!download.path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn failed_download_is_retried() {
        let dir = scratch_dir("download-retry");
        let server = serve(|hit| match hit {
            0 => (503, b"busy".to_vec()),
            1 => (200, b"mine".to_vec()),
            _ => (200, b"minecraft".to_vec()),
        })
        .await;
        let download = server.download(&dir, "client.jar", b"minecraft");
        let progress = Progress::new();

        downloader()
            .fetch(vec![download.clone()], &progress)
            .await
            .unwrap();

        assert_eq!(server.hits(), 3);
        assert_eq!(std::fs::read(&download.path).unwrap(), b"minecraft");
        assert_eq!(progress.snapshot(), snapshot(9, 9));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn lasting_refusal_is_reported_with_its_status_without_a_retry() {
        let dir = scratch_dir("download-status");
        let server = serve(|_| (404, b"gone".to_vec())).await;
        let download = server.download(&dir, "client.jar", b"minecraft");

        let result = downloader().fetch(vec![download], &Progress::new()).await;

        assert!(matches!(
            failed_files(result).as_slice(),
            [DownloadError::Status { status: 404, .. }]
        ));
        assert_eq!(server.hits(), 1);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn passing_refusal_is_retried_until_the_retries_run_out() {
        let dir = scratch_dir("download-busy");
        let server = serve(|_| (503, b"busy".to_vec())).await;
        let download = server.download(&dir, "client.jar", b"minecraft");

        let result = downloader().fetch(vec![download], &Progress::new()).await;

        assert!(matches!(
            failed_files(result).as_slice(),
            [DownloadError::Status { status: 503, .. }]
        ));
        assert_eq!(server.hits(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn wait_the_server_asks_for_is_kept() {
        let dir = scratch_dir("download-asked-wait");
        let site = Site::open().await;
        site.page("/client.jar", b"minecraft");
        site.refuse("/client.jar", 429, 1, Some(1));
        let download = Download {
            url: site.url("/client.jar"),
            hosts: Hosts::Any,
            path: dir.join("client.jar"),
            size: 9,
            sha1: Sha1::of(b"minecraft"),
        };
        let started = Instant::now();

        downloader()
            .fetch(vec![download.clone()], &Progress::new())
            .await
            .unwrap();

        assert!(started.elapsed() >= Duration::from_secs(1));
        assert_eq!(site.requests().len(), 2);
        assert_eq!(std::fs::read(&download.path).unwrap(), b"minecraft");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn unreachable_server_is_a_network_error_that_keeps_the_address_out() {
        let dir = scratch_dir("download-network");
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        drop(listener);
        let download = Download {
            url: format!("http://{address}/client.jar?signature=secret"),
            hosts: Hosts::Any,
            path: dir.join("client.jar"),
            size: 9,
            sha1: Sha1::of(b"minecraft"),
        };

        assert!(!format!("{download:?}").contains("secret"));

        let error = downloader()
            .fetch(vec![download], &Progress::new())
            .await
            .unwrap_err();

        assert!(matches!(error, DownloadError::Network { .. }));
        assert!(!with_causes(&error).contains("secret"));
        assert!(!format!("{error:?}").contains("secret"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn no_more_than_eight_downloads_run_at_once() {
        let dir = scratch_dir("download-parallel");
        let server = serve(|_| (200, b"asset".to_vec())).await;
        let downloads: Vec<_> = (0..24)
            .map(|index| server.download(&dir, &format!("asset-{index}"), b"asset"))
            .collect();
        let progress = Progress::new();

        downloader().fetch(downloads, &progress).await.unwrap();

        let peak = server.peak.load(Ordering::SeqCst);
        assert!((2..=PARALLEL_DOWNLOADS).contains(&peak), "peak was {peak}");
        assert_eq!(server.hits(), 24);
        assert_eq!(progress.snapshot(), snapshot(120, 120));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn download_that_trickles_is_cut_and_retried_until_the_retries_run_out() {
        let dir = scratch_dir("download-trickle");
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let hits = Arc::new(AtomicUsize::new(0));
        tokio::spawn({
            let hits = hits.clone();
            async move {
                loop {
                    let (mut stream, _) = listener.accept().await.unwrap();
                    hits.fetch_add(1, Ordering::SeqCst);
                    tokio::spawn(async move {
                        read_head(&mut stream).await;
                        let head = format!(
                            "HTTP/1.1 200 Answer\r\nContent-Length: {STALLED_SIZE}\r\n\r\n"
                        );
                        if stream.write_all(head.as_bytes()).await.is_err() {
                            return;
                        }
                        while stream.write_all(b"x").await.is_ok() {
                            tokio::time::sleep(Duration::from_millis(20)).await;
                        }
                    });
                }
            }
        });
        let download = stalled(address, &dir);
        let part = part_path(&download.path);
        let progress = Progress::new();

        let started = std::time::Instant::now();
        let result = downloader().fetch(vec![download.clone()], &progress).await;

        assert!(matches!(
            failed_files(result).as_slice(),
            [DownloadError::TooSlow { name }] if name == "slow"
        ));
        assert_eq!(hits.load(Ordering::SeqCst), RETRIES as usize + 1);
        assert!(started.elapsed() >= Duration::from_secs(2));
        assert!(!part.exists());
        assert!(!download.path.exists());
        assert_eq!(progress.snapshot(), snapshot(0, STALLED_SIZE));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn download_that_keeps_pace_is_not_cut_however_long_it_takes() {
        let dir = scratch_dir("download-steady");
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let published = vec![b'x'; 15 * 2048];
        tokio::spawn({
            let published = published.clone();
            async move {
                let (mut stream, _) = listener.accept().await.unwrap();
                read_head(&mut stream).await;
                let head = format!(
                    "HTTP/1.1 200 Answer\r\nContent-Length: {}\r\n\r\n",
                    published.len()
                );
                stream.write_all(head.as_bytes()).await.unwrap();
                for piece in published.chunks(2048) {
                    stream.write_all(piece).await.unwrap();
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
        });
        let download = Download {
            url: format!("http://{address}/steady"),
            hosts: Hosts::Any,
            path: dir.join("steady"),
            size: published.len() as u64,
            sha1: Sha1::of(&published),
        };
        let progress = Progress::new();

        downloader()
            .fetch(vec![download.clone()], &progress)
            .await
            .unwrap();

        assert_eq!(std::fs::read(&download.path).unwrap(), published);
        assert_eq!(
            progress.snapshot(),
            snapshot(published.len() as u64, published.len() as u64)
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn file_listed_twice_is_downloaded_once() {
        let dir = scratch_dir("download-twice");
        let server = serve(|_| (200, b"asset".to_vec())).await;
        let download = server.download(&dir, "asset", b"asset");
        let progress = Progress::new();

        downloader()
            .fetch(vec![download.clone(), download], &progress)
            .await
            .unwrap();

        assert_eq!(server.hits(), 1);
        assert_eq!(progress.snapshot(), snapshot(5, 5));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn refused_file_does_not_stop_the_rest_of_the_batch() {
        let dir = scratch_dir("download-keep-going");
        let site = Site::open().await;
        let names: Vec<_> = (0..12).map(|index| format!("mod-{index}.jar")).collect();
        for name in &names {
            site.page(&format!("/{name}"), name.as_bytes());
        }
        let batch = || -> Vec<_> {
            let gone = std::iter::once("gone.jar");
            gone.chain(names.iter().map(String::as_str))
                .map(|name| published(&site, &dir, name))
                .collect()
        };

        let result = downloader().fetch(batch(), &Progress::new()).await;

        assert!(matches!(
            failed_files(result).as_slice(),
            [DownloadError::Status { name, status: 404 }] if name == "gone.jar"
        ));
        for name in &names {
            assert_eq!(std::fs::read(dir.join(name)).unwrap(), name.as_bytes());
        }

        site.page("/gone.jar", b"gone.jar");
        downloader().fetch(batch(), &Progress::new()).await.unwrap();

        assert_eq!(asked_for(&site, "gone.jar"), 2);
        for name in &names {
            assert_eq!(asked_for(&site, name), 1, "{name}");
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn every_file_that_failed_is_named() {
        let dir = scratch_dir("download-named");
        let site = Site::open().await;
        site.page("/create.jar", b"create.jar");
        site.page("/tampered.jar", b"something else");
        site.refuse("/busy.jar", 503, usize::MAX, None);
        let downloads = ["tampered.jar", "create.jar", "gone.jar", "busy.jar"]
            .map(|name| published(&site, &dir, name))
            .to_vec();

        let error = downloader()
            .fetch(downloads, &Progress::new())
            .await
            .unwrap_err();

        assert_eq!(
            error.to_string(),
            "could not download busy.jar, gone.jar, tampered.jar"
        );
        assert!(dir.join("create.jar").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn too_many_failed_files_stop_the_batch() {
        let dir = scratch_dir("download-limit");
        let site = Site::open().await;
        let downloads: Vec<_> = (0..40)
            .map(|index| published(&site, &dir, &format!("gone-{index}.jar")))
            .collect();

        let result = downloader().fetch(downloads, &Progress::new()).await;

        assert_eq!(failed_files(result).len(), FAILED_FILES_LIMIT);
        assert!(site.requests().len() < 40);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn failure_that_is_not_about_one_file_stops_the_batch_and_cleans_up() {
        let dir = scratch_dir("download-abort");
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let release = Arc::new(AtomicBool::new(false));
        tokio::spawn({
            let release = release.clone();
            async move {
                loop {
                    let (mut stream, _) = listener.accept().await.unwrap();
                    let release = release.clone();
                    tokio::spawn(async move {
                        if read_head(&mut stream).await.starts_with("GET /slow") {
                            return stall_halfway(&mut stream).await;
                        }
                        while !release.load(Ordering::SeqCst) {
                            tokio::time::sleep(Duration::from_millis(5)).await;
                        }
                        let answer = "HTTP/1.1 200 Answer\r\nContent-Length: 9\r\nConnection: close\r\n\r\nminecraft";
                        let _ = stream.write_all(answer.as_bytes()).await;
                    });
                }
            }
        });
        let slow = stalled(address, &dir);
        std::fs::write(dir.join("blocked"), b"a file where a folder has to be").unwrap();
        let broken = Download {
            url: format!("http://{address}/broken"),
            hosts: Hosts::Any,
            path: dir.join("blocked").join("broken"),
            size: 9,
            sha1: Sha1::of(b"minecraft"),
        };
        let progress = Progress::new();

        let batch = tokio::spawn({
            let (downloads, progress) = (vec![slow.clone(), broken], progress.clone());
            async move { downloader().fetch(downloads, &progress).await }
        });
        until(|| progress.snapshot().done > 0).await;
        assert!(part_path(&slow.path).exists());
        release.store(true, Ordering::SeqCst);

        let result = batch.await.unwrap();
        assert!(matches!(result, Err(DownloadError::Io { .. })));
        assert!(!part_path(&slow.path).exists());
        assert_eq!(progress.snapshot(), snapshot(0, STALLED_SIZE + 9));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn cancelled_batch_cleans_up_after_itself() {
        let dir = scratch_dir("download-cancel");
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            read_head(&mut stream).await;
            stall_halfway(&mut stream).await;
        });
        let download = stalled(address, &dir);
        let part = part_path(&download.path);
        let progress = Progress::new();

        let batch = tokio::spawn({
            let progress = progress.clone();
            async move { downloader().fetch(vec![download], &progress).await }
        });
        until(|| progress.snapshot().done > 0).await;
        assert!(part.exists());
        batch.abort();
        let _ = batch.await;

        until(|| progress.snapshot().done == 0).await;
        assert!(!part.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn stopped_batch_has_cleaned_up_by_the_time_it_ends() {
        let dir = scratch_dir("download-stop");
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            read_head(&mut stream).await;
            stall_halfway(&mut stream).await;
        });
        let download = stalled(address, &dir);
        let part = part_path(&download.path);
        let progress = Progress::new();
        let stop = async {
            until(|| progress.snapshot().done > 0).await;
            assert!(part.exists());
        };

        let result = downloader()
            .fetch_unless(vec![download.clone()], &progress, stop)
            .await;

        assert!(matches!(result, Err(DownloadError::Cancelled)));
        assert!(!part.exists());
        assert!(!download.path.exists());
        assert_eq!(progress.snapshot(), snapshot(0, STALLED_SIZE));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn names_that_differ_only_in_case_are_one_file_on_windows() {
        let dir = scratch_dir("download-case");
        let server = serve(|_| (200, b"asset".to_vec())).await;
        let downloads = vec![
            server.download(&dir, "Asset", b"asset"),
            server.download(&dir, "asset", b"asset"),
        ];
        let progress = Progress::new();

        downloader().fetch(downloads, &progress).await.unwrap();

        assert_eq!(server.hits(), 1);
        assert_eq!(progress.snapshot(), snapshot(5, 5));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn file_held_open_for_a_moment_is_still_replaced() {
        use std::os::windows::fs::OpenOptionsExt;

        let dir = scratch_dir("download-held");
        let server = serve(|_| (200, b"minecraft".to_vec())).await;
        let download = server.download(&dir, "client.jar", b"minecraft");
        std::fs::write(&download.path, b"minecrafT").unwrap();
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&download.path)
            .unwrap();
        tokio::spawn(async move {
            tokio::time::sleep(MOVE_WAIT * 2).await;
            drop(held);
        });

        downloader()
            .fetch(vec![download.clone()], &Progress::new())
            .await
            .unwrap();

        assert_eq!(std::fs::read(&download.path).unwrap(), b"minecraft");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn nothing_to_download_is_fine() {
        let progress = Progress::new();
        downloader().fetch(Vec::new(), &progress).await.unwrap();
        assert_eq!(progress.snapshot(), snapshot(0, 0));
    }

    fn content_file(
        url: Option<String>,
        name: &str,
        sha1: &str,
        served_by: PackFileSource,
    ) -> ContentFile {
        let source = match served_by {
            PackFileSource::Modrinth => ProjectSource::Modrinth,
            _ => ProjectSource::Curseforge,
        };
        ContentFile {
            source,
            project_id: "p".into(),
            id: "f".into(),
            file_name: name.into(),
            size: name.len() as u64,
            sha1: sha1.into(),
            page_url: "https://example.com/p/files/f".into(),
            download: ContentDownload { served_by, url },
            display_name: name.into(),
            version: None,
            release_type: ReleaseType::Release,
            published_at: None,
            game_versions: Vec::new(),
            loaders: Vec::new(),
            dependencies: Vec::new(),
            downloads: None,
            changelog: None,
        }
    }

    fn served(site: &Site, name: &str, sha1: &str, served_by: PackFileSource) -> ContentFile {
        site.page(&format!("/{name}"), name.as_bytes());
        content_file(Some(site.url(&format!("/{name}"))), name, sha1, served_by)
    }

    #[tokio::test]
    async fn content_file_from_either_site_is_refused_when_its_hash_does_not_match() {
        let dir = scratch_dir("download-content-mismatch");
        let site = Site::open().await;
        let wrong = Sha1::of(b"something else").to_string();
        let mods = dir.join("mods");
        let sodium = served(&site, "sodium.jar", &wrong, PackFileSource::Modrinth);
        let create = served(&site, "create.jar", &wrong, PackFileSource::Curseforge);
        let downloads = [
            Download::of_content(&sodium, &mods).unwrap(),
            Download::of_content(&create, &mods).unwrap(),
        ];

        let result = downloader()
            .fetch(downloads.to_vec(), &Progress::new())
            .await;

        let failed = failed_files(result);
        assert_eq!(failed.len(), 2);
        assert!(failed
            .iter()
            .all(|error| matches!(error, DownloadError::Mismatch { .. })));
        for download in &downloads {
            assert!(!download.path.exists());
            assert!(!part_path(&download.path).exists());
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn content_file_with_the_published_hash_lands_in_its_folder() {
        let dir = scratch_dir("download-content-ok");
        let site = Site::open().await;
        let right = Sha1::of(b"sodium.jar").to_string();
        let sodium = served(&site, "sodium.jar", &right, PackFileSource::Modrinth);
        let download = Download::of_content(&sodium, &dir.join("mods")).unwrap();

        downloader()
            .fetch(vec![download.clone()], &Progress::new())
            .await
            .unwrap();

        assert_eq!(download.path, dir.join("mods").join("sodium.jar"));
        assert_eq!(std::fs::read(&download.path).unwrap(), b"sodium.jar");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn content_file_without_a_source_a_hash_or_a_plain_name_has_no_download() {
        let folder = Path::new("mods");
        let right = Sha1::of(b"x").to_string();
        let url = Some("https://example.com/x.jar".to_owned());

        let manual = content_file(None, "x.jar", &right, PackFileSource::Manual);
        assert_eq!(
            Download::of_content(&manual, folder).unwrap_err(),
            ContentDownloadError::Manual
        );
        for unknown in [
            PackFileSource::Other("mirror".into()),
            PackFileSource::Manual,
        ] {
            let unlisted = content_file(url.clone(), "x.jar", &right, unknown);
            assert_eq!(
                Download::of_content(&unlisted, folder).unwrap_err(),
                ContentDownloadError::Manual
            );
        }
        let unhashed = content_file(
            url.clone(),
            "x.jar",
            "not-a-hash",
            PackFileSource::Curseforge,
        );
        assert_eq!(
            Download::of_content(&unhashed, folder).unwrap_err(),
            ContentDownloadError::Hash(InvalidSha1)
        );
        let with_control = format!("a{}b.jar", char::from(7));
        for name in [
            "../x.jar",
            "a/b.jar",
            "",
            ".",
            "..",
            "C:\\x.jar",
            "mod.jar:stream",
            with_control.as_str(),
        ] {
            let misnamed = content_file(url.clone(), name, &right, PackFileSource::Curseforge);
            assert_eq!(
                Download::of_content(&misnamed, folder).unwrap_err(),
                ContentDownloadError::Name,
                "{name:?}"
            );
        }
    }

    fn address(text: &str) -> Url {
        Url::parse(text).unwrap()
    }

    async fn redirecting(target: String) -> SocketAddr {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                read_head(&mut stream).await;
                let head = format!(
                    "HTTP/1.1 302 Found\r\nLocation: {target}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(head.as_bytes()).await;
            }
        });
        address
    }

    async fn redirecting_to_itself() -> Server {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let server = Server {
            address: listener.local_addr().unwrap(),
            hits: Arc::default(),
            peak: Arc::default(),
        };
        let (address, hits) = (server.address, server.hits.clone());
        tokio::spawn(async move {
            loop {
                let (mut stream, _) = listener.accept().await.unwrap();
                hits.fetch_add(1, Ordering::SeqCst);
                read_head(&mut stream).await;
                let head = format!(
                    "HTTP/1.1 302 Found\r\nLocation: http://{address}/again\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                );
                let _ = stream.write_all(head.as_bytes()).await;
            }
        });
        server
    }

    fn refused(result: Result<(), DownloadError>) -> Vec<String> {
        failed_files(result)
            .into_iter()
            .map(|error| match error {
                DownloadError::Address { name } => name,
                other => panic!("expected a refused address, got {other:?}"),
            })
            .collect()
    }

    #[test]
    fn hosts_are_those_of_the_source_the_app_names() {
        let sources = [
            (Some(PackFileSource::Curseforge), Hosts::Curseforge),
            (Some(PackFileSource::CurseforgeCdn), Hosts::Curseforge),
            (Some(PackFileSource::Modrinth), Hosts::Modrinth),
            (Some(PackFileSource::Storage), Hosts::Storage),
            (Some(PackFileSource::Manual), Hosts::Unknown),
            (Some(PackFileSource::Other("mirror".into())), Hosts::Unknown),
            (None, Hosts::Listed),
        ];
        for (source, hosts) in sources {
            assert_eq!(Hosts::of(source.as_ref()), hosts, "{source:?}");
        }

        let right = Sha1::of(b"x").to_string();
        let url = Some("https://cdn.modrinth.com/data/x/versions/y/x.jar".to_owned());
        let file = content_file(url, "x.jar", &right, PackFileSource::Modrinth);
        let download = Download::of_content(&file, Path::new("mods")).unwrap();
        assert_eq!(download.hosts, Hosts::Modrinth);
    }

    #[test]
    fn only_https_on_a_host_of_the_source_is_asked() {
        let guard = Guard::default();
        let edge = "https://edge.forgecdn.net/files/1/2/a.jar";
        let media = "https://mediafilez.forgecdn.net/files/1/2/a.jar";
        let modrinth = "https://cdn.modrinth.com/data/a/versions/b/a.jar";
        let sandbox = "https://sandbox.createrington.com/files/7";
        let allowed = [
            (Hosts::Curseforge, edge),
            (Hosts::Curseforge, media),
            (
                Hosts::Curseforge,
                "https://edge.forgecdn.net:443/files/a.jar",
            ),
            (Hosts::Curseforge, "https://EDGE.forgecdn.net/files/a.jar"),
            (Hosts::Modrinth, modrinth),
            (Hosts::Storage, sandbox),
            (Hosts::Listed, edge),
            (Hosts::Listed, modrinth),
            (Hosts::Listed, sandbox),
            (Hosts::ModrinthPack, modrinth),
            (
                Hosts::ModrinthPack,
                "https://github.com/CaffeineMC/sodium/releases/download/v1/a.jar",
            ),
            (
                Hosts::ModrinthPack,
                "https://raw.githubusercontent.com/a/b/main/a.jar",
            ),
            (
                Hosts::ModrinthPack,
                "https://gitlab.com/a/b/-/releases/v1/downloads/a.jar",
            ),
            (Hosts::Any, "http://127.0.0.1:8080/a.jar"),
        ];
        for (hosts, text) in allowed {
            assert!(guard.allows(hosts, &address(text)), "{hosts:?} {text}");
        }
        let refused = [
            (Hosts::Curseforge, modrinth),
            (Hosts::Curseforge, sandbox),
            (Hosts::Modrinth, edge),
            (Hosts::Modrinth, "https://modrinth.com/a.jar"),
            (Hosts::Storage, "https://createrington.com/files/7"),
            (Hosts::Storage, media),
            (Hosts::Curseforge, "http://edge.forgecdn.net/files/a.jar"),
            (
                Hosts::Curseforge,
                "https://edge.forgecdn.net:8443/files/a.jar",
            ),
            (
                Hosts::Curseforge,
                "https://user@edge.forgecdn.net/files/a.jar",
            ),
            (
                Hosts::Curseforge,
                "https://edge.forgecdn.net@example.com/a.jar",
            ),
            (
                Hosts::Curseforge,
                "https://edge.forgecdn.net.example.com/a.jar",
            ),
            (Hosts::Curseforge, "https://forgecdn.net/files/a.jar"),
            (
                Hosts::Curseforge,
                "https://evil-edge.forgecdn.net/files/a.jar",
            ),
            (Hosts::Curseforge, "https://edge.forgecdn.net./files/a.jar"),
            (Hosts::Listed, "https://example.com/a.jar"),
            (Hosts::Listed, "https://127.0.0.1/a.jar"),
            (Hosts::Listed, "https://localhost/a.jar"),
            (Hosts::Listed, "http://127.0.0.1:8080/a.jar"),
            (Hosts::Listed, "ftp://cdn.modrinth.com/a.jar"),
            (
                Hosts::Listed,
                "https://github.com/a/b/releases/download/v1/a.jar",
            ),
            (Hosts::ModrinthPack, edge),
            (Hosts::ModrinthPack, sandbox),
            (Hosts::ModrinthPack, "https://modrinth.com/a.jar"),
            (Hosts::ModrinthPack, "https://gist.github.com/a/b/a.jar"),
            (
                Hosts::ModrinthPack,
                "http://github.com/a/b/releases/download/v1/a.jar",
            ),
            (Hosts::Unknown, edge),
            (Hosts::Unknown, modrinth),
            (Hosts::Unknown, sandbox),
        ];
        for (hosts, text) in refused {
            assert!(!guard.allows(hosts, &address(text)), "{hosts:?} {text}");
        }
        let github = address("https://github.com/a/b/releases/download/v1/a.jar");
        assert!(guard.follows(
            &github,
            &address("https://objects.githubusercontent.com/github-production-release-asset/1?x=y")
        ));
        assert!(guard.follows(
            &github,
            &address(
                "https://release-assets.githubusercontent.com/github-production-release-asset/1"
            )
        ));
        assert!(!guard.follows(&github, &address("https://example.com/a.jar")));
        assert!(!guard.follows(&address(modrinth), &github));

        let unreadable = Download {
            url: "edge.forgecdn.net/files/a.jar".into(),
            hosts: Hosts::Curseforge,
            path: PathBuf::from("a.jar"),
            size: 1,
            sha1: Sha1::of(b"a"),
        };
        assert!(!guard.admits(&unreadable));
        assert!(guard.admits(&Download {
            hosts: Hosts::Any,
            ..unreadable
        }));
    }

    #[test]
    fn a_redirect_stays_with_the_hosts_of_the_source_it_started_from() {
        let guard = Guard::default();
        let edge = address("https://edge.forgecdn.net/files/1/2/a.jar");
        let media = address("https://mediafilez.forgecdn.net/files/1/2/a.jar");
        let modrinth = address("https://cdn.modrinth.com/data/a/versions/b/a.jar");
        let sandbox = address("https://sandbox.createrington.com/files/7");

        assert!(guard.follows(&edge, &media));
        assert!(guard.follows(&modrinth, &modrinth));
        assert!(guard.follows(&sandbox, &sandbox));
        assert!(!guard.follows(&edge, &modrinth));
        assert!(!guard.follows(&edge, &sandbox));
        assert!(!guard.follows(&modrinth, &media));
        assert!(!guard.follows(&sandbox, &address("https://example.com/7")));
        assert!(!guard.follows(
            &edge,
            &address("http://mediafilez.forgecdn.net/files/1/2/a.jar")
        ));
        assert!(!guard.follows(&edge, &address("http://127.0.0.1/a.jar")));
        assert!(!guard.follows(&address("https://example.com/a.jar"), &media));
    }

    #[tokio::test]
    async fn an_address_off_the_list_is_refused_before_anything_is_asked() {
        let dir = scratch_dir("download-refused-address");
        let site = Site::open().await;
        site.page("/a.jar", b"a.jar");
        site.page("/b.jar", b"b.jar");
        let listed = |name: &str, hosts| Download {
            hosts,
            ..published(&site, &dir, name)
        };

        let strict = Downloader::guarded_for_tests(Guard::default(), None);
        let result = strict
            .fetch(
                vec![
                    listed("a.jar", Hosts::Curseforge),
                    listed("b.jar", Hosts::Listed),
                ],
                &Progress::new(),
            )
            .await;
        assert_eq!(refused(result), ["a.jar", "b.jar"]);

        let result = downloader()
            .fetch(vec![listed("a.jar", Hosts::Unknown)], &Progress::new())
            .await;
        assert_eq!(refused(result), ["a.jar"]);

        assert!(site.requests().is_empty(), "{:?}", site.requests());
        assert!(!dir.join("a.jar").exists());
        assert!(!dir.join("b.jar").exists());

        strict
            .fetch(vec![listed("a.jar", Hosts::Any)], &Progress::new())
            .await
            .unwrap();
        downloader()
            .fetch(vec![listed("b.jar", Hosts::Modrinth)], &Progress::new())
            .await
            .unwrap();
        assert_eq!(site.requests(), ["/a.jar", "/b.jar"]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_redirect_to_another_host_is_refused_and_one_within_the_hosts_followed() {
        let dir = scratch_dir("download-redirect");
        let site = Site::open().await;
        site.page("/a.jar", b"a.jar");
        let target = site.url("/a.jar");
        let within = redirecting(target.clone()).await;
        let away = redirecting(target.replace("127.0.0.1", "localhost")).await;
        let through = |server: SocketAddr| Download {
            url: format!("http://{server}/a.jar"),
            hosts: Hosts::Curseforge,
            ..published(&site, &dir, "a.jar")
        };

        let result = downloader()
            .fetch(vec![through(away)], &Progress::new())
            .await;
        assert_eq!(refused(result), ["a.jar"]);
        assert!(site.requests().is_empty(), "{:?}", site.requests());
        assert!(!dir.join("a.jar").exists());

        downloader()
            .fetch(vec![through(within)], &Progress::new())
            .await
            .unwrap();
        assert_eq!(site.requests(), ["/a.jar"]);
        assert_eq!(std::fs::read(dir.join("a.jar")).unwrap(), b"a.jar");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn storage_files_are_taken_from_the_app_of_this_build() {
        let staging = Guard {
            app: Some(address("https://dev.createrington.com")),
            test_server: false,
        };
        let file = "https://dev.createrington.com/api/launcher/packs/files/7";
        let snapshot = "https://dev.createrington.com/api/launcher/packs/files/snapshot/3";
        let sandbox = "https://sandbox.createrington.com/files/7";
        for (hosts, text) in [
            (Hosts::Storage, file),
            (Hosts::Storage, snapshot),
            (Hosts::Storage, sandbox),
            (Hosts::Listed, file),
        ] {
            assert!(staging.allows(hosts, &address(text)), "{hosts:?} {text}");
        }
        let refused = [
            (
                Hosts::Storage,
                "https://createrington.com/api/launcher/packs/files/7",
            ),
            (
                Hosts::Storage,
                "http://dev.createrington.com/api/launcher/packs/files/7",
            ),
            (
                Hosts::Storage,
                "https://dev.createrington.com:8443/api/launcher/packs/files/7",
            ),
            (
                Hosts::Storage,
                "https://user@dev.createrington.com/api/launcher/packs/files/7",
            ),
            (
                Hosts::Storage,
                "https://dev.createrington.com.example.com/api/launcher/packs/files/7",
            ),
            (Hosts::Curseforge, file),
            (Hosts::Modrinth, file),
            (Hosts::ModrinthPack, file),
            (Hosts::Unknown, file),
        ];
        for (hosts, text) in refused {
            assert!(!staging.allows(hosts, &address(text)), "{hosts:?} {text}");
        }
        assert!(!staging.follows(&address(file), &address(snapshot)));
        assert!(staging.follows(&address(sandbox), &address(file)));
        assert!(!staging.follows(&address(file), &address("https://example.com/7")));
        assert!(!staging.follows(
            &address(file),
            &address("https://cdn.modrinth.com/data/a/versions/b/a.jar")
        ));

        let storage = |url: &str, hosts| Download {
            url: url.into(),
            hosts,
            path: PathBuf::from("7"),
            size: 1,
            sha1: Sha1::of(b"a"),
        };
        assert!(staging.asks_the_app(&storage(file, Hosts::Storage)));
        assert!(staging.asks_the_app(&storage(file, Hosts::Listed)));
        assert!(!staging.asks_the_app(&storage(sandbox, Hosts::Storage)));
        assert!(!staging.asks_the_app(&storage(file, Hosts::Curseforge)));
        assert!(!staging.asks_the_app(&storage(file, Hosts::Any)));

        let development = Guard {
            app: Some(address("http://localhost:5001")),
            test_server: false,
        };
        let local = "http://localhost:5001/api/launcher/packs/files/7";
        assert!(development.allows(Hosts::Storage, &address(local)));
        assert!(development.asks_the_app(&storage(local, Hosts::Storage)));
        assert!(!development.allows(
            Hosts::Storage,
            &address("http://localhost:5002/api/launcher/packs/files/7")
        ));
        assert!(!development.allows(
            Hosts::Storage,
            &address("https://localhost:5001/api/launcher/packs/files/7")
        ));
        assert!(!development.allows(Hosts::Storage, &address(file)));

        let without_app = Guard::default();
        assert!(!without_app.allows(Hosts::Storage, &address(file)));
        assert!(without_app.allows(Hosts::Storage, &address(sandbox)));
    }

    /// A session whose bearer is renewed each time the app refuses the current one.
    struct Tokens(AtomicUsize);

    impl Tokens {
        fn current(&self) -> String {
            format!("token-{}", self.0.load(Ordering::SeqCst))
        }
    }

    impl AppSession for Tokens {
        fn bearer(
            &self,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = Option<String>> + Send + '_>>
        {
            Box::pin(async move { Some(self.current()) })
        }

        fn refused<'a>(
            &'a self,
            bearer: &'a str,
        ) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
            Box::pin(async move {
                if bearer == self.current() {
                    self.0.fetch_add(1, Ordering::SeqCst);
                }
            })
        }
    }

    fn app_at(site: &Site) -> Downloader {
        let guard = Guard {
            app: Some(address(&site.url(""))),
            test_server: true,
        };
        let session: Arc<dyn AppSession> = Arc::new(Tokens(AtomicUsize::new(1)));
        Downloader::guarded_for_tests(guard, Some((build(), session)))
    }

    fn head_of(site: &Site, page: &str) -> Vec<String> {
        let line = format!("get {page} ");
        site.heads()
            .into_iter()
            .filter(|head| head.starts_with(&line))
            .collect()
    }

    #[tokio::test]
    async fn storage_file_on_the_app_is_asked_for_as_the_player_and_a_curseforge_file_is_not() {
        let dir = scratch_dir("download-app-session");
        let site = Site::open().await;
        site.page("/files/7", b"storage.jar");
        site.page("/a.jar", b"a.jar");
        let storage = Download {
            url: site.url("/files/7"),
            hosts: Hosts::Storage,
            path: dir.join("storage.jar"),
            size: 11,
            sha1: Sha1::of(b"storage.jar"),
        };
        let curseforge = Download {
            hosts: Hosts::Curseforge,
            ..published(&site, &dir, "a.jar")
        };

        app_at(&site)
            .fetch(vec![storage.clone(), curseforge.clone()], &Progress::new())
            .await
            .unwrap();

        let [to_app] = head_of(&site, "/files/7").try_into().unwrap();
        assert!(
            to_app.contains("\r\nauthorization: bearer token-1\r\n"),
            "{to_app}"
        );
        assert!(
            to_app.contains("\r\nx-launcher-version: 0.2.0\r\n"),
            "{to_app}"
        );
        assert!(
            to_app.contains("\r\nx-launcher-platform: windows-x86_64\r\n"),
            "{to_app}"
        );
        let [to_curseforge] = head_of(&site, "/a.jar").try_into().unwrap();
        assert!(!to_curseforge.contains("authorization:"), "{to_curseforge}");
        assert!(!to_curseforge.contains("x-launcher-"), "{to_curseforge}");
        assert_eq!(std::fs::read(&storage.path).unwrap(), b"storage.jar");
        assert_eq!(std::fs::read(&curseforge.path).unwrap(), b"a.jar");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn session_the_app_refuses_is_renewed_once() {
        let dir = scratch_dir("download-app-renew");
        let site = Site::open().await;
        site.page("/files/7", b"storage.jar");
        site.refuse("/files/7", 401, 1, None);
        let storage = Download {
            url: site.url("/files/7"),
            hosts: Hosts::Storage,
            path: dir.join("storage.jar"),
            size: 11,
            sha1: Sha1::of(b"storage.jar"),
        };

        app_at(&site)
            .fetch(vec![storage.clone()], &Progress::new())
            .await
            .unwrap();

        let [first, second] = head_of(&site, "/files/7").try_into().unwrap();
        assert!(
            first.contains("\r\nauthorization: bearer token-1\r\n"),
            "{first}"
        );
        assert!(
            second.contains("\r\nauthorization: bearer token-2\r\n"),
            "{second}"
        );
        assert_eq!(std::fs::read(&storage.path).unwrap(), b"storage.jar");

        site.refuse("/files/7", 401, usize::MAX, None);
        let again = Download {
            path: dir.join("again.jar"),
            ..storage
        };
        let result = app_at(&site).fetch(vec![again], &Progress::new()).await;

        assert!(matches!(
            failed_files(result).as_slice(),
            [DownloadError::Status { status: 401, .. }]
        ));
        assert_eq!(head_of(&site, "/files/7").len(), 4);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn storage_file_without_an_app_session_is_asked_for_once_without_a_bearer() {
        let dir = scratch_dir("download-app-no-session");
        let site = Site::open().await;
        site.page("/files/7", b"storage.jar");
        site.refuse("/files/7", 401, usize::MAX, None);
        let guard = Guard {
            app: Some(address(&site.url(""))),
            test_server: true,
        };
        let downloader = Downloader::guarded_for_tests(guard, Some((build(), Arc::new(NoSession))));
        let storage = Download {
            url: site.url("/files/7"),
            hosts: Hosts::Storage,
            path: dir.join("storage.jar"),
            size: 11,
            sha1: Sha1::of(b"storage.jar"),
        };

        let result = downloader
            .fetch(vec![storage.clone()], &Progress::new())
            .await;

        assert!(matches!(
            failed_files(result).as_slice(),
            [DownloadError::Status { status: 401, .. }]
        ));
        let [only] = head_of(&site, "/files/7").try_into().unwrap();
        assert!(!only.contains("authorization:"), "{only}");
        assert!(only.contains("\r\nx-launcher-version: 0.2.0\r\n"), "{only}");
        assert!(!storage.path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_redirect_from_the_app_is_not_followed() {
        let dir = scratch_dir("download-app-redirect");
        let site = Site::open().await;
        site.page("/files/7", b"storage.jar");
        let app = redirecting(site.url("/files/7")).await;
        let guard = Guard {
            app: Some(address(&format!("http://{app}"))),
            test_server: true,
        };
        let session: Arc<dyn AppSession> = Arc::new(Tokens(AtomicUsize::new(1)));
        let downloader = Downloader::guarded_for_tests(guard, Some((build(), session)));
        let storage = Download {
            url: format!("http://{app}/files/7"),
            hosts: Hosts::Storage,
            path: dir.join("storage.jar"),
            size: 11,
            sha1: Sha1::of(b"storage.jar"),
        };

        let result = downloader.fetch(vec![storage], &Progress::new()).await;

        assert_eq!(refused(result), ["storage.jar"]);
        assert!(site.requests().is_empty(), "{:?}", site.requests());
        assert!(!dir.join("storage.jar").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_chain_of_redirects_is_given_up_after_the_limit_and_not_tried_again() {
        let dir = scratch_dir("download-redirect-limit");
        let server = redirecting_to_itself().await;
        let download = Download {
            hosts: Hosts::Curseforge,
            ..server.download(&dir, "a.jar", b"a.jar")
        };

        let result = downloader().fetch(vec![download], &Progress::new()).await;

        assert_eq!(refused(result), ["a.jar"]);
        assert_eq!(server.hits(), 1 + REDIRECT_LIMIT);
        assert!(!dir.join("a.jar").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
