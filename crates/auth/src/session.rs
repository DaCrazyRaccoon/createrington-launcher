use std::{
    future::Future,
    sync::Arc,
    time::{Duration, Instant},
};

use reqwest::Client;
use tokio::sync::{watch, Mutex, RwLock};

use crate::{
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
}

impl Session {
    fn is_valid(&self) -> bool {
        Instant::now() + EXPIRY_MARGIN < self.expires_at
    }
}

/// The player's sign-in state. Holds the Minecraft token in memory only.
pub struct Auth {
    client_id: Option<String>,
    http: Client,
    store: Arc<dyn TokenStore>,
    session: RwLock<Option<Session>>,
    flow: Mutex<()>,
    cancelled: watch::Sender<bool>,
}

impl Auth {
    pub fn new(client_id: Option<&str>, store: impl TokenStore) -> Result<Self, AuthError> {
        let http = Client::builder()
            .timeout(REQUEST_TIMEOUT)
            .user_agent(concat!("CreateringtonLauncher/", env!("CARGO_PKG_VERSION")))
            .build()?;
        Ok(Self {
            client_id: client_id.map(str::to_owned),
            http,
            store: Arc::new(store),
            session: RwLock::new(None),
            flow: Mutex::new(()),
            cancelled: watch::Sender::new(false),
        })
    }

    /// Runs the browser sign-in. `open_browser` receives the Microsoft URL to show.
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

    /// Signs in silently with the stored refresh token. `None` means the sign-in screen.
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
        if let Some(session) = self.session.read().await.as_ref() {
            if session.is_valid() {
                return Ok(Some(session.profile.clone()));
            }
        }
        let Some(refresh_token) = self.with_store(|store| store.load()).await? else {
            *self.session.write().await = None;
            return Ok(None);
        };
        let client_id = self.client_id()?;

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

    async fn derive_session(&self, microsoft_token: &str) -> Result<Session, AuthError> {
        let xsts = xbox::authorize(&self.http, microsoft_token).await?;
        let minecraft = minecraft::login(&self.http, &xsts).await?;
        let profile = minecraft::profile(&self.http, &minecraft.access_token).await?;
        Ok(Session {
            profile,
            access_token: minecraft.access_token,
            expires_at: Instant::now() + minecraft.lifetime,
        })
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
        self.with_store(move |store| store.save(&refresh_token))
            .await
    }

    async fn forget(&self) -> Result<(), AuthError> {
        *self.session.write().await = None;
        self.with_store(|store| store.clear()).await
    }

    fn client_id(&self) -> Result<&str, AuthError> {
        self.client_id.as_deref().ok_or(AuthError::NotConfigured)
    }

    async fn with_store<T, F>(&self, action: F) -> Result<T, AuthError>
    where
        T: Send + 'static,
        F: FnOnce(&dyn TokenStore) -> Result<T, StoreError> + Send + 'static,
    {
        let store = Arc::clone(&self.store);
        let result = tokio::task::spawn_blocking(move || action(store.as_ref()))
            .await
            .map_err(|error| StoreError(Box::new(error)))?;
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

    fn steve() -> Profile {
        Profile {
            name: "Steve".into(),
            uuid: "abc".into(),
            skin_url: None,
        }
    }

    async fn signed_in(store: MemoryStore, expires_at: Instant) -> Auth {
        let auth = Auth::new(Some("client"), store).unwrap();
        *auth.session.write().await = Some(Session {
            profile: steve(),
            access_token: "minecraft-token".into(),
            expires_at,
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
        let auth = Auth::new(Some("client"), MemoryStore::default()).unwrap();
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
        let auth = Auth::new(Some("client"), store.clone()).unwrap();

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
        let auth = Auth::new(Some("client"), store.clone()).unwrap();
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
        let auth = Auth::new(None, MemoryStore::default()).unwrap();
        let result = auth.sign_in(|_| panic!("the browser must not open")).await;
        assert!(matches!(result, Err(AuthError::NotConfigured)));
    }

    #[tokio::test]
    async fn browser_that_does_not_open_ends_the_sign_in() {
        let auth = Auth::new(Some("client"), MemoryStore::default()).unwrap();
        let result = auth.sign_in(|_| Err("no browser".into())).await;
        assert!(matches!(result, Err(AuthError::Browser(_))));
    }

    #[tokio::test]
    async fn browser_failure_does_not_carry_the_sign_in_address() {
        let auth = Auth::new(Some("client"), MemoryStore::default()).unwrap();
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
        let auth = Arc::new(Auth::new(Some("client"), MemoryStore::default()).unwrap());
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
        let auth = Auth::new(Some("client"), MemoryStore::default()).unwrap();
        auth.cancel_sign_in();
        let step = auth
            .unless_cancelled(std::future::pending::<Result<(), AuthError>>())
            .await;
        assert!(matches!(step, Err(AuthError::Cancelled)));
    }

    #[tokio::test]
    async fn cancel_of_an_earlier_sign_in_does_not_stop_the_next_one() {
        let auth = Arc::new(Auth::new(Some("client"), MemoryStore::default()).unwrap());
        auth.cancel_sign_in();

        let (flow, _) = waiting_sign_in(&auth).await;
        tokio::time::sleep(Duration::from_millis(50)).await;
        assert!(!flow.is_finished());

        auth.cancel_sign_in();
        assert!(matches!(flow.await.unwrap(), Err(AuthError::Cancelled)));
    }
}
