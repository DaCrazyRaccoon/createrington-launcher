use std::{
    future::Future,
    pin::Pin,
    sync::Arc,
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
    app::{self, AppAccess, AppAnswer},
    error::{AuthError, StoreError},
    loopback::Loopback,
    microsoft,
    minecraft::{self, Profile},
    pkce::{self, Pkce},
    store::TokenStore,
    xbox,
};

const SIGN_IN_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const EXPIRY_MARGIN: Duration = Duration::from_secs(60);

struct Session {
    profile: Profile,
    access_token: String,
    expires_at: Instant,
    app: Option<AppAccess>,
}

impl Session {
    fn is_valid(&self) -> bool {
        Instant::now() + EXPIRY_MARGIN < self.expires_at
    }
}

/// The request a sign-in or a restore is waiting for, in the order they are made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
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

/// The player's sign-in state. Holds the Minecraft token and the app's access token in memory only.
pub struct Auth {
    client_id: Option<String>,
    http: Client,
    api: ApiClient,
    store: Arc<dyn TokenStore>,
    app_store: Arc<dyn TokenStore>,
    session: RwLock<Option<Session>>,
    flow: Mutex<()>,
    cancelled: watch::Sender<bool>,
    step: watch::Sender<Option<SignInStep>>,
}

impl Auth {
    /// `store` keeps the Microsoft refresh token, `app_store` the one of the main app at `api_base_url`.
    /// The app is told which `build` is calling on every request.
    pub fn new(
        client_id: Option<&str>,
        api_base_url: &str,
        build: &Build,
        store: impl TokenStore,
        app_store: impl TokenStore,
    ) -> Result<Self, AuthError> {
        let http = Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .user_agent(concat!("CreateringtonLauncher/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self {
            client_id: client_id.map(str::to_owned),
            api: ApiClient::new(http.clone(), api_base_url, build),
            http,
            store: Arc::new(store),
            app_store: Arc::new(app_store),
            session: RwLock::new(None),
            flow: Mutex::new(()),
            cancelled: watch::Sender::new(false),
            step: watch::Sender::new(None),
        })
    }

    /// The step a running sign-in or restore is at. `None` while none runs, while the browser is open, and when no request is needed.
    pub fn step(&self) -> Option<SignInStep> {
        *self.step.borrow()
    }

    fn reach(&self, step: SignInStep) {
        self.step.send_replace(Some(step));
    }

