use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tokio::fs;

use crate::{
    download::{Batch, Download, Downloader, Hosts},
    error::InstallError,
    layout::safe_relative,
    marker::{self, InstalledFile, Newer, Recorded, Shared, Versioned},
    mojang::{Mojang, RuntimeEntry},
    progress::Progress,
};

pub(crate) const JAVA_DIR: &str = "java";

/// A Java runtime the launcher installed for itself and that still has all its files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JavaRuntime {
    /// Mojang's name for the runtime, as a Minecraft version asks for it.
    pub component: String,
    pub version: String,
    pub home: PathBuf,
}

impl JavaRuntime {
    /// The program that runs the game. On Windows the one that opens no console window.
    pub fn executable(&self) -> PathBuf {
        let name = if cfg!(windows) { "javaw.exe" } else { "java" };
        self.home.join("bin").join(name)
    }
}

#[derive(Serialize, Deserialize)]
struct JavaRecord {
    version: String,
    files: Vec<InstalledFile>,
    /// The paths of the files that must carry the executable bit. A record written before the bit was set has none: on Unix such a runtime counts as not installed, so it is checked and installed again, which downloads nothing that is in place.
    #[serde(default)]
    executables: Option<Vec<String>>,
}

impl Versioned for JavaRecord {
    const FORMAT: u32 = 1;
}

/// Whether every file that was recorded as a program still has its executable bit. A record that names no programs cannot say, so it fails.
#[cfg(unix)]
async fn executables_in_place(home: &Path, executables: Option<&[String]>) -> bool {
    use std::os::unix::fs::PermissionsExt;

    let Some(executables) = executables else {
        return false;
    };
    for path in executables {
        let executable = fs::metadata(home.join(path))
            .await
            .is_ok_and(|found| found.permissions().mode() & 0o100 != 0);
        if !executable {
            return false;
        }
    }
    true
}

/// Windows has no executable bit.
#[cfg(windows)]
async fn executables_in_place(_home: &Path, _executables: Option<&[String]>) -> bool {
    true
}

#[cfg(unix)]
async fn make_executable(home: &Path, executables: &[String]) -> Result<(), InstallError> {
    use std::os::unix::fs::PermissionsExt;

    for path in executables {
        fs::set_permissions(home.join(path), std::fs::Permissions::from_mode(0o755))
            .await
            .map_err(InstallError::Disk)?;
    }
    Ok(())
}

#[cfg(windows)]
async fn make_executable(_home: &Path, _executables: &[String]) -> Result<(), InstallError> {
    Ok(())
}

struct Place {
    home: PathBuf,
    marker: PathBuf,
}

fn place(shared: &Path, component: &str) -> Result<Place, InstallError> {
    let name = safe_relative(component)
        .filter(|name| name.components().count() == 1)
        .ok_or(InstallError::UnsafePath)?;
    let java = shared.join(JAVA_DIR);
    Ok(Place {
        home: java.join(&name),
        marker: java.join(format!("{component}.json")),
    })
}

