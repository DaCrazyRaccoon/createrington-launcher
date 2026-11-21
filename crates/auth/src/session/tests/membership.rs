use super::*;

#[tokio::test]
async fn known_player_gets_in_while_the_app_is_down() {
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = Setup::steve()
        .tokens(store.clone(), app_store.clone())
        .signed_in()
        .without_app_session()
        .auth();

    let profile = auth.restore().await.unwrap().unwrap();
    assert_eq!(profile, steve_offline(Membership::Member));
    assert!(matches!(auth.app_access_token().await, Ok(None)));
    assert_eq!(store.token().as_deref(), Some("refresh-token"));
    assert_eq!(app_store.token().as_deref(), Some("abc:app-refresh-token"));
}

#[tokio::test]
async fn app_session_of_another_player_does_not_make_this_one_a_member() {
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("someone-else:app-refresh-token");
    let auth = Setup::steve()
        .tokens(store, app_store)
        .signed_in_as(steve_as(Membership::Unknown))
        .without_app_session()
        .auth();

    let profile = auth.restore().await.unwrap().unwrap();
    assert_eq!(profile.membership, Membership::Unknown);
}

#[tokio::test]
async fn remembered_verdict_is_used_while_the_app_is_down() {
    let store = MemoryStore::holding("refresh-token");
    let remembered = MemoryMembership::holding("abc", Membership::NotAMember);
    let auth = Setup::steve()
        .tokens(store, MemoryStore::default())
        .membership(remembered)
        .signed_in_as(steve_as(Membership::Unknown))
        .without_app_session()
        .auth();

    let profile = auth.restore().await.unwrap().unwrap();

    assert_eq!(profile, steve_offline(Membership::NotAMember));
    assert!(matches!(auth.app_access_token().await, Ok(None)));
    assert_eq!(auth.membership().await, Some(Membership::NotAMember));
}

#[tokio::test]
async fn unknown_player_gets_in_without_a_verdict_while_the_app_is_down() {
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::default();
    let auth = Setup::steve()
        .tokens(store.clone(), app_store)
        .signed_in_as(steve_as(Membership::Unknown))
        .without_app_session()
        .auth();

    let profile = auth.restore().await.unwrap().unwrap();
    assert_eq!(profile.membership, Membership::Unknown);
    assert_eq!(store.token().as_deref(), Some("refresh-token"));
}

#[tokio::test]
async fn player_turned_away_during_a_call_stays_signed_in_and_is_remembered() {
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let remembered = MemoryMembership::default();
    let auth = Setup::steve()
        .tokens(store.clone(), app_store.clone())
        .membership(remembered.clone())
        .signed_in()
        .auth();
    let mut changes = auth.membership_changes();

    auth.turn_away("abc", Membership::NotAMember).await;

    assert_eq!(auth.profile().await, Some(steve_as(Membership::NotAMember)));
    assert!(matches!(auth.app_access_token().await, Ok(None)));
    assert_eq!(store.token().as_deref(), Some("refresh-token"));
    assert_eq!(remembered.of("abc"), Some(Membership::NotAMember));
    assert!(changes.has_changed().unwrap());
    assert_eq!(*changes.borrow_and_update(), Some(Membership::NotAMember));
}

#[tokio::test]
async fn membership_changes_are_published_once_per_change() {
    let auth = Setup::steve()
        .tokens(
            MemoryStore::holding("refresh-token"),
            MemoryStore::default(),
        )
        .signed_in_as(steve_as(Membership::Unknown))
        .without_app_session()
        .auth();
    let mut changes = auth.membership_changes();
    assert_eq!(*changes.borrow_and_update(), None);

    auth.restore().await.unwrap();
    assert!(changes.has_changed().unwrap());
    assert_eq!(*changes.borrow_and_update(), Some(Membership::Unknown));

    auth.restore().await.unwrap();
    assert!(!changes.has_changed().unwrap());

    auth.sign_out(None).await.unwrap();
    assert!(changes.has_changed().unwrap());
    assert_eq!(*changes.borrow_and_update(), None);
}

#[tokio::test]
async fn player_the_app_turns_away_during_a_call_stays_signed_in_with_the_verdict() {
    let banned = r#"{"success":false,"message":"This player is banned","error":{"statusCode":403,"code":"BANNED"}}"#;
    let (app, asked) = app_answering(vec![(403, banned)]).await;
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = Setup::steve()
        .tokens(store.clone(), app_store.clone())
        .app(&app)
        .signed_in()
        .auth();

    let error = auth.latest_pack("createrington").await.unwrap_err();

    assert_eq!(error.code(), Some(ErrorCode::Banned));
    assert_eq!(lines_of(&asked).len(), 1);
    assert_eq!(auth.profile().await, Some(steve_as(Membership::Banned)));
    assert_eq!(store.token().as_deref(), Some("refresh-token"));

    let again = auth.latest_pack("createrington").await.unwrap_err();
    assert_eq!(again.code(), Some(ErrorCode::Banned));
    assert_eq!(lines_of(&asked).len(), 1, "the app is not asked again");
}

#[tokio::test]
async fn renewal_the_app_refuses_is_told_apart_from_an_app_that_is_down() {
    let not_a_member =
        r#"{"success":false,"message":"x","error":{"statusCode":403,"code":"NOT_A_MEMBER"}}"#;
    let (app, asked) = app_answering(vec![(403, not_a_member)]).await;
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = Setup::steve()
        .tokens(MemoryStore::holding("refresh-token"), app_store)
        .app(&app)
        .signed_in()
        .without_app_session()
        .auth();

    let error = auth.latest_pack("createrington").await.unwrap_err();

    assert!(matches!(
        error,
        ApiError::Refused {
            status: 403,
            code: Some(ErrorCode::NotAMember),
            ..
        }
    ));
    assert_eq!(lines_of(&asked).len(), 1);
    assert_eq!(auth.profile().await, Some(steve_as(Membership::NotAMember)));
}

#[tokio::test]
async fn player_who_is_not_a_member_is_not_asked_about_at_every_call() {
    let (app, asked) = app_answering(vec![]).await;
    let auth = Setup::steve()
        .tokens(
            MemoryStore::holding("refresh-token"),
            MemoryStore::default(),
        )
        .app(&app)
        .signed_in_as(steve_as(Membership::NotAMember))
        .without_app_session()
        .auth();

    let error = auth.latest_pack("createrington").await.unwrap_err();

    assert_eq!(error.code(), Some(ErrorCode::NotAMember));
    assert!(lines_of(&asked).is_empty());
    assert!(matches!(auth.app_access_token().await, Ok(None)));
}
