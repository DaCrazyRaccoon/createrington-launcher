use super::*;

/// One token entry kept in memory, which counts how often it was read.
#[derive(Clone, Default)]
pub(crate) struct MemoryStore {
    token: Arc<StdMutex<Option<String>>>,
    pub(crate) loads: Arc<AtomicUsize>,
}

impl MemoryStore {
    pub(crate) fn holding(token: &str) -> Self {
        let store = Self::default();
        *store.token.lock().unwrap() = Some(token.to_owned());
        store
    }

    pub(crate) fn token(&self) -> Option<String> {
        self.token.lock().unwrap().clone()
    }
}

impl TokenStore for MemoryStore {
    fn load(&self) -> Result<Option<String>, StoreError> {
        self.loads.fetch_add(1, Ordering::SeqCst);
        Ok(self.token())
    }

    fn save(&self, token: &str) -> Result<(), StoreError> {
        *self.token.lock().unwrap() = Some(token.to_owned());
        Ok(())
    }

    fn clear(&self) -> Result<(), StoreError> {
        *self.token.lock().unwrap() = None;
        Ok(())
    }
}

/// An entry that holds nothing and fails when it is cleared.
pub(crate) struct BrokenStore;

impl TokenStore for BrokenStore {
    fn load(&self) -> Result<Option<String>, StoreError> {
        Ok(None)
    }

    fn save(&self, _token: &str) -> Result<(), StoreError> {
        Ok(())
    }

    fn clear(&self) -> Result<(), StoreError> {
        Err(StoreError::Failed("the keyring went away".into()))
    }
}

type Entries = HashMap<(Token, String), Arc<dyn TokenStore>>;

/// A vault in memory: an entry per token and account, and the two entries of an earlier launcher.
#[derive(Clone, Default)]
pub(crate) struct MemoryVault {
    entries: Arc<StdMutex<Entries>>,
    pub(crate) earlier_microsoft: MemoryStore,
    pub(crate) earlier_app: MemoryStore,
}

impl MemoryVault {
    /// Steve's Microsoft refresh token is kept in `store`, his app refresh token in `app_store`.
    pub(crate) fn holding(store: MemoryStore, app_store: impl TokenStore) -> Self {
        let vault = Self::default();
        vault.give(Token::Microsoft, "abc", store);
        vault.give(Token::App, "abc", app_store);
        vault
    }

    /// `store` becomes the entry of `token` for the account `uuid`.
    pub(crate) fn give(&self, token: Token, uuid: &str, store: impl TokenStore) {
        self.entries
            .lock()
            .unwrap()
            .insert((token, plain_uuid(uuid)), Arc::new(store));
    }

    /// The Microsoft refresh token kept for `uuid`.
    pub(crate) fn token_of(&self, uuid: &str) -> Option<String> {
        self.store(Token::Microsoft, uuid).load().unwrap()
    }

    pub(crate) fn app_token_of(&self, uuid: &str) -> Option<String> {
        self.store(Token::App, uuid).load().unwrap()
    }

    /// The Minecraft token kept for `uuid` and how long it still lasts.
    pub(crate) fn minecraft_token_of(&self, uuid: &str) -> Option<(String, Duration)> {
        self.kept(Token::Minecraft, uuid)
            .map(|kept| (kept.token, kept.left))
    }

    pub(crate) fn kept(&self, token: Token, uuid: &str) -> Option<Kept> {
        kept::read(&self.store(token, uuid).load().unwrap()?)
    }

    /// Keeps `value` for Steve as a token that lasts for `lasts` from now.
    pub(crate) fn put(&self, token: Token, value: &str, user_hash: Option<&str>, lasts: Duration) {
        let entry = kept::entry(value, user_hash, lasts).unwrap();
        self.store(token, "abc").save(&entry).unwrap();
    }

    /// Keeps `value` for Steve as a token that ran out a day ago.
    pub(crate) fn put_ran_out(&self, token: Token, value: &str) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let entry = format!(
            r#"{{"token":"{value}","userHash":"hash","keptAt":{},"expiresAt":{}}}"#,
            now - 2 * 86_400,
            now - 86_400
        );
        self.store(token, "abc").save(&entry).unwrap();
    }
}

