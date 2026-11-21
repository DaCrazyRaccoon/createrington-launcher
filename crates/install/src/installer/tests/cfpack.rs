use super::*;

async fn curseforge_pack_installer(
    test: &str,
    version: &str,
    files: &[Listed],
) -> (Installer, FakeSource, Site, Scratch) {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers(test).await;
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
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers_remembering("installer-cf-pack-newest-kept", LATEST_FRESH_FOR).await;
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
}

#[tokio::test]
async fn curseforge_pack_zip_instance_installs_its_files_through_the_app_and_starts() {
    let (installer, source, site, _root) =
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
        .targets()
        .iter()
        .all(|request| !request.contains("/version_files")));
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
    let (installer, source, _, _root) =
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
}

#[tokio::test]
async fn curseforge_pack_zip_that_lists_a_file_nobody_places_names_it_and_installs_nothing() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-cf-pack-gone").await;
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
    let (installer, source, site, _root) =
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
        .targets()
        .iter()
        .any(|request| request.starts_with("/version_files")));
}
