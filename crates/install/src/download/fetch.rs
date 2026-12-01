use std::{
    future::Future,
    io::SeekFrom,
    mem,
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU32, Ordering},
        Arc, Mutex, PoisonError,
    },
    time::{Duration, Instant},
};

use launcher_api::{AppSession, Build};
use launcher_core::{causes::with_causes, http::client_builder};
use reqwest::{
    header::{
        HeaderValue, ACCEPT_RANGES, CONTENT_ENCODING, CONTENT_RANGE, ETAG, IF_RANGE, LAST_MODIFIED,
        RANGE,
    },
    redirect, Client, Response, StatusCode, Url,
};
use sha1::Digest;
use tokio::{
    fs::{self, File, OpenOptions},
    io::{AsyncSeekExt, AsyncWriteExt},
    task::JoinSet,
};

use crate::{
    hash::Sha1,
    progress::Progress,
    retry::{self, Failed, Waits, RETRIES},
};

use super::{
    is_in_place, move_into_place, name_of, part_path, AppHost, Batch, Download, DownloadError,
    Guard, Hosts, ParallelDownloads, FAILED_FILES_LIMIT, LEAST_PACE, MISMATCH_RETRIES, PACE_WINDOW,
    READ_TIMEOUT, REDIRECT_LIMIT,
};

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

    fn app_for(&self, download: &Download) -> Option<&AppClient> {
        self.app
            .as_ref()
            .filter(|_| self.guard.asks_the_app(download))
    }
}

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
pub(crate) struct Downloader {
    clients: Clients,
    waits: Waits,
    pace: Pace,
    parallel: AtomicU32,
}

