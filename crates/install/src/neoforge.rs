use std::{
    io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use tokio::fs;

use crate::{
    archive::{self, Extract},
    download::{write_in_place, Batch, Downloader},
    error::InstallError,
    files::Files,
    hash::Sha1,
    layout::safe_relative,
    loader::LoaderMetadata,
    marker::{self, InstalledFile, Recorded, Versioned},
    metadata::{fetch_bytes, fetch_bytes_within},
    minecraft::{self, CLIENT_FILE, LIBRARIES_DIR},
    mojang::{Argument, VersionMetadata},
    processors::{self, InstallProfile, Places, Run},
    progress::Progress,
    rules,
};

pub(crate) const MAVEN_URL: &str = "https://maven.neoforged.net/releases";
const NEOFORGE_DIR: &str = "neoforge";
const METADATA_FILE: &str = "version.json";
const WORK_DIR: &str = "install";
const INSTALLER_FILE: &str = "installer.jar";
const INSTALLER_MAX_BYTES: usize = 64 * 1024 * 1024;
const PROFILE_ENTRY: &str = "install_profile.json";
const VERSION_ENTRY: &str = "version.json";
const IGNORE_LIST: &str = "-DignoreList=";

#[derive(Serialize, Deserialize)]
struct NeoForgeRecord {
    files: Vec<InstalledFile>,
}

impl Versioned for NeoForgeRecord {
    const FORMAT: u32 = 1;
}

struct Place {
    name: String,
    metadata: PathBuf,
    marker: PathBuf,
    work: PathBuf,
}

fn place(shared: &Path, version: &str) -> Result<Place, InstallError> {
    safe_relative(version)
        .filter(|name| name.components().count() == 1)
        .ok_or(InstallError::UnsafePath)?;
    let neoforge = shared.join(NEOFORGE_DIR);
    let folder = neoforge.join(version);
    Ok(Place {
        name: format!("{NEOFORGE_DIR}/{version}"),
        metadata: folder.join(METADATA_FILE),
        marker: neoforge.join(format!("{version}.json")),
        work: folder.join(WORK_DIR),
    })
}

fn metadata(bytes: &[u8]) -> Result<LoaderMetadata, serde_json::Error> {
    let mut metadata: LoaderMetadata = serde_json::from_slice(bytes)?;
    ignore_client_jar(&mut metadata.arguments.jvm);
    Ok(metadata)
}

fn ignore_client_jar(jvm_arguments: &mut [Argument]) {
    for argument in jvm_arguments {
        if let Argument::Plain(value) = argument {
            if value.starts_with(IGNORE_LIST) {
                value.push(',');
                value.push_str(CLIENT_FILE);
            }
        }
    }
}

pub(crate) async fn installed(
    shared: &Path,
    version: &str,
) -> Result<Option<LoaderMetadata>, InstallError> {
    let place = place(shared, version)?;
    let Some(found) = marker::read_shared::<NeoForgeRecord>(&place.marker).await? else {
        return Ok(None);
    };
    if !marker::files_in_place(shared, found.record.files).await {
        log::warn!("NeoForge {version} has lost files");
        marker::discard(&place.marker, found.newer).await?;
        return Ok(None);
    }
    let Ok(stored) = fs::read(&place.metadata).await else {
        return marker::unusable(found.newer);
    };
    match metadata(&stored) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) => {
            log::warn!("the stored metadata of NeoForge {version} is unreadable: {error}");
            marker::unusable(found.newer)
        }
    }
}

pub(crate) async fn recorded(
    shared: &Path,
    version: &str,
) -> Result<Option<Recorded>, InstallError> {
    let place = place(shared, version)?;
    let found = marker::read_shared::<NeoForgeRecord>(&place.marker).await?;
    Ok(found.map(|found| Recorded {
        name: format!("NeoForge {version}"),
        base: shared.to_owned(),
        marker: place.marker,
        files: found.record.files,
        newer: found.newer,
    }))
}