impl Vault for MemoryVault {
    fn store(&self, token: Token, uuid: &str) -> Arc<dyn TokenStore> {
        let mut entries = self.entries.lock().unwrap();
        Arc::clone(
            entries
                .entry((token, plain_uuid(uuid)))
                .or_insert_with(|| Arc::new(MemoryStore::default())),
        )
    }

    fn earlier(&self, token: Token) -> Arc<dyn TokenStore> {
        match token {
            Token::Microsoft => Arc::new(self.earlier_microsoft.clone()),
            Token::App => Arc::new(self.earlier_app.clone()),
            other => panic!("no earlier launcher kept {other:?}"),
        }
    }
}

/// The list of accounts kept in memory.
#[derive(Clone, Default)]
pub(crate) struct MemoryAccounts(Arc<StdMutex<Accounts>>);

impl MemoryAccounts {
    /// A list of `profiles` with the first one active.
    pub(crate) fn listing(profiles: &[Profile]) -> Self {
        let mut accounts = Accounts::default();
        for profile in profiles {
            accounts.keep(Account::from(profile));
        }
        if let Some(first) = profiles.first() {
            accounts.activate(&first.uuid);
        }
        Self(Arc::new(StdMutex::new(accounts)))
    }

    pub(crate) fn saved(&self) -> Accounts {
        self.0.lock().unwrap().clone()
    }
}

impl AccountStore for MemoryAccounts {
    fn load(&self) -> Result<Accounts, StoreError> {
        Ok(self.saved())
    }

    fn save(&self, accounts: &Accounts) -> Result<(), StoreError> {
        *self.0.lock().unwrap() = accounts.clone();
        Ok(())
    }
}

/// The app's last verdict on each account, kept in memory.
#[derive(Clone, Default)]
pub(crate) struct MemoryMembership(Arc<StdMutex<Vec<(String, Membership)>>>);

impl MemoryMembership {
    pub(crate) fn holding(uuid: &str, membership: Membership) -> Self {
        let store = Self::default();
        store.0.lock().unwrap().push((uuid.to_owned(), membership));
        store
    }

    /// The verdict remembered for `uuid`.
    pub(crate) fn of(&self, uuid: &str) -> Option<Membership> {
        self.0
            .lock()
            .unwrap()
            .iter()
            .find(|(owner, _)| owner == uuid)
            .map(|(_, membership)| *membership)
    }
}

impl MembershipStore for MemoryMembership {
    fn remembered(&self, uuid: &str) -> Result<Option<Membership>, StoreError> {
        Ok(self.of(uuid))
    }

    fn remember(&self, uuid: &str, membership: Membership) -> Result<(), StoreError> {
        let mut players = self.0.lock().unwrap();
        players.retain(|(owner, _)| owner != uuid);
        players.push((uuid.to_owned(), membership));
        Ok(())
    }
}

/// An address of the main app nobody answers at.
pub(crate) const UNREACHABLE_APP: &str = "http://127.0.0.1:1";

/// The app's answer with the latest release of a pack.
pub(crate) const PACK: &str = r#"{"success":true,"data":{"version":"1.3.3","minecraftVersion":"1.21.1","modLoader":{"id":"neoforge-21.1.249"},"javaMajorVersion":21,"zip":{"fileId":9010443,"fileName":"pack.zip","url":"https://example.com/pack.zip","size":1,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d"}}}"#;
/// The app's answer to a refresh of Steve's app session: `app-token-2` and `app-refresh-token-2`.
pub(crate) const APP_SESSION_RENEWED: &str = r#"{"success":true,"data":{"accessToken":"app-token-2","expiresIn":900,"refreshToken":"app-refresh-token-2","player":{"minecraftUuid":"abc","minecraftUsername":"Steve"}}}"#;
/// The app's answer while Mojang does not answer it.
pub(crate) const APP_DOWN: &str = r#"{"success":false,"message":"Mojang is unavailable","error":{"statusCode":503,"code":"MOJANG_UNAVAILABLE"}}"#;
/// The app's answer to a launcher it no longer supports.
pub(crate) const UPDATE_REQUIRED: &str = r#"{"success":false,"message":"This version of the launcher is no longer supported. Update the launcher to continue.","error":{"statusCode":426,"code":"UPDATE_REQUIRED"}}"#;

/// Microsoft's answer to a refresh token it takes: `refresh-token-2` comes back.
pub(crate) const MICROSOFT_TOKENS: &str =
    r#"{"access_token":"microsoft-token","refresh_token":"refresh-token-2"}"#;
