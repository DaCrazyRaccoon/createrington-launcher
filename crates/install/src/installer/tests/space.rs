use super::*;

#[tokio::test]
async fn install_that_does_not_fit_on_the_drive_is_refused_before_its_downloads() {
    let InstallerSetup {
        mut installer,
        site,
        root,
        loader_bytes,
    } = installer("installer-disk-full").await;
    let source = pack(&site);
    let instance = root.join("instances/dev");
    let downloaded = |page: &str| site.targets().iter().any(|request| request == page);

    installer.ask_free_space = |_| Ok(250_000_000);
    let refused = installer.modpack().install(&source).await;

    let installer_jar = root.join(format!("shared/neoforge/{VERSION}/install/installer.jar"));
    let installer_bytes = std::fs::metadata(installer_jar).unwrap().len();
    let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes - installer_bytes + PACK_BYTES;
    let expected = all + LOADER_WORK_BYTES + SPARE_BYTES;
    assert!(
        matches!(
            refused,
            Err(InstallError::DiskFull { needed, free: 250_000_000 }) if needed == expected
        ),
        "{refused:?}"
    );
    let fetched = installer_bytes + source.pack().zip.size;
    assert_eq!(without_files(installer.status()), idle(fetched, fetched));
    assert!(!downloaded("/files/11"));
    assert!(!root.join("shared/minecraft/1.21.1/client.jar").exists());
    assert!(!instance.join("pack.new").exists());
    assert!(!instance.join("mods").exists());
}

#[tokio::test]
async fn install_goes_on_when_the_free_space_cannot_be_asked() {
    let InstallerSetup {
        mut installer,
        site,
        root: _root,
        loader_bytes,
    } = installer("installer-disk-unknown").await;
    let source = pack(&site);

    installer.ask_free_space = |_| Err(io::ErrorKind::Unsupported.into());
    installer.modpack().install(&source).await.unwrap();

    let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes + PACK_BYTES + source.pack().zip.size;
    assert_eq!(without_files(installer.status()), idle(all, all));
}

#[tokio::test]
async fn complete_install_is_ready_on_a_full_drive() {
    let InstallerSetup {
        mut installer,
        site,
        root: _root,
        ..
    } = installer("installer-disk-full-ready").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();

    installer.ask_free_space = |_| Ok(0);
    installer.modpack().install(&source).await.unwrap();

    assert!(installer.profile().await.is_ok());
}

#[tokio::test]
async fn lost_file_needs_its_own_room_and_the_spare() {
    let InstallerSetup {
        mut installer,
        site,
        root,
        ..
    } = installer("installer-disk-full-mend").await;
    let source = pack(&site);
    let instance = root.join("instances/dev");
    installer.modpack().install(&source).await.unwrap();

    std::fs::remove_file(instance.join("mods/create.jar")).unwrap();
    installer.ask_free_space = |_| Ok(50_000_000);
    let refused = installer.modpack().install(&source).await;
    let expected = 10 + OVERRIDES_BYTES + SPARE_BYTES;
    assert!(
        matches!(
            refused,
            Err(InstallError::DiskFull { needed, free: 50_000_000 }) if needed == expected
        ),
        "{refused:?}"
    );
    assert!(!instance.join("mods/create.jar").exists());

    installer.ask_free_space = |_| Ok(200_000_000);
    installer.modpack().install(&source).await.unwrap();
    assert!(instance.join("mods/create.jar").is_file());
}

#[tokio::test]
async fn write_that_fails_on_a_full_drive_is_told_like_an_install_that_does_not_fit() {
    let InstallerSetup {
        mut installer,
        site: _site,
        root: _root,
        ..
    } = installer("installer-disk-ran-full").await;
    let progress = Progress::new();
    progress.expect(500_000_000);
    progress.advance(200_000_000);
    let failed = |kind: io::ErrorKind| Err::<(), _>(InstallError::Disk(kind.into()));
    let full = || failed(io::ErrorKind::StorageFull);

    installer.ask_free_space = |_| Ok(4_096);
    assert!(matches!(
        installer.told_when_full(full(), &progress).await,
        Err(InstallError::DiskFull {
            needed: 400_000_000,
            free: 4_096
        })
    ));
    let denied = failed(io::ErrorKind::PermissionDenied);
    assert!(matches!(
        installer.told_when_full(denied, &progress).await,
        Err(InstallError::Disk(_))
    ));
    assert!(installer.told_when_full(Ok(()), &progress).await.is_ok());

    installer.ask_free_space = |_| Ok(400_000_000);
    assert!(matches!(
        installer.told_when_full(full(), &progress).await,
        Err(InstallError::Disk(_))
    ));
    installer.ask_free_space = |_| Err(io::ErrorKind::Unsupported.into());
    assert!(matches!(
        installer.told_when_full(full(), &progress).await,
        Err(InstallError::Disk(_))
    ));
}

#[tokio::test]
async fn full_drive_is_told_without_an_amount_while_nothing_is_left_to_download() {
    let InstallerSetup {
        mut installer,
        site: _site,
        root: _root,
        ..
    } = installer("installer-disk-full-unplanned").await;
    installer.ask_free_space = |_| Ok(0);
    let full = || Err::<(), _>(InstallError::Disk(io::ErrorKind::StorageFull.into()));

    let unplanned = Progress::new();
    assert!(matches!(
        installer.told_when_full(full(), &unplanned).await,
        Err(InstallError::Disk(_))
    ));

    let checked = Progress::new();
    checked.expect(300_000_000);
    checked.advance(300_000_000);
    assert!(matches!(
        installer.told_when_full(full(), &checked).await,
        Err(InstallError::Disk(_))
    ));
}