/// Everything a NeoForge version still needs, worked out before the first library is downloaded.
pub(crate) struct NeoForgePlan {
    version: String,
    shared: PathBuf,
    batch: Batch,
    installer: PathBuf,
    work: PathBuf,
    extracts: Vec<Extract>,
    runs: Vec<Run>,
    outputs: Vec<String>,
    metadata_path: PathBuf,
    metadata: Vec<u8>,
    marker: PathBuf,
    record: NeoForgeRecord,
}

async fn fetch_installer(
    downloader: &Downloader,
    maven_url: &str,
    version: &str,
    path: &Path,
) -> Result<(), InstallError> {
    let url =
        format!("{maven_url}/net/neoforged/neoforge/{version}/neoforge-{version}-installer.jar");
    let published = fetch_bytes(downloader, &format!("{url}.sha1"), None)
        .await
        .map_err(|error| match error {
            InstallError::Service { status: 404 } => {
                InstallError::UnknownLoader(format!("NeoForge {version}"))
            }
            other => other,
        })?;
    let sha1: Sha1 = String::from_utf8_lossy(&published)
        .trim()
        .parse()
        .map_err(|_| {
            log::error!("the published hash of the NeoForge {version} installer is not a hash");
            InstallError::Profile
        })?;
    if matches!(Sha1::of_file(path).await, Ok(found) if found == sha1) {
        return Ok(());
    }
    let installer = fetch_bytes_within(downloader, &url, Some(sha1), INSTALLER_MAX_BYTES).await?;
    write_in_place(path, &installer)
        .await
        .map_err(InstallError::Disk)
}

/// `None` when this NeoForge version is made for another Minecraft version.
pub(crate) async fn plan(
    shared: &Path,
    downloader: &Downloader,
    maven_url: &str,
    version: &str,
    minecraft_version: &str,
    minecraft: &VersionMetadata,
) -> Result<Option<NeoForgePlan>, InstallError> {
    let place = place(shared, version)?;
    let installer = place.work.join(INSTALLER_FILE);
    fetch_installer(downloader, maven_url, version, &installer).await?;

    let work = place.work.clone();
    let planned = plan_from(
        shared,
        version,
        minecraft_version,
        minecraft,
        place,
        installer,
    )
    .await;
    if !matches!(planned, Ok(Some(_))) {
        remove_work(&work, version).await;
    }
    planned
}

async fn remove_work(work: &Path, version: &str) {
    if let Err(error) = fs::remove_dir_all(work).await {
        log::warn!("could not remove the installer of NeoForge {version}: {error}");
    }
}

async fn plan_from(
    shared: &Path,
    version: &str,
    minecraft_version: &str,
    minecraft: &VersionMetadata,
    place: Place,
    installer: PathBuf,
) -> Result<Option<NeoForgePlan>, InstallError> {
    let mut entries = archive::read(&installer, &[PROFILE_ENTRY, VERSION_ENTRY]).await?;
    let (stored, profile) = (entries.remove(1), entries.remove(0));
    let profile: InstallProfile =
        serde_json::from_slice(&profile).map_err(InstallError::Response)?;
    let loader = metadata(&stored).map_err(InstallError::Response)?;
    if profile.minecraft != minecraft_version || loader.inherits_from != minecraft_version {
        return Ok(None);
    }

    let mut files = Files::new(shared);
    for library in profile.libraries.iter().chain(&loader.libraries) {
        if !rules::allowed(library.rules.as_deref()) {
            continue;
        }
        let artifact = library
            .downloads
            .as_ref()
            .and_then(|found| found.artifact.as_ref())
            .filter(|artifact| !artifact.url.is_empty());
        let Some(artifact) = artifact else {
            log::error!(
                "library {} of NeoForge {version} names no download",
                library.name
            );
            return Err(InstallError::Profile);
        };
        let path = format!("{LIBRARIES_DIR}/{}", artifact.path);
        if !files.lists(&path) {
            files.add(path, artifact.url.clone(), artifact.size, artifact.sha1)?;
        }
    }

    let client_jar = minecraft::client_jar(shared, minecraft_version);
    let places = Places {
        shared,
        minecraft_version,
        client_jar: &client_jar,
        installer: &installer,
        work: &place.work,
    };
    let mappings = minecraft.downloads.client_mappings.as_ref();
    let prepared = processors::prepare(&profile, &places, mappings)?;
    for download in prepared.downloads {
        let source = download.source;
        files.add(download.path, source.url, source.size, source.sha1)?;
    }
    let mut outputs = prepared.outputs;
    outputs.retain(|path| !files.lists(path));

    files.installed.push(InstalledFile {
        path: format!("{}/{METADATA_FILE}", place.name),
        size: stored.len() as u64,
        sha1: Sha1::of(&stored),
    });
    Ok(Some(NeoForgePlan {
        version: version.to_owned(),
        shared: shared.to_owned(),
        batch: Batch::new(files.downloads),
        installer,
        work: place.work,
        extracts: prepared.extracts,
        runs: prepared.runs,
        outputs,
        metadata_path: place.metadata,
        metadata: stored,
        marker: place.marker,
        record: NeoForgeRecord {
            files: files.installed,
        },
    }))
}

