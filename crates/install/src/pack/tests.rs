use std::sync::{
    atomic::{AtomicBool, AtomicUsize, Ordering},
    Mutex,
};

use launcher_api::{
    ApiError, AppContent, ContentCategory, ContentDownload, ContentFile, ContentFileBatch,
    ContentFiles, ContentFingerprints, ContentKind, ContentLoader, ContentPage,
    ContentProjectDetails, ContentProjects, ContentQuery, ContentSearch, ContentTarget, ErrorCode,
    PackFiles, PackFolder, PackLoader, PackZip, Pagination, Project, ProjectSource, ReleaseType,
};
use serde_json::json;

use super::*;
use crate::{
    cache::ProjectCache,
    download::{Downloader, Hosts},
    error::manual_names,
    plan::{measure_overrides, plan_release, zip_hosts, Shipped},
    progress::{Progress, ProgressSnapshot},
    testing::{archive_of, deflated_archive_of, scratch_dir, Site},
};

/// Stands in for the main app: answers with the pack and the files it was given.
pub(crate) struct FakeSource {
    pub pack: Mutex<Pack>,
    /// The releases that can still be installed next to the newest one.
    pub older: Mutex<Vec<Pack>>,
    pub files: Vec<PackFile>,
    /// The files of a CurseForge modpack project that is not the app's, as `content_files` lists them for any project, the newest first. Nothing is listed while empty.
    pub versions: Mutex<Vec<PackFile>>,
    pub unreachable: AtomicBool,
    /// Answers about the newest release, and lists a project's files, only after a moment, so askers can meet on it.
    pub slow: AtomicBool,
    pub refusal: Mutex<Option<(u16, Option<ErrorCode>)>>,
    pub asked: AtomicUsize,
    /// The slug of every pack asked for, in order.
    pub slugs: Mutex<Vec<String>>,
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
                retry_after: None,
            }),
            None => Ok(()),
        }
    }

    pub(crate) fn pack(&self) -> Pack {
        self.pack.lock().unwrap().clone()
    }
}

impl PackSource for FakeSource {
    async fn latest_pack(&self, slug: &str) -> Result<Pack, ApiError> {
        if self.slow.load(Ordering::SeqCst) {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        self.slugs.lock().unwrap().push(slug.to_owned());
        self.answer()?;
        Ok(self.pack())
    }

    async fn pack_release(&self, slug: &str, version: &str) -> Result<Option<Pack>, ApiError> {
        self.slugs.lock().unwrap().push(slug.to_owned());
        self.answer()?;
        let older = self.older.lock().unwrap().clone();
        let listed = std::iter::once(self.pack()).chain(older);
        Ok(listed.into_iter().find(|pack| pack.version == version))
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

/// The file as the app's content endpoints would answer it.
fn content_file_of(file: &PackFile) -> ContentFile {
    ContentFile {
        source: ProjectSource::Curseforge,
        project_id: file.project_id.to_string(),
        id: file.file_id.to_string(),
        file_name: file.file_name.clone(),
        size: file.size,
        sha1: file.sha1.clone(),
        page_url: file
            .page_url
            .clone()
            .unwrap_or_else(|| format!("https://www.curseforge.com/files/{}", file.file_id)),
        download: ContentDownload {
            served_by: file.source.clone().unwrap_or(PackFileSource::Curseforge),
            url: file.url.clone(),
        },
        display_name: file.file_name.clone(),
        version: None,
        release_type: ReleaseType::Release,
        published_at: None,
        game_versions: vec!["1.21.1".into()],
        loaders: vec![ContentLoader::Neoforge],
        dependencies: Vec::new(),
        downloads: None,
        changelog: None,
    }
}

fn not_answered() -> ApiError {
    ApiError::Refused {
        status: 404,
        code: None,
        message: "the fake app does not answer this".into(),
        retry_after: None,
    }
}

/// The same files, as the app's content endpoints answer them for a pack that is not the app's.
impl AppContent for FakeSource {
    async fn search_content(&self, _query: &ContentQuery) -> Result<ContentSearch, ApiError> {
        Err(not_answered())
    }

    async fn content_projects(&self, project_ids: &[u64]) -> Result<ContentProjects, ApiError> {
        self.answer()?;
        let mut found = ContentProjects::default();
        for id in project_ids {
            let project = self
                .files
                .iter()
                .filter(|file| file.project_id == *id)
                .find_map(|file| file.project.clone());
            match project {
                Some(project) => found.projects.push(project),
                None => found.unknown_project_ids.push(id.to_string()),
            }
        }
        Ok(found)
    }

    async fn content_files(
        &self,
        _project_id: u64,
        _target: &ContentTarget,
        page: ContentPage,
    ) -> Result<ContentFiles, ApiError> {
        if self.slow.load(Ordering::SeqCst) {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        }
        let versions = self.versions.lock().unwrap();
        if versions.is_empty() {
            return Err(not_answered());
        }
        self.answer()?;
        Ok(ContentFiles {
            files: versions.iter().map(content_file_of).collect(),
            pagination: Pagination {
                page: page.page,
                limit: page.limit,
                total: versions.len() as u32,
                total_pages: 1,
            },
        })
    }

    async fn content_file(&self, file_id: u64) -> Result<ContentFile, ApiError> {
        self.answer()?;
        let versions = self.versions.lock().unwrap();
        self.files
            .iter()
            .chain(versions.iter())
            .find(|file| file.file_id == file_id)
            .map(content_file_of)
            .ok_or_else(not_answered)
    }

    async fn content_files_by_id(&self, file_ids: &[u64]) -> Result<ContentFileBatch, ApiError> {
        self.answer()?;
        let mut found = ContentFileBatch::default();
        for id in file_ids {
            match self.files.iter().find(|file| file.file_id == *id) {
                Some(file) => found.files.push(content_file_of(file)),
                None => found.unknown_file_ids.push(id.to_string()),
            }
        }
        Ok(found)
    }

    async fn content_project(&self, _project_id: u64) -> Result<ContentProjectDetails, ApiError> {
        Err(not_answered())
    }

    async fn content_changelog(
        &self,
        _project_id: u64,
        _file_id: u64,
    ) -> Result<Option<String>, ApiError> {
        Err(not_answered())
    }

    async fn identify_fingerprints(
        &self,
        _fingerprints: &[u32],
    ) -> Result<ContentFingerprints, ApiError> {
        Err(not_answered())
    }

    async fn content_categories(
        &self,
        _kind: &ContentKind,
    ) -> Result<Vec<ContentCategory>, ApiError> {
        Err(not_answered())
    }
}

#[derive(Clone, Copy)]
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

pub(crate) fn zip_of(manifest: &serde_json::Value, overrides: Overrides) -> Vec<u8> {
    let manifest = serde_json::to_vec(manifest).unwrap();
    let names: Vec<String> = overrides
        .iter()
        .map(|(path, _)| format!("overrides/{path}"))
        .collect();
    let mut entries: Vec<(&str, &[u8])> = vec![(MANIFEST_ENTRY, &manifest), ("overrides/", b"")];
    entries.extend(
        names
            .iter()
            .zip(overrides)
            .map(|(name, (_, contents))| (name.as_str(), *contents)),
    );
    deflated_archive_of(&entries)
}

pub(crate) fn manifest_of(minecraft: &str, loader: &str, files: &[Listed]) -> serde_json::Value {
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
                source: Some(match file.served {
                    true => PackFileSource::Curseforge,
                    false => PackFileSource::Manual,
                }),
                url: file.served.then(|| site.url(&page)),
                page_url: None,
                project: Some(Project {
                    source: ProjectSource::Curseforge,
                    id: (file.id + 1000).to_string(),
                    slug: file
                        .name
                        .trim_end_matches(".jar")
                        .trim_end_matches(".zip")
                        .to_owned(),
                    kind: launcher_api::ContentKind::named(match file.folder {
                        PackFolder::Mods => "mod",
                        PackFolder::Resourcepacks => "resourcepack",
                        PackFolder::Shaderpacks => "shader",
                    }),
                    name: format!("Project {}", file.name),
                    summary: None,
                    author: Some("author".into()),
                    icon_url: Some(format!("https://media.example/{}.png", file.id)),
                    url: format!("https://www.curseforge.com/minecraft/mc-mods/{}", file.id),
                    latest_files: Vec::new(),
                }),
            }
        })
        .collect();
    let source = FakeSource {
        pack: Mutex::new(Pack {
            project: Some(Project {
                source: ProjectSource::Curseforge,
                id: "995001".into(),
                slug: "createrington-pack".into(),
                kind: launcher_api::ContentKind::named("modpack"),
                name: "Createrington Pack".into(),
                summary: Some("A synthetic test pack".into()),
                author: Some("author".into()),
                icon_url: Some("https://media.example/pack.png".into()),
                url: "https://www.curseforge.com/minecraft/modpacks/createrington-pack".into(),
                latest_files: Vec::new(),
            }),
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
                served_by: Some(PackFileSource::Curseforge),
            },
        }),
        older: Mutex::default(),
        files: resolved,
        versions: Mutex::default(),
        unreachable: AtomicBool::new(false),
        slow: AtomicBool::new(false),
        refusal: Mutex::new(None),
        asked: AtomicUsize::new(0),
        slugs: Mutex::default(),
    };
    let zip = zip_of(&manifest_of(minecraft, loader, files), overrides);
    publish_zip(site, &source, &zip);
    source
}

