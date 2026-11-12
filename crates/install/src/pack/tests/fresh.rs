use super::*;

#[tokio::test]
async fn records_written_before_formats_were_numbered_are_still_read() {
    let instance = scratch_dir("pack-format-1");
    let write = |name: &str, fixture: &str| std::fs::write(instance.join(name), fixture);

    write(
        RECORD_FILE,
        include_str!("../../fixtures/format-1/pack.json"),
    )
    .unwrap();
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

    let before_kept = include_str!("../../fixtures/format-1/pack-before-kept.json");
    write(RECORD_FILE, before_kept).unwrap();
    let followed = record(&instance).await.unwrap().unwrap();
    assert!(!followed.kept);

    let journal = include_str!("../../fixtures/format-1/pack.installing.json");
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
    assert!(is_nothing_under_way(&instance));

    let snapshot = progress.snapshot();
    assert_eq!(snapshot.done, snapshot.total);
    assert_eq!(snapshot.total, MODS_BYTES + 13);

    let record = record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.3.3");
    assert_eq!(record.zip_file_id, Some(9010443));
    assert_eq!(record.minecraft_version, "1.21.1");
    assert_eq!(record.loader, LOADER);
    assert!(record.is_release(&source.pack()));
    assert!(record.is_intact(&instance).await);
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
    assert!(after.is_intact(&instance).await);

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
    assert!(is_nothing_under_way(&instance));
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
    assert!(is_nothing_under_way(&instance));
    assert_eq!(record(&instance).await.unwrap().unwrap().version, "1.3.4");
    let _ = std::fs::remove_dir_all(&instance);
}
