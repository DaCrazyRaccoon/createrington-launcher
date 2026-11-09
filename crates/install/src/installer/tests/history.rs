use super::*;

#[tokio::test]
async fn pack_is_installed_with_what_it_runs_on_and_then_only_the_app_is_asked() {
    let (installer, site, root, loader_bytes) = installer("installer-pack").await;
    let source = pack(&site);
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NotInstalled)
    ));

    installer.modpack().install(&source).await.unwrap();

    let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes + PACK_BYTES + source.pack().zip.size;
    assert_eq!(without_files(installer.status()), idle(all, all));
    let instance = root.join("instances").join("dev");
    assert!(instance.join("mods/create.jar").is_file());
    assert!(instance.join("pack.json").is_file());
    let profile = installer.profile().await.unwrap();
    assert_eq!(
        profile.main_class,
        "cpw.mods.bootstraplauncher.BootstrapLauncher"
    );
    assert_eq!(
        profile.values["version_name"],
        format!("neoforge-{VERSION}")
    );

    let requests = site.requests().len();
    let questions = asked(&source);
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.requests().len(), requests);
    assert_eq!(asked(&source), questions + 1);
    assert_eq!(installer.status(), idle(0, 0));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn runs_that_download_enter_the_history_and_a_check_that_finds_all_in_place_does_not() {
    let (installer, site, root, _) = installer("installer-history").await;
    let source = pack(&site);
    let zip = source.pack.lock().unwrap().zip.file_name.clone();

    installer.modpack().install(&source).await.unwrap();
    installer.modpack().install(&source).await.unwrap();

    let entries = installer.shared.history.entries().await.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(
        entries[0].item,
        DownloadItem {
            kind: DownloadKind::Modpack,
            action: DownloadAction::Install,
            name: "Createrington Pack".into(),
            file: zip,
            icon_url: Some("https://media.example/pack.png".into()),
        }
    );
    assert_eq!(entries[0].status, DownloadStatus::Completed);

    let loader = format!("neoforge-{VERSION}");
    let files = [
        Listed::new(11, "create.jar", b"create mod"),
        Listed::new(41, "added.jar", b"added"),
    ];
    let newer = publish_pack(&site, "1.21.1", &loader, &files, OVERRIDES);
    let newer = released_as(newer, "1.3.4", 9020000);
    site.remove("/files/41");
    assert!(installer.modpack().install(&newer).await.is_err());
    site.page("/files/41", b"added");
    installer.modpack().install(&newer).await.unwrap();
    installer.modpack().repair(&newer).await.unwrap();

    let entries = installer.shared.history.entries().await.unwrap();
    let listed: Vec<_> = entries
        .iter()
        .map(|entry| (entry.item.action, entry.status, entry.failure))
        .collect();
    assert_eq!(
        listed,
        [
            (DownloadAction::Repair, DownloadStatus::Completed, None),
            (DownloadAction::Update, DownloadStatus::Completed, None),
            (
                DownloadAction::Update,
                DownloadStatus::Failed,
                Some(InstallFailureKind::Download)
            ),
            (DownloadAction::Install, DownloadStatus::Completed, None),
        ]
    );
    assert_eq!(installer.download(), None);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn file_that_is_in_place_stays_completed_when_its_run_fails_and_one_left_out_is_not_listed() {
    let (installer, _site, root, _) = installer("installer-settled").await;
    let item = |name: &str| DownloadItem {
        kind: DownloadKind::Mod,
        action: DownloadAction::Install,
        name: name.to_owned(),
        file: format!("{name}.jar"),
        icon_url: None,
    };

    let (running, _progress) = installer.begin(Stop::Possible).unwrap();
    installer
        .declare(vec![item("sodium"), item("lithium"), item("iris")])
        .await;
    installer.settle("sodium.jar", Settled::Placed);
    installer.settle("lithium.jar", Settled::LeftOut);
    installer.settle("unknown.jar", Settled::Placed);
    let failed: Result<(), InstallError> = Err(InstallError::ContentConflict);
    assert!(installer.finish(failed).await.is_err());
    drop(running);

    let entries = installer.shared.history.entries().await.unwrap();
    let listed: Vec<_> = entries
        .iter()
        .map(|entry| (entry.item.file.as_str(), entry.status, entry.failure))
        .collect();
    assert_eq!(
        listed,
        [
            ("sodium.jar", DownloadStatus::Completed, None),
            (
                "iris.jar",
                DownloadStatus::Failed,
                Some(InstallFailureKind::ContentConflict)
            ),
        ]
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn the_pack_zip_downloads_while_preparing_and_the_files_as_the_pack() {
    let (installer, site, root, _) = installer("installer-zip-preparing").await;
    let source = pack(&site);
    let zip = source.pack().zip.size;
    site.hold("/pack/pack.zip");
    site.hold("/files/13");

    let mut install = Box::pin(installer.modpack().install(&source));
    until_during(install.as_mut(), || {
        site.requests()
            .iter()
            .any(|request| request == "/pack/pack.zip")
    })
    .await;
    let preparing = installer.status();
    assert_eq!(preparing.step, Some(Step::Prepare));
    assert_eq!(preparing.progress.total - preparing.progress.done, zip);
    site.release("/pack/pack.zip");
    until_during(install.as_mut(), || {
        site.requests().iter().any(|request| request == "/files/13")
    })
    .await;
    let downloading = installer.status();
    assert_eq!(downloading.step, Some(Step::Pack));
    assert!(downloading.progress.total > preparing.progress.total);
    site.release("/files/13");

    install.await.unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn run_is_listed_as_running_from_when_it_says_what_it_downloads_until_it_ends() {
    let (installers, site, root, _) = installers("installer-running").await;
    let source = pack(&site);
    let instance = first_instance(&root).await;
    let installer = installers.of(&instance);
    assert!(installers.running().is_empty());
    site.hold("/files/13");

    let mut install = Box::pin(installer.modpack().install(&source));
    until_during(install.as_mut(), || {
        site.requests().iter().any(|request| request == "/files/13")
    })
    .await;
    let running = installers.running();
    assert_eq!(running.len(), 1);
    assert_eq!(running[0].instance, instance.id);
    assert_eq!(running[0].item.kind, DownloadKind::Modpack);
    assert_eq!(running[0].item.action, DownloadAction::Install);
    assert_eq!(instance.name, "Createrington");
    assert_eq!(running[0].item.name, "Createrington Pack");
    assert_eq!(running[0].more, 0);
    assert!(running[0].status.running);
    assert_eq!(running[0].status.step, Some(Step::Pack));
    assert!(installers.history().entries().await.unwrap().is_empty());
    assert!(installers.cancel(&instance.id));

    assert!(matches!(install.await, Err(InstallError::Cancelled)));
    assert!(installers.running().is_empty());
    let entries = installers.history().entries().await.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].status, DownloadStatus::Cancelled);
    let _ = std::fs::remove_dir_all(&root);
}
