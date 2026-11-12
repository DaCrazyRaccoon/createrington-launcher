use std::{
    collections::BTreeMap,
    io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use tokio::fs;

use crate::{
    download::{write_in_place, Batch, Downloader},
    error::InstallError,
    files::Files,
    hash::Sha1,
    layout::safe_relative,
    marker::{self, InstalledFile, Newer, Recorded, Shared, Versioned},
    mojang::{AssetIndex, Mojang, VersionMetadata},
    progress::Progress,
    rules,
};

pub(crate) const MINECRAFT_DIR: &str = "minecraft";
pub(crate) const LIBRARIES_DIR: &str = "libraries";
pub(crate) const ASSETS_DIR: &str = "assets";
pub(crate) const CLIENT_FILE: &str = "client.jar";
const METADATA_FILE: &str = "version.json";

#[derive(Serialize, Deserialize)]
struct ClientRecord {
    files: Vec<InstalledFile>,
}

impl Versioned for ClientRecord {
    const FORMAT: u32 = 1;
}

struct Place {
    name: String,
    metadata: PathBuf,
    marker: PathBuf,
}

fn place(shared: &Path, id: &str) -> Result<Place, InstallError> {
    safe_relative(id)
        .filter(|name| name.components().count() == 1)
        .ok_or(InstallError::UnsafePath)?;
    let minecraft = shared.join(MINECRAFT_DIR);
    Ok(Place {
        name: format!("{MINECRAFT_DIR}/{id}"),
        metadata: minecraft.join(id).join(METADATA_FILE),
        marker: minecraft.join(format!("{id}.json")),
    })
}

pub(crate) fn client_jar(shared: &Path, id: &str) -> PathBuf {
    shared.join(MINECRAFT_DIR).join(id).join(CLIENT_FILE)
}

/// Where the client jar of a Minecraft version lies under `shared`, installed or not. `None` for an ID that is not one plain name.
pub fn client_jar_path(shared: &Path, id: &str) -> Option<PathBuf> {
    safe_relative(id).filter(|name| name.components().count() == 1)?;
    Some(client_jar(shared, id))
}

/// The metadata of a version whose client is completely installed and still has all its files, read from disk.
pub(crate) async fn installed(
    shared: &Path,
    id: &str,
) -> Result<Option<VersionMetadata>, InstallError> {
    let place = place(shared, id)?;
    let Some(found) = marker::read_shared::<ClientRecord>(&place.marker).await? else {
        return Ok(None);
    };
    if !marker::are_files_in_place(shared, found.record.files).await {
        log::warn!("the client of Minecraft {id} has lost files");
        marker::discard(&place.marker, found.newer).await?;
        return Ok(None);
    }
    let Ok(metadata) = fs::read(&place.metadata).await else {
        return marker::unusable(found.newer);
    };
    match serde_json::from_slice(&metadata) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) => {
            log::warn!("the stored metadata of Minecraft {id} is unreadable: {error}");
            marker::unusable(found.newer)
        }
    }
}

pub(crate) async fn recorded(shared: &Path, id: &str) -> Result<Option<Recorded>, InstallError> {
    let place = place(shared, id)?;
    let found = marker::read_shared::<ClientRecord>(&place.marker).await?;
    Ok(found.map(|found| Recorded {
        name: format!("the client of Minecraft {id}"),
        base: shared.to_owned(),
        marker: place.marker,
        files: found.record.files,
        newer: found.newer,
    }))
}

/// Where the marker of the client of version `id` is.
pub(crate) fn marker_of(shared: &Path, id: &str) -> Result<PathBuf, InstallError> {
    Ok(place(shared, id)?.marker)
}

/// The files the marker at `marker` lists, relative to the shared folder.
pub(crate) async fn listed(marker: &Path) -> Result<Option<Shared<Vec<InstalledFile>>>, Newer> {
    let found = marker::read_shared::<ClientRecord>(marker).await?;
    Ok(found.map(|found| found.map(|record| record.files)))
}

