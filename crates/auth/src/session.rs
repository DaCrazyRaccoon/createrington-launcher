use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use reqwest::Client;
use tokio::sync::{Mutex, Notify, RwLock};

use crate::{
    error::{AuthError, StoreError},
    loopback::Loopback,
    microsoft::{self, Tokens},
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

/// The player's sign-in state. Holds the Minecraft token in memory only.
pub struct Auth {
    client_id: Option<String>,
    http: Client,
    store: Arc<dyn TokenStore>,
    session: RwLock<Option<Session>>,
    flow: Mutex<()>,
    cancel: Notify,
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
            cancel: Notify::new(),
        })
    }

    /// Runs the browser sign-in. `open_browser` receives the Microsoft URL to show.
    pub async fn sign_in<F>(&self, open_browser: F) -> Result<Profile, AuthError>
    where
        F: FnOnce(&str) -> Result<(), String>,
    {
        let client_id = self.client_id()?;
        let _flow = self.flow.try_lock().map_err(|_| AuthError::InProgress)?;

        let pkce = Pkce::generate()?;
        let state = pkce::random_token()?;
        let loopback = Loopback::bind().await?;
        let redirect_uri = loopback.redirect_uri();
        let url = microsoft::authorize_url(client_id, &redirect_uri, &pkce.challenge, &state);

        let cancelled = self.cancel.notified();
        open_browser(&url).map_err(AuthError::Browser)?;
        let code = tokio::select! {
            code = loopback.receive(&state, SIGN_IN_TIMEOUT) => code?,
            _ = cancelled => return Err(AuthError::Cancelled),
        };

        let tokens =
            microsoft::exchange_code(&self.http, client_id, &redirect_uri, &code, &pkce.verifier)
                .await?;
        self.establish(tokens).await
    }

    /// Stops a sign-in that is waiting for the browser.
    pub fn cancel_sign_in(&self) {
        self.cancel.notify_waiters();
    }

    /// Signs in silently with the stored refresh token. `None` means the sign-in screen.
    pub async fn restore(&self) -> Result<Option<Profile>, AuthError> {
        let _flow = self.flow.lock().await;
        if let Some(profile) = self.profile().await {
            return Ok(Some(profile));
        }
        let Some(refresh_token) = self.with_store(|store| store.load()).await? else {
            return Ok(None);
        };
        let client_id = self.client_id()?;

        let restored = match microsoft::refresh(&self.http, client_id, &refresh_token).await {
            Ok(tokens) => self.establish(tokens).await,
            Err(error) => Err(error),
        };
        match restored {
            Ok(profile) => Ok(Some(profile)),
            Err(error) if error.invalidates_stored_token() => {
                self.with_store(|store| store.clear()).await?;
                match error {
                    AuthError::SessionExpired => Ok(None),
                    other => Err(other),
                }
            }
            Err(error) => Err(error),
        }
    }

    pub async fn sign_out(&self) -> Result<(), AuthError> {
        self.cancel_sign_in();
        let _flow = self.flow.lock().await;
        *self.session.write().await = None;
        self.with_store(|store| store.clear()).await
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
            .filter(|session| Instant::now() + EXPIRY_MARGIN < session.expires_at)
            .map(|session| session.access_token.clone())
    }

    async fn establish(&self, tokens: Tokens) -> Result<Profile, AuthError> {
        let xsts = xbox::authorize(&self.http, &tokens.access_token).await?;
        let minecraft = minecraft::login(&self.http, &xsts).await?;
        let profile = minecraft::profile(&self.http, &minecraft.access_token).await?;

        let refresh_token = tokens.refresh_token;
        self.with_store(move |store| store.save(&refresh_token))
            .await?;
        *self.session.write().await = Some(Session {
            profile: profile.clone(),
            access_token: minecraft.access_token,
            expires_at: Instant::now() + minecraft.lifetime,
        });
        Ok(profile)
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

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;

    use super::*;

    #[derive(Clone, Default)]
    struct MemoryStore(Arc<StdMutex<Option<String>>>);

    impl MemoryStore {
        fn holding(token: &str) -> Self {
            Self(Arc::new(StdMutex::new(Some(token.to_owned()))))
        }

        fn token(&self) -> Option<String> {
            self.0.lock().unwrap().clone()
        }
    }

    impl TokenStore for MemoryStore {
        fn load(&self) -> Result<Option<String>, StoreError> {
            Ok(self.token())
        }

        fn save(&self, token: &str) -> Result<(), StoreError> {
            *self.0.lock().unwrap() = Some(token.to_owned());
            Ok(())
        }

        fn clear(&self) -> Result<(), StoreError> {
            *self.0.lock().unwrap() = None;
            Ok(())
        }
    }

    #[tokio::test]
    async fn restore_without_a_stored_token_shows_the_sign_in_screen() {
        let auth = Auth::new(Some("client"), MemoryStore::default()).unwrap();
        assert_eq!(auth.restore().await.unwrap(), None);
        assert_eq!(auth.profile().await, None);
        assert_eq!(auth.access_token().await, None);
    }

    #[tokio::test]
    async fn sign_out_removes_the_stored_token() {
        let store = MemoryStore::holding("refresh-token");
        let auth = Auth::new(Some("client"), store.clone()).unwrap();
        auth.sign_out().await.unwrap();
        assert_eq!(store.token(), None);
        assert_eq!(auth.restore().await.unwrap(), None);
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
    async fn waiting_sign_in_can_be_cancelled_and_blocks_a_second_one() {
        let auth = Arc::new(Auth::new(Some("client"), MemoryStore::default()).unwrap());
        let (opened, url) = tokio::sync::oneshot::channel();

        let waiting = tokio::spawn({
            let auth = Arc::clone(&auth);
            async move {
                auth.sign_in(move |url| opened.send(url.to_owned()).map_err(|_| String::new()))
                    .await
            }
        });
        let url = url.await.unwrap();
        assert!(url.contains("code_challenge_method=S256"));
        assert!(url.contains("redirect_uri=http%3A%2F%2Flocalhost%3A"));

        let second = auth.sign_in(|_| Ok(())).await;
        assert!(matches!(second, Err(AuthError::InProgress)));

        while !waiting.is_finished() {
            auth.cancel_sign_in();
            tokio::task::yield_now().await;
        }
        assert!(matches!(waiting.await.unwrap(), Err(AuthError::Cancelled)));
    }
}
