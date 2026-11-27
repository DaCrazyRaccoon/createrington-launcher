use std::time::Duration;

use launcher_testing::{until, Scratch};
use serde_json::{json, Value};

use super::*;
use crate::{
    marker, maven,
    processors::tests::{tool_jar, TOOL, TOOL_CLASS, TOOL_PATH},
    testing::{archive_of, calls, fake_java, Site},
};

pub(crate) const VERSION: &str = "21.1.249";
pub(crate) const FORGE_VERSION: &str = "52.1.0";
const PROCESSOR_STARTS_WITHIN: Duration = Duration::from_secs(30);
const NEOFORGE_METADATA: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<metadata>\n  <groupId>net.neoforged</groupId>\n  <artifactId>neoforge</artifactId>\n  <versioning>\n    <latest>26.3.0.94</latest>\n    <versions>\n      <version>21.0.167</version>\n      <version>21.1.0-beta</version>\n      <version>21.1.9</version>\n      <version>21.1.100</version>\n      <version>21.10.64</version>\n      <version>26.1.0.0-alpha.1+snapshot-1</version>\n      <version>26.1.2.122</version>\n      <version>26.3.0.0-beta</version>\n      <version>26.3.0.94</version>\n      <version>21.1.99</version>\n    </versions>\n  </versioning>\n</metadata>\n";
const FORGE_METADATA: &str = "<metadata><versioning><versions><version>1.21-51.0.33</version><version>1.21.1-52.1.2</version><version>1.21.10-60.1.18</version><version>1.21.1-52.1.20</version><version>26.3-66.0.13</version></versions></versioning></metadata>";
const NEOFORGE_FORGE_METADATA: &str = "<metadata><groupId>net.neoforged</groupId><artifactId>forge</artifactId><versioning><versions><version>1.20.1-47.1.5</version><version>1.20.1-47.1.106</version><version>1.20.1-47.1.99</version></versions></versioning></metadata>";

fn listed(found: &[LoaderVersion]) -> Vec<(&str, bool)> {
    found
        .iter()
        .map(|loader| (loader.version.as_str(), loader.stable))
        .collect()
}

#[test]
fn neoforge_versions_of_a_minecraft_version_are_told_apart_by_name_and_ordered_newest_first() {
    let of = |minecraft| versions_for(NEOFORGE_METADATA, NEOFORGE_LINE, minecraft);

    assert_eq!(
        listed(&of("1.21.1")),
        [
            ("21.1.100", true),
            ("21.1.99", true),
            ("21.1.9", true),
            ("21.1.0-beta", false),
        ]
    );
    assert_eq!(listed(&of("1.21")), [("21.0.167", true)]);
    assert_eq!(listed(&of("1.21.10")), [("21.10.64", true)]);
    assert_eq!(
        listed(&of("26.3")),
        [("26.3.0.94", true), ("26.3.0.0-beta", false)]
    );
    assert_eq!(listed(&of("26.1.2")), [("26.1.2.122", true)]);
    assert_eq!(
        listed(&of("26.1")),
        [("26.1.0.0-alpha.1+snapshot-1", false)]
    );
    assert!(of("1").is_empty());
    assert!(of("1.21.1.1").is_empty());
}

#[test]
fn forge_versions_of_a_minecraft_version_lose_its_name_and_are_ordered_newest_first() {
    let of = |minecraft| versions_for(FORGE_METADATA, FORGE_LINE, minecraft);

    assert_eq!(listed(&of("1.21.1")), [("52.1.20", true), ("52.1.2", true)]);
    assert_eq!(listed(&of("1.21")), [("51.0.33", true)]);
    assert_eq!(listed(&of("26.3")), [("66.0.13", true)]);
    assert!(of("1.20.1").is_empty());
}

#[test]
fn neoforge_for_minecraft_1_20_1_lies_under_the_forge_artifact_named_like_forge() {
    assert_eq!(Family::NeoForge.line("1.20.1"), NEOFORGE_FORGE_LINE);
    assert_eq!(Family::NeoForge.line("1.20.2"), NEOFORGE_LINE);
    assert_eq!(Family::NeoForge.line("1.21.1"), NEOFORGE_LINE);
    assert_eq!(Family::Forge.line("1.20.1"), FORGE_LINE);

    let of = |minecraft| versions_for(NEOFORGE_FORGE_METADATA, NEOFORGE_FORGE_LINE, minecraft);
    assert_eq!(
        listed(&of("1.20.1")),
        [("47.1.106", true), ("47.1.99", true), ("47.1.5", true)]
    );
    assert!(of("1.20.2").is_empty());

    let build = Build {
        family: Family::NeoForge,
        version: "47.1.106",
        minecraft_version: "1.20.1",
    };
    assert_eq!(build.maven_version(), "1.20.1-47.1.106");
    assert_eq!(neoforge("21.1.249").maven_version(), "21.1.249");
}

