use super::*;

struct NewerVersion {
    installer: Installer,
    site: Site,
    source: FakeSource,
    instance: PathBuf,
    old: Vec<u8>,
    newer: Vec<u8>,
    fabric: serde_json::Value,
    _root: Scratch,
}

async fn pack_file_instance_with_a_newer_version(test: &str) -> NewerVersion {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = pack_file_installer(test, "1.0.0").await;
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
    NewerVersion {
        installer,
        site,
        source,
        instance,
        old,
        newer,
        fabric,
        _root: root,
    }
}

fn expected(action: PackAction, installed: &str, behind: bool) -> PackState {
    PackState {
        behind,
        ..pack_file_state(action, Some(installed), Some("newVers0"))
    }
}

fn held_now(id: &str) -> Origin {
    Origin::Modrinth {
        project_id: Some("1KVo5zza".into()),
        version_id: Some(id.into()),
    }
}

async fn install_as_made_and_add_a_file(setup: &NewerVersion) {
    setup
        .installer
        .modpack()
        .install(&setup.source)
        .await
        .unwrap();
    std::fs::write(setup.instance.join("mods/own.jar"), b"the player's own").unwrap();
}

async fn install_the_newest(setup: &NewerVersion) {
    install_as_made_and_add_a_file(setup).await;
    let installer = &setup.installer;
    installer
        .modpack()
        .install_newest(&setup.source)
        .await
        .unwrap();
}

