use super::*;

#[tokio::test]
async fn removed_modpack_leaves_what_it_runs_on_and_is_installed_again_from_the_pack_alone() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-remove").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    std::fs::create_dir_all(instance.join("saves/world")).unwrap();
    std::fs::write(instance.join("saves/world/level.dat"), b"a world").unwrap();

    installer.modpack().remove().await.unwrap();

    assert!(!instance.exists());
    assert_eq!(installer.status(), idle(0, 0));
    assert!(matches!(
        installer.profile().await,
        Err(InstallError::NotInstalled)
    ));
    assert_eq!(
        installer.versions().installed_state().await.unwrap().action,
        PackAction::Install
    );
    assert!(root.join("shared/minecraft/1.21.1/client.jar").is_file());

    let requests = site.targets().len();
    installer.modpack().install(&source).await.unwrap();

    let asked = site.targets().split_off(requests);
    assert!(!asked.is_empty());
    assert!(
        asked
            .iter()
            .all(|page| page.starts_with("/files/") || page == "/pack/pack.zip"),
        "{asked:?}"
    );
    assert!(installer.profile().await.is_ok());
}

#[tokio::test]
async fn remove_is_refused_while_an_install_runs_and_cannot_be_cancelled() {
    let InstallerSetup {
        installer,
        site: _site,
        root: _root,
        ..
    } = installer("installer-remove-busy").await;
    {
        let _running = installer.running.claim().unwrap();
        assert!(matches!(
            installer.modpack().remove().await,
            Err(InstallError::InProgress)
        ));
    }

    let _running = installer.begin(Stop::TooLate).unwrap();
    assert!(!installer.status().cancellable);
    assert!(!installer.cancel());
}
