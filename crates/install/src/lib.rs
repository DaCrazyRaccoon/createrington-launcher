#![cfg_attr(not(test), warn(clippy::too_many_lines))]

mod abandon;
mod adding;
mod archive;
mod busy;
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
mod part;
mod placing;
mod plan;
mod processors;
mod profile;
mod progress;
mod project_key;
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
pub use cache::{CachedFile, CachedInspection, CachedProject, CachedUpdate, ProjectCache};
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
    ContentHit, ContentHits, ContentManager, ContentUpdate, ContentUpdateRow, ContentUpdateRows,
    ContentUpdates, ContentVersions, InstalledProject, RemovePlan,
};
pub use marker::InstalledFile;
pub use minecraft::client_jar_path;
pub use modpack::Modpack;
pub use pack::{InstallOutcome, Replaced};
pub use profile::LaunchProfile;
pub use progress::{Progress, ProgressSnapshot};
pub use project_key::ProjectKey;
pub use runs::{InstanceStatus, RunningDownloads, RunsChange};
pub use storage::{InstanceUsage, StorageUsage};
pub use tidy::Tidied;
pub use upkeep::{clear_marked_webview, CacheUsage};
pub use versions::{PackAction, PackState, PackVersion, PackVersions, ReleaseGame, Versions};
pub use world_lock::{is_world_open, SESSION_LOCK};

#[cfg(test)]
pub(crate) mod testing {
    use std::{
        future::Future,
        io::Write,
        path::{Path, PathBuf},
        pin::Pin,
    };

    use launcher_api::{
        AppSession, Build, ContentDependency, ContentDownload, ContentFile, ContentKind,
        PackFileSource, Project, ProjectSource, ReleaseType,
    };
    pub(crate) use launcher_testing::Site;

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

    /// A project named after its `slug` that says nothing else about itself. A test sets what it reads on top, with struct update.
    pub(crate) fn project(
        source: ProjectSource,
        id: &str,
        slug: &str,
        kind: ContentKind,
    ) -> Project {
        Project {
            source,
            id: id.into(),
            slug: slug.into(),
            kind,
            name: slug.into(),
            summary: None,
            author: None,
            icon_url: None,
            url: String::new(),
            latest_files: Vec::new(),
        }
    }

    /// The project the fake pack of the tests is published as, under `name`.
    pub(crate) fn pack_project(name: &str) -> Project {
        Project {
            name: name.into(),
            summary: Some("A synthetic test pack".into()),
            author: Some("author".into()),
            icon_url: Some("https://media.example/pack.png".into()),
            url: "https://www.curseforge.com/minecraft/modpacks/createrington-pack".into(),
            ..project(
                ProjectSource::Curseforge,
                "995001",
                "createrington-pack",
                ContentKind::named("modpack"),
            )
        }
    }

    /// A release file shown under its file name that says nothing else about itself: no size, no hash, no page, nobody serves it. A test sets what it reads on top, with struct update.
    pub(crate) fn content_file(
        source: ProjectSource,
        project_id: &str,
        id: &str,
        file_name: &str,
    ) -> ContentFile {
        ContentFile {
            source,
            project_id: project_id.into(),
            id: id.into(),
            file_name: file_name.into(),
            size: 0,
            sha1: String::new(),
            page_url: String::new(),
            download: ContentDownload {
                served_by: PackFileSource::Manual,
                url: None,
            },
            display_name: file_name.into(),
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

    /// What a file depends on: each project of `source` by its id, and whether it is required.
    pub(crate) fn dependencies_on(
        source: &ProjectSource,
        projects: &[(&str, bool)],
    ) -> Vec<ContentDependency> {
        projects
            .iter()
            .map(|(project_id, required)| ContentDependency {
                source: source.clone(),
                project_id: (*project_id).into(),
                required: *required,
            })
            .collect()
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

    /// A program in `dir` that stands in for Java. It notes each call in `calls.txt` in the folder above the one it runs in, writes a file for `--output <path>`, fails for `--fail-if-exists <path>` when that path exists and goes no further for `--wait-for <path>` until that path exists.
    pub(crate) fn fake_java(dir: &Path) -> PathBuf {
        let folder = dir.join("fake-java");
        std::fs::create_dir_all(&folder).unwrap();
        let path = folder.join(FAKE_JAVA.0);
        std::fs::write(&path, FAKE_JAVA.1).unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        path
    }

    /// The calls of the fake Java that ran in a folder below `folder`.
    pub(crate) fn calls(folder: &Path) -> Vec<String> {
        let calls = std::fs::read_to_string(folder.join("calls.txt")).unwrap_or_default();
        calls.lines().map(str::to_owned).collect()
    }
}
