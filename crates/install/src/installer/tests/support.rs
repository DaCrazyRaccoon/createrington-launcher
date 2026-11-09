use super::*;

pub(crate) const JAVA_BYTES: u64 = 5;
pub(crate) const CLIENT_BYTES: u64 = 58;

/// Sites nobody answers at: a Modrinth on a closed port, and no CurseForge key.
pub(crate) fn test_sites() -> PackSites {
    PackSites {
        modrinth: Arc::new(Modrinth::at("http://127.0.0.1:9/").unwrap()),
        curseforge_key: None,
    }
}

pub(crate) async fn installers(test: &str) -> (Installers, Site, PathBuf, u64) {
    installers_remembering(test, Duration::ZERO).await
}

/// `installers`, remembering the newest release of a pack for `fresh_for` as the launcher does.
pub(crate) async fn installers_remembering(
    test: &str,
    fresh_for: Duration,
) -> (Installers, Site, PathBuf, u64) {
    let root = scratch_dir(test);
    let site = Site::open().await;
    let mojang = publish_runtime(&site, &[("bin/javaw.exe", b"javaw")]);
    publish_versions(&site, &[version(&site, "1.21.1", ASSETS)]);
    let maven = publish(&site, VERSION, "1.21.1", json!([]));
    let loaders = LoaderSources {
        urls: HashMap::from([
            (LoaderKind::Forge, maven.url.clone()),
            (LoaderKind::NeoForge, maven.url),
            (LoaderKind::Fabric, site.url("/meta")),
            (LoaderKind::Quilt, site.url("/quilt-meta")),
        ]),
    };
    let sites = PackSites {
        modrinth: Arc::new(Modrinth::at(&site.url("")).unwrap()),
        curseforge_key: None,
    };
    let installers = Installers::with(Shared {
        layout: Layout::new(&root),
        instances: Instances::new(&root, Channel::Dev),
        downloader: Downloader::for_tests(),
        mojang,
        loaders,
        cache: ProjectCache::in_memory().unwrap(),
        history: DownloadHistory::in_memory().unwrap(),
        holding: AtomicUsize::new(0),
        latest: Latest::new(fresh_for),
        sites,
    });
    (installers, site, root, maven.size + maven.installer)
}

/// What the installers of a later run of the launcher share: the same root and `instances`, `cache` as given, nothing remembered in memory, and Mojang and the loaders at their real addresses.
pub(crate) fn fresh_shared(root: &Path, instances: Instances, cache: ProjectCache) -> Shared {
    Shared {
        layout: Layout::new(root),
        instances,
        downloader: Downloader::for_tests(),
        mojang: Mojang::default(),
        loaders: LoaderSources::default(),
        cache,
        history: DownloadHistory::in_memory().unwrap(),
        holding: AtomicUsize::new(0),
        latest: Latest::new(LATEST_FRESH_FOR),
        sites: test_sites(),
    }
}

/// The slugs the fake app was asked about a release of, in order.
pub(crate) fn asked_latest(source: &FakeSource) -> Vec<String> {
    source.slugs.lock().unwrap().clone()
}

pub(crate) async fn installer(test: &str) -> (Installer, Site, PathBuf, u64) {
    let (installers, site, root, loader_bytes) = installers(test).await;
    let instance = first_instance(&root).await;
    (installers.new_for(&instance), site, root, loader_bytes)
}

/// The installer of an instance without a pack, made for Minecraft `minecraft` with `loader` as a pack manifest names it.
pub(crate) async fn custom_installer(
    test: &str,
    minecraft: &str,
    loader: Option<&str>,
) -> (Installer, Site, PathBuf, u64) {
    let (installers, site, root, loader_bytes) = installers(test).await;
    let instance = Instances::new(&root, Channel::Dev)
        .create_custom("Custom", minecraft, loader)
        .await
        .unwrap();
    (installers.new_for(&instance), site, root, loader_bytes)
}

pub(crate) fn custom_state(action: PackAction, loader: Option<&str>) -> PackState {
    PackState {
        action,
        installed: None,
        latest: None,
        kept: false,
        behind: false,
        game: Some(ReleaseGame::of("1.21.1", loader)),
    }
}

pub(crate) async fn until(condition: impl Fn() -> bool) {
    let waiting = async {
        while !condition() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(30), waiting)
        .await
        .expect("the condition must come true");
}

pub(crate) async fn until_during<F: Future<Output: Debug>>(
    run: Pin<&mut F>,
    condition: impl Fn() -> bool,
) {
    tokio::select! {
        biased;
        () = until(condition) => {}
        result = run => panic!("the run must still go on: {result:?}"),
    }
}

pub(crate) fn game(minecraft: &str, loader: Option<&Loader>) -> GameVersion {
    GameVersion {
        minecraft: minecraft.to_owned(),
        loader: loader.cloned(),
    }
}

pub(crate) fn idle(done: u64, total: u64) -> InstallStatus {
    InstallStatus {
        running: false,
        step: None,
        waiting: None,
        cancellable: false,
        progress: ProgressSnapshot {
            done,
            total,
            ..ProgressSnapshot::default()
        },
    }
}

pub(crate) fn without_files(mut status: InstallStatus) -> InstallStatus {
    status.progress.files_done = 0;
    status.progress.files_total = 0;
    status
}

pub(crate) fn neoforge() -> Loader {
    Loader {
        kind: LoaderKind::NeoForge,
        version: VERSION.into(),
    }
}

pub(crate) const PACK_BYTES: u64 = MODS_BYTES + OVERRIDES_BYTES;

pub(crate) fn pack(site: &Site) -> FakeSource {
    let loader = format!("neoforge-{VERSION}");
    publish_pack(site, "1.21.1", &loader, &MODS, OVERRIDES)
}

