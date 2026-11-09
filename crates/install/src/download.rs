use std::{
    collections::{hash_map::Entry, HashMap},
    fmt, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::Duration,
};

use launcher_api::{AppSession, Build, ContentFile, PackFileSource};
use reqwest::Url;
use serde::Serialize;
use tokio::{fs, task::JoinError};

use crate::{
    hash::{InvalidSha1, Sha1},
    retry,
};

mod fetch;

pub use fetch::Downloader;

const FAILED_FILES_LIMIT: usize = 8;
/// A file that does not match its published hash or size is fetched once more, for a corrupted transfer, and then given up: a wrong publication does not mend itself.
const MISMATCH_RETRIES: u32 = 1;
const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const READ_TIMEOUT: Duration = Duration::from_secs(30);
/// A body that brings fewer bytes than this over one window is a trickle, and its attempt is cut. Low enough for a slow line shared by every worker.
const LEAST_PACE: u64 = 1024;
const PACE_WINDOW: Duration = Duration::from_secs(60);
pub(crate) const PART_SUFFIX: &str = ".part";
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

/// How many files a batch downloads at once: each one holds a connection from its first byte to its last. A count outside the range is moved to its nearest end.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(transparent)]
pub struct ParallelDownloads(u32);

impl ParallelDownloads {
    /// The count a launcher starts with.
    pub const DEFAULT: u32 = 16;
    /// The fewest files in flight a player can choose.
    pub const LEAST: u32 = 1;
    /// The most files in flight a player can choose.
    pub const MOST: u32 = 64;

    /// The count within the range nearest to `wanted`.
    pub fn nearest(wanted: u64) -> Self {
        Self(wanted.clamp(Self::LEAST.into(), Self::MOST.into()) as u32)
    }

    pub fn count(self) -> u32 {
        self.0
    }

    pub fn is_default(&self) -> bool {
        self.0 == Self::DEFAULT
    }
}

impl Default for ParallelDownloads {
    fn default() -> Self {
        Self(Self::DEFAULT)
    }
}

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

pub(crate) async fn is_in_place(download: &Download) -> bool {
    match fs::metadata(&download.path).await {
        Ok(found) if found.is_file() && found.len() == download.size => {}
        _ => return false,
    }
    matches!(Sha1::of_file(&download.path).await, Ok(sha1) if sha1 == download.sha1)
}

#[cfg(test)]
mod tests;
