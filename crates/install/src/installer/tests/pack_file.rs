use super::*;

#[tokio::test]
async fn pack_file_instance_installs_its_release_and_starts_without_asking_anyone() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        loader_bytes,
    } = pack_file_installer("installer-pack-file", "1.0.0").await;
    let source = pack(&site);
    let instance = installer.instance.folder().to_owned();
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        pack_file_state(PackAction::Install, None, Some("1.0.0"))
    );
    assert_eq!(asked(&source), 0);

    let outcome = installer.modpack().install(&source).await.unwrap();

    assert_eq!(outcome, InstallOutcome::default());
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("mods/sodium.jar"), b"sodium mod");
    assert_eq!(read("mods/lithium.jar"), b"lithium mod");
    assert_eq!(read("resourcepacks/faithful.zip"), b"textures");
    assert_eq!(read("config/sodium.toml"), b"client settings");
    assert_eq!(read("options.txt"), b"pack options");
    assert!(!instance.join("server.properties").exists());
    assert!(!instance.join("manifest.json").exists());
    assert!(instance.join("pack.mrpack").is_file());
    let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes + mrpack::tests::FILES_BYTES + 15 + 12;
    assert_eq!(without_files(installer.status()), idle(all, all));
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.0.0");
    assert_eq!(record.zip_file_id, None);
    assert_eq!(record.loader, "neoforge-21.1.249");
    assert!(record.files.iter().all(|file| file.file_id.is_none()));
    assert!(!record.lacks_details());
    let paths: Vec<_> = record
        .files
        .iter()
        .map(|file| file.file.path.as_str())
        .collect();
    assert_eq!(
        paths,
        [
            "mods/sodium.jar",
            "mods/lithium.jar",
            "resourcepacks/faithful.zip"
        ]
    );
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        pack_file_state(PackAction::Play, Some("1.0.0"), Some("1.0.0"))
    );
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Play
    );
    let profile = installer.profile().await.unwrap();
    assert!(profile.values["classpath"].contains("client.jar"));

    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();
    assert!(
        site.targets().split_off(requests).is_empty(),
        "an install of what is installed asks nobody"
    );
    assert_eq!(asked(&source), 0);
    let history = installer.shared.history.entries().await.unwrap();
    assert_eq!(history.len(), 1);
    assert_eq!(history[0].item.file, "Fabulously Optimized-1.0.0.mrpack");
    assert_eq!(history[0].item.kind, DownloadKind::Modpack);
    assert_eq!(history[0].item.action, DownloadAction::Install);
}

