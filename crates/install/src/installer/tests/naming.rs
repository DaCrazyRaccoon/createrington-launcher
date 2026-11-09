use super::*;

#[tokio::test]
async fn the_instance_is_named_after_the_project_the_app_answers() {
    let (installer, site, root, _) = installer("installer-project").await;
    let source = pack(&site);
    assert_eq!(instance_file(&root)["name"], "Createrington");
    assert_eq!(instance_file(&root).get("project"), None);

    installer.versions().pack_state(&source).await.unwrap();

    let described = instance_file(&root);
    assert_eq!(described["name"], "Createrington Pack");
    assert_eq!(described["channel"], "dev");
    assert_eq!(
        described["project"]["iconUrl"],
        "https://media.example/pack.png"
    );
    let listed = crate::instance::Instances::new(&root, launcher_core::config::Channel::Dev)
        .list()
        .await
        .unwrap();
    assert_eq!(listed[0].name, "Createrington Pack");
    assert_eq!(
        listed[0].project.as_ref().unwrap().url,
        "https://www.curseforge.com/minecraft/modpacks/createrington-pack"
    );

    source.pack.lock().unwrap().project = None;
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(instance_file(&root)["name"], "Createrington Pack");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn the_install_that_names_the_instance_is_listed_under_the_new_name_and_picture() {
    let (installer, site, root, _) = installer("installer-project-download").await;
    let source = pack(&site);
    assert_eq!(installer.instance.name, "Createrington");
    assert_eq!(installer.instance.icon_url(), None);

    installer.modpack().install(&source).await.unwrap();

    let entries = installer.shared.history.entries().await.unwrap();
    assert_eq!(entries.len(), 1);
    assert_eq!(entries[0].item.kind, DownloadKind::Modpack);
    assert_eq!(entries[0].item.name, "Createrington Pack");
    assert_eq!(
        entries[0].item.icon_url.as_deref(),
        Some("https://media.example/pack.png")
    );
    assert_eq!(
        installer.instance.shown_now().await,
        (
            "Createrington Pack".to_owned(),
            Some("https://media.example/pack.png".to_owned())
        )
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_check_and_a_run_that_describe_the_instance_at_once_both_end_well() {
    let (installer, site, root, _) = installer("installer-project-at-once").await;
    let source = pack(&site);

    let (checked, also_checked, installed) = tokio::join!(
        installer.versions().pack_state(&source),
        installer.versions().pack_state(&source),
        installer.modpack().install(&source)
    );

    checked.unwrap();
    also_checked.unwrap();
    installed.unwrap();
    assert_eq!(instance_file(&root)["name"], "Createrington Pack");
    assert!(!root.join("instances/dev/instance.json.part").exists());
    let _ = std::fs::remove_dir_all(&root);
}

/// The instances of `root` with the one a channel gets by itself, whose folder waits for its name.
async fn created_instance(root: &Path) -> (Instances, Instance) {
    let instances = Instances::new(root, Channel::Dev);
    let created = instances.list().await.unwrap().remove(0);
    assert_eq!(created.folder(), root.join("instances/Createrington"));
    (instances, created)
}

#[tokio::test]
async fn the_folder_of_the_created_instance_is_named_after_the_modpack_before_the_install() {
    let (installers, site, root, _) = installers("installer-name-folder").await;
    let source = pack(&site);
    let (instances, created) = created_instance(&root).await;
    let before = installers.of(&created);

    before.versions().pack_state(&source).await.unwrap();

    let named = instances.find(&created.id).await.unwrap();
    let folder = root.join("instances/Createrington Pack");
    assert_eq!(named.folder(), folder);
    assert_eq!(named.name, "Createrington Pack");
    assert!(matches!(
        before.modpack().install(&source).await,
        Err(InstallError::InProgress)
    ));
    assert!(matches!(before.claim(), Err(InstallError::InProgress)));
    assert!(!created.folder().exists());

    let installer = installers.of(&named);
    assert!(!Arc::ptr_eq(&installer, &before));
    installer.modpack().install(&source).await.unwrap();
    installer.versions().pack_state(&source).await.unwrap();

    assert!(folder.join("mods/create.jar").is_file());
    assert_eq!(instances.find(&created.id).await.unwrap(), named);
    assert_eq!(
        std::fs::read_dir(root.join("instances")).unwrap().count(),
        1
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_folder_that_was_installed_into_keeps_its_name() {
    let (installers, site, root, _) = installers("installer-name-installed").await;
    let source = pack(&site);
    let (instances, created) = created_instance(&root).await;
    assert!(created.waits_for_its_name());
    let installer = installers.of(&created);

    installer.modpack().install(&source).await.unwrap();
    installer.versions().pack_state(&source).await.unwrap();

    let installed = instances.find(&created.id).await.unwrap();
    assert_eq!(installed.name, "Createrington Pack");
    assert_eq!(installed.folder(), created.folder());
    assert!(!installed.waits_for_its_name());
    assert!(created.folder().join("mods/create.jar").is_file());
    assert!(Arc::ptr_eq(&installer, &installers.of(&installed)));
    installer.modpack().repair(&source).await.unwrap();

    std::fs::remove_file(created.folder().join("pack.json")).unwrap();
    let started_again = Installers::with(fresh_shared(
        &root,
        instances.clone(),
        ProjectCache::in_memory().unwrap(),
    ));
    let without_record = started_again.of(&installed);
    without_record.versions().pack_state(&source).await.unwrap();

    let still = instances.find(&created.id).await.unwrap();
    assert_eq!(still.folder(), created.folder());
    assert!(created.folder().join("mods/create.jar").is_file());
    assert!(without_record.claim().is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_folder_is_not_named_while_something_works_in_it() {
    let (installers, site, root, _) = installers("installer-name-claimed").await;
    let source = pack(&site);
    let (instances, created) = created_instance(&root).await;
    let installer = installers.of(&created);
    let folder_now = || async {
        instances
            .find(&created.id)
            .await
            .unwrap()
            .folder()
            .to_owned()
    };

    let running = installer.running.claim().unwrap();
    installer.versions().pack_state(&source).await.unwrap();
    assert_eq!(folder_now().await, created.folder());
    drop(running);

    let staging = created.folder().join("pack.new");
    std::fs::create_dir_all(&staging).unwrap();
    installer.versions().pack_state(&source).await.unwrap();
    assert_eq!(folder_now().await, created.folder());
    std::fs::remove_dir(&staging).unwrap();

    installer.versions().pack_state(&source).await.unwrap();
    assert_eq!(
        folder_now().await,
        root.join("instances/Createrington Pack")
    );
    let _ = std::fs::remove_dir_all(&root);
}
