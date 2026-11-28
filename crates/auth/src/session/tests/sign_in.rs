use super::{accounts::downloading, *};

const SIGN_IN_CHAIN: [(u16, &str); 5] = [
    (200, MICROSOFT_TOKENS),
    (200, XBOX_USER_TIMED),
    (200, XSTS_TIMED),
    (200, MINECRAFT_LOGIN),
    (200, MINECRAFT_PROFILE),
];

async fn browser_comes_back(sign_in_url: &str) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let sign_in_url = url::Url::parse(sign_in_url).unwrap();
    let query: HashMap<_, _> = sign_in_url.query_pairs().into_owned().collect();
    let port: u16 = query["redirect_uri"]
        .rsplit(':')
        .next()
        .unwrap()
        .parse()
        .unwrap();
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .unwrap();
    let request = format!(
        "GET /?code=code&state={} HTTP/1.1\r\nHost: localhost\r\n\r\n",
        query["state"]
    );
    stream.write_all(request.as_bytes()).await.unwrap();
    let mut page = String::new();
    stream.read_to_string(&mut page).await.unwrap();
}

fn stored_for(vault: &MemoryVault, uuid: &str) -> Vec<Token> {
    Token::ALL
        .into_iter()
        .filter(|token| vault.store(*token, uuid).load().unwrap().is_some())
        .collect()
}

struct ListWatchingStore {
    accounts: MemoryAccounts,
    listed_at_save: Arc<StdMutex<Vec<bool>>>,
}

impl TokenStore for ListWatchingStore {
    fn load(&self) -> Result<Option<String>, StoreError> {
        Ok(None)
    }

    fn save(&self, _token: &str) -> Result<(), StoreError> {
        let listed = !self.accounts.saved().is_empty();
        self.listed_at_save.lock().unwrap().push(listed);
        Ok(())
    }

    fn clear(&self) -> Result<(), StoreError> {
        Ok(())
    }
}

#[tokio::test]
async fn cancelled_sign_in_of_another_account_leaves_the_active_one_as_it_was() {
    let store = MemoryStore::holding("refresh-token");
    let auth = Arc::new(
        Setup::steve()
            .tokens(store.clone(), MemoryStore::default())
            .signed_in()
            .auth(),
    );
    let (flow, _) = waiting_sign_in(&auth).await;

    assert_eq!(
        auth.app_access_token().await.unwrap().as_deref(),
        Some("app-token")
    );
    auth.cancel_sign_in();

    assert!(matches!(flow.await.unwrap(), Err(AuthError::Cancelled)));
    assert_eq!(auth.profile().await, Some(steve()));
    assert_eq!(store.token().as_deref(), Some("refresh-token"));
    assert_eq!(auth.accounts().accounts, [Account::from(&steve())]);
    assert!(auth.accounts().is_active("abc"));
}

#[tokio::test]
async fn build_without_a_client_id_cannot_sign_in() {
    let auth = Setup::nobody().without_client_id().auth();
    let result = auth.sign_in(|_| panic!("the browser must not open")).await;
    assert!(matches!(result, Err(AuthError::NotConfigured)));
}

#[tokio::test]
async fn browser_that_does_not_open_ends_the_sign_in() {
    let auth = Setup::nobody().auth();
    let result = auth.sign_in(|_| Err("no browser".into())).await;
    assert!(matches!(result, Err(AuthError::Browser(_))));
}

#[tokio::test]
async fn browser_failure_does_not_carry_the_sign_in_address() {
    let auth = Setup::nobody().auth();
    let result = auth
        .sign_in(|url| Err(format!("could not open {url}")))
        .await;
    let Err(error) = result else {
        panic!("the sign-in must fail");
    };
    assert_eq!(error.detail(), "could not open <sign-in address>");
}

