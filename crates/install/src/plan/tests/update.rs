use launcher_testing::Scratch;

use super::*;

#[tokio::test]
async fn newer_release_replaces_the_files_that_changed_and_leaves_the_rest() {
    let instance = Scratch::new("pack-update");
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
    assert_eq!(site.asked_for("/files/12"), 1);
    assert_eq!(site.asked_for("/files/13"), 1);
    assert_eq!(progress.snapshot().total, 12 + 5 + OVERRIDES_BYTES);
    assert_eq!(progress.snapshot().done, 12 + 5 + OVERRIDES_BYTES);
    assert!(is_nothing_under_way(&instance));
    let record = record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.3.4");
    assert!(record.is_release(&source.pack()));
    assert!(record.is_intact(&instance).await.unwrap());
    assert_eq!(file_ids(&record), [41, 12, 16, 13]);
}

#[tokio::test]
async fn update_overwrites_only_the_overrides_the_pack_changed() {
    let instance = Scratch::new("pack-update-overrides");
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
    assert_eq!(site.asked_for("/files/11"), 1);
    let record = record(&instance).await.unwrap().unwrap();
    assert_eq!(
        record.shipped("config/jei.toml"),
        Some(Sha1::of(b"new jei settings"))
    );
    assert_eq!(record.shipped("kubejs/stale.js"), None);
}

#[tokio::test]
async fn override_of_a_hundred_megabytes_installs_from_the_pack_file() {
    const BIG: usize = 100_000_000;
    let instance = Scratch::new("pack-big-override");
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
    assert!(is_nothing_under_way(&instance));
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
    assert!(record.is_intact(&instance).await.unwrap());
}

#[tokio::test]
async fn overrides_past_the_budget_fail_the_plan_naming_the_pack_and_the_entry() {
    let dir = Scratch::new("pack-overrides-budget");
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
}

#[tokio::test]
async fn update_stages_only_the_overrides_it_writes_and_brings_back_one_that_went_missing() {
    let instance = Scratch::new("pack-update-staged-overrides");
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
        Planning {
            instance: &instance,
            downloader: &downloader,
            cache: &cache(),
            progress: &Progress::new(),
            repair: false,
        },
        &source,
        &source.pack(),
        false,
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
    assert!(is_nothing_under_way(&instance));
}

#[tokio::test]
async fn update_that_cannot_finish_its_downloads_leaves_the_installed_release_as_it_was() {
    let instance = Scratch::new("pack-update-failed");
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
    assert!(installed.is_intact(&instance).await.unwrap());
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
    let requests = site.targets().len();
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(
        names(&instance.join("mods")),
        ["blocked.jar", "create-6.0.7.jar", "jei.jar"]
    );
    assert_eq!(site.targets().len(), requests);
    assert_eq!(site.asked_for("/files/12"), 1);
    assert!(!instance.join("kubejs/startup.js").exists());
    assert!(is_nothing_under_way(&instance));
    assert_eq!(record(&instance).await.unwrap().unwrap().version, "1.3.4");
}

#[tokio::test]
async fn update_stopped_before_the_swap_leaves_the_installed_release_as_it_was() {
    let instance = Scratch::new("pack-update-stopped");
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
        Planning {
            instance: &instance,
            downloader: &downloader,
            cache: &cache(),
            progress: &Progress::new(),
            repair: false,
        },
        &source,
        &source.pack(),
        false,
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
    assert!(installed.is_intact(&instance).await.unwrap());
    assert_eq!(
        names(&instance.join("mods")),
        ["create-6.0.6.jar", "jei.jar"]
    );
    assert!(instance.join("pack.new/mods/create-6.0.7.jar").is_file());

    let requests = site.targets().len();
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(
        names(&instance.join("mods")),
        ["create-6.0.7.jar", "jei.jar"]
    );
    assert_eq!(site.targets().len(), requests);
    assert!(is_nothing_under_way(&instance));
}

#[tokio::test]
async fn override_takes_the_place_of_a_folder_the_release_before_shipped() {
    let instance = Scratch::new("pack-update-folder-to-file");
    let site = Site::open().await;
    let first: Overrides = &[
        ("config/a/b.txt", b"in a folder"),
        ("config/a/deep/c.txt", b"deeper"),
        ("config/create.toml", b"pack settings"),
    ];
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, first);
    install(&instance, &source, &Progress::new()).await.unwrap();

    let overrides: Overrides = &[
        ("config/a", b"a file now"),
        ("config/create.toml", b"pack settings"),
    ];
    let source = next(&site, &MODS, overrides);
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(
        std::fs::read(instance.join("config/a")).unwrap(),
        b"a file now"
    );
    let installed = record(&instance).await.unwrap().unwrap();
    assert_eq!(installed.version, "1.3.4");
    assert!(installed.is_intact(&instance).await.unwrap());
    assert!(is_nothing_under_way(&instance));

    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, first);
    let source = released_as(source, "1.3.5", 9030000);
    install(&instance, &source, &Progress::new()).await.unwrap();
    assert_eq!(
        std::fs::read(instance.join("config/a/deep/c.txt")).unwrap(),
        b"deeper"
    );
}