impl NeoForgePlan {
    pub(crate) fn size(&self) -> u64 {
        self.batch.size()
    }

    pub(crate) async fn install(
        self,
        downloader: &Downloader,
        java: &Path,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        downloader.run(self.batch, progress).await?;
        archive::extract(&self.installer, self.extracts).await?;
        for path in &self.outputs {
            match fs::remove_file(self.shared.join(path)).await {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    return Err(InstallError::Disk(error));
                }
                _ => {}
            }
        }
        for run in &self.runs {
            processors::run(java, &self.work, run).await?;
        }

        let mut record = self.record;
        for path in self.outputs {
            let file = self.shared.join(&path);
            let size = fs::metadata(&file)
                .await
                .ok()
                .filter(|found| found.is_file() && found.len() > 0)
                .map(|found| found.len());
            let Some(size) = size else {
                log::error!(
                    "the processors of NeoForge {} did not write {path}",
                    self.version
                );
                return Err(InstallError::Processor(io::Error::other(
                    "a processor left no output",
                )));
            };
            let sha1 = Sha1::of_file(&file).await.map_err(InstallError::Disk)?;
            record.files.push(InstalledFile { path, size, sha1 });
        }

        write_in_place(&self.metadata_path, &self.metadata)
            .await
            .map_err(InstallError::Disk)?;
        marker::write(&self.marker, &record)
            .await
            .map_err(InstallError::Disk)?;
        remove_work(&self.work, &self.version).await;
        log::info!("installed NeoForge {}", self.version);
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::time::Duration;

    use serde_json::{json, Value};

    use super::*;
    use crate::{
        maven,
        processors::tests::{tool_jar, TOOL, TOOL_CLASS, TOOL_PATH},
        testing::{archive_of, calls, fake_java, scratch_dir, Site},
    };

    pub(crate) const VERSION: &str = "21.1.249";
    const UNIVERSAL: &str = "net.neoforged:neoforge:21.1.249:universal";
    const LOADER: &str = "net.neoforged.fancymodloader:loader:4.0.44";
    const PATCHED: &str = "libraries/net/neoforged/neoforge/21.1.249/neoforge-21.1.249-client.jar";
    const MAPPINGS: &str = "libraries/net/minecraft/client/1.21.1-1/client-1.21.1-1-mappings.txt";
    const MAPPINGS_PAGE: &str = "/objects/client.txt";

    pub(crate) struct Maven {
        pub url: String,
        /// The bytes of every library the published installer lists.
        pub size: u64,
    }

    fn library(site: &Site, name: &str, contents: &[u8]) -> Value {
        let path = maven::artifact_path(name).unwrap();
        let page = format!("/maven/{path}");
        site.page(&page, contents);
        json!({"name": name, "downloads": {"artifact": {
            "path": path,
            "url": site.url(&page),
            "size": contents.len(),
            "sha1": Sha1::of(contents).to_string(),
        }}})
    }

