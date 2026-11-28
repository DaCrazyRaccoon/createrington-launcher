use std::{
    collections::HashMap,
    fmt,
    future::Future,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex as StdMutex, PoisonError,
    },
    time::{Duration, Instant},
};

use launcher_api::{ApiClient, Build, PackOffer};
use launcher_core::http::client_builder;
use reqwest::Client;
use serde::Serialize;
use tokio::sync::{watch, Mutex, RwLock};

use crate::{
    accounts::{Account, AccountStore, Accounts},
    app::{self, AppAccess},
    error::{AuthError, PlayerError, StoreError},
    kept,
    lifetime::EXPIRY_MARGIN,
    loopback::Loopback,
    membership::{Membership, MembershipStore},
    microsoft,
    minecraft::{self, Profile, SkinVariant},
    pkce::{self, Pkce},
    store::{Token, TokenStore, Vault},
    uuid::plain_uuid,
    xbox,
};

mod app_calls;
mod app_session;
mod chain;

const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const RENEWAL_HOLD: Duration = Duration::from_secs(30);
const RENEWAL_HOLD_CAP: Duration = Duration::from_secs(5 * 60);
const OFFERS_FRESH_FOR: Duration = Duration::from_secs(10 * 60);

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

struct Offered {
    to: (String, Membership),
    at: Instant,
    offers: Vec<PackOffer>,
}

#[derive(Default)]
struct Roster {
    list: Accounts,
    previous: Option<String>,
    ran_out: Vec<Account>,
    held: HashMap<String, Renewal>,
}

struct Services {
    microsoft_tokens: String,
    xbox_user: String,
    xbox_xsts: String,
    minecraft_login: String,
    minecraft_profile: String,
    minecraft_join: String,
    minecraft_skins: String,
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
            minecraft_skins: minecraft::SKINS_URL.into(),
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
            minecraft_skins: format!("{base_url}/minecraft/profile/skins"),
        }
    }
}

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

/// The sign-in state of every account on this machine, with each account's sign-in tokens kept in the vault until they run out.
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
    offered: Mutex<Option<Offered>>,
    parked: StdMutex<HashMap<String, Session>>,
    flow: Mutex<()>,
    signing_in: Mutex<()>,
    cancelled: watch::Sender<bool>,
    step: watch::Sender<Option<SignInStep>>,
    membership: watch::Sender<Option<Membership>>,
    is_downloading: Box<dyn Fn() -> bool + Send + Sync>,
}

