use super::*;

async fn signed_in_at_an_app_that_is_down(answers: usize) -> (Auth, Site) {
    let (app, asked) = app_answering(vec![(503, APP_DOWN); answers]).await;
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = Setup::steve()
        .tokens(MemoryStore::holding("refresh-token"), app_store)
        .app(&app)
        .signed_in()
        .without_app_session()
        .auth();
    (auth, asked)
}

async fn hold_left(auth: &Auth) -> Option<Duration> {
    auth.session
        .read()
        .await
        .as_ref()
        .and_then(|session| session.renewal.held_until)
        .map(|held_until| held_until.saturating_duration_since(Instant::now()))
}

async fn end_the_hold(auth: &Auth) {
    let mut session = auth.session.write().await;
    session.as_mut().unwrap().renewal.held_until = Some(Instant::now());
}

#[tokio::test]
async fn failed_renewal_of_the_minecraft_session_is_not_tried_again_at_once() {
    let (server, asked) = app_answering(vec![(503, ""), (503, "")]).await;
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = left_open_overnight(&server, store, app_store);

    for _ in 0..2 {
        let error = auth.latest_pack("createrington").await.unwrap_err();
        assert!(matches!(error, ApiError::NoSession), "{error}");
    }
    assert_eq!(
        lines_of(&asked).len(),
        1,
        "the chain is not run again while the hold lasts"
    );
    assert_eq!(auth.profile().await, Some(steve()));

    end_the_hold(&auth).await;
    let error = auth.latest_pack("createrington").await.unwrap_err();
    assert!(matches!(error, ApiError::NoSession), "{error}");
    assert_eq!(lines_of(&asked).len(), 2, "the hold has passed");
}

#[test]
fn renewal_hold_doubles_from_thirty_seconds_up_to_five_minutes() {
    let mut renewal = Renewal::default();
    assert!(!renewal.is_held());
    let holds: Vec<u64> = (0..7).map(|_| renewal.failed().as_secs()).collect();
    assert_eq!(holds, [30, 60, 120, 240, 300, 300, 300]);
    assert!(renewal.is_held());

    renewal.answered();
    assert!(!renewal.is_held());
    assert_eq!(renewal.failed().as_secs(), 30);

    assert!(Renewal::after(false).is_held());
    assert!(!Renewal::after(true).is_held());
}

#[tokio::test]
async fn app_that_gives_no_session_is_asked_once_per_hold() {
    let (auth, asked) = signed_in_at_an_app_that_is_down(8).await;

    for _ in 0..5 {
        assert!(matches!(
            auth.latest_pack("createrington").await,
            Err(ApiError::NoSession)
        ));
    }

    assert_eq!(lines_of(&asked).len(), 1);
    assert!(lines_of(&asked)[0].starts_with("post /api/launcher/auth/refresh "));
    let hold = hold_left(&auth).await.unwrap();
    assert!(
        hold > Duration::from_secs(25) && hold <= Duration::from_secs(30),
        "{hold:?}"
    );
    assert_eq!(
        auth.profile().await,
        Some(steve_offline(Membership::Member))
    );

    end_the_hold(&auth).await;
    assert!(matches!(
        auth.latest_pack("createrington").await,
        Err(ApiError::NoSession)
    ));
    assert!(matches!(auth.app_access_token().await, Ok(None)));

    assert_eq!(lines_of(&asked).len(), 2);
    let hold = hold_left(&auth).await.unwrap();
    assert!(
        hold > Duration::from_secs(55) && hold <= Duration::from_secs(60),
        "{hold:?}"
    );
}

#[tokio::test]
async fn calls_waiting_behind_a_renewal_that_failed_do_not_ask_again() {
    let (auth, asked) = signed_in_at_an_app_that_is_down(8).await;

    let answers = tokio::join!(
        auth.latest_pack("createrington"),
        auth.packs(),
        auth.pack_releases("createrington", 0, 5),
        auth.resolve_pack_files(&[1]),
        auth.bearer(),
    );

    assert!(matches!(answers.0, Err(ApiError::NoSession)));
    assert!(matches!(answers.1, Err(ApiError::NoSession)));
    assert!(matches!(answers.2, Err(ApiError::NoSession)));
    assert!(matches!(answers.3, Err(ApiError::NoSession)));
    assert_eq!(answers.4, None);
    assert_eq!(lines_of(&asked).len(), 1);
}

