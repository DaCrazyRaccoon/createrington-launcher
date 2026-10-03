use std::{
    collections::{HashMap, HashSet},
    io,
    path::{Path, PathBuf},
};

use launcher_api::{Pack, PackFile, PackSource};
use serde::{Deserialize, Serialize};
use tokio::fs;

use crate::{
    archive,
    download::{is_in_place, write_in_place, Batch, Download, Downloader},
    error::InstallError,
    files::Files,
    hash::Sha1,
    layout::safe_relative,
    marker::{self, InstalledFile},
    progress::Progress,
};

const RECORD_FILE: &str = "pack.json";
const ZIP_FILE: &str = "pack.zip";
const MANIFEST_ENTRY: &str = "manifest.json";
const DEFAULT_OVERRIDES: &str = "overrides";
const DISABLED_SUFFIX: &str = ".disabled";
const PLAYER_FILES: [&str; 2] = ["options.txt", "servers.dat"];
const STARTED_FILE: &str = "pack.installing.json";
const LAUNCHER_FILES: [&str; 4] = [RECORD_FILE, STARTED_FILE, ZIP_FILE, "launcher.json"];
const PACK_FOLDERS: [&str; 3] = ["mods", "resourcepacks", "shaderpacks"];

#[derive(Deserialize)]
struct Manifest {
    minecraft: ManifestMinecraft,
    #[serde(default)]
    files: Vec<ManifestFile>,
    #[serde(default)]
    overrides: Option<String>,
}

#[derive(Deserialize)]
struct ManifestMinecraft {
    version: String,
    #[serde(rename = "modLoaders", default)]
    mod_loaders: Vec<ManifestLoader>,
}

#[derive(Deserialize)]
struct ManifestLoader {
    id: String,
    #[serde(default)]
    primary: bool,
}

#[derive(Deserialize)]
struct ManifestFile {
    #[serde(rename = "fileID")]
    file_id: u64,
    #[serde(default = "required_by_default")]
    required: bool,
}

fn required_by_default() -> bool {
    true
}

/// The pack release an instance holds, with every file the launcher put there for it. Written last, so an instance with this record is completely installed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct PackRecord {
    pub version: String,
    pub zip_file_id: u64,
    pub minecraft_version: String,
    /// The loader as the pack's manifest names it, like `neoforge-21.1.249`.
    pub loader: String,
    /// Mods, resource packs and shaders, with paths relative to the instance.
    files: Vec<PackFileRecord>,
    /// The pack's overrides as it shipped them, whatever the player made of them since.
    overrides: Vec<InstalledFile>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
struct PackFileRecord {
    file_id: u64,
    #[serde(flatten)]
    file: InstalledFile,
}

impl PackRecord {
    pub(crate) fn is_release(&self, pack: &Pack) -> bool {
        self.version == pack.version && self.zip_file_id == pack.zip.file_id
    }

    /// Whether every mod, resource pack and shader of the release is still there with its size. Overrides are not checked: the game and the player rewrite them.
    pub(crate) async fn intact(&self, instance: &Path) -> bool {
        let files = self.files.iter().map(|file| file.file.clone()).collect();
        marker::files_in_place(instance, files).await
    }
}

pub(crate) async fn record(instance: &Path) -> Option<PackRecord> {
    marker::read(&instance.join(RECORD_FILE)).await
}

struct Override {
    entry: String,
    path: String,
    size: u64,
}

/// Everything a pack release still needs in an instance, worked out before the first mod is downloaded.
pub(crate) struct PackPlan {
    instance: PathBuf,
    zip: PathBuf,
    batch: Batch,
    overrides: Vec<Override>,
    restoring: bool,
    manual: Vec<String>,
    record: PackRecord,
    planned: Vec<PackFileRecord>,
    leftovers: Vec<String>,
}

fn is_pack_file(path: &str) -> bool {
    safe_relative(path).is_some()
        && PACK_FOLDERS
            .iter()
            .any(|folder| path.split('/').next() == Some(folder))
}

