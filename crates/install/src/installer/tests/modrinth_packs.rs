use super::*;

#[tokio::test]
async fn pack_file_instance_follows_the_newest_version_on_modrinth_and_keeps_the_players_files() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = pack_file_installer("installer-pack-file-newest", "1.0.0").await;
    publish_versions(
        &site,
        &[
            version(&site, "1.21.1", ASSETS),
            version(&site, "1.19", &[]),
        ],
    );
    let source = pack(&site);
    let instance = installer.instance.folder().to_owned();
    let old = std::fs::read(instance.join("pack.mrpack")).unwrap();
    let iris = mrpack::tests::Shipped {
        path: "mods/iris.jar",
        contents: b"iris mod",
        page: "/pack/iris.jar",
    };
    let files = vec![
        mrpack::tests::file_entry(&site, &mrpack::tests::FILES[0], None),
        mrpack::tests::file_entry(&site, &iris, None),
    ];
    let dependencies = || mrpack::tests::dependencies("1.21.1", Some(("neoforge", "21.1.249")));
    let newer = mrpack::tests::pack_file(
        &mrpack::tests::index_json("1.1.0", dependencies(), files),
        &[("overrides/config/sodium.toml", b"newer settings")],
    );
    site.page("/files/fo.mrpack", &old);
    site.page("/files/fo-new.mrpack", &newer);
    let fabric = pack_version_at(
        &site,
        "fabVers0",
        "fabric",
        "1.21.1",
        "/files/fo-new.mrpack",
        &newer,
    );
    let newest = pack_version_at(
        &site,
        "newVers0",
        "neoforge",
        "1.21.1",
        "/files/fo-new.mrpack",
        &newer,
    );
    let held = pack_version_on_modrinth(&site, "packVers", "neoforge", "1.21.1", &old);
    site.page("/project/1KVo5zza", PACK_PROJECT_ON_MODRINTH.as_bytes());
    site.page(
        "/project/1KVo5zza/version",
        serde_json::to_vec(&json!([fabric, newest, held])).unwrap(),
    );
    site.page("/version/newVers0", serde_json::to_vec(&newest).unwrap());
    site.page("/version/packVers", serde_json::to_vec(&held).unwrap());
    let expected = |action: PackAction, installed: &str, behind: bool| PackState {
        behind,
        ..pack_file_state(action, Some(installed), Some("newVers0"))
    };

    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        pack_file_state(PackAction::Install, None, Some("1.0.0")),
        "the version the instance was made with is installed first"
    );
    installer.modpack().install(&source).await.unwrap();
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("mods/lithium.jar"), b"lithium mod");
    std::fs::write(instance.join("mods/own.jar"), b"the player's own").unwrap();
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, "1.0.0", true),
        "the Fabric version is not for this instance, the NeoForge one is the newer version"
    );
    let requests = site.targets().len();

    installer.modpack().install(&source).await.unwrap();

    assert_eq!(
        site.targets().len(),
        requests,
        "an install asks nobody and keeps the version the instance holds"
    );
    assert_eq!(read("mods/lithium.jar"), b"lithium mod");
    assert_eq!(read("pack.mrpack"), old);

    installer.modpack().install_newest(&source).await.unwrap();

    assert_eq!(read("mods/iris.jar"), b"iris mod");
    assert_eq!(read("mods/sodium.jar"), b"sodium mod");
    assert_eq!(read("mods/own.jar"), b"the player's own");
    assert_eq!(read("config/sodium.toml"), b"newer settings");
    assert_eq!(read("options.txt"), b"pack options");
    assert!(!instance.join("mods/lithium.jar").exists());
    assert!(!instance.join("resourcepacks/faithful.zip").exists());
    assert_eq!(
        read("pack.mrpack"),
        newer,
        "the pack file is the newest version's"
    );
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.1.0");
    assert!(!record.kept);
    let held_now = |id: &str| Origin::Modrinth {
        project_id: Some("1KVo5zza".into()),
        version_id: Some(id.into()),
    };
    let found = installer
        .shared
        .instances
        .find(&installer.instance.id)
        .await
        .unwrap();
    assert_eq!(found.origin, held_now("newVers0"));
    let listed = installer
        .versions()
        .pack_versions(&source, ContentPage::default())
        .await
        .unwrap();
    assert_eq!(
        listed.held.as_deref(),
        Some("newVers0"),
        "the list marks the version the instance holds now, not the one its installer was made with"
    );
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, "1.1.0", false)
    );
    let history = installer.shared.history.entries().await.unwrap();
    assert_eq!(history[0].item.action, DownloadAction::Update);
    assert_eq!(history[0].item.file, "fo-new.mrpack");

    installer
        .modpack()
        .install_release(&source, "packVers")
        .await
        .unwrap();

    assert_eq!(read("mods/lithium.jar"), b"lithium mod");
    assert!(!instance.join("mods/iris.jar").exists());
    assert_eq!(read("mods/own.jar"), b"the player's own");
    assert_eq!(read("pack.mrpack"), old);
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.0.0");
    assert!(record.kept, "a version picked over the newest is kept");
    let found = installer
        .shared
        .instances
        .find(&installer.instance.id)
        .await
        .unwrap();
    assert_eq!(found.origin, held_now("packVers"));
    let listed = installer
        .versions()
        .pack_versions(&source, ContentPage::default())
        .await
        .unwrap();
    assert_eq!(listed.held.as_deref(), Some("packVers"));
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, "1.0.0", true)
    );
    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();
    assert!(
        !site
            .targets()
            .split_off(requests)
            .contains(&"/files/fo-new.mrpack".to_owned()),
        "a kept release is not updated"
    );
    assert_eq!(
        pack::record(&instance).await.unwrap().unwrap().version,
        "1.0.0"
    );

    installer.modpack().install_newest(&source).await.unwrap();

    let record = pack::record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.1.0");
    assert!(!record.kept);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        expected(PackAction::Play, "1.1.0", false)
    );
    assert!(matches!(
        installer
            .modpack()
            .install_release(&source, "notPack0")
            .await,
        Err(InstallError::ContentNotFound(ProjectSource::Modrinth))
    ));

    let same_files = vec![
        mrpack::tests::file_entry(&site, &mrpack::tests::FILES[0], None),
        mrpack::tests::file_entry(&site, &mrpack::tests::FILES[1], None),
    ];
    let same = mrpack::tests::pack_file(
        &mrpack::tests::index_json("1.1.0", dependencies(), same_files),
        &[],
    );
    site.page("/files/fo-same.mrpack", &same);
    let same_version = pack_version_at(
        &site,
        "sameVers",
        "neoforge",
        "1.21.1",
        "/files/fo-same.mrpack",
        &same,
    );
    site.page(
        "/version/sameVers",
        serde_json::to_vec(&same_version).unwrap(),
    );
    installer
        .modpack()
        .install_release(&source, "sameVers")
        .await
        .unwrap();
    assert_eq!(
        read("mods/lithium.jar"),
        b"lithium mod",
        "a swapped pack is installed although it names the same version"
    );
    assert!(!instance.join("mods/iris.jar").exists());
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.1.0");
    assert!(record.kept);
    let found = installer
        .shared
        .instances
        .find(&installer.instance.id)
        .await
        .unwrap();
    assert_eq!(found.origin, held_now("sameVers"));

    site.page("/files/not-a-pack.mrpack", b"not a zip");
    let broken = pack_version_at(
        &site,
        "brokenV0",
        "neoforge",
        "1.21.1",
        "/files/not-a-pack.mrpack",
        b"not a zip",
    );
    site.page("/version/brokenV0", serde_json::to_vec(&broken).unwrap());
    assert!(matches!(
        installer
            .modpack()
            .install_release(&source, "brokenV0")
            .await,
        Err(InstallError::NotAPack)
    ));
    assert_eq!(read("pack.mrpack"), same, "the kept file stays");
    assert!(!instance.join("pack.mrpack.new").exists());
    let found = installer
        .shared
        .instances
        .find(&installer.instance.id)
        .await
        .unwrap();
    assert_eq!(found.origin, held_now("sameVers"));

    let ancient = pack_version_at(
        &site,
        "oldVers0",
        "quilt",
        "1.18.2",
        "/files/fo.mrpack",
        &old,
    );
    site.page("/version/oldVers0", serde_json::to_vec(&ancient).unwrap());
    assert!(matches!(
        installer
            .modpack()
            .install_release(&source, "oldVers0")
            .await,
        Err(InstallError::PackUnfit)
    ));
    site.page("/version/fabVers0", serde_json::to_vec(&fabric).unwrap());
    assert!(matches!(
        installer
            .modpack()
            .install_release(&source, "fabVers0")
            .await,
        Err(InstallError::PackForAnotherGame)
    ));
    assert_eq!(read("pack.mrpack"), same);

    std::fs::write(instance.join("pack.mrpack.new"), &newer).unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(
        read("pack.mrpack"),
        newer,
        "a file left by an earlier run is taken"
    );
    assert!(!instance.join("pack.mrpack.new").exists());
    assert_eq!(read("mods/iris.jar"), b"iris mod");
    assert!(!instance.join("mods/lithium.jar").exists());
    assert_eq!(
        asked(&source),
        0,
        "the app is not asked about a Modrinth pack"
    );
}

