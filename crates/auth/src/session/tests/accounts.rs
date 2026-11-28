use super::*;

fn alex() -> Profile {
    Profile {
        name: "Alex".into(),
        uuid: "def".into(),
        skin_url: Some("https://textures.minecraft.net/texture/alex".into()),
        skin_texture: None,
        skin_variant: SkinVariant::Slim,
        membership: Membership::Member,
        app_reachable: true,
        offline: false,
    }
}

fn two_accounts(
    server: &str,
    vault: MemoryVault,
    membership: MemoryMembership,
) -> (Auth, MemoryAccounts) {
    let accounts = MemoryAccounts::listing(&[steve(), alex()]);
    let auth = Setup::nobody()
        .accounts(accounts.clone())
        .vault(vault)
        .membership(membership)
        .server(server)
        .signed_in()
        .auth();
    (auth, accounts)
}

pub(super) fn downloading(auth: Auth) -> (Auth, Arc<AtomicBool>) {
    let downloading = Arc::new(AtomicBool::new(true));
    let asked = Arc::clone(&downloading);
    let auth = auth.keeping_the_account_while(move || asked.load(Ordering::SeqCst));
    (auth, downloading)
}

#[tokio::test]
async fn switch_shows_the_other_account_at_once_with_its_remembered_verdict() {
    let remembered = MemoryMembership::holding("def", Membership::NotAMember);
    let (auth, accounts) = two_accounts(UNREACHABLE_APP, MemoryVault::default(), remembered);
    let mut changes = auth.membership_changes();

    let shown = auth.switch("def").await.unwrap();

    assert_eq!(
        shown,
        Profile {
            membership: Membership::NotAMember,
            ..alex()
        }
    );
    assert_eq!(auth.profile().await, None);
    assert_eq!(accounts.saved().active.as_deref(), Some("def"));
    assert_eq!(*changes.borrow_and_update(), Some(Membership::NotAMember));

    let back = auth.switch("abc").await.unwrap();

    assert_eq!(back, steve());
    assert_eq!(
        auth.access_token().await.as_deref(),
        Some("minecraft-token"),
        "the parked session is used again"
    );
    assert_eq!(auth.valid_app_access().await, None, "the app session ended");
    assert_eq!(accounts.saved().active.as_deref(), Some("abc"));
}

#[tokio::test]
async fn verdict_goes_to_the_account_whose_token_was_answered() {
    let remembered = MemoryMembership::default();
    let (auth, _) = two_accounts(UNREACHABLE_APP, MemoryVault::default(), remembered.clone());
    let mut alex_session = session_of(alex(), "alex-token");
    alex_session.app = Some(
        launcher_api::SessionData {
            access_token: "alex-app-token".into(),
            expires_in: 900,
            refresh_token: "alex-app-refresh-token".into(),
            player: launcher_api::Player {
                minecraft_uuid: "def".into(),
                minecraft_username: "Alex".into(),
            },
        }
        .into(),
    );
    auth.parked().insert("def".into(), alex_session);
    let calls = AtomicUsize::new(0);

    let answer: Result<(), ApiError> = auth
        .ask_app(|token| {
            let (auth, calls) = (&auth, &calls);
            async move {
                if calls.fetch_add(1, Ordering::SeqCst) == 0 {
                    auth.switch("def").await.unwrap();
                    return Err(ApiError::Refused {
                        status: 401,
                        code: Some(ErrorCode::InvalidToken),
                        message: String::new(),
                        retry_after: None,
                    });
                }
                assert_eq!(token, "alex-app-token");
                Err(turned_away(ErrorCode::NotAMember))
            }
        })
        .await;

    assert_eq!(answer.unwrap_err().code(), Some(ErrorCode::NotAMember));
    assert_eq!(remembered.of("def"), Some(Membership::NotAMember));
    assert_eq!(remembered.of("abc"), None);
}

#[tokio::test]
async fn failed_renewal_of_the_account_switched_to_is_held_like_any_other() {
    let (server, asked) = app_answering(vec![(503, ""), (503, "")]).await;
    let vault = MemoryVault::default();
    vault.give(
        Token::Microsoft,
        "def",
        MemoryStore::holding("alex-refresh-token"),
    );
    let (auth, _) = two_accounts(&server, vault, MemoryMembership::default());
    auth.switch("def").await.unwrap();

    for _ in 0..3 {
        let error = auth.latest_pack("createrington").await.unwrap_err();
        assert!(matches!(error, ApiError::NoSession), "{error}");
    }

    assert_eq!(
        lines_of(&asked).len(),
        1,
        "the chain is not run again while the hold lasts"
    );
    assert!(auth.parked().contains_key("abc"));
    assert!(
        auth.parked()["abc"].renewal.held_until.is_none(),
        "the account left is not held for it"
    );

    auth.roster().held.get_mut("def").unwrap().held_until = Some(Instant::now());
    auth.latest_pack("createrington").await.unwrap_err();
    assert_eq!(lines_of(&asked).len(), 2, "the hold has passed");
}