#[tokio::test]
async fn newer_pack_file_updates_the_instance_and_keeps_what_the_player_switched_off() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = pack_file_installer("installer-pack-file-update", "1.0.0").await;
    let source = pack(&site);
    let instance = installer.instance.folder().to_owned();
    installer.modpack().install(&source).await.unwrap();
    std::fs::rename(
        instance.join("mods/sodium.jar"),
        instance.join("mods/sodium.jar.disabled"),
    )
    .unwrap();
    std::fs::write(instance.join("options.txt"), b"my options").unwrap();
    std::fs::write(instance.join("mods/own.jar"), b"the player's own").unwrap();

    installer.modpack().install(&source).await.unwrap();
    assert!(instance.join("mods/sodium.jar.disabled").is_file());
    assert!(!instance.join("mods/sodium.jar").exists());
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert!(record
        .files
        .iter()
        .any(|file| file.file.path == "mods/sodium.jar.disabled"));

    let iris = mrpack::tests::Shipped {
        path: "mods/iris.jar",
        contents: b"iris mod",
        page: "/pack/iris.jar",
    };
    let sodium_two = mrpack::tests::Shipped {
        path: "mods/sodium.jar",
        contents: b"sodium mod two",
        page: "/pack/sodium-two.jar",
    };
    let files = vec![
        mrpack::tests::file_entry(&site, &sodium_two, None),
        mrpack::tests::file_entry(&site, &iris, None),
    ];
    let dependencies = mrpack::tests::dependencies("1.21.1", Some(("neoforge", "21.1.249")));
    let index = mrpack::tests::index_json("1.1.0", dependencies, files);
    let newer = mrpack::tests::pack_file(
        &index,
        &[("overrides/config/sodium.toml", b"newer settings")],
    );
    std::fs::write(instance.join("pack.mrpack"), newer).unwrap();
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        pack_file_state(PackAction::Update, Some("1.0.0"), Some("1.1.0"))
    );

    installer.modpack().install(&source).await.unwrap();

    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("mods/iris.jar"), b"iris mod");
    assert_eq!(
        read("mods/sodium.jar.disabled"),
        b"sodium mod two",
        "the changed file stays switched off"
    );
    assert!(!instance.join("mods/sodium.jar").exists());
    assert_eq!(read("mods/own.jar"), b"the player's own");
    assert_eq!(read("config/sodium.toml"), b"newer settings");
    assert_eq!(read("options.txt"), b"my options");
    assert!(!instance.join("mods/lithium.jar").exists());
    assert!(!instance.join("resourcepacks/faithful.zip").exists());
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.1.0");
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        pack_file_state(PackAction::Play, Some("1.1.0"), Some("1.1.0"))
    );
    let history = installer.shared.history.entries().await.unwrap();
    assert_eq!(history[0].item.action, DownloadAction::Update);
    assert_eq!(history[0].item.file, "Fabulously Optimized-1.1.0.mrpack");

    std::fs::remove_file(instance.join("mods/iris.jar")).unwrap();
    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(read("mods/iris.jar"), b"iris mod");
    let asked_for: Vec<_> = site.targets().split_off(requests);
    assert_eq!(
        asked_for,
        ["/pack/iris.jar"],
        "the switched-off file is not asked for again"
    );

    installer.modpack().repair(&source).await.unwrap();
    assert_eq!(read("mods/sodium.jar"), b"sodium mod two");
    assert!(!instance.join("mods/sodium.jar.disabled").exists());
    assert_eq!(asked(&source), 0);

    let index = mrpack::read_index(&instance.join(mrpack::PACK_FILE))
        .await
        .unwrap();
    let listing = mrpack::listing(
        &instance.join(mrpack::PACK_FILE),
        index,
        &installer.shared.downloader,
    )
    .await
    .unwrap();
    let every_file = listing.files.len() as u64;
    let progress = Progress::new();
    crate::plan::plan_listed(&instance, listing, Some(&progress))
        .await
        .unwrap();
    let checked = progress.snapshot();
    assert_eq!(
        (checked.files_done, checked.files_total),
        (every_file, every_file)
    );
    assert_eq!(every_file, 2);
}

#[tokio::test]
async fn pack_file_with_a_wrong_hash_fails_with_the_file_named() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = pack_file_installer("installer-pack-file-mismatch", "1.0.0").await;
    let source = pack(&site);
    site.page("/pack/lithium.jar", b"not the lithium the index names");

    let failed = installer.modpack().install(&source).await;

    assert!(
        matches!(&failed, Err(InstallError::Downloads(names)) if names == &["lithium.jar"]),
        "{failed:?}"
    );
    let instance = installer.instance.folder();
    assert_eq!(pack::record(instance).await.unwrap(), None);
    assert!(!instance.join("mods/lithium.jar").exists());
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Install
    );
}

#[tokio::test]
async fn pack_file_that_is_gone_is_reported_unless_its_release_is_installed() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = pack_file_installer("installer-pack-file-gone", "1.0.0").await;
    let source = pack(&site);
    let instance = installer.instance.folder().to_owned();
    let kept = std::fs::read(instance.join("pack.mrpack")).unwrap();
    std::fs::remove_file(instance.join("pack.mrpack")).unwrap();

    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::PackFileGone)
    ));
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        PackState {
            action: PackAction::Install,
            installed: None,
            latest: None,
            kept: false,
            behind: false,
            game: None,
        }
    );
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NotInstalled)
    ));

    std::fs::write(instance.join("pack.mrpack"), kept).unwrap();
    installer.modpack().install(&source).await.unwrap();
    std::fs::remove_file(instance.join("pack.mrpack")).unwrap();

    installer.modpack().install(&source).await.unwrap();

    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        pack_file_state(PackAction::Play, Some("1.0.0"), None)
    );
    assert!(installer.profile().await.is_ok());
    std::fs::remove_file(instance.join("mods/lithium.jar")).unwrap();
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::PackFileGone)
    ));
    assert!(matches!(
        installer.modpack().repair(&source).await,
        Err(InstallError::PackFileGone)
    ));
}