/// Microsoft's answer to a refresh token it no longer takes.
pub(crate) const DEAD_GRANT: &str = r#"{"error":"invalid_grant","error_description":"expired"}"#;
/// An answer of Xbox Live or XSTS that does not say how long its token lasts.
pub(crate) const XBOX_TOKEN: &str =
    r#"{"Token":"xbox-token","DisplayClaims":{"xui":[{"uhs":"hash"}]}}"#;
/// Xbox Live's answer with a user token that lasts two weeks.
pub(crate) const XBOX_USER_TIMED: &str = r#"{"IssueInstant":"2026-11-08T19:27:11.1234567Z","NotAfter":"2026-11-22T19:27:11.1234567Z","Token":"xbox-user-token","DisplayClaims":{"xui":[{"uhs":"hash"}]}}"#;
/// XSTS's answer with a token that lasts sixteen hours.
pub(crate) const XSTS_TIMED: &str = r#"{"IssueInstant":"2026-11-08T19:27:11.1234567Z","NotAfter":"2026-11-09T11:27:11.1234567Z","Token":"xsts-token","DisplayClaims":{"xui":[{"uhs":"hash"}]}}"#;
/// Minecraft's answer to a login: `minecraft-token-2`, for a day.
pub(crate) const MINECRAFT_LOGIN: &str =
    r#"{"access_token":"minecraft-token-2","expires_in":86400}"#;
pub(crate) const MINECRAFT_PROFILE: &str = r#"{"id":"abc","name":"Steve","skins":[]}"#;
pub(crate) const ALEX_PROFILE: &str = r#"{"id":"def","name":"Alex","skins":[]}"#;

fn build() -> Build {
    Build {
        version: "0.2.0".into(),
        platform: "windows-x86_64".into(),
    }
}

pub(crate) fn steve() -> Profile {
    Profile {
        name: "Steve".into(),
        uuid: "abc".into(),
        skin_url: None,
        membership: Membership::Member,
        app_reachable: true,
        offline: false,
    }
}

pub(crate) fn steve_as(membership: Membership) -> Profile {
    Profile {
        membership,
        ..steve()
    }
}

/// Steve as the window shows him while the app does not answer.
pub(crate) fn steve_offline(membership: Membership) -> Profile {
    Profile {
        membership,
        app_reachable: false,
        ..steve()
    }
}

/// Steve's app session, `app-token`, for `expires_in` seconds.
pub(crate) fn app_access(expires_in: u64) -> AppAccess {
    launcher_api::SessionData {
        access_token: "app-token".into(),
        expires_in,
        refresh_token: "app-refresh-token".into(),
        player: launcher_api::Player {
            minecraft_uuid: "abc".into(),
            minecraft_username: "Steve".into(),
        },
    }
    .into()
}

/// A session of `profile` whose Minecraft token lasts an hour, with Steve's app session for 15 minutes.
pub(crate) fn session_of(profile: Profile, access_token: &str) -> Session {
    Session {
        profile,
        access_token: access_token.into(),
        expires_at: Instant::now() + Duration::from_secs(3600),
        app: Some(app_access(900)),
        renewal: Renewal::default(),
    }
}

/// What the `Auth` of a test starts from. `nobody()` has a client id, an empty vault, no account
/// and no session, and its app is `UNREACHABLE_APP`; each method changes one of these.
pub(crate) struct Setup {
    client_id: Option<&'static str>,
    app_url: String,
    services: Option<String>,
    vault: MemoryVault,
    accounts: MemoryAccounts,
    membership: MemoryMembership,
    session: Option<Session>,
}

impl Setup {
    pub(crate) fn nobody() -> Self {
        Self {
            client_id: Some("client"),
            app_url: UNREACHABLE_APP.into(),
            services: None,
            vault: MemoryVault::default(),
            accounts: MemoryAccounts::default(),
            membership: MemoryMembership::default(),
            session: None,
        }
    }

    /// Steve is the one listed account. He is not signed in until `signed_in` says so.
    pub(crate) fn steve() -> Self {
        Self::nobody().accounts(MemoryAccounts::listing(&[steve()]))
    }

    pub(crate) fn without_client_id(mut self) -> Self {
        self.client_id = None;
        self
    }

