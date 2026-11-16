use super::*;

#[tokio::test]
async fn release_that_was_withdrawn_leaves_nothing_next_to_the_installed_one() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-pack-withdrawn").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let instance = root.join("instances/dev");

    let loader = format!("neoforge-{VERSION}");
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed::new(41, "added.jar", b"added"),
        Listed {
            served: false,
            ..Listed::new(21, "blocked.jar", b"blocked mod")
        },
    ];
    let withdrawn = publish_pack(&site, "1.21.1", &loader, &files, OVERRIDES);
    let withdrawn = released_as(withdrawn, "1.3.4", 9020000);
    assert!(matches!(
        installer.modpack().install(&withdrawn).await,
        Err(InstallError::ManualFiles(_))
    ));
    std::fs::write(instance.join("mods/blocked.jar"), b"blocked mod").unwrap();
    assert!(instance.join("pack.new/mods/added.jar").is_file());

    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();

    assert!(!instance.join("mods/blocked.jar").exists());
    assert!(!instance.join("mods/added.jar").exists());
    assert!(!instance.join("pack.installing.json").exists());
    assert!(!instance.join("pack.new").exists());
    assert!(instance.join("mods/optional.jar.disabled").is_file());
    assert!(installer.profile().await.is_ok());

    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.targets().len(), requests);
    assert_eq!(installer.status(), idle(0, 0));
}

#[tokio::test]
async fn installed_release_is_not_started_once_the_app_refuses_the_build() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("installer-pack-outdated").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let requests = site.targets().len();

    *source.refusal.lock().unwrap() = Some((426, Some(ErrorCode::UpdateRequired)));
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::UpdateRequired)
    ));
    assert!(matches!(
        installer.versions().pack_state(&source).await,
        Err(InstallError::UpdateRequired)
    ));
    assert!(matches!(
        installer.modpack().repair(&source).await,
        Err(InstallError::UpdateRequired)
    ));
    assert_eq!(site.targets().len(), requests);
    assert!(installer.profile().await.is_ok());
}

#[tokio::test]
async fn refusal_of_the_app_is_told_apart_from_an_app_that_is_down() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("installer-pack-refused").await;
    let source = pack(&site);

    *source.refusal.lock().unwrap() = Some((401, Some(ErrorCode::AuthRequired)));
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::SignedOut)
    ));
    *source.refusal.lock().unwrap() = Some((403, Some(ErrorCode::Banned)));
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::Banned)
    ));
    *source.refusal.lock().unwrap() = Some((404, Some(ErrorCode::PackUnavailable)));
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::NoPack)
    ));
    *source.refusal.lock().unwrap() = None;

    source.pack.lock().unwrap().mod_loader.id = "liteloader-1.12.2".into();
    let result = installer.modpack().install(&source).await;
    assert!(
        matches!(result, Err(InstallError::UnsupportedLoader(name)) if name == "liteloader-1.12.2")
    );
    assert!(site.targets().is_empty());
    assert_eq!(installer.status(), idle(0, 0));
}

#[tokio::test]
async fn file_the_player_has_to_fetch_stops_the_install_after_the_game_is_there() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-pack-manual").await;
    let loader = format!("neoforge-{VERSION}");
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed {
            served: false,
            ..Listed::new(21, "blocked.jar", b"blocked mod")
        },
    ];
    let source = publish_pack(&site, "1.21.1", &loader, &files, OVERRIDES);

    let result = installer.modpack().install(&source).await;

    assert!(
        matches!(&result, Err(InstallError::ManualFiles(files)) if manual_names(files) == "blocked.jar")
    );
    assert!(root.join("shared/minecraft/1.21.1/client.jar").is_file());
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NotInstalled)
    ));
    assert_eq!(installer.status().step, None);

    let mods = root.join("instances/dev/mods");
    std::fs::create_dir_all(&mods).unwrap();
    std::fs::write(mods.join("blocked.jar"), b"blocked mod").unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert!(installer.profile().await.is_ok());
}