    fn parts(site: &Site, minecraft_version: &str, processors: Value) -> (Value, Value, u64) {
        let tool = tool_jar();
        let loader = library(site, LOADER, b"loader");
        let profile = json!({
            "minecraft": minecraft_version,
            "data": {
                "MOJMAPS": {"client": "[net.minecraft:client:1.21.1-1:mappings@txt]"},
                "PATCHED": {"client": format!("[net.neoforged:neoforge:{VERSION}:client]")},
                "BINPATCH": {"client": "/data/client.lzma", "server": "/data/server.lzma"},
            },
            "processors": processors,
            "libraries": [
                library(site, TOOL, &tool),
                library(site, UNIVERSAL, b"universal"),
                loader.clone(),
            ],
        });
        let version = json!({
            "id": format!("neoforge-{VERSION}"),
            "inheritsFrom": minecraft_version,
            "mainClass": "cpw.mods.bootstraplauncher.BootstrapLauncher",
            "arguments": {
                "jvm": ["-DignoreList=client-extra,${version_name}.jar", "-DlibraryDirectory=${library_directory}"],
                "game": ["--launchTarget", "forgeclient"],
            },
            "libraries": [loader],
        });
        let size = (tool.len() + b"universal".len() + b"loader".len()) as u64;
        (profile, version, size)
    }

    fn publish_installer(site: &Site, version: &str, profile: &Value, metadata: &Value) -> String {
        let installer = archive_of(&[
            (PROFILE_ENTRY, &serde_json::to_vec(profile).unwrap()),
            (VERSION_ENTRY, &serde_json::to_vec(metadata).unwrap()),
            ("data/client.lzma", b"patches"),
        ]);
        let page =
            format!("/maven/net/neoforged/neoforge/{version}/neoforge-{version}-installer.jar");
        site.page(&page, &installer);
        let sha1 = Sha1::of(&installer).to_string();
        site.page(&format!("{page}.sha1"), sha1.as_bytes());
        page
    }

    pub(crate) fn publish(
        site: &Site,
        version: &str,
        minecraft_version: &str,
        processors: Value,
    ) -> Maven {
        let (profile, metadata, size) = parts(site, minecraft_version, processors);
        publish_installer(site, version, &profile, &metadata);
        Maven {
            url: site.url("/maven"),
            size,
        }
    }

    fn processors() -> Value {
        json!([
            {"jar": TOOL, "classpath": [TOOL], "args": [
                "--task", "DOWNLOAD_MOJMAPS", "--version", "1.21.1", "--side", "{SIDE}", "--output", "{MOJMAPS}",
            ]},
            {"sides": ["server"], "jar": TOOL, "args": ["--output", "{ROOT}/server.txt"]},
            {"sides": ["client"], "jar": TOOL, "classpath": [TOOL], "args": [
                "--fail-if-exists", "{ROOT}/stop", "--clean", "{MOJMAPS}", "--apply", "{BINPATCH}", "--output", "{PATCHED}",
            ]},
        ])
    }

    fn minecraft(site: &Site) -> VersionMetadata {
        site.page(MAPPINGS_PAGE, b"mappings");
        let published = json!({"url": "https://example.com/file", "size": 1, "sha1": Sha1::of(b"x").to_string()});
        let mut asset_index = published.clone();
        asset_index["id"] = json!("17");
        serde_json::from_value(json!({
            "mainClass": "net.minecraft.client.main.Main",
            "javaVersion": {"component": "java-runtime-delta", "majorVersion": 21},
            "downloads": {"client": published, "client_mappings": {
                "url": site.url(MAPPINGS_PAGE),
                "size": b"mappings".len(),
                "sha1": Sha1::of(b"mappings").to_string(),
            }},
            "assetIndex": asset_index,
            "libraries": [],
        }))
        .unwrap()
    }

    struct Setup {
        site: Site,
        shared: PathBuf,
        java: PathBuf,
        maven: Maven,
        minecraft: VersionMetadata,
        downloader: Downloader,
    }

    impl Setup {
        async fn new(test: &str, processors: Value) -> Self {
            let shared = scratch_dir(test);
            let site = Site::open().await;
            let maven = publish(&site, VERSION, "1.21.1", processors);
            let minecraft = minecraft(&site);
            Self {
                java: fake_java(),
                site,
                shared,
                maven,
                minecraft,
                downloader: Downloader::for_tests(),
            }
        }

