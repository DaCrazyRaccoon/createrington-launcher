use std::{
    collections::HashSet,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use rusqlite::{params, Connection};

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS stars (
    key TEXT PRIMARY KEY,
    starred_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS added (
    key TEXT PRIMARY KEY,
    name TEXT NOT NULL,
    address TEXT NOT NULL,
    instance TEXT NOT NULL,
    added_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS hidden (
    key TEXT PRIMARY KEY,
    hidden_at INTEGER NOT NULL
);";
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// A server the player added in the launcher: it is never written into the game's own list.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddedServer {
    pub key: String,
    pub name: String,
    pub address: String,
    /// The ID of the instance Join starts for it.
    pub instance: String,
    pub added_at: u64,
}

/// What the player decided about servers: which ones are starred, and the ones added here. Kept in the data folder, because nothing else remembers it.
#[derive(Clone)]
pub(crate) struct Store {
    connection: Arc<Mutex<Connection>>,
}

impl Store {
    pub(crate) fn open(path: &Path) -> Result<Self, rusqlite::Error> {
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        Self::prepared(Connection::open(path)?)
    }

    #[cfg(test)]
    pub(crate) fn in_memory() -> Result<Self, rusqlite::Error> {
        Self::prepared(Connection::open_in_memory()?)
    }

    fn prepared(connection: Connection) -> Result<Self, rusqlite::Error> {
        connection.busy_timeout(BUSY_TIMEOUT)?;
        connection.execute_batch(SCHEMA)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    async fn blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Connection) -> Result<T, rusqlite::Error> + Send + 'static,
    ) -> Result<T, rusqlite::Error> {
        let connection = Arc::clone(&self.connection);
        tokio::task::spawn_blocking(move || {
            let connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
            work(&connection)
        })
        .await
        .map_err(|_| rusqlite::Error::InvalidQuery)?
    }

    pub(crate) async fn stars(&self) -> Result<HashSet<String>, rusqlite::Error> {
        self.blocking(|connection| {
            let mut query = connection.prepare("SELECT key FROM stars")?;
            let keys = query.query_map([], |row| row.get(0))?;
            keys.collect()
        })
        .await
    }

    pub(crate) async fn set_star(&self, key: &str, on: bool) -> Result<(), rusqlite::Error> {
        let key = key.to_owned();
        self.blocking(move |connection| {
            if on {
                connection.execute(
                    "INSERT OR REPLACE INTO stars (key, starred_at) VALUES (?1, ?2)",
                    params![key, now()],
                )?;
            } else {
                connection.execute("DELETE FROM stars WHERE key = ?1", params![key])?;
            }
            Ok(())
        })
        .await
    }

    /// The servers the player hid on the page: they stay in the game's list.
    pub(crate) async fn hidden(&self) -> Result<HashSet<String>, rusqlite::Error> {
        self.blocking(|connection| {
            let mut query = connection.prepare("SELECT key FROM hidden")?;
            let keys = query.query_map([], |row| row.get(0))?;
            keys.collect()
        })
        .await
    }

    pub(crate) async fn set_hidden(&self, key: &str, on: bool) -> Result<(), rusqlite::Error> {
        let key = key.to_owned();
        self.blocking(move |connection| {
            if on {
                connection.execute(
                    "INSERT OR REPLACE INTO hidden (key, hidden_at) VALUES (?1, ?2)",
                    params![key, now()],
                )?;
            } else {
                connection.execute("DELETE FROM hidden WHERE key = ?1", params![key])?;
            }
            Ok(())
        })
        .await
    }

    /// Every server added here, the earliest first.
    pub(crate) async fn added(&self) -> Result<Vec<AddedServer>, rusqlite::Error> {
        self.blocking(|connection| {
            let mut query = connection.prepare(
                "SELECT key, name, address, instance, added_at FROM added ORDER BY added_at, key",
            )?;
            let servers = query.query_map([], |row| {
                Ok(AddedServer {
                    key: row.get(0)?,
                    name: row.get(1)?,
                    address: row.get(2)?,
                    instance: row.get(3)?,
                    added_at: row.get::<_, i64>(4)?.try_into().unwrap_or_default(),
                })
            })?;
            servers.collect()
        })
        .await
    }

    pub(crate) async fn add(&self, server: AddedServer) -> Result<(), rusqlite::Error> {
        self.blocking(move |connection| {
            connection.execute(
                "INSERT OR REPLACE INTO added (key, name, address, instance, added_at) VALUES (?1, ?2, ?3, ?4, ?5)",
                params![
                    server.key,
                    server.name,
                    server.address,
                    server.instance,
                    i64::try_from(server.added_at).unwrap_or(i64::MAX)
                ],
            )?;
            Ok(())
        })
        .await
    }

    /// Forgets an added server and its star. Answers whether there was one to forget.
    pub(crate) async fn remove(&self, key: &str) -> Result<bool, rusqlite::Error> {
        let key = key.to_owned();
        self.blocking(move |connection| {
            let removed = connection.execute("DELETE FROM added WHERE key = ?1", params![key])?;
            connection.execute("DELETE FROM stars WHERE key = ?1", params![key])?;
            connection.execute("DELETE FROM hidden WHERE key = ?1", params![key])?;
            Ok(removed > 0)
        })
        .await
    }
}

pub(crate) fn now() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn added(key: &str, at: u64) -> AddedServer {
        AddedServer {
            key: key.into(),
            name: format!("Server {key}"),
            address: key.into(),
            instance: "instance-1".into(),
            added_at: at,
        }
    }

    #[tokio::test]
    async fn stars_are_kept_until_they_are_taken_away() {
        let store = Store::in_memory().unwrap();
        assert!(store.stars().await.unwrap().is_empty());
        store.set_star("a.example", true).await.unwrap();
        store.set_star("b.example", true).await.unwrap();
        store.set_star("a.example", true).await.unwrap();
        assert_eq!(
            store.stars().await.unwrap(),
            HashSet::from(["a.example".to_owned(), "b.example".to_owned()])
        );
        store.set_star("a.example", false).await.unwrap();
        store.set_star("c.example", false).await.unwrap();
        assert_eq!(
            store.stars().await.unwrap(),
            HashSet::from(["b.example".to_owned()])
        );
    }

    #[tokio::test]
    async fn added_servers_come_back_in_the_order_they_were_added() {
        let store = Store::in_memory().unwrap();
        store.add(added("b.example", 20)).await.unwrap();
        store.add(added("a.example", 10)).await.unwrap();
        let listed = store.added().await.unwrap();
        assert_eq!(
            listed
                .iter()
                .map(|server| server.key.as_str())
                .collect::<Vec<_>>(),
            ["a.example", "b.example"]
        );
        assert_eq!(listed[0], added("a.example", 10));

        store.set_star("a.example", true).await.unwrap();
        store.set_hidden("a.example", true).await.unwrap();
        store.set_hidden("b.example", true).await.unwrap();
        assert_eq!(store.hidden().await.unwrap().len(), 2);
        assert!(store.remove("a.example").await.unwrap());
        assert!(!store.remove("a.example").await.unwrap());
        assert_eq!(store.added().await.unwrap().len(), 1);
        assert!(store.stars().await.unwrap().is_empty());
        assert_eq!(
            store.hidden().await.unwrap(),
            HashSet::from(["b.example".to_owned()])
        );
        store.set_hidden("b.example", false).await.unwrap();
        assert!(store.hidden().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn the_store_is_made_in_a_folder_that_does_not_exist_yet() {
        let dir =
            std::env::temp_dir().join(format!("launcher-servers-store-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = Store::open(&dir.join("data").join("servers.sqlite")).unwrap();
        store.set_star("a.example", true).await.unwrap();
        drop(store);
        let again = Store::open(&dir.join("data").join("servers.sqlite")).unwrap();
        assert_eq!(again.stars().await.unwrap().len(), 1);
    }
}
