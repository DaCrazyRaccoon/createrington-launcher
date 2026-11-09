use super::*;

/// The slugs the fake app was asked about a release of, in order.
fn asked_latest(source: &FakeSource) -> Vec<String> {
    source.slugs.lock().unwrap().clone()
}

#[tokio::test]
async fn installed_release_is_ready_while_the_app_cannot_be_asked() {
    let (installer, site, root, _) = installer("installer-pack-offline").await;
    let source = pack(&site);

    unreachable(&source, true);
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::AppUnavailable)
    ));
    assert!(site.requests().is_empty());

    unreachable(&source, false);
    installer.modpack().install(&source).await.unwrap();
    let requests = site.requests().len();

    unreachable(&source, true);
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(site.requests().len(), requests);
    assert!(installer.profile().await.is_ok());

    unreachable(&source, false);
    for status in [502, 503, 429] {
        *source.refusal.lock().unwrap() = Some((status, None));
        installer.modpack().install(&source).await.unwrap();
    }
    assert_eq!(site.requests().len(), requests);

    std::fs::remove_file(root.join("instances/dev/mods/create.jar")).unwrap();
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::RateLimited { wait: None })
    ));
    *source.refusal.lock().unwrap() = Some((503, None));
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::App(_))
    ));
    *source.refusal.lock().unwrap() = None;
    unreachable(&source, true);
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::AppUnavailable)
    ));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn pack_state_names_the_main_action_and_downloads_nothing() {
    let (installer, site, root, _) = installer("installer-pack-state").await;
    let source = pack(&site);
    let release = source.pack.lock().unwrap().version.clone();
    let state = |action, installed: Option<&str>, latest: Option<&str>| PackState {
        action,
        installed: installed.map(str::to_owned),
        latest: latest.map(str::to_owned),
        kept: false,
        behind: action == PackAction::Update,
        game: installed.or(latest).and(neoforge_game()),
    };

    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Install, None, Some(&release))
    );
    unreachable(&source, true);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Install, None, None)
    );
    let questions = asked(&source);
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        state(PackAction::Install, None, None)
    );
    assert_eq!(asked(&source), questions);
    assert!(site.requests().is_empty());

    unreachable(&source, false);
    installer.modpack().install(&source).await.unwrap();
    let requests = site.requests().len();
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Play, Some(&release), Some(&release))
    );
    unreachable(&source, true);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Play, Some(&release), None)
    );

    let questions = asked(&source);
    assert_eq!(
        installer.versions().installed_state().await.unwrap(),
        state(PackAction::Play, Some(&release), None)
    );
    assert_eq!(asked(&source), questions);

    unreachable(&source, false);
    let source = released_as(source, &release, 9020000);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Update, Some(&release), Some(&release))
    );
    let source = released_as(source, "1.3.4", 9020000);
    assert_eq!(
        installer.versions().pack_state(&source).await.unwrap(),
        state(PackAction::Update, Some(&release), Some("1.3.4"))
    );
    *source.refusal.lock().unwrap() = Some((404, Some(ErrorCode::PackUnavailable)));
    assert!(matches!(
        installer.versions().pack_state(&source).await,
        Err(InstallError::NoPack)
    ));
    assert_eq!(site.requests().len(), requests);
    assert!(!root.join("instances/dev/pack.new").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn the_newest_release_is_asked_once_a_minute_and_shared_by_checks_and_runs() {
    let (installers, site, root, _) =
        installers_remembering("installer-latest-remembered", Duration::from_secs(60)).await;
    let source = pack(&site);
    let installer = installers.new_for(&first_instance(&root).await);
    let twin = installers.new_for(&another_instance(&root, "Twin").await);

    let first = installer.versions().pack_state(&source).await.unwrap();
    installer.versions().pack_state(&source).await.unwrap();
    twin.versions().pack_state(&source).await.unwrap();
    installer.modpack().install(&source).await.unwrap();
    let after = installer.versions().pack_state(&source).await.unwrap();

    assert_eq!(asked_latest(&source).len(), 1);
    assert_eq!(first.action, PackAction::Install);
    assert_eq!(after.action, PackAction::Play);
    assert_eq!(after.installed, first.latest);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_release_prepared_meanwhile_shows_once_the_last_answer_is_old() {
    let (installers, site, root, _) =
        installers_remembering("installer-latest-renewed", Duration::from_millis(500)).await;
    let installer = installers.new_for(&first_instance(&root).await);
    let source = pack(&site);
    let before = installer.versions().pack_state(&source).await.unwrap();
    let source = released_as(source, "9.9.9", 9_099_999);

    let meanwhile = installer.versions().pack_state(&source).await.unwrap();
    tokio::time::sleep(Duration::from_millis(600)).await;
    let after = installer.versions().pack_state(&source).await.unwrap();

    assert_eq!(meanwhile.latest, before.latest);
    assert_eq!(after.latest.as_deref(), Some("9.9.9"));
    assert_eq!(asked_latest(&source).len(), 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn an_app_that_did_not_answer_is_asked_again_right_away() {
    let (installers, site, root, _) =
        installers_remembering("installer-latest-unanswered", Duration::from_secs(60)).await;
    let installer = installers.new_for(&first_instance(&root).await);
    let source = pack(&site);
    unreachable(&source, true);

    let unanswered = installer.versions().pack_state(&source).await.unwrap();
    unreachable(&source, false);
    let answered = installer.versions().pack_state(&source).await.unwrap();
    installer.versions().pack_state(&source).await.unwrap();

    assert_eq!(unanswered.latest, None);
    assert!(answered.latest.is_some());
    assert_eq!(asked_latest(&source).len(), 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn checks_that_meet_on_an_empty_memo_ask_the_app_once() {
    let (installers, site, root, _) =
        installers_remembering("installer-latest-at-once", Duration::from_secs(60)).await;
    let source = pack(&site);
    source.slow.store(true, Ordering::SeqCst);
    let installer = installers.new_for(&first_instance(&root).await);
    let twin = installers.new_for(&another_instance(&root, "Twin").await);

    let (one, two, three) = tokio::join!(
        installer.versions().pack_state(&source),
        twin.versions().pack_state(&source),
        installer.versions().pack_state(&source)
    );

    let latest = one.unwrap().latest;
    assert!(latest.is_some());
    assert_eq!(two.unwrap().latest, latest);
    assert_eq!(three.unwrap().latest, latest);
    assert_eq!(asked_latest(&source).len(), 1);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn an_answer_that_does_not_come_lets_each_asker_ask_on_its_own() {
    let (installers, site, root, _) = installers_remembering(
        "installer-latest-at-once-unanswered",
        Duration::from_secs(60),
    )
    .await;
    let source = pack(&site);
    source.slow.store(true, Ordering::SeqCst);
    unreachable(&source, true);
    let installer = installers.new_for(&first_instance(&root).await);
    let twin = installers.new_for(&another_instance(&root, "Twin").await);

    let (one, two) = tokio::join!(
        installer.versions().pack_state(&source),
        twin.versions().pack_state(&source)
    );

    assert_eq!(one.unwrap().latest, None);
    assert_eq!(two.unwrap().latest, None);
    assert_eq!(asked_latest(&source).len(), 2);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn pack_is_asked_for_by_the_slug_of_its_instance_and_one_no_longer_offered_is_gone() {
    let (installers, site, root, _) = installers("installer-pack-slug").await;
    let mut instance = first_instance(&root).await;
    instance.origin = Origin::Createrington {
        slug: "test-server".into(),
    };
    let installer = installers.new_for(&instance);
    let source = pack(&site);

    installer.modpack().install(&source).await.unwrap();

    let slugs = source.slugs.lock().unwrap().clone();
    assert!(!slugs.is_empty());
    assert!(slugs.iter().all(|slug| slug == "test-server"), "{slugs:?}");

    *source.refusal.lock().unwrap() = Some((404, Some(ErrorCode::PackNotFound)));
    let requests = site.requests().len();
    assert!(matches!(
        installer.versions().pack_state(&source).await,
        Err(InstallError::PackGone)
    ));
    assert!(matches!(
        installer.modpack().install(&source).await,
        Err(InstallError::PackGone)
    ));
    assert_eq!(site.requests().len(), requests);
    let _ = std::fs::remove_dir_all(&root);
}
