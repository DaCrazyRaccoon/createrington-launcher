use super::*;

#[tokio::test]
async fn loader_is_installed_after_the_game_and_changes_how_it_starts() {
    let made_for = format!("neoforge-{VERSION}");
    let InstallerSetup {
        installer,
        site,
        root,
        loader_bytes,
    } = custom_installer("installer-loader", "1.21.1", Some(&made_for)).await;
    let source = pack(&site);
    let loader = neoforge();

    installer.modpack().install(&source).await.unwrap();

    let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes;
    assert_eq!(without_files(installer.status()), idle(all, all));
    assert!(root
        .join("shared/neoforge")
        .join(format!("{VERSION}.json"))
        .is_file());
    let with_loader = installer
        .runtime()
        .profile_of(&game("1.21.1", Some(&loader)))
        .await
        .unwrap();
    assert_eq!(
        with_loader.main_class,
        "cpw.mods.bootstraplauncher.BootstrapLauncher"
    );
    assert_eq!(with_loader.values["version_name"], made_for);
    let plain = installer
        .runtime()
        .profile_of(&game("1.21.1", None))
        .await
        .unwrap();
    assert_eq!(plain.main_class, "net.minecraft.client.main.Main");

    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.targets().len(), requests);
}

#[tokio::test]
async fn loader_is_added_to_a_game_that_is_already_installed() {
    let InstallersSetup {
        installers,
        site,
        root: _root,
        loader_bytes,
    } = installers("installer-loader-later").await;
    let made_for = format!("neoforge-{VERSION}");
    let plain = custom_in(&installers, "Plain", "1.21.1", None).await;
    let modded = custom_in(&installers, "Modded", "1.21.1", Some(&made_for)).await;
    let source = pack(&site);
    let loader = neoforge();
    plain.modpack().install(&source).await.unwrap();
    assert!(matches!(
        modded.profile().await,
        Err(InstallError::NotInstalled)
    ));
    let requests = site.targets().len();

    modded.modpack().install(&source).await.unwrap();

    assert_eq!(
        without_files(modded.status()),
        idle(loader_bytes, loader_bytes)
    );
    let asked: Vec<_> = site.targets().split_off(requests);
    assert!(asked.iter().all(|page| page.starts_with("/maven/")));
    assert!(modded.profile().await.is_ok());
    assert!(plain
        .runtime()
        .profile_of(&game("1.21.1", Some(&loader)))
        .await
        .is_ok());
}

#[tokio::test]
async fn loader_made_for_another_minecraft_version_is_refused() {
    let InstallersSetup {
        installers,
        site,
        root: _root,
        ..
    } = installers("installer-loader-mismatch").await;
    publish_versions(
        &site,
        &[
            version(&site, "1.21.1", ASSETS),
            version(&site, "1.21.4", ASSETS),
        ],
    );
    let made_for = format!("neoforge-{VERSION}");
    let mismatched = custom_in(&installers, "Mismatched", "1.21.4", Some(&made_for)).await;
    let matched = custom_in(&installers, "Matched", "1.21.1", Some(&made_for)).await;
    let plain = custom_in(&installers, "Plain", "1.21.4", None).await;
    let source = pack(&site);

    let planned = mismatched.modpack().install(&source).await;
    assert!(matches!(
        planned,
        Err(InstallError::LoaderMismatch { loader, minecraft })
            if loader == format!("NeoForge {VERSION}") && minecraft == "1.21.4"
    ));

    matched.modpack().install(&source).await.unwrap();
    plain.modpack().install(&source).await.unwrap();
    let installed = mismatched.modpack().install(&source).await;
    assert!(matches!(
        installed,
        Err(InstallError::LoaderMismatch { .. })
    ));
}
