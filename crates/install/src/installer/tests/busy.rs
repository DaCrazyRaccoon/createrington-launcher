use super::*;

#[tokio::test]
async fn second_install_is_refused_while_one_runs() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = custom_installer("installer-twice", "1.21.1", None).await;
    let source = pack(&site);
    let running = installer.running.claim().unwrap();

    let result = installer.modpack().install(&source).await;

    assert!(matches!(result, Err(InstallError::InProgress)));
    assert!(installer.status().running);
    drop(running);
    assert!(!installer.status().running);
}

#[tokio::test]
async fn run_that_ends_is_never_seen_as_running_without_its_step() {
    let InstallerSetup {
        installer,
        site: _site,
        root: _root,
        ..
    } = installer("installer-end-as-one").await;

    for _ in 0..500 {
        let (running, _progress) = installer.begin(Stop::Possible).unwrap();
        installer.update_step(Some(Step::Pack));
        let watched = AtomicBool::new(false);
        std::thread::scope(|scope| {
            let watching = scope.spawn(|| loop {
                let status = installer.status();
                watched.store(true, Ordering::Release);
                if !status.running {
                    return status.step;
                }
                assert_eq!(status.step, Some(Step::Pack));
            });
            while !watched.load(Ordering::Acquire) {
                std::hint::spin_loop();
            }
            installer.end(running);
            assert_eq!(watching.join().unwrap(), None);
        });
    }
}

#[tokio::test]
async fn install_waits_for_another_launcher_and_says_so() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = custom_installer("installer-wait", "1.21.1", None).await;
    let installer = Arc::new(installer);
    let source = pack(&site);
    let other = SharedLock::try_claim(&root.join("shared"))
        .unwrap()
        .unwrap();

    let install = tokio::spawn({
        let installer = installer.clone();
        async move { installer.modpack().install(&source).await }
    });
    until("the installer to wait", || {
        installer.status().waiting.is_some()
    })
    .await;
    assert_eq!(
        installer.status(),
        InstallStatus {
            running: true,
            step: None,
            waiting: Some(Waiting::Launcher),
            cancellable: true,
            progress: ProgressSnapshot::default(),
        }
    );
    assert!(site.targets().is_empty());
    drop(other);

    install.await.unwrap().unwrap();
    let all = JAVA_BYTES + CLIENT_BYTES;
    assert_eq!(without_files(installer.status()), idle(all, all));
}

#[tokio::test]
async fn install_that_waits_for_another_modpack_of_this_launcher_says_so() {
    let InstallersSetup {
        installers,
        site,
        root: _root,
        ..
    } = installers("installer-wait-modpack").await;
    let first = custom_in(&installers, "First", "1.21.1", None).await;
    let second = custom_in(&installers, "Second", "1.21.1", None).await;
    let source = Arc::new(pack(&site));
    site.hold("/all.json");

    let one = tokio::spawn({
        let (first, source) = (first.clone(), source.clone());
        async move { first.modpack().install(source.as_ref()).await }
    });
    until("the request for the versions", || {
        site.asked_for("/all.json") > 0
    })
    .await;
    let two = tokio::spawn({
        let (second, source) = (second.clone(), source.clone());
        async move { second.modpack().install(source.as_ref()).await }
    });
    until("the second installer to wait", || {
        second.status().waiting.is_some()
    })
    .await;

    assert_eq!(second.status().waiting, Some(Waiting::Modpack));
    assert_eq!(first.status().waiting, None);
    site.release("/all.json");
    one.await.unwrap().unwrap();
    two.await.unwrap().unwrap();
    assert_eq!(second.status().waiting, None);
    assert_eq!(installers.shared.holding.load(Ordering::Acquire), 0);
}

#[tokio::test]
async fn a_repair_of_any_instance_is_told_while_it_runs() {
    let InstallersSetup {
        installers,
        site: _site,
        root,
        ..
    } = installers("installer-repairing").await;
    let first = installers.of(&first_instance(&root).await);
    let second = installers.of(&another_instance(&root, "Test server").await);
    assert!(!installers.is_repairing());

    let (running, _progress) = second.begin(Stop::Possible).unwrap();
    assert!(!installers.is_repairing());
    second.update(|state| state.repair = true);
    assert!(installers.is_repairing());
    second.finish(running, Ok(())).await.unwrap();

    assert!(!installers.is_repairing());
    assert!(!first.is_repairing());
}

#[tokio::test]
async fn a_run_of_any_instance_is_told_while_it_is_on_and_a_quick_change_is_none() {
    let InstallersSetup {
        installers,
        site: _site,
        root,
        ..
    } = installers("installer-any-run").await;
    let first = installers.of(&first_instance(&root).await);
    let second = installers.of(&another_instance(&root, "Test server").await);
    assert!(!installers.is_any_run_on());

    let quick = first.claim().unwrap();
    assert!(first.status().running);
    assert!(!installers.is_any_run_on());
    drop(quick);

    let (running, _progress) = second.begin(Stop::Possible).unwrap();
    assert!(installers.is_any_run_on());
    assert!(!first.is_in_a_run());
    second.finish(running, Ok(())).await.unwrap();
    assert!(!installers.is_any_run_on());

    let (removing, _progress) = first.begin(Stop::TooLate).unwrap();
    assert!(installers.is_any_run_on());
    first.end(removing);
    assert!(!installers.is_any_run_on());

    let quick = second.claim().unwrap();
    assert!(!installers.is_any_run_on());
    drop(quick);
}

