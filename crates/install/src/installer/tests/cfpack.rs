use super::*;

/// A CurseForge pack zip of `files` as release `version`, as a zip of `pack::tests::publish_pack` lists them, written into `folder` under the name the instance keeps it by.
fn write_pack_zip(folder: &Path, version: &str, files: &[Listed]) -> Vec<u8> {
    let mut manifest = pack::tests::manifest_of("1.21.1", &format!("neoforge-{VERSION}"), files);
    manifest["version"] = json!(version);
    let zip = pack::tests::zip_of(&manifest, OVERRIDES);
    std::fs::create_dir_all(folder).unwrap();
    std::fs::write(folder.join("pack.zip"), &zip).unwrap();
    zip
}

/// The installer of an instance of a CurseForge modpack that is not the app's, with a pack zip of `files` as release `version`, and the app that resolves them.
async fn curseforge_pack_installer(
    test: &str,
    version: &str,
    files: &[Listed],
) -> (Installer, FakeSource, Site, PathBuf) {
    let (installers, site, root, _) = installers(test).await;
    let source = publish_pack(
        &site,
        "1.21.1",
        &format!("neoforge-{VERSION}"),
        files,
        OVERRIDES,
    );
    let origin = Origin::Curseforge {
        project_id: Some("995001".into()),
        file_id: Some("9010443".into()),
    };
    let instance = Instances::new(&root, Channel::Dev)
        .create_pack("Createrington Pack", origin, None)
        .await
        .unwrap();
    write_pack_zip(instance.folder(), version, files);
    (installers.new_for(&instance), source, site, root)
}

#[tokio::test]
async fn the_newest_version_of_a_pack_is_asked_for_once_a_minute_per_game() {
    let (installers, site, root, _) =
        installers_remembering("installer-cf-pack-newest-kept", LATEST_FRESH_FOR).await;
    let source = publish_pack(
        &site,
        "1.21.1",
        &format!("neoforge-{VERSION}"),
        &MODS,
        OVERRIDES,
    );
    let origin = Origin::Curseforge {
        project_id: Some("995001".into()),
        file_id: Some("9010443".into()),
    };
    let instance = Instances::new(&root, Channel::Dev)
        .create_pack("Createrington Pack", origin, None)
        .await
        .unwrap();
    let zip = write_pack_zip(instance.folder(), "2.0.0", &MODS);
    let installer = installers.new_for(&instance);
    site.page("/packs/old.zip", &zip);
    *source.versions.lock().unwrap() = vec![PackFile {
        project_id: 995001,
        file_id: 9_010_443,
        file_name: "pack-2.0.0.zip".into(),
        size: zip.len() as u64,
        sha1: Sha1::of(&zip).to_string(),
        folder: PackFolder::Mods,
        source: Some(PackFileSource::Curseforge),
        url: Some(site.url("/packs/old.zip")),
        page_url: None,
        project: None,
    }];
    let game = GameVersion::parse("1.21.1", Some(&format!("neoforge-{VERSION}"))).unwrap();
    let asked = || source.asked.load(std::sync::atomic::Ordering::SeqCst);

    let versions = installers
        .of(&instance)
        .versions()
        .pack_versions(&source, ContentPage::default())
        .await
        .unwrap();
    assert_eq!(versions.newest.as_deref(), Some("9010443"));
    assert_eq!(asked(), 1, "the first page names the newest version itself");
    let newest = installer
        .versions()
        .newest_pack_version(&source, &game)
        .await
        .unwrap();
    assert_eq!(newest.map(|file| file.id), Some("9010443".to_owned()));
    assert_eq!(asked(), 1, "what the page said is kept for the next check");

    let other_game = GameVersion::parse("1.20.1", Some(&format!("neoforge-{VERSION}"))).unwrap();
    source.slow.store(true, std::sync::atomic::Ordering::SeqCst);
    let (first, second) = tokio::join!(
        installer
            .versions()
            .newest_pack_version(&source, &other_game),
        installer
            .versions()
            .newest_pack_version(&source, &other_game)
    );
    source
        .slow
        .store(false, std::sync::atomic::Ordering::SeqCst);
    assert_eq!(first.unwrap(), None, "nothing fits the other game");
    assert_eq!(second.unwrap(), None);
    assert_eq!(asked(), 2, "two askers at once share one listing");
    installer
        .versions()
        .newest_pack_version(&source, &other_game)
        .await
        .unwrap();
    assert_eq!(asked(), 2, "an answer that nothing fits is kept too");
}

