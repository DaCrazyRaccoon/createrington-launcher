mod abandon;
mod adding;
mod archive;
mod cache;
mod carry;
mod catalog;
mod cfpack;
mod content;
mod content_import;
mod disk;
mod download;
mod error;
mod fabric;
mod files;
mod forge;
mod hash;
mod history;
mod identify;
mod inspect;
mod installer;
mod installers;
mod instance;
mod java;
mod job;
mod kept;
mod latest;
mod layout;
mod listing;
mod loader;
mod lock;
mod manage;
pub mod marker;
mod maven;
mod metadata;
mod minecraft;
mod modpack;
mod mojang;
mod mrpack;
mod pack;
mod plan;
mod processors;
mod profile;
mod progress;
mod retry;
mod rules;
mod runs;
mod runtime;
pub mod sqlite;
mod storage;
mod tidy;
mod upkeep;
mod versions;
mod world_lock;

pub use adding::{
    ContentAdding, ContentInstalled, ContentPlan, DependencyState, PlannedDependency,
};
pub use cache::{
    CacheError, CachedFile, CachedInspection, CachedProject, CachedUpdate, ProjectCache,
};
pub use carry::{Carry, Carrying};
pub use catalog::{PackCatalog, PackFilePreview, PackHit, PackHits};
pub use content::{
    logo, AddedFile, AddedSource, Choice, ChoiceOf, ContentEntry, ContentItem, ContentOrigin,
    EntryKind, Replacement,
};
pub use content_import::{ContentImport, ImportFile, ImportVerdict};
pub use download::{
    AppHost, ContentDownloadError, Download, DownloadError, Downloader, Hosts, ParallelDownloads,
};
pub use error::{InstallError, InstallFailure, InstallFailureKind, ManualFile};
pub use hash::curseforge_fingerprint;
pub use hash::{InvalidSha1, Sha1};
pub use history::{
    DownloadAction, DownloadEntry, DownloadHistory, DownloadItem, DownloadKind, DownloadStatus,
    HistoryError,
};
pub use inspect::{FileInfo, MAX_LOGO_BYTES};
pub use installer::{InstallStatus, Installer, RunningDownload, Step, Waiting};
pub use installers::{Installers, PackSites, SetupError};
pub use instance::{Instance, InstanceId, InstanceProject, Instances, Origin};
pub use java::JavaRuntime;
pub use layout::Layout;
pub use listing::{Contents, ContentsListing};
pub use loader::{Loader, LoaderKind, LoaderVersion};
pub use lock::SharedLock;
pub use manage::{
    ContentHit, ContentHits, ContentManager, ContentUpdate, ContentUpdates, ContentVersions,
    InstalledProject, RemovePlan,
};
pub use marker::InstalledFile;
pub use minecraft::client_jar_path;
pub use modpack::Modpack;
pub use pack::{InstallOutcome, Replaced};
pub use profile::LaunchProfile;
pub use progress::{Progress, ProgressSnapshot};
pub use runs::{InstanceStatus, RunningDownloads, RunsChange};
pub use storage::{InstanceUsage, StorageUsage};
pub use tidy::Tidied;
pub use upkeep::{clear_marked_webview, CacheUsage};
pub use versions::{PackAction, PackState, PackVersion, PackVersions, ReleaseGame, Versions};
pub use world_lock::{is_world_open, SESSION_LOCK};

#[cfg(test)]
pub(crate) mod testing {
    use std::{
        collections::{HashMap, HashSet},
        future::Future,
        io::Write,
        net::SocketAddr,
        path::{Path, PathBuf},
        pin::Pin,
        sync::{Arc, Mutex, OnceLock},
        time::Duration,
    };

    use launcher_api::{AppSession, Build};
    use tokio::{
        io::{AsyncReadExt, AsyncWriteExt},
        net::TcpListener,
    };

    use crate::download::AppHost;

    const HELD_PAGE_CHECK: Duration = Duration::from_millis(5);

    /// Nobody is signed in at the app.
    pub(crate) struct NoSession;

    impl AppSession for NoSession {
        fn bearer(&self) -> Pin<Box<dyn Future<Output = Option<String>> + Send + '_>> {
            Box::pin(async { None })
        }

