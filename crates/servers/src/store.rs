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
);";
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

/// What the player decided about servers: which ones are starred. Kept in the data folder, because nothing else remembers it.
#[derive(Clone)]
pub(crate) struct Store {
    connection: Arc<Mutex<Connection>>,
}

impl Store {
    /// Opens the store at `path`, making it when it is missing. A file that cannot be opened is left alone, and the stars live in memory for this run.
    pub(crate) fn open(path: &Path) -> Result<Self, rusqlite::Error> {
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        match Connection::open(path).and_then(Self::prepared) {
            Ok(store) => Ok(store),
            Err(error) => {
                log::warn!(
                    "the stars at {} could not be opened and are kept in memory for this run: {error}",
                    path.display()
                );
                Self::in_memory()
            }
        }
    }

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

    #[tokio::test]
    async fn a_file_that_is_no_store_is_left_alone_and_the_stars_live_in_memory() {
        let dir =
            std::env::temp_dir().join(format!("launcher-servers-badstore-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("servers.sqlite");
        std::fs::write(&path, "this is not a database, and long enough to say so").unwrap();
        let store = Store::open(&path).unwrap();
        assert!(store.stars().await.unwrap().is_empty());
        store.set_star("a.example", true).await.unwrap();
        assert_eq!(store.stars().await.unwrap().len(), 1);
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            "this is not a database, and long enough to say so"
        );
    }
}