#[tokio::test]
async fn pack_file_with_fabric_installs_the_loader_and_starts_through_knot() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-pack-file-fabric").await;
    fabric::tests::publish(&site, "0.16.5", "1.21.1");
    let origin = Origin::Modrinth {
        project_id: None,
        version_id: None,
    };
    let instance = Instances::new(&root, Channel::Dev)
        .create_pack("Fabric Pack", origin, None)
        .await
        .unwrap();
    let files = vec![mrpack::tests::file_entry(
        &site,
        &mrpack::tests::FILES[0],
        Some(json!({ "client": "optional", "server": "unsupported" })),
    )];
    let dependencies = mrpack::tests::dependencies("1.21.1", Some(("fabric-loader", "0.16.5")));
    let index = mrpack::tests::index_json("2.0.0", dependencies, files);
    std::fs::write(
        instance.folder().join("pack.mrpack"),
        mrpack::tests::pack_file(&index, &[]),
    )
    .unwrap();
    let installer = installers.new_for(&instance);
    let source = pack(&site);

    installer.modpack().install(&source).await.unwrap();

    assert!(instance.folder().join("mods/sodium.jar").is_file());
    let state = installer.versions().installed_state().await.unwrap();
    assert_eq!(state.action, PackAction::Play);
    assert_eq!(state.game.unwrap().loader, Some(LoaderKind::Fabric));
    let profile = installer.profile().await.unwrap();
    assert_eq!(
        profile.main_class,
        "net.fabricmc.loader.impl.launch.knot.KnotClient"
    );
    assert_eq!(asked(&source), 0);
}

#[tokio::test]
async fn pack_file_instance_lists_its_files_as_the_packs_and_switches_them_without_a_choice() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = pack_file_installer("installer-pack-file-contents", "1.0.0").await;
    let source = pack(&site);
    let instance = installer.instance.folder().to_owned();
    installer.modpack().install(&source).await.unwrap();
    std::fs::write(instance.join("mods/own.jar"), b"the player's own").unwrap();

    let contents = installer
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();

    let origins: Vec<_> = contents
        .items
        .iter()
        .map(|item| (item.entry.path.as_str(), item.entry.origin.clone()))
        .collect();
    let of_pack = ContentOrigin::Pack {
        file_id: None,
        project_id: None,
        source: None,
        replaced_by: None,
        matched: None,
    };
    assert_eq!(
        origins,
        [
            ("mods/lithium.jar", of_pack.clone()),
            ("mods/own.jar", ContentOrigin::ByHand),
            ("mods/sodium.jar", of_pack.clone()),
            ("resourcepacks/faithful.zip", of_pack),
        ]
    );
    assert!(!contents.stale);
    assert_eq!(asked(&source), 0, "the app is not asked to place the files");

    installer
        .manage()
        .content_switch("mods/lithium.jar", false)
        .await
        .unwrap();
    assert!(instance.join("mods/lithium.jar.disabled").is_file());
    assert!(!instance.join("added.json").exists());
    installer.modpack().install(&source).await.unwrap();
    assert!(instance.join("mods/lithium.jar.disabled").is_file());

    let refused = installer
        .manage()
        .content_remove(&["mods/sodium.jar".to_owned()])
        .await;
    assert!(
        matches!(&refused, Err(InstallError::PackFile(name)) if name == "sodium.jar"),
        "{refused:?}"
    );
    assert!(instance.join("mods/sodium.jar").is_file());
    installer
        .manage()
        .content_remove(&["mods/own.jar".to_owned()])
        .await
        .unwrap();
    assert!(!instance.join("mods/own.jar").exists());
}

