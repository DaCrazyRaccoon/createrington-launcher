use super::*;

#[tokio::test]
async fn app_token_is_not_waited_for_while_nobody_is_signed_in() {
    let auth = Arc::new(Setup::nobody().auth());
    let (flow, _) = waiting_sign_in(&auth).await;

    let token = tokio::time::timeout(Duration::from_secs(1), auth.app_access_token()).await;
    assert!(matches!(token, Ok(Ok(None))));

    auth.cancel_sign_in();
    assert!(matches!(flow.await.unwrap(), Err(AuthError::Cancelled)));
}

#[tokio::test]
async fn token_the_app_no_longer_takes_is_renewed_once_without_a_new_sign_in() {
    let invalid =
        r#"{"success":false,"message":"x","error":{"statusCode":401,"code":"INVALID_TOKEN"}}"#;
    let (app, asked) = app_answering(vec![
        (401, invalid),
        (200, APP_SESSION_RENEWED),
        (200, PACK),
    ])
    .await;
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = Setup::steve()
        .tokens(MemoryStore::holding("refresh-token"), app_store.clone())
        .app(&app)
        .signed_in()
        .auth();

    let pack = auth.latest_pack("createrington").await.unwrap();

    assert_eq!(pack.version, "1.3.3");
    let asked = lines_of(&asked);
    assert_eq!(asked.len(), 3, "{asked:?}");
    assert!(
        asked[0].starts_with("get /api/launcher/packs/createrington/latest ")
            && asked[0].ends_with("as app-token")
    );
    assert!(asked[1].starts_with("post /api/launcher/auth/refresh "));
    assert!(asked[2].ends_with("as app-token-2"));
    assert_eq!(
        app_store.token().as_deref(),
        Some("abc:app-refresh-token-2")
    );
    assert_eq!(auth.profile().await, Some(steve()));
}

#[tokio::test]
async fn minecraft_session_that_ran_out_is_renewed_once_before_the_app_session() {
    let (server, asked) = app_answering(vec![
        (200, MICROSOFT_TOKENS),
        (200, XBOX_TOKEN),
        (200, XBOX_TOKEN),
        (200, MINECRAFT_LOGIN),
        (200, MINECRAFT_PROFILE),
        (200, APP_SESSION_RENEWED),
        (200, PACK),
    ])
    .await;
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = left_open_overnight(&server, store.clone(), app_store.clone());

    let pack = auth.latest_pack("createrington").await.unwrap();

    assert_eq!(pack.version, "1.3.3");
    let requests = paths(&asked);
    let asked = lines_of(&asked);
    assert_eq!(
        requests,
        [
            "post /token",
            "post /user/authenticate",
            "post /xsts/authorize",
            "post /authentication/login_with_xbox",
            "get /minecraft/profile",
            "post /api/launcher/auth/refresh",
            "get /api/launcher/packs/createrington/latest",
        ]
    );
    assert!(asked[6].ends_with("as app-token-2"), "{asked:?}");
    assert_eq!(store.loads.load(Ordering::SeqCst), 1);
    assert_eq!(store.token().as_deref(), Some("refresh-token-2"));
    assert_eq!(
        app_store.token().as_deref(),
        Some("abc:app-refresh-token-2")
    );
    assert_eq!(
        auth.access_token().await.as_deref(),
        Some("minecraft-token-2")
    );
    assert_eq!(auth.profile().await, Some(steve()));
    assert_eq!(auth.step(), None);
}

#[tokio::test]
async fn minecraft_session_microsoft_no_longer_renews_signs_the_player_out() {
    let (server, asked) = app_answering(vec![(400, DEAD_GRANT)]).await;
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = left_open_overnight(&server, store.clone(), app_store.clone());

    let error = auth.latest_pack("createrington").await.unwrap_err();

    assert!(
        matches!(error, ApiError::SignedOut { code: None }),
        "{error}"
    );
    assert_eq!(lines_of(&asked).len(), 1);
    assert_eq!(auth.profile().await, None);
    assert_eq!(store.token(), None);
    assert_eq!(app_store.token(), None);
    assert_eq!(auth.step(), None);
}