/// The pack with these files instead, announced as the release `version`.
pub(crate) fn pack_of(site: &Site, files: &[Listed], version: &str) -> FakeSource {
    let loader = format!("neoforge-{VERSION}");
    let source = publish_pack(site, "1.21.1", &loader, files, OVERRIDES);
    released_as(source, version, 9_010_443 + version.len() as u64)
}

pub(crate) fn asked(source: &FakeSource) -> usize {
    source.asked.load(std::sync::atomic::Ordering::SeqCst)
}

/// A content site that knows nothing, for listings that are not about matching files.
pub(crate) fn no_site() -> FakeContent {
    FakeContent::new(ProjectSource::Modrinth)
}

pub(crate) fn unreachable(source: &FakeSource, unreachable: bool) {
    source
        .unreachable
        .store(unreachable, std::sync::atomic::Ordering::SeqCst);
}

pub(crate) fn instance_file(root: &Path) -> serde_json::Value {
    let file = root.join("instances/dev/instance.json");
    serde_json::from_slice(&std::fs::read(file).unwrap()).unwrap()
}

pub(crate) fn two_releases(site: &Site) -> FakeSource {
    let older = pack(site);
    let zip = set_aside(site, &older);
    let loader = format!("neoforge-{VERSION}");
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed::new(41, "added.jar", b"added"),
    ];
    let newer = publish_pack(site, "1.21.1", &loader, &files, OVERRIDES);
    listed_with(released_as(newer, "1.3.4", 9020000), &older, zip)
}

pub(crate) fn neoforge_game() -> Option<ReleaseGame> {
    Some(ReleaseGame {
        minecraft_version: "1.21.1".into(),
        loader: Some(LoaderKind::NeoForge),
        loader_version: Some("21.1.249".into()),
    })
}

/// The installers of a later run of the launcher: the same folders and cache, nothing remembered in memory.
pub(crate) fn another_run(installers: &Installers, root: &Path) -> Installers {
    Installers::with(fresh_shared(
        root,
        Instances::new(root, Channel::Dev),
        installers.shared.cache.clone(),
    ))
}

/// The installer of an instance of a Modrinth modpack, with a pack file of `mrpack::tests::FILES` for Minecraft 1.21.1 with NeoForge as release `version`.
pub(crate) async fn pack_file_installer(
    test: &str,
    version: &str,
) -> (Installer, Site, PathBuf, u64) {
    let (installers, site, root, loader_bytes) = installers(test).await;
    let origin = Origin::Modrinth {
        project_id: Some("1KVo5zza".into()),
        version_id: Some("packVers".into()),
    };
    let instance = Instances::new(&root, Channel::Dev)
        .create_pack("Fabulously Optimized", origin, None)
        .await
        .unwrap();
    mrpack::tests::write_pack_file(&site, instance.folder(), version);
    (installers.new_for(&instance), site, root, loader_bytes)
}

pub(crate) fn pack_file_state(
    action: PackAction,
    installed: Option<&str>,
    latest: Option<&str>,
) -> PackState {
    PackState {
        action,
        installed: installed.map(str::to_owned),
        latest: latest.map(str::to_owned),
        kept: false,
        behind: action == PackAction::Update,
        game: Some(ReleaseGame {
            minecraft_version: "1.21.1".into(),
            loader: Some(LoaderKind::NeoForge),
            loader_version: Some("21.1.249".into()),
        }),
    }
}

pub(crate) const PACK_PROJECT_ON_MODRINTH: &str = r#"{"id":"1KVo5zza","slug":"fabulously-optimized","project_type":"modpack","title":" FO on Modrinth ","description":"Fast","icon_url":"https://cdn.modrinth.com/data/1KVo5zza/icon.png","categories":[],"gallery":[]}"#;

pub(crate) const PACK_SEARCH_ON_MODRINTH: &str = r#"{"hits":[
        {"project_id":"1KVo5zza","project_type":"modpack","slug":"fabulously-optimized","author":"robotkoer","title":"Fabulously Optimized","description":"Fast","categories":["fabric","optimization"],"downloads":5,"icon_url":null},
        {"project_id":"AANobbMI","project_type":"mod","slug":"sodium","author":"jellysquid3","title":"Sodium","description":"","categories":[],"downloads":1,"icon_url":null}
    ],"offset":0,"limit":20,"total_hits":2}"#;

pub(crate) fn pack_version_on_modrinth(
    site: &Site,
    id: &str,
    loader: &str,
    minecraft: &str,
    pack: &[u8],
) -> serde_json::Value {
    pack_version_at(site, id, loader, minecraft, "/files/fo.mrpack", pack)
}

/// A Modrinth version of the pack project whose file is `pack`, served at `page`.
pub(crate) fn pack_version_at(
    site: &Site,
    id: &str,
    loader: &str,
    minecraft: &str,
    page: &str,
    pack: &[u8],
) -> serde_json::Value {
    let name = page.rsplit('/').next().unwrap();
    json!({
        "game_versions": [minecraft], "loaders": [loader], "id": id, "project_id": "1KVo5zza",
        "name": format!("FO {id}"), "version_number": id, "changelog": null, "date_published": null,
        "downloads": 1, "version_type": "release",
        "files": [{"hashes": {"sha1": Sha1::of(pack).to_string()}, "url": site.url(page), "filename": name, "primary": true, "size": pack.len()}],
        "dependencies": []
    })
}

pub(crate) fn files_in(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut files = Vec::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(next) = folders.pop() {
        for entry in std::fs::read_dir(next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let name = path.strip_prefix(folder).unwrap().to_owned();
                files.push((name, std::fs::read(&path).unwrap()));
            }
        }
    }
    files.sort();
    files
}