/// The Java runtime the stored metadata of version `id` asks for. `None` when no metadata of it is stored; an error when it is and cannot be read.
pub(crate) async fn java_of(shared: &Path, id: &str) -> Result<Option<String>, InstallError> {
    let place = place(shared, id)?;
    let stored = match fs::read(&place.metadata).await {
        Ok(stored) => stored,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(None),
        Err(error) => return Err(InstallError::Disk(error)),
    };
    let metadata: VersionMetadata =
        serde_json::from_slice(&stored).map_err(InstallError::Response)?;
    Ok(Some(metadata.java_version.component))
}

/// Everything a Minecraft client still needs, worked out before the first file is downloaded.
pub(crate) struct ClientPlan {
    id: String,
    batch: Batch,
    metadata_path: PathBuf,
    metadata: Vec<u8>,
    marker: PathBuf,
    record: ClientRecord,
}

pub(crate) async fn plan(
    shared: &Path,
    downloader: &Downloader,
    mojang: &Mojang,
    id: &str,
    version: &VersionMetadata,
    metadata: Vec<u8>,
) -> Result<ClientPlan, InstallError> {
    let place = place(shared, id)?;
    let mut files = Files::new(shared);

    let client = &version.downloads.client;
    files.add(
        format!("{}/{CLIENT_FILE}", place.name),
        client.url.clone(),
        client.size,
        client.sha1,
    )?;
    for library in &version.libraries {
        if !rules::is_allowed(library.rules.as_deref()) {
            continue;
        }
        let downloads = library.downloads.as_ref();
        if library.natives.is_some() || downloads.is_some_and(|found| found.classifiers.is_some()) {
            log::error!(
                "library {} of Minecraft {id} ships its native code the way versions before 1.19 do",
                library.name
            );
            return Err(InstallError::UnsupportedVersion(id.to_owned()));
        }
        let Some(artifact) = downloads.and_then(|found| found.artifact.as_ref()) else {
            log::warn!("skipping library {}: it names no file", library.name);
            continue;
        };
        files.add(
            format!("{LIBRARIES_DIR}/{}", artifact.path),
            artifact.url.clone(),
            artifact.size,
            artifact.sha1,
        )?;
    }
    if let Some(log) = version
        .logging
        .as_ref()
        .and_then(|logging| logging.client.as_ref())
    {
        files.add(
            format!("{ASSETS_DIR}/log_configs/{}", log.file.id),
            log.file.url.clone(),
            log.file.size,
            log.file.sha1,
        )?;
    }

    let index = &version.asset_index;
    let index = files
        .file(
            format!("{ASSETS_DIR}/indexes/{}.json", index.id),
            index.url.clone(),
            index.size,
            index.sha1,
        )?
        .ok_or(InstallError::UnsafePath)?;
    let index_path = index.path.clone();
    downloader.fetch(vec![index], &Progress::new()).await?;
    let index = fs::read(&index_path).await.map_err(InstallError::Disk)?;
    let index: AssetIndex = serde_json::from_slice(&index).map_err(InstallError::Response)?;

    let mut objects = BTreeMap::new();
    for object in index.objects.into_values() {
        objects.entry(object.hash).or_insert(object.size);
    }
    for (sha1, size) in objects {
        let hash = sha1.to_string();
        let name = format!("{}/{hash}", &hash[..2]);
        files.add(
            format!("{ASSETS_DIR}/objects/{name}"),
            format!("{}/{name}", mojang.resources_url),
            size,
            sha1,
        )?;
    }

    files.installed.push(InstalledFile {
        path: format!("{}/{METADATA_FILE}", place.name),
        size: metadata.len() as u64,
        sha1: Sha1::of(&metadata),
    });
    Ok(ClientPlan {
        id: id.to_owned(),
        batch: Batch::new(files.downloads),
        metadata_path: place.metadata,
        metadata,
        marker: place.marker,
        record: ClientRecord {
            files: files.installed,
        },
    })
}

impl ClientPlan {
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
        log::info!("installed the client of Minecraft {}", self.id);
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::json;

