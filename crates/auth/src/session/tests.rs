use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Mutex as StdMutex,
};

use launcher_api::{ApiError, AppSession, ErrorCode, PackSource};
use tokio::{sync::oneshot, task::JoinHandle};

use super::{app_calls::turned_away, *};
use crate::{error::XstsError, kept::Kept};

#[derive(Clone, Default)]
struct MemoryStore {
    token: Arc<StdMutex<Option<String>>>,
    loads: Arc<AtomicUsize>,
}

impl MemoryStore {
    fn holding(token: &str) -> Self {
        let store = Self::default();
        *store.token.lock().unwrap() = Some(token.to_owned());
        store
    }

    fn token(&self) -> Option<String> {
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

struct BrokenStore;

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

#[derive(Clone, Default)]
struct MemoryVault {
    microsoft: Arc<StdMutex<HashMap<String, Arc<dyn TokenStore>>>>,
    app: Arc<StdMutex<HashMap<String, Arc<dyn TokenStore>>>>,
    minecraft: Arc<StdMutex<HashMap<String, Arc<dyn TokenStore>>>>,
    xbox: Arc<StdMutex<HashMap<String, Arc<dyn TokenStore>>>>,
    xsts: Arc<StdMutex<HashMap<String, Arc<dyn TokenStore>>>>,
    earlier_microsoft: MemoryStore,
    earlier_app: MemoryStore,
}

impl MemoryVault {
    fn holding(store: MemoryStore, app_store: impl TokenStore) -> Self {
        let vault = Self::default();
        vault.give_microsoft("abc", store);
        vault
            .app
            .lock()
            .unwrap()
            .insert("abc".into(), Arc::new(app_store));
        vault
    }

    fn give_microsoft(&self, uuid: &str, store: MemoryStore) {
        self.microsoft
            .lock()
            .unwrap()
            .insert(uuid.into(), Arc::new(store));
    }

    fn give_app(&self, uuid: &str, store: MemoryStore) {
        self.app
            .lock()
            .unwrap()
            .insert(uuid.into(), Arc::new(store));
    }

    fn entry(
        entries: &StdMutex<HashMap<String, Arc<dyn TokenStore>>>,
        uuid: &str,
    ) -> Arc<dyn TokenStore> {
        let mut entries = entries.lock().unwrap();
        Arc::clone(
            entries
                .entry(plain_uuid(uuid))
                .or_insert_with(|| Arc::new(MemoryStore::default())),
        )
    }

    fn token_of(&self, uuid: &str) -> Option<String> {
        Self::entry(&self.microsoft, uuid).load().unwrap()
    }

    fn app_token_of(&self, uuid: &str) -> Option<String> {
        Self::entry(&self.app, uuid).load().unwrap()
    }

    fn minecraft_token_of(&self, uuid: &str) -> Option<(String, Duration)> {
        Self::kept_in(&self.minecraft, uuid).map(|kept| (kept.token, kept.left))
    }

    fn kept_in(
        entries: &StdMutex<HashMap<String, Arc<dyn TokenStore>>>,
        uuid: &str,
    ) -> Option<Kept> {
        kept::read(&Self::entry(entries, uuid).load().unwrap()?)
    }

    fn put(
        entries: &StdMutex<HashMap<String, Arc<dyn TokenStore>>>,
        token: &str,
        user_hash: Option<&str>,
        lasts: Duration,
    ) {
        let entry = kept::entry(token, user_hash, lasts).unwrap();
        Self::entry(entries, "abc").save(&entry).unwrap();
    }

    fn put_ran_out(entries: &StdMutex<HashMap<String, Arc<dyn TokenStore>>>, token: &str) {
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        let entry = format!(
            r#"{{"token":"{token}","userHash":"hash","keptAt":{},"expiresAt":{}}}"#,
            now - 2 * 86_400,
            now - 86_400
        );
        Self::entry(entries, "abc").save(&entry).unwrap();
    }
}

impl Vault for MemoryVault {
    fn microsoft(&self, uuid: &str) -> Arc<dyn TokenStore> {
        Self::entry(&self.microsoft, uuid)
    }

    fn app(&self, uuid: &str) -> Arc<dyn TokenStore> {
        Self::entry(&self.app, uuid)
    }

    fn minecraft(&self, uuid: &str) -> Arc<dyn TokenStore> {
        Self::entry(&self.minecraft, uuid)
    }

    fn xbox(&self, uuid: &str) -> Arc<dyn TokenStore> {
        Self::entry(&self.xbox, uuid)
    }

    fn xsts(&self, uuid: &str) -> Arc<dyn TokenStore> {
        Self::entry(&self.xsts, uuid)
    }

    fn earlier_microsoft(&self) -> Arc<dyn TokenStore> {
        Arc::new(self.earlier_microsoft.clone())
    }

    fn earlier_app(&self) -> Arc<dyn TokenStore> {
        Arc::new(self.earlier_app.clone())
    }
}

#[derive(Clone, Default)]
struct MemoryAccounts(Arc<StdMutex<Accounts>>);

impl MemoryAccounts {
    fn listing(profiles: &[Profile]) -> Self {
        let mut accounts = Accounts::default();
        for profile in profiles {
            accounts.keep(Account::from(profile));
        }
        if let Some(first) = profiles.first() {
            accounts.activate(&first.uuid);
        }
        Self(Arc::new(StdMutex::new(accounts)))
    }

    fn saved(&self) -> Accounts {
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

#[derive(Clone, Default)]
struct MemoryMembership(Arc<StdMutex<Vec<(String, Membership)>>>);

impl MemoryMembership {
    fn holding(uuid: &str, membership: Membership) -> Self {
        let store = Self::default();
        store.0.lock().unwrap().push((uuid.to_owned(), membership));
        store
    }

    fn of(&self, uuid: &str) -> Option<Membership> {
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

const UNREACHABLE_APP: &str = "http://127.0.0.1:1";

fn build() -> Build {
    Build {
        version: "0.2.0".into(),
        platform: "windows-x86_64".into(),
    }
}

fn auth_at(
    app_url: &str,
    client_id: Option<&str>,
    store: MemoryStore,
    app_store: MemoryStore,
    membership: MemoryMembership,
) -> Auth {
    Auth::new(
        client_id,
        app_url,
        &build(),
        MemoryVault::holding(store, app_store),
        MemoryAccounts::listing(&[steve()]),
        membership,
    )
    .unwrap()
}

fn auth(client_id: Option<&str>, store: MemoryStore) -> Auth {
    Auth::new(
        client_id,
        UNREACHABLE_APP,
        &build(),
        MemoryVault::holding(store, MemoryStore::default()),
        MemoryAccounts::default(),
        MemoryMembership::default(),
    )
    .unwrap()
}

fn steve() -> Profile {
    Profile {
        name: "Steve".into(),
        uuid: "abc".into(),
        skin_url: None,
        membership: Membership::Member,
        app_reachable: true,
        offline: false,
    }
}

fn steve_as(membership: Membership) -> Profile {
    Profile {
        membership,
        ..steve()
    }
}

fn steve_offline(membership: Membership) -> Profile {
    Profile {
        membership,
        app_reachable: false,
        ..steve()
    }
}

fn app_access(expires_in: u64) -> AppAccess {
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

async fn signed_in(store: MemoryStore, expires_at: Instant) -> Auth {
    let auth = auth_at(
        UNREACHABLE_APP,
        Some("client"),
        store,
        MemoryStore::default(),
        MemoryMembership::default(),
    );
    *auth.session.write().await = Some(Session {
        profile: steve(),
        access_token: "minecraft-token".into(),
        expires_at,
        app: Some(app_access(900)),
        renewal: Renewal::default(),
    });
    auth
}

async fn signed_in_without_app(store: MemoryStore, app_store: MemoryStore) -> Auth {
    signed_in_as(store, app_store, MemoryMembership::default(), steve()).await
}

async fn signed_in_unknown(store: MemoryStore, app_store: MemoryStore) -> Auth {
    signed_in_as(
        store,
        app_store,
        MemoryMembership::default(),
        steve_as(Membership::Unknown),
    )
    .await
}

async fn signed_in_as(
    store: MemoryStore,
    app_store: MemoryStore,
    membership: MemoryMembership,
    profile: Profile,
) -> Auth {
    let auth = auth_at(
        UNREACHABLE_APP,
        Some("client"),
        store,
        app_store,
        membership,
    );
    *auth.session.write().await = Some(Session {
        profile,
        access_token: "minecraft-token".into(),
        expires_at: Instant::now() + Duration::from_secs(3600),
        app: None,
        renewal: Renewal::default(),
    });
    auth
}

async fn waiting_sign_in(auth: &Arc<Auth>) -> (JoinHandle<Result<Profile, AuthError>>, String) {
    let (opened, url) = oneshot::channel();
    let auth = Arc::clone(auth);
    let flow = tokio::spawn(async move {
        auth.sign_in(move |url| opened.send(url.to_owned()).map_err(|_| String::new()))
            .await
    });
    let url = url.await.unwrap();
    (flow, url)
}

#[tokio::test]
async fn restore_without_a_stored_token_shows_the_sign_in_screen() {
    let auth = auth(Some("client"), MemoryStore::default());
    assert_eq!(auth.restore().await.unwrap(), None);
    assert_eq!(auth.profile().await, None);
    assert_eq!(auth.access_token().await, None);
}

#[tokio::test]
async fn restore_keeps_a_session_that_is_still_valid() {
    let store = MemoryStore::holding("refresh-token");
    let expires_at = Instant::now() + Duration::from_secs(3600);
    let auth = signed_in(store.clone(), expires_at).await;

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
    let auth = signed_in(store.clone(), Instant::now()).await;
    assert_eq!(auth.access_token().await, None);

    assert_eq!(auth.restore().await.unwrap(), None);
    assert_eq!(store.loads.load(Ordering::SeqCst), 1);
    assert_eq!(auth.profile().await, None);
}

async fn steps_during<T>(
    auth: &Auth,
    run: impl Future<Output = T>,
) -> (T, Vec<Option<SignInStep>>) {
    let mut steps = auth.step.subscribe();
    let mut seen = Vec::new();
    tokio::pin!(run);
    loop {
        tokio::select! {
            biased;
            _ = steps.changed() => seen.push(*steps.borrow_and_update()),
            result = &mut run => {
                if steps.has_changed().unwrap() {
                    seen.push(*steps.borrow_and_update());
                }
                return (result, seen);
            }
        }
    }
}

#[tokio::test]
async fn restore_that_asks_nobody_reports_no_step() {
    let signed_out = auth(Some("client"), MemoryStore::default());
    let (profile, steps) = steps_during(&signed_out, signed_out.restore()).await;
    assert_eq!(profile.unwrap(), None);
    assert_eq!(steps, []);

    let expires_at = Instant::now() + Duration::from_secs(3600);
    let signed_in = signed_in(MemoryStore::holding("refresh-token"), expires_at).await;
    let (profile, steps) = steps_during(&signed_in, signed_in.restore()).await;
    assert_eq!(profile.unwrap(), Some(steve()));
    assert_eq!(steps, []);
}

#[tokio::test]
async fn restore_that_only_asks_the_app_reports_the_membership_step() {
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = signed_in_without_app(store, app_store).await;

    let (profile, steps) = steps_during(&auth, auth.restore()).await;

    assert!(profile.unwrap().is_some());
    assert_eq!(steps, [Some(SignInStep::Membership), None]);
    assert_eq!(auth.step(), None);
}

#[tokio::test]
async fn restore_the_app_does_not_answer_leaves_no_step_behind() {
    let store = MemoryStore::holding("refresh-token");
    let auth = signed_in_unknown(store, MemoryStore::default()).await;

    let (result, steps) = steps_during(&auth, auth.restore()).await;

    assert_eq!(result.unwrap(), Some(steve_offline(Membership::Unknown)));
    assert_eq!(steps, [Some(SignInStep::Membership), None]);
}

#[tokio::test]
async fn sign_in_reports_no_step_while_the_browser_is_open() {
    let auth = Arc::new(auth(Some("client"), MemoryStore::default()));
    let (flow, _) = waiting_sign_in(&auth).await;
    assert_eq!(auth.step(), None);

    auth.cancel_sign_in();
    assert!(matches!(flow.await.unwrap(), Err(AuthError::Cancelled)));
    assert_eq!(auth.step(), None);
}

#[test]
fn steps_are_named_for_the_ui_in_kebab_case() {
    let names = [
        (SignInStep::Microsoft, "microsoft"),
        (SignInStep::XboxLive, "xbox-live"),
        (SignInStep::Xsts, "xsts"),
        (SignInStep::Minecraft, "minecraft"),
        (SignInStep::Profile, "profile"),
        (SignInStep::Membership, "membership"),
    ];
    for (step, name) in names {
        assert_eq!(serde_json::to_string(&step).unwrap(), format!("\"{name}\""));
    }
}

#[tokio::test]
async fn known_player_gets_in_while_the_app_is_down() {
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = signed_in_without_app(store.clone(), app_store.clone()).await;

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
    let auth = signed_in_unknown(store, app_store).await;

    let profile = auth.restore().await.unwrap().unwrap();
    assert_eq!(profile.membership, Membership::Unknown);
}

#[tokio::test]
async fn remembered_verdict_is_used_while_the_app_is_down() {
    let store = MemoryStore::holding("refresh-token");
    let remembered = MemoryMembership::holding("abc", Membership::NotAMember);
    let auth = signed_in_as(
        store,
        MemoryStore::default(),
        remembered,
        steve_as(Membership::Unknown),
    )
    .await;

    let profile = auth.restore().await.unwrap().unwrap();

    assert_eq!(profile, steve_offline(Membership::NotAMember));
    assert!(matches!(auth.app_access_token().await, Ok(None)));
    assert_eq!(auth.membership().await, Some(Membership::NotAMember));
}

#[tokio::test]
async fn app_token_is_not_waited_for_while_nobody_is_signed_in() {
    let auth = Arc::new(auth(Some("client"), MemoryStore::default()));
    let (flow, _) = waiting_sign_in(&auth).await;

    let token = tokio::time::timeout(Duration::from_secs(1), auth.app_access_token()).await;
    assert!(matches!(token, Ok(Ok(None))));

    auth.cancel_sign_in();
    assert!(matches!(flow.await.unwrap(), Err(AuthError::Cancelled)));
}

#[tokio::test]
async fn unknown_player_gets_in_without_a_verdict_while_the_app_is_down() {
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::default();
    let auth = signed_in_unknown(store.clone(), app_store).await;

    let profile = auth.restore().await.unwrap().unwrap();
    assert_eq!(profile.membership, Membership::Unknown);
    assert_eq!(store.token().as_deref(), Some("refresh-token"));
}

#[tokio::test]
async fn player_turned_away_during_a_call_stays_signed_in_and_is_remembered() {
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let remembered = MemoryMembership::default();
    let auth = signed_in_as(
        store.clone(),
        app_store.clone(),
        remembered.clone(),
        steve(),
    )
    .await;
    auth.session.write().await.as_mut().unwrap().app = Some(app_access(900));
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
    let auth = signed_in_unknown(
        MemoryStore::holding("refresh-token"),
        MemoryStore::default(),
    )
    .await;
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

async fn app_answering(answers: Vec<(u16, &'static str)>) -> (String, Arc<StdMutex<Vec<String>>>) {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    let asked = Arc::new(StdMutex::new(Vec::new()));
    let seen = asked.clone();
    tokio::spawn(async move {
        for (status, body) in answers {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = Vec::new();
            let mut chunk = [0u8; 1024];
            let text = loop {
                let read = stream.read(&mut chunk).await.unwrap();
                request.extend_from_slice(&chunk[..read]);
                let text = String::from_utf8_lossy(&request).to_ascii_lowercase();
                let Some((head, sent)) = text.split_once("\r\n\r\n") else {
                    continue;
                };
                let length = head
                    .lines()
                    .find_map(|line| line.strip_prefix("content-length: ")?.parse().ok())
                    .unwrap_or(0);
                if read == 0 || sent.len() >= length {
                    break text;
                }
            };
            let line = text.lines().next().unwrap_or_default().to_owned();
            let token = text
                .lines()
                .find_map(|line| line.strip_prefix("authorization: bearer "))
                .unwrap_or("none");
            seen.lock().unwrap().push(format!("{line} as {token}"));
            let answer = format!(
                "HTTP/1.1 {status} Answer\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
            stream.write_all(answer.as_bytes()).await.unwrap();
        }
    });
    (format!("http://{address}"), asked)
}

async fn signed_in_at(app_url: &str, store: MemoryStore, app_store: MemoryStore) -> Auth {
    let auth = auth_at(
        app_url,
        Some("client"),
        store,
        app_store,
        MemoryMembership::default(),
    );
    *auth.session.write().await = Some(Session {
        profile: steve(),
        access_token: "minecraft-token".into(),
        expires_at: Instant::now() + Duration::from_secs(3600),
        app: Some(app_access(900)),
        renewal: Renewal::default(),
    });
    auth
}

const PACK: &str = r#"{"success":true,"data":{"version":"1.3.3","minecraftVersion":"1.21.1","modLoader":{"id":"neoforge-21.1.249"},"javaMajorVersion":21,"zip":{"fileId":9010443,"fileName":"pack.zip","url":"https://example.com/pack.zip","size":1,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d"}}}"#;

#[tokio::test]
async fn token_the_app_no_longer_takes_is_renewed_once_without_a_new_sign_in() {
    let invalid =
        r#"{"success":false,"message":"x","error":{"statusCode":401,"code":"INVALID_TOKEN"}}"#;
    let renewed = r#"{"success":true,"data":{"accessToken":"app-token-2","expiresIn":900,"refreshToken":"app-refresh-token-2","player":{"minecraftUuid":"abc","minecraftUsername":"Steve"}}}"#;
    let (app, asked) = app_answering(vec![(401, invalid), (200, renewed), (200, PACK)]).await;
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = signed_in_at(
        &app,
        MemoryStore::holding("refresh-token"),
        app_store.clone(),
    )
    .await;

    let pack = auth.latest_pack("createrington").await.unwrap();

    assert_eq!(pack.version, "1.3.3");
    let asked = asked.lock().unwrap().clone();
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

const MICROSOFT_TOKENS: &str =
    r#"{"access_token":"microsoft-token","refresh_token":"refresh-token-2"}"#;
const XBOX_TOKEN: &str = r#"{"Token":"xbox-token","DisplayClaims":{"xui":[{"uhs":"hash"}]}}"#;
const MINECRAFT_LOGIN: &str = r#"{"access_token":"minecraft-token-2","expires_in":86400}"#;
const MINECRAFT_PROFILE: &str = r#"{"id":"abc","name":"Steve","skins":[]}"#;

async fn left_open_overnight(server: &str, store: MemoryStore, app_store: MemoryStore) -> Auth {
    let mut auth = signed_in_at(server, store, app_store).await;
    auth.services = Services::at(server);
    {
        let mut session = auth.session.write().await;
        let session = session.as_mut().unwrap();
        session.expires_at = Instant::now();
        session.app = Some(app_access(30));
    }
    auth
}

#[tokio::test]
async fn minecraft_session_that_ran_out_is_renewed_once_before_the_app_session() {
    let renewed = r#"{"success":true,"data":{"accessToken":"app-token-2","expiresIn":900,"refreshToken":"app-refresh-token-2","player":{"minecraftUuid":"abc","minecraftUsername":"Steve"}}}"#;
    let (server, asked) = app_answering(vec![
        (200, MICROSOFT_TOKENS),
        (200, XBOX_TOKEN),
        (200, XBOX_TOKEN),
        (200, MINECRAFT_LOGIN),
        (200, MINECRAFT_PROFILE),
        (200, renewed),
        (200, PACK),
    ])
    .await;
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = left_open_overnight(&server, store.clone(), app_store.clone()).await;

    let pack = auth.latest_pack("createrington").await.unwrap();

    assert_eq!(pack.version, "1.3.3");
    let asked = asked.lock().unwrap().clone();
    let requests: Vec<String> = asked
        .iter()
        .map(|line| line.split(' ').take(2).collect::<Vec<_>>().join(" "))
        .collect();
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
    let dead_grant = r#"{"error":"invalid_grant","error_description":"expired"}"#;
    let (server, asked) = app_answering(vec![(400, dead_grant)]).await;
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = left_open_overnight(&server, store.clone(), app_store.clone()).await;

    let error = auth.latest_pack("createrington").await.unwrap_err();

    assert!(
        matches!(error, ApiError::SignedOut { code: None }),
        "{error}"
    );
    assert_eq!(asked.lock().unwrap().len(), 1);
    assert_eq!(auth.profile().await, None);
    assert_eq!(store.token(), None);
    assert_eq!(app_store.token(), None);
    assert_eq!(auth.step(), None);
}

#[tokio::test]
async fn minecraft_session_without_a_stored_refresh_token_signs_the_player_out() {
    let (server, asked) = app_answering(vec![]).await;
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = left_open_overnight(&server, MemoryStore::default(), app_store.clone()).await;
    auth.publish(Some(Membership::Member));
    let mut changes = auth.membership_changes();
    changes.borrow_and_update();

    let error = auth.latest_pack("createrington").await.unwrap_err();

    assert!(
        matches!(error, ApiError::SignedOut { code: None }),
        "{error}"
    );
    assert_eq!(asked.lock().unwrap().len(), 0);
    assert_eq!(auth.profile().await, None);
    assert_eq!(app_store.token(), None);
    assert!(changes.has_changed().unwrap());
    assert_eq!(*changes.borrow_and_update(), None);
}

async fn refusing() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    drop(listener);
    format!("http://{address}")
}

fn after_last_run(lasts: Duration) -> MemoryVault {
    let vault = MemoryVault::default();
    vault.give_microsoft("abc", MemoryStore::holding("refresh-token"));
    if lasts.is_zero() {
        MemoryVault::put_ran_out(&vault.minecraft, "stored-minecraft-token");
    } else {
        MemoryVault::put(&vault.minecraft, "stored-minecraft-token", None, lasts);
    }
    vault
}

fn paths(asked: &StdMutex<Vec<String>>) -> Vec<String> {
    asked
        .lock()
        .unwrap()
        .iter()
        .map(|line| line.split(' ').take(2).collect::<Vec<_>>().join(" "))
        .collect()
}

const HOUR: Duration = Duration::from_secs(60 * 60);
const XBOX_USER_TIMED: &str = r#"{"IssueInstant":"2026-11-08T19:27:11.1234567Z","NotAfter":"2026-11-22T19:27:11.1234567Z","Token":"xbox-user-token","DisplayClaims":{"xui":[{"uhs":"hash"}]}}"#;
const XSTS_TIMED: &str = r#"{"IssueInstant":"2026-11-08T19:27:11.1234567Z","NotAfter":"2026-11-09T11:27:11.1234567Z","Token":"xsts-token","DisplayClaims":{"xui":[{"uhs":"hash"}]}}"#;

fn cold_start(microsoft: &str, vault: MemoryVault) -> Auth {
    let mut auth = Auth::new(
        Some("client"),
        UNREACHABLE_APP,
        &build(),
        vault,
        MemoryAccounts::listing(&[steve()]),
        MemoryMembership::holding("abc", Membership::Member),
    )
    .unwrap();
    auth.services = Services::at(microsoft);
    auth
}

#[tokio::test]
async fn cold_start_while_microsoft_refuses_connections_plays_on_the_stored_token() {
    let vault = after_last_run(Duration::from_secs(3600));
    let auth = cold_start(&refusing().await, vault.clone());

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
    assert_eq!(asked.lock().unwrap().len(), 2, "Play asks Microsoft again");
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token"));
    assert_eq!(
        auth.profile().await.map(|profile| profile.offline),
        Some(true)
    );
}

#[tokio::test]
async fn microsoft_refusing_the_stored_sign_in_signs_out_and_drops_every_kept_token() {
    let dead_grant = r#"{"error":"invalid_grant","error_description":"expired"}"#;
    let (server, asked) = app_answering(vec![(400, dead_grant)]).await;
    let vault = after_last_run(Duration::ZERO);
    MemoryVault::put_ran_out(&vault.xsts, "xsts-token");
    MemoryVault::put_ran_out(&vault.xbox, "xbox-user-token");
    let auth = cold_start(&server, vault.clone());

    assert_eq!(auth.restore().await.unwrap(), None);

    assert_eq!(paths(&asked), ["post /token"]);
    assert_eq!(auth.profile().await, None);
    assert_eq!(vault.token_of("abc"), None);
    assert_eq!(vault.minecraft("abc").load().unwrap(), None);
    assert_eq!(vault.xsts("abc").load().unwrap(), None);
    assert_eq!(vault.xbox("abc").load().unwrap(), None);
    assert!(auth.player().await.is_err());
}

#[tokio::test]
async fn offline_session_goes_back_online_once_minecraft_answers() {
    let vault = after_last_run(HOUR);
    let mut auth = cold_start(&refusing().await, vault.clone());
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
    assert!(asked.lock().unwrap()[0].ends_with("as stored-minecraft-token"));
    let player = auth.player().await.unwrap();
    assert_eq!(player.access_token, "stored-minecraft-token");
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token"));
}

#[tokio::test]
async fn start_after_the_minecraft_token_ran_out_logs_in_with_the_kept_xsts_token() {
    let (server, asked) =
        app_answering(vec![(200, MINECRAFT_LOGIN), (200, MINECRAFT_PROFILE)]).await;
    let vault = after_last_run(Duration::ZERO);
    MemoryVault::put(&vault.xsts, "xsts-token", Some("hash"), HOUR);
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
    MemoryVault::put_ran_out(&vault.xsts, "old-xsts-token");
    MemoryVault::put(&vault.xbox, "xbox-user-token", None, 24 * HOUR);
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
    let xsts = MemoryVault::kept_in(&vault.xsts, "abc").unwrap();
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

    assert_eq!(asked.lock().unwrap().len(), 5);
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token-2"));
    let user = MemoryVault::kept_in(&vault.xbox, "abc").unwrap();
    assert_eq!(user.token, "xbox-user-token");
    assert!(user.left > 13 * 24 * HOUR);
    assert_eq!(
        MemoryVault::kept_in(&vault.xsts, "abc").unwrap().token,
        "xsts-token"
    );
    assert_eq!(
        vault.minecraft_token_of("abc").unwrap().0,
        "minecraft-token-2"
    );

    auth.sign_out(None).await.unwrap();
    assert_eq!(vault.token_of("abc"), None);
    assert_eq!(vault.minecraft("abc").load().unwrap(), None);
    assert_eq!(vault.xsts("abc").load().unwrap(), None);
    assert_eq!(vault.xbox("abc").load().unwrap(), None);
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
    MemoryVault::put(&vault.xsts, "xsts-token", Some("hash"), HOUR);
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
    MemoryVault::put(&vault.xbox, "xbox-user-token", None, 24 * HOUR);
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
    MemoryVault::put(&vault.xbox, "xbox-user-token", None, 24 * HOUR);
    let auth = cold_start(&server, vault.clone());

    let restored = auth.restore().await;

    assert!(
        matches!(restored, Err(AuthError::Xsts(XstsError::ChildAccount))),
        "{restored:?}"
    );
    assert_eq!(paths(&asked), ["post /xsts/authorize"]);
    assert_eq!(vault.token_of("abc"), None);
    assert_eq!(vault.xbox("abc").load().unwrap(), None);
}

#[tokio::test]
async fn kept_tokens_that_answer_for_another_player_are_dropped() {
    let alex = r#"{"id":"def","name":"Alex","skins":[]}"#;
    let (server, asked) = app_answering(vec![
        (200, alex),
        (200, MICROSOFT_TOKENS),
        (200, XBOX_TOKEN),
        (200, XBOX_TOKEN),
        (200, MINECRAFT_LOGIN),
        (200, MINECRAFT_PROFILE),
    ])
    .await;
    let vault = after_last_run(HOUR);
    MemoryVault::put(&vault.xbox, "xbox-user-token", None, 24 * HOUR);
    let auth = cold_start(&server, vault.clone());

    let profile = auth.restore().await.unwrap().unwrap();

    assert_eq!(profile.uuid, "abc");
    assert_eq!(asked.lock().unwrap().len(), 6);
    assert_eq!(vault.xbox("abc").load().unwrap(), None);
    assert_eq!(
        vault.minecraft_token_of("abc").unwrap().0,
        "minecraft-token-2"
    );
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
    assert_eq!(vault.minecraft("abc").load().unwrap(), None);
}

#[tokio::test]
async fn failed_renewal_of_the_minecraft_session_is_not_tried_again_at_once() {
    let (server, asked) = app_answering(vec![(503, ""), (503, "")]).await;
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = left_open_overnight(&server, store, app_store).await;

    for _ in 0..2 {
        let error = auth.latest_pack("createrington").await.unwrap_err();
        assert!(matches!(error, ApiError::NoSession), "{error}");
    }
    assert_eq!(
        asked.lock().unwrap().len(),
        1,
        "the chain is not run again while the hold lasts"
    );
    assert_eq!(auth.profile().await, Some(steve()));

    end_the_hold(&auth).await;
    let error = auth.latest_pack("createrington").await.unwrap_err();
    assert!(matches!(error, ApiError::NoSession), "{error}");
    assert_eq!(asked.lock().unwrap().len(), 2, "the hold has passed");
}

#[tokio::test]
async fn player_is_the_signed_in_one_while_the_token_lasts() {
    let expires_at = Instant::now() + Duration::from_secs(3600);
    let auth = signed_in(MemoryStore::default(), expires_at).await;

    let player = auth.player().await.unwrap();

    assert_eq!(player.profile, steve());
    assert_eq!(player.access_token, "minecraft-token");
}

#[tokio::test]
async fn player_whose_token_ran_out_is_signed_in_again_first() {
    let renewed = r#"{"success":true,"data":{"accessToken":"app-token-2","expiresIn":900,"refreshToken":"app-refresh-token-2","player":{"minecraftUuid":"abc","minecraftUsername":"Steve"}}}"#;
    let (server, _) = app_answering(vec![
        (200, MICROSOFT_TOKENS),
        (200, XBOX_TOKEN),
        (200, XBOX_TOKEN),
        (200, MINECRAFT_LOGIN),
        (200, MINECRAFT_PROFILE),
        (200, renewed),
    ])
    .await;
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = left_open_overnight(&server, store, app_store).await;

    let player = auth.player().await.unwrap();

    assert_eq!(player.profile, steve());
    assert_eq!(player.access_token, "minecraft-token-2");
}

#[tokio::test]
async fn renewal_microsoft_cannot_answer_keeps_the_player_signed_in_offline_and_says_why() {
    let (server, asked) = app_answering(vec![(503, "")]).await;
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = left_open_overnight(&server, store.clone(), app_store).await;

    let error = auth.player().await.unwrap_err();

    assert!(
        matches!(error, PlayerError::Renewal(AuthError::OfflineTooLong)),
        "{error:?}"
    );
    assert_eq!(asked.lock().unwrap().len(), 1);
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
    let dead_grant = r#"{"error":"invalid_grant","error_description":"expired"}"#;
    let (server, asked) = app_answering(vec![(400, dead_grant)]).await;
    let vault = MemoryVault::holding(MemoryStore::holding("refresh-token"), BrokenStore);
    MemoryVault::put_ran_out(&vault.minecraft, "stored-minecraft-token");
    MemoryVault::put_ran_out(&vault.xsts, "xsts-token");
    MemoryVault::put_ran_out(&vault.xbox, "xbox-user-token");
    let accounts = MemoryAccounts::listing(&[steve()]);
    let mut auth = Auth::new(
        Some("client"),
        &server,
        &build(),
        vault.clone(),
        accounts.clone(),
        MemoryMembership::default(),
    )
    .unwrap();
    auth.services = Services::at(&server);
    *auth.session.write().await = Some(Session {
        profile: steve(),
        access_token: "minecraft-token".into(),
        expires_at: Instant::now(),
        app: None,
        renewal: Renewal::default(),
    });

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
    assert_eq!(asked.lock().unwrap().len(), 1);
    assert_eq!(auth.profile().await, None);
    assert!(accounts.saved().is_empty());
    assert_eq!(vault.token_of("abc"), None);
    assert_eq!(vault.minecraft("abc").load().unwrap(), None);
    assert_eq!(vault.xsts("abc").load().unwrap(), None);
    assert_eq!(vault.xbox("abc").load().unwrap(), None);
}

#[tokio::test]
async fn nobody_signed_in_leaves_no_player() {
    let auth = auth(Some("client"), MemoryStore::default());

    let error = auth.player().await.unwrap_err();

    assert!(matches!(error, PlayerError::SignedOut), "{error:?}");
    assert_eq!(
        error.to_string(),
        "Your sign-in has expired. Sign in again to play."
    );
}

#[tokio::test]
async fn releases_are_asked_for_by_page_as_the_player() {
    let releases = r#"{"success":true,"data":{"releases":[],"pagination":{"page":1,"limit":5,"total":0,"totalPages":0}}}"#;
    let (app, asked) = app_answering(vec![(200, releases)]).await;
    let auth = signed_in_at(
        &app,
        MemoryStore::holding("refresh-token"),
        MemoryStore::holding("abc:app-refresh-token"),
    )
    .await;

    let page = auth.pack_releases("createrington", 1, 5).await.unwrap();

    assert!(page.releases.is_empty());
    assert_eq!(page.pagination.page, 1);
    let asked = asked.lock().unwrap().clone();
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
    let auth = signed_in_at(
        &app,
        MemoryStore::holding("refresh-token"),
        MemoryStore::holding("abc:app-refresh-token"),
    )
    .await;

    let offered = auth.packs().await.unwrap();

    assert_eq!(offered.len(), 1);
    assert_eq!(offered[0].slug, "test-server");
    let asked = asked.lock().unwrap().clone();
    assert_eq!(asked.len(), 1, "{asked:?}");
    assert!(
        asked[0].starts_with("get /api/launcher/packs ") && asked[0].ends_with("as app-token"),
        "{asked:?}"
    );
}

#[tokio::test]
async fn player_the_app_turns_away_during_a_call_stays_signed_in_with_the_verdict() {
    let banned = r#"{"success":false,"message":"This player is banned","error":{"statusCode":403,"code":"BANNED"}}"#;
    let (app, asked) = app_answering(vec![(403, banned)]).await;
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = signed_in_at(&app, store.clone(), app_store.clone()).await;

    let error = auth.latest_pack("createrington").await.unwrap_err();

    assert_eq!(error.code(), Some(ErrorCode::Banned));
    assert_eq!(asked.lock().unwrap().len(), 1);
    assert_eq!(auth.profile().await, Some(steve_as(Membership::Banned)));
    assert_eq!(store.token().as_deref(), Some("refresh-token"));

    let again = auth.latest_pack("createrington").await.unwrap_err();
    assert_eq!(again.code(), Some(ErrorCode::Banned));
    assert_eq!(asked.lock().unwrap().len(), 1, "the app is not asked again");
}

#[tokio::test]
async fn renewal_the_app_refuses_is_told_apart_from_an_app_that_is_down() {
    let not_a_member =
        r#"{"success":false,"message":"x","error":{"statusCode":403,"code":"NOT_A_MEMBER"}}"#;
    let (app, asked) = app_answering(vec![(403, not_a_member)]).await;
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = signed_in_at(&app, MemoryStore::holding("refresh-token"), app_store).await;
    auth.session.write().await.as_mut().unwrap().app = None;

    let error = auth.latest_pack("createrington").await.unwrap_err();

    assert!(matches!(
        error,
        ApiError::Refused {
            status: 403,
            code: Some(ErrorCode::NotAMember),
            ..
        }
    ));
    assert_eq!(asked.lock().unwrap().len(), 1);
    assert_eq!(auth.profile().await, Some(steve_as(Membership::NotAMember)));
}

#[tokio::test]
async fn player_who_is_not_a_member_is_not_asked_about_at_every_call() {
    let (app, asked) = app_answering(vec![]).await;
    let auth = auth_at(
        &app,
        Some("client"),
        MemoryStore::holding("refresh-token"),
        MemoryStore::default(),
        MemoryMembership::default(),
    );
    *auth.session.write().await = Some(Session {
        profile: steve_as(Membership::NotAMember),
        access_token: "minecraft-token".into(),
        expires_at: Instant::now() + Duration::from_secs(3600),
        app: None,
        renewal: Renewal::default(),
    });

    let error = auth.latest_pack("createrington").await.unwrap_err();

    assert_eq!(error.code(), Some(ErrorCode::NotAMember));
    assert!(asked.lock().unwrap().is_empty());
    assert!(matches!(auth.app_access_token().await, Ok(None)));
}

const UPDATE_REQUIRED: &str = r#"{"success":false,"message":"This version of the launcher is no longer supported. Update the launcher to continue.","error":{"statusCode":426,"code":"UPDATE_REQUIRED"}}"#;

#[tokio::test]
async fn call_the_app_refuses_for_the_version_asks_for_an_update_and_keeps_the_player() {
    let (app, asked) = app_answering(vec![(426, UPDATE_REQUIRED)]).await;
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = signed_in_at(&app, store.clone(), app_store.clone()).await;

    let error = auth.latest_pack("createrington").await.unwrap_err();

    assert!(matches!(error, ApiError::UpdateRequired));
    let asked = asked.lock().unwrap().clone();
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
    let auth = signed_in_at(&app, store.clone(), app_store.clone()).await;
    auth.session.write().await.as_mut().unwrap().app = None;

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
    let auth = signed_in_without_app(store, app_store).await;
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

const APP_DOWN: &str = r#"{"success":false,"message":"Mojang is unavailable","error":{"statusCode":503,"code":"MOJANG_UNAVAILABLE"}}"#;

async fn signed_in_at_an_app_that_is_down(answers: usize) -> (Auth, Arc<StdMutex<Vec<String>>>) {
    let (app, asked) = app_answering(vec![(503, APP_DOWN); answers]).await;
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = signed_in_at(&app, MemoryStore::holding("refresh-token"), app_store).await;
    auth.session.write().await.as_mut().unwrap().app = None;
    (auth, asked)
}

async fn hold_left(auth: &Auth) -> Option<Duration> {
    auth.session
        .read()
        .await
        .as_ref()
        .and_then(|session| session.renewal.held_until)
        .map(|held_until| held_until.saturating_duration_since(Instant::now()))
}

async fn end_the_hold(auth: &Auth) {
    let mut session = auth.session.write().await;
    session.as_mut().unwrap().renewal.held_until = Some(Instant::now());
}

#[test]
fn renewal_hold_doubles_from_thirty_seconds_up_to_five_minutes() {
    let mut renewal = Renewal::default();
    assert!(!renewal.is_held());
    let holds: Vec<u64> = (0..7).map(|_| renewal.failed().as_secs()).collect();
    assert_eq!(holds, [30, 60, 120, 240, 300, 300, 300]);
    assert!(renewal.is_held());

    renewal.answered();
    assert!(!renewal.is_held());
    assert_eq!(renewal.failed().as_secs(), 30);

    assert!(Renewal::after(false).is_held());
    assert!(!Renewal::after(true).is_held());
}

#[tokio::test]
async fn app_that_gives_no_session_is_asked_once_per_hold() {
    let (auth, asked) = signed_in_at_an_app_that_is_down(8).await;

    for _ in 0..5 {
        assert!(matches!(
            auth.latest_pack("createrington").await,
            Err(ApiError::NoSession)
        ));
    }

    assert_eq!(asked.lock().unwrap().len(), 1);
    assert!(asked.lock().unwrap()[0].starts_with("post /api/launcher/auth/refresh "));
    let hold = hold_left(&auth).await.unwrap();
    assert!(
        hold > Duration::from_secs(25) && hold <= Duration::from_secs(30),
        "{hold:?}"
    );
    assert_eq!(
        auth.profile().await,
        Some(steve_offline(Membership::Member))
    );

    end_the_hold(&auth).await;
    assert!(matches!(
        auth.latest_pack("createrington").await,
        Err(ApiError::NoSession)
    ));
    assert!(matches!(auth.app_access_token().await, Ok(None)));

    assert_eq!(asked.lock().unwrap().len(), 2);
    let hold = hold_left(&auth).await.unwrap();
    assert!(
        hold > Duration::from_secs(55) && hold <= Duration::from_secs(60),
        "{hold:?}"
    );
}

#[tokio::test]
async fn calls_waiting_behind_a_renewal_that_failed_do_not_ask_again() {
    let (auth, asked) = signed_in_at_an_app_that_is_down(8).await;

    let answers = tokio::join!(
        auth.latest_pack("createrington"),
        auth.packs(),
        auth.pack_releases("createrington", 0, 5),
        auth.resolve_pack_files(&[1]),
        auth.bearer(),
    );

    assert!(matches!(answers.0, Err(ApiError::NoSession)));
    assert!(matches!(answers.1, Err(ApiError::NoSession)));
    assert!(matches!(answers.2, Err(ApiError::NoSession)));
    assert!(matches!(answers.3, Err(ApiError::NoSession)));
    assert_eq!(answers.4, None);
    assert_eq!(asked.lock().unwrap().len(), 1);
}

#[tokio::test]
async fn try_again_asks_the_app_at_once_and_its_failure_holds_the_next_call() {
    let (auth, asked) = signed_in_at_an_app_that_is_down(8).await;
    auth.latest_pack("createrington").await.unwrap_err();
    assert_eq!(asked.lock().unwrap().len(), 1);

    let profile = auth.restore().await.unwrap();

    assert_eq!(profile, Some(steve_offline(Membership::Member)));
    assert_eq!(asked.lock().unwrap().len(), 2);
    assert!(matches!(
        auth.latest_pack("createrington").await,
        Err(ApiError::NoSession)
    ));
    assert_eq!(asked.lock().unwrap().len(), 2);
    let hold = hold_left(&auth).await.unwrap();
    assert!(
        hold > Duration::from_secs(25) && hold <= Duration::from_secs(30),
        "{hold:?}"
    );
}

#[tokio::test]
async fn app_that_answers_again_ends_the_hold() {
    let renewed = r#"{"success":true,"data":{"accessToken":"app-token-2","expiresIn":900,"refreshToken":"app-refresh-token-2","player":{"minecraftUuid":"abc","minecraftUsername":"Steve"}}}"#;
    let (app, asked) = app_answering(vec![(503, APP_DOWN), (200, renewed), (200, PACK)]).await;
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = signed_in_at(&app, MemoryStore::holding("refresh-token"), app_store).await;
    auth.session.write().await.as_mut().unwrap().app = None;
    auth.latest_pack("createrington").await.unwrap_err();
    end_the_hold(&auth).await;

    let pack = auth.latest_pack("createrington").await.unwrap();

    assert_eq!(pack.version, "1.3.3");
    assert_eq!(asked.lock().unwrap().len(), 3);
    assert_eq!(hold_left(&auth).await, None);
    assert_eq!(auth.profile().await, Some(steve()));
}

#[tokio::test]
async fn renewal_the_app_refuses_for_the_version_is_held_like_one_it_did_not_answer() {
    let (app, asked) = app_answering(vec![(426, UPDATE_REQUIRED); 8]).await;
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = signed_in_at(&app, MemoryStore::holding("refresh-token"), app_store).await;
    auth.session.write().await.as_mut().unwrap().app = None;

    let error = auth.latest_pack("createrington").await.unwrap_err();
    assert!(matches!(error, ApiError::UpdateRequired));
    for _ in 0..4 {
        assert!(matches!(
            auth.latest_pack("createrington").await,
            Err(ApiError::NoSession)
        ));
    }

    assert_eq!(asked.lock().unwrap().len(), 1);
    let hold = hold_left(&auth).await.unwrap();
    assert!(
        hold > Duration::from_secs(25) && hold <= Duration::from_secs(30),
        "{hold:?}"
    );
    assert_eq!(auth.profile().await, Some(steve()));

    end_the_hold(&auth).await;
    assert!(matches!(
        auth.latest_pack("createrington").await,
        Err(ApiError::UpdateRequired)
    ));
    assert_eq!(asked.lock().unwrap().len(), 2);
}

#[tokio::test]
async fn challenge_mojang_refuses_is_not_run_again_until_the_hold_ends() {
    let (auth, asked) = signed_in_at_an_app_that_is_down(8).await;
    for refusal in [AuthError::MultiplayerDisabled, AuthError::MultiplayerBanned] {
        auth.session.write().await.as_mut().unwrap().renewal = Renewal::default();

        let error = auth.attach_app("abc", Err(refusal)).await.unwrap_err();

        assert!(matches!(
            error,
            AuthError::MultiplayerDisabled | AuthError::MultiplayerBanned
        ));
        assert!(matches!(
            auth.latest_pack("createrington").await,
            Err(ApiError::NoSession)
        ));
        assert!(matches!(auth.app_access_token().await, Ok(None)));
        assert!(asked.lock().unwrap().is_empty());
        assert!(hold_left(&auth).await.is_some());
        assert_eq!(auth.profile().await, Some(steve()));
    }
}

#[tokio::test]
async fn app_token_is_handed_out_only_while_it_lasts() {
    let auth = signed_in(MemoryStore::default(), Instant::now()).await;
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
    let expires_at = Instant::now() + Duration::from_secs(3600);
    let auth = signed_in(MemoryStore::default(), expires_at).await;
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

#[tokio::test]
async fn sign_out_removes_both_stored_tokens() {
    let store = MemoryStore::holding("refresh-token");
    let app_store = MemoryStore::holding("abc:app-refresh-token");
    let auth = signed_in_without_app(store.clone(), app_store.clone()).await;

    assert_eq!(auth.sign_out(None).await.unwrap(), None);
    assert_eq!(store.token(), None);
    assert_eq!(app_store.token(), None);
    assert_eq!(auth.profile().await, None);
    assert!(auth.accounts().is_empty());
}

#[tokio::test]
async fn sign_out_removes_the_stored_token() {
    let store = MemoryStore::holding("refresh-token");
    let expires_at = Instant::now() + Duration::from_secs(3600);
    let auth = signed_in(store.clone(), expires_at).await;

    auth.sign_out(None).await.unwrap();
    assert_eq!(store.token(), None);
    assert_eq!(auth.profile().await, None);
    assert_eq!(auth.restore().await.unwrap(), None);
}

#[tokio::test]
async fn failed_chain_keeps_the_token_unless_the_account_is_the_problem() {
    let store = MemoryStore::holding("refresh-token");
    let auth = auth(Some("client"), store.clone());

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

#[tokio::test]
async fn cancelled_sign_in_of_another_account_leaves_the_active_one_as_it_was() {
    let store = MemoryStore::holding("refresh-token");
    let expires_at = Instant::now() + Duration::from_secs(3600);
    let auth = Arc::new(signed_in(store.clone(), expires_at).await);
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
    let auth = auth(None, MemoryStore::default());
    let result = auth.sign_in(|_| panic!("the browser must not open")).await;
    assert!(matches!(result, Err(AuthError::NotConfigured)));
}

#[tokio::test]
async fn browser_that_does_not_open_ends_the_sign_in() {
    let auth = auth(Some("client"), MemoryStore::default());
    let result = auth.sign_in(|_| Err("no browser".into())).await;
    assert!(matches!(result, Err(AuthError::Browser(_))));
}

#[tokio::test]
async fn browser_failure_does_not_carry_the_sign_in_address() {
    let auth = auth(Some("client"), MemoryStore::default());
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
    let auth = Arc::new(auth(Some("client"), MemoryStore::default()));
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
    let auth = auth(Some("client"), MemoryStore::default());
    auth.cancel_sign_in();
    let step = auth
        .unless_cancelled(std::future::pending::<Result<(), AuthError>>())
        .await;
    assert!(matches!(step, Err(AuthError::Cancelled)));
}

const SIGN_IN_CHAIN: [(u16, &str); 5] = [
    (200, MICROSOFT_TOKENS),
    (200, XBOX_USER_TIMED),
    (200, XSTS_TIMED),
    (200, MINECRAFT_LOGIN),
    (200, MINECRAFT_PROFILE),
];

fn nobody_listed(
    services: &str,
    app_url: &str,
    vault: MemoryVault,
    accounts: MemoryAccounts,
) -> Auth {
    let mut auth = Auth::new(
        Some("client"),
        app_url,
        &build(),
        vault,
        accounts,
        MemoryMembership::default(),
    )
    .unwrap();
    auth.services = Services::at(services);
    auth
}

async fn never_answering() -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let mut held = Vec::new();
        while let Ok((stream, _)) = listener.accept().await {
            held.push(stream);
        }
    });
    format!("http://{address}")
}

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

fn stored_for(vault: &MemoryVault, uuid: &str) -> Vec<&'static str> {
    [
        ("microsoft", vault.microsoft(uuid)),
        ("app", vault.app(uuid)),
        ("minecraft", vault.minecraft(uuid)),
        ("xsts", vault.xsts(uuid)),
        ("xbox", vault.xbox(uuid)),
    ]
    .into_iter()
    .filter(|(_, store)| store.load().unwrap().is_some())
    .map(|(name, _)| name)
    .collect()
}

#[tokio::test]
async fn sign_in_keeps_the_tokens_of_the_account_it_enters() {
    let (server, _) = app_answering(SIGN_IN_CHAIN.to_vec()).await;
    let vault = MemoryVault::default();
    let accounts = MemoryAccounts::default();
    let auth = Arc::new(nobody_listed(
        &server,
        UNREACHABLE_APP,
        vault.clone(),
        accounts.clone(),
    ));

    let (flow, url) = waiting_sign_in(&auth).await;
    browser_comes_back(&url).await;

    assert_eq!(flow.await.unwrap().unwrap().name, "Steve");
    assert_eq!(
        stored_for(&vault, "abc"),
        ["microsoft", "minecraft", "xsts", "xbox"]
    );
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token-2"));
    assert_eq!(
        vault.minecraft_token_of("abc").unwrap().0,
        "minecraft-token-2"
    );
    assert_eq!(accounts.saved().active.as_deref(), Some("abc"));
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
async fn sign_in_keeps_its_tokens_before_the_account_can_be_signed_out() {
    let (server, _) = app_answering(SIGN_IN_CHAIN.to_vec()).await;
    let vault = MemoryVault::default();
    let accounts = MemoryAccounts::default();
    let listed_at_save = Arc::new(StdMutex::new(Vec::new()));
    for entries in [&vault.xbox, &vault.xsts, &vault.minecraft] {
        let store = ListWatchingStore {
            accounts: accounts.clone(),
            listed_at_save: Arc::clone(&listed_at_save),
        };
        entries
            .lock()
            .unwrap()
            .insert("abc".into(), Arc::new(store));
    }
    let auth = Arc::new(nobody_listed(
        &server,
        UNREACHABLE_APP,
        vault.clone(),
        accounts.clone(),
    ));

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
    let auth = Arc::new(nobody_listed(
        &server,
        &server,
        vault.clone(),
        accounts.clone(),
    ));

    let (flow, url) = waiting_sign_in(&auth).await;
    browser_comes_back(&url).await;

    let result = flow.await.unwrap();
    assert!(
        matches!(result, Err(AuthError::UpdateRequired)),
        "{result:?}"
    );
    assert_eq!(asked.lock().unwrap().len(), 6);
    assert_eq!(stored_for(&vault, "abc"), [""; 0]);
    assert!(accounts.saved().is_empty());
    assert_eq!(auth.profile().await, None);
}

#[tokio::test]
async fn sign_in_cancelled_while_the_app_is_asked_keeps_no_token() {
    let (server, _) = app_answering(SIGN_IN_CHAIN.to_vec()).await;
    let vault = MemoryVault::default();
    let accounts = MemoryAccounts::default();
    let auth = Arc::new(nobody_listed(
        &server,
        &never_answering().await,
        vault.clone(),
        accounts.clone(),
    ));
    let mut steps = auth.step_changes();

    let (flow, url) = waiting_sign_in(&auth).await;
    browser_comes_back(&url).await;
    steps
        .wait_for(|step| *step == Some(SignInStep::Membership))
        .await
        .unwrap();
    auth.cancel_sign_in();

    assert!(matches!(flow.await.unwrap(), Err(AuthError::Cancelled)));
    assert_eq!(stored_for(&vault, "abc"), [""; 0]);
    assert!(accounts.saved().is_empty());
}

fn alex() -> Profile {
    Profile {
        name: "Alex".into(),
        uuid: "def".into(),
        skin_url: Some("https://textures.minecraft.net/texture/alex".into()),
        membership: Membership::Member,
        app_reachable: true,
        offline: false,
    }
}

const ALEX_PROFILE: &str = r#"{"id":"def","name":"Alex","skins":[]}"#;

fn session_of(profile: Profile, access_token: &str) -> Session {
    Session {
        profile,
        access_token: access_token.into(),
        expires_at: Instant::now() + Duration::from_secs(3600),
        app: Some(app_access(900)),
        renewal: Renewal::default(),
    }
}

async fn two_accounts(
    app_url: &str,
    vault: MemoryVault,
    membership: MemoryMembership,
) -> (Auth, MemoryAccounts) {
    let accounts = MemoryAccounts::listing(&[steve(), alex()]);
    let mut auth = Auth::new(
        Some("client"),
        app_url,
        &build(),
        vault,
        accounts.clone(),
        membership,
    )
    .unwrap();
    auth.services = Services::at(app_url);
    *auth.session.write().await = Some(session_of(steve(), "minecraft-token"));
    (auth, accounts)
}

#[tokio::test]
async fn switch_shows_the_other_account_at_once_with_its_remembered_verdict() {
    let remembered = MemoryMembership::holding("def", Membership::NotAMember);
    let (auth, accounts) = two_accounts(UNREACHABLE_APP, MemoryVault::default(), remembered).await;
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
    let (auth, _) = two_accounts(UNREACHABLE_APP, MemoryVault::default(), remembered.clone()).await;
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
    vault.give_microsoft("def", MemoryStore::holding("alex-refresh-token"));
    let (auth, _) = two_accounts(&server, vault, MemoryMembership::default()).await;
    auth.switch("def").await.unwrap();

    for _ in 0..3 {
        let error = auth.latest_pack("createrington").await.unwrap_err();
        assert!(matches!(error, ApiError::NoSession), "{error}");
    }

    assert_eq!(
        asked.lock().unwrap().len(),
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
    assert_eq!(asked.lock().unwrap().len(), 2, "the hold has passed");
}

#[tokio::test]
async fn switch_to_an_account_that_is_not_listed_is_refused() {
    let (auth, accounts) = two_accounts(
        UNREACHABLE_APP,
        MemoryVault::default(),
        MemoryMembership::default(),
    )
    .await;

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
    vault.give_microsoft("def", MemoryStore::holding("alex-refresh-token"));
    vault.give_app("def", MemoryStore::holding("def:alex-app-refresh-token"));
    let (auth, accounts) =
        two_accounts(UNREACHABLE_APP, vault.clone(), MemoryMembership::default()).await;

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
async fn signing_out_of_another_account_keeps_the_active_one() {
    let vault = MemoryVault::holding(
        MemoryStore::holding("refresh-token"),
        MemoryStore::default(),
    );
    vault.give_microsoft("def", MemoryStore::holding("alex-refresh-token"));
    let (auth, accounts) =
        two_accounts(UNREACHABLE_APP, vault.clone(), MemoryMembership::default()).await;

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
    )
    .await;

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
    vault.give_microsoft("def", MemoryStore::holding("alex-refresh-token"));
    let (auth, accounts) = two_accounts(&server, vault.clone(), MemoryMembership::default()).await;
    *auth.session.write().await = None;

    let profile = auth.restore().await.unwrap().unwrap();

    assert_eq!(
        (profile.name.as_str(), profile.uuid.as_str()),
        ("Alex", "def")
    );
    assert_eq!(asked.lock().unwrap().len(), 6);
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
    )
    .await;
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

#[tokio::test]
async fn sign_in_of_an_earlier_launcher_moves_into_the_accounts_own_entries() {
    let renewed = r#"{"success":true,"data":{"accessToken":"app-token-2","expiresIn":900,"refreshToken":"app-refresh-token-2","player":{"minecraftUuid":"abc","minecraftUsername":"Steve"}}}"#;
    let (server, asked) = app_answering(vec![
        (200, MICROSOFT_TOKENS),
        (200, XBOX_TOKEN),
        (200, XBOX_TOKEN),
        (200, MINECRAFT_LOGIN),
        (200, MINECRAFT_PROFILE),
        (200, renewed),
    ])
    .await;
    let vault = MemoryVault::default();
    vault.earlier_microsoft.save("refresh-token").unwrap();
    vault.earlier_app.save("abc:app-refresh-token").unwrap();
    let accounts = MemoryAccounts::default();
    let mut auth = Auth::new(
        Some("client"),
        &server,
        &build(),
        vault.clone(),
        accounts.clone(),
        MemoryMembership::default(),
    )
    .unwrap();
    auth.services = Services::at(&server);

    let profile = auth.restore().await.unwrap();

    assert_eq!(profile, Some(steve()));
    let asked = asked.lock().unwrap().clone();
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
    let mut auth = Auth::new(
        Some("client"),
        &server,
        &build(),
        vault.clone(),
        accounts.clone(),
        MemoryMembership::default(),
    )
    .unwrap();
    auth.services = Services::at(&server);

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
    let mut auth = Auth::new(
        Some("client"),
        UNREACHABLE_APP,
        &build(),
        vault.clone(),
        MemoryAccounts::listing(&[steve()]),
        MemoryMembership::default(),
    )
    .unwrap();
    auth.services = Services::at(UNREACHABLE_APP);

    let renewal = auth.restore().await;

    assert!(
        matches!(&renewal, Ok(Some(profile)) if profile.offline),
        "{renewal:?}"
    );
    assert_eq!(vault.earlier_microsoft.token(), None);
    assert_eq!(vault.earlier_app.token(), None);
    assert_eq!(vault.token_of("abc").as_deref(), Some("refresh-token"));
}

#[tokio::test]
async fn cancel_of_an_earlier_sign_in_does_not_stop_the_next_one() {
    let auth = Arc::new(auth(Some("client"), MemoryStore::default()));
    auth.cancel_sign_in();

    let (flow, _) = waiting_sign_in(&auth).await;
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(!flow.is_finished());

    auth.cancel_sign_in();
    assert!(matches!(flow.await.unwrap(), Err(AuthError::Cancelled)));
}
