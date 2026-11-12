use serde_json::json;

use super::*;
use crate::testing::{scratch_dir, Site};

pub(crate) const VERSION: &str = "0.16.5";
const MINECRAFT: &str = "1.21.1";
const ASM: &str = "org.ow2.asm:asm:9.6";
const LOADER: &str = "net.fabricmc:fabric-loader:0.16.5";
const MAIN_CLASS: &str = "net.fabricmc.loader.impl.launch.knot.KnotClient";

pub(crate) struct Meta {
    pub url: String,
    /// The bytes of every library the published profile lists.
    pub size: u64,
}

fn library(site: &Site, name: &str, contents: &[u8], hashed: bool) -> Value {
    let page = format!("/maven/{}", maven::artifact_path(name).unwrap());
    site.page(&page, contents);
    let mut library = json!({"name": name, "url": site.url("/maven/")});
    if hashed {
        library["sha1"] = json!(Sha1::of(contents));
        library["size"] = json!(contents.len());
    } else {
        site.page(
            &format!("{page}.sha1"),
            Sha1::of(contents).to_string().as_bytes(),
        );
    }
    library
}

fn profile(minecraft_version: &str, version: &str, libraries: Value) -> Value {
    json!({
        "id": format!("fabric-loader-{version}-{minecraft_version}"),
        "inheritsFrom": minecraft_version,
        "mainClass": MAIN_CLASS,
        "arguments": {"game": [], "jvm": ["-DFabricMcEmu= net.minecraft.client.main.Main "]},
        "libraries": libraries,
    })
}

fn meta_path(family: Family) -> &'static str {
    match family {
        Family::Fabric => "/meta",
        Family::Quilt => "/quilt-meta",
    }
}

fn publish_profile(site: &Site, version: &str, minecraft_version: &str, profile: &Value) {
    publish_profile_of(site, Family::Fabric, version, minecraft_version, profile);
}

fn publish_profile_of(
    site: &Site,
    family: Family,
    version: &str,
    minecraft_version: &str,
    profile: &Value,
) {
    site.page(
        &format!(
            "{}/versions/loader/{minecraft_version}/{version}/profile/json",
            meta_path(family)
        ),
        &serde_json::to_vec(profile).unwrap(),
    );
}

fn publish_mappings(site: &Site, family: Family, minecraft_version: &str) {
    site.page(
        &format!(
            "{}/versions/intermediary/{minecraft_version}",
            meta_path(family)
        ),
        &serde_json::to_vec(&json!([{"version": minecraft_version, "stable": true}])).unwrap(),
    );
}

/// Fabric `version` for Minecraft `minecraft_version` on the site, with three libraries that publish their hashes.
pub(crate) fn publish(site: &Site, version: &str, minecraft_version: &str) -> Meta {
    let intermediary = format!("net.fabricmc:intermediary:{minecraft_version}");
    let libraries = json!([
        library(site, ASM, b"asm", true),
        library(site, &intermediary, b"mappings", true),
        library(site, LOADER, b"loader", true),
    ]);
    publish_profile(
        site,
        version,
        minecraft_version,
        &profile(minecraft_version, version, libraries),
    );
    publish_mappings(site, Family::Fabric, minecraft_version);
    site.page(
        "/meta/versions/intermediary/1.99",
        &serde_json::to_vec(&json!([])).unwrap(),
    );
    Meta {
        url: site.url("/meta"),
        size: (b"asm".len() + b"mappings".len() + b"loader".len()) as u64,
    }
}

pub(crate) const QUILT_VERSION: &str = "0.29.2";
pub(crate) const QUILT_MAIN_CLASS: &str = "org.quiltmc.loader.impl.launch.knot.KnotClient";
const QUILT_LOADER_PATH: &str = "libraries/org/quiltmc/quilt-loader/0.29.2/quilt-loader-0.29.2.jar";