    /// The main app answers at `url`.
    pub(crate) fn app(mut self, url: &str) -> Self {
        self.app_url = url.into();
        self
    }

    /// Microsoft, Xbox Live, XSTS and Minecraft answer at `url`. Without this they are the real ones.
    pub(crate) fn services(mut self, url: &str) -> Self {
        self.services = Some(url.into());
        self
    }

    /// One site at `url` answers as the main app and as every service.
    pub(crate) fn server(self, url: &str) -> Self {
        self.app(url).services(url)
    }

    pub(crate) fn vault(mut self, vault: MemoryVault) -> Self {
        self.vault = vault;
        self
    }

    /// Steve's Microsoft refresh token is kept in `store`, his app refresh token in `app_store`.
    pub(crate) fn tokens(self, store: MemoryStore, app_store: MemoryStore) -> Self {
        self.vault(MemoryVault::holding(store, app_store))
    }

    pub(crate) fn accounts(mut self, accounts: MemoryAccounts) -> Self {
        self.accounts = accounts;
        self
    }

    pub(crate) fn membership(mut self, membership: MemoryMembership) -> Self {
        self.membership = membership;
        self
    }

    /// Steve is signed in with the session `session_of` gives him.
    pub(crate) fn signed_in(self) -> Self {
        self.signed_in_as(steve())
    }

    pub(crate) fn signed_in_as(mut self, profile: Profile) -> Self {
        self.session = Some(session_of(profile, "minecraft-token"));
        self
    }

    pub(crate) fn without_app_session(mut self) -> Self {
        self.session().app = None;
        self
    }

    pub(crate) fn app_session_lasting(mut self, seconds: u64) -> Self {
        self.session().app = Some(app_access(seconds));
        self
    }

    pub(crate) fn minecraft_token_ran_out(mut self) -> Self {
        self.session().expires_at = Instant::now();
        self
    }

    fn session(&mut self) -> &mut Session {
        self.session
            .as_mut()
            .expect("signed_in comes before what changes the session")
    }

    pub(crate) fn auth(self) -> Auth {
        let mut auth = Auth::new(
            self.client_id,
            &self.app_url,
            &build(),
            self.vault,
            self.accounts,
            self.membership,
        )
        .unwrap();
        if let Some(url) = &self.services {
            auth.services = Services::at(url);
        }
        *auth.session.get_mut() = self.session;
        auth
    }
}

/// Steve's launcher the morning after: his Minecraft token ran out and his app session is about to.
/// The app and every service answer at `server`.
pub(crate) fn left_open_overnight(
    server: &str,
    store: MemoryStore,
    app_store: MemoryStore,
) -> Auth {
    Setup::steve()
        .tokens(store, app_store)
        .server(server)
        .signed_in()
        .minecraft_token_ran_out()
        .app_session_lasting(30)
        .auth()
}

/// Starts a sign-in and waits until it has opened the browser: the running sign-in and the address it opened.
pub(crate) async fn waiting_sign_in(
    auth: &Arc<Auth>,
) -> (JoinHandle<Result<Profile, AuthError>>, String) {
    let (opened, url) = oneshot::channel();
    let auth = Arc::clone(auth);
    let flow = tokio::spawn(async move {
        auth.sign_in(move |url| opened.send(url.to_owned()).map_err(|_| String::new()))
            .await
    });
    let url = url.await.unwrap();
    (flow, url)
}

/// A site that gives `answers` in turn, whoever asks: its address and the site.
pub(crate) async fn app_answering(answers: Vec<(u16, &'static str)>) -> (String, Site) {
    let site = Site::in_turn(answers.into_iter().map(|(status, body)| (status, "", body))).await;
    (site.url(""), site)
}

/// Each request the site got, as its request line and the bearer token it came with.
pub(crate) fn lines_of(site: &Site) -> Vec<String> {
    let heads = site.heads();
    heads
        .iter()
        .map(|head| {
            let line = head.lines().next().unwrap_or_default();
            let token = head
                .lines()
                .find_map(|line| line.strip_prefix("authorization: bearer "))
                .unwrap_or("none");
            format!("{line} as {token}")
        })
        .collect()
}

/// The method and path of each request the site got.
pub(crate) fn paths(site: &Site) -> Vec<String> {
    lines_of(site)
        .iter()
        .map(|line| line.split(' ').take(2).collect::<Vec<_>>().join(" "))
        .collect()
}