#[tokio::test]
async fn switch_to_an_account_that_is_not_listed_is_refused() {
    let (auth, accounts) = two_accounts(
        UNREACHABLE_APP,
        MemoryVault::default(),
        MemoryMembership::default(),
    );

    assert!(matches!(
        auth.switch("nobody").await,
        Err(AuthError::UnknownAccount)
    ));
    assert_eq!(auth.profile().await, Some(steve()));
    assert_eq!(accounts.saved().active.as_deref(), Some("abc"));
}

#[tokio::test]
async fn signing_out_of_the_active_account_hands_over_to_the_next_one() {
    let vault = MemoryVault::holding(
        MemoryStore::holding("refresh-token"),
        MemoryStore::holding("abc:app-refresh-token"),
    );
    vault.give(
        Token::Microsoft,
        "def",
        MemoryStore::holding("alex-refresh-token"),
    );
    vault.give(
        Token::App,
        "def",
        MemoryStore::holding("def:alex-app-refresh-token"),
    );
    let (auth, accounts) =
        two_accounts(UNREACHABLE_APP, vault.clone(), MemoryMembership::default());

    let next = auth.sign_out(None).await.unwrap();

    assert_eq!(
        next,
        Some(Profile {
            membership: Membership::Unknown,
            ..alex()
        })
    );
    assert_eq!(vault.token_of("abc"), None);
    assert_eq!(vault.app_token_of("abc"), None);
    assert_eq!(vault.token_of("def").as_deref(), Some("alex-refresh-token"));
    assert_eq!(
        vault.app_token_of("def").as_deref(),
        Some("def:alex-app-refresh-token")
    );
    assert_eq!(accounts.saved().accounts, [Account::from(&alex())]);
    assert_eq!(accounts.saved().active.as_deref(), Some("def"));
    assert_eq!(
        *auth.membership_changes().borrow(),
        Some(Membership::Unknown)
    );
    assert!(auth.take_ran_out().is_empty(), "a sign-out is no surprise");
}

#[tokio::test]
async fn no_other_account_takes_over_while_something_downloads() {
    let vault = MemoryVault::holding(
        MemoryStore::holding("refresh-token"),
        MemoryStore::default(),
    );
    vault.give(
        Token::Microsoft,
        "def",
        MemoryStore::holding("alex-refresh-token"),
    );
    let (auth, accounts) =
        two_accounts(UNREACHABLE_APP, vault.clone(), MemoryMembership::default());
    let (auth, downloading) = downloading(auth);

    for refused in [
        auth.switch("def").await.map(Some),
        auth.switch("nobody").await.map(Some),
        auth.sign_out(None).await,
        auth.sign_out(Some("ABC")).await,
    ] {
        assert!(
            matches!(refused, Err(AuthError::Downloading)),
            "{refused:?}"
        );
    }
    assert_eq!(auth.profile().await, Some(steve()));
    assert_eq!(accounts.saved().active.as_deref(), Some("abc"));
    assert_eq!(accounts.saved().accounts.len(), 2);
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token"));

    downloading.store(false, Ordering::SeqCst);

    assert_eq!(auth.switch("def").await.unwrap().name, "Alex");
    assert_eq!(auth.sign_out(None).await.unwrap(), Some(steve()));
    assert_eq!(accounts.saved().accounts, [Account::from(&steve())]);
}

#[tokio::test]
async fn sign_out_that_hands_nothing_over_goes_through_while_something_downloads() {
    let vault = MemoryVault::holding(
        MemoryStore::holding("refresh-token"),
        MemoryStore::default(),
    );
    vault.give(
        Token::Microsoft,
        "def",
        MemoryStore::holding("alex-refresh-token"),
    );
    let (auth, accounts) =
        two_accounts(UNREACHABLE_APP, vault.clone(), MemoryMembership::default());
    let (auth, _downloading) = downloading(auth);

    let still = auth.sign_out(Some("def")).await.unwrap();

    assert_eq!(still, Some(steve()));
    assert_eq!(vault.token_of("def"), None);
    assert_eq!(accounts.saved().accounts, [Account::from(&steve())]);

    assert_eq!(auth.sign_out(None).await.unwrap(), None);
    assert!(accounts.saved().is_empty());
    assert_eq!(vault.token_of("abc"), None);
}

