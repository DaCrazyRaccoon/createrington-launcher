use super::*;

const HOUR: Duration = Duration::from_secs(60 * 60);

fn after_last_run(lasts: Duration) -> MemoryVault {
    let vault = MemoryVault::default();
    vault.give(
        Token::Microsoft,
        "abc",
        MemoryStore::holding("refresh-token"),
    );
    if lasts.is_zero() {
        vault.put_ran_out(Token::Minecraft, "stored-minecraft-token");
    } else {
        vault.put(Token::Minecraft, "stored-minecraft-token", None, lasts);
    }
    vault
}

fn cold_start(microsoft: &str, vault: MemoryVault) -> Auth {
    Setup::steve()
        .vault(vault)
        .membership(MemoryMembership::holding("abc", Membership::Member))
        .services(microsoft)
        .auth()
}

#[tokio::test]
async fn cold_start_while_microsoft_refuses_connections_plays_on_the_stored_token() {
    let vault = after_last_run(Duration::from_secs(3600));
    let auth = cold_start(&unreachable_url(), vault.clone());

    let profile = auth.restore().await.unwrap();

    assert_eq!(
        profile,
        Some(Profile {
            offline: true,
            ..steve_offline(Membership::Member)
        })
    );
    let player = auth.player().await.unwrap();
    assert_eq!(player.access_token, "stored-minecraft-token");
    assert_eq!(player.profile.name, "Steve");
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token"));
    assert_eq!(auth.accounts().active.as_deref(), Some("abc"));
    assert_eq!(auth.membership().await, Some(Membership::Member));
    assert_eq!(auth.step(), None);
}

#[tokio::test]
async fn cold_start_more_than_a_day_after_the_last_run_stays_signed_in_but_cannot_play() {
    let (server, asked) = app_answering(vec![(503, ""), (503, "")]).await;
    let vault = after_last_run(Duration::ZERO);
    let auth = cold_start(&server, vault.clone());

    let profile = auth.restore().await.unwrap().unwrap();
    assert!(profile.offline);

    let error = auth.player().await.unwrap_err();
    assert!(
        matches!(error, PlayerError::Renewal(AuthError::OfflineTooLong)),
        "{error}"
    );
    assert_eq!(lines_of(&asked).len(), 2, "Play asks Microsoft again");
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token"));
    assert_eq!(
        auth.profile().await.map(|profile| profile.offline),
        Some(true)
    );
}

#[tokio::test]
async fn microsoft_refusing_the_stored_sign_in_signs_out_and_drops_every_kept_token() {
    let (server, asked) = app_answering(vec![(400, DEAD_GRANT)]).await;
    let vault = after_last_run(Duration::ZERO);
    vault.put_ran_out(Token::Xsts, "xsts-token");
    vault.put_ran_out(Token::Xbox, "xbox-user-token");
    let auth = cold_start(&server, vault.clone());

    assert_eq!(auth.restore().await.unwrap(), None);

    assert_eq!(paths(&asked), ["post /token"]);
    assert_eq!(auth.profile().await, None);
    assert_eq!(vault.token_of("abc"), None);
    assert_eq!(vault.store(Token::Minecraft, "abc").load().unwrap(), None);
    assert_eq!(vault.store(Token::Xsts, "abc").load().unwrap(), None);
    assert_eq!(vault.store(Token::Xbox, "abc").load().unwrap(), None);
    assert!(auth.player().await.is_err());
}

#[tokio::test]
async fn offline_session_goes_back_online_once_minecraft_answers() {
    let vault = after_last_run(HOUR);
    let mut auth = cold_start(&unreachable_url(), vault.clone());
    assert!(auth.restore().await.unwrap().unwrap().offline);
    assert!(
        auth.restore().await.unwrap().unwrap().offline,
        "a second restore while the services are down stays offline"
    );

    let (server, asked) = app_answering(vec![(200, MINECRAFT_PROFILE)]).await;
    auth.services = Services::at(&server);
    let profile = auth.restore().await.unwrap().unwrap();

    assert!(!profile.offline);
    assert_eq!(paths(&asked), ["get /minecraft/profile"]);
    assert_eq!(
        auth.access_token().await.as_deref(),
        Some("stored-minecraft-token")
    );
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token"));
}

#[tokio::test]
async fn start_with_a_minecraft_token_that_lasts_asks_only_for_the_profile() {
    let (server, asked) = app_answering(vec![(200, MINECRAFT_PROFILE)]).await;
    let vault = after_last_run(HOUR);
    let auth = cold_start(&server, vault.clone());

    let profile = auth.restore().await.unwrap().unwrap();

    assert!(!profile.offline);
    assert_eq!(paths(&asked), ["get /minecraft/profile"]);
    assert!(lines_of(&asked)[0].ends_with("as stored-minecraft-token"));
    let player = auth.player().await.unwrap();
    assert_eq!(player.access_token, "stored-minecraft-token");
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token"));
}

