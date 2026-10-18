use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::fs;

use crate::{
    download::{write_in_place, Batch, Downloader},
    error::InstallError,
    files::Files,
    hash::Sha1,
    layout::safe_relative,
    loader::LoaderMetadata,
    marker::{self, InstalledFile, Recorded, Versioned},
    maven,
    metadata::{fetch_bytes, fetch_bytes_within, fetch_json},
    minecraft::LIBRARIES_DIR,
    progress::Progress,
};

pub(crate) const META_URL: &str = "https://meta.fabricmc.net/v2";
const FABRIC_DIR: &str = "fabric";
const METADATA_FILE: &str = "version.json";
/// Where a library lies when its profile entry names no maven.
const MOJANG_LIBRARIES_URL: &str = "https://libraries.minecraft.net/";
const LIBRARY_MAX_BYTES: usize = 64 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct FabricRecord {
    files: Vec<InstalledFile>,
}

impl Versioned for FabricRecord {
    const FORMAT: u32 = 1;
}

/// One version of the Fabric loader, as its meta server lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoaderVersion {
    pub version: String,
    pub stable: bool,
}

#[derive(Deserialize)]
struct Profile {
    #[serde(rename = "inheritsFrom")]
    inherits_from: String,
    libraries: Vec<ProfileLibrary>,
}

/// A library as the profile names it: a maven name and the maven it lies on. Loaders from 0.15 on publish the file's hash and size too.
#[derive(Deserialize)]
struct ProfileLibrary {
    name: String,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    sha1: Option<Sha1>,
    #[serde(default)]
    size: Option<u64>,
}

struct Place {
    name: String,
    metadata: PathBuf,
    marker: PathBuf,
}

fn one_name(part: &str) -> Result<(), InstallError> {
    safe_relative(part)
        .filter(|name| name.components().count() == 1)
        .map(|_| ())
        .ok_or(InstallError::UnsafePath)
}

/// A loader version is installed once per Minecraft version: its profile carries the mappings of that version.
fn place(shared: &Path, version: &str, minecraft_version: &str) -> Result<Place, InstallError> {
    one_name(version)?;
    one_name(minecraft_version)?;
    let id = format!("{version}-{minecraft_version}");
    let fabric = shared.join(FABRIC_DIR);
    Ok(Place {
        name: format!("{FABRIC_DIR}/{id}"),
        metadata: fabric.join(&id).join(METADATA_FILE),
        marker: fabric.join(format!("{id}.json")),
    })
}

fn name(version: &str, minecraft_version: &str) -> String {
    format!("Fabric {version} for Minecraft {minecraft_version}")
}

pub(crate) async fn installed(
    shared: &Path,
    version: &str,
    minecraft_version: &str,
) -> Result<Option<LoaderMetadata>, InstallError> {
    let place = place(shared, version, minecraft_version)?;
    let Some(found) = marker::read_shared::<FabricRecord>(&place.marker).await? else {
        return Ok(None);
    };
    if !marker::files_in_place(shared, found.record.files).await {
        log::warn!("{} has lost files", name(version, minecraft_version));
        marker::discard(&place.marker, found.newer).await?;
        return Ok(None);
    }
    let Ok(stored) = fs::read(&place.metadata).await else {
        return marker::unusable(found.newer);
    };
    match serde_json::from_slice(&stored) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) => {
            log::warn!(
                "the stored metadata of {} is unreadable: {error}",
                name(version, minecraft_version)
            );
            marker::unusable(found.newer)
        }
    }
}

pub(crate) async fn recorded(
    shared: &Path,
    version: &str,
    minecraft_version: &str,
) -> Result<Option<Recorded>, InstallError> {
    let place = place(shared, version, minecraft_version)?;
    let found = marker::read_shared::<FabricRecord>(&place.marker).await?;
    Ok(found.map(|found| Recorded {
        name: name(version, minecraft_version),
        base: shared.to_owned(),
        marker: place.marker,
        files: found.record.files,
        newer: found.newer,
    }))
}