/// Quilt `version` for Minecraft `minecraft_version` on the site as Quilt's meta server publishes it: three libraries without hashes, each with its hash next to it, no JVM arguments, and no page for a Minecraft version without mappings.
pub(crate) fn publish_quilt(site: &Site, version: &str, minecraft_version: &str) -> Meta {
    let loader = format!("org.quiltmc:quilt-loader:{version}");
    let hashed = format!("org.quiltmc:hashed:{minecraft_version}");
    let intermediary = format!("net.fabricmc:intermediary:{minecraft_version}");
    let libraries = json!([
        library(site, &loader, b"quilt loader", false),
        library(site, &hashed, b"hashed", false),
        library(site, &intermediary, b"mappings", false),
    ]);
    let profile = json!({
        "id": format!("quilt-loader-{version}-{minecraft_version}"),
        "inheritsFrom": minecraft_version,
        "type": "release",
        "mainClass": QUILT_MAIN_CLASS,
        "arguments": {"game": []},
        "libraries": libraries,
    });
    publish_profile_of(site, Family::Quilt, version, minecraft_version, &profile);
    publish_mappings(site, Family::Quilt, minecraft_version);
    Meta {
        url: site.url(meta_path(Family::Quilt)),
        size: (b"quilt loader".len() + b"hashed".len() + b"mappings".len()) as u64,
    }
}

struct Setup {
    site: Site,
    shared: PathBuf,
    meta: Meta,
    downloader: Downloader,
}

impl Setup {
    async fn new(test: &str) -> Self {
        let shared = scratch_dir(test);
        let site = Site::open().await;
        let meta = publish(&site, VERSION, MINECRAFT);
        Self {
            site,
            shared,
            meta,
            downloader: Downloader::for_tests(),
        }
    }

    async fn plan(
        &self,
        version: &str,
        minecraft_version: &str,
    ) -> Result<Option<FabricPlan>, InstallError> {
        plan(
            &self.shared,
            &self.downloader,
            &self.meta.url,
            Family::Fabric,
            version,
            minecraft_version,
        )
        .await
    }

    async fn install(&self, progress: &Progress) -> Result<(), InstallError> {
        let plan = self.plan(VERSION, MINECRAFT).await?.unwrap();
        progress.expect(plan.size());
        plan.install(&self.downloader, progress).await
    }

    fn asked_for(&self, page: &str) -> usize {
        let requests = self.site.requests();
        requests.iter().filter(|request| *request == page).count()
    }

    fn marker(&self) -> PathBuf {
        self.shared
            .join("fabric")
            .join(format!("{VERSION}-{MINECRAFT}.json"))
    }

    fn clean(self) {
        let _ = std::fs::remove_dir_all(&self.shared);
    }
}

const ASM_PATH: &str = "libraries/org/ow2/asm/asm/9.6/asm-9.6.jar";
const LOADER_PATH: &str = "libraries/net/fabricmc/fabric-loader/0.16.5/fabric-loader-0.16.5.jar";

#[tokio::test]
async fn fabric_is_installed_with_its_libraries_and_a_record_in_minecrafts_form() {
    let setup = Setup::new("fabric-install").await;
    let progress = Progress::new();

    assert!(installed(&setup.shared, Family::Fabric, VERSION, MINECRAFT)
        .await
        .unwrap()
        .is_none());
    setup.install(&progress).await.unwrap();

    let read = |path: &str| std::fs::read(setup.shared.join(path)).unwrap();
    assert_eq!(read(ASM_PATH), b"asm");
    assert_eq!(read(LOADER_PATH), b"loader");
    let snapshot = progress.snapshot();
    assert_eq!(snapshot.done, snapshot.total);
    assert_eq!(snapshot.total, setup.meta.size);

    let record: FabricRecord = serde_json::from_slice(&read("fabric/0.16.5-1.21.1.json")).unwrap();
    let recorded: Vec<_> = record.files.iter().map(|file| file.path.as_str()).collect();
    assert_eq!(
        recorded,
        [
            ASM_PATH,
            "libraries/net/fabricmc/intermediary/1.21.1/intermediary-1.21.1.jar",
            LOADER_PATH,
            "fabric/0.16.5-1.21.1/version.json",
        ]
    );
    for file in &record.files {
        let on_disk = read(&file.path);
        assert_eq!(on_disk.len() as u64, file.size, "{}", file.path);
        assert_eq!(Sha1::of(&on_disk), file.sha1, "{}", file.path);
    }

    let loader = installed(&setup.shared, Family::Fabric, VERSION, MINECRAFT)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(loader.id, "fabric-loader-0.16.5-1.21.1");
    assert_eq!(loader.inherits_from, MINECRAFT);
    assert_eq!(loader.main_class, MAIN_CLASS);
    assert_eq!(loader.libraries.len(), 3);
    let artifact = loader.libraries[0].downloads.as_ref().unwrap();
    let artifact = artifact.artifact.as_ref().unwrap();
    assert_eq!(artifact.path, "org/ow2/asm/asm/9.6/asm-9.6.jar");
    assert_eq!(
        artifact.url,
        setup.site.url("/maven/org/ow2/asm/asm/9.6/asm-9.6.jar")
    );
    assert_eq!(artifact.size, 3);
    assert_eq!(artifact.sha1, Sha1::of(b"asm"));

    let requests = setup.site.requests().len();
    let again = setup.plan(VERSION, MINECRAFT).await.unwrap().unwrap();
    again
        .install(&setup.downloader, &Progress::new())
        .await
        .unwrap();
    assert_eq!(
        setup.asked_for(&format!("/{ASM_PATH}").replace("/libraries/", "/maven/")),
        1
    );
    assert_eq!(
        setup.site.requests().len(),
        requests + 1,
        "only the profile is asked for again"
    );
    setup.clean();
}

