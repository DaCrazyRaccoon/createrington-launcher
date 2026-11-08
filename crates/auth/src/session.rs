use std::{
    collections::HashMap,
    fmt,
    future::Future,
    pin::Pin,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex as StdMutex, PoisonError,
    },
    time::{Duration, Instant},
};

use launcher_api::{
    ApiClient, ApiError, AppContent, AppSession, Build, ContentCategory, ContentFile,
    ContentFileBatch, ContentFiles, ContentFingerprints, ContentKind, ContentPage,
    ContentProjectDetails, ContentProjects, ContentQuery, ContentSearch, ContentTarget, ErrorCode,
    Pack, PackFiles, PackOffer, PackReleases, PackSource,
};
use reqwest::Client;
use serde::Serialize;
use tokio::sync::{watch, Mutex, RwLock};

use crate::{
    accounts::{Account, AccountStore, Accounts},
    app::{self, Admitted, AppAccess, AppAnswer},
    error::{AuthError, PlayerError, StoreError, XstsError},
    kept::{self, Kept},
    loopback::Loopback,
    membership::{plain_uuid, Membership, MembershipStore},
    microsoft,
    minecraft::{self, MinecraftToken, Profile},
    pkce::{self, Pkce},
    store::{TokenStore, Vault},
    xbox::{self, XstsToken},
};

const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const EXPIRY_MARGIN: Duration = Duration::from_secs(60);
/// A kept token is used at start only while it lasts this long, so the session it gives does not run out at once.
const KEPT_MARGIN: Duration = Duration::from_secs(10 * 60);
const RENEWAL_HOLD: Duration = Duration::from_secs(30);
const RENEWAL_HOLD_CAP: Duration = Duration::from_secs(5 * 60);

struct Session {
    profile: Profile,
    access_token: String,
    expires_at: Instant,
    app: Option<AppAccess>,
    renewal: Renewal,
}

impl Session {
    fn is_valid(&self) -> bool {
        Instant::now() + EXPIRY_MARGIN < self.expires_at
    }

    fn owner(&self) -> String {
        plain_uuid(&self.profile.uuid)
    }
}

#[derive(Default)]
struct Roster {
    list: Accounts,
    previous: Option<String>,
    ran_out: Vec<Account>,
    held: HashMap<String, Renewal>,
}

enum Current {
    Valid(String, Profile),
    RanOut(String),
    Nobody,
}

/// Where the sign-in chain is run: Microsoft, Xbox Live twice, then Minecraft.
struct Services {
    microsoft_tokens: String,
    xbox_user: String,
    xbox_xsts: String,
    minecraft_login: String,
    minecraft_profile: String,
    minecraft_join: String,
}

impl Default for Services {
    fn default() -> Self {
        Self {
            microsoft_tokens: microsoft::token_url(),
            xbox_user: xbox::USER_AUTHENTICATE_URL.into(),
            xbox_xsts: xbox::XSTS_AUTHORIZE_URL.into(),
            minecraft_login: minecraft::LOGIN_URL.into(),
            minecraft_profile: minecraft::PROFILE_URL.into(),
            minecraft_join: minecraft::JOIN_URL.into(),
        }
    }
}

#[cfg(test)]
impl Services {
    fn at(base_url: &str) -> Self {
        Self {
            microsoft_tokens: format!("{base_url}/token"),
            xbox_user: format!("{base_url}/user/authenticate"),
            xbox_xsts: format!("{base_url}/xsts/authorize"),
            minecraft_login: format!("{base_url}/authentication/login_with_xbox"),
            minecraft_profile: format!("{base_url}/minecraft/profile"),
            minecraft_join: format!("{base_url}/session/minecraft/join"),
        }
    }
}

/// How soon the app may be asked for a session again after it gave none: the hold doubles with
/// every renewal that ends without a session (no answer, an update refusal, a Mojang refusal of
/// the challenge, a Minecraft session that could not be renewed first), from 30 seconds up to
/// a cap, and ends with a verdict from the app.
#[derive(Default)]
struct Renewal {
    failures: u32,
    held_until: Option<Instant>,
}

impl Renewal {
    fn after(reachable: bool) -> Self {
        let mut renewal = Self::default();
        if !reachable {
            renewal.failed();
        }
        renewal
    }

    fn is_held(&self) -> bool {
        self.held_until
            .is_some_and(|held_until| Instant::now() < held_until)
    }

    fn failed(&mut self) -> Duration {
        let doublings = self.failures.min(4);
        self.failures = self.failures.saturating_add(1);
        let hold = (RENEWAL_HOLD * (1 << doublings)).min(RENEWAL_HOLD_CAP);
        self.held_until = Some(Instant::now() + hold);
        hold
    }

    fn answered(&mut self) {
        *self = Self::default();
    }
}

/// The request a sign-in or a restore is waiting for, in the order they are made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum SignInStep {
    Microsoft,
    XboxLive,
    /// The second request to Xbox Live, for the token Minecraft takes.
    Xsts,
    Minecraft,
    Profile,
    /// The main app is asked whether the player is a member.
    Membership,
}

struct Steps<'a>(&'a watch::Sender<Option<SignInStep>>);

impl Drop for Steps<'_> {
    fn drop(&mut self) {
        self.0.send_if_modified(|step| step.take().is_some());
    }
}

/// Who the game runs as: the signed-in player and the Minecraft access token the game takes.
#[derive(Clone)]
pub struct SignedInPlayer {
    pub profile: Profile,
    pub access_token: String,
}

impl fmt::Debug for SignedInPlayer {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("SignedInPlayer")
            .field("profile", &self.profile)
            .finish_non_exhaustive()
    }
}

/// The sign-in state of every account on this machine. Holds the app's access token in memory only. Every token of the
/// sign-in chain is also kept in the keyring with its expiry and used until it runs out, so a start asks only for what ran
/// out, and the game can start while Microsoft cannot be reached.
pub struct Auth {
    client_id: Option<String>,
    http: Client,
    services: Services,
    api: ApiClient,
    vault: Arc<dyn Vault>,
    account_store: Arc<dyn AccountStore>,
    membership_store: Arc<dyn MembershipStore>,
    roster: StdMutex<Roster>,
    saving: Mutex<()>,
    earlier_cleared: AtomicBool,
    session: RwLock<Option<Session>>,
    parked: StdMutex<HashMap<String, Session>>,
    flow: Mutex<()>,
    signing_in: Mutex<()>,
    cancelled: watch::Sender<bool>,
    step: watch::Sender<Option<SignInStep>>,
    membership: watch::Sender<Option<Membership>>,
}