async fn swap_in_a_pack_of_the_same_version(setup: &NewerVersion) -> Vec<u8> {
    install_the_newest(setup).await;
    let site = &setup.site;
    let same_files = vec![
        mrpack::tests::file_entry(site, &mrpack::tests::FILES[0], None),
        mrpack::tests::file_entry(site, &mrpack::tests::FILES[1], None),
    ];
    let dependencies = mrpack::tests::dependencies("1.21.1", Some(("neoforge", "21.1.249")));
    let same = mrpack::tests::pack_file(
        &mrpack::tests::index_json("1.1.0", dependencies, same_files),
        &[],
    );
    site.page("/files/fo-same.mrpack", &same);
    let same_version = pack_version_at(
        site,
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
    setup
        .installer
        .modpack()
        .install_release(&setup.source, "sameVers")
        .await
        .unwrap();
    same
}

#[tokio::test]
async fn a_pack_file_instance_installs_the_version_it_was_made_with_and_then_sees_the_newer_one() {
    let setup = pack_file_instance_with_a_newer_version("installer-pack-file-first").await;
    let NewerVersion {
        installer,
        site: _site,
        source,
        instance,
        _root,
        ..
    } = setup;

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
}

#[tokio::test]
async fn an_install_keeps_the_version_the_instance_holds_and_asks_nobody() {
    let setup = pack_file_instance_with_a_newer_version("installer-pack-file-held").await;
    install_as_made_and_add_a_file(&setup).await;
    let NewerVersion {
        installer,
        site,
        source,
        instance,
        old,
        _root,
        ..
    } = setup;
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    let requests = site.targets().len();

    installer.modpack().install(&source).await.unwrap();

    assert_eq!(
        site.targets().len(),
        requests,
        "an install asks nobody and keeps the version the instance holds"
    );
    assert_eq!(read("mods/lithium.jar"), b"lithium mod");
    assert_eq!(read("pack.mrpack"), old);
}

#[tokio::test]
async fn the_newest_version_on_modrinth_takes_the_place_of_the_pack_and_keeps_the_players_files() {
    let setup = pack_file_instance_with_a_newer_version("installer-pack-file-newest").await;
    install_as_made_and_add_a_file(&setup).await;
    let NewerVersion {
        installer,
        site: _site,
        source,
        instance,
        newer,
        _root,
        ..
    } = setup;
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();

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
}

#[tokio::test]
async fn a_version_picked_over_the_newest_is_kept_until_the_newest_is_asked_for() {
    let setup = pack_file_instance_with_a_newer_version("installer-pack-file-kept").await;
    install_the_newest(&setup).await;
    let NewerVersion {
        installer,
        site,
        source,
        instance,
        old,
        _root,
        ..
    } = setup;
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();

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
}

#[tokio::test]
async fn a_swapped_pack_is_installed_although_it_names_the_version_the_instance_holds() {
    let setup = pack_file_instance_with_a_newer_version("installer-pack-file-same").await;
    swap_in_a_pack_of_the_same_version(&setup).await;
    let NewerVersion {
        installer,
        site: _site,
        instance,
        _root,
        ..
    } = setup;
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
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
}

#[tokio::test]
async fn a_version_that_is_no_pack_does_not_fit_or_is_unknown_is_refused_and_the_kept_file_stays() {
    let setup = pack_file_instance_with_a_newer_version("installer-pack-file-refused").await;
    let same = swap_in_a_pack_of_the_same_version(&setup).await;
    let NewerVersion {
        installer,
        site,
        source,
        instance,
        old,
        fabric,
        _root,
        ..
    } = setup;
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();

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

    assert!(matches!(
        installer
            .modpack()
            .install_release(&source, "notPack0")
            .await,
        Err(InstallError::ContentNotFound(ProjectSource::Modrinth))
    ));
}

#[tokio::test]
async fn a_pack_file_left_by_an_earlier_run_is_taken_and_the_app_is_never_asked() {
    let setup = pack_file_instance_with_a_newer_version("installer-pack-file-left").await;
    swap_in_a_pack_of_the_same_version(&setup).await;
    let NewerVersion {
        installer,
        site: _site,
        source,
        instance,
        newer,
        _root,
        ..
    } = setup;
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();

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

struct PackSearch {
    installers: Installers,
    site: Site,
    root: Scratch,
    picked: PathBuf,
    pack: Vec<u8>,
    modrinth: Modrinth,
}

async fn packs_to_search(test: &str) -> PackSearch {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers(test).await;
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
    PackSearch {
        installers,
        site,
        root,
        picked,
        pack,
        modrinth,
    }
}

#[tokio::test]
async fn packs_are_searched_and_counted_within_the_fit() {
    let PackSearch {
        installers,
        site,
        root: _root,
        modrinth,
        ..
    } = packs_to_search("installer-pack-search").await;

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
}

#[tokio::test]
async fn the_details_of_a_pack_are_read_and_a_project_that_is_no_pack_is_not_found() {
    let PackSearch {
        installers,
        site,
        root: _root,
        modrinth,
        ..
    } = packs_to_search("installer-pack-details").await;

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
}

#[tokio::test]
async fn the_versions_of_a_pack_say_which_of_them_fit() {
    let PackSearch {
        installers,
        site: _site,
        root: _root,
        modrinth,
        ..
    } = packs_to_search("installer-pack-versions").await;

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
}

#[tokio::test]
async fn the_newest_version_of_a_pack_is_picked_for_a_loader_and_a_game() {
    let PackSearch {
        installers,
        site: _site,
        root: _root,
        modrinth,
        ..
    } = packs_to_search("installer-pack-newest").await;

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
}

#[tokio::test]
async fn a_version_becomes_an_instance_from_its_downloaded_file() {
    let PackSearch {
        installers,
        site,
        root,
        pack,
        modrinth,
        ..
    } = packs_to_search("installer-add-pack").await;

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
}

#[tokio::test]
async fn a_pack_that_became_an_instance_is_marked_in_the_search_and_its_version_as_held() {
    let PackSearch {
        installers,
        site: _site,
        root: _root,
        modrinth,
        ..
    } = packs_to_search("installer-add-pack-marked").await;
    let added = installers
        .catalog()
        .add_pack_version(&modrinth, "packVers")
        .await
        .unwrap();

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
}

#[tokio::test]
async fn a_pack_file_is_previewed_before_it_becomes_an_instance() {
    let PackSearch {
        installers,
        site: _site,
        root: _root,
        picked,
        ..
    } = packs_to_search("installer-pack-preview").await;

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