#[tokio::test]
async fn game_is_refused_while_its_instance_is_removed_and_while_any_instance_is_repaired() {
    let InstallersSetup {
        installers,
        site: _site,
        root,
        ..
    } = installers("installer-game-allowed").await;
    let ours = first_instance(&root).await;
    let other = another_instance(&root, "Test server").await;
    let (first, second) = (installers.of(&ours), installers.of(&other));
    assert!(installers.game_allowed(&ours).is_ok());

    let removing = first.begin(Stop::TooLate).unwrap();
    first.update_step(Some(Step::Remove));
    assert!(matches!(
        installers.game_allowed(&ours),
        Err(InstallError::InProgress)
    ));
    assert!(installers.game_allowed(&other).is_ok());
    drop(removing);
    assert!(installers.game_allowed(&ours).is_ok());

    let (installing, _progress) = second.begin(Stop::Possible).unwrap();
    assert!(installers.game_allowed(&ours).is_ok());
    second.update(|state| state.repair = true);
    assert!(matches!(
        installers.game_allowed(&ours),
        Err(InstallError::Repairing)
    ));
    second.finish(installing, Ok(())).await.unwrap();

    assert!(installers.game_allowed(&ours).is_ok());
}

#[tokio::test]
async fn a_repair_that_is_not_allowed_is_asked_about_while_it_counts_as_repairing() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-repair-refused").await;
    let installer = installers.of(&first_instance(&root).await);
    let source = pack(&site);

    let result = installer
        .modpack()
        .repair_when(&source, || {
            assert!(installers.is_repairing());
            Err(InstallError::GameRunning)
        })
        .await;

    assert!(matches!(result, Err(InstallError::GameRunning)));
    assert!(!installers.is_repairing());
    assert!(!installer.status().running);
    assert!(site.targets().is_empty());
}

#[tokio::test]
async fn cancel_ends_an_install_that_waits_for_another_launcher() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = custom_installer("installer-cancel-wait", "1.21.1", None).await;
    let source = pack(&site);
    let other = SharedLock::try_claim(&root.join("shared"))
        .unwrap()
        .unwrap();
    assert!(!installer.cancel());

    let mut install = Box::pin(installer.modpack().install(&source));
    until_during(install.as_mut(), || installer.status().waiting.is_some()).await;
    assert!(installer.status().cancellable);
    assert!(installer.cancel());

    assert!(matches!(install.await, Err(InstallError::Cancelled)));
    assert_eq!(installer.status(), idle(0, 0));
    assert!(site.targets().is_empty());
    assert!(!installer.cancel());

    drop(other);
    installer.modpack().install(&source).await.unwrap();
    let all = JAVA_BYTES + CLIENT_BYTES;
    assert_eq!(without_files(installer.status()), idle(all, all));
}

#[tokio::test]
async fn cancel_is_refused_once_the_installed_release_is_being_replaced() {
    let InstallerSetup {
        installer,
        site: _site,
        root: _root,
        ..
    } = installer("installer-cancel-late").await;
    {
        let _running = installer.begin(Stop::Possible).unwrap();
        assert!(installer.status().cancellable);
        installer.pass_the_last_stop().unwrap();

        assert!(!installer.status().cancellable);
        assert!(!installer.cancel());
        assert!(installer.status().running);
    }

    let _running = installer.begin(Stop::Possible).unwrap();
    assert!(installer.cancel());
    assert!(installer.cancel());
    assert!(!installer.status().cancellable);
    assert!(matches!(
        installer.pass_the_last_stop(),
        Err(InstallError::Cancelled)
    ));
}

#[tokio::test]
async fn cancelled_install_keeps_its_downloads_and_the_next_one_brings_only_the_rest() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-cancel-download").await;
    let source = pack(&site);
    let instance = root.join("instances/dev");
    let staged = instance.join("pack.new");
    site.hold("/files/13");

    let mut install = Box::pin(installer.modpack().install(&source));
    until_during(install.as_mut(), || {
        site.asked_for("/files/13") == 1
            && staged.join("mods/create.jar").is_file()
            && staged.join("mods/optional.jar.disabled").is_file()
            && staged.join("shaderpacks/shader.zip").is_file()
    })
    .await;
    let status = installer.status();
    assert_eq!(status.step, Some(Step::Pack));
    assert!(status.cancellable);
    assert!(installer.cancel());

    assert!(matches!(install.await, Err(InstallError::Cancelled)));
    assert!(!installer.status().running);
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NotInstalled)
    ));
    assert!(staged.join("mods/create.jar").is_file());
    assert!(!instance.join("mods").exists());

    site.release("/files/13");
    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();

    assert_eq!(site.targets().split_off(requests), ["/files/13"]);
    assert!(instance.join("resourcepacks/faithful.zip").is_file());
    assert!(instance.join("mods/create.jar").is_file());
    assert!(!staged.exists());
    assert!(installer.profile().await.is_ok());
}
