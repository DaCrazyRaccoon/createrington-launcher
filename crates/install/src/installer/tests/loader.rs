use super::*;

#[tokio::test]
async fn loader_is_installed_after_the_game_and_changes_how_it_starts() {
    let InstallerSetup {
        installer,
        site,
        root,
        loader_bytes,
    } = installer("installer-loader").await;
    let loader = neoforge();

    installer
        .modpack()
        .install_game("1.21.1", Some(&loader), None)
        .await
        .unwrap();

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
    assert_eq!(
        with_loader.values["version_name"],
        format!("neoforge-{VERSION}")
    );
    let plain = installer
        .runtime()
        .profile_of(&game("1.21.1", None))
        .await
        .unwrap();
    assert_eq!(plain.main_class, "net.minecraft.client.main.Main");

    let requests = site.targets().len();
    installer
        .modpack()
        .install_game("1.21.1", Some(&loader), None)
        .await
        .unwrap();
    assert_eq!(site.targets().len(), requests);
}

#[tokio::test]
async fn loader_is_added_to_a_game_that_is_already_installed() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        loader_bytes,
    } = installer("installer-loader-later").await;
    let loader = neoforge();
    installer
        .modpack()
        .install_game("1.21.1", None, None)
        .await
        .unwrap();
    assert!(matches!(
        installer
            .runtime()
            .profile_of(&game("1.21.1", Some(&loader)))
            .await,
        Err(InstallError::NotInstalled)
    ));
    let requests = site.targets().len();

    installer
        .modpack()
        .install_game("1.21.1", Some(&loader), None)
        .await
        .unwrap();

    assert_eq!(
        without_files(installer.status()),
        idle(loader_bytes, loader_bytes)
    );
    let asked: Vec<_> = site.targets().split_off(requests);
    assert!(asked.iter().all(|page| page.starts_with("/maven/")));
    assert!(installer
        .runtime()
        .profile_of(&game("1.21.1", Some(&loader)))
        .await
        .is_ok());
}

#[tokio::test]
async fn loader_made_for_another_minecraft_version_is_refused() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("installer-loader-mismatch").await;
    publish_versions(
        &site,
        &[
            version(&site, "1.21.1", ASSETS),
            version(&site, "1.21.4", ASSETS),
        ],
    );
    let loader = neoforge();

    let planned = installer
        .modpack()
        .install_game("1.21.4", Some(&loader), None)
        .await;
    assert!(matches!(
        planned,
        Err(InstallError::LoaderMismatch { loader, minecraft })
            if loader == format!("NeoForge {VERSION}") && minecraft == "1.21.4"
    ));

    installer
        .modpack()
        .install_game("1.21.1", Some(&loader), None)
        .await
        .unwrap();
    installer
        .modpack()
        .install_game("1.21.4", None, None)
        .await
        .unwrap();
    let installed = installer
        .modpack()
        .install_game("1.21.4", Some(&loader), None)
        .await;
    assert!(matches!(
        installed,
        Err(InstallError::LoaderMismatch { .. })
    ));
}