        fn refused<'a>(&'a self, _: &'a str) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
            Box::pin(async {})
        }
    }

    pub(crate) fn build() -> Build {
        Build {
            version: "0.2.0".into(),
            platform: "windows-x86_64".into(),
        }
    }

    /// The app of this build, with nobody signed in at it.
    pub(crate) fn no_app() -> AppHost {
        AppHost {
            base_url: launcher_core::config::api_base_url().to_owned(),
            build: build(),
            session: Arc::new(NoSession),
        }
    }

    #[derive(Default)]
    struct Pages {
        bodies: HashMap<String, Vec<u8>>,
        held: HashSet<String>,
        refusals: HashMap<String, Refusal>,
        requests: Vec<String>,
        heads: Vec<String>,
    }

    struct Refusal {
        status: u16,
        times: usize,
        wait: Option<u64>,
    }

    impl Pages {
        fn answer(&mut self, path: &str) -> (u16, String, Vec<u8>) {
            if let Some(refusal) = self.refusals.get_mut(path).filter(|left| left.times > 0) {
                refusal.times -= 1;
                let wait = refusal
                    .wait
                    .map(|seconds| format!("Retry-After: {seconds}\r\n"));
                return (refusal.status, wait.unwrap_or_default(), Vec::new());
            }
            let without_query = path.split('?').next().unwrap_or(path);
            match self
                .bodies
                .get(path)
                .or_else(|| self.bodies.get(without_query))
            {
                Some(body) => (200, String::new(), body.clone()),
                None => (404, String::new(), Vec::new()),
            }
        }
    }

    pub(crate) struct Site {
        address: SocketAddr,
        pages: Arc<Mutex<Pages>>,
    }

    impl Site {
        pub(crate) async fn open() -> Self {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let site = Self {
                address: listener.local_addr().unwrap(),
                pages: Arc::default(),
            };
            let pages = site.pages.clone();
            tokio::spawn(async move {
                loop {
                    let (mut stream, _) = listener.accept().await.unwrap();
                    let pages = pages.clone();
                    tokio::spawn(async move {
                        let mut request = Vec::new();
                        let mut chunk = [0u8; 1024];
                        while !request.windows(4).any(|window| window == b"\r\n\r\n") {
                            let read = stream.read(&mut chunk).await.unwrap_or(0);
                            if read == 0 {
                                return;
                            }
                            request.extend_from_slice(&chunk[..read]);
                        }
                        let request = String::from_utf8_lossy(&request).into_owned();
                        let path = request.split(' ').nth(1).unwrap_or_default().to_owned();
                        {
                            let mut pages = pages.lock().unwrap();
                            pages.requests.push(path.clone());
                            pages.heads.push(request.clone());
                        }
                        while pages.lock().unwrap().held.contains(&path) {
                            tokio::time::sleep(HELD_PAGE_CHECK).await;
                        }
                        let (status, wait, body) = pages.lock().unwrap().answer(&path);
                        let head = format!(
                            "HTTP/1.1 {status} Answer\r\nContent-Length: {}\r\n{wait}Connection: close\r\n\r\n",
                            body.len()
                        );
                        let _ = stream.write_all(head.as_bytes()).await;
                        let _ = stream.write_all(&body).await;
                    });
                }
            });
            site
        }

        pub(crate) fn url(&self, path: &str) -> String {
            format!("http://{}{path}", self.address)
        }

        pub(crate) fn page(&self, path: &str, body: &[u8]) {
            let mut pages = self.pages.lock().unwrap();
            pages.bodies.insert(path.to_owned(), body.to_vec());
        }

        pub(crate) fn body(&self, path: &str) -> Vec<u8> {
            let pages = self.pages.lock().unwrap();
            pages.bodies.get(path).cloned().unwrap_or_default()
        }

        pub(crate) fn remove(&self, path: &str) {
            self.pages.lock().unwrap().bodies.remove(path);
        }

        /// The next `times` requests for `path` are answered with `status`, and with a `Retry-After` of `wait` seconds when it is given.
        pub(crate) fn refuse(&self, path: &str, status: u16, times: usize, wait: Option<u64>) {
            let refusal = Refusal {
                status,
                times,
                wait,
            };
            let mut pages = self.pages.lock().unwrap();
            pages.refusals.insert(path.to_owned(), refusal);
        }

        /// A request for `path` gets no answer until `release`.
        pub(crate) fn hold(&self, path: &str) {
            self.pages.lock().unwrap().held.insert(path.to_owned());
        }

        pub(crate) fn release(&self, path: &str) {
            self.pages.lock().unwrap().held.remove(path);
        }

        pub(crate) fn requests(&self) -> Vec<String> {
            self.pages.lock().unwrap().requests.clone()
        }

        /// The request lines and headers of every request, in order, lowercased.
        pub(crate) fn heads(&self) -> Vec<String> {
            let pages = self.pages.lock().unwrap();
            pages
                .heads
                .iter()
                .map(|head| head.to_ascii_lowercase())
                .collect()
        }
    }

    pub(crate) fn archive_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        archive_with(zip::CompressionMethod::Stored, entries)
    }

    /// A zip whose entries are compressed, as the packs of both sites are.
    pub(crate) fn deflated_archive_of(entries: &[(&str, &[u8])]) -> Vec<u8> {
        archive_with(zip::CompressionMethod::Deflated, entries)
    }

    fn archive_with(method: zip::CompressionMethod, entries: &[(&str, &[u8])]) -> Vec<u8> {
        let mut archive = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        let options = zip::write::SimpleFileOptions::default().compression_method(method);
        for (name, contents) in entries {
            archive.start_file(*name, options).unwrap();
            archive.write_all(contents).unwrap();
        }
        archive.finish().unwrap().into_inner()
    }

    #[cfg(windows)]
    const FAKE_JAVA: (&str, &str) = (
        "java.cmd",
        "@echo off\r\n>> \"..\\calls.txt\" echo %*\r\n:next\r\nif \"%~1\"==\"\" exit /b 0\r\nif \"%~1\"==\"--fail-if-exists\" if exist \"%~2\" exit /b 3\r\nif \"%~1\"==\"--wait-for\" goto wait\r\nif \"%~1\"==\"--output\" (\r\n  if not exist \"%~dp2\" mkdir \"%~dp2\"\r\n  > \"%~2\" echo made\r\n)\r\n:step\r\nshift\r\ngoto next\r\n:wait\r\nif exist \"%~2\" goto step\r\nping -n 1 127.0.0.1 > nul\r\ngoto wait\r\n",
    );
    #[cfg(not(windows))]
    const FAKE_JAVA: (&str, &str) = (
        "java.sh",
        "#!/bin/sh\necho \"$*\" >> ../calls.txt\nwhile [ $# -gt 0 ]; do\n  case \"$1\" in\n    --fail-if-exists) [ -e \"$2\" ] && exit 3;;\n    --wait-for) while [ ! -e \"$2\" ]; do sleep 0.05; done;;\n    --output) mkdir -p \"$(dirname \"$2\")\"; echo made > \"$2\";;\n  esac\n  shift\ndone\nexit 0\n",
    );

    /// A program that stands in for Java. It notes each call in `calls.txt` in the folder above the one it runs in, writes a file for `--output <path>`, fails for `--fail-if-exists <path>` when that path exists and goes no further for `--wait-for <path>` until that path exists.
    pub(crate) fn fake_java() -> PathBuf {
        static JAVA: OnceLock<PathBuf> = OnceLock::new();
        JAVA.get_or_init(|| {
            let path = scratch_dir("fake-java").join(FAKE_JAVA.0);
            std::fs::write(&path, FAKE_JAVA.1).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            path
        })
        .clone()
    }

    /// The calls of the fake Java that ran in a folder below `folder`.
    pub(crate) fn calls(folder: &Path) -> Vec<String> {
        let calls = std::fs::read_to_string(folder.join("calls.txt")).unwrap_or_default();
        calls.lines().map(str::to_owned).collect()
    }

    pub(crate) fn scratch_dir(test: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("launcher-install-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
