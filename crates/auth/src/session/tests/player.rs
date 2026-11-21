use super::*;

#[tokio::test]
async fn player_is_the_signed_in_one_while_the_token_lasts() {
    let auth = Setup::steve().signed_in().auth();

    let player = auth.player().await.unwrap();

    assert_eq!(player.profile, steve());
    assert_eq!(player.access_token, "minecraft-token");
}

#[tokio::test]
async fn player_whose_token_ran_out_is_signed_in_again_first() {
    let (server, _) = app_answering(vec![
        (200, MICROSOFT_TOKENS),
        (200, XBOX_TOKEN),
        (200, XBOX_TOKEN),
        (200, MINECRAFT_LOGIN),
        (200, MINECRAFT_PROFILE),
        (200, APP_SESSION_RENEWED),
    ])
    .await;
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = left_open_overnight(&server, store, app_store);

    let player = auth.player().await.unwrap();

    assert_eq!(player.profile, steve());
    assert_eq!(player.access_token, "minecraft-token-2");
}

#[tokio::test]
async fn renewal_microsoft_cannot_answer_keeps_the_player_signed_in_offline_and_says_why() {
    let (server, asked) = app_answering(vec![(503, "")]).await;
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = left_open_overnight(&server, store.clone(), app_store);

    let error = auth.player().await.unwrap_err();

    assert!(
        matches!(error, PlayerError::Renewal(AuthError::OfflineTooLong)),
        "{error:?}"
    );
    assert_eq!(lines_of(&asked).len(), 1);
    assert_eq!(
        auth.profile().await,
        Some(Profile {
            offline: true,
            ..steve_offline(Membership::Member)
        })
    );
    assert_eq!(auth.access_token().await, None);
    assert_eq!(store.token().as_deref(), Some("refresh-token"));
}

#[tokio::test]
async fn renewal_that_ends_the_sign_in_and_fails_after_is_a_lost_sign_in() {
    let (server, asked) = app_answering(vec![(400, DEAD_GRANT)]).await;
    let vault = MemoryVault::holding(MemoryStore::holding("refresh-token"), BrokenStore);
    vault.put_ran_out(Token::Minecraft, "stored-minecraft-token");
    vault.put_ran_out(Token::Xsts, "xsts-token");
    vault.put_ran_out(Token::Xbox, "xbox-user-token");
    let accounts = MemoryAccounts::listing(&[steve()]);
    let auth = Setup::nobody()
        .vault(vault.clone())
        .accounts(accounts.clone())
        .server(&server)
        .signed_in()
        .minecraft_token_ran_out()
        .without_app_session()
        .auth();

    let error = auth.player().await.unwrap_err();

    assert!(
        matches!(
            error,
            PlayerError::Lost(AuthError::Store(StoreError::Failed(_)))
        ),
        "{error:?}"
    );
    assert_eq!(
        error.to_string(),
        "Could not use the system credential store."
    );
    assert_eq!(lines_of(&asked).len(), 1);
    assert_eq!(auth.profile().await, None);
    assert!(accounts.saved().is_empty());
    assert_eq!(vault.token_of("abc"), None);
    assert_eq!(vault.store(Token::Minecraft, "abc").load().unwrap(), None);
    assert_eq!(vault.store(Token::Xsts, "abc").load().unwrap(), None);
    assert_eq!(vault.store(Token::Xbox, "abc").load().unwrap(), None);
}

#[tokio::test]
async fn nobody_signed_in_leaves_no_player() {
    let auth = Setup::nobody().auth();

    let error = auth.player().await.unwrap_err();

    assert!(matches!(error, PlayerError::SignedOut), "{error:?}");
    assert_eq!(
        error.to_string(),
        "Your sign-in has expired. Sign in again to play."
    );
}