impl Auth {
    /// `vault` keeps each account's Microsoft refresh token and the one of the main app at `api_base_url`,
    /// `account_store` the list of accounts, `membership_store` the app's last verdict on each account.
    /// The app is told which `build` is calling on every request.
    pub fn new(
        client_id: Option<&str>,
        api_base_url: &str,
        build: &Build,
        vault: impl Vault,
        account_store: impl AccountStore,
        membership_store: impl MembershipStore,
    ) -> Result<Self, AuthError> {
        let http = Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .user_agent(concat!("CreateringtonLauncher/", env!("CARGO_PKG_VERSION")))
            .build()?;
        let list = account_store.load().unwrap_or_else(|error| {
            log::error!("the list of accounts could not be read: {error}");
            Accounts::default()
        });
        Ok(Self {
            client_id: client_id.map(str::to_owned),
            services: Services::default(),
            api: ApiClient::new(http.clone(), api_base_url, build),
            http,
            vault: Arc::new(vault),
            account_store: Arc::new(account_store),
            membership_store: Arc::new(membership_store),
            roster: StdMutex::new(Roster {
                list,
                ..Roster::default()
            }),
            saving: Mutex::new(()),
            earlier_cleared: AtomicBool::new(false),
            session: RwLock::new(None),
            parked: StdMutex::new(HashMap::new()),
            flow: Mutex::new(()),
            signing_in: Mutex::new(()),
            cancelled: watch::Sender::new(false),
            step: watch::Sender::new(None),
            membership: watch::Sender::new(None),
        })
    }

    /// Every account signed in on this machine, and the active one.
    pub fn accounts(&self) -> Accounts {
        self.roster().list.clone()
    }

    /// The accounts whose sign-in ran out since the last call, so the window can say so once.
    pub fn take_ran_out(&self) -> Vec<Account> {
        std::mem::take(&mut self.roster().ran_out)
    }

    fn roster(&self) -> std::sync::MutexGuard<'_, Roster> {
        self.roster.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn parked(&self) -> std::sync::MutexGuard<'_, HashMap<String, Session>> {
        self.parked.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn active_uuid(&self) -> Option<String> {
        self.roster().list.active.clone()
    }

    fn is_active(&self, uuid: &str) -> bool {
        self.roster().list.is_active(uuid)
    }

    async fn persist(&self) {
        let _saving = self.saving.lock().await;
        let list = self.roster().list.clone();
        let store = Arc::clone(&self.account_store);
        let result = tokio::task::spawn_blocking(move || store.save(&list))
            .await
            .map_err(|error| StoreError::Failed(Box::new(error)));
        if let Err(error) = result.and_then(|saved| saved) {
            log::error!("the list of accounts could not be saved: {error}");
        }
    }

    async fn remembered_profile(&self, account: &Account) -> Profile {
        Profile {
            name: account.name.clone(),
            uuid: account.uuid.clone(),
            skin_url: account.skin_url.clone(),
            membership: self
                .remembered(&account.uuid)
                .await
                .unwrap_or(Membership::Unknown),
            app_reachable: true,
            offline: false,
        }
    }

    async fn active_profile(&self) -> Option<Profile> {
        if let Some(profile) = self.profile().await {
            return Some(profile);
        }
        let account = self.roster().list.active_account().cloned()?;
        Some(self.remembered_profile(&account).await)
    }

    /// Makes the account the active one at once, with its parked session when it still lasts. The
    /// session of the account it replaces is parked without its app session. Its sessions are
    /// renewed by the next `restore`, or by the first call that needs them.
    pub async fn switch(&self, uuid: &str) -> Result<Profile, AuthError> {
        let uuid = plain_uuid(uuid);
        {
            let mut roster = self.roster();
            if roster.list.find(&uuid).is_none() {
                return Err(AuthError::UnknownAccount);
            }
            if !roster.list.is_active(&uuid) {
                roster.previous = roster.list.active.clone();
                roster.list.activate(&uuid);
            }
        }
        self.bring_in(&uuid).await;
        self.persist().await;
        let profile = self
            .active_profile()
            .await
            .ok_or(AuthError::UnknownAccount)?;
        log::info!("switched to {}", profile.name);
        self.publish(Some(profile.membership));
        Ok(profile)
    }

    async fn bring_in(&self, uuid: &str) {
        let mut session = self.session.write().await;
        if session
            .as_ref()
            .is_some_and(|session| session.owner() == uuid)
        {
            return;
        }
        let mut parked = self.parked();
        let incoming = parked.remove(uuid).filter(Session::is_valid);
        if let Some(mut outgoing) = std::mem::replace(&mut *session, incoming) {
            outgoing.app = None;
            if outgoing.is_valid() {
                parked.insert(outgoing.owner(), outgoing);
            }
        }
    }

    /// The step a running sign-in or restore is at. `None` while none runs, while the browser is open, and when no request is needed.
    pub fn step(&self) -> Option<SignInStep> {
        *self.step.borrow()
    }

    /// The membership of the signed-in player as it changes: at sign-in, at restore, and when the app's answer to a call turns the player away. `None` while nobody is signed in.
    pub fn membership_changes(&self) -> watch::Receiver<Option<Membership>> {
        self.membership.subscribe()
    }

    /// The app's verdict on the signed-in player, `None` while nobody is signed in.
    pub async fn membership(&self) -> Option<Membership> {
        self.session
            .read()
            .await
            .as_ref()
            .map(|session| session.profile.membership)
    }

    fn publish(&self, membership: Option<Membership>) {
        self.membership.send_if_modified(|current| {
            let changed = *current != membership;
            *current = membership;
            changed
        });
    }

    fn reach(&self, step: SignInStep) {
        self.step.send_replace(Some(step));
    }

    /// Runs the browser sign-in, then asks the main app whether the player is a member. The
    /// account is added to the list, or brought up to date when it is listed already, and becomes
    /// the active one. A sign-in that fails changes nothing: the active account stays.
    /// `open_browser` receives the Microsoft URL to show.
    pub async fn sign_in<F>(&self, open_browser: F) -> Result<Profile, AuthError>
    where
        F: FnOnce(&str) -> Result<(), String>,
    {
        let result = self.run_sign_in(open_browser).await;
        match &result {
            Ok(profile) => log::info!("signed in as {}", profile.name),
            Err(error) => log_failure("sign-in", error),
        }
        result
    }

    async fn run_sign_in<F>(&self, open_browser: F) -> Result<Profile, AuthError>
    where
        F: FnOnce(&str) -> Result<(), String>,
    {
        let client_id = self.client_id()?;
        let _signing_in = self
            .signing_in
            .try_lock()
            .map_err(|_| AuthError::InProgress)?;
        let _steps = Steps(&self.step);
        self.cancelled.send_replace(false);

        let pkce = Pkce::generate()?;
        let state = pkce::random_token()?;
        let loopback = Loopback::bind().await?;
        let redirect_uri = loopback.redirect_uri();
        let url = microsoft::authorize_url(client_id, &redirect_uri, &pkce.challenge, &state);

        open_browser(&url)
            .map_err(|reason| AuthError::Browser(reason.replace(&url, "<sign-in address>")))?;
        log::info!("sign-in started, waiting for the browser");
        let code = self
            .unless_cancelled(loopback.receive(&state, SIGN_IN_TIMEOUT))
            .await?;
        self.reach(SignInStep::Microsoft);
        let tokens = self
            .unless_cancelled(microsoft::exchange_code(
                &self.http,
                &self.services.microsoft_tokens,
                client_id,
                &redirect_uri,
                &code,
                &pkce.verifier,
            ))
            .await?;

        let session = self
            .unless_cancelled(self.derive_session(&tokens.access_token))
            .await?;
        let uuid = session.owner();
        self.save_refresh_token(&uuid, tokens.refresh_token).await?;
        Ok(self.enter(session).await)
    }

