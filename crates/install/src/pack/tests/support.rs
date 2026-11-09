use super::*;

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
pub(crate) fn content_file_of(file: &PackFile) -> ContentFile {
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

pub(crate) fn not_answered() -> ApiError {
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

pub(crate) fn publish_zip(site: &Site, source: &FakeSource, zip: &[u8]) {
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

pub(crate) const LOADER: &str = "neoforge-21.1.249";

pub(crate) fn cache() -> ProjectCache {
    ProjectCache::in_memory().unwrap()
}

pub(crate) async fn install(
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

pub(crate) async fn repair(
    instance: &Path,
    source: &FakeSource,
) -> Result<ProgressSnapshot, InstallError> {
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

pub(crate) fn next(site: &Site, files: &[Listed], overrides: Overrides) -> FakeSource {
    let source = publish_pack(site, "1.21.1", LOADER, files, overrides);
    released_as(source, "1.3.4", 9020000)
}

pub(crate) fn asked_for(site: &Site, page: &str) -> usize {
    let requests = site.requests();
    requests.iter().filter(|request| *request == page).count()
}

pub(crate) fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

pub(crate) fn nothing_under_way(instance: &Path) -> bool {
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

pub(crate) fn shipped_manifest(files: &[Listed]) -> Vec<u8> {
    serde_json::to_vec(&manifest_of("1.21.1", LOADER, files)).unwrap()
}