/// Every runtime that is installed with all its files, by component.
pub(crate) async fn runtimes(shared: &Path) -> Result<Vec<JavaRuntime>, InstallError> {
    let mut components = Vec::new();
    match fs::read_dir(shared.join(JAVA_DIR)).await {
        Ok(mut entries) => {
            while let Some(entry) = entries.next_entry().await.map_err(InstallError::Disk)? {
                let path = entry.path();
                let is_marker = path
                    .extension()
                    .is_some_and(|extension| extension == "json");
                if let Some(component) = path.file_stem().filter(|_| is_marker) {
                    components.push(component.to_string_lossy().into_owned());
                }
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(InstallError::Disk(error)),
    }
    components.sort_unstable();
    let mut runtimes = Vec::new();
    for component in components {
        if let Some(runtime) = installed(shared, &component).await? {
            runtimes.push(runtime);
        }
    }
    Ok(runtimes)
}

pub(crate) async fn installed(
    shared: &Path,
    component: &str,
) -> Result<Option<JavaRuntime>, InstallError> {
    let place = place(shared, component)?;
    let Some(found) = marker::read_shared::<JavaRecord>(&place.marker).await? else {
        return Ok(None);
    };
    if !marker::files_in_place(&place.home, found.record.files).await {
        log::warn!("Java ({component}) has lost files");
        marker::discard(&place.marker, found.newer).await?;
        return Ok(None);
    }
    if !executables_in_place(&place.home, found.record.executables.as_deref()).await {
        log::warn!("Java ({component}) has a program without the executable bit");
        marker::discard(&place.marker, found.newer).await?;
        return Ok(None);
    }
    Ok(Some(JavaRuntime {
        component: component.to_owned(),
        version: found.record.version,
        home: place.home,
    }))
}

pub(crate) async fn recorded(
    shared: &Path,
    component: &str,
) -> Result<Option<Recorded>, InstallError> {
    let place = place(shared, component)?;
    let found = marker::read_shared::<JavaRecord>(&place.marker).await?;
    Ok(found.map(|found| Recorded {
        name: format!("Java ({component})"),
        base: place.home,
        marker: place.marker,
        files: found.record.files,
        newer: found.newer,
    }))
}

/// Where the marker of the runtime `component` is.
pub(crate) fn marker_of(shared: &Path, component: &str) -> Result<PathBuf, InstallError> {
    Ok(place(shared, component)?.marker)
}

/// The files the marker at `marker` lists, relative to the runtime's own folder.
pub(crate) async fn listed(marker: &Path) -> Result<Option<Shared<Vec<InstalledFile>>>, Newer> {
    let found = marker::read_shared::<JavaRecord>(marker).await?;
    Ok(found.map(|found| found.map(|record| record.files)))
}

/// Everything a Java runtime still needs, worked out before the first file is downloaded.
pub(crate) struct JavaPlan {
    batch: Batch,
    folders: Vec<PathBuf>,
    marker: PathBuf,
    record: JavaRecord,
    runtime: JavaRuntime,
}

/// `None` when the runtime is installed.
pub(crate) async fn plan(
    shared: &Path,
    downloader: &Downloader,
    mojang: &Mojang,
    component: &str,
) -> Result<Option<JavaPlan>, InstallError> {
    if installed(shared, component).await?.is_some() {
        return Ok(None);
    }
    let place = place(shared, component)?;
    let (version, manifest) = mojang.java_runtime(downloader, component).await?;

    let mut folders = Vec::new();
    let mut downloads = Vec::new();
    let mut files = Vec::new();
    let mut executables = Vec::new();
    for (path, entry) in manifest.files {
        let target = place
            .home
            .join(safe_relative(&path).ok_or(InstallError::UnsafePath)?);
        match entry {
            RuntimeEntry::Directory => folders.push(target),
            RuntimeEntry::File {
                executable,
                downloads: sources,
            } => {
                if executable {
                    executables.push(path.clone());
                }
                files.push(InstalledFile {
                    path,
                    size: sources.raw.size,
                    sha1: sources.raw.sha1,
                });
                downloads.push(Download {
                    url: sources.raw.url,
                    hosts: Hosts::Any,
                    path: target,
                    size: sources.raw.size,
                    sha1: sources.raw.sha1,
                });
            }
            RuntimeEntry::Other => {
                log::warn!("skipping {path} of {component}: neither a file nor a directory")
            }
        }
    }

    Ok(Some(JavaPlan {
        batch: Batch::new(downloads),
        folders,
        marker: place.marker,
        runtime: JavaRuntime {
            component: component.to_owned(),
            version: version.clone(),
            home: place.home,
        },
        record: JavaRecord {
            version,
            files,
            executables: Some(executables),
        },
    }))
}

impl JavaPlan {
    pub(crate) fn size(&self) -> u64 {
        self.batch.size()
    }

    pub(crate) async fn install(
        self,
        downloader: &Downloader,
        progress: &Progress,
    ) -> Result<JavaRuntime, InstallError> {
        for folder in &self.folders {
            fs::create_dir_all(folder)
                .await
                .map_err(InstallError::Disk)?;
        }
        downloader.run(self.batch, progress).await?;
        if let Some(executables) = &self.record.executables {
            make_executable(&self.runtime.home, executables).await?;
        }
        marker::write(&self.marker, &self.record)
            .await
            .map_err(InstallError::Disk)?;
        log::info!(
            "installed Java {} ({})",
            self.runtime.version,
            self.runtime.component
        );
        Ok(self.runtime)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::json;

    use super::*;
    use crate::{
        hash::Sha1,
        testing::{scratch_dir, Site},
    };

    pub(crate) const COMPONENT: &str = "java-runtime-delta";
    const PLATFORM: &str = "windows-x64";

    async fn install(
        shared: &Path,
        downloader: &Downloader,
        mojang: &Mojang,
        component: &str,
        progress: &Progress,
    ) -> Result<JavaRuntime, InstallError> {
        let Some(plan) = plan(shared, downloader, mojang, component).await? else {
            return Ok(installed(shared, component).await?.unwrap());
        };
        progress.expect(plan.size());
        plan.install(downloader, progress).await
    }

    pub(crate) fn publish_runtime(site: &Site, files: &[(&str, &[u8])]) -> Mojang {
        let mut entries = serde_json::Map::new();
        entries.insert("bin".into(), json!({"type": "directory"}));
        entries.insert("legal".into(), json!({"type": "directory"}));
        for (path, body) in files {
            let page = format!("/objects/{path}");
            site.page(&page, body);
            entries.insert(
                (*path).into(),
                json!({"type": "file", "executable": true, "downloads": {"raw": {
                    "url": site.url(&page),
                    "size": body.len(),
                    "sha1": Sha1::of(body).to_string(),
                }}}),
            );
        }
        publish_manifest(site, &json!({"files": entries}))
    }

    pub(crate) fn publish_manifest(site: &Site, manifest: &serde_json::Value) -> Mojang {
        let manifest = serde_json::to_vec(manifest).unwrap();
        site.page("/runtime/manifest.json", &manifest);
        let index = json!({PLATFORM: {COMPONENT: [{
            "manifest": {
                "url": site.url("/runtime/manifest.json"),
                "sha1": Sha1::of(&manifest).to_string(),
                "size": manifest.len(),
            },
            "version": {"name": "21.0.7", "released": "2025-05-19T08:34:42+00:00"},
        }], "jre-legacy": []}, "gamecore": {COMPONENT: []}});
        site.page("/all.json", &serde_json::to_vec(&index).unwrap());
        Mojang {
            version_manifest_url: site.url("/version_manifest_v2.json"),
            java_runtimes_url: site.url("/all.json"),
            resources_url: site.url("/resources"),
            platform: Some(PLATFORM),
        }
    }

    const FILES: &[(&str, &[u8])] = &[
        ("bin/java.exe", b"java"),
        ("bin/javaw.exe", b"javaw"),
        ("lib/modules", b"modules of the runtime"),
    ];

    #[cfg(unix)]
    fn mode(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;

        std::fs::metadata(path).unwrap().permissions().mode() & 0o777
    }

    #[cfg(unix)]
    fn set_mode(path: &Path, mode: u32) {
        use std::os::unix::fs::PermissionsExt;

        std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
    }

    #[tokio::test]
    async fn record_written_before_formats_were_numbered_is_still_read() {
        let dir = scratch_dir("java-format-1");
        let path = dir.join("java-runtime-delta.json");
        std::fs::write(&path, include_str!("fixtures/format-1/java.json")).unwrap();

        let record = marker::read::<JavaRecord>(&path).await.unwrap().unwrap();

        assert_eq!(record.executables, None);
        assert_eq!(record.version, "21.0.7");
        assert_eq!(record.files.len(), 2);
        assert_eq!(
            record.files[0].path,
            "bin/api-ms-win-core-console-l1-1-0.dll"
        );
        assert_eq!(record.files[0].size, 22136);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn runtime_is_installed_with_its_folders_and_a_record() {
        let shared = scratch_dir("java-install");
        let site = Site::open().await;
        let mojang = publish_runtime(&site, FILES);
        let progress = Progress::new();

        assert_eq!(installed(&shared, COMPONENT).await.unwrap(), None);
        let runtime = install(
            &shared,
            &Downloader::for_tests(),
            &mojang,
            COMPONENT,
            &progress,
        )
        .await
        .unwrap();

        let home = shared.join("java").join(COMPONENT);
        assert_eq!(runtime.home, home);
        assert_eq!(runtime.version, "21.0.7");
        assert!(runtime.executable().starts_with(home.join("bin")));
        assert_eq!(std::fs::read(home.join("bin/javaw.exe")).unwrap(), b"javaw");
        assert_eq!(
            std::fs::read(home.join("lib/modules")).unwrap(),
            b"modules of the runtime"
        );
        assert!(home.join("legal").is_dir());
        assert_eq!(progress.snapshot().done, 31);
        assert_eq!(progress.snapshot().total, 31);
        assert_eq!(installed(&shared, COMPONENT).await.unwrap(), Some(runtime));
        let _ = std::fs::remove_dir_all(&shared);
    }

    #[tokio::test]
    async fn installed_runtime_asks_the_servers_nothing() {
        let shared = scratch_dir("java-again");
        let site = Site::open().await;
        let mojang = publish_runtime(&site, FILES);
        let downloader = Downloader::for_tests();
        let first = install(&shared, &downloader, &mojang, COMPONENT, &Progress::new())
            .await
            .unwrap();
        let requests = site.requests().len();

        let progress = Progress::new();
        let second = install(&shared, &downloader, &mojang, COMPONENT, &progress)
            .await
            .unwrap();

        assert_eq!(second, first);
        assert_eq!(site.requests().len(), requests);
        assert_eq!(progress.snapshot().total, 0);
        let _ = std::fs::remove_dir_all(&shared);
    }

    #[tokio::test]
    async fn runtime_that_lost_a_file_is_installed_again() {
        let shared = scratch_dir("java-damaged");
        let site = Site::open().await;
        let mojang = publish_runtime(&site, FILES);
        let downloader = Downloader::for_tests();
        let runtime = install(&shared, &downloader, &mojang, COMPONENT, &Progress::new())
            .await
            .unwrap();
        let requests = site.requests().len();

        std::fs::remove_file(runtime.home.join("lib/modules")).unwrap();
        assert_eq!(installed(&shared, COMPONENT).await.unwrap(), None);
        assert!(!shared
            .join("java")
            .join(format!("{COMPONENT}.json"))
            .exists());

        install(&shared, &downloader, &mojang, COMPONENT, &Progress::new())
            .await
            .unwrap();
        assert!(runtime.home.join("lib/modules").is_file());
        let asked: Vec<_> = site.requests().split_off(requests);
        assert_eq!(
            asked,
            [
                "/all.json",
                "/runtime/manifest.json",
                "/objects/lib/modules"
            ]
        );

        std::fs::write(runtime.home.join("bin/java.exe"), b"shorter").unwrap();
        assert_eq!(installed(&shared, COMPONENT).await.unwrap(), None);
        let _ = std::fs::remove_dir_all(&shared);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn program_gets_the_executable_bit_and_a_runtime_without_it_is_installed_again() {
        let shared = scratch_dir("java-executable");
        let site = Site::open().await;
        let (java, modules): (&[u8], &[u8]) = (b"java", b"modules of the runtime");
        site.page("/objects/bin/java", java);
        site.page("/objects/lib/modules", modules);
        let published = |page: &str, body: &[u8]| {
            json!({
                "url": site.url(page),
                "size": body.len(),
                "sha1": Sha1::of(body).to_string(),
            })
        };
        let mojang = publish_manifest(
            &site,
            &json!({"files": {
                "bin": {"type": "directory"},
                "lib": {"type": "directory"},
                "bin/java": {"type": "file", "executable": true, "downloads": {
                    "raw": published("/objects/bin/java", java),
                }},
                "lib/modules": {"type": "file", "downloads": {
                    "raw": published("/objects/lib/modules", modules),
                }},
            }}),
        );
        let downloader = Downloader::for_tests();

        let runtime = install(&shared, &downloader, &mojang, COMPONENT, &Progress::new())
            .await
            .unwrap();

        assert_eq!(mode(&runtime.executable()), 0o755);
        assert_eq!(mode(&runtime.home.join("lib/modules")) & 0o111, 0);
        let requests = site.requests().len();

        set_mode(&runtime.executable(), 0o644);
        assert_eq!(installed(&shared, COMPONENT).await.unwrap(), None);
        assert!(!shared
            .join("java")
            .join(format!("{COMPONENT}.json"))
            .exists());

        install(&shared, &downloader, &mojang, COMPONENT, &Progress::new())
            .await
            .unwrap();
        assert_eq!(mode(&runtime.executable()), 0o755);
        let asked: Vec<_> = site.requests().split_off(requests);
        assert_eq!(asked, ["/all.json", "/runtime/manifest.json"]);
        assert_eq!(installed(&shared, COMPONENT).await.unwrap(), Some(runtime));
        let _ = std::fs::remove_dir_all(&shared);
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn runtime_recorded_before_the_bit_was_kept_is_installed_again() {
        let shared = scratch_dir("java-before-the-bit");
        let site = Site::open().await;
        let mojang = publish_runtime(&site, FILES);
        let downloader = Downloader::for_tests();
        let runtime = install(&shared, &downloader, &mojang, COMPONENT, &Progress::new())
            .await
            .unwrap();
        let marker = shared.join("java").join(format!("{COMPONENT}.json"));
        let mut record: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&marker).unwrap()).unwrap();
        record.as_object_mut().unwrap().remove("executables");
        std::fs::write(&marker, serde_json::to_vec(&record).unwrap()).unwrap();
        set_mode(&runtime.home.join("bin/java.exe"), 0o644);

        assert_eq!(installed(&shared, COMPONENT).await.unwrap(), None);
        let again = install(&shared, &downloader, &mojang, COMPONENT, &Progress::new())
            .await
            .unwrap();

        assert_eq!(again, runtime);
        assert_eq!(mode(&runtime.home.join("bin/java.exe")), 0o755);
        let record: serde_json::Value =
            serde_json::from_slice(&std::fs::read(&marker).unwrap()).unwrap();
        assert_eq!(record["format"], json!(1));
        assert_eq!(
            record["executables"],
            json!(["bin/java.exe", "bin/javaw.exe", "lib/modules"])
        );
        let _ = std::fs::remove_dir_all(&shared);
    }

    #[tokio::test]
    async fn interrupted_install_continues_where_it_stopped() {
        let shared = scratch_dir("java-resume");
        let site = Site::open().await;
        let mojang = publish_runtime(&site, FILES);
        site.remove("/objects/lib/modules");
        let downloader = Downloader::for_tests();

        let failed = install(&shared, &downloader, &mojang, COMPONENT, &Progress::new()).await;
        assert!(matches!(failed, Err(InstallError::Downloads(names)) if names == ["modules"]));
        assert_eq!(installed(&shared, COMPONENT).await.unwrap(), None);

        site.page("/objects/lib/modules", b"modules of the runtime");
        let progress = Progress::new();
        install(&shared, &downloader, &mojang, COMPONENT, &progress)
            .await
            .unwrap();

        let asked_for = |page: &str| {
            site.requests()
                .iter()
                .filter(|request| request.as_str() == page)
                .count()
        };
        assert_eq!(asked_for("/objects/bin/java.exe"), 1);
        assert_eq!(asked_for("/objects/bin/javaw.exe"), 1);
        assert_eq!(progress.snapshot().done, 31);
        assert!(installed(&shared, COMPONENT).await.unwrap().is_some());
        let _ = std::fs::remove_dir_all(&shared);
    }

    #[tokio::test]
    async fn file_outside_the_runtime_folder_is_refused() {
        let shared = scratch_dir("java-escape");
        let site = Site::open().await;
        site.page("/objects/evil", b"evil");
        let source = json!({"raw": {
            "url": site.url("/objects/evil"),
            "size": 4,
            "sha1": Sha1::of(b"evil").to_string(),
        }});
        let downloader = Downloader::for_tests();

        for path in ["../../evil.exe", "/evil.exe", "bin/../../../evil.exe"] {
            let mojang = publish_manifest(
                &site,
                &json!({"files": {
                    "bin": {"type": "directory"},
                    path: {"type": "file", "downloads": source},
                }}),
            );
            let result = install(&shared, &downloader, &mojang, COMPONENT, &Progress::new()).await;
            assert!(matches!(result, Err(InstallError::UnsafePath)), "{path}");
        }
        assert!(!site.requests().contains(&"/objects/evil".to_owned()));
        assert!(!shared.join("java").exists());
        assert_eq!(installed(&shared, COMPONENT).await.unwrap(), None);

        let mojang = publish_runtime(&site, FILES);
        for component in ["../java", "a/b", ""] {
            let result = install(&shared, &downloader, &mojang, component, &Progress::new()).await;
            assert!(
                matches!(result, Err(InstallError::UnsafePath)),
                "{component}"
            );
        }
        let _ = std::fs::remove_dir_all(&shared);
    }

    #[tokio::test]
    async fn runtime_mojang_does_not_offer_is_reported() {
        let shared = scratch_dir("java-missing");
        let site = Site::open().await;
        let mojang = publish_runtime(&site, FILES);
        let downloader = Downloader::for_tests();

        for component in ["java-runtime-omega", "jre-legacy"] {
            let result = install(&shared, &downloader, &mojang, component, &Progress::new()).await;
            assert!(
                matches!(result, Err(InstallError::NoRuntime)),
                "{component}"
            );
        }

        for platform in [None, Some("linux-arm64")] {
            let mojang = Mojang {
                platform,
                ..publish_runtime(&site, FILES)
            };
            let result = install(&shared, &downloader, &mojang, COMPONENT, &Progress::new()).await;
            assert!(
                matches!(result, Err(InstallError::NoRuntime)),
                "{platform:?}"
            );
        }
        assert!(!shared.join("java").exists());
        let _ = std::fs::remove_dir_all(&shared);
    }

    #[tokio::test]
    async fn manifest_that_does_not_match_the_index_is_refused() {
        let shared = scratch_dir("java-tampered");
        let site = Site::open().await;
        let mojang = publish_runtime(&site, FILES);
        site.page("/runtime/manifest.json", br#"{"files":{}}"#);

        let result = install(
            &shared,
            &Downloader::for_tests(),
            &mojang,
            COMPONENT,
            &Progress::new(),
        )
        .await;

        assert!(matches!(result, Err(InstallError::Mismatch)));
        assert_eq!(installed(&shared, COMPONENT).await.unwrap(), None);
        let _ = std::fs::remove_dir_all(&shared);
    }
}
