use super::*;

#[tokio::test]
async fn sign_in_of_an_earlier_launcher_moves_into_the_accounts_own_entries() {
    let (server, asked) = app_answering(vec![
        (200, MICROSOFT_TOKENS),
        (200, XBOX_TOKEN),
        (200, XBOX_TOKEN),
        (200, MINECRAFT_LOGIN),
        (200, MINECRAFT_PROFILE),
        (200, APP_SESSION_RENEWED),
    ])
    .await;
    let vault = MemoryVault::default();
    vault.earlier_microsoft.save("refresh-token").unwrap();
    vault.earlier_app.save("abc:app-refresh-token").unwrap();
    let accounts = MemoryAccounts::default();
    let auth = Setup::nobody()
        .vault(vault.clone())
        .accounts(accounts.clone())
        .server(&server)
        .auth();

    let profile = auth.restore().await.unwrap();

    assert_eq!(profile, Some(steve()));
    let asked = lines_of(&asked);
    assert!(
        asked[5].starts_with("post /api/launcher/auth/refresh "),
        "the app session carries over: {asked:?}"
    );
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token-2"));
    assert_eq!(
        vault.app_token_of("abc").as_deref(),
        Some("abc:app-refresh-token-2")
    );
    assert_eq!(vault.earlier_microsoft.token(), None);
    assert_eq!(vault.earlier_app.token(), None);
    assert_eq!(accounts.saved().accounts, [Account::from(&steve())]);
    assert_eq!(accounts.saved().active.as_deref(), Some("abc"));
    assert!(auth.take_ran_out().is_empty());
}

#[tokio::test]
async fn sign_in_of_an_earlier_launcher_is_kept_when_the_move_fails_on_the_way() {
    let (server, _) = app_answering(vec![(200, MICROSOFT_TOKENS), (503, "")]).await;
    let vault = MemoryVault::default();
    vault.earlier_microsoft.save("refresh-token").unwrap();
    let accounts = MemoryAccounts::default();
    let auth = Setup::nobody()
        .vault(vault.clone())
        .accounts(accounts.clone())
        .server(&server)
        .auth();

    let error = auth.restore().await.unwrap_err();

    assert!(
        matches!(error, AuthError::Service { status: 503, .. }),
        "{error:?}"
    );
    assert_eq!(
        vault.earlier_microsoft.token().as_deref(),
        Some("refresh-token-2"),
        "the renewed token is kept for the next try"
    );
    assert!(accounts.saved().is_empty());
}

#[tokio::test]
async fn earlier_sign_in_is_removed_once_accounts_are_listed() {
    let vault = MemoryVault::holding(
        MemoryStore::holding("refresh-token"),
        MemoryStore::default(),
    );
    vault.earlier_microsoft.save("stale-refresh-token").unwrap();
    vault
        .earlier_app
        .save("abc:stale-app-refresh-token")
        .unwrap();
    let auth = Setup::steve()
        .vault(vault.clone())
        .server(UNREACHABLE_APP)
        .auth();

    let renewal = auth.restore().await;

    assert!(
        matches!(&renewal, Ok(Some(profile)) if profile.offline),
        "{renewal:?}"
    );
    assert_eq!(vault.earlier_microsoft.token(), None);
    assert_eq!(vault.earlier_app.token(), None);
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token"));
}