#[test]
fn neoforge_was_never_made_before_minecraft_1_20_1() {
    for minecraft in ["1.20", "1.19.4", "1.19", "1.16.5", "1.12.2", "1.7.10"] {
        assert!(!Family::NeoForge.is_made_for(minecraft), "{minecraft}");
        assert!(Family::Forge.is_made_for(minecraft), "{minecraft}");
    }
    for minecraft in [
        "1.20.1",
        "1.20.2",
        "1.20.2-rc1",
        "1.21",
        "1.21.1",
        "26.1",
        "26.3.1",
    ] {
        assert!(Family::NeoForge.is_made_for(minecraft), "{minecraft}");
    }
}
const UNIVERSAL: &str = "net.neoforged:neoforge:21.1.249:universal";
const LOADER: &str = "net.neoforged.fancymodloader:loader:4.0.44";
const PATCHED: &str = "libraries/net/neoforged/neoforge/21.1.249/neoforge-21.1.249-client.jar";
const MAPPINGS: &str = "libraries/net/minecraft/client/1.21.1-1/client-1.21.1-1-mappings.txt";
const MAPPINGS_PAGE: &str = "/objects/client.txt";

pub(crate) struct Maven {
    pub url: String,
    /// The bytes of every library the published installer lists.
    pub size: u64,
    /// The bytes of the installer itself.
    pub installer: u64,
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

fn publish_installer(
    site: &Site,
    version: &str,
    profile: &Value,
    metadata: &Value,
) -> (String, u64) {
    let installer = archive_of(&[
        (PROFILE_ENTRY, &serde_json::to_vec(profile).unwrap()),
        (VERSION_ENTRY, &serde_json::to_vec(metadata).unwrap()),
        ("data/client.lzma", b"patches"),
    ]);
    let page = format!("/maven/net/neoforged/neoforge/{version}/neoforge-{version}-installer.jar");
    site.page(&page, &installer);
    let sha1 = Sha1::of(&installer).to_string();
    site.page(&format!("{page}.sha1"), sha1.as_bytes());
    (page, installer.len() as u64)
}

fn publish_installer_at(site: &Site, page: &str, profile: &Value, metadata: &Value) {
    let installer = archive_of(&[
        (PROFILE_ENTRY, &serde_json::to_vec(profile).unwrap()),
        (VERSION_ENTRY, &serde_json::to_vec(metadata).unwrap()),
        ("data/client.lzma", b"patches"),
    ]);
    site.page(page, &installer);
    let sha1 = Sha1::of(&installer).to_string();
    site.page(&format!("{page}.sha1"), sha1.as_bytes());
}

pub(crate) fn publish(
    site: &Site,
    version: &str,
    minecraft_version: &str,
    processors: Value,
) -> Maven {
    let (profile, metadata, size) = parts(site, minecraft_version, processors);
    let (_, installer) = publish_installer(site, version, &profile, &metadata);
    Maven {
        url: site.url("/maven"),
        size,
        installer,
    }
}

fn neoforge(version: &str) -> Build<'_> {
    Build {
        family: Family::NeoForge,
        version,
        minecraft_version: "1.21.1",
    }
}

fn forge(version: &str) -> Build<'_> {
    Build {
        family: Family::Forge,
        version,
        minecraft_version: "1.21.1",
    }
}

fn forge_patched(minecraft_version: &str) -> String {
    let build = format!("{minecraft_version}-{FORGE_VERSION}");
    format!("net/minecraftforge/forge/{build}/forge-{build}-client.jar")
}

/// A Forge installer shaped like the ones from Minecraft 1.21.1 on: its version lists the patched client as a library without a download, which a processor writes, and its mappings are sanitised by a processor.
pub(crate) fn publish_forge(site: &Site, minecraft_version: &str) -> Maven {
    let (profile, version, size) = forge_parts(site, minecraft_version);
    let installer = publish_forge_installer(site, minecraft_version, &profile, &version);
    Maven {
        url: site.url("/maven"),
        size,
        installer,
    }
}