async fn leftovers_of_another_release(
    instance: &Path,
    pack: &Pack,
    planned: &[PackFileRecord],
) -> Vec<String> {
    let Some(started) = marker::read::<PackRecord>(&instance.join(STARTED_FILE)).await else {
        return Vec::new();
    };
    if started.is_release(pack) {
        return Vec::new();
    }
    log::warn!(
        "release {} was never completely installed, its files make way for release {}",
        started.version,
        pack.version
    );
    started
        .files
        .into_iter()
        .map(|file| file.file.path)
        .filter(|path| is_pack_file(path) && planned.iter().all(|file| file.file.path != *path))
        .collect()
}

fn sha1(text: &str) -> Result<Sha1, InstallError> {
    text.parse().map_err(|_| {
        log::error!("the app answered with a hash that is not a SHA-1");
        InstallError::Pack
    })
}

fn target_path(file: &PackFile, required: bool) -> Result<String, InstallError> {
    safe_relative(&file.file_name)
        .filter(|name| name.components().count() == 1)
        .ok_or(InstallError::UnsafePath)?;
    let suffix = if required { "" } else { DISABLED_SUFFIX };
    Ok(format!("{}/{}{suffix}", file.folder.name(), file.file_name))
}

/// `restoring` is set when the instance already holds this release and only lost files are brought back: overrides that are still there are then left as the player has them.
pub(crate) async fn plan(
    instance: &Path,
    downloader: &Downloader,
    source: &impl PackSource,
    pack: &Pack,
    restoring: bool,
) -> Result<PackPlan, InstallError> {
    let zip = instance.join(ZIP_FILE);
    let published = Download {
        url: pack.zip.url.clone(),
        path: zip.clone(),
        size: pack.zip.size,
        sha1: sha1(&pack.zip.sha1)?,
    };
    downloader.fetch(vec![published], &Progress::new()).await?;

    let manifest = archive::read(&zip, &[MANIFEST_ENTRY]).await?.remove(0);
    let mut manifest: Manifest =
        serde_json::from_slice(&manifest).map_err(InstallError::Response)?;
    let loaders = &manifest.minecraft.mod_loaders;
    let loader = loaders
        .iter()
        .find(|loader| loader.primary)
        .or(loaders.first());
    if manifest.minecraft.version != pack.minecraft_version
        || loader.map(|loader| loader.id.as_str()) != Some(&pack.mod_loader.id)
    {
        log::error!(
            "pack {} is announced for Minecraft {} with {}, its manifest says otherwise",
            pack.version,
            pack.minecraft_version,
            pack.mod_loader.id
        );
        return Err(InstallError::Pack);
    }

    let mut listed = HashSet::new();
    manifest.files.retain(|file| listed.insert(file.file_id));
    let ids: Vec<u64> = manifest.files.iter().map(|file| file.file_id).collect();
    let resolved = if ids.is_empty() {
        Vec::new()
    } else {
        source.resolve_pack_files(&ids).await?.files
    };
    let resolved: HashMap<u64, PackFile> = resolved
        .into_iter()
        .map(|file| (file.file_id, file))
        .collect();

    let mut files = Files::new(instance);
    let mut downloads = Vec::new();
    let mut recorded = Vec::new();
    let mut planned = Vec::new();
    let mut manual = Vec::new();
    for listed in &manifest.files {
        let Some(file) = resolved.get(&listed.file_id) else {
            if listed.required {
                log::error!(
                    "the app could not place file {} of pack {}",
                    listed.file_id,
                    pack.version
                );
                return Err(InstallError::Pack);
            }
            log::warn!(
                "skipping file {}, which ships disabled and which the app could not place",
                listed.file_id
            );
            continue;
        };
        let path = target_path(file, listed.required)?;
        let sha1 = sha1(&file.sha1)?;
        let by_hand = file.url.is_none();
        if listed.required || !by_hand {
            planned.push(PackFileRecord {
                file_id: file.file_id,
                file: InstalledFile {
                    path: path.clone(),
                    size: file.size,
                    sha1,
                },
            });
        }
        if by_hand {
            let placed = Download {
                url: String::new(),
                path: instance.join(&path),
                size: file.size,
                sha1,
            };
            if !is_in_place(&placed).await {
                if listed.required {
                    manual.push(file.file_name.clone());
                }
                continue;
            }
        }
        let url = file.url.clone().unwrap_or_default();
        let Some(download) = files.file(path.clone(), url, file.size, sha1)? else {
            continue;
        };
        if !by_hand {
            downloads.push(download);
        }
        recorded.push(PackFileRecord {
            file_id: file.file_id,
            file: InstalledFile {
                path,
                size: file.size,
                sha1,
            },
        });
    }

    let folder = manifest.overrides.as_deref().unwrap_or(DEFAULT_OVERRIDES);
    let prefix = format!("{}/", folder.trim_end_matches('/'));
    let mut overrides = Vec::new();
    for entry in archive::entries(&zip).await? {
        let Some(path) = entry
            .name
            .strip_prefix(&prefix)
            .filter(|path| !path.is_empty())
        else {
            continue;
        };
        safe_relative(path).ok_or(InstallError::UnsafePath)?;
        if LAUNCHER_FILES
            .iter()
            .any(|name| name.eq_ignore_ascii_case(path))
        {
            log::warn!("skipping {path} of the pack: the launcher keeps its own file there");
            continue;
        }
        overrides.push(Override {
            path: path.to_owned(),
            size: entry.size,
            entry: entry.name,
        });
    }

    let leftovers = leftovers_of_another_release(instance, pack, &planned).await;
    Ok(PackPlan {
        instance: instance.to_owned(),
        zip,
        batch: Batch::new(downloads),
        overrides,
        restoring,
        manual,
        planned,
        leftovers,
        record: PackRecord {
            version: pack.version.clone(),
            zip_file_id: pack.zip.file_id,
            minecraft_version: pack.minecraft_version.clone(),
            loader: pack.mod_loader.id.clone(),
            files: recorded,
            overrides: Vec::new(),
        },
    })
}