#[tokio::test]
async fn library_without_a_published_hash_is_fetched_with_the_hash_next_to_it() {
    let setup = Setup::new("fabric-unhashed").await;
    let old = "0.14.9";
    let loader = "net.fabricmc:fabric-loader:0.14.9";
    let libraries = json!([
        library(&setup.site, ASM, b"asm", false),
        library(&setup.site, loader, b"old loader", false),
    ]);
    publish_profile(
        &setup.site,
        old,
        MINECRAFT,
        &profile(MINECRAFT, old, libraries),
    );
    let jar = "/maven/net/fabricmc/fabric-loader/0.14.9/fabric-loader-0.14.9.jar";

    let plan = setup.plan(old, MINECRAFT).await.unwrap().unwrap();

    assert_eq!(plan.size(), (b"asm".len() + b"old loader".len()) as u64);
    assert_eq!(setup.asked_for(&format!("{jar}.sha1")), 1);
    assert_eq!(setup.asked_for(jar), 1);
    let progress = Progress::new();
    progress.expect(plan.size());
    plan.install(&setup.downloader, &progress).await.unwrap();
    assert_eq!(
        setup.asked_for(jar),
        1,
        "the file is in place before the batch"
    );
    assert_eq!(progress.snapshot().done, progress.snapshot().total);
    let metadata = installed(&setup.shared, Family::Fabric, old, MINECRAFT)
        .await
        .unwrap()
        .unwrap();
    let artifact = metadata.libraries[1].downloads.as_ref().unwrap();
    assert_eq!(
        artifact.artifact.as_ref().unwrap().size,
        b"old loader".len() as u64
    );

    setup.plan(old, MINECRAFT).await.unwrap().unwrap();
    assert_eq!(
        setup.asked_for(jar),
        1,
        "a file in place with its hash is kept"
    );

    setup.site.page(&format!("{jar}.sha1"), b"<html>");
    std::fs::remove_file(
        setup
            .shared
            .join("libraries/net/fabricmc/fabric-loader/0.14.9/fabric-loader-0.14.9.jar"),
    )
    .unwrap();
    let result = setup.plan(old, MINECRAFT).await.map(|plan| plan.is_some());
    assert!(matches!(result, Err(InstallError::Mismatch)));
    setup.clean();
}