#[tokio::test]
async fn minecraft_session_without_a_stored_refresh_token_signs_the_player_out() {
    let (server, asked) = app_answering(vec![]).await;
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = left_open_overnight(&server, MemoryStore::default(), app_store.clone());
    auth.publish(Some(Membership::Member));
    let mut changes = auth.membership_changes();
    changes.borrow_and_update();

    let error = auth.latest_pack("createrington").await.unwrap_err();

    assert!(
        matches!(error, ApiError::SignedOut { code: None }),
        "{error}"
    );
    assert_eq!(lines_of(&asked).len(), 0);
    assert_eq!(auth.profile().await, None);
    assert_eq!(app_store.token(), None);
    assert!(changes.has_changed().unwrap());
    assert_eq!(*changes.borrow_and_update(), None);
}

#[tokio::test]
async fn releases_are_asked_for_by_page_as_the_player() {
    let releases = r#"{"success":true,"data":{"releases":[],"pagination":{"page":1,"limit":5,"total":0,"totalPages":0}}}"#;
    let (app, asked) = app_answering(vec![(200, releases)]).await;
    let auth = Setup::steve()
        .tokens(
            MemoryStore::holding("refresh-token"),
            MemoryStore::holding("abc:app-refresh-token"),
        )
        .app(&app)
        .signed_in()
        .auth();

    let page = auth.pack_releases("createrington", 1, 5).await.unwrap();

    assert!(page.releases.is_empty());
    assert_eq!(page.pagination.page, 1);
    let asked = lines_of(&asked);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(
        asked[0].starts_with("get /api/launcher/packs/createrington/releases?page=1&limit=5 ")
            && asked[0].ends_with("as app-token")
    );
}

#[tokio::test]
async fn packs_on_offer_are_asked_for_as_the_player() {
    let packs = r#"{"success":true,"data":{"packs":[{"slug":"test-server","source":"sandbox","name":"Test server","summary":null,"iconUrl":null,"server":null,"latest":null}]}}"#;
    let (app, asked) = app_answering(vec![(200, packs)]).await;
    let auth = Setup::steve()
        .tokens(
            MemoryStore::holding("refresh-token"),
            MemoryStore::holding("abc:app-refresh-token"),
        )
        .app(&app)
        .signed_in()
        .auth();

    let offered = auth.packs().await.unwrap();

    assert_eq!(offered.len(), 1);
    assert_eq!(offered[0].slug, "test-server");
    let asked = lines_of(&asked);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(
        asked[0].starts_with("get /api/launcher/packs ") && asked[0].ends_with("as app-token"),
        "{asked:?}"
    );
}

const TEST_SERVER_OFFER: &str = r#"{"success":true,"data":{"packs":[{"slug":"test-server","source":"sandbox","name":"Test server","summary":null,"iconUrl":null,"server":null,"latest":null}]}}"#;

#[tokio::test]
async fn packs_on_offer_serve_again_without_asking_the_app() {
    let (app, asked) = app_answering(vec![(200, TEST_SERVER_OFFER)]).await;
    let auth = Setup::steve()
        .tokens(
            MemoryStore::holding("refresh-token"),
            MemoryStore::holding("abc:app-refresh-token"),
        )
        .app(&app)
        .signed_in()
        .auth();

    let (first, second) = tokio::join!(auth.packs(), auth.packs());
    let third = auth.packs().await.unwrap();

    assert_eq!(first.unwrap()[0].slug, "test-server");
    assert_eq!(second.unwrap()[0].slug, "test-server");
    assert_eq!(third[0].slug, "test-server");
    let asked = lines_of(&asked);
    assert_eq!(asked.len(), 1, "one question for three askers: {asked:?}");
}

#[tokio::test]
async fn packs_the_app_failed_to_offer_are_asked_for_again() {
    let down = r#"{"success":false,"error":{"message":"down"}}"#;
    let (app, asked) = app_answering(vec![(503, down), (200, TEST_SERVER_OFFER)]).await;
    let auth = Setup::steve()
        .tokens(
            MemoryStore::holding("refresh-token"),
            MemoryStore::holding("abc:app-refresh-token"),
        )
        .app(&app)
        .signed_in()
        .auth();

    assert!(auth.packs().await.is_err());
    let offered = auth.packs().await.unwrap();

    assert_eq!(offered[0].slug, "test-server");
    assert_eq!(lines_of(&asked).len(), 2);
}