#[tokio::test]
async fn curseforge_pack_instance_follows_the_newest_file_the_app_lists_and_keeps_the_players_files(
) {
    let (installer, source, site, root) =
        curseforge_pack_installer("installer-cf-pack-update", "2.0.0", &MODS).await;
    publish_versions(
        &site,
        &[
            version(&site, "1.21.1", ASSETS),
            version(&site, "1.19", &[]),
        ],
    );
    let folder = installer.instance.folder().to_owned();
    installer.modpack().install(&source).await.unwrap();
    std::fs::write(folder.join("mods/own.jar"), b"the player's own").unwrap();
    let old = std::fs::read(folder.join("pack.zip")).unwrap();
    let fewer = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed {
            folder: PackFolder::Shaderpacks,
            ..Listed::new(14, "shader.zip", b"shader")
        },
    ];
    let newer = write_pack_zip(&root.join("newer"), "2.1.0", &fewer);
    site.page("/packs/old.zip", &old);
    site.page("/packs/newer.zip", &newer);
    let listed = |file_id: u64, name: &str, page: &str, zip: &[u8]| PackFile {
        project_id: 995001,
        file_id,
        file_name: name.to_owned(),
        size: zip.len() as u64,
        sha1: Sha1::of(zip).to_string(),
        folder: PackFolder::Mods,
        source: Some(PackFileSource::Curseforge),
        url: Some(site.url(page)),
        page_url: None,
        project: None,
    };
    *source.versions.lock().unwrap() = vec![
        listed(9_010_500, "pack-2.1.0.zip", "/packs/newer.zip", &newer),
        listed(9_010_443, "pack-2.0.0.zip", "/packs/old.zip", &old),
    ];
    let expected = |action: PackAction, installed: &str, behind: bool| PackState {
        action,
        installed: Some(installed.into()),
        latest: Some("pack-2.1.0.zip".into()),
        kept: false,
        behind,
        game: Some(ReleaseGame {
            minecraft_version: "1.21.1".into(),
            loader: Some(LoaderKind::NeoForge),
            loader_version: Some("21.1.249".into()),
        }),
    };
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, "2.0.0", true)
    );
    let read = |path: &str| std::fs::read(folder.join(path)).unwrap();

    installer.modpack().install(&source).await.unwrap();

    assert_eq!(
        read("pack.zip"),
        old,
        "an install keeps the version the instance holds"
    );
    assert!(folder.join("resourcepacks/faithful.zip").is_file());

    installer.modpack().install_newest(&source).await.unwrap();

    assert_eq!(read("mods/create.jar"), b"create mod");
    assert_eq!(read("shaderpacks/shader.zip"), b"shader");
    assert_eq!(read("mods/own.jar"), b"the player's own");
    assert!(!folder.join("resourcepacks/faithful.zip").exists());
    assert!(!folder.join("mods/optional.jar.disabled").exists());
    assert_eq!(read("pack.zip"), newer, "the zip is the newest file's");
    let record = pack::record(&folder).await.unwrap().unwrap();
    assert_eq!(record.version, "2.1.0");
    assert_eq!(pack::tests::file_ids(&record), [11, 14]);
    let found = installer
        .shared
        .instances
        .find(&installer.instance.id)
        .await
        .unwrap();
    assert_eq!(
        found.origin,
        Origin::Curseforge {
            project_id: Some("995001".into()),
            file_id: Some("9010500".into()),
        }
    );
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, "2.1.0", false)
    );

    installer
        .modpack()
        .install_release(&source, "9010443")
        .await
        .unwrap();

    assert_eq!(read("resourcepacks/faithful.zip"), b"textures");
    assert_eq!(read("mods/own.jar"), b"the player's own");
    let record = pack::record(&folder).await.unwrap().unwrap();
    assert_eq!(record.version, "2.0.0");
    assert!(record.kept);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, "2.0.0", true)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn curseforge_pack_zip_instance_installs_its_files_through_the_app_and_starts() {
    let (installer, source, site, root) =
        curseforge_pack_installer("installer-cf-pack", "2.0.0", &MODS).await;
    let folder = installer.instance.folder().to_owned();
    let expected = |action: PackAction, installed: Option<&str>| PackState {
        action,
        installed: installed.map(str::to_owned),
        latest: Some("2.0.0".into()),
        kept: false,
        behind: false,
        game: Some(ReleaseGame {
            minecraft_version: "1.21.1".into(),
            loader: Some(LoaderKind::NeoForge),
            loader_version: Some("21.1.249".into()),
        }),
    };
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Install, None)
    );
    assert_eq!(asked(&source), 0, "the state needs nobody");

    let outcome = installer.modpack().install(&source).await.unwrap();

    assert_eq!(outcome, InstallOutcome::default());
    let read = |path: &str| std::fs::read(folder.join(path)).unwrap();
    assert_eq!(read("mods/create.jar"), b"create mod");
    assert!(folder.join("mods/optional.jar.disabled").is_file());
    assert_eq!(read("resourcepacks/faithful.zip"), b"textures");
    assert_eq!(read("shaderpacks/shader.zip"), b"shader");
    assert_eq!(read("config/create.toml"), b"pack settings");
    assert!(
        folder.join("manifest.json").is_file(),
        "the pack's menus read the manifest from the game folder"
    );
    assert!(folder.join("pack.zip").is_file(), "the zip stays");
    let record = pack::record(&folder).await.unwrap().unwrap();
    assert_eq!(record.version, "2.0.0");
    assert_eq!(record.zip_file_id, None);
    assert_eq!(record.loader, format!("neoforge-{VERSION}"));
    assert_eq!(pack::tests::file_ids(&record), [11, 12, 13, 14]);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, Some("2.0.0"))
    );
    assert!(
        source.slugs.lock().unwrap().is_empty(),
        "the app's pack endpoints are for its own packs"
    );
    assert_eq!(
        asked(&source),
        2,
        "the files in one question, their projects in another"
    );
    assert!(installer.profile().await.is_ok());

    installer.modpack().install(&source).await.unwrap();
    assert_eq!(asked(&source), 2, "a complete release asks nothing again");
    assert!(site
        .requests()
        .iter()
        .all(|request| !request.contains("/version_files")));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn curseforge_pack_zip_stops_before_a_blocked_file_and_names_its_page_and_folder() {
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed {
            served: false,
            ..Listed::new(21, "blocked.jar", b"blocked mod")
        },
    ];
    let (installer, source, _, root) =
        curseforge_pack_installer("installer-cf-pack-manual", "1.0.0", &files).await;
    let folder = installer.instance.folder().to_owned();

    let held = installer.modpack().install(&source).await;

    let Err(InstallError::ManualFiles(manual)) = &held else {
        panic!("{held:?}");
    };
    assert_eq!(manual.len(), 1);
    assert_eq!(manual[0].name, "blocked.jar");
    assert_eq!(
        manual[0].page_url.as_deref(),
        Some("https://www.curseforge.com/files/21")
    );
    assert_eq!(manual[0].folder, PackFolder::Mods);
    assert!(folder.join("pack.new/mods/create.jar").is_file());
    assert_eq!(pack::record(&folder).await.unwrap(), None);

    std::fs::create_dir_all(folder.join("mods")).unwrap();
    std::fs::write(folder.join("mods/blocked.jar"), b"blocked mod").unwrap();
    installer.modpack().install(&source).await.unwrap();

    assert_eq!(
        std::fs::read(folder.join("mods/create.jar")).unwrap(),
        b"create mod"
    );
    let record = pack::record(&folder).await.unwrap().unwrap();
    assert_eq!(pack::tests::file_ids(&record), [11, 21]);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn curseforge_pack_zip_that_lists_a_file_nobody_places_names_it_and_installs_nothing() {
    let (installers, site, root, _) = installers("installer-cf-pack-gone").await;
    let served = [Listed::new(11, "create.jar", b"create mod")];
    let source = publish_pack(
        &site,
        "1.21.1",
        &format!("neoforge-{VERSION}"),
        &served,
        OVERRIDES,
    );
    let origin = Origin::Curseforge {
        project_id: None,
        file_id: None,
    };
    let instance = Instances::new(&root, Channel::Dev)
        .create_pack("Old Export", origin, None)
        .await
        .unwrap();
    let listed = [
        served[0],
        Listed::new(99, "gone.jar", b"removed from curseforge"),
        Listed {
            required: false,
            ..Listed::new(98, "gone-optional.jar", b"removed too")
        },
    ];
    write_pack_zip(instance.folder(), "1.0.0", &listed);
    let installer = installers.new_for(&instance);

    let refused = installer.modpack().install(&source).await;

    assert!(
        matches!(&refused, Err(InstallError::PackFilesUnresolved(ids)) if ids == &["file 99"]),
        "{refused:?}"
    );
    assert!(!instance.folder().join("mods").exists());
    assert_eq!(pack::record(instance.folder()).await.unwrap(), None);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn file_curseforge_blocks_comes_from_modrinth_when_it_has_the_same_bytes() {
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed {
            served: false,
            ..Listed::new(21, "blocked.jar", b"blocked mod")
        },
    ];
    let (installer, source, site, root) =
        curseforge_pack_installer("installer-cf-pack-mirror", "1.0.0", &files).await;
    let folder = installer.instance.folder().to_owned();
    let sha1 = Sha1::of(b"blocked mod").to_string();
    site.page("/mirror/blocked.jar", b"blocked mod");
    site.page(
        "/version_files",
        format!(
            r#"{{"{sha1}":{{"id":"mirrorV1","project_id":"mirrorP1","name":"Blocked 1.0","version_number":"1.0","version_type":"release","game_versions":["1.21.1"],"loaders":["neoforge"],"files":[{{"hashes":{{"sha1":"{sha1}"}},"url":"{}","filename":"blocked.jar","primary":true,"size":11}}],"dependencies":[]}}}}"#,
            site.url("/mirror/blocked.jar")
        )
        .as_bytes(),
    );
    site.page(
        "/search",
        br#"{"hits":[{"project_id":"mirrorP1","project_type":"mod","slug":"blocked","author":"someone","title":"Blocked","description":"","categories":["neoforge"],"downloads":1,"icon_url":null}],"offset":0,"limit":1,"total_hits":1}"#,
    );

    installer.modpack().install(&source).await.unwrap();

    assert_eq!(
        std::fs::read(folder.join("mods/blocked.jar")).unwrap(),
        b"blocked mod"
    );
    let record = pack::record(&folder).await.unwrap().unwrap();
    let blocked = record
        .files
        .iter()
        .find(|file| file.file_id == Some(21))
        .unwrap();
    assert_eq!(blocked.source, Some(PackFileSource::Modrinth));
    assert!(site
        .requests()
        .iter()
        .any(|request| request.starts_with("/version_files")));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn curseforge_pack_zip_is_imported_as_an_instance_named_by_curseforge_or_by_its_manifest() {
    let (installers, site, root, _) = installers("installer-cf-import").await;
    let picked = root.join("picked");
    let zip = write_pack_zip(&picked, "1.3.3", &MODS);
    let zip_path = picked.join("pack.zip");
    let modrinth = Modrinth::at(&site.url("")).unwrap();
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("995001", "cr-pack", ContentKind::Modpack)
        .file(
            &site,
            "995001",
            "9010443",
            "cr-pack-1.3.3.zip",
            Some(&zip),
            &[],
        );

    let preview = installers
        .catalog()
        .peek_pack_file(&zip_path)
        .await
        .unwrap();
    assert_eq!(
        preview,
        PackFilePreview {
            site: ProjectSource::Curseforge,
            name: "Createrington".into(),
            version: "1.3.3".into(),
            game: ReleaseGame {
                minecraft_version: "1.21.1".into(),
                loader: Some(LoaderKind::NeoForge),
                loader_version: Some("21.1.249".into()),
            },
            files: MODS.len(),
        }
    );

    let imported = installers
        .catalog()
        .import_pack_file(&zip_path, &modrinth, &curseforge)
        .await
        .unwrap();

    assert_eq!(imported.name, "Project cr-pack");
    assert_eq!(
        imported.origin,
        Origin::Curseforge {
            project_id: Some("995001".into()),
            file_id: Some("9010443".into()),
        }
    );
    assert_eq!(
        imported
            .project
            .as_ref()
            .map(|project| project.url.as_str()),
        Some("https://site.example/cr-pack")
    );
    assert_eq!(
        std::fs::read(imported.folder().join("pack.zip")).unwrap(),
        zip
    );
    assert!(zip_path.is_file(), "the picked file is left where it was");
    assert_eq!(
        curseforge.asked(),
        ["identify 1"],
        "the zip is told apart by its hashes alone"
    );

    let unknown = installers
        .catalog()
        .import_pack_file(&zip_path, &modrinth, &no_site())
        .await
        .unwrap();
    assert_eq!(unknown.name, "Createrington");
    assert_eq!(
        unknown.origin,
        Origin::Curseforge {
            project_id: None,
            file_id: None,
        }
    );
    assert_eq!(unknown.project, None);
    let folders = || std::fs::read_dir(root.join("instances")).unwrap().count();
    assert_eq!(folders(), 2);

    let down = FakeContent::new(ProjectSource::Curseforge).down();
    assert!(matches!(
        installers
            .catalog()
            .import_pack_file(&zip_path, &modrinth, &down)
            .await,
        Err(InstallError::ContentSite(_))
    ));
    assert_eq!(folders(), 2, "a refused import makes no instance");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn curseforge_pack_version_is_added_from_its_zip_or_refused_when_its_author_blocks_it() {
    let (installers, site, root, _) = installers("installer-cf-add").await;
    publish_versions(
        &site,
        &[
            version(&site, "1.21.1", ASSETS),
            version(&site, "1.19", &[]),
        ],
    );
    let zip = write_pack_zip(&root.join("published"), "1.3.3", &MODS);
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("995001", "cr-pack", ContentKind::Modpack)
        .file(
            &site,
            "995001",
            "9010443",
            "cr-pack-1.3.3.zip",
            Some(&zip),
            &[],
        )
        .file(&site, "995001", "9010444", "cr-pack-1.3.4.zip", None, &[]);

    let added = installers
        .catalog()
        .add_pack_version(&curseforge, "9010443")
        .await
        .unwrap();

    assert_eq!(added.name, "Project cr-pack");
    assert_eq!(
        added.origin,
        Origin::Curseforge {
            project_id: Some("995001".into()),
            file_id: Some("9010443".into()),
        }
    );
    assert_eq!(std::fs::read(added.folder().join("pack.zip")).unwrap(), zip);
    assert!(!added.folder().join("pack.adding").exists());
    assert_eq!(
        installers
            .of(&added)
            .versions()
            .installed_state()
            .await
            .unwrap()
            .latest,
        Some("1.3.3".into())
    );

    let blocked = installers
        .catalog()
        .add_pack_version(&curseforge, "9010444")
        .await;
    assert!(
        matches!(&blocked, Err(InstallError::ContentManual { name, .. }) if name == "cr-pack-1.3.4.zip"),
        "{blocked:?}"
    );
    assert_eq!(
        std::fs::read_dir(root.join("instances")).unwrap().count(),
        1,
        "a zip the launcher cannot download makes no instance"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn pack_file_of_an_added_version_is_a_run_of_the_new_instance_and_can_be_cancelled() {
    let (installers, site, root, _) = installers("installer-add-pack-run").await;
    publish_versions(
        &site,
        &[
            version(&site, "1.21.1", ASSETS),
            version(&site, "1.19", &[]),
        ],
    );
    let picked = root.join("picked");
    let pack = mrpack::tests::write_pack_file(&site, &picked, "1.0.0");
    site.page("/files/fo.mrpack", &pack);
    let fitting = pack_version_on_modrinth(&site, "packVers", "neoforge", "1.21.1", &pack);
    site.page("/search", PACK_SEARCH_ON_MODRINTH.as_bytes());
    site.page("/project/1KVo5zza", PACK_PROJECT_ON_MODRINTH.as_bytes());
    site.page("/version/packVers", &serde_json::to_vec(&fitting).unwrap());
    let modrinth = Modrinth::at(&site.url("")).unwrap();
    installers
        .catalog()
        .search_packs(
            &modrinth,
            "fab",
            ContentFilters::default(),
            ContentPage::default(),
        )
        .await
        .unwrap();
    let folders = || {
        std::fs::read_dir(root.join("instances"))
            .map(|entries| entries.count())
            .unwrap_or(0)
    };
    let history = || async { installers.history().entries().await.unwrap().len() };

    let before = folders();
    site.hold("/files/fo.mrpack");
    let mut added = Box::pin(installers.catalog().add_pack_version(&modrinth, "packVers"));
    until_during(added.as_mut(), || {
        installers
            .running()
            .first()
            .is_some_and(|run| run.status.progress.total > 0)
    })
    .await;
    let seen = installers.running().remove(0);
    assert!(installers.cancel(&seen.instance));
    site.release("/files/fo.mrpack");
    let result = added.await;

    assert!(matches!(result, Err(InstallError::Cancelled)), "{result:?}");
    assert_eq!(seen.item.kind, DownloadKind::Modpack);
    assert_eq!(seen.item.action, DownloadAction::Install);
    assert_eq!(seen.item.name, "Fabulously Optimized");
    assert_eq!(seen.item.file, "fo.mrpack");
    assert_eq!(seen.more, 0);
    assert_eq!(seen.status.step, Some(Step::Pack));
    assert!(seen.status.cancellable);
    assert_eq!(seen.status.progress.total, pack.len() as u64);
    assert_eq!(folders(), before, "a cancelled add leaves no instance");
    assert!(installers.running().is_empty());
    assert!(!root.join("cache/packs").exists());
    assert_eq!(history().await, 0, "the pack file run is not recorded");

    site.hold("/files/fo.mrpack");
    tokio::select! {
        biased;
        () = until(|| !installers.running().is_empty()) => {}
        _ = installers.catalog().add_pack_version(&modrinth, "packVers") => {
            panic!("the add must still be under way")
        }
    }
    site.release("/files/fo.mrpack");
    assert_eq!(folders(), before + 1, "the abandoned add left its folder");
    let left = std::fs::read_dir(root.join("instances"))
        .unwrap()
        .flatten()
        .map(|entry| entry.path())
        .find(|folder| folder.join("pack.adding").is_file())
        .expect("the abandoned instance is marked");
    let fresh = Installers::with(fresh_shared(
        &root,
        Instances::new(&root, Channel::Dev),
        ProjectCache::in_memory().unwrap(),
    ));
    assert!(
        !left.exists(),
        "the next start removes the abandoned instance"
    );
    assert_eq!(folders(), before);
    assert!(fresh
        .shared
        .instances
        .list()
        .await
        .unwrap()
        .iter()
        .all(|instance| !matches!(instance.origin, Origin::Modrinth { .. })));

    let not_a_pack = b"not a pack";
    site.page("/files/fo.mrpack", not_a_pack);
    let wrong = pack_version_on_modrinth(&site, "notPack0", "neoforge", "1.21.1", not_a_pack);
    site.page("/version/notPack0", &serde_json::to_vec(&wrong).unwrap());
    let result = installers
        .catalog()
        .add_pack_version(&modrinth, "notPack0")
        .await;

    assert!(matches!(result, Err(InstallError::NotAPack)), "{result:?}");
    assert_eq!(
        folders(),
        before,
        "a file that is no pack leaves no instance"
    );
    assert_eq!(history().await, 0);

    site.page("/files/fo.mrpack", &pack);
    let added = installers
        .catalog()
        .add_pack_version(&modrinth, "packVers")
        .await
        .unwrap();

    assert_eq!(folders(), before + 1);
    assert_eq!(
        std::fs::read(added.folder().join("pack.mrpack")).unwrap(),
        pack
    );
    assert!(installers.running().is_empty());
    assert!(!added.folder().join("pack.adding").exists());
    assert_eq!(history().await, 0);
    let _ = std::fs::remove_dir_all(&root);
}
