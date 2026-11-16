use super::*;

fn custom_state(action: PackAction, loader: Option<&str>) -> PackState {
    PackState {
        action,
        installed: None,
        latest: None,
        kept: false,
        behind: false,
        game: Some(ReleaseGame::of("1.21.1", loader)),
    }
}

#[tokio::test]
async fn custom_instance_installs_plain_minecraft_without_asking_the_app() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = custom_installer("installer-custom", "1.21.1", None).await;
    let source = pack(&site);
    let instance = installer.instance.folder().to_owned();

    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        custom_state(PackAction::Install, None)
    );
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        custom_state(PackAction::Install, None)
    );
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NotInstalled)
    ));

    installer.modpack().install(&source).await.unwrap();

    assert_eq!(asked(&source), 0);
    assert!(source.slugs.lock().unwrap().is_empty());
    let all = JAVA_BYTES + CLIENT_BYTES;
    assert_eq!(without_files(installer.status()), idle(all, all));
    assert!(root.join("shared/minecraft/1.21.1/client.jar").is_file());
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        custom_state(PackAction::Play, None)
    );
    assert!(installer.record().await.unwrap().is_none());
    assert_eq!(
        std::fs::read_dir(&instance).unwrap().count(),
        1,
        "nothing but the instance file goes into the game folder"
    );
    let profile = installer.profile().await.unwrap();
    assert_eq!(profile.main_class, "net.minecraft.client.main.Main");
    assert_eq!(profile.values["version_name"], "1.21.1");
    assert!(profile.values["classpath"].ends_with("client.jar"));

    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.targets().len(), requests);
    assert_eq!(installer.status(), idle(0, 0));

    std::fs::remove_file(root.join("shared/minecraft/1.21.1/client.jar")).unwrap();
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Install
    );
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NotInstalled)
    ));
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Play
    );
    assert_eq!(asked(&source), 0);
}

#[tokio::test]
async fn custom_instance_with_a_loader_installs_it_and_a_repair_checks_everything() {
    let loader = format!("neoforge-{VERSION}");
    let InstallerSetup {
        installer,
        site,
        root: _root,
        loader_bytes,
    } = custom_installer("installer-custom-loader", "1.21.1", Some(&loader)).await;
    let source = pack(&site);

    installer.modpack().install(&source).await.unwrap();

    let all = JAVA_BYTES + CLIENT_BYTES + loader_bytes;
    assert_eq!(without_files(installer.status()), idle(all, all));
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        custom_state(PackAction::Play, Some(&loader))
    );
    let profile = installer.profile().await.unwrap();
    assert_eq!(
        profile.main_class,
        "cpw.mods.bootstraplauncher.BootstrapLauncher"
    );
    assert_eq!(profile.values["version_name"], loader);

    let requests = site.targets().len();
    installer.modpack().repair(&source).await.unwrap();
    let checked = installer.status().progress;
    assert_eq!(checked.done, checked.total);
    assert!(checked.total >= all, "every file was hashed: {checked:?}");
    assert_eq!(site.targets().len(), requests, "nothing was downloaded");
    assert_eq!(asked(&source), 0);
}

#[tokio::test]
async fn custom_instance_with_forge_installs_it_beside_neoforge_and_starts_through_its_bootstrap() {
    let loader = format!("forge-{FORGE_VERSION}");
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = custom_installer("installer-custom-forge", "1.21.1", Some(&loader)).await;
    let (mut profile, mut version, size) = forge_parts(&site, "1.21.1");
    profile["processors"] = json!([]);
    version["libraries"].as_array_mut().unwrap().truncate(1);
    let installer_bytes = publish_forge_installer(&site, "1.21.1", &profile, &version);
    let source = pack(&site);

    installer.modpack().install(&source).await.unwrap();

    let all = JAVA_BYTES + CLIENT_BYTES + size + installer_bytes;
    assert_eq!(without_files(installer.status()), idle(all, all));
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        custom_state(PackAction::Play, Some(&loader))
    );
    assert!(root.join("shared/forge/1.21.1-52.1.0.json").is_file());
    assert!(!root.join("shared/neoforge").exists());
    let profile = installer.profile().await.unwrap();
    assert_eq!(
        profile.main_class,
        "net.minecraftforge.bootstrap.ForgeBootstrap"
    );
    assert_eq!(profile.values["version_name"], "1.21.1-forge-52.1.0");
    assert!(profile.values["classpath"].contains("forge-1.21.1-52.1.0-universal.jar"));
    assert_eq!(asked(&source), 0);
}