#[tokio::test]
async fn pack_swap_stops_before_the_rename_when_the_instance_file_cannot_be_read() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = pack_file_installer("installer-pack-file-unreadable-instance", "1.0.0").await;
    let instance = installer.instance.folder().to_owned();
    let kept = instance.join("pack.mrpack");
    let old = std::fs::read(&kept).unwrap();
    let files = vec![mrpack::tests::file_entry(
        &site,
        &mrpack::tests::FILES[0],
        None,
    )];
    let dependencies = mrpack::tests::dependencies("1.21.1", Some(("neoforge", "21.1.249")));
    let newer = mrpack::tests::pack_file(
        &mrpack::tests::index_json("1.1.0", dependencies, files),
        &[],
    );
    site.page("/files/fo-new.mrpack", &newer);
    let newest = pack_version_at(
        &site,
        "newVers0",
        "neoforge",
        "1.21.1",
        "/files/fo-new.mrpack",
        &newer,
    );
    site.page("/version/newVers0", serde_json::to_vec(&newest).unwrap());
    let file = installer
        .shared
        .sites
        .modrinth
        .file("newVers0")
        .await
        .unwrap();
    let instance_file = instance.join("instance.json");
    let written = std::fs::read(&instance_file).unwrap();
    std::fs::remove_file(&instance_file).unwrap();
    std::fs::create_dir(&instance_file).unwrap();

    let refused = installer.versions().fetch_pack_file(&file).await;

    assert!(matches!(refused, Err(InstallError::Disk(_))), "{refused:?}");
    assert_eq!(
        std::fs::read(&kept).unwrap(),
        old,
        "the kept pack file stays"
    );
    assert!(
        !pack::incoming_pack_file(&kept).exists(),
        "the downloaded file is not left for the next run to take"
    );

    std::fs::remove_dir(&instance_file).unwrap();
    std::fs::write(&instance_file, &written).unwrap();
    installer.versions().fetch_pack_file(&file).await.unwrap();

    assert_eq!(std::fs::read(&kept).unwrap(), newer);
    let found = installer
        .shared
        .instances
        .find(&installer.instance.id)
        .await
        .unwrap();
    assert_eq!(found.origin.pack_version_id(), Some("newVers0"));
}