#[tokio::test]
async fn waiting_sign_in_blocks_a_second_one_and_stops_on_one_cancel() {
    let auth = Arc::new(Setup::nobody().auth());
    let (flow, url) = waiting_sign_in(&auth).await;
    assert!(url.contains("code_challenge_method=S256"));
    assert!(url.contains("redirect_uri=http%3A%2F%2Flocalhost%3A"));

    let second = auth.sign_in(|_| Ok(())).await;
    assert!(matches!(second, Err(AuthError::InProgress)));

    auth.cancel_sign_in();
    assert!(matches!(flow.await.unwrap(), Err(AuthError::Cancelled)));
}

#[tokio::test]
async fn cancel_is_kept_for_a_step_that_has_not_started_waiting() {
    let auth = Setup::nobody().auth();
    auth.cancel_sign_in();
    let step = auth
        .unless_cancelled(std::future::pending::<Result<(), AuthError>>())
        .await;
    assert!(matches!(step, Err(AuthError::Cancelled)));
}

#[tokio::test]
async fn sign_in_keeps_the_tokens_of_the_account_it_enters() {
    let (server, _) = app_answering(SIGN_IN_CHAIN.to_vec()).await;
    let vault = MemoryVault::default();
    let accounts = MemoryAccounts::default();
    let auth = Arc::new(
        Setup::nobody()
            .services(&server)
            .vault(vault.clone())
            .accounts(accounts.clone())
            .auth(),
    );

    let (flow, url) = waiting_sign_in(&auth).await;
    browser_comes_back(&url).await;

    assert_eq!(flow.await.unwrap().unwrap().name, "Steve");
    assert_eq!(
        stored_for(&vault, "abc"),
        [Token::Minecraft, Token::Xsts, Token::Xbox, Token::Microsoft]
    );
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token-2"));
    assert_eq!(
        vault.minecraft_token_of("abc").unwrap().0,
        "minecraft-token-2"
    );
    assert_eq!(accounts.saved().active.as_deref(), Some("abc"));
}

#[tokio::test]
async fn sign_in_keeps_its_tokens_before_the_account_can_be_signed_out() {
    let (server, _) = app_answering(SIGN_IN_CHAIN.to_vec()).await;
    let vault = MemoryVault::default();
    let accounts = MemoryAccounts::default();
    let listed_at_save = Arc::new(StdMutex::new(Vec::new()));
    for token in Token::DERIVED {
        let store = ListWatchingStore {
            accounts: accounts.clone(),
            listed_at_save: Arc::clone(&listed_at_save),
        };
        vault.give(token, "abc", store);
    }
    let auth = Arc::new(
        Setup::nobody()
            .services(&server)
            .vault(vault.clone())
            .accounts(accounts.clone())
            .auth(),
    );

    let (flow, url) = waiting_sign_in(&auth).await;
    browser_comes_back(&url).await;

    flow.await.unwrap().unwrap();
    assert_eq!(*listed_at_save.lock().unwrap(), [false, false, false]);
    assert_eq!(accounts.saved().active.as_deref(), Some("abc"));
}

#[tokio::test]
async fn sign_in_the_app_refuses_for_the_version_keeps_no_token() {
    let mut answers = SIGN_IN_CHAIN.to_vec();
    answers.push((426, UPDATE_REQUIRED));
    let (server, asked) = app_answering(answers).await;
    let vault = MemoryVault::default();
    let accounts = MemoryAccounts::default();
    let auth = Arc::new(
        Setup::nobody()
            .server(&server)
            .vault(vault.clone())
            .accounts(accounts.clone())
            .auth(),
    );

    let (flow, url) = waiting_sign_in(&auth).await;
    browser_comes_back(&url).await;

    let result = flow.await.unwrap();
    assert!(
        matches!(result, Err(AuthError::UpdateRequired)),
        "{result:?}"
    );
    assert_eq!(lines_of(&asked).len(), 6);
    assert_eq!(stored_for(&vault, "abc"), []);
    assert!(accounts.saved().is_empty());
    assert_eq!(auth.profile().await, None);
}