#[tokio::test]
async fn start_after_the_minecraft_token_ran_out_logs_in_with_the_kept_xsts_token() {
    let (server, asked) =
        app_answering(vec![(200, MINECRAFT_LOGIN), (200, MINECRAFT_PROFILE)]).await;
    let vault = after_last_run(Duration::ZERO);
    vault.put(Token::Xsts, "xsts-token", Some("hash"), HOUR);
    let auth = cold_start(&server, vault.clone());

    auth.restore().await.unwrap().unwrap();

    assert_eq!(
        paths(&asked),
        [
            "post /authentication/login_with_xbox",
            "get /minecraft/profile"
        ]
    );
    let (kept, lasts) = vault.minecraft_token_of("abc").unwrap();
    assert_eq!(kept, "minecraft-token-2");
    assert!(lasts > 23 * HOUR);
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token"));
}

#[tokio::test]
async fn start_after_the_xsts_token_ran_out_asks_for_one_with_the_kept_xbox_token() {
    let (server, asked) = app_answering(vec![
        (200, XSTS_TIMED),
        (200, MINECRAFT_LOGIN),
        (200, MINECRAFT_PROFILE),
    ])
    .await;
    let vault = after_last_run(Duration::ZERO);
    vault.put_ran_out(Token::Xsts, "old-xsts-token");
    vault.put(Token::Xbox, "xbox-user-token", None, 24 * HOUR);
    let auth = cold_start(&server, vault.clone());

    auth.restore().await.unwrap().unwrap();

    assert_eq!(
        paths(&asked),
        [
            "post /xsts/authorize",
            "post /authentication/login_with_xbox",
            "get /minecraft/profile"
        ]
    );
    let xsts = vault.kept(Token::Xsts, "abc").unwrap();
    assert_eq!(xsts.token, "xsts-token");
    assert_eq!(xsts.user_hash.as_deref(), Some("hash"));
    assert!(xsts.left > 15 * HOUR && xsts.left <= 16 * HOUR);
}

#[tokio::test]
async fn full_sign_in_chain_keeps_every_token_it_gets() {
    let (server, asked) = app_answering(vec![
        (200, MICROSOFT_TOKENS),
        (200, XBOX_USER_TIMED),
        (200, XSTS_TIMED),
        (200, MINECRAFT_LOGIN),
        (200, MINECRAFT_PROFILE),
    ])
    .await;
    let vault = after_last_run(Duration::ZERO);
    let auth = cold_start(&server, vault.clone());

    auth.restore().await.unwrap().unwrap();

    assert_eq!(lines_of(&asked).len(), 5);
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token-2"));
    let user = vault.kept(Token::Xbox, "abc").unwrap();
    assert_eq!(user.token, "xbox-user-token");
    assert!(user.left > 13 * 24 * HOUR);
    assert_eq!(vault.kept(Token::Xsts, "abc").unwrap().token, "xsts-token");
    assert_eq!(
        vault.minecraft_token_of("abc").unwrap().0,
        "minecraft-token-2"
    );

    auth.sign_out(None).await.unwrap();
    assert_eq!(vault.token_of("abc"), None);
    assert_eq!(vault.store(Token::Minecraft, "abc").load().unwrap(), None);
    assert_eq!(vault.store(Token::Xsts, "abc").load().unwrap(), None);
    assert_eq!(vault.store(Token::Xbox, "abc").load().unwrap(), None);
}

#[tokio::test]
async fn a_kept_token_the_service_refuses_is_dropped_and_the_next_one_is_tried() {
    let (server, asked) = app_answering(vec![
        (401, ""),
        (200, MINECRAFT_LOGIN),
        (200, MINECRAFT_PROFILE),
    ])
    .await;
    let vault = after_last_run(HOUR);
    vault.put(Token::Xsts, "xsts-token", Some("hash"), HOUR);
    let auth = cold_start(&server, vault.clone());

    auth.restore().await.unwrap().unwrap();

    assert_eq!(
        paths(&asked),
        [
            "get /minecraft/profile",
            "post /authentication/login_with_xbox",
            "get /minecraft/profile"
        ]
    );
    assert_eq!(
        vault.minecraft_token_of("abc").unwrap().0,
        "minecraft-token-2"
    );
}