#[tokio::test]
async fn packs_offered_to_a_member_are_not_served_once_the_app_turned_the_player_away() {
    let (app, asked) = app_answering(vec![(200, TEST_SERVER_OFFER)]).await;
    let auth = Setup::steve()
        .tokens(
            MemoryStore::holding("refresh-token"),
            MemoryStore::holding("abc:app-refresh-token"),
        )
        .app(&app)
        .signed_in()
        .auth();
    auth.packs().await.unwrap();

    auth.turn_away(&steve().uuid, Membership::Banned).await;
    let refused = auth.packs().await;

    assert!(
        refused.is_err(),
        "the offer to the member is not the banned player's"
    );
    assert_eq!(
        lines_of(&asked).len(),
        1,
        "a banned player has no app session to ask with"
    );
}

#[tokio::test]
async fn call_the_app_refuses_for_the_version_asks_for_an_update_and_keeps_the_player() {
    let (app, asked) = app_answering(vec![(426, UPDATE_REQUIRED)]).await;
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = Setup::steve()
        .tokens(store.clone(), app_store.clone())
        .app(&app)
        .signed_in()
        .auth();

    let error = auth.latest_pack("createrington").await.unwrap_err();

    assert!(matches!(error, ApiError::UpdateRequired));
    let asked = lines_of(&asked);
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert_eq!(auth.profile().await, Some(steve()));
    assert_eq!(store.token().as_deref(), Some("refresh-token"));
    assert_eq!(app_store.token().as_deref(), Some("abc:app-refresh-token"));
}

#[tokio::test]
async fn renewal_the_app_refuses_for_the_version_asks_for_an_update() {
    let (app, _asked) = app_answering(vec![(426, UPDATE_REQUIRED)]).await;
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = Setup::steve()
        .tokens(store.clone(), app_store.clone())
        .app(&app)
        .signed_in()
        .without_app_session()
        .auth();

    let error = auth.latest_pack("createrington").await.unwrap_err();

    assert!(matches!(error, ApiError::UpdateRequired));
    assert_eq!(auth.profile().await, Some(steve()));
    assert_eq!(store.token().as_deref(), Some("refresh-token"));
    assert_eq!(app_store.token().as_deref(), Some("abc:app-refresh-token"));
}

#[tokio::test]
async fn pack_is_not_asked_for_without_an_app_session() {
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = Setup::steve()
        .tokens(store, app_store)
        .signed_in()
        .without_app_session()
        .auth();
    auth.restore().await.unwrap();

    assert!(matches!(
        auth.latest_pack("createrington").await,
        Err(ApiError::NoSession)
    ));
    assert!(matches!(
        auth.resolve_pack_files(&[1]).await,
        Err(ApiError::NoSession)
    ));
}

#[tokio::test]
async fn app_token_is_handed_out_only_while_it_lasts() {
    let auth = Setup::steve().signed_in().minecraft_token_ran_out().auth();
    let token = auth.app_access_token().await.unwrap();
    assert_eq!(token.as_deref(), Some("app-token"));

    {
        let mut session = auth.session.write().await;
        let session = session.as_mut().unwrap();
        session.expires_at = Instant::now() + Duration::from_secs(3600);
        session.app = Some(app_access(30));
    }
    assert!(matches!(auth.app_access_token().await, Ok(None)));
}

#[tokio::test]
async fn bearer_the_app_refused_is_dropped_unless_it_was_renewed_already() {
    let auth = Setup::steve().signed_in().auth();
    assert_eq!(auth.bearer().await.as_deref(), Some("app-token"));

    auth.refused("an-older-token").await;
    assert_eq!(auth.bearer().await.as_deref(), Some("app-token"));

    auth.refused("app-token").await;
    assert_eq!(auth.bearer().await, None);
    assert_eq!(
        auth.profile().await,
        Some(steve_offline(Membership::Member))
    );
}