impl Downloader {
    /// `app` is where this build's storage files come from. An address of it that cannot be read leaves the storage files to the sandbox alone.
    pub(crate) fn new(app: AppHost) -> Result<Self, reqwest::Error> {
        let builder = || client_builder().read_timeout(READ_TIMEOUT);
        let address = Url::parse(&app.base_url)
            .inspect_err(|error| {
                log::warn!(
                    "the app's address cannot be read ({error}), its storage files are only taken from the sandbox"
                )
            })
            .ok();
        let guard = Guard {
            app: address,
            #[cfg(test)]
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
    pub(crate) fn set_parallel(&self, count: ParallelDownloads) {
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
    pub(crate) async fn fetch(
        &self,
        downloads: Vec<Download>,
        progress: &Progress,
    ) -> Result<(), DownloadError> {
        self.fetch_unless(downloads, progress, std::future::pending())
            .await
    }

    /// Like `fetch`, and gives up as soon as `stop` completes: the files under way are dropped and their parts removed before the batch ends with `Cancelled`, so nothing of them is left when the caller goes on.
    pub(crate) async fn fetch_unless(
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
    let mut part = Part::new(download, progress);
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
        let attempted = receive(via, download, &mut part, pace).await;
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
        if mismatched || part.resumes_at(download.size).is_none() {
            part.discard().await;
        }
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

struct Part<'a> {
    path: PathBuf,
    progress: &'a Progress,
    received: u64,
    hasher: sha1::Sha1,
    validator: Option<HeaderValue>,
    in_place: bool,
}

impl<'a> Part<'a> {
    fn new(download: &Download, progress: &'a Progress) -> Self {
        Self {
            path: part_path(&download.path),
            progress,
            received: 0,
            hasher: sha1::Sha1::new(),
            validator: None,
            in_place: false,
        }
    }

    fn resumes_at(&self, size: u64) -> Option<(u64, HeaderValue)> {
        let validator = self.validator.clone()?;
        (self.received > 0 && self.received < size).then_some((self.received, validator))
    }

    fn start_over(&mut self) {
        self.progress.retreat(self.received);
        self.received = 0;
        self.hasher = sha1::Sha1::new();
        self.validator = None;
    }

    async fn discard(&mut self) {
        self.start_over();
        let _ = fs::remove_file(&self.path).await;
    }
}

impl Drop for Part<'_> {
    fn drop(&mut self) {
        if !self.in_place {
            self.progress.retreat(self.received);
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

fn resumable_by(response: &Response) -> Option<HeaderValue> {
    let headers = response.headers();
    let takes_ranges = headers
        .get(ACCEPT_RANGES)
        .is_some_and(|ranges| ranges.as_bytes().eq_ignore_ascii_case(b"bytes"));
    if !takes_ranges || headers.contains_key(CONTENT_ENCODING) {
        return None;
    }
    headers
        .get(ETAG)
        .filter(|etag| !etag.as_bytes().starts_with(b"W/"))
        .or_else(|| headers.get(LAST_MODIFIED))
        .cloned()
}

fn range_start(response: &Response) -> Option<u64> {
    let range = response.headers().get(CONTENT_RANGE)?.to_str().ok()?;
    let (start, _) = range.strip_prefix("bytes ")?.split_once('-')?;
    start.trim().parse().ok()
}

async fn open_at(path: &Path, length: u64) -> std::io::Result<File> {
    let mut file = OpenOptions::new().write(true).open(path).await?;
    file.set_len(length).await?;
    file.seek(SeekFrom::Start(length)).await?;
    Ok(file)
}

#[derive(Clone, Copy)]
struct Via<'a> {
    http: &'a Client,
    on_app: bool,
    bearer: Option<&'a str>,
}

async fn receive(
    via: Via<'_>,
    download: &Download,
    part: &mut Part<'_>,
    pace: Pace,
) -> Result<(), Failed<DownloadError>> {
    let resumes_at = part.resumes_at(download.size);
    let response = ask(via, download, resumes_at.as_ref()).await?;
    let goes_on = resume(&response, download, part, resumes_at)?;
    write(response, download, part, pace, goes_on).await?;
    put_in_place(download, part).await?;
    Ok(())
}

fn network_error(download: &Download, source: reqwest::Error) -> DownloadError {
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
}

fn io_error(path: &Path) -> impl FnOnce(std::io::Error) -> DownloadError {
    let path = path.to_owned();
    move |source| DownloadError::Io { path, source }
}

fn mismatch(download: &Download) -> DownloadError {
    DownloadError::Mismatch {
        name: name_of(download),
    }
}

async fn ask(
    via: Via<'_>,
    download: &Download,
    resumes_at: Option<&(u64, HeaderValue)>,
) -> Result<Response, Failed<DownloadError>> {
    let mut request = via.http.get(&download.url);
    if let Some(bearer) = via.bearer {
        request = request.bearer_auth(bearer);
    }
    if let Some((offset, validator)) = resumes_at {
        request = request
            .header(RANGE, format!("bytes={offset}-"))
            .header(IF_RANGE, validator);
    }
    let response = request
        .send()
        .await
        .map_err(|source| network_error(download, source))?;
    let status = response.status();
    if status.is_redirection() && via.on_app {
        return Err(DownloadError::Address {
            name: name_of(download),
        }
        .into());
    }
    if status == StatusCode::RANGE_NOT_SATISFIABLE && resumes_at.is_some() {
        return Err(mismatch(download).into());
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
    Ok(response)
}

fn resume(
    response: &Response,
    download: &Download,
    part: &mut Part<'_>,
    resumes_at: Option<(u64, HeaderValue)>,
) -> Result<bool, DownloadError> {
    if response.status() == StatusCode::PARTIAL_CONTENT {
        let Some((offset, _)) =
            resumes_at.filter(|(offset, _)| range_start(response) == Some(*offset))
        else {
            return Err(mismatch(download));
        };
        log::info!(
            "download of {} goes on at {offset} of {} bytes",
            download.path.display(),
            download.size
        );
        return Ok(true);
    }
    if resumes_at.is_some() {
        log::info!(
            "the server sends {} whole again, its {} bytes so far are dropped",
            download.path.display(),
            part.received
        );
    }
    part.start_over();
    part.validator = resumable_by(response);
    Ok(false)
}

async fn write(
    mut response: Response,
    download: &Download,
    part: &mut Part<'_>,
    pace: Pace,
    goes_on: bool,
) -> Result<(), DownloadError> {
    let path = &part.path.clone();
    if let Some(parent) = download.path.parent() {
        fs::create_dir_all(parent).await.map_err(io_error(parent))?;
    }
    let mut file = if goes_on {
        open_at(path, part.received).await
    } else {
        File::create(path).await
    }
    .map_err(io_error(path))?;
    let written = write_chunks(&mut response, &mut file, download, part, pace).await;
    let flushed = file.flush().await.map_err(io_error(path));
    let on_disk = match (&written, &flushed) {
        // The record that lists this file is trusted by size from then on: after a power cut a file that was not synced can have its size and other bytes.
        (Ok(()), Ok(())) => file.sync_all().await.map_err(io_error(path)),
        _ => Ok(()),
    };
    drop(file);
    written?;
    flushed?;
    on_disk
}

async fn write_chunks(
    response: &mut Response,
    file: &mut File,
    download: &Download,
    part: &mut Part<'_>,
    pace: Pace,
) -> Result<(), DownloadError> {
    let mut window = Window::open(download.size.saturating_sub(part.received));
    let network = |source| network_error(download, source);
    while let Some(chunk) = response.chunk().await.map_err(network)? {
        let length = chunk.len() as u64;
        if part.received + length > download.size {
            return Err(mismatch(download));
        }
        file.write_all(&chunk).await.map_err(io_error(&part.path))?;
        part.hasher.update(&chunk);
        part.received += length;
        part.progress.advance(length);
        if !window.keeps(pace, length) {
            log::warn!(
                "download of {} is cut at {} of {} bytes: fewer than {} bytes came in {} s",
                download.path.display(),
                part.received,
                download.size,
                pace.least,
                pace.window.as_secs_f32()
            );
            return Err(DownloadError::TooSlow {
                name: name_of(download),
            });
        }
    }
    Ok(())
}

async fn put_in_place(download: &Download, part: &mut Part<'_>) -> Result<(), DownloadError> {
    let whole = Sha1::from(mem::take(&mut part.hasher));
    if part.received != download.size || whole != download.sha1 {
        return Err(mismatch(download));
    }
    move_into_place(&part.path, &download.path)
        .await
        .map_err(io_error(&download.path))?;
    part.in_place = true;
    Ok(())
}