        async fn plan(&self, version: &str) -> Result<Option<NeoForgePlan>, InstallError> {
            plan(
                &self.shared,
                &self.downloader,
                &self.maven.url,
                version,
                "1.21.1",
                &self.minecraft,
            )
            .await
        }

        async fn install(&self, progress: &Progress) -> Result<(), InstallError> {
            let plan = self.plan(VERSION).await?.unwrap();
            progress.expect(plan.size());
            plan.install(&self.downloader, &self.java, progress).await
        }

        fn calls(&self) -> Vec<String> {
            calls(&self.shared.join("neoforge").join(VERSION))
        }

        fn asked_for(&self, page: &str) -> usize {
            let requests = self.site.requests();
            requests.iter().filter(|request| *request == page).count()
        }

        fn marker(&self) -> PathBuf {
            self.shared.join("neoforge").join(format!("{VERSION}.json"))
        }

        fn clean(self) {
            let _ = std::fs::remove_dir_all(&self.shared);
        }
    }

    #[tokio::test]
    async fn record_written_before_formats_were_numbered_is_still_read() {
        let dir = scratch_dir("neoforge-format-1");
        let path = dir.join("21.1.249.json");
        std::fs::write(&path, include_str!("fixtures/format-1/neoforge.json")).unwrap();

        let record = marker::read::<NeoForgeRecord>(&path)
            .await
            .unwrap()
            .unwrap();

        assert_eq!(record.files.len(), 2);
        assert_eq!(record.files[1].size, 505708);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn neoforge_is_installed_with_libraries_processor_outputs_and_a_record() {
        let setup = Setup::new("neoforge-install", processors()).await;
        let progress = Progress::new();

        assert!(installed(&setup.shared, VERSION).await.unwrap().is_none());
        setup.install(&progress).await.unwrap();

        let read = |path: &str| std::fs::read(setup.shared.join(path)).unwrap();
        assert_eq!(read(&format!("libraries/{TOOL_PATH}")), tool_jar());
        assert_eq!(read(MAPPINGS), b"mappings");
        assert_eq!(setup.asked_for(MAPPINGS_PAGE), 1);
        assert!(read(PATCHED).starts_with(b"made"));
        assert!(!setup.shared.join("server.txt").exists());

        let calls = setup.calls();
        assert_eq!(calls.len(), 1, "{calls:?}");
        let text = |path: &str| setup.shared.join(path).to_string_lossy().into_owned();
        assert!(calls[0].contains(TOOL_CLASS));
        assert!(calls[0].contains(&format!("--clean {}", text(MAPPINGS))));
        assert!(calls[0].contains(&format!("--output {}", text(PATCHED))));
        assert!(calls[0].contains("client.lzma"));

        let snapshot = progress.snapshot();
        assert_eq!(snapshot.done, snapshot.total);
        assert_eq!(snapshot.total, setup.maven.size + b"mappings".len() as u64);

        let record: NeoForgeRecord =
            serde_json::from_slice(&read("neoforge/21.1.249.json")).unwrap();
        let recorded: Vec<_> = record.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(recorded.len(), 6, "{recorded:?}");
        for path in [PATCHED, MAPPINGS, "neoforge/21.1.249/version.json"] {
            assert!(recorded.contains(&path), "{path}");
        }
        for file in &record.files {
            let on_disk = read(&file.path);
            assert_eq!(on_disk.len() as u64, file.size, "{}", file.path);
            assert_eq!(Sha1::of(&on_disk), file.sha1, "{}", file.path);
        }
        assert!(!setup.shared.join("neoforge/21.1.249/install").exists());

        let loader = installed(&setup.shared, VERSION).await.unwrap().unwrap();
        assert_eq!(loader.id, "neoforge-21.1.249");
        assert_eq!(loader.inherits_from, "1.21.1");
        assert_eq!(loader.libraries.len(), 1);
        assert!(matches!(
            &loader.arguments.jvm[0],
            Argument::Plain(value) if value == "-DignoreList=client-extra,${version_name}.jar,client.jar"
        ));
        setup.clean();
    }

    #[tokio::test]
    async fn install_interrupted_during_the_processors_is_repeated_and_ends_with_the_marker() {
        let setup = Setup::new("neoforge-resume", processors()).await;
        std::fs::write(setup.shared.join("stop"), b"").unwrap();

        let failed = setup.install(&Progress::new()).await;
        assert!(matches!(failed, Err(InstallError::Processor(_))));
        assert!(!setup.marker().exists());
        assert!(installed(&setup.shared, VERSION).await.unwrap().is_none());

        std::fs::remove_file(setup.shared.join("stop")).unwrap();
        let progress = Progress::new();
        setup.install(&progress).await.unwrap();

        assert!(setup.marker().is_file());
        assert!(installed(&setup.shared, VERSION).await.unwrap().is_some());
        assert_eq!(setup.calls().len(), 2);
        assert_eq!(progress.snapshot().done, progress.snapshot().total);
        assert_eq!(setup.asked_for(&format!("/maven/{TOOL_PATH}")), 1);
        assert_eq!(setup.asked_for(MAPPINGS_PAGE), 1);
        let installer =
            format!("/maven/net/neoforged/neoforge/{VERSION}/neoforge-{VERSION}-installer.jar");
        assert_eq!(setup.asked_for(&installer), 1);
        setup.clean();
    }

    #[tokio::test]
    async fn processor_is_ended_when_the_install_is_dropped() {
        let waits = json!([{"jar": TOOL, "classpath": [TOOL], "args": [
            "--wait-for", "{ROOT}/go", "--output", "{PATCHED}",
        ]}]);
        let setup = Setup::new("neoforge-dropped", waits).await;
        let progress = Progress::new();
        let started = tokio::time::timeout(Duration::from_secs(10), async {
            while setup.calls().is_empty() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        });

        tokio::select! {
            result = setup.install(&progress) => panic!("the processor must wait: {result:?}"),
            started = started => started.expect("the processor must start"),
        }
        std::fs::write(setup.shared.join("go"), b"").unwrap();
        tokio::time::sleep(Duration::from_millis(500)).await;

        assert!(!setup.shared.join(PATCHED).exists());
        assert!(!setup.marker().exists());

        setup.install(&Progress::new()).await.unwrap();
        assert!(setup.shared.join(PATCHED).is_file());
        assert_eq!(setup.calls().len(), 2);
        setup.clean();
    }

    #[tokio::test]
    async fn processor_that_leaves_its_output_unwritten_fails_the_install() {
        let silent = json!([{"jar": TOOL, "args": ["--clean", "{PATCHED}"]}]);
        let setup = Setup::new("neoforge-no-output", silent).await;

        let result = setup.install(&Progress::new()).await;

        assert!(matches!(result, Err(InstallError::Processor(_))));
        assert_eq!(setup.calls().len(), 1);
        assert!(!setup.marker().exists());
        setup.clean();
    }

    #[tokio::test]
    async fn output_left_by_an_earlier_run_does_not_count_for_this_one() {
        let silent = json!([{"jar": TOOL, "args": ["--clean", "{PATCHED}"]}]);
        let setup = Setup::new("neoforge-stale-output", silent).await;
        let stale = setup.shared.join(PATCHED);
        std::fs::create_dir_all(stale.parent().unwrap()).unwrap();
        std::fs::write(&stale, b"half written by a run that was stopped").unwrap();

        let result = setup.install(&Progress::new()).await;

        assert!(matches!(result, Err(InstallError::Processor(_))));
        assert!(!stale.exists());
        assert!(!setup.marker().exists());
        setup.clean();
    }

    #[tokio::test]
    async fn neoforge_that_lost_a_file_is_installed_again() {
        let setup = Setup::new("neoforge-damaged", processors()).await;
        setup.install(&Progress::new()).await.unwrap();

        std::fs::remove_file(setup.shared.join(PATCHED)).unwrap();
        assert!(installed(&setup.shared, VERSION).await.unwrap().is_none());
        assert!(!setup.marker().exists());

        setup.install(&Progress::new()).await.unwrap();
        assert!(setup.shared.join(PATCHED).is_file());
        assert!(installed(&setup.shared, VERSION).await.unwrap().is_some());
        assert_eq!(setup.asked_for(&format!("/maven/{TOOL_PATH}")), 1);
        setup.clean();
    }

    #[tokio::test]
    async fn file_outside_the_shared_folder_is_refused_before_a_library_is_downloaded() {
        let setup = Setup::new("neoforge-escape", processors()).await;
        let changes: [fn(&mut Value, &mut Value); 5] = [
            |profile, _| {
                profile["libraries"][0]["downloads"]["artifact"]["path"] = json!("../../evil.jar")
            },
            |_, version| {
                version["libraries"][0]["downloads"]["artifact"]["path"] =
                    json!("../../../evil.jar")
            },
            |profile, _| profile["data"]["BINPATCH"]["client"] = json!("/../../../evil.lzma"),
            |profile, _| {
                profile["data"]["PATCHED"]["client"] = json!("[net.neoforged:../../../../evil:1.0]")
            },
            |profile, _| profile["processors"][2]["jar"] = json!("..:evil:1.0"),
        ];

        for (index, change) in changes.iter().enumerate() {
            let (mut profile, mut version, _) = parts(&setup.site, "1.21.1", processors());
            change(&mut profile, &mut version);
            publish_installer(&setup.site, VERSION, &profile, &version);
            let result = setup.plan(VERSION).await.map(|plan| plan.is_some());
            assert!(matches!(result, Err(InstallError::UnsafePath)), "{index}");
        }
        assert_eq!(setup.asked_for(&format!("/maven/{TOOL_PATH}")), 0);
        assert!(setup.calls().is_empty());
        assert!(!setup.shared.join("neoforge/21.1.249/install").exists());
        let left: Vec<_> = std::fs::read_dir(&setup.shared)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left, ["neoforge"]);

        for version in ["../21.1.249", "a/b", ""] {
            assert!(matches!(
                installed(&setup.shared, version).await,
                Err(InstallError::UnsafePath)
            ));
            let result = setup.plan(version).await.map(|plan| plan.is_some());
            assert!(matches!(result, Err(InstallError::UnsafePath)), "{version}");
        }
        setup.clean();
    }

