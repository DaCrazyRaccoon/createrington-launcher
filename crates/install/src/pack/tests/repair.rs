use super::*;

async fn repair(instance: &Path, source: &FakeSource) -> Result<ProgressSnapshot, InstallError> {
    let downloader = Downloader::for_tests();
    let progress = Progress::new();
    let plan = plan_release(
        instance,
        &downloader,
        source,
        &source.pack(),
        false,
        &progress,
        true,
        &cache(),
    )
    .await?;
    let checked = progress.snapshot();
    progress.expect(plan.size());
    plan.install(&downloader, &progress, || Ok(())).await?;
    Ok(checked)
}

#[tokio::test]
async fn lost_file_is_brought_back_and_what_the_player_changed_stays() {
    let instance = scratch_dir("pack-restore");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();

    std::fs::remove_file(instance.join("mods/create.jar")).unwrap();
    std::fs::write(instance.join("config/create.toml"), b"my settings").unwrap();
    std::fs::remove_file(instance.join("kubejs/startup.js")).unwrap();
    let kept = record(&instance).await.unwrap().unwrap();
    assert!(!kept.is_intact(&instance).await);

    install(&instance, &source, &Progress::new()).await.unwrap();

    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("mods/create.jar"), b"create mod");
    assert_eq!(read("config/create.toml"), b"my settings");
    assert_eq!(read("kubejs/startup.js"), b"script");
    let restored = record(&instance).await.unwrap().unwrap();
    assert!(restored.is_intact(&instance).await);
    assert_eq!(restored, kept);
    assert_eq!(asked_for(&site, "/files/11"), 2);
    assert_eq!(asked_for(&site, "/files/13"), 1);
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn file_the_player_renamed_is_renamed_back_without_a_download() {
    let instance = scratch_dir("pack-renamed");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    let mods = instance.join("mods");
    std::fs::rename(
        mods.join("optional.jar.disabled"),
        mods.join("optional.jar"),
    )
    .unwrap();
    std::fs::rename(mods.join("create.jar"), mods.join("create.jar.disabled")).unwrap();
    assert!(
        !record(&instance)
            .await
            .unwrap()
            .unwrap()
            .is_intact(&instance)
            .await
    );

    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);
    assert!(
        record(&instance)
            .await
            .unwrap()
            .unwrap()
            .is_intact(&instance)
            .await
    );

    let enabled = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed::new(12, "optional.jar", b"optional mod"),
    ];
    let source = next(&site, &enabled, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(names(&mods), ["create.jar", "optional.jar"]);
    assert_eq!(asked_for(&site, "/files/11"), 1);
    assert_eq!(asked_for(&site, "/files/12"), 1);
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn repair_checks_every_hash_and_puts_the_overrides_back() {
    let instance = scratch_dir("pack-repair");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    let installed = record(&instance).await.unwrap().unwrap();

    let write = |path: &str, contents: &[u8]| {
        std::fs::write(instance.join(path), contents).unwrap();
    };
    write("mods/create.jar", b"corrupted!");
    write("mods/my-own-mod.jar", b"the player's");
    write("config/create.toml", b"my settings");
    write("config/my-own.toml", b"mine");
    write("options.txt", b"my options");
    assert!(installed.is_intact(&instance).await);
    install(&instance, &source, &Progress::new()).await.unwrap();
    assert_eq!(asked_for(&site, "/files/11"), 1);
    std::fs::remove_file(instance.join("resourcepacks/faithful.zip")).unwrap();

    let checked = repair(&instance, &source).await.unwrap();

    let every_file = MODS.len() as u64;
    assert_eq!(
        (checked.files_done, checked.files_total),
        (every_file, every_file),
        "each file of the release is counted once, the damaged and the missing one too"
    );
    assert_eq!(checked.done, checked.total);
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("mods/create.jar"), b"create mod");
    assert_eq!(read("resourcepacks/faithful.zip"), b"textures");
    assert_eq!(read("mods/my-own-mod.jar"), b"the player's");
    assert_eq!(read("config/create.toml"), b"pack settings");
    assert_eq!(read("config/my-own.toml"), b"mine");
    assert_eq!(read("options.txt"), b"my options");
    assert_eq!(asked_for(&site, "/files/11"), 2);
    assert_eq!(asked_for(&site, "/files/13"), 2);
    assert_eq!(asked_for(&site, "/files/14"), 1);
    assert_eq!(record(&instance).await.unwrap().unwrap(), installed);
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn update_and_repair_leave_the_manifest_of_their_release_in_the_game_folder() {
    let instance = scratch_dir("pack-manifest");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    let manifest = instance.join(MANIFEST_FILE);
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped_manifest(&MODS));

    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed::new(41, "added.jar", b"added"),
    ];
    let source = next(&site, &files, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped_manifest(&files));

    std::fs::write(&manifest, b"damaged").unwrap();
    repair(&instance, &source).await.unwrap();
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped_manifest(&files));

    std::fs::remove_file(&manifest).unwrap();
    install(&instance, &source, &Progress::new()).await.unwrap();
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped_manifest(&files));
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn missing_manifest_comes_back_from_the_zip_of_the_installed_release_only() {
    let instance = scratch_dir("pack-manifest-restore");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    let installed = record(&instance).await.unwrap().unwrap();
    let manifest = instance.join(MANIFEST_FILE);

    std::fs::write(&manifest, b"the player's").unwrap();
    restore_manifest(&instance, &installed).await;
    assert_eq!(std::fs::read(&manifest).unwrap(), b"the player's");

    std::fs::remove_file(&manifest).unwrap();
    restore_manifest(&instance, &installed).await;
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped_manifest(&MODS));
    assert_eq!(asked_for(&site, "/pack/pack.zip"), 1);

    std::fs::remove_file(&manifest).unwrap();
    let other = PackRecord {
        version: "1.3.2".into(),
        ..installed.clone()
    };
    restore_manifest(&instance, &other).await;
    assert!(!manifest.exists());

    std::fs::write(instance.join(ZIP_FILE), b"not a zip").unwrap();
    restore_manifest(&instance, &installed).await;
    assert!(!manifest.exists());
    std::fs::remove_file(instance.join(ZIP_FILE)).unwrap();
    restore_manifest(&instance, &installed).await;
    assert!(!manifest.exists());
    assert_eq!(record(&instance).await.unwrap(), Some(installed));
    let _ = std::fs::remove_dir_all(&instance);
}
