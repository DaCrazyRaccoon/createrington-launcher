use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc, Mutex, PoisonError,
};

use serde::Serialize;
use tokio::sync::OnceCell;

use crate::{
    api::{CurseforgeApi, CURSEFORGE_API},
    error::ContentError,
};

/// Where the player's CurseForge key lives between runs: the OS keyring, never a file.
pub trait KeyStore: Send + Sync + 'static {
    fn load(&self) -> Result<Option<String>, KeyStoreError>;
    fn save(&self, key: &str) -> Result<(), KeyStoreError>;
    fn clear(&self) -> Result<(), KeyStoreError>;
}

/// Why the key could not be read or kept. The store says in its own words what went wrong, and the window shows those words.
#[derive(Debug, thiserror::Error)]
#[error("{0}")]
pub struct KeyStoreError(#[source] pub Box<dyn std::error::Error + Send + Sync>);

const STORE_CRASHED: &str = "Could not use the system credential store";

/// What the window is told about the key: never the key itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum KeyStatus {
    None,
    Set,
    /// A key is stored, but CurseForge refused it. Content goes through the app until the player replaces it.
    Refused,
}

/// Which way the player's questions to CurseForge go: the one rule the window and the sites share.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum CurseforgeAccess {
    /// The player's own key, asked first while CurseForge accepts it.
    Key,
    /// The app, as a member.
    App,
    /// Not a member and no accepted key: nothing asks CurseForge for this player.
    None,
}

impl CurseforgeAccess {
    pub fn of(member: bool, key: KeyStatus) -> Self {
        match (key, member) {
            (KeyStatus::Set, _) => Self::Key,
            (_, true) => Self::App,
            (_, false) => Self::None,
        }
    }
}