/// The loader versions Fabric publishes, the stable ones first and each group the newest first.
pub(crate) async fn versions(
    downloader: &Downloader,
    meta_url: &str,
) -> Result<Vec<LoaderVersion>, InstallError> {
    let mut listed: Vec<LoaderVersion> =
        fetch_json(downloader, &format!("{meta_url}/versions/loader"), None).await?;
    listed.sort_by_key(|loader| !loader.stable);
    Ok(listed)
}

/// Whether Fabric has mappings for this Minecraft version: without them no loader version runs on it.
async fn has_mappings(
    downloader: &Downloader,
    meta_url: &str,
    minecraft_version: &str,
) -> Result<bool, InstallError> {
    let url = format!("{meta_url}/versions/intermediary/{minecraft_version}");
    let mappings: Vec<Value> = fetch_json(downloader, &url, None).await?;
    Ok(!mappings.is_empty())
}

/// Everything a Fabric version still needs, worked out before the first library is downloaded.
pub(crate) struct FabricPlan {
    name: String,
    batch: Batch,
    metadata_path: PathBuf,
    metadata: Vec<u8>,
    marker: PathBuf,
    record: FabricRecord,
}

/// `None` when Fabric has no mappings for this Minecraft version. The profile the meta server builds is stored in the form Minecraft's own metadata has, so the launch reads both alike.
pub(crate) async fn plan(
    shared: &Path,
    downloader: &Downloader,
    meta_url: &str,
    version: &str,
    minecraft_version: &str,
) -> Result<Option<FabricPlan>, InstallError> {
    let place = place(shared, version, minecraft_version)?;
    let url = format!("{meta_url}/versions/loader/{minecraft_version}/{version}/profile/json");
    let bytes = match fetch_bytes(downloader, &url, None).await {
        Ok(bytes) => bytes,
        Err(InstallError::Service { status: 400 | 404 }) => {
            return match has_mappings(downloader, meta_url, minecraft_version).await? {
                true => Err(InstallError::UnknownLoader(format!("Fabric {version}"))),
                false => Ok(None),
            };
        }
        Err(error) => return Err(error),
    };
    let mut json: Value = serde_json::from_slice(&bytes).map_err(InstallError::Response)?;
    let profile: Profile = serde_json::from_value(json.clone()).map_err(InstallError::Response)?;
    if profile.inherits_from != minecraft_version {
        return Ok(None);
    }

    let mut files = Files::new(shared);
    let mut libraries = Vec::with_capacity(profile.libraries.len());
    for library in profile.libraries {
        let below = maven::artifact_path(&library.name).ok_or(InstallError::UnsafePath)?;
        let base = library.url.as_deref().unwrap_or(MOJANG_LIBRARIES_URL);
        let url = format!("{}/{below}", base.trim_end_matches('/'));
        let path = format!("{LIBRARIES_DIR}/{below}");
        if files.lists(&path) {
            log::warn!(
                "{} is listed more than once, the first one is used",
                library.name
            );
            continue;
        }
        let (size, sha1) = match (library.size, library.sha1) {
            (Some(size), Some(sha1)) => (size, sha1),
            (_, published) => {
                let target = shared.join(&path);
                fetch_library(downloader, &url, &target, &library.name, published).await?
            }
        };
        libraries.push(json!({
            "name": library.name,
            "downloads": {"artifact": {"path": below, "url": url, "size": size, "sha1": sha1}},
        }));
        files.add(path, url, size, sha1)?;
    }
    json["libraries"] = Value::Array(libraries);
    let stored = serde_json::to_vec(&json).map_err(InstallError::Response)?;
    serde_json::from_slice::<LoaderMetadata>(&stored).map_err(InstallError::Response)?;

    files.installed.push(InstalledFile {
        path: format!("{}/{METADATA_FILE}", place.name),
        size: stored.len() as u64,
        sha1: Sha1::of(&stored),
    });
    Ok(Some(FabricPlan {
        name: name(version, minecraft_version),
        batch: Batch::new(files.downloads),
        metadata_path: place.metadata,
        metadata: stored,
        marker: place.marker,
        record: FabricRecord {
            files: files.installed,
        },
    }))
}

