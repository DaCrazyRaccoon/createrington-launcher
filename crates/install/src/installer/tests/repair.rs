use super::*;

#[tokio::test]
async fn repair_finds_the_files_that_kept_their_size_in_every_part() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-repair").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let javaw = root
        .join("shared/java")
        .join(COMPONENT)
        .join("bin/javaw.exe");
    let client = root.join("shared/minecraft/1.21.1/client.jar");
    let create = root.join("instances/dev/mods/create.jar");
    let sound: Vec<_> = [&javaw, &client, &create]
        .map(|file| std::fs::read(file).unwrap())
        .into();
    for (file, contents) in [&javaw, &client, &create].into_iter().zip(&sound) {
        std::fs::write(file, vec![b'x'; contents.len()]).unwrap();
    }

    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.targets().len(), requests);
    assert_eq!(std::fs::read(&javaw).unwrap(), b"xxxxx");

    installer.modpack().repair(&source).await.unwrap();

    for (file, contents) in [&javaw, &client, &create].into_iter().zip(&sound) {
        assert_eq!(&std::fs::read(file).unwrap(), contents);
    }
    let status = installer.status();
    assert!(!status.running);
    assert_eq!(status.step, None);
    assert_eq!(status.progress.done, status.progress.total);
    assert!(status.progress.total > JAVA_BYTES + CLIENT_BYTES + PACK_BYTES);
    assert!(installer.profile().await.is_ok());

    let requests = site.targets().len();
    installer.modpack().repair(&source).await.unwrap();
    let asked: Vec<_> = site.targets().split_off(requests);
    assert!(asked.is_empty(), "{asked:?}");
}

#[tokio::test]
async fn repair_needs_the_app_even_when_a_release_is_installed() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("installer-repair-offline").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();

    unreachable(&source, true);
    let result = installer.modpack().repair(&source).await;

    assert!(matches!(result, Err(InstallError::RepairUnavailable)));
    assert_eq!(
        result.unwrap_err().kind(),
        InstallFailureKind::AppUnavailable
    );
    assert!(installer.profile().await.is_ok());
}
