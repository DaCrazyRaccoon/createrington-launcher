use super::*;

#[tokio::test]
async fn restore_without_a_stored_token_shows_the_sign_in_screen() {
    let auth = Setup::nobody().auth();
    assert_eq!(auth.restore().await.unwrap(), None);
    assert_eq!(auth.profile().await, None);
    assert_eq!(auth.access_token().await, None);
}

#[tokio::test]
async fn restore_keeps_a_session_that_is_still_valid() {
    let store = MemoryStore::holding("refresh-token");
    let auth = Setup::steve()
        .tokens(store.clone(), MemoryStore::default())
        .signed_in()
        .auth();

    assert_eq!(auth.restore().await.unwrap(), Some(steve()));
    assert_eq!(
        auth.access_token().await.as_deref(),
        Some("minecraft-token")
    );
    assert_eq!(store.loads.load(Ordering::SeqCst), 0);
}

#[tokio::test]
async fn restore_does_not_trust_an_expired_session() {
    let store = MemoryStore::default();
    let auth = Setup::steve()
        .tokens(store.clone(), MemoryStore::default())
        .signed_in()
        .minecraft_token_ran_out()
        .auth();
    assert_eq!(auth.access_token().await, None);

    assert_eq!(auth.restore().await.unwrap(), None);
    assert_eq!(store.loads.load(Ordering::SeqCst), 1);
    assert_eq!(auth.profile().await, None);
}