#[tokio::test]
async fn custom_instance_with_fabric_installs_it_without_a_program_and_starts_through_knot() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = custom_installer("installer-custom-fabric", "1.21.1", Some("fabric-0.16.5")).await;
    let meta = fabric::tests::publish(&site, "0.16.5", "1.21.1");
    let source = pack(&site);

    installer.modpack().install(&source).await.unwrap();

    let all = JAVA_BYTES + CLIENT_BYTES + meta.size;
    assert_eq!(without_files(installer.status()), idle(all, all));
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        custom_state(PackAction::Play, Some("fabric-0.16.5"))
    );
    assert!(root.join("shared/fabric/0.16.5-1.21.1.json").is_file());
    assert!(!root.join("shared/neoforge").exists());
    assert!(site
        .targets()
        .iter()
        .all(|page| !page.ends_with("installer.jar")));
    let profile = installer.profile().await.unwrap();
    assert_eq!(
        profile.main_class,
        "net.fabricmc.loader.impl.launch.knot.KnotClient"
    );
    assert_eq!(
        profile.values["version_name"],
        "fabric-loader-0.16.5-1.21.1"
    );
    assert!(profile
        .jvm_arguments
        .contains(&"-DFabricMcEmu= net.minecraft.client.main.Main ".to_owned()));
    assert!(profile.values["classpath"].contains("fabric-loader-0.16.5.jar"));
    assert!(profile.values["classpath"].contains("intermediary-1.21.1.jar"));

    let requests = site.targets().len();
    installer.modpack().repair(&source).await.unwrap();
    let checked = installer.status().progress;
    assert_eq!(checked.done, checked.total);
    assert!(checked.total >= all, "every file was hashed: {checked:?}");
    assert_eq!(site.targets().len(), requests, "nothing was downloaded");

    std::fs::remove_file(
        root.join("shared/libraries/net/fabricmc/fabric-loader/0.16.5/fabric-loader-0.16.5.jar"),
    )
    .unwrap();
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Install
    );
    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(
        without_files(installer.status()),
        idle(meta.size, meta.size)
    );
    let asked_again: Vec<_> = site.targets().split_off(requests);
    assert!(
        asked_again.iter().all(
            |page| page.ends_with("profile/json") || page.ends_with("fabric-loader-0.16.5.jar")
        ),
        "{asked_again:?}"
    );
    assert!(installer.profile().await.is_ok());
    assert_eq!(asked(&source), 0);
}

#[tokio::test]
async fn custom_instance_with_quilt_installs_it_beside_fabric_and_starts_through_its_knot() {
    let loader = format!("quilt-{}", fabric::tests::QUILT_VERSION);
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = custom_installer("installer-custom-quilt", "1.21.1", Some(&loader)).await;
    let meta = fabric::tests::publish_quilt(&site, fabric::tests::QUILT_VERSION, "1.21.1");
    let source = pack(&site);

    installer.modpack().install(&source).await.unwrap();

    let all = JAVA_BYTES + CLIENT_BYTES + meta.size;
    assert_eq!(without_files(installer.status()), idle(all, all));
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        custom_state(PackAction::Play, Some(&loader))
    );
    assert!(root.join("shared/quilt/0.29.2-1.21.1.json").is_file());
    assert!(!root.join("shared/fabric").exists());
    let profile = installer.profile().await.unwrap();
    assert_eq!(profile.main_class, fabric::tests::QUILT_MAIN_CLASS);
    assert_eq!(profile.values["version_name"], "quilt-loader-0.29.2-1.21.1");
    assert!(profile.values["classpath"].contains("quilt-loader-0.29.2.jar"));
    assert!(profile.values["classpath"].contains("hashed-1.21.1.jar"));
    assert!(profile.values["classpath"].contains("intermediary-1.21.1.jar"));
    assert_eq!(asked(&source), 0);
}

#[tokio::test]
async fn fabric_made_for_another_minecraft_version_is_refused_by_name() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = custom_installer(
        "installer-custom-fabric-mismatch",
        "1.21.1",
        Some("fabric-0.16.5"),
    )
    .await;
    fabric::tests::publish(&site, "0.16.5", "1.21.4");
    site.page(
        "/meta/versions/intermediary/1.21.1",
        serde_json::to_vec(&json!([])).unwrap(),
    );
    let source = pack(&site);

    let result = installer.modpack().install(&source).await;

    assert!(matches!(
        result,
        Err(InstallError::LoaderMismatch { loader, minecraft })
            if loader == "Fabric 0.16.5" && minecraft == "1.21.1"
    ));
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Install
    );
}

#[tokio::test]
async fn custom_instance_made_for_a_loader_this_launcher_does_not_install_is_reported() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-custom-unsupported").await;
    let folder = root.join("instances").join("LiteLoader");
    std::fs::create_dir_all(&folder).unwrap();
    let stored = json!({
        "format": 1,
        "id": "liteloader-by-hand",
        "name": "LiteLoader",
        "channel": "dev",
        "origin": { "source": "custom", "minecraftVersion": "1.21.1", "loader": "liteloader-1.12.2" },
        "createdAt": 1_790_000_000,
    });
    std::fs::write(
        folder.join("instance.json"),
        serde_json::to_vec(&stored).unwrap(),
    )
    .unwrap();
    let instance = Instances::new(&root, Channel::Dev)
        .list()
        .await
        .unwrap()
        .remove(0);
    let installer = installers.new_for(&instance);
    let source = pack(&site);

    let refused = |result: Result<_, InstallError>| matches!(result, Err(InstallError::UnsupportedLoader(name)) if name == "liteloader-1.12.2");
    assert!(refused(
        installer.modpack().install(&source).await.map(|_| ())
    ));
    assert!(refused(
        installer.versions().pack_state(&source).await.map(|_| ())
    ));
    assert!(refused(installer.profile().await.map(|_| ())));
    assert_eq!(asked(&source), 0);
    assert!(site.targets().is_empty());
}