impl PackPlan {
    pub(crate) fn size(&self) -> u64 {
        let overrides: u64 = self.overrides.iter().map(|file| file.size).sum();
        self.batch.size() + overrides
    }

    pub(crate) async fn install(
        self,
        downloader: &Downloader,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        for path in &self.leftovers {
            match fs::remove_file(self.instance.join(path)).await {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    return Err(InstallError::Disk(error));
                }
                _ => {}
            }
        }
        let started = PackRecord {
            files: self.planned,
            ..self.record.clone()
        };
        marker::write(&self.instance.join(STARTED_FILE), &started)
            .await
            .map_err(InstallError::Disk)?;

        downloader.run(self.batch, progress).await?;
        if !self.manual.is_empty() {
            return Err(InstallError::ManualFiles(self.manual));
        }

        let entries: Vec<&str> = self
            .overrides
            .iter()
            .map(|file| file.entry.as_str())
            .collect();
        let contents = archive::read(&self.zip, &entries).await?;
        let mut record = self.record;
        for (file, contents) in self.overrides.into_iter().zip(contents) {
            let target = self.instance.join(&file.path);
            let there = fs::try_exists(&target).await.unwrap_or(false);
            let kept = there && (self.restoring || PLAYER_FILES.contains(&file.path.as_str()));
            if !kept {
                write_in_place(&target, &contents)
                    .await
                    .map_err(InstallError::Disk)?;
            }
            progress.advance(file.size);
            record.overrides.push(InstalledFile {
                path: file.path,
                size: contents.len() as u64,
                sha1: Sha1::of(&contents),
            });
        }