pub(crate) fn forge_parts(site: &Site, minecraft_version: &str) -> (Value, Value, u64) {
    let tool = tool_jar();
    let build = format!("{minecraft_version}-{FORGE_VERSION}");
    let universal = library(
        site,
        &format!("net.minecraftforge:forge:{build}:universal"),
        b"forge universal",
    );
    let profile = json!({
        "minecraft": minecraft_version,
        "data": {
            "MOJMAPS": {"client": format!("[net.minecraft:client:{minecraft_version}:mappings@tsrg]")},
            "MOJMAPS_SHA": {"client": "'2a8064cf9359dd03125bc6f4aa99715dbbf50492'"},
            "PATCHED": {"client": format!("[net.minecraftforge:forge:{build}:client]")},
            "BINPATCH": {"client": "/data/client.lzma"},
        },
        "processors": [
            {"jar": TOOL, "classpath": [TOOL], "args": [
                "--task", "DOWNLOAD_MOJMAPS", "--sanitize", "--version", minecraft_version, "--side", "{SIDE}", "--output", "{MOJMAPS}",
            ]},
            {"sides": ["client"], "jar": TOOL, "classpath": [TOOL], "args": [
                "--clean", "{MINECRAFT_JAR}", "--names", "{MOJMAPS}", "--apply", "{BINPATCH}", "--output", "{PATCHED}",
            ]},
        ],
        "libraries": [library(site, TOOL, &tool)],
    });
    let patched = forge_patched(minecraft_version);
    let version = json!({
        "id": format!("{minecraft_version}-forge-{FORGE_VERSION}"),
        "inheritsFrom": minecraft_version,
        "mainClass": "net.minecraftforge.bootstrap.ForgeBootstrap",
        "arguments": {"game": ["--launchTarget", "forge_client"]},
        "libraries": [
            universal,
            {"name": format!("net.minecraftforge:forge:{build}:client"), "downloads": {"artifact": {
                "path": patched,
                "url": "",
                "size": 28054104,
                "sha1": Sha1::of(b"made elsewhere").to_string(),
            }}},
        ],
    });
    let size = (tool.len() + b"forge universal".len()) as u64;
    (profile, version, size)
}

pub(crate) fn publish_forge_installer(
    site: &Site,
    minecraft_version: &str,
    profile: &Value,
    metadata: &Value,
) -> u64 {
    let installer = archive_of(&[
        (PROFILE_ENTRY, &serde_json::to_vec(profile).unwrap()),
        (VERSION_ENTRY, &serde_json::to_vec(metadata).unwrap()),
        ("data/client.lzma", b"patches"),
    ]);
    let build = format!("{minecraft_version}-{FORGE_VERSION}");
    let page = format!("/maven/net/minecraftforge/forge/{build}/forge-{build}-installer.jar");
    site.page(&page, &installer);
    site.page(
        &format!("{page}.sha1"),
        Sha1::of(&installer).to_string().as_bytes(),
    );
    installer.len() as u64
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
    let published =
        json!({"url": "https://example.com/file", "size": 1, "sha1": Sha1::of(b"x").to_string()});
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
    _scratch: Scratch,
    site: Site,
    shared: PathBuf,
    java: PathBuf,
    maven: Maven,
    minecraft: VersionMetadata,
    downloader: Downloader,
}

impl Setup {
    async fn new(test: &str, processors: Value) -> Self {
        let scratch = Scratch::new(test);
        let shared = scratch.join("shared");
        std::fs::create_dir_all(&shared).unwrap();
        let site = Site::open().await;
        let maven = publish(&site, VERSION, "1.21.1", processors);
        let minecraft = minecraft(&site);
        Self {
            java: fake_java(&scratch),
            _scratch: scratch,
            site,
            shared,
            maven,
            minecraft,
            downloader: Downloader::for_tests(),
        }
    }

    async fn plan(&self, version: &str) -> Result<Option<ForgePlan>, InstallError> {
        self.plan_of(&neoforge(version)).await
    }

    async fn plan_of(&self, build: &Build<'_>) -> Result<Option<ForgePlan>, InstallError> {
        self.plan_counted(build, &Progress::new()).await
    }

    async fn plan_counted(
        &self,
        build: &Build<'_>,
        progress: &Progress,
    ) -> Result<Option<ForgePlan>, InstallError> {
        plan(
            &self.shared,
            &self.downloader,
            &self.maven.url,
            build,
            &self.minecraft,
            progress,
        )
        .await
    }