#[tokio::test]
async fn signing_out_of_another_account_keeps_the_active_one() {
    let vault = MemoryVault::holding(
        MemoryStore::holding("refresh-token"),
        MemoryStore::default(),
    );
    vault.give(
        Token::Microsoft,
        "def",
        MemoryStore::holding("alex-refresh-token"),
    );
    let (auth, accounts) =
        two_accounts(UNREACHABLE_APP, vault.clone(), MemoryMembership::default());

    let still = auth.sign_out(Some("DEF")).await.unwrap();

    assert_eq!(still, Some(steve()));
    assert_eq!(auth.profile().await, Some(steve()));
    assert_eq!(vault.token_of("def"), None);
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token"));
    assert_eq!(accounts.saved().accounts, [Account::from(&steve())]);
}

#[tokio::test]
async fn renewal_that_ends_after_a_switch_away_is_parked_for_later() {
    let (auth, _) = two_accounts(
        UNREACHABLE_APP,
        MemoryVault::default(),
        MemoryMembership::default(),
    );

    let renewed = auth
        .settle("def", Ok(session_of(alex(), "alex-token")))
        .await
        .unwrap();

    assert_eq!(renewed, alex());
    assert_eq!(auth.profile().await, Some(steve()));
    assert_eq!(auth.switch("def").await.unwrap(), alex());
    assert_eq!(auth.access_token().await.as_deref(), Some("alex-token"));
    assert_eq!(auth.valid_app_access().await, None);
}

#[tokio::test]
async fn renewal_that_ends_after_a_switch_away_with_a_token_that_ran_out_is_not_parked() {
    let (auth, _) = two_accounts(
        UNREACHABLE_APP,
        MemoryVault::default(),
        MemoryMembership::default(),
    );
    let ran_out = Session {
        expires_at: Instant::now(),
        ..session_of(alex(), "alex-token")
    };

    let renewed = auth.settle("def", Ok(ran_out)).await.unwrap();

    assert_eq!(renewed, alex());
    assert!(auth.parked().is_empty());
    assert_eq!(auth.switch("def").await.unwrap().name, "Alex");
    assert_eq!(auth.access_token().await, None);
    assert!(
        auth.parked().contains_key("abc"),
        "the account left still lasts, so it is parked"
    );
}

#[tokio::test]
async fn restore_hands_over_when_the_sign_in_of_the_active_account_ran_out() {
    let (server, asked) = app_answering(vec![
        (200, MICROSOFT_TOKENS),
        (200, XBOX_TOKEN),
        (200, XBOX_TOKEN),
        (200, MINECRAFT_LOGIN),
        (200, ALEX_PROFILE),
        (503, APP_DOWN),
    ])
    .await;
    let vault = MemoryVault::default();
    vault.give(
        Token::Microsoft,
        "def",
        MemoryStore::holding("alex-refresh-token"),
    );
    let (auth, accounts) = two_accounts(&server, vault.clone(), MemoryMembership::default());
    *auth.session.write().await = None;

    let profile = auth.restore().await.unwrap().unwrap();

    assert_eq!(
        (profile.name.as_str(), profile.uuid.as_str()),
        ("Alex", "def")
    );
    assert_eq!(lines_of(&asked).len(), 6);
    assert_eq!(auth.take_ran_out(), [Account::from(&steve())]);
    assert!(auth.take_ran_out().is_empty(), "said once");
    let saved = accounts.saved();
    assert_eq!(saved.active.as_deref(), Some("def"));
    assert_eq!(saved.accounts.len(), 1);
    assert_eq!(
        saved.accounts[0].skin_url, None,
        "the head is brought up to date"
    );
    assert_eq!(vault.token_of("def").as_deref(), Some("refresh-token-2"));
}

#[tokio::test]
async fn the_game_never_starts_as_the_account_that_took_over() {
    let (auth, _) = two_accounts(
        UNREACHABLE_APP,
        MemoryVault::default(),
        MemoryMembership::default(),
    );
    auth.session.write().await.as_mut().unwrap().expires_at = Instant::now();
    auth.parked()
        .insert("def".into(), session_of(alex(), "alex-token"));

    let error = auth.player().await.unwrap_err();

    assert!(
        matches!(error, PlayerError::Lost(AuthError::SessionExpired)),
        "{error:?}"
    );
    assert_eq!(
        auth.profile().await.map(|profile| profile.name),
        Some("Alex".into())
    );
    assert_eq!(auth.take_ran_out(), [Account::from(&steve())]);
}