/// Why a key could not be set or removed.
#[derive(Debug, thiserror::Error)]
pub enum KeyError {
    #[error("The key has characters CurseForge does not accept")]
    Malformed,
    #[error("CurseForge refused this key")]
    Refused,
    #[error("CurseForge could not be reached to check the key")]
    Unreachable(#[source] ContentError),
    #[error("Could not prepare the connection to CurseForge")]
    Client(#[source] reqwest::Error),
    #[error(transparent)]
    Store(#[from] KeyStoreError),
}

/// What a `KeyError` is to the window, which branches on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum KeyFailureKind {
    Malformed,
    Refused,
    Unreachable,
    Client,
    Store,
}

impl KeyError {
    pub fn kind(&self) -> KeyFailureKind {
        match self {
            Self::Malformed => KeyFailureKind::Malformed,
            Self::Refused => KeyFailureKind::Refused,
            Self::Unreachable(_) => KeyFailureKind::Unreachable,
            Self::Client(_) => KeyFailureKind::Client,
            Self::Store(_) => KeyFailureKind::Store,
        }
    }
}

/// What the UI receives when a key command fails. Carries no key and no raw response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct KeyFailure {
    pub kind: KeyFailureKind,
    pub message: String,
}

impl From<KeyError> for KeyFailure {
    fn from(error: KeyError) -> Self {
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

/// The player's own CurseForge key: read from its store once, checked against CurseForge before it is saved, and the site that asks with it. One per machine, shared by every channel.
pub struct CurseforgeKey {
    store: Arc<dyn KeyStore>,
    base_url: String,
    loaded: OnceCell<()>,
    site: Mutex<Option<Arc<CurseforgeApi>>>,
    refused: AtomicBool,
}

impl CurseforgeKey {
    pub fn new(store: Arc<dyn KeyStore>) -> Self {
        Self::at(store, CURSEFORGE_API)
    }

    /// Checks keys against a CurseForge API at `base_url`, for a stand-in in tests.
    pub fn at(store: Arc<dyn KeyStore>, base_url: &str) -> Self {
        Self {
            store,
            base_url: base_url.to_owned(),
            loaded: OnceCell::new(),
            site: Mutex::new(None),
            refused: AtomicBool::new(false),
        }
    }

    /// The site that asks with the key, `None` without one or while CurseForge refuses it.
    pub async fn site(&self) -> Option<Arc<CurseforgeApi>> {
        self.ready().await;
        if self.refused.load(Ordering::Relaxed) {
            return None;
        }
        self.site
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    pub async fn status(&self) -> KeyStatus {
        self.ready().await;
        let set = self
            .site
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .is_some();
        match (set, self.refused.load(Ordering::Relaxed)) {
            (false, _) => KeyStatus::None,
            (true, true) => KeyStatus::Refused,
            (true, false) => KeyStatus::Set,
        }
    }

    /// Checks the key against CurseForge and keeps it only when CurseForge accepts it.
    pub async fn set(&self, key: &str) -> Result<KeyStatus, KeyError> {
        self.ready().await;
        let key = key.trim();
        let site = CurseforgeApi::at(&self.base_url, key)?;
        site.check().await.map_err(|error| match error {
            ContentError::KeyRefused { .. } => KeyError::Refused,
            other => KeyError::Unreachable(other),
        })?;
        let store = Arc::clone(&self.store);
        let key = key.to_owned();
        blocking(move || store.save(&key)).await?;
        *self.site.lock().unwrap_or_else(PoisonError::into_inner) = Some(Arc::new(site));
        self.refused.store(false, Ordering::Relaxed);
        log::info!("a CurseForge key was set, content is asked for directly");
        Ok(KeyStatus::Set)
    }

    pub async fn clear(&self) -> Result<KeyStatus, KeyError> {
        self.ready().await;
        let store = Arc::clone(&self.store);
        blocking(move || store.clear()).await?;
        *self.site.lock().unwrap_or_else(PoisonError::into_inner) = None;
        self.refused.store(false, Ordering::Relaxed);
        log::info!("the CurseForge key was removed, content is asked for through the app");
        Ok(KeyStatus::None)
    }

    /// CurseForge refused the key `site` asks with: the key stays stored, so the window can say so, but is not used again until it is replaced. A site whose key was replaced meanwhile says nothing about the new key.
    pub fn note_refused(&self, site: &Arc<CurseforgeApi>) {
        let held = self.site.lock().unwrap_or_else(PoisonError::into_inner);
        if held.as_ref().is_some_and(|held| Arc::ptr_eq(held, site)) {
            self.refused.store(true, Ordering::Relaxed);
        }
    }

    /// Reads the stored key once. A store that cannot be read now is asked again at the next question, so a locked keyring at the first question does not hide the key for the whole run.
    async fn ready(&self) {
        let loaded = self
            .loaded
            .get_or_try_init(|| async {
                let store = Arc::clone(&self.store);
                let key = blocking(move || store.load()).await?;
                let Some(key) = key else {
                    return Ok(());
                };
                match CurseforgeApi::at(&self.base_url, key.trim()) {
                    Ok(site) => {
                        *self.site.lock().unwrap_or_else(PoisonError::into_inner) =
                            Some(Arc::new(site));
                    }
                    Err(error) => log::warn!("the stored CurseForge key is not usable: {error}"),
                }
                Ok::<(), KeyStoreError>(())
            })
            .await;
        if let Err(error) = loaded {
            log::warn!("the CurseForge key could not be read: {error}");
        }
    }
}

async fn blocking<T: Send + 'static>(
    action: impl FnOnce() -> Result<T, KeyStoreError> + Send + 'static,
) -> Result<T, KeyStoreError> {
    tokio::task::spawn_blocking(action)
        .await
        .map_err(|error| KeyStoreError(format!("{STORE_CRASHED} ({error})").into()))?
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use crate::testing::Site;

    /// A store in memory that can be told to fail.
    #[derive(Default)]
    pub(crate) struct MemoryStore {
        pub(crate) key: Mutex<Option<String>>,
        pub(crate) failing: AtomicBool,
    }

    impl MemoryStore {
        pub(crate) fn holding(key: &str) -> Self {
            Self {
                key: Mutex::new(Some(key.to_owned())),
                failing: AtomicBool::new(false),
            }
        }

        fn check(&self) -> Result<(), KeyStoreError> {
            if self.failing.load(Ordering::Relaxed) {
                return Err(KeyStoreError("locked".into()));
            }
            Ok(())
        }
    }

    impl KeyStore for MemoryStore {
        fn load(&self) -> Result<Option<String>, KeyStoreError> {
            self.check()?;
            Ok(self.key.lock().unwrap().clone())
        }

        fn save(&self, key: &str) -> Result<(), KeyStoreError> {
            self.check()?;
            *self.key.lock().unwrap() = Some(key.to_owned());
            Ok(())
        }

        fn clear(&self) -> Result<(), KeyStoreError> {
            self.check()?;
            *self.key.lock().unwrap() = None;
            Ok(())
        }
    }

    const GAME: &str = r#"{"data":{"id":432,"name":"Minecraft"}}"#;

    #[tokio::test]
    async fn a_key_is_checked_against_curseforge_before_it_is_kept() {
        let site = Site::open().await;
        site.answer("/games/432", 403, "", "");
        let store = Arc::new(MemoryStore::default());
        let key = CurseforgeKey::at(store.clone(), &site.url());
        assert_eq!(key.status().await, KeyStatus::None);
        assert!(key.site().await.is_none());

        let refused = key.set("  $2a$10$bad  ").await.unwrap_err();
        assert!(matches!(refused, KeyError::Refused), "{refused:?}");
        assert_eq!(refused.kind(), KeyFailureKind::Refused);
        assert_eq!(
            *store.key.lock().unwrap(),
            None,
            "a refused key is not kept"
        );
        assert_eq!(key.status().await, KeyStatus::None);

        let odd = key.set("a key").await.unwrap_err();
        assert!(matches!(odd, KeyError::Malformed));
        assert_eq!(site.requests().len(), 1, "a malformed key is not sent");

        site.page("/games/432", GAME);
        assert_eq!(key.set(" $2a$10$good ").await.unwrap(), KeyStatus::Set);
        assert_eq!(store.key.lock().unwrap().as_deref(), Some("$2a$10$good"));
        assert_eq!(key.status().await, KeyStatus::Set);
        let direct = key.site().await.unwrap();
        direct.check().await.unwrap();
        let last = site.requests().pop().unwrap();
        assert!(
            last.contains("$2a$10$good"),
            "the site asks with the key that was set"
        );
        let failure = KeyFailure::from(KeyError::Refused);
        assert_eq!(failure.kind, KeyFailureKind::Refused);
        assert_eq!(serde_json::to_value(failure.kind).unwrap(), "refused");
        assert_eq!(failure.message, "CurseForge refused this key");
    }

    #[tokio::test]
    async fn a_stored_key_is_read_once_and_a_refusal_holds_it_back_until_it_is_replaced() {
        let site = Site::open().await;
        site.page("/games/432", GAME);
        let store = Arc::new(MemoryStore::holding("$2a$10$stored"));
        let key = CurseforgeKey::at(store.clone(), &site.url());

        assert_eq!(key.status().await, KeyStatus::Set);
        assert!(key.site().await.is_some());
        assert!(
            site.requests().is_empty(),
            "a stored key is trusted until CurseForge says otherwise"
        );

        let stored = key.site().await.unwrap();
        key.note_refused(&stored);
        assert_eq!(key.status().await, KeyStatus::Refused);
        assert!(key.site().await.is_none());
        assert_eq!(
            store.key.lock().unwrap().as_deref(),
            Some("$2a$10$stored"),
            "the refused key stays stored"
        );

        assert_eq!(key.set("$2a$10$fresh").await.unwrap(), KeyStatus::Set);
        assert!(key.site().await.is_some());
        key.note_refused(&stored);
        assert_eq!(
            key.status().await,
            KeyStatus::Set,
            "a refusal of the key that was replaced meanwhile says nothing about the new one"
        );
        assert_eq!(key.clear().await.unwrap(), KeyStatus::None);
        assert_eq!(*store.key.lock().unwrap(), None);
        assert!(key.site().await.is_none());
    }

    #[tokio::test]
    async fn a_store_that_cannot_be_used_leaves_no_key_and_is_reported_on_a_change() {
        let site = Site::open().await;
        site.page("/games/432", GAME);
        let store = Arc::new(MemoryStore::holding("$2a$10$stored"));
        store.failing.store(true, Ordering::Relaxed);
        let key = CurseforgeKey::at(store.clone(), &site.url());

        assert_eq!(key.status().await, KeyStatus::None);
        let error = key.set("$2a$10$fresh").await.unwrap_err();
        assert!(matches!(error, KeyError::Store(_)), "{error:?}");
        assert_eq!(error.kind(), KeyFailureKind::Store);
        assert_eq!(
            key.status().await,
            KeyStatus::None,
            "nothing is kept when the store refuses"
        );
        let error = key.clear().await.unwrap_err();
        assert!(matches!(error, KeyError::Store(_)));

        store.failing.store(false, Ordering::Relaxed);
        assert_eq!(
            key.status().await,
            KeyStatus::Set,
            "a store that could not be read at first is asked again"
        );
        assert!(key.site().await.is_some());
    }

    #[test]
    fn the_key_comes_first_then_the_app_for_a_member_then_nothing() {
        assert_eq!(
            CurseforgeAccess::of(true, KeyStatus::Set),
            CurseforgeAccess::Key
        );
        assert_eq!(
            CurseforgeAccess::of(false, KeyStatus::Set),
            CurseforgeAccess::Key
        );
        assert_eq!(
            CurseforgeAccess::of(true, KeyStatus::None),
            CurseforgeAccess::App
        );
        assert_eq!(
            CurseforgeAccess::of(true, KeyStatus::Refused),
            CurseforgeAccess::App
        );
        assert_eq!(
            CurseforgeAccess::of(false, KeyStatus::None),
            CurseforgeAccess::None
        );
        assert_eq!(
            CurseforgeAccess::of(false, KeyStatus::Refused),
            CurseforgeAccess::None
        );
        assert_eq!(
            serde_json::to_value(CurseforgeAccess::None).unwrap(),
            "none"
        );
    }

    #[tokio::test]
    async fn a_site_that_cannot_be_reached_is_told_apart_from_a_refusal() {
        let site = Site::open().await;
        site.answer("/games/432", 503, "", "");
        let key = CurseforgeKey::at(Arc::new(MemoryStore::default()), &site.url());
        let error = key.set("$2a$10$fresh").await.unwrap_err();
        assert!(matches!(error, KeyError::Unreachable(_)), "{error:?}");
        assert_eq!(error.kind(), KeyFailureKind::Unreachable);
        assert_eq!(key.status().await, KeyStatus::None);
    }
}
