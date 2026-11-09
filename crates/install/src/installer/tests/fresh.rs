use super::*;

#[tokio::test]
async fn install_brings_java_and_the_client_and_then_asks_the_servers_nothing() {
    let (installer, site, root, _) = installer("installer-all").await;
    assert_eq!(installer.status(), idle(0, 0));

    installer
        .modpack()
        .install_game("1.21.1", None, Some(21))
        .await
        .unwrap();

    let shared = root.join("shared");
    let javaw = shared.join("java").join(COMPONENT).join("bin/javaw.exe");
    assert_eq!(std::fs::read(javaw).unwrap(), b"javaw");
    assert!(shared.join("minecraft/1.21.1/client.jar").is_file());
    let all = JAVA_BYTES + CLIENT_BYTES;
    assert_eq!(without_files(installer.status()), idle(all, all));

    let requests = site.requests().len();
    installer
        .modpack()
        .install_game("1.21.1", None, None)
        .await
        .unwrap();
    assert_eq!(site.requests().len(), requests);
    assert_eq!(installer.status(), idle(0, 0));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn check_counts_every_file_of_the_parts_it_hashes() {
    let (installer, _site, root, _) = installer("installer-check-files").await;
    installer
        .modpack()
        .install_game("1.21.1", None, Some(21))
        .await
        .unwrap();
    let shared = root.join("shared");
    let java = java::recorded(&shared, COMPONENT).await.unwrap().unwrap();
    let client = minecraft::recorded(&shared, "1.21.1")
        .await
        .unwrap()
        .unwrap();
    let every_file = (java.files.len() + client.files.len()) as u64;
    let progress = Progress::new();

    installer
        .runtime()
        .check(&shared, &game("1.21.1", None), &progress)
        .await
        .unwrap();

    let checked = progress.snapshot();
    let all = java.size() + client.size();
    assert_eq!((checked.done, checked.total), (all, all));
    assert_eq!(
        (checked.files_done, checked.files_total),
        (every_file, every_file)
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn only_the_missing_part_is_installed() {
    let (installer, site, root, _) = installer("installer-part").await;
    installer
        .modpack()
        .install_game("1.21.1", None, None)
        .await
        .unwrap();
    let shared = root.join("shared");
    std::fs::remove_file(shared.join("java").join(format!("{COMPONENT}.json"))).unwrap();
    let requests = site.requests().len();

    installer
        .modpack()
        .install_game("1.21.1", None, None)
        .await
        .unwrap();

    assert_eq!(
        without_files(installer.status()),
        idle(JAVA_BYTES, JAVA_BYTES)
    );
    let asked: Vec<_> = site.requests().split_off(requests);
    assert_eq!(asked, ["/all.json", "/runtime/manifest.json"]);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn installed_game_has_a_launch_profile() {
    let (installer, _site, root, _) = installer("installer-profile").await;
    assert!(matches!(
        installer.runtime().profile_of(&game("1.21.1", None)).await,
        Err(InstallError::NotInstalled)
    ));

    installer
        .modpack()
        .install_game("1.21.1", None, None)
        .await
        .unwrap();
    let profile = installer
        .runtime()
        .profile_of(&game("1.21.1", None))
        .await
        .unwrap();

    let shared = root.join("shared");
    assert!(profile
        .java
        .starts_with(shared.join("java").join(COMPONENT)));
    assert_eq!(profile.main_class, "net.minecraft.client.main.Main");
    assert_eq!(profile.jvm_arguments, ["-cp", "${classpath}"]);
    assert_eq!(profile.game_arguments, ["--version", "${version_name}"]);
    assert!(profile.values["classpath"].ends_with("client.jar"));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn damaged_game_is_repaired_by_the_next_install() {
    let (installer, _site, root, _) = installer("installer-damaged").await;
    installer
        .modpack()
        .install_game("1.21.1", None, None)
        .await
        .unwrap();
    let client = root.join("shared/minecraft/1.21.1/client.jar");
    std::fs::remove_file(&client).unwrap();

    assert!(matches!(
        installer.runtime().profile_of(&game("1.21.1", None)).await,
        Err(InstallError::NotInstalled)
    ));
    installer
        .modpack()
        .install_game("1.21.1", None, None)
        .await
        .unwrap();

    assert!(client.is_file());
    assert!(installer
        .runtime()
        .profile_of(&game("1.21.1", None))
        .await
        .is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn version_mojang_does_not_know_is_reported() {
    let (installer, _site, root, _) = installer("installer-unknown").await;

    let result = installer.modpack().install_game("1.99", None, None).await;

    assert!(matches!(result, Err(InstallError::UnknownVersion(id)) if id == "1.99"));
    assert_eq!(installer.status(), idle(0, 0));
    let _ = std::fs::remove_dir_all(&root);
}