#[tokio::test]
async fn try_again_asks_the_app_at_once_and_its_failure_holds_the_next_call() {
    let (auth, asked) = signed_in_at_an_app_that_is_down(8).await;
    auth.latest_pack("createrington").await.unwrap_err();
    assert_eq!(lines_of(&asked).len(), 1);

    let profile = auth.restore().await.unwrap();

    assert_eq!(profile, Some(steve_offline(Membership::Member)));
    assert_eq!(lines_of(&asked).len(), 2);
    assert!(matches!(
        auth.latest_pack("createrington").await,
        Err(ApiError::NoSession)
    ));
    assert_eq!(lines_of(&asked).len(), 2);
    let hold = hold_left(&auth).await.unwrap();
    assert!(
        hold > Duration::from_secs(25) && hold <= Duration::from_secs(30),
        "{hold:?}"
    );
}

#[tokio::test]
async fn app_that_answers_again_ends_the_hold() {
    let (app, asked) = app_answering(vec![
        (503, APP_DOWN),
        (200, APP_SESSION_RENEWED),
        (200, PACK),
    ])
    .await;
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = Setup::steve()
        .tokens(MemoryStore::holding("refresh-token"), app_store)
        .app(&app)
        .signed_in()
        .without_app_session()
        .auth();
    auth.latest_pack("createrington").await.unwrap_err();
    end_the_hold(&auth).await;

    let pack = auth.latest_pack("createrington").await.unwrap();

    assert_eq!(pack.version, "1.3.3");
    assert_eq!(lines_of(&asked).len(), 3);
    assert_eq!(hold_left(&auth).await, None);
    assert_eq!(auth.profile().await, Some(steve()));
}

#[tokio::test]
async fn renewal_the_app_refuses_for_the_version_is_held_like_one_it_did_not_answer() {
    let (app, asked) = app_answering(vec![(426, UPDATE_REQUIRED); 8]).await;
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = Setup::steve()
        .tokens(MemoryStore::holding("refresh-token"), app_store)
        .app(&app)
        .signed_in()
        .without_app_session()
        .auth();

    let error = auth.latest_pack("createrington").await.unwrap_err();
    assert!(matches!(error, ApiError::UpdateRequired));
    for _ in 0..4 {
        assert!(matches!(
            auth.latest_pack("createrington").await,
            Err(ApiError::NoSession)
        ));
    }

    assert_eq!(lines_of(&asked).len(), 1);
    let hold = hold_left(&auth).await.unwrap();
    assert!(
        hold > Duration::from_secs(25) && hold <= Duration::from_secs(30),
        "{hold:?}"
    );
    assert_eq!(auth.profile().await, Some(steve()));

    end_the_hold(&auth).await;
    assert!(matches!(
        auth.latest_pack("createrington").await,
        Err(ApiError::UpdateRequired)
    ));
    assert_eq!(lines_of(&asked).len(), 2);
}

#[tokio::test]
async fn challenge_mojang_refuses_is_not_run_again_until_the_hold_ends() {
    let (auth, asked) = signed_in_at_an_app_that_is_down(8).await;
    for refusal in [AuthError::MultiplayerDisabled, AuthError::MultiplayerBanned] {
        auth.session.write().await.as_mut().unwrap().renewal = Renewal::default();

        let error = auth.attach_app("abc", Err(refusal)).await.unwrap_err();

        assert!(matches!(
            error,
            AuthError::MultiplayerDisabled | AuthError::MultiplayerBanned
        ));
        assert!(matches!(
            auth.latest_pack("createrington").await,
            Err(ApiError::NoSession)
        ));
        assert!(matches!(auth.app_access_token().await, Ok(None)));
        assert!(lines_of(&asked).is_empty());
        assert!(hold_left(&auth).await.is_some());
        assert_eq!(auth.profile().await, Some(steve()));
    }
}
