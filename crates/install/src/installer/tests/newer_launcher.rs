use super::*;

fn written_by_a_newer_launcher(path: &Path) -> Vec<u8> {
    let mut record: serde_json::Value =
        serde_json::from_slice(&std::fs::read(path).unwrap()).unwrap();
    record["format"] = json!(2);
    let newer = serde_json::to_vec(&record).unwrap();
    std::fs::write(path, &newer).unwrap();
    newer
}

#[tokio::test]
async fn modpack_of_a_newer_launcher_is_neither_started_nor_changed_but_can_be_removed() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-newer-pack").await;
    let source = two_releases(&site);
    installer
        .modpack()
        .install_release(&source, "1.3.3")
        .await
        .unwrap();
    let instance = root.join("instances/dev");
    let record = written_by_a_newer_launcher(&instance.join("pack.json"));
    let requests = site.targets().len();

    let refused = [
        installer.versions().pack_state(&source).await.map(|_| ()),
        installer.versions().installed_state().await.map(|_| ()),
        installer.profile().await.map(|_| ()),
        installer.modpack().install(&source).await.map(drop),
        installer.modpack().install_newest(&source).await.map(drop),
        installer
            .modpack()
            .install_release(&source, "1.3.4")
            .await
            .map(drop),
        installer.modpack().repair(&source).await.map(drop),
    ];

    for refusal in refused {
        assert!(
            matches!(refusal, Err(InstallError::NewerLauncher)),
            "{refusal:?}"
        );
    }
    assert_eq!(site.targets().len(), requests);
    assert_eq!(std::fs::read(instance.join("pack.json")).unwrap(), record);
    assert!(!instance.join("pack.installing.json").exists());
    assert!(!instance.join("pack.new").exists());
    assert_eq!(installer.status(), idle(0, 0));

    installer.modpack().remove().await.unwrap();
    assert!(!instance.exists());
}

#[tokio::test]
async fn unfinished_install_of_a_newer_launcher_is_left_alone() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-newer-journal").await;
    let source = pack(&site);
    let instance = root.join("instances/dev");
    std::fs::create_dir_all(&instance).unwrap();
    let journal = br#"{"format":2,"installing":{"release":"1.4.0"}}"#;
    std::fs::write(instance.join("pack.installing.json"), journal).unwrap();
    let requests = site.targets().len();
    let questions = asked(&source);

    let refused = [
        installer.versions().pack_state(&source).await.map(|_| ()),
        installer.versions().installed_state().await.map(|_| ()),
        installer.profile().await.map(|_| ()),
        installer.modpack().install(&source).await.map(drop),
        installer.modpack().repair(&source).await.map(drop),
    ];

    for refusal in refused {
        assert!(
            matches!(refusal, Err(InstallError::NewerLauncher)),
            "{refusal:?}"
        );
    }
    assert_eq!(site.targets().len(), requests);
    assert_eq!(asked(&source), questions);
    assert_eq!(
        std::fs::read(instance.join("pack.installing.json")).unwrap(),
        journal
    );
    assert!(!instance.join("pack.json").exists());
    assert!(!instance.join("mods").exists());
    assert!(!root.join("shared").exists());

    installer.modpack().remove().await.unwrap();
    assert!(!instance.exists());
}

#[tokio::test]
async fn game_files_of_a_newer_launcher_are_used_and_never_installed_again() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-newer-shared").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let shared = root.join("shared");
    let markers = [
        shared.join("java").join(format!("{COMPONENT}.json")),
        shared.join("minecraft/1.21.1.json"),
        shared.join("neoforge").join(format!("{VERSION}.json")),
    ];
    let newer = markers
        .each_ref()
        .map(|marker| written_by_a_newer_launcher(marker));
    let untouched = || {
        markers
            .iter()
            .zip(&newer)
            .all(|(marker, newer)| std::fs::read(marker).is_ok_and(|now| now == *newer))
    };
    let requests = site.targets().len();

    installer.modpack().install(&source).await.unwrap();
    assert!(installer.profile().await.is_ok());
    installer.modpack().repair(&source).await.unwrap();
    assert_eq!(site.targets().len(), requests);
    assert!(untouched());

    let java = shared.join("java").join(COMPONENT).join("bin/javaw.exe");
    std::fs::write(&java, b"JAVAW").unwrap();
    let damaged = installer.modpack().repair(&source).await;
    assert!(matches!(damaged, Err(InstallError::NewerLauncher)));

    std::fs::remove_file(&java).unwrap();
    let lost = installer.modpack().install(&source).await;
    assert!(matches!(lost, Err(InstallError::NewerLauncher)));
    assert_eq!(site.targets().len(), requests);
    assert!(untouched());
}