    use super::*;
    use crate::{
        java::tests::{publish_runtime, COMPONENT},
        rules::{os_name, tests::other_os},
        testing::{scratch_dir, Site},
    };

    const LWJGL: &str = "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3.jar";
    const NATIVES: &str = "org/lwjgl/lwjgl/3.3.3/lwjgl-3.3.3-natives.jar";
    const FOREIGN: &str = "ca/weblite/java-objc-bridge/1.1/java-objc-bridge-1.1.jar";

    pub(crate) type Assets<'a> = &'a [(&'a str, &'a [u8])];

    pub(crate) const ASSETS: Assets<'static> = &[
        ("icons/icon.png", b"icon"),
        ("minecraft/sounds/cave.ogg", b"cave sound"),
        ("minecraft/sounds/cave_again.ogg", b"cave sound"),
    ];

    fn published(site: &Site, page: &str, body: &[u8]) -> serde_json::Value {
        site.page(page, body);
        json!({"url": site.url(page), "size": body.len(), "sha1": Sha1::of(body).to_string()})
    }

    fn object_page(body: &[u8]) -> String {
        let hash = Sha1::of(body).to_string();
        format!("/resources/{}/{hash}", &hash[..2])
    }

    pub(crate) fn version(site: &Site, id: &str, assets: Assets) -> serde_json::Value {
        let library = |path: &str, body: &[u8], os: Option<&str>| {
            let mut artifact = published(site, &format!("/libraries/{path}"), body);
            artifact["path"] = json!(path);
            let mut library = json!({"name": path, "downloads": {"artifact": artifact}});
            if let Some(os) = os {
                library["rules"] = json!([{"action": "allow", "os": {"name": os}}]);
            }
            library
        };
        let objects: serde_json::Map<_, _> = assets
            .iter()
            .map(|(name, body)| {
                site.page(&object_page(body), body);
                let object = json!({"hash": Sha1::of(body).to_string(), "size": body.len()});
                ((*name).to_owned(), object)
            })
            .collect();
        let index = serde_json::to_vec(&json!({"objects": objects})).unwrap();
        let mut asset_index = published(site, &format!("/indexes/{id}.json"), &index);
        asset_index["id"] = json!(format!("index-{id}"));
        let mut log = published(site, "/objects/client-1.12.xml", b"<Configuration/>");
        log["id"] = json!("client-1.12.xml");

        json!({
            "id": id,
            "javaVersion": {"component": COMPONENT, "majorVersion": 21},
            "mainClass": "net.minecraft.client.main.Main",
            "type": "release",
            "arguments": {"jvm": ["-cp", "${classpath}"], "game": ["--version", "${version_name}"]},
            "downloads": {"client": published(
                site,
                &format!("/objects/{id}/client.jar"),
                format!("client of {id}").as_bytes(),
            )},
            "libraries": [
                library(LWJGL, b"lwjgl", None),
                library(NATIVES, b"natives", Some(os_name())),
                library(FOREIGN, b"foreign", Some(other_os())),
                {"name": "no:file:1.0"},
            ],
            "assetIndex": asset_index,
            "logging": {"client": {"argument": "-Dlog4j.configurationFile=${path}", "file": log}},
        })
    }

    pub(crate) fn publish_versions(site: &Site, versions: &[serde_json::Value]) {
        let entries: Vec<_> = versions
            .iter()
            .map(|version| {
                let id = version["id"].as_str().unwrap();
                let mut entry = published(
                    site,
                    &format!("/versions/{id}.json"),
                    &serde_json::to_vec(version).unwrap(),
                );
                entry["id"] = json!(id);
                entry["type"] = version["type"].clone();
                entry
            })
            .collect();
        site.page(
            "/version_manifest_v2.json",
            &serde_json::to_vec(&json!({"versions": entries})).unwrap(),
        );
    }

    async fn install(
        shared: &Path,
        downloader: &Downloader,
        mojang: &Mojang,
        id: &str,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        let (version, metadata) = mojang.version(downloader, id).await?;
        let plan = plan(shared, downloader, mojang, id, &version, metadata).await?;
        progress.expect(plan.size());
        plan.install(downloader, progress).await
    }

    fn asked_for(site: &Site, page: &str) -> usize {
        site.requests()
            .iter()
            .filter(|request| request.as_str() == page)
            .count()
    }

    #[tokio::test]
    async fn record_written_before_formats_were_numbered_is_still_read() {
        let dir = scratch_dir("client-format-1");
        let path = dir.join("1.21.1.json");
        std::fs::write(&path, include_str!("fixtures/format-1/client.json")).unwrap();

        let record = marker::read::<ClientRecord>(&path).await.unwrap().unwrap();

        assert_eq!(record.files.len(), 2);
        assert_eq!(record.files[0].path, "minecraft/1.21.1/client.jar");
        assert_eq!(record.files[0].size, 26836906);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn client_is_installed_with_libraries_assets_and_a_record() {
        let shared = scratch_dir("minecraft-install");
        let site = Site::open().await;
        let mojang = publish_runtime(&site, &[]);
        publish_versions(&site, &[version(&site, "1.21.1", ASSETS)]);
        let progress = Progress::new();

        assert!(installed(&shared, "1.21.1").await.unwrap().is_none());
        install(
            &shared,
            &Downloader::for_tests(),
            &mojang,
            "1.21.1",
            &progress,
        )
        .await
        .unwrap();

        let read = |path: &str| std::fs::read(shared.join(path)).unwrap();
        assert_eq!(read("minecraft/1.21.1/client.jar"), b"client of 1.21.1");
        assert_eq!(read(&format!("libraries/{LWJGL}")), b"lwjgl");
        assert_eq!(read(&format!("libraries/{NATIVES}")), b"natives");
        assert!(!shared.join("libraries").join(FOREIGN).exists());
        assert_eq!(asked_for(&site, &format!("/libraries/{FOREIGN}")), 0);
        assert_eq!(
            read("assets/log_configs/client-1.12.xml"),
            b"<Configuration/>"
        );
        let icon = Sha1::of(b"icon").to_string();
        assert_eq!(
            read(&format!("assets/objects/{}/{icon}", &icon[..2])),
            b"icon"
        );
        assert_eq!(asked_for(&site, &object_page(b"cave sound")), 1);
        assert!(shared.join("assets/indexes/index-1.21.1.json").is_file());

        let snapshot = progress.snapshot();
        assert_eq!(snapshot.done, snapshot.total);
        assert_eq!(
            snapshot.total,
            (b"client of 1.21.1".len()
                + b"lwjgl".len()
                + b"natives".len()
                + b"<Configuration/>".len()
                + b"icon".len()
                + b"cave sound".len()) as u64
        );

        let stored = installed(&shared, "1.21.1").await.unwrap().unwrap();
        assert_eq!(stored.java_version.component, COMPONENT);
        let record: ClientRecord = serde_json::from_slice(&read("minecraft/1.21.1.json")).unwrap();
        let recorded: Vec<_> = record.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(recorded.len(), 8);
        assert!(recorded.contains(&"minecraft/1.21.1/client.jar"));
        assert!(recorded.contains(&"minecraft/1.21.1/version.json"));
        assert!(recorded.contains(&"assets/indexes/index-1.21.1.json"));
        for file in &record.files {
            let on_disk = read(&file.path);
            assert_eq!(on_disk.len() as u64, file.size, "{}", file.path);
            assert_eq!(Sha1::of(&on_disk), file.sha1, "{}", file.path);
        }
        let _ = std::fs::remove_dir_all(&shared);
    }

    #[tokio::test]
    async fn second_version_only_downloads_what_the_first_did_not_bring() {
        let shared = scratch_dir("minecraft-shared");
        let site = Site::open().await;
        let mojang = publish_runtime(&site, &[]);
        let newer: Assets = &[("icons/icon.png", b"icon"), ("lang/en.json", b"language")];
        publish_versions(
            &site,
            &[
                version(&site, "1.21.1", ASSETS),
                version(&site, "1.21.4", newer),
            ],
        );
        let downloader = Downloader::for_tests();

        install(&shared, &downloader, &mojang, "1.21.1", &Progress::new())
            .await
            .unwrap();
        install(&shared, &downloader, &mojang, "1.21.4", &Progress::new())
            .await
            .unwrap();

        assert_eq!(asked_for(&site, &object_page(b"icon")), 1);
        assert_eq!(asked_for(&site, &object_page(b"language")), 1);
        assert_eq!(asked_for(&site, &format!("/libraries/{LWJGL}")), 1);
        assert_eq!(asked_for(&site, "/objects/1.21.4/client.jar"), 1);
        assert!(installed(&shared, "1.21.1").await.unwrap().is_some());
        assert!(installed(&shared, "1.21.4").await.unwrap().is_some());
        let _ = std::fs::remove_dir_all(&shared);
    }

    #[tokio::test]
    async fn interrupted_install_continues_where_it_stopped() {
        let shared = scratch_dir("minecraft-resume");
        let site = Site::open().await;
        let mojang = publish_runtime(&site, &[]);
        publish_versions(&site, &[version(&site, "1.21.1", ASSETS)]);
        site.remove(&object_page(b"icon"));
        let downloader = Downloader::for_tests();

        let failed = install(&shared, &downloader, &mojang, "1.21.1", &Progress::new()).await;
        assert!(matches!(failed, Err(InstallError::Downloads(names)) if names.len() == 1));
        assert!(installed(&shared, "1.21.1").await.unwrap().is_none());

        site.page(&object_page(b"icon"), b"icon");
        install(&shared, &downloader, &mojang, "1.21.1", &Progress::new())
            .await
            .unwrap();

        assert_eq!(asked_for(&site, "/objects/1.21.1/client.jar"), 1);
        assert_eq!(asked_for(&site, &object_page(b"cave sound")), 1);
        assert_eq!(asked_for(&site, "/indexes/1.21.1.json"), 1);
        assert!(installed(&shared, "1.21.1").await.unwrap().is_some());
        let _ = std::fs::remove_dir_all(&shared);
    }

    #[tokio::test]
    async fn file_outside_the_shared_folder_is_refused_before_anything_is_written() {
        let shared = scratch_dir("minecraft-escape");
        let site = Site::open().await;
        let mojang = publish_runtime(&site, &[]);
        let downloader = Downloader::for_tests();

        let mut library = version(&site, "1.21.1", ASSETS);
        library["libraries"][0]["downloads"]["artifact"]["path"] = json!("../../evil.jar");
        let mut index = version(&site, "1.21.2", ASSETS);
        index["assetIndex"]["id"] = json!("../../../evil");
        let mut log = version(&site, "1.21.3", ASSETS);
        log["logging"]["client"]["file"]["id"] = json!("../../../evil.xml");
        publish_versions(&site, &[library, index, log]);

        for id in ["1.21.1", "1.21.2", "1.21.3"] {
            let result = install(&shared, &downloader, &mojang, id, &Progress::new()).await;
            assert!(matches!(result, Err(InstallError::UnsafePath)), "{id}");
        }
        assert!(std::fs::read_dir(&shared).unwrap().next().is_none());

        for id in ["../1.21.1", "a/b", ""] {
            assert!(matches!(
                installed(&shared, id).await,
                Err(InstallError::UnsafePath)
            ));
        }
        let _ = std::fs::remove_dir_all(&shared);
    }

    #[tokio::test]
    async fn file_listed_twice_is_recorded_once_as_it_is_on_disk() {
        let shared = scratch_dir("minecraft-twice");
        let site = Site::open().await;
        let mojang = publish_runtime(&site, &[]);
        let mut listed_twice = version(&site, "1.21.1", ASSETS);
        let mut copy = listed_twice["libraries"][0].clone();
        copy["downloads"]["artifact"]["sha1"] = json!(Sha1::of(b"another file").to_string());
        copy["downloads"]["artifact"]["size"] = json!(12);
        listed_twice["libraries"].as_array_mut().unwrap().push(copy);
        publish_versions(&site, &[listed_twice]);

        install(
            &shared,
            &Downloader::for_tests(),
            &mojang,
            "1.21.1",
            &Progress::new(),
        )
        .await
        .unwrap();

        let record = std::fs::read(shared.join("minecraft/1.21.1.json")).unwrap();
        let record: ClientRecord = serde_json::from_slice(&record).unwrap();
        let entries: Vec<_> = record
            .files
            .iter()
            .filter(|file| file.path == format!("libraries/{LWJGL}"))
            .collect();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].sha1, Sha1::of(b"lwjgl"));
        assert_eq!(
            std::fs::read(shared.join("libraries").join(LWJGL)).unwrap(),
            b"lwjgl"
        );
        let _ = std::fs::remove_dir_all(&shared);
    }

    #[tokio::test]
    async fn version_that_ships_native_code_the_old_way_is_refused() {
        let shared = scratch_dir("minecraft-old");
        let site = Site::open().await;
        let mojang = publish_runtime(&site, &[]);
        let downloader = Downloader::for_tests();

        let mut natives = version(&site, "1.16.5", ASSETS);
        natives["libraries"][0]["natives"] = json!({"windows": "natives-windows"});
        let mut classifiers = version(&site, "1.12.2", ASSETS);
        classifiers["libraries"][1]["downloads"]["classifiers"] = json!({"natives-windows": {}});
        let mut elsewhere = version(&site, "1.21.1", ASSETS);
        elsewhere["libraries"][2]["natives"] = json!({"osx": "natives-osx"});
        publish_versions(&site, &[natives, classifiers, elsewhere]);

        for id in ["1.16.5", "1.12.2"] {
            let result = install(&shared, &downloader, &mojang, id, &Progress::new()).await;
            assert!(
                matches!(result, Err(InstallError::UnsupportedVersion(version)) if version == id)
            );
        }
        assert!(std::fs::read_dir(&shared).unwrap().next().is_none());

        install(&shared, &downloader, &mojang, "1.21.1", &Progress::new())
            .await
            .unwrap();
        let _ = std::fs::remove_dir_all(&shared);
    }

    #[tokio::test]
    async fn client_that_lost_a_file_is_installed_again() {
        let shared = scratch_dir("minecraft-damaged");
        let site = Site::open().await;
        let mojang = publish_runtime(&site, &[]);
        publish_versions(&site, &[version(&site, "1.21.1", ASSETS)]);
        let downloader = Downloader::for_tests();
        install(&shared, &downloader, &mojang, "1.21.1", &Progress::new())
            .await
            .unwrap();

        std::fs::remove_file(shared.join("libraries").join(LWJGL)).unwrap();
        assert!(installed(&shared, "1.21.1").await.unwrap().is_none());
        assert!(!shared.join("minecraft/1.21.1.json").exists());

        install(&shared, &downloader, &mojang, "1.21.1", &Progress::new())
            .await
            .unwrap();
        assert!(shared.join("libraries").join(LWJGL).is_file());
        assert_eq!(asked_for(&site, &format!("/libraries/{LWJGL}")), 2);
        assert_eq!(asked_for(&site, "/objects/1.21.1/client.jar"), 1);
        assert!(installed(&shared, "1.21.1").await.unwrap().is_some());
        let _ = std::fs::remove_dir_all(&shared);
    }

    #[tokio::test]
    async fn record_without_its_metadata_does_not_count_as_installed() {
        let shared = scratch_dir("minecraft-half");
        let site = Site::open().await;
        let mojang = publish_runtime(&site, &[]);
        publish_versions(&site, &[version(&site, "1.21.1", ASSETS)]);
        install(
            &shared,
            &Downloader::for_tests(),
            &mojang,
            "1.21.1",
            &Progress::new(),
        )
        .await
        .unwrap();

        std::fs::remove_file(shared.join("minecraft/1.21.1/version.json")).unwrap();

        assert!(installed(&shared, "1.21.1").await.unwrap().is_none());
        let _ = std::fs::remove_dir_all(&shared);
    }
}