        marker::write(&self.instance.join(RECORD_FILE), &record)
            .await
            .map_err(InstallError::Disk)?;
        marker::remove(&self.instance.join(STARTED_FILE))
            .await
            .map_err(InstallError::Disk)?;
        log::info!(
            "installed modpack release {} with {} files",
            record.version,
            record.files.len()
        );
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Mutex,
    };

    use launcher_api::{ApiError, ErrorCode, PackFiles, PackFolder, PackLoader, PackZip};
    use serde_json::json;

    use super::*;
    use crate::testing::{archive_of, scratch_dir, Site};

    /// Stands in for the main app: answers with the pack and the files it was given.
    pub(crate) struct FakeSource {
        pub pack: Mutex<Pack>,
        pub files: Vec<PackFile>,
        pub unreachable: AtomicBool,
        pub refusal: Mutex<Option<(u16, Option<ErrorCode>)>>,
        pub asked: AtomicUsize,
    }

    impl FakeSource {
        fn answer(&self) -> Result<(), ApiError> {
            self.asked.fetch_add(1, Ordering::SeqCst);
            if self.unreachable.load(Ordering::SeqCst) {
                return Err(ApiError::NoSession);
            }
            match *self.refusal.lock().unwrap() {
                Some((status, code)) => Err(ApiError::Refused {
                    status,
                    code,
                    message: String::new(),
                }),
                None => Ok(()),
            }
        }

        pub(crate) fn pack(&self) -> Pack {
            self.pack.lock().unwrap().clone()
        }
    }

    impl PackSource for FakeSource {
        async fn latest_pack(&self) -> Result<Pack, ApiError> {
            self.answer()?;
            Ok(self.pack())
        }

        async fn resolve_pack_files(&self, file_ids: &[u64]) -> Result<PackFiles, ApiError> {
            self.answer()?;
            let files: Vec<_> = self
                .files
                .iter()
                .filter(|file| file_ids.contains(&file.file_id))
                .cloned()
                .collect();
            let unresolved_file_ids = file_ids
                .iter()
                .copied()
                .filter(|id| files.iter().all(|file| file.file_id != *id))
                .collect();
            Ok(PackFiles {
                files,
                unresolved_file_ids,
            })
        }
    }

    pub(crate) struct Listed {
        pub id: u64,
        pub name: &'static str,
        pub contents: &'static [u8],
        pub folder: PackFolder,
        pub required: bool,
        /// Whether a source serves the file. Without one the player has to fetch it.
        pub served: bool,
    }

    impl Listed {
        pub(crate) const fn new(id: u64, name: &'static str, contents: &'static [u8]) -> Self {
            Self {
                id,
                name,
                contents,
                folder: PackFolder::Mods,
                required: true,
                served: true,
            }
        }
    }

    pub(crate) type Overrides = &'static [(&'static str, &'static [u8])];

    pub(crate) const MODS: [Listed; 4] = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed {
            required: false,
            ..Listed::new(12, "optional.jar", b"optional mod")
        },
        Listed {
            folder: PackFolder::Resourcepacks,
            ..Listed::new(13, "faithful.zip", b"textures")
        },
        Listed {
            folder: PackFolder::Shaderpacks,
            ..Listed::new(14, "shader.zip", b"shader")
        },
    ];
    pub(crate) const OVERRIDES: Overrides = &[
        ("config/create.toml", b"pack settings"),
        ("kubejs/startup.js", b"script"),
        ("options.txt", b"pack options"),
        ("servers.dat", b"pack servers"),
    ];
    pub(crate) const MODS_BYTES: u64 = 10 + 12 + 8 + 6;
    pub(crate) const OVERRIDES_BYTES: u64 = 13 + 6 + 12 + 12;

    fn zip_of(manifest: &serde_json::Value, overrides: Overrides) -> Vec<u8> {
        let manifest = serde_json::to_vec(manifest).unwrap();
        let names: Vec<String> = overrides
            .iter()
            .map(|(path, _)| format!("overrides/{path}"))
            .collect();
        let mut entries: Vec<(&str, &[u8])> =
            vec![(MANIFEST_ENTRY, &manifest), ("overrides/", b"")];
        entries.extend(
            names
                .iter()
                .zip(overrides)
                .map(|(name, (_, contents))| (name.as_str(), *contents)),
        );
        archive_of(&entries)
    }

    fn manifest_of(minecraft: &str, loader: &str, files: &[Listed]) -> serde_json::Value {
        let files: Vec<_> = files
            .iter()
            .map(|file| json!({"projectID": file.id + 1000, "fileID": file.id, "required": file.required}))
            .collect();
        json!({
            "minecraft": {"version": minecraft, "modLoaders": [{"id": loader, "primary": true}]},
            "manifestType": "minecraftModpack",
            "manifestVersion": 1,
            "name": "Createrington",
            "version": "1.3.3",
            "files": files,
            "overrides": "overrides",
        })
    }

    fn publish_zip(site: &Site, source: &FakeSource, zip: &[u8]) {
        site.page("/pack/pack.zip", zip);
        let mut pack = source.pack.lock().unwrap();
        pack.zip.size = zip.len() as u64;
        pack.zip.sha1 = Sha1::of(zip).to_string();
    }

    /// A release on `site` as the app would announce it.
    pub(crate) fn publish_pack(
        site: &Site,
        minecraft: &str,
        loader: &str,
        files: &[Listed],
        overrides: Overrides,
    ) -> FakeSource {
        let resolved = files
            .iter()
            .map(|file| {
                let page = format!("/files/{}", file.id);
                if file.served {
                    site.page(&page, file.contents);
                }
                PackFile {
                    project_id: file.id + 1000,
                    file_id: file.id,
                    file_name: file.name.to_owned(),
                    size: file.contents.len() as u64,
                    sha1: Sha1::of(file.contents).to_string(),
                    folder: file.folder,
                    url: file.served.then(|| site.url(&page)),
                    page_url: None,
                }
            })
            .collect();
        let source = FakeSource {
            pack: Mutex::new(Pack {
                version: "1.3.3".into(),
                minecraft_version: minecraft.to_owned(),
                mod_loader: PackLoader {
                    id: loader.to_owned(),
                },
                java_major_version: 21,
                zip: PackZip {
                    file_id: 9010443,
                    file_name: "pack.zip".into(),
                    url: site.url("/pack/pack.zip"),
                    size: 0,
                    sha1: String::new(),
                },
            }),
            files: resolved,
            unreachable: AtomicBool::new(false),
            refusal: Mutex::new(None),
            asked: AtomicUsize::new(0),
        };
        let zip = zip_of(&manifest_of(minecraft, loader, files), overrides);
        publish_zip(site, &source, &zip);
        source
    }

    const LOADER: &str = "neoforge-21.1.249";

    async fn install(
        instance: &Path,
        source: &FakeSource,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        let downloader = Downloader::for_tests();
        let restoring = record(instance).await.is_some();
        let plan = plan(instance, &downloader, source, &source.pack(), restoring).await?;
        progress.expect(plan.size());
        plan.install(&downloader, progress).await
    }

    fn asked_for(site: &Site, page: &str) -> usize {
        let requests = site.requests();
        requests.iter().filter(|request| *request == page).count()
    }

    #[tokio::test]
    async fn release_goes_into_the_folders_the_app_names_with_its_overrides_and_a_record() {
        let instance = scratch_dir("pack-install");
        let site = Site::open().await;
        let overrides: Overrides = &[
            ("config/create.toml", b"pack settings"),
            ("launcher.json", b"not the pack's to write"),
            ("PACK.JSON", b"not the pack's to write"),
        ];
        let source = publish_pack(&site, "1.21.1", LOADER, &MODS, overrides);
        std::fs::write(instance.join("stale.toml"), b"left alone").unwrap();
        let progress = Progress::new();

        assert_eq!(record(&instance).await, None);
        install(&instance, &source, &progress).await.unwrap();

        let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
        assert_eq!(read("mods/create.jar"), b"create mod");
        assert_eq!(read("mods/optional.jar.disabled"), b"optional mod");
        assert!(!instance.join("mods/optional.jar").exists());
        assert_eq!(read("resourcepacks/faithful.zip"), b"textures");
        assert_eq!(read("shaderpacks/shader.zip"), b"shader");
        assert_eq!(read("config/create.toml"), b"pack settings");
        assert_eq!(read("stale.toml"), b"left alone");
        assert!(!instance.join("launcher.json").exists());

        let snapshot = progress.snapshot();
        assert_eq!(snapshot.done, snapshot.total);
        assert_eq!(snapshot.total, MODS_BYTES + 13);

        let record = record(&instance).await.unwrap();
        assert_eq!(record.version, "1.3.3");
        assert_eq!(record.zip_file_id, 9010443);
        assert_eq!(record.minecraft_version, "1.21.1");
        assert_eq!(record.loader, LOADER);
        assert!(record.is_release(&source.pack()));
        assert!(record.intact(&instance).await);
        let ids: Vec<_> = record.files.iter().map(|file| file.file_id).collect();
        assert_eq!(ids, [11, 12, 13, 14]);
        assert_eq!(record.files[1].file.path, "mods/optional.jar.disabled");
        for file in record.files.iter().map(|file| &file.file) {
            let on_disk = read(&file.path);
            assert_eq!(on_disk.len() as u64, file.size, "{}", file.path);
            assert_eq!(Sha1::of(&on_disk), file.sha1, "{}", file.path);
        }
        assert_eq!(record.overrides.len(), 1);
        assert_eq!(record.overrides[0].path, "config/create.toml");
        assert_eq!(record.overrides[0].sha1, Sha1::of(b"pack settings"));
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn first_install_overwrites_what_is_there_except_the_files_that_belong_to_the_player() {
        let instance = scratch_dir("pack-player-files");
        let site = Site::open().await;
        let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
        std::fs::create_dir_all(instance.join("config")).unwrap();
        std::fs::write(instance.join("config/create.toml"), b"from before").unwrap();
        std::fs::write(instance.join("options.txt"), b"my options").unwrap();
        let progress = Progress::new();

        install(&instance, &source, &progress).await.unwrap();

        let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
        assert_eq!(read("config/create.toml"), b"pack settings");
        assert_eq!(read("kubejs/startup.js"), b"script");
        assert_eq!(read("options.txt"), b"my options");
        assert_eq!(read("servers.dat"), b"pack servers");
        assert_eq!(progress.snapshot().total, MODS_BYTES + OVERRIDES_BYTES);
        assert_eq!(progress.snapshot().done, MODS_BYTES + OVERRIDES_BYTES);
        let record = record(&instance).await.unwrap();
        let options = record
            .overrides
            .iter()
            .find(|file| file.path == "options.txt")
            .unwrap();
        assert_eq!(options.sha1, Sha1::of(b"pack options"));
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn interrupted_install_continues_where_it_stopped() {
        let instance = scratch_dir("pack-resume");
        let site = Site::open().await;
        let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
        site.remove("/files/13");

        let failed = install(&instance, &source, &Progress::new()).await;
        assert!(matches!(failed, Err(InstallError::Service { status: 404 })));
        assert_eq!(record(&instance).await, None);

        site.page("/files/13", b"textures");
        install(&instance, &source, &Progress::new()).await.unwrap();

        assert!(record(&instance).await.is_some());
        assert_eq!(asked_for(&site, "/files/11"), 1);
        assert_eq!(asked_for(&site, "/pack/pack.zip"), 1);
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn file_the_player_has_to_fetch_holds_the_install_until_it_is_there() {
        let instance = scratch_dir("pack-manual");
        let site = Site::open().await;
        let files = [
            Listed::new(11, "create.jar", b"create mod"),
            Listed {
                served: false,
                ..Listed::new(21, "blocked.jar", b"blocked mod")
            },
            Listed {
                served: false,
                required: false,
                ..Listed::new(22, "blocked-optional.jar", b"blocked too")
            },
        ];
        let source = publish_pack(&site, "1.21.1", LOADER, &files, OVERRIDES);

        let held = install(&instance, &source, &Progress::new()).await;

        assert!(
            matches!(&held, Err(InstallError::ManualFiles(names)) if names == &["blocked.jar"]),
            "{held:?}"
        );
        assert_eq!(record(&instance).await, None);
        assert!(instance.join("mods/create.jar").is_file());

        std::fs::write(instance.join("mods/blocked.jar"), b"another file").unwrap();
        let wrong = install(&instance, &source, &Progress::new()).await;
        assert!(matches!(wrong, Err(InstallError::ManualFiles(_))));

        std::fs::write(instance.join("mods/blocked.jar"), b"blocked mod").unwrap();
        install(&instance, &source, &Progress::new()).await.unwrap();

        let record = record(&instance).await.unwrap();
        let ids: Vec<_> = record.files.iter().map(|file| file.file_id).collect();
        assert_eq!(ids, [11, 21]);
        assert!(!instance.join("mods/blocked-optional.jar.disabled").exists());
        assert_eq!(asked_for(&site, "/files/11"), 1);
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn mods_of_a_release_that_never_finished_do_not_stay_next_to_the_next_one() {
        let instance = scratch_dir("pack-leftovers");
        let site = Site::open().await;
        let first = [
            Listed::new(11, "create-6.0.6.jar", b"create mod"),
            Listed::new(12, "jei.jar", b"jei"),
            Listed {
                served: false,
                ..Listed::new(21, "blocked.jar", b"blocked mod")
            },
        ];
        let source = publish_pack(&site, "1.21.1", LOADER, &first, OVERRIDES);
        let held = install(&instance, &source, &Progress::new()).await;
        assert!(matches!(held, Err(InstallError::ManualFiles(_))));
        assert!(instance.join("mods/create-6.0.6.jar").is_file());
        assert!(instance.join("pack.installing.json").is_file());
        std::fs::write(instance.join("mods/blocked.jar"), b"blocked mod").unwrap();
        std::fs::write(instance.join("mods/my-own-mod.jar"), b"the player's").unwrap();

        let next = [
            Listed::new(41, "create-6.0.7.jar", b"newer create"),
            Listed::new(12, "jei.jar", b"jei"),
        ];
        let source = publish_pack(&site, "1.21.1", LOADER, &next, OVERRIDES);
        {
            let mut pack = source.pack.lock().unwrap();
            pack.version = "1.3.4".into();
            pack.zip.file_id = 9020000;
        }
        install(&instance, &source, &Progress::new()).await.unwrap();

        let mut mods: Vec<_> = std::fs::read_dir(instance.join("mods"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        mods.sort();
        assert_eq!(mods, ["create-6.0.7.jar", "jei.jar", "my-own-mod.jar"]);
        assert_eq!(asked_for(&site, "/files/12"), 1);
        assert!(!instance.join("pack.installing.json").exists());
        assert_eq!(record(&instance).await.unwrap().version, "1.3.4");
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn lost_file_is_brought_back_and_what_the_player_changed_stays() {
        let instance = scratch_dir("pack-restore");
        let site = Site::open().await;
        let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
        install(&instance, &source, &Progress::new()).await.unwrap();

        std::fs::remove_file(instance.join("mods/create.jar")).unwrap();
        std::fs::write(instance.join("config/create.toml"), b"my settings").unwrap();
        std::fs::remove_file(instance.join("kubejs/startup.js")).unwrap();
        let kept = record(&instance).await.unwrap();
        assert!(!kept.intact(&instance).await);

        install(&instance, &source, &Progress::new()).await.unwrap();

        let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
        assert_eq!(read("mods/create.jar"), b"create mod");
        assert_eq!(read("config/create.toml"), b"my settings");
        assert_eq!(read("kubejs/startup.js"), b"script");
        let restored = record(&instance).await.unwrap();
        assert!(restored.intact(&instance).await);
        assert_eq!(restored, kept);
        assert_eq!(asked_for(&site, "/files/11"), 2);
        assert_eq!(asked_for(&site, "/files/13"), 1);
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn file_outside_the_instance_is_refused_before_a_mod_is_downloaded() {
        let root = scratch_dir("pack-escape");
        let instance = root.join("instance");
        std::fs::create_dir(&instance).unwrap();
        let site = Site::open().await;

        for name in ["../evil.jar", "nested/evil.jar", "..", ""] {
            let files = [
                Listed::new(11, "create.jar", b"create mod"),
                Listed::new(31, name, b"evil"),
            ];
            let source = publish_pack(&site, "1.21.1", LOADER, &files, OVERRIDES);
            let result = install(&instance, &source, &Progress::new()).await;
            assert!(matches!(result, Err(InstallError::UnsafePath)), "{name}");
        }
        for path in ["../evil.txt", "config/../../evil.txt"] {
            let overrides: Overrides = match path {
                "../evil.txt" => &[("../evil.txt", b"evil")],
                _ => &[("config/../../evil.txt", b"evil")],
            };
            let source = publish_pack(&site, "1.21.1", LOADER, &MODS, overrides);
            let result = install(&instance, &source, &Progress::new()).await;
            assert!(matches!(result, Err(InstallError::UnsafePath)), "{path}");
        }

        assert_eq!(asked_for(&site, "/files/11"), 0);
        assert!(!root.join("evil.jar").exists());
        assert!(!root.join("evil.txt").exists());
        let left: Vec<_> = std::fs::read_dir(&instance)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left, ["pack.zip"]);
        let _ = std::fs::remove_dir_all(&root);
    }

    #[tokio::test]
    async fn release_that_is_not_what_the_app_announced_is_refused() {
        let instance = scratch_dir("pack-mismatch");
        let site = Site::open().await;

        let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
        site.page("/pack/pack.zip", &archive_of(&[(MANIFEST_ENTRY, b"{}")]));
        let tampered = install(&instance, &source, &Progress::new()).await;
        assert!(matches!(tampered, Err(InstallError::Mismatch)));

        let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
        for (minecraft, loader) in [("1.21.4", LOADER), ("1.21.1", "neoforge-21.1.200")] {
            let zip = zip_of(&manifest_of(minecraft, loader, &MODS), OVERRIDES);
            publish_zip(&site, &source, &zip);
            let result = install(&instance, &source, &Progress::new()).await;
            assert!(
                matches!(result, Err(InstallError::Pack)),
                "{minecraft} {loader}"
            );
        }

        let mut source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
        source.files.remove(0);
        let unplaced = install(&instance, &source, &Progress::new()).await;
        assert!(matches!(unplaced, Err(InstallError::Pack)));

        let mut source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
        source.files[0].sha1 = "not a hash".into();
        let unhashed = install(&instance, &source, &Progress::new()).await;
        assert!(matches!(unhashed, Err(InstallError::Pack)));

        let mut source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
        source.files.remove(1);
        install(&instance, &source, &Progress::new()).await.unwrap();
        assert!(!instance.join("mods/optional.jar.disabled").exists());
        assert_eq!(asked_for(&site, "/files/11"), 1);
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn file_listed_twice_is_asked_for_and_installed_once() {
        let instance = scratch_dir("pack-twice");
        let site = Site::open().await;
        let files = [
            Listed::new(11, "create.jar", b"create mod"),
            Listed::new(11, "create.jar", b"create mod"),
            Listed::new(41, "create.jar", b"same name, other file"),
        ];
        let source = publish_pack(&site, "1.21.1", LOADER, &files, &[]);

        install(&instance, &source, &Progress::new()).await.unwrap();

        let record = record(&instance).await.unwrap();
        let ids: Vec<_> = record.files.iter().map(|file| file.file_id).collect();
        assert_eq!(ids, [11]);
        assert_eq!(
            std::fs::read(instance.join("mods/create.jar")).unwrap(),
            b"create mod"
        );
        let _ = std::fs::remove_dir_all(&instance);
    }
}