    async fn install(&self, progress: &Progress) -> Result<(), InstallError> {
        let plan = self.plan(VERSION).await?.unwrap();
        progress.expect(plan.size());
        plan.install(&self.downloader, &self.java, progress).await
    }

    async fn install_of(&self, version: &str) -> Result<(), InstallError> {
        let plan = self.plan(version).await?.unwrap();
        plan.install(&self.downloader, &self.java, &Progress::new())
            .await
    }

    fn calls(&self) -> Vec<String> {
        calls(&self.shared.join("neoforge").join(VERSION))
    }

    fn marker(&self) -> PathBuf {
        self.shared.join("neoforge").join(format!("{VERSION}.json"))
    }
}

#[tokio::test]
async fn record_written_before_formats_were_numbered_is_still_read() {
    let dir = Scratch::new("neoforge-format-1");
    let path = dir.join("21.1.249.json");
    std::fs::write(&path, include_str!("../fixtures/format-1/neoforge.json")).unwrap();

    let record = marker::read::<FilesRecord>(&path).await.unwrap().unwrap();

    assert_eq!(record.files.len(), 2);
    assert_eq!(record.files[1].size, 505708);
}

#[tokio::test]
async fn neoforge_is_installed_with_libraries_processor_outputs_and_a_record() {
    let setup = Setup::new("neoforge-install", processors()).await;
    let progress = Progress::new();

    assert!(installed(&setup.shared, &neoforge(VERSION))
        .await
        .unwrap()
        .is_none());
    setup.install(&progress).await.unwrap();

    let read = |path: &str| std::fs::read(setup.shared.join(path)).unwrap();
    assert_eq!(read(&format!("libraries/{TOOL_PATH}")), tool_jar());
    assert_eq!(read(MAPPINGS), b"mappings");
    assert_eq!(setup.site.asked_for(MAPPINGS_PAGE), 1);
    assert!(read(PATCHED).starts_with(b"made"));
    assert!(!setup.shared.join("server.txt").exists());

    let calls = setup.calls();
    assert_eq!(calls.len(), 1, "{calls:?}");
    let text = |path: &str| setup.shared.join(path).to_string_lossy().into_owned();
    assert!(calls[0].contains(TOOL_CLASS));
    assert!(calls[0].contains(&format!("--clean {}", text(MAPPINGS))));
    let made = processors::made_dir(&setup.shared.join("neoforge").join(VERSION).join(WORK_DIR));
    let made = made.join(PATCHED).to_string_lossy().into_owned();
    assert!(calls[0].contains(&format!("--output {made}")), "{calls:?}");
    assert!(calls[0].contains("client.lzma"));

    let snapshot = progress.snapshot();
    assert_eq!(snapshot.done, snapshot.total);
    assert_eq!(snapshot.total, setup.maven.size + b"mappings".len() as u64);
    assert_eq!(
        (snapshot.files_done, snapshot.files_total),
        (1, 1),
        "after the downloads the files of the step are the processors"
    );

    let record: FilesRecord = serde_json::from_slice(&read("neoforge/21.1.249.json")).unwrap();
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

    let loader = installed(&setup.shared, &neoforge(VERSION))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(loader.id, "neoforge-21.1.249");
    assert_eq!(loader.inherits_from, "1.21.1");
    assert_eq!(loader.libraries.len(), 1);
    assert!(matches!(
        &loader.arguments.jvm[0],
        Argument::Plain(value) if value == "-DignoreList=client-extra,${version_name}.jar,client.jar"
    ));
}

#[tokio::test]
async fn install_interrupted_during_the_processors_is_repeated_and_ends_with_the_marker() {
    let setup = Setup::new("neoforge-resume", processors()).await;
    std::fs::write(setup.shared.join("stop"), b"").unwrap();

    let failed = setup.install(&Progress::new()).await;
    assert!(matches!(failed, Err(InstallError::Processor(_))));
    assert!(!setup.marker().exists());
    assert!(installed(&setup.shared, &neoforge(VERSION))
        .await
        .unwrap()
        .is_none());

    std::fs::remove_file(setup.shared.join("stop")).unwrap();
    let progress = Progress::new();
    setup.install(&progress).await.unwrap();

    assert!(setup.marker().is_file());
    assert!(installed(&setup.shared, &neoforge(VERSION))
        .await
        .unwrap()
        .is_some());
    assert_eq!(setup.calls().len(), 2);
    assert_eq!(progress.snapshot().done, progress.snapshot().total);
    assert_eq!(setup.site.asked_for(&format!("/maven/{TOOL_PATH}")), 1);
    assert_eq!(setup.site.asked_for(MAPPINGS_PAGE), 1);
    let installer =
        format!("/maven/net/neoforged/neoforge/{VERSION}/neoforge-{VERSION}-installer.jar");
    assert_eq!(setup.site.asked_for(&installer), 1);
}