#[tokio::test]
async fn packs_are_searched_within_the_fit_and_a_version_becomes_an_instance_from_its_downloaded_file(
) {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-add-pack").await;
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
    let old = pack_version_on_modrinth(&site, "oldVers0", "quilt", "1.18.2", &pack);
    let fabric = pack_version_on_modrinth(&site, "fabVers0", "fabric", "1.19", &pack);
    site.page("/search", PACK_SEARCH_ON_MODRINTH.as_bytes());
    site.page("/project/1KVo5zza", PACK_PROJECT_ON_MODRINTH.as_bytes());
    site.page(
        "/project/1KVo5zza/version",
        serde_json::to_vec(&json!([fitting, old, fabric])).unwrap(),
    );
    site.page("/version/packVers", serde_json::to_vec(&fitting).unwrap());
    site.page("/version/oldVers0", serde_json::to_vec(&old).unwrap());
    let modrinth = Modrinth::at(&site.url("")).unwrap();

    let found = installers
        .catalog()
        .search_packs(
            &modrinth,
            "fab",
            ContentFilters::default(),
            ContentPage::default(),
        )
        .await
        .unwrap();

    assert_eq!(found.projects.len(), 1, "the mod is not a pack");
    assert_eq!(found.projects[0].hit.project.id, "1KVo5zza");
    assert_eq!(found.projects[0].hit.project.kind, ContentKind::Modpack);
    assert_eq!(found.projects[0].instance, None);
    assert_eq!(found.pagination.total, 2);
    let searches = || {
        site.targets()
            .iter()
            .filter(|page| page.starts_with("/search?"))
            .count()
    };
    assert_eq!(searches(), 1);
    assert_eq!(
        installers
            .catalog()
            .count_packs(&modrinth, "", ContentFilters::default())
            .await
            .unwrap(),
        2
    );
    assert_eq!(searches(), 2);

    let details = installers
        .catalog()
        .pack_details(&modrinth, "1KVo5zza")
        .await
        .unwrap();
    assert_eq!(details.project.kind, ContentKind::Modpack);
    assert_eq!(details.project.name.trim(), "FO on Modrinth");
    site.page(
        "/project/AANobbMI",
        PACK_PROJECT_ON_MODRINTH
            .replace("1KVo5zza", "AANobbMI")
            .replace("\"modpack\"", "\"mod\"")
            .as_bytes(),
    );
    assert!(matches!(
        installers
            .catalog()
            .pack_details(&modrinth, "AANobbMI")
            .await,
        Err(InstallError::ContentNotFound(ProjectSource::Modrinth))
    ));

    let versions = installers
        .catalog()
        .pack_versions(&modrinth, "1KVo5zza", ContentPage::default())
        .await
        .unwrap();
    assert_eq!(versions.files.len(), 3);
    assert_eq!(versions.files[0].file.id, "packVers");
    assert!(versions.files[0].fits);
    assert_eq!(versions.files[1].file.id, "oldVers0");
    assert!(!versions.files[1].fits, "Quilt on 1.18.2 is not installed");
    assert!(versions.files[2].fits);
    assert_eq!(versions.held, None);

    let newest = |loader, version: Option<&str>| {
        installers
            .catalog()
            .pack_newest(&modrinth, "1KVo5zza", loader, version.map(str::to_owned))
    };
    assert_eq!(newest(None, None).await.unwrap().id, "packVers");
    assert_eq!(
        newest(Some(ContentLoader::Fabric), None).await.unwrap().id,
        "fabVers0"
    );
    assert_eq!(newest(None, Some("1.19")).await.unwrap().id, "fabVers0");
    assert!(matches!(
        newest(Some(ContentLoader::Fabric), Some("1.21.1")).await,
        Err(InstallError::PackUnfit)
    ));
    assert!(matches!(
        newest(Some(ContentLoader::Quilt), None).await,
        Err(InstallError::PackUnfit)
    ));

    assert!(matches!(
        installers
            .catalog()
            .add_pack_version(&modrinth, "oldVers0")
            .await,
        Err(InstallError::PackUnfit)
    ));
    let before = site.targets().len();
    let added = installers
        .catalog()
        .add_pack_version(&modrinth, "packVers")
        .await
        .unwrap();

    assert_eq!(
        added.name, "Fabulously Optimized",
        "named as the listing names the project"
    );
    assert_eq!(
        added.origin,
        Origin::Modrinth {
            project_id: Some("1KVo5zza".into()),
            version_id: Some("packVers".into()),
        }
    );
    assert_eq!(
        added.project.as_ref().map(|project| project.url.as_str()),
        Some("https://modrinth.com/modpack/fabulously-optimized")
    );
    assert_eq!(
        std::fs::read(added.folder().join("pack.mrpack")).unwrap(),
        pack
    );
    assert!(
        !root.join("cache/packs").exists(),
        "the pack file is downloaded straight into the instance"
    );
    let asked: Vec<String> = site.targets().split_off(before);
    assert!(
        asked.iter().any(|page| page == "/files/fo.mrpack"),
        "{asked:?}"
    );
    assert!(
        !asked.iter().any(|page| page.starts_with("/version_file/")),
        "the version is known, the file's hash is not looked up: {asked:?}"
    );

    let found = installers
        .catalog()
        .search_packs(
            &modrinth,
            "fab",
            ContentFilters::default(),
            ContentPage::default(),
        )
        .await
        .unwrap();
    assert_eq!(found.projects[0].instance, Some(added.id.clone()));
    let versions = installers
        .catalog()
        .pack_versions(&modrinth, "1KVo5zza", ContentPage::default())
        .await
        .unwrap();
    assert_eq!(versions.held.as_deref(), Some("packVers"));

    let preview = installers
        .catalog()
        .peek_pack_file(&picked.join("pack.mrpack"))
        .await
        .unwrap();
    assert_eq!(
        preview,
        PackFilePreview {
            site: ProjectSource::Modrinth,
            name: "Fabulously Optimized".into(),
            version: "1.0.0".into(),
            game: ReleaseGame {
                minecraft_version: "1.21.1".into(),
                loader: Some(LoaderKind::NeoForge),
                loader_version: Some("21.1.249".into()),
            },
            files: mrpack::tests::FILES.len(),
        }
    );
    let text = picked.join("notes.txt");
    std::fs::write(&text, b"not a pack").unwrap();
    assert!(matches!(
        installers.catalog().peek_pack_file(&text).await,
        Err(InstallError::NotAPack)
    ));
}
