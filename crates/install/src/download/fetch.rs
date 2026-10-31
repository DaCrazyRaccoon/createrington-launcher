use std::{
    future::Future,
    mem,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc, Mutex, PoisonError,
    },
    time::{Duration, Instant},
};

use launcher_api::{AppSession, Build};
use reqwest::{redirect, Client, Url};
use sha1::Digest;
use tokio::{
    fs::{self, File},
    io::AsyncWriteExt,
    task::JoinSet,
};

use crate::{
    error::with_causes,
    hash::Sha1,
    progress::Progress,
    retry::{self, Failed, Waits, RETRIES},
};

use super::{
    is_in_place, move_into_place, name_of, part_path, AppHost, Batch, Download, DownloadError,
    Guard, Hosts, ParallelDownloads, CONNECT_TIMEOUT, FAILED_FILES_LIMIT, LEAST_PACE,
    MISMATCH_RETRIES, PACE_WINDOW, READ_TIMEOUT, REDIRECT_LIMIT,
};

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

/// The least a file's body has to keep coming at once its head has arrived: fewer bytes than `least` over one `window` (or than the body still owed, when that is less), and the attempt is cut as a trickle. A connection that brings nothing at all is cut by the read timeout.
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

/// The bytes of a body that came in since the window was opened, and how many it still owed then.
struct Window {
    opened: Instant,
    bytes: u64,
    owed: u64,
}

impl Window {
    fn open(owed: u64) -> Self {
        Self {
            opened: Instant::now(),
            bytes: 0,
            owed,
        }
    }

    /// Whether the body keeps the pace: counts `length` more bytes, and once the window is over, judges it and opens the next.
    fn keeps(&mut self, pace: Pace, length: u64) -> bool {
        self.bytes += length;
        if self.opened.elapsed() < pace.window {
            return true;
        }
        let kept = self.bytes >= pace.least.min(self.owed);
        *self = Self::open(self.owed.saturating_sub(self.bytes));
        kept
    }
}

/// Downloads files to disk and lets none into place that does not match its hash. A file of the app or of a content site is only asked for on the hosts of its source, see `Hosts`.
pub struct Downloader {
    clients: Clients,
    waits: Waits,
    pace: Pace,
    parallel: AtomicU32,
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
            parallel: AtomicU32::new(ParallelDownloads::DEFAULT),
        })
    }

    /// Chooses how many files the batches from now on download at once. A batch under way keeps its count.
    pub fn set_parallel(&self, count: ParallelDownloads) {
        self.parallel.store(count.count(), Ordering::Relaxed);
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
    pub(super) fn guarded_for_tests(
        guard: Guard,
        app: Option<(Build, Arc<dyn AppSession>)>,
    ) -> Self {
        Self {
            clients: Clients::new(guard, app, Client::builder).unwrap(),
            waits: Waits::for_tests(),
            pace: Pace::new(),
            parallel: AtomicU32::new(ParallelDownloads::DEFAULT),
        }
    }

    #[cfg(test)]
    pub(super) fn paced_for_tests() -> Self {
        Self {
            pace: Pace::for_tests(),
            ..Self::for_tests()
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
        let parallel = self.parallel.load(Ordering::Relaxed) as usize;
        let workers = parallel.min(batch.downloads.len());
        progress.expect_files(batch.downloads.len());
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
                        Ok(()) => {
                            progress.advance_file();
                            continue;
                        }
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
    let mut window = Window::open(download.size);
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
