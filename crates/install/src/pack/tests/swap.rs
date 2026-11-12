use super::*;

#[tokio::test]
async fn download_of_a_release_that_was_withdrawn_never_reaches_the_instance() {
    let instance = scratch_dir("pack-update-withdrawn");
    let site = Site::open().await;
    let first = [Listed::new(11, "create.jar", b"create mod")];
    let installed = publish_pack(&site, "1.21.1", LOADER, &first, OVERRIDES);
    install(&instance, &installed, &Progress::new())
        .await
        .unwrap();

    let files = [
        Listed::new(41, "create.jar", b"other mod!"),
        Listed {
            served: false,
            ..Listed::new(21, "blocked.jar", b"blocked mod")
        },
    ];
    let withdrawn = next(&site, &files, OVERRIDES);
    let held = install(&instance, &withdrawn, &Progress::new()).await;
    assert!(matches!(held, Err(InstallError::ManualFiles(_))));
    assert_eq!(
        std::fs::read(instance.join("pack.new/mods/create.jar")).unwrap(),
        b"other mod!"
    );
    std::fs::write(instance.join("mods/blocked.jar"), b"blocked mod").unwrap();

    let zip = zip_of(&manifest_of("1.21.1", LOADER, &first), OVERRIDES);
    publish_zip(&site, &installed, &zip);
    install(&instance, &installed, &Progress::new())
        .await
        .unwrap();

    assert_eq!(names(&instance.join("mods")), ["create.jar"]);
    assert_eq!(
        std::fs::read(instance.join("mods/create.jar")).unwrap(),
        b"create mod"
    );
    assert!(is_nothing_under_way(&instance));
    assert_eq!(record(&instance).await.unwrap().unwrap().version, "1.3.3");
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn interrupted_swap_leaves_no_record_and_the_next_install_finishes_it() {
    let instance = scratch_dir("pack-swap");
    let site = Site::open().await;
    let first = [
        Listed::new(11, "create-6.0.6.jar", b"create mod"),
        Listed::new(12, "jei.jar", b"jei"),
        Listed::new(15, "dropped.jar", b"dropped"),
    ];
    let source = publish_pack(&site, "1.21.1", LOADER, &first, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(instance.join("kubejs/startup.js"), b"my script").unwrap();

    let files = [
        Listed::new(41, "create-6.0.7.jar", b"newer create"),
        Listed::new(12, "jei.jar", b"jei"),
        Listed::new(16, "added.jar", b"added"),
    ];
    let overrides: Overrides = &[
        ("config/create.toml", b"new pack settings"),
        ("kubejs/startup.js", b"script"),
    ];
    let source = next(&site, &files, overrides);
    std::fs::create_dir_all(instance.join("mods/added.jar/in-the-way")).unwrap();

    let failed = install(&instance, &source, &Progress::new()).await;

    assert!(matches!(failed, Err(InstallError::Disk(_))), "{failed:?}");
    assert_eq!(record(&instance).await.unwrap(), None);
    assert!(instance.join("pack.installing.json").is_file());
    assert!(!instance.join("mods/dropped.jar").exists());
    assert!(instance.join("mods/create-6.0.7.jar").is_file());
    assert!(instance.join("pack.new/mods/added.jar").is_file());

    std::fs::remove_dir_all(instance.join("mods/added.jar")).unwrap();
    install(&instance, &source, &Progress::new()).await.unwrap();

    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(
        names(&instance.join("mods")),
        ["added.jar", "create-6.0.7.jar", "jei.jar"]
    );
    assert_eq!(read("mods/added.jar"), b"added");
    assert_eq!(read("config/create.toml"), b"new pack settings");
    assert_eq!(read("kubejs/startup.js"), b"my script");
    assert_eq!(asked_for(&site, "/files/41"), 1);
    assert_eq!(asked_for(&site, "/files/16"), 1);
    assert_eq!(asked_for(&site, "/files/12"), 1);
    assert!(is_nothing_under_way(&instance));
    let record = record(&instance).await.unwrap().unwrap();
    assert_eq!(record.version, "1.3.4");
    assert!(record.is_intact(&instance).await);
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn release_that_comes_out_after_an_interrupted_swap_replaces_both_before_it() {
    let instance = scratch_dir("pack-swap-superseded");
    let site = Site::open().await;
    let first = [
        Listed::new(11, "create-6.0.6.jar", b"create mod"),
        Listed::new(12, "jei.jar", b"jei"),
    ];
    let source = publish_pack(&site, "1.21.1", LOADER, &first, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(instance.join("kubejs/startup.js"), b"my script").unwrap();

    let files = [
        Listed::new(41, "create-6.0.7.jar", b"newer create"),
        Listed::new(12, "jei.jar", b"jei"),
        Listed::new(16, "added.jar", b"added"),
    ];
    let source = next(&site, &files, OVERRIDES);
    std::fs::create_dir_all(instance.join("mods/added.jar/in-the-way")).unwrap();
    let failed = install(&instance, &source, &Progress::new()).await;
    assert!(matches!(failed, Err(InstallError::Disk(_))), "{failed:?}");
    std::fs::remove_dir_all(instance.join("mods/added.jar")).unwrap();

    let files = [
        Listed::new(12, "jei.jar", b"jei"),
        Listed::new(17, "other.jar", b"other"),
    ];
    let source = publish_pack(&site, "1.21.1", LOADER, &files, OVERRIDES);
    let source = released_as(source, "1.3.5", 9030000);
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(names(&instance.join("mods")), ["jei.jar", "other.jar"]);
    assert_eq!(
        std::fs::read(instance.join("kubejs/startup.js")).unwrap(),
        b"my script"
    );
    assert_eq!(asked_for(&site, "/files/12"), 1);
    assert!(is_nothing_under_way(&instance));
    assert_eq!(record(&instance).await.unwrap().unwrap().version, "1.3.5");
    let _ = std::fs::remove_dir_all(&instance);
}