#[tokio::test]
async fn kept_xbox_token_xsts_refuses_with_an_unknown_code_falls_back_to_microsoft() {
    let unknown = r#"{"Identity":"0","XErr":2148916230,"Message":""}"#;
    let (server, asked) = app_answering(vec![
        (401, unknown),
        (200, MICROSOFT_TOKENS),
        (200, XBOX_TOKEN),
        (200, XBOX_TOKEN),
        (200, MINECRAFT_LOGIN),
        (200, MINECRAFT_PROFILE),
    ])
    .await;
    let vault = after_last_run(Duration::ZERO);
    vault.put(Token::Xbox, "xbox-user-token", None, 24 * HOUR);
    let auth = cold_start(&server, vault.clone());

    let profile = auth.restore().await.unwrap().unwrap();

    assert_eq!(profile.uuid, "abc");
    assert_eq!(
        paths(&asked),
        [
            "post /xsts/authorize",
            "post /token",
            "post /user/authenticate",
            "post /xsts/authorize",
            "post /authentication/login_with_xbox",
            "get /minecraft/profile"
        ]
    );
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token-2"));
    assert_eq!(auth.accounts().active.as_deref(), Some("abc"));
}

#[tokio::test]
async fn kept_xbox_token_of_an_account_xbox_turns_away_signs_it_out() {
    let child = r#"{"Identity":"0","XErr":2148916238,"Message":""}"#;
    let (server, asked) = app_answering(vec![(401, child)]).await;
    let vault = after_last_run(Duration::ZERO);
    vault.put(Token::Xbox, "xbox-user-token", None, 24 * HOUR);
    let auth = cold_start(&server, vault.clone());

    let restored = auth.restore().await;

    assert!(
        matches!(restored, Err(AuthError::Xsts(XstsError::ChildAccount))),
        "{restored:?}"
    );
    assert_eq!(paths(&asked), ["post /xsts/authorize"]);
    assert_eq!(vault.token_of("abc"), None);
    assert_eq!(vault.store(Token::Xbox, "abc").load().unwrap(), None);
}

#[tokio::test]
async fn kept_tokens_that_answer_for_another_player_are_dropped() {
    let (server, asked) = app_answering(vec![
        (200, ALEX_PROFILE),
        (200, MICROSOFT_TOKENS),
        (200, XBOX_TOKEN),
        (200, XBOX_TOKEN),
        (200, MINECRAFT_LOGIN),
        (200, MINECRAFT_PROFILE),
    ])
    .await;
    let vault = after_last_run(HOUR);
    vault.put(Token::Xbox, "xbox-user-token", None, 24 * HOUR);
    let auth = cold_start(&server, vault.clone());

    let profile = auth.restore().await.unwrap().unwrap();

    assert_eq!(profile.uuid, "abc");
    assert_eq!(lines_of(&asked).len(), 6);
    assert_eq!(vault.store(Token::Xbox, "abc").load().unwrap(), None);
    assert_eq!(
        vault.minecraft_token_of("abc").unwrap().0,
        "minecraft-token-2"
    );
}

#[tokio::test]
async fn a_stored_sign_in_that_answers_for_another_player_runs_out_and_keeps_nothing() {
    let (server, asked) = app_answering(vec![
        (200, MICROSOFT_TOKENS),
        (200, XBOX_TOKEN),
        (200, XBOX_TOKEN),
        (200, MINECRAFT_LOGIN),
        (200, ALEX_PROFILE),
    ])
    .await;
    let vault = after_last_run(Duration::ZERO);
    let auth = cold_start(&server, vault.clone());

    let restored = auth.restore().await;

    assert_eq!(restored.unwrap(), None);
    assert_eq!(auth.profile().await, None);
    assert_eq!(auth.accounts().active, None);
    let ran_out: Vec<_> = auth
        .take_ran_out()
        .into_iter()
        .map(|account| account.name)
        .collect();
    assert_eq!(ran_out, ["Steve"]);
    assert_eq!(lines_of(&asked).len(), 5, "{:?}", lines_of(&asked));
    for uuid in ["abc", "def"] {
        for token in Token::ALL {
            let kept = vault.store(token, uuid).load().unwrap();
            assert_eq!(kept, None, "{token:?} of {uuid}");
        }
    }
}

#[tokio::test]
async fn an_account_that_no_longer_owns_the_game_is_signed_out_from_its_kept_token() {
    let (server, _) = app_answering(vec![(404, "")]).await;
    let vault = after_last_run(HOUR);
    let auth = cold_start(&server, vault.clone());

    let restored = auth.restore().await;

    assert!(matches!(restored, Err(AuthError::NotOwned)), "{restored:?}");
    assert_eq!(auth.profile().await, None);
    assert_eq!(vault.token_of("abc"), None);
    assert_eq!(vault.store(Token::Minecraft, "abc").load().unwrap(), None);
}
