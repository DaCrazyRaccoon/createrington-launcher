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

/// The sign-in state of every account on this machine, with each account's sign-in tokens kept in the keyring until they run out.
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
mod tests;
