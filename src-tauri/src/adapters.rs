use std::{future::Future, io, path::Path, pin::Pin};

use launcher_api::AppSession;
use launcher_auth::{Auth, KeyringStore, TokenStore};
use launcher_content::{KeyStore, KeyStoreError};
use tauri::{AppHandle, Manager};

pub(crate) struct ManagedSession(pub AppHandle);

impl AppSession for ManagedSession {
    fn bearer(&self) -> Pin<Box<dyn Future<Output = Option<String>> + Send + '_>> {
        Box::pin(async move { self.0.state::<Auth>().bearer().await })
    }

    fn refused<'a>(&'a self, bearer: &'a str) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
        Box::pin(async move { self.0.state::<Auth>().refused(bearer).await })
    }
}

pub(crate) struct Keyring(pub KeyringStore);

impl KeyStore for Keyring {
    fn load(&self) -> Result<Option<String>, KeyStoreError> {
        self.0
            .load()
            .map_err(|error| KeyStoreError(Box::new(error)))
    }

    fn save(&self, key: &str) -> Result<(), KeyStoreError> {
        self.0
            .save(key)
            .map_err(|error| KeyStoreError(Box::new(error)))
    }

    fn clear(&self) -> Result<(), KeyStoreError> {
        self.0
            .clear()
            .map_err(|error| KeyStoreError(Box::new(error)))
    }
}

pub(crate) fn recycle(path: &Path) -> io::Result<()> {
    trash::delete(path).map_err(io::Error::other)
}
