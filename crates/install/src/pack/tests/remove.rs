use super::*;

#[tokio::test]
async fn removed_instance_is_gone_with_the_players_files_and_installs_again() {
    let instance = scratch_dir("pack-remove");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::create_dir_all(instance.join("saves/world")).unwrap();
    std::fs::write(instance.join("saves/world/level.dat"), b"a world").unwrap();
    std::fs::write(instance.join("launcher.json"), b"{}").unwrap();
    std::fs::write(instance.join(INSTANCE_FILE), b"the instance").unwrap();

    remove(&instance).await.unwrap();

    assert!(!instance.exists());
    assert_eq!(record(&instance).await.unwrap(), None);
    remove(&instance).await.unwrap();

    install(&instance, &source, &Progress::new()).await.unwrap();
    assert!(instance.join("mods/create.jar").is_file());
    assert!(!instance.join("saves").exists());
    assert_eq!(asked_for(&site, "/files/11"), 2);
    let _ = std::fs::remove_dir_all(&instance);
}

#[cfg(windows)]
#[tokio::test]
async fn instance_that_is_only_removed_in_part_counts_as_not_installed() {
    use std::os::windows::fs::OpenOptionsExt;

    let instance = scratch_dir("pack-remove-held");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(instance.join(INSTANCE_FILE), b"the instance").unwrap();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(instance.join("mods/create.jar"))
        .unwrap();

    let result = remove(&instance).await;

    assert!(matches!(result, Err(InstallError::Remove(_))));
    assert_eq!(record(&instance).await.unwrap(), None);
    assert!(instance.join(SWAP_FILE).is_file());
    assert_eq!(
        std::fs::read(instance.join(INSTANCE_FILE)).unwrap(),
        b"the instance"
    );
    assert!(instance.join("mods/create.jar").is_file());
    assert!(!instance.join("config").exists());

    drop(held);
    remove(&instance).await.unwrap();
    assert!(!instance.exists());
}

#[cfg(windows)]
#[tokio::test]
async fn instance_whose_emptied_folder_cannot_be_deleted_is_removed_all_the_same() {
    use std::os::windows::fs::OpenOptionsExt;

    const OPEN_A_FOLDER: u32 = 0x0200_0000;
    const SHARE_READ_AND_WRITE: u32 = 0x1 | 0x2;

    let instance = scratch_dir("pack-remove-held-folder");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(instance.join(INSTANCE_FILE), b"the instance").unwrap();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(SHARE_READ_AND_WRITE)
        .custom_flags(OPEN_A_FOLDER)
        .open(&instance)
        .unwrap();

    remove(&instance).await.unwrap();

    assert!(instance.is_dir());
    assert_eq!(std::fs::read_dir(&instance).unwrap().count(), 0);
    drop(held);
    let _ = std::fs::remove_dir_all(&instance);
}

#[tokio::test]
async fn install_after_a_removal_that_stopped_halfway_clears_the_old_release_away() {
    let instance = scratch_dir("pack-remove-halfway");
    let site = Site::open().await;
    let first = [
        Listed::new(11, "create-6.0.6.jar", b"create mod"),
        Listed::new(12, "jei.jar", b"jei"),
    ];
    let source = publish_pack(&site, "1.21.1", LOADER, &first, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();

    retire(&instance).await.unwrap();
    std::fs::remove_file(instance.join("mods/jei.jar")).unwrap();
    assert_eq!(record(&instance).await.unwrap(), None);

    let files = [
        Listed::new(41, "create-6.0.7.jar", b"newer create"),
        Listed::new(12, "jei.jar", b"jei"),
    ];
    let overrides: Overrides = &[("config/create.toml", b"new pack settings")];
    let source = next(&site, &files, overrides);
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(
        names(&instance.join("mods")),
        ["create-6.0.7.jar", "jei.jar"]
    );
    assert!(!instance.join("kubejs/startup.js").exists());
    assert!(is_nothing_under_way(&instance));
    assert_eq!(record(&instance).await.unwrap().unwrap().version, "1.3.4");
    let _ = std::fs::remove_dir_all(&instance);
}