    async fn enter(&self, session: Session) -> Profile {
        let profile = session.profile.clone();
        let uuid = session.owner();
        {
            let mut roster = self.roster();
            roster.list.keep(Account::from(&profile));
            if !roster.list.is_active(&uuid) {
                roster.previous = roster.list.active.clone();
                roster.list.activate(&uuid);
            }
        }
        self.parked().remove(&uuid);
        let outgoing = self.session.write().await.replace(session);
        if let Some(mut outgoing) = outgoing.filter(|outgoing| outgoing.owner() != uuid) {
            outgoing.app = None;
            if outgoing.is_valid() {
                self.parked().insert(outgoing.owner(), outgoing);
            }
        }
        self.persist().await;
        self.publish(Some(profile.membership));
        profile
    }

    /// Stops the running sign-in, whichever step it is at.
    pub fn cancel_sign_in(&self) {
        self.cancelled.send_replace(true);
    }

    /// Signs the active account in silently with its stored refresh tokens. When its sign-in has
    /// run out, it leaves the list and the next account takes over. `None` means the sign-in
    /// screen: no account is left. Calling it again while signed in without an app session asks the app once more.
    /// While Microsoft cannot be reached the account stays signed in offline, and calling it again tries Microsoft once more.
    pub async fn restore(&self) -> Result<Option<Profile>, AuthError> {
        let result = self.run_restore().await;
        match &result {
            Ok(Some(profile)) => log::info!("session restored for {}", profile.name),
            Ok(None) => log::info!("no session to restore"),
            Err(error) => log_failure("session restore", error),
        }
        result
    }

    async fn run_restore(&self) -> Result<Option<Profile>, AuthError> {
        let _flow = self.flow.lock().await;
        let _steps = Steps(&self.step);
        loop {
            if let Some(profile) = self.resume().await? {
                return Ok(Some(profile));
            }
            let Some(uuid) = self.active_uuid() else {
                return self.adopt_earlier().await;
            };
            self.clear_earlier().await;
            match self.renew_account(&uuid).await {
                Ok(Some(profile)) => return Ok(Some(profile)),
                Ok(None) => {}
                Err(error) if error.invalidates_stored_token() && self.active_uuid().is_some() => {
                    log_failure("session restore", &error);
                }
                Err(error) if error.is_unreachable() => return self.go_offline(&uuid, error).await,
                Err(error) => return Err(error),
            }
        }
    }

    /// Microsoft could not be reached: the account stays signed in with its stored profile and
    /// verdict, and with its stored Minecraft token while that lasts. The app is asked as usual.
    async fn go_offline(&self, uuid: &str, error: AuthError) -> Result<Option<Profile>, AuthError> {
        let Some(account) = self.roster().list.find(uuid).cloned() else {
            return Err(error);
        };
        log::warn!(
            "Microsoft could not be reached, {} stays signed in offline: {}",
            account.name,
            error.detail()
        );
        let kept = self
            .session
            .read()
            .await
            .as_ref()
            .filter(|session| session.owner() == account.uuid && session.profile.offline)
            .filter(|session| session.app.as_ref().is_some_and(AppAccess::is_valid))
            .map(|session| session.profile.clone());
        if let Some(profile) = kept {
            return Ok(Some(profile));
        }

        let stored = self
            .with_store(&self.vault.minecraft(uuid), |store| store.load())
            .await
            .unwrap_or_else(|error| {
                log::warn!(
                    "the stored Minecraft token could not be read: {}",
                    error.detail()
                );
                None
            });
        let (access_token, left) = stored
            .as_deref()
            .and_then(kept::read)
            .map(|kept| (kept.token, kept.left))
            .unwrap_or_default();
        if left.is_zero() {
            log::info!(
                "there is no stored Minecraft token that still lasts, Play waits for Microsoft"
            );
        }
        let mut profile = self.remembered_profile(&account).await;
        profile.offline = true;
        let expires_at = Instant::now() + left;
        let session = match self
            .open_session(access_token.clone(), expires_at, profile.clone())
            .await
        {
            Ok(session) => session,
            Err(error) => {
                log::warn!("the app could not be asked offline: {}", error.detail());
                profile.app_reachable = false;
                Session {
                    profile,
                    access_token,
                    expires_at,
                    app: None,
                    renewal: Renewal::after(false),
                }
            }
        };
        self.settle(uuid, Ok(session)).await.map(Some)
    }