#[tokio::test]
async fn processors_count_as_files_while_they_run() {
    let two = json!([
        {"jar": TOOL, "classpath": [TOOL], "args": ["--output", "{ROOT}/first.txt"]},
        {"jar": TOOL, "classpath": [TOOL], "args": [
            "--wait-for", "{ROOT}/go", "--output", "{PATCHED}",
        ]},
    ]);
    let setup = Setup::new("neoforge-counted-runs", two).await;
    let progress = Progress::new();
    let files = || {
        let snapshot = progress.snapshot();
        (snapshot.files_done, snapshot.files_total)
    };

    let mut install = Box::pin(setup.install(&progress));
    let started = tokio::time::timeout(PROCESSOR_STARTS_WITHIN, async {
        while setup.calls().len() < 2 {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    });

    tokio::select! {
        result = &mut install => panic!("the second processor must wait: {result:?}"),
        started = started => started.expect("the second processor must start"),
    }
    assert_eq!(files(), (1, 2), "the first processor has run");
    std::fs::write(setup.shared.join("go"), b"").unwrap();

    install.await.unwrap();
    assert_eq!(files(), (2, 2));
}

#[cfg(windows)]
fn is_any_process_in(folder: &Path) -> bool {
    let aside = folder.with_extension("aside");
    if std::fs::rename(folder, &aside).is_err() {
        return true;
    }
    std::fs::rename(&aside, folder).unwrap();
    false
}

#[cfg(target_os = "linux")]
fn is_any_process_in(folder: &Path) -> bool {
    let folder = folder.canonicalize().unwrap();
    std::fs::read_dir("/proc")
        .unwrap()
        .flatten()
        .any(|process| std::fs::read_link(process.path().join("cwd")).is_ok_and(|at| at == folder))
}

#[cfg(any(windows, target_os = "linux"))]
#[tokio::test]
async fn processor_is_ended_when_the_install_is_dropped() {
    let waits = json!([{"jar": TOOL, "classpath": [TOOL], "args": [
        "--wait-for", "{ROOT}/go", "--output", "{PATCHED}",
    ]}]);
    let setup = Setup::new("neoforge-dropped", waits).await;
    let progress = Progress::new();
    let started = tokio::time::timeout(PROCESSOR_STARTS_WITHIN, async {
        while setup.calls().is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    });

    let work = setup.shared.join("neoforge").join(VERSION).join(WORK_DIR);
    let mut install = Box::pin(setup.install(&progress));

    tokio::select! {
        result = &mut install => panic!("the processor must wait: {result:?}"),
        started = started => started.expect("the processor must start"),
    }
    assert!(
        is_any_process_in(&work),
        "a processor that waits is seen in its folder"
    );
    drop(install);
    until("the processor ended", || !is_any_process_in(&work)).await;
    std::fs::write(setup.shared.join("go"), b"").unwrap();

    assert!(!setup.shared.join(PATCHED).exists());
    assert!(!setup.marker().exists());

    setup.install(&Progress::new()).await.unwrap();
    assert!(setup.shared.join(PATCHED).is_file());
    assert_eq!(setup.calls().len(), 2);
}

#[tokio::test]
async fn processor_that_leaves_its_output_unwritten_fails_the_install() {
    let silent = json!([{"jar": TOOL, "args": ["--clean", "{PATCHED}"]}]);
    let setup = Setup::new("neoforge-no-output", silent).await;

    let result = setup.install(&Progress::new()).await;

    assert!(matches!(result, Err(InstallError::Processor(_))));
    assert_eq!(setup.calls().len(), 1);
    assert!(!setup.marker().exists());
}

#[tokio::test]
async fn output_left_by_an_earlier_run_does_not_count_for_this_one() {
    let silent = json!([{"jar": TOOL, "args": ["--clean", "{PATCHED}"]}]);
    let setup = Setup::new("neoforge-stale-output", silent).await;
    let work = setup.shared.join("neoforge").join(VERSION).join(WORK_DIR);
    let in_place = setup.shared.join(PATCHED);
    let stale = processors::made_dir(&work).join(PATCHED);
    for left in [&in_place, &stale] {
        std::fs::create_dir_all(left.parent().unwrap()).unwrap();
        std::fs::write(left, b"half written by a run that was stopped").unwrap();
    }

    let result = setup.install(&Progress::new()).await;

    assert!(matches!(result, Err(InstallError::Processor(_))));
    assert!(!stale.exists());
    assert!(
        in_place.is_file(),
        "nothing in the shared folder is touched"
    );
    assert!(!setup.marker().exists());
}

const SRG: &str = "libraries/net/minecraft/client/1.21.1-1/client-1.21.1-1-srg.jar";
const OLDER: &str = "21.1.100";
const NEWER: &str = "21.1.265";

fn publish_sharing_an_output(site: &Site, version: &str) {
    let profile = json!({
        "minecraft": "1.21.1",
        "data": {
            "MC_SRG": {"client": "[net.minecraft:client:1.21.1-1:srg]"},
            "PATCHED": {"client": format!("[net.neoforged:neoforge:{version}:client]")},
        },
        "processors": [
            {"jar": TOOL, "classpath": [TOOL], "args": [
                "--wait-for", "{ROOT}/go", "--output", "{MC_SRG}",
            ]},
            {"jar": TOOL, "classpath": [TOOL], "args": ["--clean", "{MC_SRG}", "--output", "{PATCHED}"]},
        ],
        "libraries": [library(site, TOOL, &tool_jar())],
    });
    let metadata = json!({
        "id": format!("neoforge-{version}"),
        "inheritsFrom": "1.21.1",
        "mainClass": "cpw.mods.bootstraplauncher.BootstrapLauncher",
        "arguments": {"jvm": [], "game": []},
        "libraries": [],
    });
    publish_installer(site, version, &profile, &metadata);
}

fn modified(path: &Path) -> std::time::SystemTime {
    std::fs::metadata(path).unwrap().modified().unwrap()
}

#[tokio::test]
async fn output_another_build_runs_on_stays_as_it_is_while_and_after_the_processors_run() {
    let setup = Setup::new("neoforge-shared-output", processors()).await;
    for version in [OLDER, NEWER] {
        publish_sharing_an_output(&setup.site, version);
    }
    let go = setup.shared.join("go");
    std::fs::write(&go, b"").unwrap();
    setup.install_of(OLDER).await.unwrap();
    let srg = setup.shared.join(SRG);
    let made_at = modified(&srg);
    std::fs::remove_file(&go).unwrap();

    let folder = setup.shared.join("neoforge").join(NEWER);
    let mut install = Box::pin(setup.install_of(NEWER));
    let started = tokio::time::timeout(PROCESSOR_STARTS_WITHIN, async {
        while calls(&folder).is_empty() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    });
    tokio::select! {
        result = &mut install => panic!("the processor must wait: {result:?}"),
        started = started => started.expect("the processor must start"),
    }
    assert!(srg.is_file(), "the output of the older build is in place");
    assert!(installed(&setup.shared, &neoforge(OLDER))
        .await
        .unwrap()
        .is_some());
    let call = &calls(&folder)[0];
    assert!(
        !call.contains(&srg.to_string_lossy().into_owned()),
        "{call}"
    );
    std::fs::write(&go, b"").unwrap();
    install.await.unwrap();

    assert_eq!(
        modified(&srg),
        made_at,
        "an output made the same again is not written"
    );
    for version in [OLDER, NEWER] {
        assert!(installed(&setup.shared, &neoforge(version))
            .await
            .unwrap()
            .is_some());
        let marker = setup.shared.join(format!("neoforge/{version}.json"));
        let record: FilesRecord = serde_json::from_slice(&std::fs::read(marker).unwrap()).unwrap();
        let listed = record.files.iter().find(|file| file.path == SRG).unwrap();
        let on_disk = std::fs::read(&srg).unwrap();
        assert_eq!(listed.size, on_disk.len() as u64);
        assert_eq!(listed.sha1, Sha1::of(&on_disk));
    }
    assert!(!folder.join(WORK_DIR).exists());
}

#[tokio::test]
async fn output_that_is_another_file_than_the_processors_made_is_replaced() {
    let setup = Setup::new("neoforge-other-output", processors()).await;
    publish_sharing_an_output(&setup.site, NEWER);
    std::fs::write(setup.shared.join("go"), b"").unwrap();
    let srg = setup.shared.join(SRG);
    std::fs::create_dir_all(srg.parent().unwrap()).unwrap();
    std::fs::write(&srg, b"what another tool wrote there").unwrap();

    setup.install_of(NEWER).await.unwrap();

    assert!(std::fs::read(&srg).unwrap().starts_with(b"made"));
    assert!(installed(&setup.shared, &neoforge(NEWER))
        .await
        .unwrap()
        .is_some());
}

#[tokio::test]
async fn neoforge_that_lost_a_file_is_installed_again() {
    let setup = Setup::new("neoforge-damaged", processors()).await;
    setup.install(&Progress::new()).await.unwrap();

    std::fs::remove_file(setup.shared.join(PATCHED)).unwrap();
    assert!(installed(&setup.shared, &neoforge(VERSION))
        .await
        .unwrap()
        .is_none());
    assert!(setup.marker().is_file(), "a look changes nothing");

    setup.install(&Progress::new()).await.unwrap();
    assert!(setup.shared.join(PATCHED).is_file());
    assert!(installed(&setup.shared, &neoforge(VERSION))
        .await
        .unwrap()
        .is_some());
    assert_eq!(setup.site.asked_for(&format!("/maven/{TOOL_PATH}")), 1);
}

#[tokio::test]
async fn file_outside_the_shared_folder_is_refused_before_a_library_is_downloaded() {
    let setup = Setup::new("neoforge-escape", processors()).await;
    let changes: [fn(&mut Value, &mut Value); 5] = [
        |profile, _| {
            profile["libraries"][0]["downloads"]["artifact"]["path"] = json!("../../evil.jar")
        },
        |_, version| {
            version["libraries"][0]["downloads"]["artifact"]["path"] = json!("../../../evil.jar")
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
    assert_eq!(setup.site.asked_for(&format!("/maven/{TOOL_PATH}")), 0);
    assert!(setup.calls().is_empty());
    assert!(!setup.shared.join("neoforge/21.1.249/install").exists());
    let left: Vec<_> = std::fs::read_dir(&setup.shared)
        .unwrap()
        .map(|entry| entry.unwrap().file_name())
        .collect();
    assert_eq!(left, ["neoforge"]);

    for version in ["../21.1.249", "a/b", ""] {
        assert!(matches!(
            installed(&setup.shared, &neoforge(version)).await,
            Err(InstallError::UnsafePath)
        ));
        let result = setup.plan(version).await.map(|plan| plan.is_some());
        assert!(matches!(result, Err(InstallError::UnsafePath)), "{version}");
    }
}

#[tokio::test]
async fn the_installer_counts_into_the_progress_once() {
    let setup = Setup::new("neoforge-counted", processors()).await;
    let progress = Progress::new();

    setup
        .plan_counted(&neoforge(VERSION), &progress)
        .await
        .unwrap()
        .unwrap();
    let installer = std::fs::metadata(
        setup
            .shared
            .join("neoforge/21.1.249/install")
            .join(INSTALLER_FILE),
    )
    .unwrap()
    .len();
    let counted = progress.snapshot();
    assert_eq!((counted.done, counted.total), (installer, installer));

    setup
        .plan_counted(&neoforge(VERSION), &progress)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(progress.snapshot(), counted);
}

#[tokio::test]
async fn version_that_was_never_published_is_reported() {
    let setup = Setup::new("neoforge-unknown", processors()).await;

    let result = setup.plan("21.1.999").await.map(|plan| plan.is_some());

    assert!(
        matches!(result, Err(InstallError::UnknownLoader(name)) if name == "NeoForge 21.1.999")
    );
}

#[tokio::test]
async fn installer_that_does_not_match_its_published_hash_is_refused() {
    let setup = Setup::new("neoforge-tampered", processors()).await;
    let (profile, version, _) = parts(&setup.site, "1.21.1", json!([]));
    let (page, _) = publish_installer(&setup.site, VERSION, &profile, &version);
    setup
        .site
        .page(&page, archive_of(&[(PROFILE_ENTRY, b"{}")]));

    let result = setup.plan(VERSION).await.map(|plan| plan.is_some());
    assert!(matches!(result, Err(InstallError::Mismatch)));

    setup.site.page(&format!("{page}.sha1"), b"<html>");
    let result = setup.plan(VERSION).await.map(|plan| plan.is_some());
    assert!(matches!(result, Err(InstallError::Mismatch)));
    assert!(!setup
        .shared
        .join("neoforge/21.1.249/install/installer.jar")
        .exists());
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
}

#[tokio::test]
async fn forge_is_installed_from_its_maven_with_the_client_its_processors_write() {
    let setup = Setup::new("forge-install", processors()).await;
    let maven = publish_forge(&setup.site, "1.21.1");
    let build = forge(FORGE_VERSION);
    let progress = Progress::new();

    let plan = setup.plan_of(&build).await.unwrap().unwrap();
    progress.expect(plan.size());
    plan.install(&setup.downloader, &setup.java, &progress)
        .await
        .unwrap();

    let snapshot = progress.snapshot();
    assert_eq!(snapshot.done, snapshot.total);
    assert_eq!(snapshot.total, maven.size);
    assert_eq!(setup.site.asked_for(MAPPINGS_PAGE), 0);
    let calls = calls(&setup.shared.join("forge/1.21.1-52.1.0"));
    assert_eq!(calls.len(), 2, "{calls:?}");
    assert!(calls[0].contains("--sanitize"), "{}", calls[0]);
    let patched = format!("libraries/{}", forge_patched("1.21.1"));
    assert!(std::fs::read(setup.shared.join(&patched))
        .unwrap()
        .starts_with(b"made"));
    assert!(setup.shared.join("forge/1.21.1-52.1.0.json").is_file());
    assert!(!setup.shared.join("forge/1.21.1-52.1.0/install").exists());

    let loader = installed(&setup.shared, &build).await.unwrap().unwrap();
    assert_eq!(loader.id, "1.21.1-forge-52.1.0");
    assert_eq!(loader.inherits_from, "1.21.1");
    assert_eq!(
        loader.main_class,
        "net.minecraftforge.bootstrap.ForgeBootstrap"
    );
    let recorded = recorded(&setup.shared, &build).await.unwrap().unwrap();
    assert_eq!(recorded.name, "Forge 52.1.0");
    assert!(recorded.files.iter().any(|file| file.path == patched));
    assert!(installed(&setup.shared, &neoforge(VERSION))
        .await
        .unwrap()
        .is_none());
}

#[tokio::test]
async fn forge_build_that_was_never_published_for_the_minecraft_version_is_reported() {
    let setup = Setup::new("forge-unknown", processors()).await;
    publish_forge(&setup.site, "1.21.1");
    let elsewhere = Build {
        minecraft_version: "1.21.4",
        ..forge(FORGE_VERSION)
    };

    let result = setup.plan_of(&elsewhere).await.map(|plan| plan.is_some());

    assert!(matches!(
        result,
        Err(InstallError::UnknownLoader(name)) if name == "Forge 52.1.0 for Minecraft 1.21.4"
    ));
    let escape = Build {
        minecraft_version: "../1.21.1",
        ..forge(FORGE_VERSION)
    };
    assert!(matches!(
        setup.plan_of(&escape).await,
        Err(InstallError::UnsafePath)
    ));
}

#[tokio::test]
async fn neoforge_for_minecraft_1_20_1_is_planned_from_its_forge_named_installer() {
    let setup = Setup::new("neoforge-1-20-1", json!([])).await;
    let (profile, version, _) = parts(&setup.site, "1.20.1", json!([]));
    let page = "/maven/net/neoforged/forge/1.20.1-47.1.106/forge-1.20.1-47.1.106-installer.jar";
    publish_installer_at(&setup.site, page, &profile, &version);
    let build = Build {
        family: Family::NeoForge,
        version: "47.1.106",
        minecraft_version: "1.20.1",
    };

    let plan = setup.plan_of(&build).await.unwrap().unwrap();

    assert_eq!(plan.name, "NeoForge 47.1.106");
    assert_eq!(
        plan.place.metadata(),
        setup
            .shared
            .join("neoforge")
            .join("1.20.1-47.1.106")
            .join("version.json")
    );
    assert_eq!(setup.site.asked_for(page), 1);
    let unpublished = Build {
        version: "47.1.999",
        ..build
    };
    assert!(matches!(
        setup.plan_of(&unpublished).await,
        Err(InstallError::UnknownLoader(name)) if name == "NeoForge 47.1.999 for Minecraft 1.20.1"
    ));
}

#[tokio::test]
async fn neoforge_for_a_minecraft_version_before_its_first_is_reported_as_never_made() {
    let setup = Setup::new("neoforge-never-made", json!([])).await;
    let before = Build {
        family: Family::NeoForge,
        version: "47.1.106",
        minecraft_version: "1.19.4",
    };

    let result = setup.plan_of(&before).await.map(|plan| plan.is_some());

    assert!(matches!(
        result,
        Err(InstallError::LoaderNeverMade { loader, minecraft })
            if loader == "NeoForge" && minecraft == "1.19.4"
    ));
    assert!(setup.site.targets().is_empty());
}