/// Announces what `publish_pack` published as a later release.
pub(crate) fn released_as(source: FakeSource, version: &str, zip_file_id: u64) -> FakeSource {
    {
        let mut pack = source.pack.lock().unwrap();
        pack.version = version.to_owned();
        pack.zip.file_id = zip_file_id;
    }
    source
}

/// Announces `newer` while the release of `older` can still be installed. Call `set_aside` on the older one before the newer one is published.
pub(crate) fn listed_with(mut newer: FakeSource, older: &FakeSource, zip: Pack) -> FakeSource {
    newer.files.extend(older.files.iter().cloned());
    newer.older.lock().unwrap().push(zip);
    newer
}

/// Copies the zip of the announced release to an address of its own, where the next `publish_pack` does not replace it.
pub(crate) fn set_aside(site: &Site, source: &FakeSource) -> Pack {
    let mut pack = source.pack();
    let page = format!("/pack/{}.zip", pack.version);
    site.page(&page, &site.body("/pack/pack.zip"));
    pack.zip.url = site.url(&page);
    pack
}

const LOADER: &str = "neoforge-21.1.249";

pub(crate) fn cache() -> ProjectCache {
    ProjectCache::in_memory().unwrap()
}

async fn install(
    instance: &Path,
    source: &FakeSource,
    progress: &Progress,
) -> Result<(), InstallError> {
    let downloader = Downloader::for_tests();
    let plan = plan_release(
        instance,
        &downloader,
        source,
        &source.pack(),
        false,
        &Progress::new(),
        false,
        &cache(),
    )
    .await?;
    progress.expect(plan.size());
    plan.install(&downloader, progress, || Ok(()))
        .await
        .map(drop)
}

async fn repair(instance: &Path, source: &FakeSource) -> Result<ProgressSnapshot, InstallError> {
    let downloader = Downloader::for_tests();
    let progress = Progress::new();
    let plan = plan_release(
        instance,
        &downloader,
        source,
        &source.pack(),
        false,
        &progress,
        true,
        &cache(),
    )
    .await?;
    let checked = progress.snapshot();
    progress.expect(plan.size());
    plan.install(&downloader, &progress, || Ok(())).await?;
    Ok(checked)
}

fn next(site: &Site, files: &[Listed], overrides: Overrides) -> FakeSource {
    let source = publish_pack(site, "1.21.1", LOADER, files, overrides);
    released_as(source, "1.3.4", 9020000)
}