    #[tokio::test]
    async fn version_that_was_never_published_is_reported() {
        let setup = Setup::new("neoforge-unknown", processors()).await;

        let result = setup.plan("21.1.999").await.map(|plan| plan.is_some());

        assert!(
            matches!(result, Err(InstallError::UnknownLoader(name)) if name == "NeoForge 21.1.999")
        );
        setup.clean();
    }

    #[tokio::test]
    async fn installer_that_does_not_match_its_published_hash_is_refused() {
        let setup = Setup::new("neoforge-tampered", processors()).await;
        let (profile, version, _) = parts(&setup.site, "1.21.1", json!([]));
        let page = publish_installer(&setup.site, VERSION, &profile, &version);
        setup
            .site
            .page(&page, &archive_of(&[(PROFILE_ENTRY, b"{}")]));

        let result = setup.plan(VERSION).await.map(|plan| plan.is_some());
        assert!(matches!(result, Err(InstallError::Mismatch)));

        setup.site.page(&format!("{page}.sha1"), b"<html>");
        let result = setup.plan(VERSION).await.map(|plan| plan.is_some());
        assert!(matches!(result, Err(InstallError::Profile)));
        assert!(!setup
            .shared
            .join("neoforge/21.1.249/install/installer.jar")
            .exists());
        setup.clean();
    }

    #[tokio::test]
    async fn neoforge_for_another_minecraft_version_and_a_library_without_a_download_are_refused() {
        let setup = Setup::new("neoforge-mismatch", processors()).await;
        let (profile, version, _) = parts(&setup.site, "1.21.4", processors());
        publish_installer(&setup.site, VERSION, &profile, &version);
        assert!(setup.plan(VERSION).await.unwrap().is_none());
        assert!(!setup.shared.join("neoforge/21.1.249/install").exists());

        let (mut profile, version, _) = parts(&setup.site, "1.21.1", processors());
        profile["libraries"][1]["downloads"]["artifact"]["url"] = json!("");
        publish_installer(&setup.site, VERSION, &profile, &version);
        let result = setup.plan(VERSION).await.map(|plan| plan.is_some());
        assert!(matches!(result, Err(InstallError::Profile)));
        setup.clean();
    }
}