#[tokio::test]
async fn sign_in_cancelled_while_the_app_is_asked_keeps_no_token() {
    let (server, _) = app_answering(SIGN_IN_CHAIN.to_vec()).await;
    let vault = MemoryVault::default();
    let accounts = MemoryAccounts::default();
    let auth = Arc::new(
        Setup::nobody()
            .services(&server)
            .app(&silent_url().await)
            .vault(vault.clone())
            .accounts(accounts.clone())
            .auth(),
    );
    let mut steps = auth.step_changes();

    let (flow, url) = waiting_sign_in(&auth).await;
    browser_comes_back(&url).await;
    steps
        .wait_for(|step| *step == Some(SignInStep::Membership))
        .await
        .unwrap();
    auth.cancel_sign_in();

    assert!(matches!(flow.await.unwrap(), Err(AuthError::Cancelled)));
    assert_eq!(stored_for(&vault, "abc"), []);
    assert!(accounts.saved().is_empty());
}

#[tokio::test]
async fn sign_in_of_another_account_is_refused_while_something_downloads_and_keeps_no_token() {
    let mut answers = SIGN_IN_CHAIN.to_vec();
    answers[4] = (200, ALEX_PROFILE);
    let (server, asked) = app_answering(answers).await;
    let vault = MemoryVault::default();
    let accounts = MemoryAccounts::listing(&[steve()]);
    let (auth, started) = downloading(
        Setup::nobody()
            .server(&server)
            .vault(vault.clone())
            .accounts(accounts.clone())
            .signed_in()
            .auth(),
    );
    started.store(false, Ordering::SeqCst);
    let auth = Arc::new(auth);

    let (flow, url) = waiting_sign_in(&auth).await;
    started.store(true, Ordering::SeqCst);
    browser_comes_back(&url).await;

    let result = flow.await.unwrap();
    assert!(matches!(result, Err(AuthError::Downloading)), "{result:?}");
    assert_eq!(lines_of(&asked).len(), 5, "the app is not asked");
    assert_eq!(stored_for(&vault, "def"), []);
    assert_eq!(accounts.saved().accounts, [Account::from(&steve())]);
    assert_eq!(auth.profile().await, Some(steve()));
    assert_eq!(auth.bearer().await.as_deref(), Some("app-token"));
}

#[tokio::test]
async fn sign_in_of_the_active_account_goes_through_while_something_downloads() {
    let (server, _) = app_answering(SIGN_IN_CHAIN.to_vec()).await;
    let (auth, _downloading) = downloading(Setup::steve().services(&server).signed_in().auth());
    let auth = Arc::new(auth);

    let (flow, url) = waiting_sign_in(&auth).await;
    browser_comes_back(&url).await;

    assert_eq!(flow.await.unwrap().unwrap().name, "Steve");
    assert!(auth.accounts().is_active("abc"));
}

#[tokio::test]
async fn sign_in_goes_through_while_something_downloads_and_nobody_is_signed_in() {
    let (server, _) = app_answering(SIGN_IN_CHAIN.to_vec()).await;
    let (auth, _downloading) = downloading(Setup::nobody().services(&server).auth());
    let auth = Arc::new(auth);

    let (flow, url) = waiting_sign_in(&auth).await;
    browser_comes_back(&url).await;

    assert_eq!(flow.await.unwrap().unwrap().name, "Steve");
    assert!(auth.accounts().is_active("abc"));
}

#[tokio::test]
async fn cancel_of_an_earlier_sign_in_does_not_stop_the_next_one() {
    let auth = Arc::new(Setup::nobody().auth());
    auth.cancel_sign_in();

    let (flow, _) = waiting_sign_in(&auth).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!flow.is_finished());

    auth.cancel_sign_in();
    assert!(matches!(flow.await.unwrap(), Err(AuthError::Cancelled)));
}