fn asked_for(site: &Site, page: &str) -> usize {
    let requests = site.requests();
    requests.iter().filter(|request| *request == page).count()
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

fn nothing_under_way(instance: &Path) -> bool {
    !instance.join(SWAP_FILE).exists() && !instance.join(STAGING_DIR).exists()
}

/// The CurseForge IDs of the record's files, in order.
pub(crate) fn file_ids(record: &PackRecord) -> Vec<u64> {
    record
        .files
        .iter()
        .map(|file| file.file_id.expect("a CurseForge pack file has an ID"))
        .collect()
}

fn shipped_manifest(files: &[Listed]) -> Vec<u8> {
    serde_json::to_vec(&manifest_of("1.21.1", LOADER, files)).unwrap()
}

#[tokio::test]
async fn records_written_before_formats_were_numbered_are_still_read() {
    let instance = scratch_dir("pack-format-1");
    let write = |name: &str, fixture: &str| std::fs::write(instance.join(name), fixture);

    write(RECORD_FILE, include_str!("../fixtures/format-1/pack.json")).unwrap();
    let kept = record(&instance).await.unwrap().unwrap();
    assert_eq!(kept.version, "1.3.3");
    assert_eq!(kept.zip_file_id, Some(9010443));
    assert_eq!(kept.loader, "neoforge-21.1.249");
    assert!(kept.kept);
    assert!(kept.lists(
        8650198,
        "mods/sophisticatedbackpacks-1.21.1-3.25.77.2086.jar"
    ));
    assert!(kept.shipped("servers.dat").is_some());
    assert!(kept.lacks_details());
    assert_eq!(kept.files[0].project_id, None);
    assert_eq!(kept.files[0].source, None);

    let before_kept = include_str!("../fixtures/format-1/pack-before-kept.json");
    write(RECORD_FILE, before_kept).unwrap();
    let followed = record(&instance).await.unwrap().unwrap();
    assert!(!followed.kept);

    let journal = include_str!("../fixtures/format-1/pack.installing.json");
    write(SWAP_FILE, journal).unwrap();
    let swap = marker::read::<Swap>(&instance.join(SWAP_FILE))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(swap.record.version, "1.3.4");
    assert_eq!(swap.replaces.len(), 1);
    assert_eq!(swap.replaces[0].version, "1.3.3");

    unkeep(&instance, &kept).await.unwrap();
    let rewritten = std::fs::read_to_string(instance.join(RECORD_FILE)).unwrap();
    assert!(rewritten.starts_with(r#"{"format":1,"version":"1.3.3","#));
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn release_goes_into_the_folders_the_app_names_with_its_overrides_and_a_record() {
    let instance = scratch_dir("pack-install");
    let site = Site::open().await;
    let overrides: Overrides = &[
        ("config/create.toml", b"pack settings"),
        ("launcher.json", b"not the pack's to write"),
        ("instance.json", b"not the pack's to write"),
        ("added.json", b"not the pack's to write"),
        ("PACK.JSON", b"not the pack's to write"),
        ("pack.new/mods/sneaked.jar", b"not the pack's to write"),
        ("manifest.json", b"not the pack's to write"),
    ];
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, overrides);
    std::fs::write(instance.join("stale.toml"), b"left alone").unwrap();
    std::fs::write(instance.join(INSTANCE_FILE), b"the instance").unwrap();
    let progress = Progress::new();

    assert_eq!(record(&instance).await.unwrap(), None);
    install(&instance, &source, &progress).await.unwrap();

    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("mods/create.jar"), b"create mod");
    assert_eq!(read("mods/optional.jar.disabled"), b"optional mod");
    assert!(!instance.join("mods/optional.jar").exists());
    assert_eq!(read("resourcepacks/faithful.zip"), b"textures");
    assert_eq!(read("shaderpacks/shader.zip"), b"shader");
    assert_eq!(read("config/create.toml"), b"pack settings");
    assert_eq!(read("stale.toml"), b"left alone");
    assert_eq!(read(INSTANCE_FILE), b"the instance");
    assert!(!instance.join("launcher.json").exists());
    assert!(!instance.join(ADDED_FILE).exists());
    assert_eq!(read(MANIFEST_FILE), shipped_manifest(&MODS));
    assert_eq!(names(&instance.join("mods")).len(), 2);
    assert!(nothing_under_way(&instance));

    let snapshot = progress.snapshot();
    assert_eq!(snapshot.done, snapshot.total);
    assert_eq!(snapshot.total, MODS_BYTES + 13);

    let record = record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.3.3");
    assert_eq!(record.zip_file_id, Some(9010443));
    assert_eq!(record.minecraft_version, "1.21.1");
    assert_eq!(record.loader, LOADER);
    assert!(record.is_release(&source.pack()));
    assert!(record.intact(&instance).await);
    assert_eq!(file_ids(&record), [11, 12, 13, 14]);
    assert_eq!(record.files[1].file.path, "mods/optional.jar.disabled");
    assert!(!record.lacks_details());
    for file in &record.files {
        assert_eq!(file.project_id, Some(file.file_id.unwrap() + 1000));
        assert_eq!(file.source, Some(PackFileSource::Curseforge));
    }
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
async fn record_from_before_gets_its_projects_and_sources_from_the_app_without_a_download() {
    let instance = scratch_dir("pack-details");
    let site = Site::open().await;
    let mut source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    let mut before = record(&instance).await.unwrap().unwrap();
    for file in &mut before.files {
        file.project_id = None;
        file.source = None;
    }
    before.kept = true;
    marker::write(&instance.join(RECORD_FILE), &before)
        .await
        .unwrap();
    let written = std::fs::read_to_string(instance.join(RECORD_FILE)).unwrap();
    assert!(!written.contains("project_id"));
    assert!(record(&instance).await.unwrap().unwrap().lacks_details());
    source.files.retain(|file| file.file_id != 13);
    let requests = site.requests().len();

    let cache = cache();
    source.unreachable.store(true, Ordering::SeqCst);
    let result = complete_details(&instance, &before, &source, &cache).await;
    assert!(matches!(result, Err(InstallError::AppUnavailable)));
    assert_eq!(record(&instance).await.unwrap().unwrap(), before);

    source.unreachable.store(false, Ordering::SeqCst);
    complete_details(&instance, &before, &source, &cache)
        .await
        .unwrap();
    let cached = cache
        .lookup(vec![(ProjectSource::Curseforge, "1011".into())])
        .await
        .unwrap();
    assert_eq!(cached[0].project.name, "Project create.jar");

    let after = record(&instance).await.unwrap().unwrap();
    assert!(after.kept);
    assert!(after.lacks_details());
    let details: Vec<_> = after
        .files
        .iter()
        .map(|file| (file.file_id.unwrap(), file.project_id, file.source.clone()))
        .collect();
    assert_eq!(
        details,
        [
            (11, Some(1011), Some(PackFileSource::Curseforge)),
            (12, Some(1012), Some(PackFileSource::Curseforge)),
            (13, None, None),
            (14, Some(1014), Some(PackFileSource::Curseforge)),
        ]
    );
    assert_eq!(site.requests().len(), requests);
    assert!(after.intact(&instance).await);

    source.files.clear();
    complete_details(&instance, &after, &source, &cache)
        .await
        .unwrap();
    assert_eq!(record(&instance).await.unwrap().unwrap(), after);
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
    let record = record(&instance).await.unwrap().unwrap();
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
    assert!(matches!(failed, Err(InstallError::Downloads(names)) if names == ["faithful.zip"]));
    assert_eq!(record(&instance).await.unwrap(), None);
    assert!(!instance.join("mods").exists());
    assert!(!instance.join("config").exists());

    site.page("/files/13", b"textures");
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert!(record(&instance).await.unwrap().is_some());
    assert!(instance.join("mods/create.jar").is_file());
    assert!(nothing_under_way(&instance));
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
        matches!(&held, Err(InstallError::ManualFiles(files)) if manual_names(files) == "blocked.jar"),
        "{held:?}"
    );
    if let Err(InstallError::ManualFiles(files)) = &held {
        assert_eq!(files[0].folder, PackFolder::Mods);
        assert_eq!(files[0].page_url, None);
    }
    assert_eq!(record(&instance).await.unwrap(), None);
    assert!(instance.join("pack.new/mods/create.jar").is_file());

    std::fs::create_dir_all(instance.join("mods")).unwrap();
    std::fs::write(instance.join("mods/blocked.jar"), b"another file").unwrap();
    let wrong = install(&instance, &source, &Progress::new()).await;
    assert!(matches!(wrong, Err(InstallError::ManualFiles(_))));

    std::fs::write(instance.join("mods/blocked.jar"), b"blocked mod").unwrap();
    install(&instance, &source, &Progress::new()).await.unwrap();

    let record = record(&instance).await.unwrap().unwrap();
    assert_eq!(file_ids(&record), [11, 21]);
    assert_eq!(names(&instance.join("mods")), ["blocked.jar", "create.jar"]);
    assert_eq!(asked_for(&site, "/files/11"), 1);
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn file_of_a_source_the_launcher_has_no_hosts_for_is_not_asked_for_and_is_fetched_by_hand() {
    let instance = scratch_dir("pack-unknown-source");
    let site = Site::open().await;
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed::new(21, "mirrored.jar", b"mirrored mod"),
        Listed {
            required: false,
            ..Listed::new(22, "manual-optional.jar", b"manual too")
        },
    ];
    let mut source = publish_pack(&site, "1.21.1", LOADER, &files, OVERRIDES);
    for file in &mut source.files {
        match file.file_id {
            21 => file.source = Some(PackFileSource::Other("mirror".into())),
            22 => file.source = Some(PackFileSource::Manual),
            _ => {}
        }
        assert!(file.url.is_some());
    }

    let held = install(&instance, &source, &Progress::new()).await;

    assert!(
        matches!(&held, Err(InstallError::ManualFiles(files)) if manual_names(files) == "mirrored.jar"),
        "{held:?}"
    );
    assert_eq!(record(&instance).await.unwrap(), None);

    std::fs::create_dir_all(instance.join("mods")).unwrap();
    std::fs::write(instance.join("mods/mirrored.jar"), b"mirrored mod").unwrap();
    install(&instance, &source, &Progress::new()).await.unwrap();

    let record = record(&instance).await.unwrap().unwrap();
    assert_eq!(file_ids(&record), [11, 21]);
    assert_eq!(
        names(&instance.join("mods")),
        ["create.jar", "mirrored.jar"]
    );
    assert_eq!(asked_for(&site, "/files/11"), 1);
    assert_eq!(asked_for(&site, "/files/21"), 0);
    assert_eq!(asked_for(&site, "/files/22"), 0);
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
    assert!(instance.join("pack.new/mods/create-6.0.6.jar").is_file());
    assert!(instance.join("pack.installing.json").is_file());
    std::fs::create_dir_all(instance.join("mods")).unwrap();
    std::fs::write(instance.join("mods/blocked.jar"), b"blocked mod").unwrap();
    std::fs::write(instance.join("mods/my-own-mod.jar"), b"the player's").unwrap();

    let files = [
        Listed::new(41, "create-6.0.7.jar", b"newer create"),
        Listed::new(12, "jei.jar", b"jei"),
    ];
    let source = next(&site, &files, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(
        names(&instance.join("mods")),
        ["create-6.0.7.jar", "jei.jar", "my-own-mod.jar"]
    );
    assert_eq!(asked_for(&site, "/files/12"), 1);
    assert!(nothing_under_way(&instance));
    assert_eq!(record(&instance).await.unwrap().unwrap().version, "1.3.4");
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
    let kept = record(&instance).await.unwrap().unwrap();
    assert!(!kept.intact(&instance).await);

    install(&instance, &source, &Progress::new()).await.unwrap();

    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("mods/create.jar"), b"create mod");
    assert_eq!(read("config/create.toml"), b"my settings");
    assert_eq!(read("kubejs/startup.js"), b"script");
    let restored = record(&instance).await.unwrap().unwrap();
    assert!(restored.intact(&instance).await);
    assert_eq!(restored, kept);
    assert_eq!(asked_for(&site, "/files/11"), 2);
    assert_eq!(asked_for(&site, "/files/13"), 1);
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn newer_release_replaces_the_files_that_changed_and_leaves_the_rest() {
    let instance = scratch_dir("pack-update");
    let site = Site::open().await;
    let faithful = || Listed {
        folder: PackFolder::Resourcepacks,
        ..Listed::new(13, "faithful.zip", b"textures")
    };
    let first = [
        Listed::new(11, "create-6.0.6.jar", b"create mod"),
        Listed::new(12, "jei.jar", b"jei"),
        Listed::new(15, "dropped.jar", b"dropped"),
        faithful(),
    ];
    let source = publish_pack(&site, "1.21.1", LOADER, &first, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(instance.join("mods/my-own-mod.jar"), b"the player's").unwrap();

    let files = [
        Listed::new(41, "create-6.0.7.jar", b"newer create"),
        Listed::new(12, "jei.jar", b"jei"),
        Listed::new(16, "added.jar", b"added"),
        faithful(),
    ];
    let source = next(&site, &files, OVERRIDES);
    let progress = Progress::new();
    install(&instance, &source, &progress).await.unwrap();

    assert_eq!(
        names(&instance.join("mods")),
        ["added.jar", "create-6.0.7.jar", "jei.jar", "my-own-mod.jar"]
    );
    assert_eq!(
        std::fs::read(instance.join("mods/create-6.0.7.jar")).unwrap(),
        b"newer create"
    );
    assert_eq!(asked_for(&site, "/files/12"), 1);
    assert_eq!(asked_for(&site, "/files/13"), 1);
    assert_eq!(progress.snapshot().total, 12 + 5 + OVERRIDES_BYTES);
    assert_eq!(progress.snapshot().done, 12 + 5 + OVERRIDES_BYTES);
    assert!(nothing_under_way(&instance));
    let record = record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.3.4");
    assert!(record.is_release(&source.pack()));
    assert!(record.intact(&instance).await);
    assert_eq!(file_ids(&record), [41, 12, 16, 13]);
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn update_overwrites_only_the_overrides_the_pack_changed() {
    let instance = scratch_dir("pack-update-overrides");
    let site = Site::open().await;
    let first: Overrides = &[
        ("config/create.toml", b"pack settings"),
        ("config/jei.toml", b"jei settings"),
        ("kubejs/startup.js", b"script"),
        ("kubejs/stale.js", b"stale script"),
        ("options.txt", b"pack options"),
        ("servers.dat", b"pack servers"),
    ];
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, first);
    install(&instance, &source, &Progress::new()).await.unwrap();

    let write = |path: &str, contents: &[u8]| {
        std::fs::write(instance.join(path), contents).unwrap();
    };
    write("config/create.toml", b"my settings");
    write("config/jei.toml", b"my jei settings");
    write("config/added.toml", b"written by a mod");
    write("config/my-own.toml", b"mine");
    write("kubejs/stale.js", b"my stale script");
    write("options.txt", b"my options");
    write("servers.dat", b"my servers");
    std::fs::remove_file(instance.join("kubejs/startup.js")).unwrap();

    let overrides: Overrides = &[
        ("config/create.toml", b"pack settings"),
        ("config/jei.toml", b"new jei settings"),
        ("config/added.toml", b"added by the pack"),
        ("kubejs/startup.js", b"script"),
        ("options.txt", b"new pack options"),
    ];
    let source = next(&site, &MODS, overrides);
    install(&instance, &source, &Progress::new()).await.unwrap();

    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("config/create.toml"), b"my settings");
    assert_eq!(read("config/jei.toml"), b"new jei settings");
    assert_eq!(read("config/added.toml"), b"added by the pack");
    assert_eq!(read("config/my-own.toml"), b"mine");
    assert_eq!(read("kubejs/startup.js"), b"script");
    assert!(!instance.join("kubejs/stale.js").exists());
    assert_eq!(read("options.txt"), b"my options");
    assert_eq!(read("servers.dat"), b"my servers");
    assert_eq!(asked_for(&site, "/files/11"), 1);
    let record = record(&instance).await.unwrap().unwrap();
    assert_eq!(
        record.shipped("config/jei.toml"),
        Some(Sha1::of(b"new jei settings"))
    );
    assert_eq!(record.shipped("kubejs/stale.js"), None);
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn override_of_a_hundred_megabytes_installs_from_the_pack_file() {
    const BIG: usize = 100_000_000;
    let instance = scratch_dir("pack-big-override");
    let site = Site::open().await;
    let shader: &'static [u8] = Box::leak(vec![0u8; BIG].into_boxed_slice());
    let overrides: Overrides = Box::leak(Box::new([
        ("config/create.toml", b"pack settings" as &[u8]),
        ("shaderpacks/complementary.zip", shader),
    ]));
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, overrides);
    let progress = Progress::new();

    install(&instance, &source, &progress).await.unwrap();

    let shader_on_disk = instance.join("shaderpacks/complementary.zip");
    assert_eq!(
        std::fs::metadata(&shader_on_disk).unwrap().len(),
        BIG as u64
    );
    assert_eq!(
        std::fs::read(instance.join("config/create.toml")).unwrap(),
        b"pack settings"
    );
    assert!(nothing_under_way(&instance));
    let snapshot = progress.snapshot();
    assert_eq!(snapshot.done, snapshot.total);
    assert_eq!(snapshot.total, MODS_BYTES + 13 + BIG as u64);
    assert_eq!(
        (snapshot.files_done, snapshot.files_total),
        (MODS.len() as u64, MODS.len() as u64),
        "the overrides come out of the pack file and are not counted as files"
    );
    let record = record(&instance).await.unwrap().unwrap();
    assert_eq!(
        record.shipped("shaderpacks/complementary.zip"),
        Some(Sha1::of(shader))
    );
    assert!(record.intact(&instance).await);
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn overrides_past_the_budget_fail_the_plan_naming_the_pack_and_the_entry() {
    let dir = scratch_dir("pack-overrides-budget");
    let zip = dir.join("pack.zip");
    std::fs::write(
        &zip,
        archive_of(&[
            ("overrides/config/create.toml", b"settings"),
            ("overrides/kubejs/startup.js", b"script"),
        ]),
    )
    .unwrap();
    let entries = || {
        vec![
            (
                "config/create.toml".to_owned(),
                "overrides/config/create.toml".to_owned(),
            ),
            (
                "kubejs/startup.js".to_owned(),
                "overrides/kubejs/startup.js".to_owned(),
            ),
        ]
    };

    let measured = measure_overrides(&zip, "Createrington", entries(), 14)
        .await
        .unwrap();
    let refused = measure_overrides(&zip, "Createrington", entries(), 13).await;
    let unnamed = measure_overrides(&zip, " ", entries(), 13).await;

    assert_eq!(
        measured,
        [
            Shipped {
                path: "config/create.toml".into(),
                entry: "overrides/config/create.toml".into(),
                size: 8,
                sha1: Sha1::of(b"settings"),
            },
            Shipped {
                path: "kubejs/startup.js".into(),
                entry: "overrides/kubejs/startup.js".into(),
                size: 6,
                sha1: Sha1::of(b"script"),
            },
        ]
    );
    assert!(matches!(
        refused,
        Err(InstallError::OversizedPack { pack, entry, limit: 13 })
            if pack == "Createrington" && entry == "overrides/kubejs/startup.js"
    ));
    assert!(matches!(
        unnamed,
        Err(InstallError::OversizedPack { pack, .. }) if pack == "This modpack"
    ));
    let text = InstallError::OversizedPack {
        pack: "Createrington".into(),
        entry: "overrides/kubejs/startup.js".into(),
        limit: MAX_OVERRIDES_BYTES,
    }
    .to_string();
    assert_eq!(
        text,
        "Createrington ships more than this launcher takes from one modpack: overrides/kubejs/startup.js takes its files past 4.0 GB."
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn update_stages_only_the_overrides_it_writes_and_brings_back_one_that_went_missing() {
    let instance = scratch_dir("pack-update-staged-overrides");
    let site = Site::open().await;
    let first: Overrides = &[
        ("config/create.toml", b"pack settings"),
        ("config/jei.toml", b"jei settings"),
        ("options.txt", b"pack options"),
    ];
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, first);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(instance.join("config/create.toml"), b"my settings").unwrap();
    std::fs::write(instance.join("options.txt"), b"my options").unwrap();
    let overrides: Overrides = &[
        ("config/create.toml", b"pack settings"),
        ("config/jei.toml", b"new jei settings"),
        ("options.txt", b"new pack options"),
    ];
    let source = next(&site, &MODS, overrides);
    let downloader = Downloader::for_tests();
    let progress = Progress::new();
    let plan = plan_release(
        &instance,
        &downloader,
        &source,
        &source.pack(),
        false,
        &Progress::new(),
        false,
        &cache(),
    )
    .await
    .unwrap();
    progress.expect(plan.size());
    let staged = instance.join(STAGING_DIR);
    let seen = Mutex::new(Vec::new());
    let before_swap = || {
        let mut seen = seen.lock().unwrap();
        for path in ["config/create.toml", "config/jei.toml", "options.txt"] {
            seen.push((path, staged.join(path).is_file()));
        }
        std::fs::remove_file(instance.join("config/create.toml")).unwrap();
        Ok(())
    };

    plan.install(&downloader, &progress, before_swap)
        .await
        .unwrap();

    assert_eq!(
        seen.into_inner().unwrap(),
        [
            ("config/create.toml", false),
            ("config/jei.toml", true),
            ("options.txt", false),
        ]
    );
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("config/create.toml"), b"pack settings");
    assert_eq!(read("config/jei.toml"), b"new jei settings");
    assert_eq!(read("options.txt"), b"my options");
    let snapshot = progress.snapshot();
    assert_eq!(snapshot.done, snapshot.total);
    assert!(nothing_under_way(&instance));
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn update_that_cannot_finish_its_downloads_leaves_the_installed_release_as_it_was() {
    let instance = scratch_dir("pack-update-failed");
    let site = Site::open().await;
    let first = [
        Listed::new(11, "create-6.0.6.jar", b"create mod"),
        Listed::new(12, "jei.jar", b"jei"),
    ];
    let source = publish_pack(&site, "1.21.1", LOADER, &first, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    let installed = record(&instance).await.unwrap().unwrap();

    let files = [
        Listed::new(41, "create-6.0.7.jar", b"newer create"),
        Listed::new(12, "jei.jar", b"jei"),
        Listed {
            served: false,
            ..Listed::new(21, "blocked.jar", b"blocked mod")
        },
    ];
    let overrides: Overrides = &[("config/create.toml", b"new pack settings")];
    let source = next(&site, &files, overrides);
    site.remove("/files/41");

    let failed = install(&instance, &source, &Progress::new()).await;
    assert!(matches!(failed, Err(InstallError::Downloads(names)) if names == ["create-6.0.7.jar"]));
    site.page("/files/41", b"newer create");
    let held = install(&instance, &source, &Progress::new()).await;
    assert!(matches!(held, Err(InstallError::ManualFiles(_))));

    assert_eq!(record(&instance).await.unwrap().unwrap(), installed);
    assert!(installed.intact(&instance).await);
    assert_eq!(
        names(&instance.join("mods")),
        ["create-6.0.6.jar", "jei.jar"]
    );
    assert_eq!(
        std::fs::read(instance.join("config/create.toml")).unwrap(),
        b"pack settings"
    );
    assert!(instance.join("kubejs/startup.js").is_file());
    assert!(instance.join("pack.new/mods/create-6.0.7.jar").is_file());

    std::fs::write(instance.join("pack.new/mods/blocked.jar"), b"blocked mod").unwrap();
    let requests = site.requests().len();
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(
        names(&instance.join("mods")),
        ["blocked.jar", "create-6.0.7.jar", "jei.jar"]
    );
    assert_eq!(site.requests().len(), requests);
    assert_eq!(asked_for(&site, "/files/12"), 1);
    assert!(!instance.join("kubejs/startup.js").exists());
    assert!(nothing_under_way(&instance));
    assert_eq!(record(&instance).await.unwrap().unwrap().version, "1.3.4");
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn update_stopped_before_the_swap_leaves_the_installed_release_as_it_was() {
    let instance = scratch_dir("pack-update-stopped");
    let site = Site::open().await;
    let first = [
        Listed::new(11, "create-6.0.6.jar", b"create mod"),
        Listed::new(12, "jei.jar", b"jei"),
    ];
    let source = publish_pack(&site, "1.21.1", LOADER, &first, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    let installed = record(&instance).await.unwrap().unwrap();

    let files = [
        Listed::new(41, "create-6.0.7.jar", b"newer create"),
        Listed::new(12, "jei.jar", b"jei"),
    ];
    let source = next(&site, &files, OVERRIDES);
    let downloader = Downloader::for_tests();
    let update = plan_release(
        &instance,
        &downloader,
        &source,
        &source.pack(),
        false,
        &Progress::new(),
        false,
        &cache(),
    )
    .await
    .unwrap();
    let stopped = update
        .install(&downloader, &Progress::new(), || {
            Err(InstallError::Cancelled)
        })
        .await;

    assert!(matches!(stopped, Err(InstallError::Cancelled)));
    assert_eq!(record(&instance).await.unwrap().unwrap(), installed);
    assert!(installed.intact(&instance).await);
    assert_eq!(
        names(&instance.join("mods")),
        ["create-6.0.6.jar", "jei.jar"]
    );
    assert!(instance.join("pack.new/mods/create-6.0.7.jar").is_file());

    let requests = site.requests().len();
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(
        names(&instance.join("mods")),
        ["create-6.0.7.jar", "jei.jar"]
    );
    assert_eq!(site.requests().len(), requests);
    assert!(nothing_under_way(&instance));
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn removed_instance_is_gone_with_the_players_files_and_installs_again() {
    let instance = scratch_dir("pack-remove");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::create_dir_all(instance.join("saves/world")).unwrap();
    std::fs::write(instance.join("saves/world/level.dat"), b"a world").unwrap();
    std::fs::write(instance.join("launcher.json"), b"{}").unwrap();
    std::fs::write(instance.join(INSTANCE_FILE), b"the instance").unwrap();

    remove(&instance).await.unwrap();

    assert!(!instance.exists());
    assert_eq!(record(&instance).await.unwrap(), None);
    remove(&instance).await.unwrap();

    install(&instance, &source, &Progress::new()).await.unwrap();
    assert!(instance.join("mods/create.jar").is_file());
    assert!(!instance.join("saves").exists());
    assert_eq!(asked_for(&site, "/files/11"), 2);
    let _ = std::fs::remove_dir_all(&instance);
}

#[cfg(windows)]
#[tokio::test]
async fn instance_that_is_only_removed_in_part_counts_as_not_installed() {
    use std::os::windows::fs::OpenOptionsExt;

    let instance = scratch_dir("pack-remove-held");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(instance.join(INSTANCE_FILE), b"the instance").unwrap();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(instance.join("mods/create.jar"))
        .unwrap();

    let result = remove(&instance).await;

    assert!(matches!(result, Err(InstallError::Remove(_))));
    assert_eq!(record(&instance).await.unwrap(), None);
    assert!(instance.join(SWAP_FILE).is_file());
    assert_eq!(
        std::fs::read(instance.join(INSTANCE_FILE)).unwrap(),
        b"the instance"
    );
    assert!(instance.join("mods/create.jar").is_file());
    assert!(!instance.join("config").exists());

    drop(held);
    remove(&instance).await.unwrap();
    assert!(!instance.exists());
}

#[cfg(windows)]
#[tokio::test]
async fn instance_whose_emptied_folder_cannot_be_deleted_is_removed_all_the_same() {
    use std::os::windows::fs::OpenOptionsExt;

    const OPEN_A_FOLDER: u32 = 0x0200_0000;
    const SHARE_READ_AND_WRITE: u32 = 0x1 | 0x2;

    let instance = scratch_dir("pack-remove-held-folder");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(instance.join(INSTANCE_FILE), b"the instance").unwrap();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ_AND_WRITE)
        .custom_flags(OPEN_A_FOLDER)
        .open(&instance)
        .unwrap();

    remove(&instance).await.unwrap();

    assert!(instance.is_dir());
    assert_eq!(std::fs::read_dir(&instance).unwrap().count(), 0);
    drop(held);
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn install_after_a_removal_that_stopped_halfway_clears_the_old_release_away() {
    let instance = scratch_dir("pack-remove-halfway");
    let site = Site::open().await;
    let first = [
        Listed::new(11, "create-6.0.6.jar", b"create mod"),
        Listed::new(12, "jei.jar", b"jei"),
    ];
    let source = publish_pack(&site, "1.21.1", LOADER, &first, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();

    retire(&instance).await.unwrap();
    std::fs::remove_file(instance.join("mods/jei.jar")).unwrap();
    assert_eq!(record(&instance).await.unwrap(), None);

    let files = [
        Listed::new(41, "create-6.0.7.jar", b"newer create"),
        Listed::new(12, "jei.jar", b"jei"),
    ];
    let overrides: Overrides = &[("config/create.toml", b"new pack settings")];
    let source = next(&site, &files, overrides);
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(
        names(&instance.join("mods")),
        ["create-6.0.7.jar", "jei.jar"]
    );
    assert!(!instance.join("kubejs/startup.js").exists());
    assert!(nothing_under_way(&instance));
    assert_eq!(record(&instance).await.unwrap().unwrap().version, "1.3.4");
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn download_of_a_release_that_was_withdrawn_never_reaches_the_instance() {
    let instance = scratch_dir("pack-update-withdrawn");
    let site = Site::open().await;
    let first = [Listed::new(11, "create.jar", b"create mod")];
    let installed = publish_pack(&site, "1.21.1", LOADER, &first, OVERRIDES);
    install(&instance, &installed, &Progress::new())
        .await
        .unwrap();

    let files = [
        Listed::new(41, "create.jar", b"other mod!"),
        Listed {
            served: false,
            ..Listed::new(21, "blocked.jar", b"blocked mod")
        },
    ];
    let withdrawn = next(&site, &files, OVERRIDES);
    let held = install(&instance, &withdrawn, &Progress::new()).await;
    assert!(matches!(held, Err(InstallError::ManualFiles(_))));
    assert_eq!(
        std::fs::read(instance.join("pack.new/mods/create.jar")).unwrap(),
        b"other mod!"
    );
    std::fs::write(instance.join("mods/blocked.jar"), b"blocked mod").unwrap();

    let zip = zip_of(&manifest_of("1.21.1", LOADER, &first), OVERRIDES);
    publish_zip(&site, &installed, &zip);
    install(&instance, &installed, &Progress::new())
        .await
        .unwrap();

    assert_eq!(names(&instance.join("mods")), ["create.jar"]);
    assert_eq!(
        std::fs::read(instance.join("mods/create.jar")).unwrap(),
        b"create mod"
    );
    assert!(nothing_under_way(&instance));
    assert_eq!(record(&instance).await.unwrap().unwrap().version, "1.3.3");
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn interrupted_swap_leaves_no_record_and_the_next_install_finishes_it() {
    let instance = scratch_dir("pack-swap");
    let site = Site::open().await;
    let first = [
        Listed::new(11, "create-6.0.6.jar", b"create mod"),
        Listed::new(12, "jei.jar", b"jei"),
        Listed::new(15, "dropped.jar", b"dropped"),
    ];
    let source = publish_pack(&site, "1.21.1", LOADER, &first, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(instance.join("kubejs/startup.js"), b"my script").unwrap();

    let files = [
        Listed::new(41, "create-6.0.7.jar", b"newer create"),
        Listed::new(12, "jei.jar", b"jei"),
        Listed::new(16, "added.jar", b"added"),
    ];
    let overrides: Overrides = &[
        ("config/create.toml", b"new pack settings"),
        ("kubejs/startup.js", b"script"),
    ];
    let source = next(&site, &files, overrides);
    std::fs::create_dir_all(instance.join("mods/added.jar/in-the-way")).unwrap();

    let failed = install(&instance, &source, &Progress::new()).await;

    assert!(matches!(failed, Err(InstallError::Disk(_))), "{failed:?}");
    assert_eq!(record(&instance).await.unwrap(), None);
    assert!(instance.join("pack.installing.json").is_file());
    assert!(!instance.join("mods/dropped.jar").exists());
    assert!(instance.join("mods/create-6.0.7.jar").is_file());
    assert!(instance.join("pack.new/mods/added.jar").is_file());

    std::fs::remove_dir_all(instance.join("mods/added.jar")).unwrap();
    install(&instance, &source, &Progress::new()).await.unwrap();

    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(
        names(&instance.join("mods")),
        ["added.jar", "create-6.0.7.jar", "jei.jar"]
    );
    assert_eq!(read("mods/added.jar"), b"added");
    assert_eq!(read("config/create.toml"), b"new pack settings");
    assert_eq!(read("kubejs/startup.js"), b"my script");
    assert_eq!(asked_for(&site, "/files/41"), 1);
    assert_eq!(asked_for(&site, "/files/16"), 1);
    assert_eq!(asked_for(&site, "/files/12"), 1);
    assert!(nothing_under_way(&instance));
    let record = record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.3.4");
    assert!(record.intact(&instance).await);
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn release_that_comes_out_after_an_interrupted_swap_replaces_both_before_it() {
    let instance = scratch_dir("pack-swap-superseded");
    let site = Site::open().await;
    let first = [
        Listed::new(11, "create-6.0.6.jar", b"create mod"),
        Listed::new(12, "jei.jar", b"jei"),
    ];
    let source = publish_pack(&site, "1.21.1", LOADER, &first, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(instance.join("kubejs/startup.js"), b"my script").unwrap();

    let files = [
        Listed::new(41, "create-6.0.7.jar", b"newer create"),
        Listed::new(12, "jei.jar", b"jei"),
        Listed::new(16, "added.jar", b"added"),
    ];
    let source = next(&site, &files, OVERRIDES);
    std::fs::create_dir_all(instance.join("mods/added.jar/in-the-way")).unwrap();
    let failed = install(&instance, &source, &Progress::new()).await;
    assert!(matches!(failed, Err(InstallError::Disk(_))), "{failed:?}");
    std::fs::remove_dir_all(instance.join("mods/added.jar")).unwrap();

    let files = [
        Listed::new(12, "jei.jar", b"jei"),
        Listed::new(17, "other.jar", b"other"),
    ];
    let source = publish_pack(&site, "1.21.1", LOADER, &files, OVERRIDES);
    let source = released_as(source, "1.3.5", 9030000);
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(names(&instance.join("mods")), ["jei.jar", "other.jar"]);
    assert_eq!(
        std::fs::read(instance.join("kubejs/startup.js")).unwrap(),
        b"my script"
    );
    assert_eq!(asked_for(&site, "/files/12"), 1);
    assert!(nothing_under_way(&instance));
    assert_eq!(record(&instance).await.unwrap().unwrap().version, "1.3.5");
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn file_the_player_renamed_is_renamed_back_without_a_download() {
    let instance = scratch_dir("pack-renamed");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    let mods = instance.join("mods");
    std::fs::rename(
        mods.join("optional.jar.disabled"),
        mods.join("optional.jar"),
    )
    .unwrap();
    std::fs::rename(mods.join("create.jar"), mods.join("create.jar.disabled")).unwrap();
    assert!(
        !record(&instance)
            .await
            .unwrap()
            .unwrap()
            .intact(&instance)
            .await
    );

    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);
    assert!(
        record(&instance)
            .await
            .unwrap()
            .unwrap()
            .intact(&instance)
            .await
    );

    let enabled = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed::new(12, "optional.jar", b"optional mod"),
    ];
    let source = next(&site, &enabled, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(names(&mods), ["create.jar", "optional.jar"]);
    assert_eq!(asked_for(&site, "/files/11"), 1);
    assert_eq!(asked_for(&site, "/files/12"), 1);
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn repair_checks_every_hash_and_puts_the_overrides_back() {
    let instance = scratch_dir("pack-repair");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    let installed = record(&instance).await.unwrap().unwrap();

    let write = |path: &str, contents: &[u8]| {
        std::fs::write(instance.join(path), contents).unwrap();
    };
    write("mods/create.jar", b"corrupted!");
    write("mods/my-own-mod.jar", b"the player's");
    write("config/create.toml", b"my settings");
    write("config/my-own.toml", b"mine");
    write("options.txt", b"my options");
    assert!(installed.intact(&instance).await);
    install(&instance, &source, &Progress::new()).await.unwrap();
    assert_eq!(asked_for(&site, "/files/11"), 1);
    std::fs::remove_file(instance.join("resourcepacks/faithful.zip")).unwrap();

    let checked = repair(&instance, &source).await.unwrap();

    let every_file = MODS.len() as u64;
    assert_eq!(
        (checked.files_done, checked.files_total),
        (every_file, every_file),
        "each file of the release is counted once, the damaged and the missing one too"
    );
    assert_eq!(checked.done, checked.total);
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("mods/create.jar"), b"create mod");
    assert_eq!(read("resourcepacks/faithful.zip"), b"textures");
    assert_eq!(read("mods/my-own-mod.jar"), b"the player's");
    assert_eq!(read("config/create.toml"), b"pack settings");
    assert_eq!(read("config/my-own.toml"), b"mine");
    assert_eq!(read("options.txt"), b"my options");
    assert_eq!(asked_for(&site, "/files/11"), 2);
    assert_eq!(asked_for(&site, "/files/13"), 2);
    assert_eq!(asked_for(&site, "/files/14"), 1);
    assert_eq!(record(&instance).await.unwrap().unwrap(), installed);
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn update_and_repair_leave_the_manifest_of_their_release_in_the_game_folder() {
    let instance = scratch_dir("pack-manifest");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    let manifest = instance.join(MANIFEST_FILE);
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped_manifest(&MODS));

    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed::new(41, "added.jar", b"added"),
    ];
    let source = next(&site, &files, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped_manifest(&files));

    std::fs::write(&manifest, b"damaged").unwrap();
    repair(&instance, &source).await.unwrap();
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped_manifest(&files));

    std::fs::remove_file(&manifest).unwrap();
    install(&instance, &source, &Progress::new()).await.unwrap();
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped_manifest(&files));
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn missing_manifest_comes_back_from_the_zip_of_the_installed_release_only() {
    let instance = scratch_dir("pack-manifest-restore");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    let installed = record(&instance).await.unwrap().unwrap();
    let manifest = instance.join(MANIFEST_FILE);

    std::fs::write(&manifest, b"the player's").unwrap();
    restore_manifest(&instance, &installed).await;
    assert_eq!(std::fs::read(&manifest).unwrap(), b"the player's");

    std::fs::remove_file(&manifest).unwrap();
    restore_manifest(&instance, &installed).await;
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped_manifest(&MODS));
    assert_eq!(asked_for(&site, "/pack/pack.zip"), 1);

    std::fs::remove_file(&manifest).unwrap();
    let other = PackRecord {
        version: "1.3.2".into(),
        ..installed.clone()
    };
    restore_manifest(&instance, &other).await;
    assert!(!manifest.exists());

    std::fs::write(instance.join(ZIP_FILE), b"not a zip").unwrap();
    restore_manifest(&instance, &installed).await;
    assert!(!manifest.exists());
    std::fs::remove_file(instance.join(ZIP_FILE)).unwrap();
    restore_manifest(&instance, &installed).await;
    assert!(!manifest.exists());
    assert_eq!(record(&instance).await.unwrap(), Some(installed));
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
    assert_eq!(names(&instance), ["pack.zip"]);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn record_that_names_a_file_outside_the_instance_removes_nothing_there() {
    let root = scratch_dir("pack-record-escape");
    let instance = root.join("instance");
    std::fs::create_dir(&instance).unwrap();
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(root.join("outside.jar"), b"not the launcher's").unwrap();
    std::fs::write(instance.join("launcher.json"), b"{}").unwrap();

    let path = instance.join(RECORD_FILE);
    let mut tampered: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    tampered["files"][0]["path"] = json!("../outside.jar");
    tampered["files"][1]["path"] = json!("launcher.json");
    tampered["overrides"][0]["path"] = json!("../outside.jar");
    tampered["overrides"][1]["path"] = json!("launcher.json");
    std::fs::write(&path, serde_json::to_vec(&tampered).unwrap()).unwrap();

    let source = next(&site, &MODS, &[]);
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert!(root.join("outside.jar").is_file());
    assert!(instance.join("launcher.json").is_file());
    assert!(instance.join("options.txt").is_file());
    assert!(instance.join("servers.dat").is_file());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn release_that_is_not_what_the_app_announced_is_refused() {
    let instance = scratch_dir("pack-mismatch");
    let site = Site::open().await;

    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    site.page("/pack/pack.zip", &archive_of(&[(MANIFEST_ENTRY, b"{}")]));
    let tampered = install(&instance, &source, &Progress::new()).await;
    assert!(matches!(tampered, Err(InstallError::Downloads(names)) if names == [ZIP_FILE]));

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

fn served_from(pack: &mut Pack, served_by: Option<PackFileSource>, project: Option<ProjectSource>) {
    pack.zip.served_by = served_by;
    match project {
        Some(project) => pack.project.as_mut().unwrap().source = project,
        None => pack.project = None,
    }
}

#[tokio::test]
async fn pack_zip_is_asked_for_on_the_hosts_of_its_source_else_of_where_the_pack_comes_from() {
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    let app = || Some(ProjectSource::Other("createrington".into()));
    for (served_by, project, hosts) in [
        (
            Some(PackFileSource::Curseforge),
            Some(ProjectSource::Curseforge),
            Hosts::Curseforge,
        ),
        (Some(PackFileSource::Storage), app(), Hosts::Storage),
        (Some(PackFileSource::Storage), None, Hosts::Storage),
        (
            Some(PackFileSource::Storage),
            Some(ProjectSource::Curseforge),
            Hosts::Storage,
        ),
        (
            Some(PackFileSource::Other("mirror".into())),
            Some(ProjectSource::Curseforge),
            Hosts::Unknown,
        ),
        (None, Some(ProjectSource::Curseforge), Hosts::Curseforge),
        (None, Some(ProjectSource::Modrinth), Hosts::Modrinth),
        (None, app(), Hosts::Storage),
        (
            None,
            Some(ProjectSource::Other("gitea".into())),
            Hosts::Unknown,
        ),
        (None, None, Hosts::Curseforge),
    ] {
        let mut pack = source.pack();
        served_from(&mut pack, served_by.clone(), project.clone());
        assert_eq!(zip_hosts(&pack), hosts, "{served_by:?} {project:?}");
    }
}

#[tokio::test]
async fn pack_zip_of_a_source_this_launcher_does_not_know_is_refused_before_it_is_asked_for() {
    let instance = scratch_dir("pack-zip-hosts");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);

    let unknown = Some(PackFileSource::Other("mirror".into()));
    served_from(&mut source.pack.lock().unwrap(), unknown, None);
    let refused = install(&instance, &source, &Progress::new()).await;
    assert!(matches!(refused, Err(InstallError::Refused(names)) if names == [ZIP_FILE]));
    assert_eq!(asked_for(&site, "/pack/pack.zip"), 0);

    let storage = Some(PackFileSource::Storage);
    served_from(&mut source.pack.lock().unwrap(), storage, None);
    install(&instance, &source, &Progress::new()).await.unwrap();
    assert_eq!(asked_for(&site, "/pack/pack.zip"), 1);
    assert!(instance.join("mods/create.jar").is_file());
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
    let overrides: Overrides = &[("mods/create.jar", b"an override in its place")];
    let source = publish_pack(&site, "1.21.1", LOADER, &files, overrides);

    install(&instance, &source, &Progress::new()).await.unwrap();

    let record = record(&instance).await.unwrap().unwrap();
    assert_eq!(file_ids(&record), [11]);
    assert!(record.overrides.is_empty());
    assert_eq!(
        std::fs::read(instance.join("mods/create.jar")).unwrap(),
        b"create mod"
    );
    let _ = std::fs::remove_dir_all(&instance);
}
