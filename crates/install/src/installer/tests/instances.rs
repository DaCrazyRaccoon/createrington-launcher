use super::*;

#[tokio::test]
async fn install_from_before_there_were_instances_is_started_without_a_download() {
    let (installers, site, root, _) = installers("installer-adopted").await;
    let source = pack(&site);
    let before = first_instance(&root).await;
    installers
        .of(&before)
        .modpack()
        .install(&source)
        .await
        .unwrap();
    std::fs::remove_file(before.folder().join("instance.json")).unwrap();
    let kept = files_in(before.folder());

    let adopted = first_instance(&root).await;

    assert_eq!(adopted.folder(), before.folder());
    assert_ne!(adopted.id, before.id);
    let installer = installers.of(&adopted);
    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.requests().len(), requests);
    assert!(installer.profile().await.is_ok());
    let mut now = files_in(adopted.folder());
    now.retain(|(name, _)| name != Path::new("instance.json"));
    assert_eq!(now, kept);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn two_instances_in_one_data_folder_do_not_touch_each_other() {
    let (installers, site, root, _) = installers("installer-two").await;
    let source = pack(&site);
    let first = first_instance(&root).await;
    let second = another_instance(&root, "Createrington").await;
    assert_eq!(second.folder(), root.join("instances/Createrington"));

    installers
        .of(&first)
        .modpack()
        .install(&source)
        .await
        .unwrap();

    assert!(first.folder().join("mods/create.jar").is_file());
    assert_eq!(std::fs::read_dir(second.folder()).unwrap().count(), 1);
    let untouched = installers.of(&second);
    assert_eq!(
        untouched.versions().installed_state().await.unwrap().action,
        PackAction::Install
    );
    assert!(matches!(
        untouched.profile().await,
        Err(InstallError::NotInstalled)
    ));

    std::fs::write(first.folder().join("mods/own.jar"), b"the player's own").unwrap();
    let before = files_in(first.folder());
    let requests = site.requests().len();
    installers
        .of(&second)
        .modpack()
        .install(&source)
        .await
        .unwrap();

    let asked = site.requests().split_off(requests);
    assert!(
        asked
            .iter()
            .all(|page| page.starts_with("/files/") || page == "/pack/pack.zip"),
        "{asked:?}"
    );
    assert!(second.folder().join("mods/create.jar").is_file());
    assert!(!second.folder().join("mods/own.jar").exists());
    assert_eq!(files_in(first.folder()), before);

    let kept = files_in(second.folder());
    installers.remove(&first).await.unwrap();

    assert!(!first.folder().exists());
    assert_eq!(files_in(second.folder()), kept);
    let requests = site.requests().len();
    installers
        .of(&second)
        .modpack()
        .install(&source)
        .await
        .unwrap();
    assert_eq!(site.requests().len(), requests);
    assert!(installers.of(&second).profile().await.is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn two_instances_install_at_the_same_time_and_one_is_cancelled_alone() {
    let (installers, site, root, _) = installers("installer-two-running").await;
    let source = pack(&site);
    let first = first_instance(&root).await;
    let second = another_instance(&root, "Second").await;
    let (one, other) = (installers.of(&first), installers.of(&second));
    let asked_for = |page: &str| {
        let requests = site.requests();
        requests.iter().filter(|request| *request == page).count()
    };
    site.hold("/files/13");

    let (stopped, finished, ()) = tokio::join!(
        one.modpack().install(&source),
        other.modpack().install(&source),
        async {
            until(|| asked_for("/files/13") == 2).await;
            for id in [&first.id, &second.id] {
                let status = installers.status(id);
                assert!(status.running);
                assert_eq!(status.waiting, None);
                assert_eq!(status.step, Some(Step::Pack));
            }
            assert!(installers.cancel(&first.id));
            until(|| !installers.status(&first.id).running).await;
            assert!(installers.status(&second.id).running);
            site.release("/files/13");
        }
    );

    assert!(matches!(stopped, Err(InstallError::Cancelled)));
    finished.unwrap();
    assert!(!first.folder().join("mods").exists());
    assert!(matches!(
        one.profile().await,
        Err(InstallError::NotInstalled)
    ));
    assert!(second.folder().join("mods/create.jar").is_file());
    assert!(other.profile().await.is_ok());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn an_instance_keeps_its_installer_until_it_is_removed() {
    let (installers, site, root, _) = installers("installer-of").await;
    let source = pack(&site);
    let instance = first_instance(&root).await;
    let other = another_instance(&root, "Other").await;
    assert_eq!(installers.status(&instance.id), idle(0, 0));
    assert!(!installers.cancel(&instance.id));

    let installer = installers.of(&instance);
    assert!(Arc::ptr_eq(&installer, &installers.of(&instance)));
    assert!(!Arc::ptr_eq(&installer, &installers.of(&other)));

    installer.modpack().install(&source).await.unwrap();
    assert_ne!(installers.status(&instance.id), idle(0, 0));
    assert_eq!(installers.status(&instance.id), installer.status());
    assert_eq!(installers.status(&other.id), idle(0, 0));

    installers.remove(&instance).await.unwrap();

    assert!(!instance.folder().exists());
    assert_eq!(installers.status(&instance.id), idle(0, 0));
    assert!(!Arc::ptr_eq(&installer, &installers.of(&instance)));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn instance_whose_folder_was_renamed_is_installed_into_where_it_is_now() {
    let (installers, site, root, _) = installers("installer-renamed").await;
    let source = pack(&site);
    let instance = first_instance(&root).await;
    let before = installers.of(&instance);
    before.modpack().install(&source).await.unwrap();
    let renamed = root.join("instances").join("renamed by hand");
    std::fs::rename(instance.folder(), &renamed).unwrap();
    let instances = Instances::new(&root, Channel::Dev);
    let moved = instances.find(&instance.id).await.unwrap();
    assert_eq!(moved.folder(), renamed);

    let installer = installers.of(&moved);

    assert!(!Arc::ptr_eq(&installer, &before));
    assert!(Arc::ptr_eq(&installer, &installers.of(&moved)));
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Play
    );
    let requests = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.requests().len(), requests);
    assert!(installer.profile().await.is_ok());
    assert!(!root.join("instances/dev").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn instance_of_a_newer_launcher_is_refused_before_anything_is_asked_and_can_be_removed() {
    let (installers, site, root, _) = installers("installer-newer-instance").await;
    let source = pack(&site);
    let folder = root.join("instances/dev");
    std::fs::create_dir_all(&folder).unwrap();
    let newer = json!({
        "format": 2,
        "id": "made-by-a-newer-launcher",
        "name": "Createrington",
        "channel": "dev",
        "origin": { "source": "createrington" },
        "createdAt": 1_790_000_000,
    });
    std::fs::write(folder.join("instance.json"), newer.to_string()).unwrap();
    let instances = Instances::new(&root, Channel::Dev);
    let instance = instances.list().await.unwrap().remove(0);
    let installer = installers.of(&instance);
    let requests = site.requests().len();

    let refused = [
        installer.modpack().install(&source).await,
        installer.modpack().install_newest(&source).await,
        installer.modpack().install_release(&source, "1.0.0").await,
        installer.modpack().repair(&source).await,
    ];

    for result in refused {
        assert!(matches!(result, Err(InstallError::NewerLauncher)));
    }
    assert!(matches!(
        installer.versions().pack_state(&source).await,
        Err(InstallError::NewerLauncher)
    ));
    assert!(matches!(
        installer.versions().installed_state().await,
        Err(InstallError::NewerLauncher)
    ));
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NewerLauncher)
    ));
    assert_eq!(asked(&source), 0);
    assert_eq!(site.requests().len(), requests);
    assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);

    installers.remove(&instance).await.unwrap();
    assert!(!folder.exists());
    let _ = std::fs::remove_dir_all(&root);
}
