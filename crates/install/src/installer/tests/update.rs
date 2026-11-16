use super::*;

#[tokio::test]
async fn newer_release_is_installed_over_the_one_that_is_there() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-pack-update").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let mods = root.join("instances/dev/mods");

    let loader = format!("neoforge-{VERSION}");
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed::new(41, "added.jar", b"added"),
    ];
    let source = publish_pack(&site, "1.21.1", &loader, &files, OVERRIDES);
    let source = released_as(source, "1.3.4", 9020000);
    site.remove("/files/41");
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::Downloads(names)) if names == ["added.jar"]
    ));
    assert!(!mods.join("added.jar").exists());

    unreachable(&source, true);
    installer.modpack().install(&source).await.unwrap();
    assert!(installer.profile().await.is_ok());
    assert!(mods.join("optional.jar.disabled").is_file());

    unreachable(&source, false);
    site.page("/files/41", b"added");
    installer.modpack().install(&source).await.unwrap();

    let update = 5 + OVERRIDES_BYTES + source.pack().zip.size;
    assert_eq!(without_files(installer.status()), idle(update, update));
    let progress = installer.status().progress;
    assert_eq!(
        (progress.files_done, progress.files_total),
        (1, 1),
        "the update counts the one file it downloads"
    );
    assert!(mods.join("added.jar").is_file());
    assert!(mods.join("create.jar").is_file());
    assert!(!mods.join("optional.jar.disabled").exists());
    assert!(installer.profile().await.is_ok());

    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.targets().len(), requests);
}

fn kept(installed: &str, latest: Option<&str>) -> PackState {
    PackState {
        action: PackAction::Play,
        installed: Some(installed.to_owned()),
        latest: latest.map(str::to_owned),
        kept: true,
        behind: latest.is_some(),
        game: neoforge_game(),
    }
}

#[tokio::test]
async fn older_release_replaces_the_newest_and_stays_until_the_newest_is_picked() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-pack-older").await;
    let source = two_releases(&site);
    installer.modpack().install(&source).await.unwrap();
    let mods = root.join("instances/dev/mods");
    assert!(mods.join("added.jar").is_file());
    assert!(!mods.join("optional.jar.disabled").exists());

    let requests = site.targets().len();
    installer
        .modpack()
        .install_release(&source, "1.3.3")
        .await
        .unwrap();

    let mut asked = site.targets().split_off(requests);
    asked.sort();
    assert_eq!(
        asked,
        ["/files/12", "/files/13", "/files/14", "/pack/1.3.3.zip"]
    );
    assert!(mods.join("create.jar").is_file());
    assert!(mods.join("optional.jar.disabled").is_file());
    assert!(!mods.join("added.jar").exists());
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        kept("1.3.3", Some("1.3.4"))
    );
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        kept("1.3.3", None)
    );

    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();
    unreachable(&source, true);
    installer.modpack().install(&source).await.unwrap();
    unreachable(&source, false);
    assert_eq!(site.targets().len(), requests);
    assert!(installer.profile().await.is_ok());

    std::fs::remove_file(mods.join("create.jar")).unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert!(mods.join("create.jar").is_file());
    installer.modpack().repair(&source).await.unwrap();
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        kept("1.3.3", Some("1.3.4"))
    );

    installer.modpack().install_newest(&source).await.unwrap();

    assert!(mods.join("added.jar").is_file());
    assert!(!mods.join("optional.jar.disabled").exists());
    let newest = PackState {
        action: PackAction::Play,
        installed: Some("1.3.4".into()),
        latest: Some("1.3.4".into()),
        kept: false,
        behind: false,
        game: neoforge_game(),
    };
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        newest
    );
    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.targets().len(), requests);
}

#[tokio::test]
async fn kept_release_that_left_the_list_is_started_as_it_is_and_installed_no_more() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-pack-archived").await;
    let source = two_releases(&site);
    installer
        .modpack()
        .install_release(&source, "1.3.3")
        .await
        .unwrap();
    let mods = root.join("instances/dev/mods");
    assert!(mods.join("optional.jar.disabled").is_file());
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        kept("1.3.3", Some("1.3.4"))
    );
    let unavailable = |result: Result<InstallOutcome, InstallError>, release: &str| matches!(result, Err(InstallError::ReleaseUnavailable(version)) if version == release);

    source.older.lock().unwrap().clear();
    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();
    assert!(unavailable(
        installer.modpack().repair(&source).await,
        "1.3.3"
    ));
    assert!(unavailable(
        installer.modpack().install_release(&source, "1.3.2").await,
        "1.3.2"
    ));
    assert!(installer.profile().await.is_ok());

    std::fs::remove_file(mods.join("create.jar")).unwrap();
    assert!(unavailable(
        installer.modpack().install(&source).await,
        "1.3.3"
    ));
    assert_eq!(site.targets().len(), requests);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        kept("1.3.3", Some("1.3.4"))
    );

    installer
        .modpack()
        .install_release(&source, "1.3.4")
        .await
        .unwrap();

    assert!(mods.join("create.jar").is_file());
    assert!(mods.join("added.jar").is_file());
    assert!(!installer.versions().pack_state(&source).await.unwrap().kept);
}

#[tokio::test]
async fn release_installed_without_its_manifest_gets_it_from_the_check_before_the_game() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-pack-manifest").await;
    let source = two_releases(&site);
    installer
        .modpack()
        .install_release(&source, "1.3.3")
        .await
        .unwrap();
    let manifest = root.join("instances/dev/manifest.json");
    let shipped = std::fs::read(&manifest).unwrap();
    let requests = site.targets().len();

    std::fs::remove_file(&manifest).unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped);

    std::fs::remove_file(&manifest).unwrap();
    unreachable(&source, true);
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped);

    std::fs::remove_file(&manifest).unwrap();
    unreachable(&source, false);
    source.older.lock().unwrap().clear();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(std::fs::read(&manifest).unwrap(), shipped);
    assert_eq!(site.targets().len(), requests);
}

#[tokio::test]
async fn kept_release_that_became_the_newest_is_followed_like_any_other() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-pack-kept-newest").await;
    let source = two_releases(&site);
    installer
        .modpack()
        .install_release(&source, "1.3.3")
        .await
        .unwrap();
    let newer = source.pack();
    let older = source.older.lock().unwrap()[0].clone();
    let state = |action, latest: &str| PackState {
        action,
        installed: Some("1.3.3".into()),
        latest: Some(latest.to_owned()),
        kept: false,
        behind: action == PackAction::Update,
        game: neoforge_game(),
    };

    let mut republished = older.clone();
    republished.zip.file_id = 7;
    *source.pack.lock().unwrap() = republished;
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Update, "1.3.3")
    );

    *source.pack.lock().unwrap() = older;
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Play, "1.3.3")
    );
    assert!(installer.versions().installed_state().await.unwrap().kept);
    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.targets().len(), requests);
    assert!(!installer.versions().installed_state().await.unwrap().kept);

    *source.pack.lock().unwrap() = Pack {
        version: "1.3.5".into(),
        ..newer
    };
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Update, "1.3.5")
    );
    installer.modpack().install(&source).await.unwrap();
    assert!(root.join("instances/dev/mods/added.jar").is_file());
}