#[tokio::test]
async fn published_hash_without_a_size_is_kept_and_a_library_listed_twice_is_taken_once() {
    let setup = Setup::new("fabric-half-hashed").await;
    let old = "0.14.9";
    let loader = "net.fabricmc:fabric-loader:0.14.9";
    let mut half = library(&setup.site, loader, b"old loader", true);
    half.as_object_mut().unwrap().remove("size");
    let libraries = json!([
        library(&setup.site, ASM, b"asm", false),
        half,
        library(&setup.site, ASM, b"asm", false),
    ]);
    publish_profile(
        &setup.site,
        old,
        MINECRAFT,
        &profile(MINECRAFT, old, libraries),
    );
    let jar = "/maven/net/fabricmc/fabric-loader/0.14.9/fabric-loader-0.14.9.jar";
    let asm = "/maven/org/ow2/asm/asm/9.6/asm-9.6.jar";

    let plan = setup.plan(old, MINECRAFT).await.unwrap().unwrap();

    assert_eq!(plan.size(), (b"asm".len() + b"old loader".len()) as u64);
    assert_eq!(setup.asked_for(&format!("{jar}.sha1")), 0);
    assert_eq!(setup.asked_for(jar), 1);
    assert_eq!(setup.asked_for(&format!("{asm}.sha1")), 1);
    assert_eq!(setup.asked_for(asm), 1);
    assert_eq!(plan.record.files.len(), 3, "two libraries and the metadata");
    let stored: Value = serde_json::from_slice(&plan.metadata).unwrap();
    let names: Vec<_> = stored["libraries"]
        .as_array()
        .unwrap()
        .iter()
        .map(|library| library["name"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(names, [ASM, loader]);

    setup.site.page(jar, b"tampered");
    std::fs::remove_file(
        setup
            .shared
            .join("libraries/net/fabricmc/fabric-loader/0.14.9/fabric-loader-0.14.9.jar"),
    )
    .unwrap();
    let result = setup.plan(old, MINECRAFT).await.map(|plan| plan.is_some());
    assert!(matches!(result, Err(InstallError::Mismatch)));
    setup.clean();
}

#[tokio::test]
async fn fabric_that_lost_a_file_is_installed_again() {
    let setup = Setup::new("fabric-damaged").await;
    setup.install(&Progress::new()).await.unwrap();

    std::fs::remove_file(setup.shared.join(LOADER_PATH)).unwrap();
    assert!(installed(&setup.shared, Family::Fabric, VERSION, MINECRAFT)
        .await
        .unwrap()
        .is_none());
    assert!(!setup.marker().exists());

    setup.install(&Progress::new()).await.unwrap();
    assert!(setup.shared.join(LOADER_PATH).is_file());
    assert!(installed(&setup.shared, Family::Fabric, VERSION, MINECRAFT)
        .await
        .unwrap()
        .is_some());
    assert_eq!(setup.asked_for("/maven/org/ow2/asm/asm/9.6/asm-9.6.jar"), 1);
    setup.clean();
}

#[tokio::test]
async fn version_that_was_never_published_and_minecraft_without_mappings_are_told_apart() {
    let setup = Setup::new("fabric-unknown").await;

    let result = setup
        .plan("0.99.0", MINECRAFT)
        .await
        .map(|plan| plan.is_some());
    assert!(matches!(result, Err(InstallError::UnknownLoader(name)) if name == "Fabric 0.99.0"));

    assert!(setup.plan(VERSION, "1.99").await.unwrap().is_none());

    setup.site.refuse(
        "/meta/versions/loader/1.99/0.16.5/profile/json",
        400,
        usize::MAX,
        None,
    );
    assert!(setup.plan(VERSION, "1.99").await.unwrap().is_none());
    setup.site.refuse(
        "/meta/versions/loader/1.21.1/0.16.5/profile/json",
        503,
        usize::MAX,
        None,
    );
    let result = setup
        .plan(VERSION, MINECRAFT)
        .await
        .map(|plan| plan.is_some());
    assert!(matches!(result, Err(InstallError::Service { status: 503 })));
    setup.clean();
}

#[tokio::test]
async fn profile_for_another_minecraft_version_is_refused() {
    let setup = Setup::new("fabric-mismatch").await;
    let libraries = json!([library(&setup.site, ASM, b"asm", true)]);
    publish_profile(
        &setup.site,
        VERSION,
        "1.21.4",
        &profile(MINECRAFT, VERSION, libraries),
    );
    publish_mappings(&setup.site, Family::Fabric, "1.21.4");

    assert!(setup.plan(VERSION, "1.21.4").await.unwrap().is_none());
    assert_eq!(setup.asked_for("/maven/org/ow2/asm/asm/9.6/asm-9.6.jar"), 0);
    setup.clean();
}

#[tokio::test]
async fn file_outside_the_shared_folder_is_refused_before_a_library_is_downloaded() {
    let setup = Setup::new("fabric-escape").await;
    for name in ["..:asm:9.6", "org.ow2.asm:../../asm:9.6", "org.ow2.asm:asm"] {
        let libraries = json!([library(&setup.site, ASM, b"asm", true), {"name": name, "url": setup.site.url("/maven/"), "sha1": Sha1::of(b"x"), "size": 1}]);
        publish_profile(
            &setup.site,
            VERSION,
            MINECRAFT,
            &profile(MINECRAFT, VERSION, libraries),
        );
        let result = setup
            .plan(VERSION, MINECRAFT)
            .await
            .map(|plan| plan.is_some());
        assert!(matches!(result, Err(InstallError::UnsafePath)), "{name}");
    }
    assert_eq!(setup.asked_for("/maven/org/ow2/asm/asm/9.6/asm-9.6.jar"), 0);
    assert!(!setup.shared.join("libraries").exists());

    for (version, minecraft) in [("../0.16.5", MINECRAFT), (VERSION, "a/b"), ("", MINECRAFT)] {
        assert!(matches!(
            installed(&setup.shared, Family::Fabric, version, minecraft).await,
            Err(InstallError::UnsafePath)
        ));
        let result = setup
            .plan(version, minecraft)
            .await
            .map(|plan| plan.is_some());
        assert!(
            matches!(result, Err(InstallError::UnsafePath)),
            "{version} {minecraft}"
        );
    }
    setup.clean();
}

#[tokio::test]
async fn profile_in_a_form_the_launcher_does_not_know_is_refused() {
    let setup = Setup::new("fabric-broken").await;
    let mut broken = profile(MINECRAFT, VERSION, json!([]));
    broken.as_object_mut().unwrap().remove("mainClass");
    publish_profile(&setup.site, VERSION, MINECRAFT, &broken);

    let result = setup
        .plan(VERSION, MINECRAFT)
        .await
        .map(|plan| plan.is_some());

    assert!(matches!(result, Err(InstallError::Response(_))));
    setup.clean();
}

#[tokio::test]
async fn versions_are_listed_with_the_stable_ones_first() {
    let site = Site::open().await;
    site.page(
        "/meta/versions/loader",
        &serde_json::to_vec(&json!([
            {"separator": ".", "build": 0, "maven": "net.fabricmc:fabric-loader:0.20.0", "version": "0.20.0", "stable": false},
            {"separator": ".", "build": 5, "maven": "net.fabricmc:fabric-loader:0.19.5", "version": "0.19.5", "stable": true},
            {"separator": ".", "build": 4, "maven": "net.fabricmc:fabric-loader:0.19.4", "version": "0.19.4", "stable": false},
            {"separator": ".", "build": 5, "maven": "net.fabricmc:fabric-loader:0.16.5", "version": "0.16.5", "stable": true},
        ]))
        .unwrap(),
    );

    site.page(
        "/meta/versions/intermediary/1.21.1",
        &serde_json::to_vec(&json!([{"maven": "net.fabricmc:intermediary:1.21.1", "version": "1.21.1", "stable": true}])).unwrap(),
    );
    site.page(
        "/meta/versions/intermediary/1.99",
        &serde_json::to_vec(&json!([])).unwrap(),
    );

    let listed = versions(&Downloader::for_tests(), &site.url("/meta"), "1.21.1")
        .await
        .unwrap();

    let names: Vec<_> = listed
        .iter()
        .map(|loader| (loader.version.as_str(), loader.stable))
        .collect();
    assert_eq!(
        names,
        [
            ("0.19.5", true),
            ("0.16.5", true),
            ("0.20.0", false),
            ("0.19.4", false)
        ]
    );
    let without_mappings = versions(&Downloader::for_tests(), &site.url("/meta"), "1.99")
        .await
        .unwrap();
    assert!(without_mappings.is_empty());
}

#[tokio::test]
async fn quilt_is_installed_in_its_own_folder_with_the_hashes_next_to_its_libraries() {
    let setup = Setup::new("quilt-install").await;
    let meta = publish_quilt(&setup.site, QUILT_VERSION, MINECRAFT);
    let plan_quilt = || {
        plan(
            &setup.shared,
            &setup.downloader,
            &meta.url,
            Family::Quilt,
            QUILT_VERSION,
            MINECRAFT,
        )
    };

    let planned = plan_quilt().await.unwrap().unwrap();
    assert_eq!(planned.size(), meta.size);
    let progress = Progress::new();
    progress.expect(planned.size());
    planned.install(&setup.downloader, &progress).await.unwrap();

    let jar = "/maven/org/quiltmc/quilt-loader/0.29.2/quilt-loader-0.29.2.jar";
    assert_eq!(setup.asked_for(&format!("{jar}.sha1")), 1);
    assert_eq!(setup.asked_for(jar), 1);
    assert_eq!(progress.snapshot().done, progress.snapshot().total);
    assert_eq!(
        std::fs::read(setup.shared.join(QUILT_LOADER_PATH)).unwrap(),
        b"quilt loader"
    );
    assert!(setup.shared.join("quilt/0.29.2-1.21.1.json").is_file());
    assert!(!setup.shared.join("fabric").exists());
    let loader = installed(&setup.shared, Family::Quilt, QUILT_VERSION, MINECRAFT)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(loader.id, "quilt-loader-0.29.2-1.21.1");
    assert_eq!(loader.main_class, QUILT_MAIN_CLASS);
    assert_eq!(loader.libraries.len(), 3);
    assert!(loader.arguments.jvm.is_empty());
    assert!(
        installed(&setup.shared, Family::Fabric, QUILT_VERSION, MINECRAFT)
            .await
            .unwrap()
            .is_none()
    );
    let recorded = recorded(&setup.shared, Family::Quilt, QUILT_VERSION, MINECRAFT)
        .await
        .unwrap()
        .unwrap();
    assert_eq!(recorded.name, "Quilt 0.29.2 for Minecraft 1.21.1");

    plan_quilt().await.unwrap().unwrap();
    assert_eq!(setup.asked_for(jar), 1, "a library in place is kept");
    setup.clean();
}

#[tokio::test]
async fn quilt_version_never_published_and_minecraft_quilt_has_no_page_for_are_told_apart() {
    let setup = Setup::new("quilt-unknown").await;
    let meta = publish_quilt(&setup.site, QUILT_VERSION, MINECRAFT);
    let plan_quilt = |version: &'static str, minecraft: &'static str| {
        plan(
            &setup.shared,
            &setup.downloader,
            &meta.url,
            Family::Quilt,
            version,
            minecraft,
        )
    };

    let result = plan_quilt("0.99.0", MINECRAFT)
        .await
        .map(|plan| plan.is_some());
    assert!(matches!(result, Err(InstallError::UnknownLoader(name)) if name == "Quilt 0.99.0"));
    assert!(plan_quilt(QUILT_VERSION, "1.99").await.unwrap().is_none());
    assert_eq!(setup.asked_for("/quilt-meta/versions/intermediary/1.99"), 1);
    setup.clean();
}

#[tokio::test]
async fn quilt_versions_without_a_stable_mark_are_stable_without_a_pre_release_part() {
    let site = Site::open().await;
    site.page(
        "/quilt-meta/versions/loader",
        &serde_json::to_vec(&json!([
            {"separator": ".", "build": 4, "maven": "org.quiltmc:quilt-loader:0.31.0-beta.4", "version": "0.31.0-beta.4"},
            {"separator": ".", "build": 1, "maven": "org.quiltmc:quilt-loader:0.30.1", "version": "0.30.1"},
            {"separator": ".", "build": 1, "maven": "org.quiltmc:quilt-loader:0.30.0-beta.1", "version": "0.30.0-beta.1"},
            {"separator": ".", "build": 2, "maven": "org.quiltmc:quilt-loader:0.29.2", "version": "0.29.2"},
        ]))
        .unwrap(),
    );

    site.page(
        "/quilt-meta/versions/intermediary/1.21.1",
        &serde_json::to_vec(&json!([{"maven": "org.quiltmc:hashed:1.21.1", "version": "1.21.1"}]))
            .unwrap(),
    );

    let listed = versions(&Downloader::for_tests(), &site.url("/quilt-meta"), "1.21.1")
        .await
        .unwrap();

    let names: Vec<_> = listed
        .iter()
        .map(|loader| (loader.version.as_str(), loader.stable))
        .collect();
    assert_eq!(
        names,
        [
            ("0.30.1", true),
            ("0.29.2", true),
            ("0.31.0-beta.4", false),
            ("0.30.0-beta.1", false)
        ]
    );
    let without_page = versions(&Downloader::for_tests(), &site.url("/quilt-meta"), "1.99")
        .await
        .unwrap();
    assert!(without_page.is_empty());
}