    async fn renew_account(&self, uuid: &str) -> Result<Option<Profile>, AuthError> {
        let store = self.vault.microsoft(uuid);
        let Some(refresh_token) = self.with_store(&store, |store| store.load()).await? else {
            self.run_out(uuid).await?;
            return Ok(None);
        };
        let client_id = self.client_id()?;
        match self.kept_session(uuid).await {
            Ok(Some((minecraft, profile))) => {
                let session = self.admit(minecraft, profile).await;
                return self.settle(uuid, session).await.map(Some);
            }
            Ok(None) => {}
            Err(error) => return self.settle(uuid, Err(error)).await.map(Some),
        }

        self.reach(SignInStep::Microsoft);
        let refreshed = microsoft::refresh(
            &self.http,
            &self.services.microsoft_tokens,
            client_id,
            &refresh_token,
        )
        .await;
        let tokens = match refreshed {
            Ok(tokens) => tokens,
            Err(AuthError::SessionExpired) => {
                self.run_out(uuid).await?;
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        self.save_refresh_token(uuid, tokens.refresh_token).await?;
        let session = self.derive_session(&tokens.access_token).await;
        self.settle(uuid, session).await.map(Some)
    }

    /// The account's Minecraft session from the tokens kept in the keyring, asking only for those
    /// that ran out: the profile with a Minecraft token that lasts, a new Minecraft token with an
    /// XSTS token that lasts, a new XSTS token with an Xbox Live token that lasts. A kept token the
    /// service refuses is dropped and the next one is tried. `None` when Microsoft has to be asked.
    async fn kept_session(
        &self,
        uuid: &str,
    ) -> Result<Option<(MinecraftToken, Profile)>, AuthError> {
        if let Some(minecraft) = self.kept(&self.vault.minecraft(uuid)).await {
            self.reach(SignInStep::Profile);
            let profile = minecraft::profile(
                &self.http,
                &self.services.minecraft_profile,
                &minecraft.token,
            )
            .await;
            match profile {
                Ok(profile) if owned_by(&profile, uuid) => {
                    log::info!(
                        "signed in with the kept Minecraft token, only the profile was asked for"
                    );
                    let token = MinecraftToken {
                        access_token: minecraft.token,
                        lifetime: minecraft.left,
                    };
                    return Ok(Some((token, profile)));
                }
                Ok(_) => return self.drop_kept_chain(uuid).await,
                Err(error) if is_refusal(&error) => {
                    log::info!("the kept Minecraft token was refused, trying the one before it");
                    self.drop_kept(&self.vault.minecraft(uuid)).await;
                }
                Err(error) => return Err(error),
            }
        }
        if let Some(Kept {
            token,
            user_hash: Some(user_hash),
            left,
        }) = self.kept(&self.vault.xsts(uuid)).await
        {
            let xsts = XstsToken {
                token,
                user_hash,
                lifetime: left,
            };
            match self.with_xsts(&xsts).await {
                Ok((minecraft, profile)) if owned_by(&profile, uuid) => {
                    log::info!("signed in with the kept XSTS token");
                    return Ok(Some((minecraft, profile)));
                }
                Ok(_) => return self.drop_kept_chain(uuid).await,
                Err(error) if is_refusal(&error) => self.drop_kept(&self.vault.xsts(uuid)).await,
                Err(error) => return Err(error),
            }
        }
        if let Some(user) = self.kept(&self.vault.xbox(uuid)).await {
            match self.with_user_token(&user.token).await {
                Ok((xsts, minecraft, profile)) if owned_by(&profile, uuid) => {
                    log::info!("signed in with the kept Xbox Live token");
                    self.keep_xsts(uuid, &xsts).await;
                    return Ok(Some((minecraft, profile)));
                }
                Ok(_) => return self.drop_kept_chain(uuid).await,
                Err(error) if is_refusal(&error) => self.drop_kept(&self.vault.xbox(uuid)).await,
                Err(error) => return Err(error),
            }
        }
        Ok(None)
    }

    /// The token kept in this entry while it lasts long enough to start with.
    async fn kept(&self, store: &Arc<dyn TokenStore>) -> Option<Kept> {
        let entry = match self.with_store(store, |store| store.load()).await {
            Ok(entry) => entry?,
            Err(error) => {
                log::warn!("a kept sign-in token could not be read: {}", error.detail());
                return None;
            }
        };
        kept::read(&entry).filter(|kept| kept.left > KEPT_MARGIN)
    }

    async fn keep(
        &self,
        store: &Arc<dyn TokenStore>,
        token: &str,
        user_hash: Option<&str>,
        lifetime: Duration,
    ) {
        let Some(entry) = kept::entry(token, user_hash, lifetime) else {
            return;
        };
        if let Err(error) = self
            .with_store(store, move |store| store.save(&entry))
            .await
        {
            log::warn!(
                "a sign-in token could not be kept in the keyring: {}",
                error.detail()
            );
        }
    }

    async fn keep_xsts(&self, uuid: &str, xsts: &XstsToken) {
        let store = self.vault.xsts(uuid);
        self.keep(&store, &xsts.token, Some(&xsts.user_hash), xsts.lifetime)
            .await;
    }

    async fn drop_kept(&self, store: &Arc<dyn TokenStore>) {
        if let Err(error) = self.with_store(store, |store| store.clear()).await {
            log::warn!(
                "a refused sign-in token could not be removed: {}",
                error.detail()
            );
        }
    }

    async fn drop_kept_chain(
        &self,
        uuid: &str,
    ) -> Result<Option<(MinecraftToken, Profile)>, AuthError> {
        log::warn!("the kept sign-in tokens answered for another player, dropping them");
        for store in [
            self.vault.minecraft(uuid),
            self.vault.xsts(uuid),
            self.vault.xbox(uuid),
        ] {
            self.drop_kept(&store).await;
        }
        Ok(None)
    }

    async fn adopt_earlier(&self) -> Result<Option<Profile>, AuthError> {
        let earlier = self.vault.earlier_microsoft();
        let Some(refresh_token) = self.with_store(&earlier, |store| store.load()).await? else {
            self.forget_nobody().await;
            return Ok(None);
        };
        let client_id = self.client_id()?;

        self.reach(SignInStep::Microsoft);
        let refreshed = microsoft::refresh(
            &self.http,
            &self.services.microsoft_tokens,
            client_id,
            &refresh_token,
        )
        .await;
        let tokens = match refreshed {
            Ok(tokens) => tokens,
            Err(AuthError::SessionExpired) => {
                self.clear_earlier_now().await?;
                self.forget_nobody().await;
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        let rotated = tokens.refresh_token.clone();
        self.with_store(&earlier, move |store| store.save(&rotated))
            .await?;
        let (minecraft, profile) = match self.minecraft_session(&tokens.access_token).await {
            Ok(signed_in) => signed_in,
            Err(error) => {
                if error.invalidates_stored_token() {
                    self.clear_earlier_now().await?;
                }
                return Err(error);
            }
        };
        let uuid = plain_uuid(&profile.uuid);
        self.save_refresh_token(&uuid, tokens.refresh_token).await?;
        let earlier_app = self
            .with_store(&self.vault.earlier_app(), |store| store.load())
            .await?
            .filter(|entry| app::refresh_token_of(entry, &uuid).is_some());
        if let Some(entry) = earlier_app {
            self.with_store(&self.vault.app(&uuid), move |store| store.save(&entry))
                .await?;
        }
        {
            let mut roster = self.roster();
            roster.list.keep(Account::from(&profile));
            roster.list.activate(&uuid);
        }
        self.persist().await;
        self.clear_earlier().await;
        log::info!(
            "the sign-in of {} moved into its own keyring entries",
            profile.name
        );

        let session = self.admit(minecraft, profile).await;
        self.settle(&uuid, session).await.map(Some)
    }

    async fn clear_earlier(&self) {
        if self.earlier_cleared.swap(true, Ordering::SeqCst) {
            return;
        }
        if let Err(error) = self.clear_earlier_now().await {
            self.earlier_cleared.store(false, Ordering::SeqCst);
            log::warn!(
                "the earlier sign-in could not be removed: {}",
                error.detail()
            );
        }
    }

    async fn clear_earlier_now(&self) -> Result<(), AuthError> {
        self.with_store(&self.vault.earlier_app(), |store| store.clear())
            .await?;
        self.with_store(&self.vault.earlier_microsoft(), |store| store.clear())
            .await
    }

    /// Signs out of the account, the active one when `uuid` is `None`. When it was the active one
    /// the next account takes over at once, and the window gets its profile; `None` when no account is left.
    pub async fn sign_out(&self, uuid: Option<&str>) -> Result<Option<Profile>, AuthError> {
        let Some(uuid) = uuid.map(plain_uuid).or_else(|| self.active_uuid()) else {
            return Ok(None);
        };
        if self.is_active(&uuid) {
            self.cancel_sign_in();
        }
        let _flow = self.flow.lock().await;
        self.end_app_session(&uuid).await;
        let result = self.forget(&uuid).await;
        match &result {
            Ok(_) => log::info!("signed out"),
            Err(error) => log_failure("sign-out", error),
        }
        result?;
        Ok(self.active_profile().await)
    }

    pub async fn profile(&self) -> Option<Profile> {
        self.session
            .read()
            .await
            .as_ref()
            .map(|session| session.profile.clone())
    }

    /// The Minecraft access token for launching the game, while it is still valid.
    pub async fn access_token(&self) -> Option<String> {
        self.session
            .read()
            .await
            .as_ref()
            .filter(|session| session.is_valid())
            .map(|session| session.access_token.clone())
    }

    /// The player to start the game as, with a Minecraft access token that still lasts. A
    /// session that has run out is restored first; when that fails the player stays signed in
    /// if the session is still there, and the failure names what went wrong.
    pub async fn player(&self) -> Result<SignedInPlayer, PlayerError> {
        if self.access_token().await.is_none() {
            let asked_for = self.active_uuid();
            if let Err(error) = self.restore().await {
                return Err(match self.profile().await {
                    Some(_) => PlayerError::Renewal(error),
                    None => PlayerError::Lost(error),
                });
            }
            if self.active_uuid() != asked_for {
                return Err(PlayerError::Lost(AuthError::SessionExpired));
            }
        }
        let session = self.session.read().await;
        let session = session.as_ref().ok_or(PlayerError::SignedOut)?;
        match (session.is_valid(), session.profile.offline) {
            (true, false) => {}
            (true, true) => log::info!(
                "the game starts offline as {} with the stored Minecraft token",
                session.profile.name
            ),
            (false, true) => return Err(PlayerError::Renewal(AuthError::OfflineTooLong)),
            (false, false) => return Err(PlayerError::SignedOut),
        }
        Ok(SignedInPlayer {
            profile: session.profile.clone(),
            access_token: session.access_token.clone(),
        })
    }

    /// The access token for calls to the main app, renewed when it has run out. A Minecraft
    /// session that has run out meanwhile is renewed first, with the stored refresh token.
    /// `None` while there is no app session: nobody is signed in, the player is not a member,
    /// or the app could not be asked. A player who is not a member is asked about again at
    /// the next restore, not at every call. After a renewal that ended without a session the
    /// app is asked again only after a growing hold, or at the next restore; until then this
    /// is `None`. An error means the app refuses this build, or that the sign-in has run out
    /// and the player has to sign in again.
    pub async fn app_access_token(&self) -> Result<Option<String>, AuthError> {
        Ok(self.app_access().await?.map(|(token, _)| token))
    }

    async fn app_access(&self) -> Result<Option<(String, String)>, AuthError> {
        if let Some(access) = self.valid_app_access().await {
            return Ok(Some(access));
        }
        if !self.may_ask_for_a_session().await {
            return Ok(None);
        }
        let _flow = self.flow.lock().await;
        if let Some(access) = self.valid_app_access().await {
            return Ok(Some(access));
        }
        if !self.may_ask_for_a_session().await {
            return Ok(None);
        }
        let current = match self.session.read().await.as_ref() {
            Some(session) if session.is_valid() => {
                Current::Valid(session.access_token.clone(), session.profile.clone())
            }
            Some(session) => Current::RanOut(session.owner()),
            None => match self.active_uuid() {
                Some(uuid) => Current::RanOut(uuid),
                None => Current::Nobody,
            },
        };
        let renewed = match current {
            Current::Nobody => return Ok(None),
            Current::Valid(minecraft_token, profile) => {
                let app = self.join_app(&minecraft_token, &profile).await;
                self.attach_app(&profile.uuid, app).await.map(Some)
            }
            Current::RanOut(uuid) => {
                log::info!("the Minecraft session has run out, renewing it before the app session");
                let _steps = Steps(&self.step);
                let renewed = self.renew_account(&uuid).await;
                if renewed.is_err() {
                    self.hold_renewals(&uuid).await;
                }
                renewed
            }
        };
        match renewed {
            Ok(Some(_)) => Ok(self.valid_app_access().await),
            Ok(None) => {
                log::info!("the Minecraft session could not be renewed, a new sign-in is needed");
                Err(AuthError::SessionExpired)
            }
            Err(AuthError::AppUnavailable) => Ok(None),
            Err(error) => {
                log_failure("app session renewal", &error);
                Err(error)
            }
        }
    }

    async fn hold_renewals(&self, uuid: &str) {
        let uuid = plain_uuid(uuid);
        let mut session = self.session.write().await;
        match session.as_mut().filter(|session| session.owner() == uuid) {
            Some(session) => hold_renewal(&mut session.renewal),
            None => hold_renewal(self.roster().held.entry(uuid).or_default()),
        }
    }

    async fn may_ask_for_a_session(&self) -> bool {
        match self.session.read().await.as_ref() {
            Some(session) => {
                !matches!(
                    session.profile.membership,
                    Membership::NotAMember | Membership::Banned
                ) && !session.renewal.is_held()
            }
            None => {
                let roster = self.roster();
                roster
                    .list
                    .active
                    .as_ref()
                    .is_some_and(|active| !roster.held.get(active).is_some_and(Renewal::is_held))
            }
        }
    }

    /// Every pack the app offers to the player.
    pub async fn packs(&self) -> Result<Vec<PackOffer>, ApiError> {
        self.ask_app(|token| async move { self.api.packs(&token).await })
            .await
    }

    /// One page of the releases of the pack with this slug the player can install, newest first. `page` counts from 0.
    pub async fn pack_releases(
        &self,
        slug: &str,
        page: u32,
        limit: u32,
    ) -> Result<PackReleases, ApiError> {
        self.ask_app(|token| async move { self.api.pack_releases(&token, slug, page, limit).await })
            .await
    }

    /// The bearer for one call, or why there is none: what the app would answer a player it turned away, without asking it.
    async fn app_token_for_a_call(&self) -> Result<(String, String), ApiError> {
        match self.app_access().await {
            Ok(Some(access)) => Ok(access),
            Ok(None) => Err(match self.membership().await {
                Some(Membership::NotAMember) => turned_away(ErrorCode::NotAMember),
                Some(Membership::Banned) => turned_away(ErrorCode::Banned),
                _ => ApiError::NoSession,
            }),
            Err(error) if error.invalidates_stored_token() => {
                Err(ApiError::SignedOut { code: None })
            }
            Err(AuthError::UpdateRequired) => Err(ApiError::UpdateRequired),
            Err(_) => Err(ApiError::NoSession),
        }
    }

    async fn ask_app<T, F, Asked>(&self, ask: F) -> Result<T, ApiError>
    where
        F: Fn(String) -> Asked + Send + Sync,
        Asked: Future<Output = Result<T, ApiError>> + Send,
    {
        let (token, owner) = self.app_token_for_a_call().await?;
        let (owner, answer) = match ask(token.clone()).await {
            Err(error)
                if matches!(
                    error.code(),
                    Some(
                        ErrorCode::AuthRequired | ErrorCode::TokenExpired | ErrorCode::InvalidToken
                    )
                ) =>
            {
                self.drop_app_token(&token).await;
                let (token, owner) = self.app_token_for_a_call().await?;
                (owner, ask(token).await)
            }
            answer => (owner, answer),
        };

        let verdict = match answer.as_ref().err().and_then(ApiError::code) {
            Some(ErrorCode::NotAMember) => Some(Membership::NotAMember),
            Some(ErrorCode::Banned) => Some(Membership::Banned),
            _ => None,
        };
        if let Some(verdict) = verdict {
            self.turn_away(&owner, verdict).await;
        }
        answer
    }

    /// The app turned the player away during a call: the app session ends, the verdict is kept, and the player stays signed in.
    async fn turn_away(&self, uuid: &str, verdict: Membership) {
        let turned = {
            let mut session = self.session.write().await;
            session
                .as_mut()
                .filter(|session| session.owner() == plain_uuid(uuid))
                .map(|session| {
                    session.app = None;
                    session.profile.membership = verdict;
                    session.profile.app_reachable = true;
                    session.profile.clone()
                })
        };
        self.remember(uuid, verdict).await;
        if let Some(profile) = turned {
            log::info!("the app turned {} away ({verdict:?})", profile.name);
            self.publish(Some(verdict));
        }
    }

    async fn remember(&self, uuid: &str, membership: Membership) {
        if !membership.is_definite() {
            return;
        }
        let uuid = uuid.to_owned();
        let store = Arc::clone(&self.membership_store);
        let result = tokio::task::spawn_blocking(move || store.remember(&uuid, membership))
            .await
            .map_err(|error| StoreError::Failed(Box::new(error)));
        if let Err(error) = result.and_then(|saved| saved) {
            log::warn!("the membership could not be remembered: {error}");
        }
    }

    async fn remembered(&self, uuid: &str) -> Option<Membership> {
        let uuid = uuid.to_owned();
        let store = Arc::clone(&self.membership_store);
        let result = tokio::task::spawn_blocking(move || store.remembered(&uuid))
            .await
            .map_err(|error| StoreError::Failed(Box::new(error)));
        match result.and_then(|loaded| loaded) {
            Ok(remembered) => remembered,
            Err(error) => {
                log::warn!("the remembered membership could not be read: {error}");
                None
            }
        }
    }

    async fn valid_app_access(&self) -> Option<(String, String)> {
        let session = self.session.read().await;
        let session = session.as_ref()?;
        session
            .app
            .as_ref()
            .filter(|app| app.is_valid())
            .map(|app| (app.access_token.clone(), session.owner()))
    }

    /// Forgets the app session whose access token the app refused, so that the next call renews it. A session renewed since, by another call, stays.
    async fn drop_app_token(&self, refused: &str) {
        let mut session = self.session.write().await;
        let Some(session) = session.as_mut() else {
            return;
        };
        if session
            .app
            .as_ref()
            .is_some_and(|app| app.access_token == refused)
        {
            session.app = None;
        }
    }

    async fn derive_session(&self, microsoft_token: &str) -> Result<Session, AuthError> {
        let (minecraft, profile) = self.minecraft_session(microsoft_token).await?;
        self.admit(minecraft, profile).await
    }

    async fn minecraft_session(
        &self,
        microsoft_token: &str,
    ) -> Result<(MinecraftToken, Profile), AuthError> {
        self.reach(SignInStep::XboxLive);
        let user =
            xbox::authenticate(&self.http, &self.services.xbox_user, microsoft_token).await?;
        let (xsts, minecraft, profile) = self.with_user_token(&user.token).await?;
        let store = self.vault.xbox(&profile.uuid);
        self.keep(&store, &user.token, None, user.lifetime).await;
        self.keep_xsts(&profile.uuid, &xsts).await;
        Ok((minecraft, profile))
    }

    async fn with_user_token(
        &self,
        user_token: &str,
    ) -> Result<(XstsToken, MinecraftToken, Profile), AuthError> {
        self.reach(SignInStep::Xsts);
        let xsts = xbox::authorize(&self.http, &self.services.xbox_xsts, user_token).await?;
        let (minecraft, profile) = self.with_xsts(&xsts).await?;
        Ok((xsts, minecraft, profile))
    }

    async fn with_xsts(&self, xsts: &XstsToken) -> Result<(MinecraftToken, Profile), AuthError> {
        self.reach(SignInStep::Minecraft);
        let minecraft = minecraft::login(&self.http, &self.services.minecraft_login, xsts).await?;
        self.reach(SignInStep::Profile);
        let profile = minecraft::profile(
            &self.http,
            &self.services.minecraft_profile,
            &minecraft.access_token,
        )
        .await?;
        Ok((minecraft, profile))
    }

    async fn admit(
        &self,
        minecraft: MinecraftToken,
        profile: Profile,
    ) -> Result<Session, AuthError> {
        let store = self.vault.minecraft(&profile.uuid);
        self.keep(&store, &minecraft.access_token, None, minecraft.lifetime)
            .await;
        let expires_at = Instant::now() + minecraft.lifetime;
        self.open_session(minecraft.access_token, expires_at, profile)
            .await
    }

    async fn open_session(
        &self,
        access_token: String,
        expires_at: Instant,
        mut profile: Profile,
    ) -> Result<Session, AuthError> {
        self.reach(SignInStep::Membership);
        let admitted = self.join_app(&access_token, &profile).await?;
        profile.membership = admitted.membership;
        profile.app_reachable = admitted.reachable;
        Ok(Session {
            profile,
            access_token,
            expires_at,
            app: admitted.access,
            renewal: Renewal::after(admitted.reachable),
        })
    }

    /// Asks the app once more for the session it did not give, whatever hold the last failed
    /// renewal left. The player asked for it, so the hold starts over from its shortest when
    /// this fails too: the app coming back is noticed sooner, and each Try again is one request.
    async fn resume(&self) -> Result<Option<Profile>, AuthError> {
        let (minecraft_token, profile) = {
            let mut session = self.session.write().await;
            let Some(session) = session
                .as_mut()
                .filter(|session| session.is_valid() && !session.profile.offline)
            else {
                return Ok(None);
            };
            if session.app.is_some() {
                return Ok(Some(session.profile.clone()));
            }
            session.renewal.answered();
            (session.access_token.clone(), session.profile.clone())
        };
        self.reach(SignInStep::Membership);
        let app = self.join_app(&minecraft_token, &profile).await;
        self.attach_app(&profile.uuid, app).await.map(Some)
    }

    async fn attach_app(
        &self,
        uuid: &str,
        app: Result<Admitted, AuthError>,
    ) -> Result<Profile, AuthError> {
        let uuid = plain_uuid(uuid);
        match app {
            Ok(admitted) => {
                let profile = {
                    let mut session = self.session.write().await;
                    let session = session
                        .as_mut()
                        .filter(|session| session.owner() == uuid)
                        .ok_or(AuthError::SessionExpired)?;
                    session.profile.membership = admitted.membership;
                    session.profile.app_reachable = admitted.reachable;
                    session.app = admitted.access;
                    if admitted.reachable {
                        session.renewal.answered();
                    } else {
                        hold_renewal(&mut session.renewal);
                    }
                    session.profile.clone()
                };
                self.publish(Some(profile.membership));
                Ok(profile)
            }
            Err(error) => {
                if error.invalidates_stored_token() {
                    self.run_out(&uuid).await?;
                } else if let Some(session) = self
                    .session
                    .write()
                    .await
                    .as_mut()
                    .filter(|session| session.owner() == uuid)
                {
                    hold_renewal(&mut session.renewal);
                }
                Err(error)
            }
        }
    }

    /// Asks the app about the player and keeps what it answered. While the app cannot be asked, the player keeps the verdict `profile` carries, else starts from the one remembered for the account, else as `Member` when the app gave them a session before, and anyone else as `Unknown`.
    async fn join_app(
        &self,
        minecraft_token: &str,
        profile: &Profile,
    ) -> Result<Admitted, AuthError> {
        let stored = self
            .with_store(&self.vault.app(&profile.uuid), |store| store.load())
            .await?
            .and_then(|entry| app::refresh_token_of(&entry, &profile.uuid));
        let remembered = if profile.membership.is_definite() {
            profile.membership
        } else {
            match self.remembered(&profile.uuid).await {
                Some(remembered) => remembered,
                None if stored.is_some() => Membership::Member,
                None => Membership::Unknown,
            }
        };
        let answer = match stored {
            Some(refresh_token) => match self.api.refresh(&refresh_token).await {
                Err(error) if error.code() == Some(ErrorCode::InvalidRefreshToken) => {
                    self.prove_identity(minecraft_token, profile).await?
                }
                result => result.into(),
            },
            None => self.prove_identity(minecraft_token, profile).await?,
        };
        if let AppAnswer::Member(session) = &answer {
            if !app::same_player(&session.player.minecraft_uuid, &profile.uuid) {
                log::error!("the app answered with the session of another player");
                return Err(AuthError::AppUnavailable);
            }
        }

        let admitted = app::admit(answer, remembered)?;
        match &admitted.access {
            Some(access) => {
                let entry = app::bind(&profile.uuid, &access.refresh_token);
                self.with_store(&self.vault.app(&profile.uuid), move |store| {
                    store.save(&entry)
                })
                .await?;
                log::info!("app session started for {}", profile.name);
            }
            None if admitted.membership.is_definite() => log::info!(
                "{} is let in without an app session ({:?})",
                profile.name,
                admitted.membership
            ),
            None => log::warn!(
                "{} is let in without an app session, the app gave no answer",
                profile.name
            ),
        }
        self.remember(&profile.uuid, admitted.membership).await;
        Ok(admitted)
    }

    async fn prove_identity(
        &self,
        minecraft_token: &str,
        profile: &Profile,
    ) -> Result<AppAnswer, AuthError> {
        let challenge = match self.api.challenge().await {
            Ok(challenge) => challenge,
            Err(error) => return Ok(error.into()),
        };
        let joined = minecraft::join(
            &self.http,
            &self.services.minecraft_join,
            minecraft_token,
            &profile.uuid,
            &challenge.server_id,
        )
        .await;
        match joined {
            Ok(()) => {}
            Err(error @ (AuthError::MultiplayerDisabled | AuthError::MultiplayerBanned)) => {
                return Err(error);
            }
            Err(error) => {
                log::warn!(
                    "could not join the app's challenge at Mojang: {}",
                    error.detail()
                );
                return Ok(AppAnswer::Unavailable);
            }
        }
        Ok(self
            .api
            .verify(&profile.name, &challenge.server_id)
            .await
            .into())
    }

    async fn end_app_session(&self, uuid: &str) {
        let stored = self
            .with_store(&self.vault.app(uuid), |store| store.load())
            .await;
        let Ok(Some(entry)) = stored else {
            return;
        };
        let Some(refresh_token) = app::refresh_token_in(&entry) else {
            return;
        };
        if let Err(error) = self.api.logout(refresh_token).await {
            log::warn!("could not end the app session: {error}");
        }
    }

    async fn settle(
        &self,
        uuid: &str,
        session: Result<Session, AuthError>,
    ) -> Result<Profile, AuthError> {
        match session {
            Ok(session) => {
                let profile = session.profile.clone();
                let changed = {
                    let mut roster = self.roster();
                    roster.held.remove(&plain_uuid(uuid));
                    let account = Account::from(&profile);
                    let changed = roster.list.find(uuid) != Some(&account);
                    if roster.list.find(uuid).is_some() {
                        roster.list.keep(account);
                    }
                    changed
                };
                if changed {
                    self.persist().await;
                }
                if self.is_active(uuid) {
                    *self.session.write().await = Some(session);
                    self.publish(Some(profile.membership));
                } else {
                    let mut parked = session;
                    parked.app = None;
                    self.parked().insert(plain_uuid(uuid), parked);
                }
                Ok(profile)
            }
            Err(error) => {
                if error.invalidates_stored_token() {
                    self.run_out(uuid).await?;
                }
                Err(error)
            }
        }
    }

    async fn unless_cancelled<T>(
        &self,
        step: impl Future<Output = Result<T, AuthError>>,
    ) -> Result<T, AuthError> {
        let mut cancelled = self.cancelled.subscribe();
        tokio::select! {
            biased;
            _ = cancelled.wait_for(|cancelled| *cancelled) => Err(AuthError::Cancelled),
            result = step => result,
        }
    }

    async fn save_refresh_token(&self, uuid: &str, refresh_token: String) -> Result<(), AuthError> {
        self.with_store(&self.vault.microsoft(uuid), move |store| {
            store.save(&refresh_token)
        })
        .await
    }

    async fn run_out(&self, uuid: &str) -> Result<(), AuthError> {
        let gone = self.roster().list.find(uuid).cloned();
        let result = self.forget(uuid).await;
        if let Some(account) = gone {
            log::info!("the sign-in of {} has run out", account.name);
            self.roster().ran_out.push(account);
        }
        result
    }

    async fn forget(&self, uuid: &str) -> Result<(), AuthError> {
        let uuid = plain_uuid(uuid);
        let (was_active, next) = {
            let mut roster = self.roster();
            let was_active = roster.list.is_active(&uuid) || roster.list.active.is_none();
            roster.held.remove(&uuid);
            let previous = roster.previous.clone();
            let next = roster.list.remove(&uuid, previous.as_deref()).cloned();
            if was_active || previous.as_deref() == Some(uuid.as_str()) {
                roster.previous = None;
            }
            (was_active, next)
        };
        self.parked().remove(&uuid);
        if was_active {
            match next {
                Some(next) => {
                    {
                        let mut session = self.session.write().await;
                        *session = self.parked().remove(&next.uuid).filter(Session::is_valid);
                    }
                    let membership = match self.profile().await {
                        Some(profile) => profile.membership,
                        None => self.remembered_profile(&next).await.membership,
                    };
                    log::info!("{} takes over", next.name);
                    self.publish(Some(membership));
                }
                None => self.forget_nobody().await,
            }
        }
        self.persist().await;
        for store in [
            self.vault.app(&uuid),
            self.vault.minecraft(&uuid),
            self.vault.xsts(&uuid),
            self.vault.xbox(&uuid),
        ] {
            self.with_store(&store, |store| store.clear()).await?;
        }
        self.with_store(&self.vault.microsoft(&uuid), |store| store.clear())
            .await
    }

    async fn forget_nobody(&self) {
        *self.session.write().await = None;
        self.publish(None);
    }

    fn client_id(&self) -> Result<&str, AuthError> {
        self.client_id.as_deref().ok_or(AuthError::NotConfigured)
    }

    async fn with_store<T, F>(&self, store: &Arc<dyn TokenStore>, action: F) -> Result<T, AuthError>
    where
        T: Send + 'static,
        F: FnOnce(&dyn TokenStore) -> Result<T, StoreError> + Send + 'static,
    {
        let store = Arc::clone(store);
        let result = tokio::task::spawn_blocking(move || action(store.as_ref()))
            .await
            .map_err(|error| StoreError::Failed(Box::new(error)))?;
        Ok(result?)
    }
}

/// The answer the app gives a player it turned away, made here so the app is not asked for it again.
fn turned_away(code: ErrorCode) -> ApiError {
    ApiError::Refused {
        status: 403,
        code: Some(code),
        message: match code {
            ErrorCode::Banned => "This player is banned from Createrington".into(),
            _ => "This Minecraft account is not a Createrington member".into(),
        },
        retry_after: None,
    }
}

fn owned_by(profile: &Profile, uuid: &str) -> bool {
    plain_uuid(&profile.uuid) == plain_uuid(uuid)
}

/// The service refused the token itself, so the token is dropped and the one before it in the chain is tried.
fn is_refusal(error: &AuthError) -> bool {
    matches!(
        error,
        AuthError::Service {
            status: 401 | 403,
            ..
        } | AuthError::Xsts(XstsError::Other(_))
    )
}

fn hold_renewal(renewal: &mut Renewal) {
    let hold = renewal.failed();
    log::info!(
        "the app gave no session, not asking again for {} s",
        hold.as_secs()
    );
}

fn log_failure(action: &str, error: &AuthError) {
    if error.is_expected() {
        log::info!("{action} ended ({:?})", error.kind());
    } else {
        log::error!("{action} failed ({:?}): {}", error.kind(), error.detail());
    }
}

impl AppSession for Auth {
    fn bearer(&self) -> Pin<Box<dyn Future<Output = Option<String>> + Send + '_>> {
        Box::pin(async move {
            self.app_access_token()
                .await
                .inspect_err(|error| log_failure("the app session for a download", error))
                .ok()
                .flatten()
        })
    }

    fn refused<'a>(&'a self, bearer: &'a str) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(self.drop_app_token(bearer))
    }
}

impl PackSource for Auth {
    async fn latest_pack(&self, slug: &str) -> Result<Pack, ApiError> {
        self.ask_app(|token| async move { self.api.latest_pack(&token, slug).await })
            .await
    }

    async fn pack_release(&self, slug: &str, version: &str) -> Result<Option<Pack>, ApiError> {
        self.ask_app(|token| async move { self.api.pack_release(&token, slug, version).await })
            .await
    }

    async fn resolve_pack_files(&self, file_ids: &[u64]) -> Result<PackFiles, ApiError> {
        self.ask_app(|token| async move { self.api.resolve_pack_files(&token, file_ids).await })
            .await
    }
}

impl AppContent for Auth {
    async fn search_content(&self, query: &ContentQuery) -> Result<ContentSearch, ApiError> {
        self.ask_app(|token| async move { self.api.search_content(&token, query).await })
            .await
    }

    async fn content_projects(&self, project_ids: &[u64]) -> Result<ContentProjects, ApiError> {
        self.ask_app(|token| async move { self.api.content_projects(&token, project_ids).await })
            .await
    }

    async fn content_files(
        &self,
        project_id: u64,
        target: &ContentTarget,
        page: ContentPage,
    ) -> Result<ContentFiles, ApiError> {
        self.ask_app(|token| async move {
            self.api
                .content_files(&token, project_id, target, page)
                .await
        })
        .await
    }

    async fn content_file(&self, file_id: u64) -> Result<ContentFile, ApiError> {
        self.ask_app(|token| async move { self.api.content_file(&token, file_id).await })
            .await
    }

    async fn content_files_by_id(&self, file_ids: &[u64]) -> Result<ContentFileBatch, ApiError> {
        self.ask_app(|token| async move { self.api.content_files_by_id(&token, file_ids).await })
            .await
    }

    async fn content_project(&self, project_id: u64) -> Result<ContentProjectDetails, ApiError> {
        self.ask_app(|token| async move { self.api.content_project(&token, project_id).await })
            .await
    }

    async fn content_changelog(
        &self,
        project_id: u64,
        file_id: u64,
    ) -> Result<Option<String>, ApiError> {
        self.ask_app(|token| async move {
            self.api
                .content_changelog(&token, project_id, file_id)
                .await
        })
        .await
    }

    async fn identify_fingerprints(
        &self,
        fingerprints: &[u32],
    ) -> Result<ContentFingerprints, ApiError> {
        self.ask_app(
            |token| async move { self.api.identify_fingerprints(&token, fingerprints).await },
        )
        .await
    }

    async fn content_categories(
        &self,
        kind: &ContentKind,
    ) -> Result<Vec<ContentCategory>, ApiError> {
        self.ask_app(|token| async move { self.api.content_categories(&token, kind).await })
            .await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        atomic::{AtomicUsize, Ordering},
        Mutex as StdMutex,
    };

    use tokio::{sync::oneshot, task::JoinHandle};

    use super::*;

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

    /// A keyring that holds nothing and cannot be cleared.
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

    async fn app_answering(
        answers: Vec<(u16, &'static str)>,
    ) -> (String, Arc<StdMutex<Vec<String>>>) {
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
        let mut auth = Auth::new(
            Some("client"),
            &server,
            &build(),
            MemoryVault::holding(MemoryStore::holding("refresh-token"), BrokenStore),
            MemoryAccounts::listing(&[steve()]),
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

    async fn signed_in_at_an_app_that_is_down(
        answers: usize,
    ) -> (Auth, Arc<StdMutex<Vec<String>>>) {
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
        let (auth, accounts) =
            two_accounts(UNREACHABLE_APP, MemoryVault::default(), remembered).await;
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
        let (auth, _) =
            two_accounts(UNREACHABLE_APP, MemoryVault::default(), remembered.clone()).await;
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
        let (auth, accounts) =
            two_accounts(&server, vault.clone(), MemoryMembership::default()).await;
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
}