const PACK_VERSION_ON_MODRINTH: &str = r#"{"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"packVers","project_id":"1KVo5zza","name":"FO 1.0.0","version_number":"1.0.0","changelog":null,"date_published":null,"downloads":1,"version_type":"release","files":[],"dependencies":[]}"#;

#[tokio::test]
async fn pack_file_is_imported_as_an_instance_named_by_modrinth_or_by_its_index() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-import").await;
    let picked = root.join("picked");
    let known = mrpack::tests::write_pack_file(&site, &picked, "1.0.0");
    let known_path = picked.join("pack.mrpack");
    let sha1 = Sha1::of(&known).to_string();
    site.page(
        &format!("/version_file/{sha1}?algorithm=sha1"),
        PACK_VERSION_ON_MODRINTH.as_bytes(),
    );
    site.page("/project/1KVo5zza", PACK_PROJECT_ON_MODRINTH.as_bytes());
    let modrinth = Modrinth::at(&site.url("")).unwrap();

    let imported = installers
        .catalog()
        .import_pack_file(&known_path, &modrinth, &no_site())
        .await
        .unwrap();

    assert_eq!(imported.name, "FO on Modrinth");
    assert_eq!(
        imported.origin,
        Origin::Modrinth {
            project_id: Some("1KVo5zza".into()),
            version_id: Some("packVers".into()),
        }
    );
    assert_eq!(
        imported.project,
        Some(InstanceProject {
            name: "FO on Modrinth".into(),
            summary: Some("Fast".into()),
            icon_url: Some("https://cdn.modrinth.com/data/1KVo5zza/icon.png".into()),
            url: "https://modrinth.com/modpack/fabulously-optimized".into(),
        })
    );
    assert_eq!(imported.folder(), root.join("instances/FO on Modrinth"));
    assert_eq!(
        std::fs::read(imported.folder().join("pack.mrpack")).unwrap(),
        known
    );
    assert!(known_path.is_file(), "the picked file is left where it was");
    let installer = installers.of(&imported);
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        pack_file_state(PackAction::Install, None, Some("1.0.0"))
    );

    let own = mrpack::tests::pack_file(
        &mrpack::tests::index_json("0.1", mrpack::tests::dependencies("1.21.1", None), vec![]),
        &[],
    );
    let own_path = picked.join("own.mrpack");
    std::fs::write(&own_path, own).unwrap();
    let unknown = installers
        .catalog()
        .import_pack_file(&own_path, &modrinth, &no_site())
        .await
        .unwrap();
    assert_eq!(unknown.name, "Fabulously Optimized");
    assert_eq!(
        unknown.origin,
        Origin::Modrinth {
            project_id: None,
            version_id: None,
        }
    );
    assert_eq!(unknown.project, None);
    assert_eq!(
        unknown.folder(),
        root.join("instances/Fabulously Optimized")
    );

    let folders = || std::fs::read_dir(root.join("instances")).unwrap().count();
    assert_eq!(folders(), 2);
    let text = picked.join("notes.txt");
    std::fs::write(&text, b"not a pack").unwrap();
    assert!(matches!(
        installers
            .catalog()
            .import_pack_file(&text, &modrinth, &no_site())
            .await,
        Err(InstallError::NotAPack)
    ));
    let unsafe_loader = mrpack::tests::pack_file(
        &mrpack::tests::index_json(
            "1",
            mrpack::tests::dependencies("1.21.1", Some(("quilt-loader", "../0.29.2"))),
            vec![],
        ),
        &[],
    );
    let unsafe_path = picked.join("unsafe.mrpack");
    std::fs::write(&unsafe_path, unsafe_loader).unwrap();
    assert!(matches!(
        installers
            .catalog().import_pack_file(&unsafe_path, &modrinth, &no_site())
            .await,
        Err(InstallError::UnsupportedLoader(id)) if id == "quilt-../0.29.2"
    ));
    let unreachable = Modrinth::at("http://127.0.0.1:1").unwrap();
    assert!(matches!(
        installers
            .catalog()
            .import_pack_file(&known_path, &unreachable, &no_site())
            .await,
        Err(InstallError::ContentSite(_))
    ));
    assert_eq!(folders(), 2, "a refused import makes no instance");
}
