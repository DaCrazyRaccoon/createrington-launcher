use super::*;

#[tokio::test]
async fn sign_out_removes_both_stored_tokens() {
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = Setup::steve()
        .tokens(store.clone(), app_store.clone())
        .signed_in()
        .without_app_session()
        .auth();

    assert_eq!(auth.sign_out(None).await.unwrap(), None);
    assert_eq!(store.token(), None);
    assert_eq!(app_store.token(), None);
    assert_eq!(auth.profile().await, None);
    assert!(auth.accounts().is_empty());
}

#[tokio::test]
async fn sign_out_removes_the_stored_token() {
    let store = MemoryStore::holding("refresh-token");
    let auth = Setup::steve()
        .tokens(store.clone(), MemoryStore::default())
        .signed_in()
        .auth();

    auth.sign_out(None).await.unwrap();
    assert_eq!(store.token(), None);
    assert_eq!(auth.profile().await, None);
    assert_eq!(auth.restore().await.unwrap(), None);
}

#[tokio::test]
async fn failed_chain_keeps_the_token_unless_the_account_is_the_problem() {
    let store = MemoryStore::holding("refresh-token");
    let auth = Setup::nobody()
        .tokens(store.clone(), MemoryStore::default())
        .auth();

    let outage = auth
        .settle(
            "abc",
            Err(AuthError::Service {
                service: "Xbox Live",
                status: 503,
            }),
        )
        .await;
    assert!(matches!(outage, Err(AuthError::Service { .. })));
    assert_eq!(store.token().as_deref(), Some("refresh-token"));

    let refusal = auth.settle("abc", Err(AuthError::NotOwned)).await;
    assert!(matches!(refusal, Err(AuthError::NotOwned)));
    assert_eq!(store.token(), None);
}