impl Auth {
    /// `vault` keeps every `Token` of each account, `account_store` the list of accounts, `membership_store` the last verdict of the main app at `api_base_url` on each account. The app is told which `build` is calling on every request.
    pub fn new(
        client_id: Option<&str>,
        api_base_url: &str,
        build: &Build,
        vault: impl Vault,
        account_store: impl AccountStore,
        membership_store: impl MembershipStore,
    ) -> Result<Self, AuthError> {
        let http = client_builder().timeout(REQUEST_TIMEOUT).build()?;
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
            offered: Mutex::new(None),
            parked: StdMutex::new(HashMap::new()),
            flow: Mutex::new(()),
            signing_in: Mutex::new(()),
            cancelled: watch::Sender::new(false),
            step: watch::Sender::new(None),
            membership: watch::Sender::new(None),
            is_downloading: Box::new(|| false),
        })
    }

    /// Keeps the active account while `is_downloading` says yes: a download goes through the app session of the active account, so `switch`, a `sign_out` that hands over to another account and a `sign_in` of another account than the active one are refused with `AuthError::Downloading` meanwhile.
    pub fn keeping_the_account_while(
        mut self,
        is_downloading: impl Fn() -> bool + Send + Sync + 'static,
    ) -> Self {
        self.is_downloading = Box::new(is_downloading);
        self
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

    fn keep_the_account_from(&self, uuid: &str) -> Result<(), AuthError> {
        let uuid = plain_uuid(uuid);
        let takes_over = self.active_uuid().is_some_and(|active| active != uuid);
        match takes_over && (self.is_downloading)() {
            true => Err(AuthError::Downloading),
            false => Ok(()),
        }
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
            skin_texture: account
                .skin_url
                .as_deref()
                .and_then(minecraft::texture_of)
                .map(str::to_owned),
            skin_variant: account.skin_variant,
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
    /// renewed by the next `restore`, or by the first call that needs them. Refused while something downloads.
    pub async fn switch(&self, uuid: &str) -> Result<Profile, AuthError> {
        if (self.is_downloading)() {
            return Err(AuthError::Downloading);
        }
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
        let incoming = self.parked().remove(uuid).filter(Session::is_valid);
        if let Some(outgoing) = std::mem::replace(&mut *session, incoming) {
            self.park(outgoing);
        }
    }

    fn park(&self, mut outgoing: Session) {
        outgoing.app = None;
        if outgoing.is_valid() {
            self.parked().insert(outgoing.owner(), outgoing);
        }
    }

    /// The step a running sign-in or restore is at. `None` while none runs, while the browser is open, and when no request is needed.
    pub fn step(&self) -> Option<SignInStep> {
        *self.step.borrow()
    }

    /// `step` as it changes.
    pub fn step_changes(&self) -> watch::Receiver<Option<SignInStep>> {
        self.step.subscribe()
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
    /// One of another account than the active one is refused while something downloads.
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

        let (session, chain) = self
            .unless_cancelled(self.derive_unkept_session(&tokens.access_token))
            .await?;
        let uuid = session.owner();
        self.save_refresh_token(&uuid, tokens.refresh_token).await?;
        self.keep_chain(&uuid, &chain).await;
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
        if let Some(outgoing) = outgoing.filter(|outgoing| outgoing.owner() != uuid) {
            self.park(outgoing);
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
            .with_token(Token::Minecraft, uuid, |store| store.load())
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
        let stored = self
            .with_token(Token::Microsoft, uuid, |store| store.load())
            .await?;
        let Some(refresh_token) = stored else {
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
        let session = match self.derive_session(uuid, &tokens.access_token).await {
            Ok(Some(session)) => Ok(session),
            Ok(None) => {
                log::warn!("the stored sign-in answered for another player, removing it");
                self.run_out(uuid).await?;
                return Ok(None);
            }
            Err(error) => Err(error),
        };
        self.settle(uuid, session).await.map(Some)
    }

    async fn adopt_earlier(&self) -> Result<Option<Profile>, AuthError> {
        let earlier = self.vault.earlier(Token::Microsoft);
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
            .with_store(&self.vault.earlier(Token::App), |store| store.load())
            .await?
            .filter(|entry| app::refresh_token_of(entry, &uuid).is_some());
        if let Some(entry) = earlier_app {
            self.with_token(Token::App, &uuid, move |store| store.save(&entry))
                .await?;
        }
        {
            let mut roster = self.roster();
            roster.list.keep(Account::from(&profile));
            roster.list.activate(&uuid);
        }
        self.persist().await;
        self.clear_earlier().await;
        log::info!("the sign-in of {} moved into its own entries", profile.name);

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
        self.with_store(&self.vault.earlier(Token::App), |store| store.clear())
            .await?;
        self.with_store(&self.vault.earlier(Token::Microsoft), |store| store.clear())
            .await
    }

    /// Signs out of the account, the active one when `uuid` is `None`. When it was the active one
    /// the next account takes over at once, and the window gets its profile; `None` when no account is left.
    /// A sign-out that hands over to another account is refused while something downloads.
    pub async fn sign_out(&self, uuid: Option<&str>) -> Result<Option<Profile>, AuthError> {
        let Some(uuid) = uuid.map(plain_uuid).or_else(|| self.active_uuid()) else {
            return Ok(None);
        };
        let hands_over = self.roster().list.hands_over(&uuid);
        if hands_over && (self.is_downloading)() {
            return Err(AuthError::Downloading);
        }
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

    /// The signed-in player of the active account, `None` when its session is not there.
    pub async fn profile(&self) -> Option<Profile> {
        self.session
            .read()
            .await
            .as_ref()
            .map(|session| session.profile.clone())
    }

    /// The Minecraft access token for launching the game, while it is still valid.
    pub(crate) async fn access_token(&self) -> Option<String> {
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

    /// Puts the picture `png` on the active account as its skin, drawn with the arms of `variant`, and answers the profile that wears it. A session that ran out is renewed first.
    pub async fn change_skin(
        &self,
        png: &[u8],
        variant: SkinVariant,
    ) -> Result<Profile, AuthError> {
        let player = self.player().await.map_err(|error| match error {
            PlayerError::SignedOut => AuthError::SessionExpired,
            PlayerError::Lost(error) | PlayerError::Renewal(error) => error,
        })?;
        let urls = (
            self.services.minecraft_skins.as_str(),
            self.services.minecraft_profile.as_str(),
        );
        let changed =
            minecraft::change_skin(&self.http, urls, &player.access_token, png, variant).await?;
        let wearer = plain_uuid(&player.profile.uuid);
        let profile = {
            let mut session = self.session.write().await;
            let Some(session) = session.as_mut().filter(|session| session.owner() == wearer) else {
                return Err(AuthError::UnknownAccount);
            };
            session.profile.skin_url = changed.skin_url;
            session.profile.skin_texture = changed.skin_texture;
            session.profile.skin_variant = changed.skin_variant;
            session.profile.clone()
        };
        let listed = {
            let mut roster = self.roster();
            let listed = roster.list.find(&wearer).is_some();
            if listed {
                roster.list.keep(Account::from(&profile));
            }
            listed
        };
        if listed {
            self.persist().await;
        }
        Ok(profile)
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
                    self.park(session);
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
        self.with_token(Token::Microsoft, uuid, move |store| {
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
        let mut result = Ok(());
        for token in Token::ALL {
            let cleared = self.with_token(token, &uuid, |store| store.clear()).await;
            if result.is_ok() {
                result = cleared;
            }
        }
        result
    }

    async fn forget_nobody(&self) {
        *self.session.write().await = None;
        self.publish(None);
    }

    fn client_id(&self) -> Result<&str, AuthError> {
        self.client_id.as_deref().ok_or(AuthError::NotConfigured)
    }

    async fn with_token<T, F>(&self, token: Token, uuid: &str, action: F) -> Result<T, AuthError>
    where
        T: Send + 'static,
        F: FnOnce(&dyn TokenStore) -> Result<T, StoreError> + Send + 'static,
    {
        self.with_store(&self.vault.store(token, uuid), action)
            .await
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

fn log_failure(action: &str, error: &AuthError) {
    if error.is_expected() {
        log::info!("{action} ended ({:?})", error.kind());
    } else {
        log::error!("{action} failed ({:?}): {}", error.kind(), error.detail());
    }
}

#[cfg(test)]
mod tests;
