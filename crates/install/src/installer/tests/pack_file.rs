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

fn pack_file_with_a_world(site: &Site, version: &str, level: &'static [u8]) -> Vec<u8> {
    let datapack = mrpack::tests::Shipped {
        path: "saves/Starter/datapacks/terrain.zip",
        contents: level,
        page: "/pack/terrain.zip",
    };
    let files = vec![
        mrpack::tests::file_entry(site, &mrpack::tests::FILES[0], None),
        mrpack::tests::file_entry(site, &datapack, None),
    ];
    let dependencies = mrpack::tests::dependencies("1.21.1", Some(("neoforge", "21.1.249")));
    mrpack::tests::pack_file(
        &mrpack::tests::index_json(version, dependencies, files),
        &[
            ("overrides/saves/Starter/level.dat", level),
            (
                "overrides/saves/Starter/datapacks/terrain.zip",
                b"not the listed file",
            ),
        ],
    )
}

#[tokio::test]
async fn pack_file_brings_a_world_in_whole_and_then_leaves_it_to_the_player() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = pack_file_installer("installer-pack-file-world", "1.0.0").await;
    let source = pack(&site);
    let instance = installer.instance.folder().to_owned();
    let first = pack_file_with_a_world(&site, "1.0.0", b"pack world");
    std::fs::write(instance.join("pack.mrpack"), first).unwrap();

    installer.modpack().install(&source).await.unwrap();

    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("saves/Starter/level.dat"), b"pack world");
    assert_eq!(read("saves/Starter/datapacks/terrain.zip"), b"pack world");
    let record = pack::record(&instance).await.unwrap().unwrap();
    let paths: Vec<_> = record
        .files
        .iter()
        .map(|file| file.file.path.as_str())
        .collect();
    assert_eq!(paths, ["mods/sodium.jar"]);

    std::fs::write(instance.join("saves/Starter/level.dat"), b"my world").unwrap();
    std::fs::remove_file(instance.join("saves/Starter/datapacks/terrain.zip")).unwrap();
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        pack_file_state(PackAction::Play, Some("1.0.0"), Some("1.0.0"))
    );
    let requests = site.targets().len();
    installer.modpack().repair(&source).await.unwrap();

    assert_eq!(read("saves/Starter/level.dat"), b"my world");
    assert!(!instance
        .join("saves/Starter/datapacks/terrain.zip")
        .exists());
    assert!(!site
        .targets()
        .split_off(requests)
        .contains(&"/pack/terrain.zip".to_owned()));

    let newer = pack_file_with_a_world(&site, "1.1.0", b"newer pack world");
    std::fs::write(instance.join("pack.mrpack"), newer).unwrap();
    installer.modpack().install(&source).await.unwrap();

    assert_eq!(read("saves/Starter/level.dat"), b"my world");
    assert!(!instance
        .join("saves/Starter/datapacks/terrain.zip")
        .exists());
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        pack_file_state(PackAction::Play, Some("1.1.0"), Some("1.1.0"))
    );
    assert!(!instance.join("pack.new").exists());

    std::fs::remove_dir_all(instance.join("saves/Starter")).unwrap();
    installer.modpack().repair(&source).await.unwrap();

    assert_eq!(read("saves/Starter/level.dat"), b"newer pack world");
    assert_eq!(
        read("saves/Starter/datapacks/terrain.zip"),
        b"newer pack world"
    );
}

#[tokio::test]
async fn interrupted_pack_file_install_keeps_the_download_of_a_file_inside_a_world() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = pack_file_installer("installer-pack-file-world-resumed", "1.0.0").await;
    let source = pack(&site);
    let instance = installer.instance.folder().to_owned();
    let first = pack_file_with_a_world(&site, "1.0.0", b"pack world");
    std::fs::write(instance.join("pack.mrpack"), first).unwrap();
    std::fs::create_dir_all(instance.join("mods/sodium.jar")).unwrap();
    std::fs::write(instance.join("mods/sodium.jar/in-the-way.txt"), b"mine").unwrap();

    let failed = installer.modpack().install(&source).await;

    assert!(
        matches!(&failed, Err(InstallError::FolderInTheWay(path)) if path == "mods/sodium.jar"),
        "{failed:?}"
    );
    assert!(!instance.join("saves/Starter").exists());
    assert!(instance
        .join("pack.new/saves/Starter/datapacks/terrain.zip")
        .is_file());

    std::fs::remove_dir_all(instance.join("mods/sodium.jar")).unwrap();
    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();

    assert!(
        site.targets().split_off(requests).is_empty(),
        "what was downloaded before the interruption is not asked for again"
    );
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("saves/Starter/datapacks/terrain.zip"), b"pack world");
    assert_eq!(read("saves/Starter/level.dat"), b"pack world");
    assert_eq!(read("mods/sodium.jar"), b"sodium mod");
    assert!(!instance.join("pack.new").exists());
}