    /// Runs the browser sign-in, then asks the main app whether the player is a member.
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
        let _flow = self.flow.try_lock().map_err(|_| AuthError::InProgress)?;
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
                client_id,
                &redirect_uri,
                &code,
                &pkce.verifier,
            ))
            .await?;

        self.save_refresh_token(tokens.refresh_token).await?;
        let session = self
            .unless_cancelled(self.derive_session(&tokens.access_token))
            .await;
        self.settle(session).await
    }

    /// Stops the running sign-in, whichever step it is at.
    pub fn cancel_sign_in(&self) {
        self.cancelled.send_replace(true);
    }

    /// Signs in silently with the stored refresh tokens. `None` means the sign-in screen.
    /// Calling it again while signed in without an app session asks the app once more.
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
        if let Some(profile) = self.resume().await? {
            return Ok(Some(profile));
        }
        let Some(refresh_token) = self.with_store(&self.store, |store| store.load()).await? else {
            *self.session.write().await = None;
            return Ok(None);
        };
        let client_id = self.client_id()?;

        self.reach(SignInStep::Microsoft);
        let tokens = match microsoft::refresh(&self.http, client_id, &refresh_token).await {
            Ok(tokens) => tokens,
            Err(AuthError::SessionExpired) => {
                self.forget().await?;
                return Ok(None);
            }
            Err(error) => return Err(error),
        };
        self.save_refresh_token(tokens.refresh_token).await?;
        let session = self.derive_session(&tokens.access_token).await;
        self.settle(session).await.map(Some)
    }

    pub async fn sign_out(&self) -> Result<(), AuthError> {
        self.cancel_sign_in();
        let _flow = self.flow.lock().await;
        self.end_app_session().await;
        let result = self.forget().await;
        match &result {
            Ok(()) => log::info!("signed out"),
            Err(error) => log_failure("sign-out", error),
        }
        result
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

    /// The access token for calls to the main app, renewed when it has run out.
    /// `None` while there is no app session. An error means the player is signed out
    /// now, because the app or Mojang refused them, and the UI has to show that.
    pub async fn app_access_token(&self) -> Result<Option<String>, AuthError> {
        if let Some(token) = self.valid_app_token().await {
            return Ok(Some(token));
        }
        if self.session.read().await.is_none() {
            return Ok(None);
        }
        let _flow = self.flow.lock().await;
        if let Some(token) = self.valid_app_token().await {
            return Ok(Some(token));
        }
        let (minecraft_token, profile) = {
            let session = self.session.read().await;
            let Some(session) = session.as_ref() else {
                return Ok(None);
            };
            (session.access_token.clone(), session.profile.clone())
        };
        let app = self.join_app(&minecraft_token, &profile).await;
        match self.attach_app(app).await {
            Ok(_) => Ok(self.valid_app_token().await),
            Err(AuthError::AppUnavailable) => Ok(None),
            Err(error) => {
                log_failure("app session renewal", &error);
                Err(error)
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

    async fn app_token_for_a_call(&self) -> Result<String, ApiError> {
        match self.app_access_token().await {
            Ok(Some(token)) => Ok(token),
            Ok(None) => Err(ApiError::NoSession),
            Err(error) if error.invalidates_stored_token() => Err(ApiError::SignedOut {
                code: match error {
                    AuthError::NotAMember => Some(ErrorCode::NotAMember),
                    AuthError::Banned => Some(ErrorCode::Banned),
                    _ => None,
                },
            }),
            Err(AuthError::UpdateRequired) => Err(ApiError::UpdateRequired),
            Err(_) => Err(ApiError::NoSession),
        }
    }

    async fn ask_app<T, F, Asked>(&self, ask: F) -> Result<T, ApiError>
    where
        F: Fn(String) -> Asked + Send + Sync,
        Asked: Future<Output = Result<T, ApiError>> + Send,
    {
        let token = self.app_token_for_a_call().await?;
        let answer = match ask(token.clone()).await {
            Err(error)
                if matches!(
                    error.code(),
                    Some(
                        ErrorCode::AuthRequired | ErrorCode::TokenExpired | ErrorCode::InvalidToken
                    )
                ) =>
            {
                self.drop_app_token(&token).await;
                ask(self.app_token_for_a_call().await?).await
            }
            answer => answer,
        };

        let refusal = match answer.as_ref().err().and_then(ApiError::code) {
            Some(ErrorCode::NotAMember) => Some(AuthError::NotAMember),
            Some(ErrorCode::Banned) => Some(AuthError::Banned),
            _ => None,
        };
        if let Some(refusal) = refusal {
            log_failure("a call to the app", &refusal);
            let _ = self.attach_app(Err(refusal)).await;
        }
        answer
    }

    async fn valid_app_token(&self) -> Option<String> {
        self.session
            .read()
            .await
            .as_ref()
            .and_then(|session| session.app.as_ref())
            .filter(|app| app.is_valid())
            .map(|app| app.access_token.clone())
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
        self.reach(SignInStep::XboxLive);
        let user_token = xbox::authenticate(&self.http, microsoft_token).await?;
        self.reach(SignInStep::Xsts);
        let xsts = xbox::authorize(&self.http, &user_token).await?;
        self.reach(SignInStep::Minecraft);
        let minecraft = minecraft::login(&self.http, &xsts).await?;
        self.reach(SignInStep::Profile);
        let mut profile = minecraft::profile(&self.http, &minecraft.access_token).await?;
        self.reach(SignInStep::Membership);
        let app = self.join_app(&minecraft.access_token, &profile).await?;
        profile.app_reachable = app.is_some();
        Ok(Session {
            profile,
            access_token: minecraft.access_token,
            expires_at: Instant::now() + minecraft.lifetime,
            app,
        })
    }

    async fn resume(&self) -> Result<Option<Profile>, AuthError> {
        let (minecraft_token, profile) = {
            let session = self.session.read().await;
            let Some(session) = session.as_ref().filter(|session| session.is_valid()) else {
                return Ok(None);
            };
            if session.app.is_some() {
                return Ok(Some(session.profile.clone()));
            }
            (session.access_token.clone(), session.profile.clone())
        };
        self.reach(SignInStep::Membership);
        let app = self.join_app(&minecraft_token, &profile).await;
        self.attach_app(app).await.map(Some)
    }

    async fn attach_app(
        &self,
        app: Result<Option<AppAccess>, AuthError>,
    ) -> Result<Profile, AuthError> {
        match app {
            Ok(app) => {
                let mut session = self.session.write().await;
                let session = session.as_mut().ok_or(AuthError::SessionExpired)?;
                session.profile.app_reachable = app.is_some();
                session.app = app;
                Ok(session.profile.clone())
            }
            Err(error) => {
                if error.invalidates_stored_token() {
                    self.forget().await?;
                }
                Err(error)
            }
        }
    }

    async fn join_app(
        &self,
        minecraft_token: &str,
        profile: &Profile,
    ) -> Result<Option<AppAccess>, AuthError> {
        let stored = self
            .with_store(&self.app_store, |store| store.load())
            .await?
            .and_then(|entry| app::refresh_token_of(&entry, &profile.uuid));
        let known = stored.is_some();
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

        let access = app::admit(answer, known)?;
        match &access {
            Some(access) => {
                let entry = app::bind(&profile.uuid, &access.refresh_token);
                self.with_store(&self.app_store, move |store| store.save(&entry))
                    .await?;
                log::info!("app session started for {}", profile.name);
            }
            None => log::warn!(
                "{} is let in without an app session, the app gave no answer",
                profile.name
            ),
        }
        Ok(access)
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

    async fn end_app_session(&self) {
        let stored = self.with_store(&self.app_store, |store| store.load()).await;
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

    async fn settle(&self, session: Result<Session, AuthError>) -> Result<Profile, AuthError> {
        match session {
            Ok(session) => {
                let profile = session.profile.clone();
                *self.session.write().await = Some(session);
                Ok(profile)
            }
            Err(error) => {
                if error.invalidates_stored_token() {
                    self.forget().await?;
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

    async fn save_refresh_token(&self, refresh_token: String) -> Result<(), AuthError> {
        self.with_store(&self.store, move |store| store.save(&refresh_token))
            .await
    }

    async fn forget(&self) -> Result<(), AuthError> {
        *self.session.write().await = None;
        self.with_store(&self.app_store, |store| store.clear())
            .await?;
        self.with_store(&self.store, |store| store.clear()).await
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

fn log_failure(action: &str, error: &AuthError) {
    if error.is_expected() {
        log::info!("{action} ended ({})", error.kind());
    } else {
        log::error!("{action} failed ({}): {}", error.kind(), error.detail());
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

    const UNREACHABLE_APP: &str = "http://127.0.0.1:1";

    fn build() -> Build {
        Build {
            version: "0.2.0".into(),
            platform: "windows-x86_64".into(),
        }
    }

    fn auth(client_id: Option<&str>, store: MemoryStore) -> Auth {
        Auth::new(
            client_id,
            UNREACHABLE_APP,
            &build(),
            store,
            MemoryStore::default(),
        )
        .unwrap()
    }

    fn steve() -> Profile {
        Profile {
            name: "Steve".into(),
            uuid: "abc".into(),
            skin_url: None,
            app_reachable: true,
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
        let auth = auth(Some("client"), store);
        *auth.session.write().await = Some(Session {
            profile: steve(),
            access_token: "minecraft-token".into(),
            expires_at,
            app: Some(app_access(900)),
        });
        auth
    }

    async fn signed_in_without_app(store: MemoryStore, app_store: MemoryStore) -> Auth {
        let auth = Auth::new(Some("client"), UNREACHABLE_APP, &build(), store, app_store).unwrap();
        *auth.session.write().await = Some(Session {
            profile: steve(),
            access_token: "minecraft-token".into(),
            expires_at: Instant::now() + Duration::from_secs(3600),
            app: None,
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
    async fn failed_restore_leaves_no_step_behind() {
        let store = MemoryStore::holding("refresh-token");
        let auth = signed_in_without_app(store, MemoryStore::default()).await;

        let (result, steps) = steps_during(&auth, auth.restore()).await;

        assert!(matches!(result, Err(AuthError::AppUnavailable)));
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
        assert!(!profile.app_reachable);
        assert!(matches!(auth.app_access_token().await, Ok(None)));
        assert_eq!(store.token().as_deref(), Some("refresh-token"));
        assert_eq!(app_store.token().as_deref(), Some("abc:app-refresh-token"));
    }

    #[tokio::test]
    async fn app_session_of_another_player_does_not_make_this_one_known() {
        let store = MemoryStore::holding("refresh-token");
        let app_store = MemoryStore::holding("someone-else:app-refresh-token");
        let auth = signed_in_without_app(store, app_store).await;

        let result = auth.restore().await;
        assert!(matches!(result, Err(AuthError::AppUnavailable)));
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
    async fn unknown_player_stays_out_while_the_app_is_down() {
        let store = MemoryStore::holding("refresh-token");
        let app_store = MemoryStore::default();
        let auth = signed_in_without_app(store.clone(), app_store).await;

        let result = auth.restore().await;
        assert!(matches!(result, Err(AuthError::AppUnavailable)));
        assert_eq!(store.token().as_deref(), Some("refresh-token"));
    }

    #[tokio::test]
    async fn refusal_by_the_app_forgets_both_tokens() {
        let store = MemoryStore::holding("refresh-token");
        let app_store = MemoryStore::holding("abc:app-refresh-token");
        let auth = signed_in_without_app(store.clone(), app_store.clone()).await;

        let result = auth.attach_app(Err(AuthError::NotAMember)).await;
        assert!(matches!(result, Err(AuthError::NotAMember)));
        assert_eq!(store.token(), None);
        assert_eq!(app_store.token(), None);
        assert_eq!(auth.profile().await, None);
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
        let auth = Auth::new(Some("client"), app_url, &build(), store, app_store).unwrap();
        *auth.session.write().await = Some(Session {
            profile: steve(),
            access_token: "minecraft-token".into(),
            expires_at: Instant::now() + Duration::from_secs(3600),
            app: Some(app_access(900)),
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
    async fn player_the_app_turns_away_during_a_call_is_signed_out_with_the_reason() {
        let banned = r#"{"success":false,"message":"This player is banned","error":{"statusCode":403,"code":"BANNED"}}"#;
        let (app, asked) = app_answering(vec![(403, banned)]).await;
        let store = MemoryStore::holding("refresh-token");
        let app_store = MemoryStore::holding("abc:app-refresh-token");
        let auth = signed_in_at(&app, store.clone(), app_store.clone()).await;

        let error = auth.latest_pack("createrington").await.unwrap_err();

        assert_eq!(error.code(), Some(ErrorCode::Banned));
        assert_eq!(asked.lock().unwrap().len(), 1);
        assert_eq!(auth.profile().await, None);
        assert_eq!(store.token(), None);
        assert_eq!(app_store.token(), None);
    }

    #[tokio::test]
    async fn renewal_the_app_refuses_is_told_apart_from_an_app_that_is_down() {
        let not_a_member =
            r#"{"success":false,"message":"x","error":{"statusCode":403,"code":"NOT_A_MEMBER"}}"#;
        let (app, _asked) = app_answering(vec![(403, not_a_member)]).await;
        let app_store = MemoryStore::holding("abc:app-refresh-token");
        let auth = signed_in_at(&app, MemoryStore::holding("refresh-token"), app_store).await;
        auth.session.write().await.as_mut().unwrap().app = None;

        let error = auth.latest_pack("createrington").await.unwrap_err();

        assert!(matches!(
            error,
            ApiError::SignedOut {
                code: Some(ErrorCode::NotAMember)
            }
        ));
        assert_eq!(auth.profile().await, None);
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

    #[tokio::test]
    async fn app_token_is_handed_out_only_while_it_lasts() {
        let auth = signed_in(MemoryStore::default(), Instant::now()).await;
        let token = auth.app_access_token().await.unwrap();
        assert_eq!(token.as_deref(), Some("app-token"));

        auth.session.write().await.as_mut().unwrap().app = Some(app_access(30));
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
        assert_eq!(auth.profile().await, Some(steve()));
    }

    #[tokio::test]
    async fn sign_out_removes_both_stored_tokens() {
        let store = MemoryStore::holding("refresh-token");
        let app_store = MemoryStore::holding("abc:app-refresh-token");
        let auth = signed_in_without_app(store.clone(), app_store.clone()).await;

        auth.sign_out().await.unwrap();
        assert_eq!(store.token(), None);
        assert_eq!(app_store.token(), None);
        assert_eq!(auth.profile().await, None);
    }

    #[tokio::test]
    async fn sign_out_removes_the_stored_token() {
        let store = MemoryStore::holding("refresh-token");
        let expires_at = Instant::now() + Duration::from_secs(3600);
        let auth = signed_in(store.clone(), expires_at).await;

        auth.sign_out().await.unwrap();
        assert_eq!(store.token(), None);
        assert_eq!(auth.profile().await, None);
        assert_eq!(auth.restore().await.unwrap(), None);
    }

    #[tokio::test]
    async fn failed_chain_keeps_the_token_unless_the_account_is_the_problem() {
        let store = MemoryStore::holding("refresh-token");
        let auth = auth(Some("client"), store.clone());

        let outage = auth
            .settle(Err(AuthError::Service {
                service: "Xbox Live",
                status: 503,
            }))
            .await;
        assert!(matches!(outage, Err(AuthError::Service { .. })));
        assert_eq!(store.token().as_deref(), Some("refresh-token"));

        let refusal = auth.settle(Err(AuthError::NotOwned)).await;
        assert!(matches!(refusal, Err(AuthError::NotOwned)));
        assert_eq!(store.token(), None);
    }

    #[tokio::test]
    async fn cancel_during_the_chain_forgets_the_saved_token() {
        let store = MemoryStore::default();
        let auth = auth(Some("client"), store.clone());
        auth.save_refresh_token("refresh-token".into())
            .await
            .unwrap();
        auth.cancel_sign_in();

        let session = auth
            .unless_cancelled(std::future::pending::<Result<Session, AuthError>>())
            .await;
        let result = auth.settle(session).await;
        assert!(matches!(result, Err(AuthError::Cancelled)));
        assert_eq!(store.token(), None);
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