/// The size and hash of a library whose profile entry publishes no size: the hash is `published` when the entry has one, else the one that lies next to the file on its maven, and the file is brought into place right away, which tells its size.
async fn fetch_library(
    downloader: &Downloader,
    url: &str,
    target: &Path,
    name: &str,
    published: Option<Sha1>,
) -> Result<(u64, Sha1), InstallError> {
    let sha1 = match published {
        Some(sha1) => sha1,
        None => hash_next_to(downloader, url, name).await?,
    };
    if matches!(Sha1::of_file(target).await, Ok(found) if found == sha1) {
        let found = fs::metadata(target).await.map_err(InstallError::Disk)?;
        return Ok((found.len(), sha1));
    }
    let bytes = fetch_bytes_within(downloader, url, Some(sha1), LIBRARY_MAX_BYTES).await?;
    write_in_place(target, &bytes)
        .await
        .map_err(InstallError::Disk)?;
    Ok((bytes.len() as u64, sha1))
}

/// The hash a maven publishes next to a file. A maven that answers with something else leaves the file without a hash to match.
async fn hash_next_to(
    downloader: &Downloader,
    url: &str,
    name: &str,
) -> Result<Sha1, InstallError> {
    let published = fetch_bytes(downloader, &format!("{url}.sha1"), None).await?;
    String::from_utf8_lossy(&published)
        .trim()
        .parse()
        .map_err(|_| {
            log::error!("the published hash of {name} is not a hash");
            InstallError::Mismatch
        })
}

impl FabricPlan {
    pub(crate) fn size(&self) -> u64 {
        self.batch.size()
    }

    pub(crate) async fn install(
        self,
        downloader: &Downloader,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        downloader.run(self.batch, progress).await?;
        write_in_place(&self.metadata_path, &self.metadata)
            .await
            .map_err(InstallError::Disk)?;
        marker::write(&self.marker, &self.record)
            .await
            .map_err(InstallError::Disk)?;
        log::info!("installed {}", self.name);
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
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

    fn publish_profile(site: &Site, version: &str, minecraft_version: &str, profile: &Value) {
        site.page(
            &format!("/meta/versions/loader/{minecraft_version}/{version}/profile/json"),
            &serde_json::to_vec(profile).unwrap(),
        );
    }

    fn publish_mappings(site: &Site, minecraft_version: &str) {
        site.page(
            &format!("/meta/versions/intermediary/{minecraft_version}"),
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
        publish_mappings(site, minecraft_version);
        site.page(
            "/meta/versions/intermediary/1.99",
            &serde_json::to_vec(&json!([])).unwrap(),
        );
        Meta {
            url: site.url("/meta"),
            size: (b"asm".len() + b"mappings".len() + b"loader".len()) as u64,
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
    const LOADER_PATH: &str =
        "libraries/net/fabricmc/fabric-loader/0.16.5/fabric-loader-0.16.5.jar";

    #[tokio::test]
    async fn fabric_is_installed_with_its_libraries_and_a_record_in_minecrafts_form() {
        let setup = Setup::new("fabric-install").await;
        let progress = Progress::new();

        assert!(installed(&setup.shared, VERSION, MINECRAFT)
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

        let record: FabricRecord =
            serde_json::from_slice(&read("fabric/0.16.5-1.21.1.json")).unwrap();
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

        let loader = installed(&setup.shared, VERSION, MINECRAFT)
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
        let metadata = installed(&setup.shared, old, MINECRAFT)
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
        assert!(installed(&setup.shared, VERSION, MINECRAFT)
            .await
            .unwrap()
            .is_none());
        assert!(!setup.marker().exists());

        setup.install(&Progress::new()).await.unwrap();
        assert!(setup.shared.join(LOADER_PATH).is_file());
        assert!(installed(&setup.shared, VERSION, MINECRAFT)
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
        assert!(
            matches!(result, Err(InstallError::UnknownLoader(name)) if name == "Fabric 0.99.0")
        );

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
        publish_mappings(&setup.site, "1.21.4");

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
                installed(&setup.shared, version, minecraft).await,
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

        let listed = versions(&Downloader::for_tests(), &site.url("/meta"))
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
    }
}
