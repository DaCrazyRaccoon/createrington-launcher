use std::{collections::HashSet, path::Path};

use launcher_install::sqlite::{now, Db, DbError};
use rusqlite::{params, Connection};

const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS stars (
    key TEXT PRIMARY KEY,
    starred_at INTEGER NOT NULL
);";
const WHAT: &str = "list of starred servers";

/// What the player decided about servers: which ones are starred. Kept in the data folder, because nothing else remembers it.
#[derive(Clone)]
pub(crate) struct Store {
    db: Db,
}

impl Store {
    /// Opens the store at `path`, making it when it is missing. A file that cannot be opened, a damaged one too, is left alone, and the stars live in memory for this run.
    pub(crate) fn open(path: &Path) -> Result<Self, DbError> {
        Ok(Self {
            db: Db::open_kept(path, WHAT, prepare)?,
        })
    }

    #[cfg(test)]
    pub(crate) fn in_memory() -> Result<Self, DbError> {
        Ok(Self {
            db: Db::in_memory(prepare)?,
        })
    }

    pub(crate) async fn stars(&self) -> Result<HashSet<String>, DbError> {
        self.db
            .blocking(|connection| {
                let mut query = connection.prepare("SELECT key FROM stars")?;
                let keys = query.query_map([], |row| row.get(0))?;
                keys.collect()
            })
            .await
    }

    pub(crate) async fn set_star(&self, key: &str, on: bool) -> Result<(), DbError> {
        let key = key.to_owned();
        self.db
            .blocking(move |connection| {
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

fn prepare(connection: &mut Connection) -> Result<(), DbError> {
    Ok(connection.execute_batch(SCHEMA)?)
}

#[cfg(test)]
mod tests {
    use launcher_testing::Scratch;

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
        let dir = Scratch::new("servers-store");
        let store = Store::open(&dir.join("data").join("servers.sqlite")).unwrap();
        store.set_star("a.example", true).await.unwrap();
        drop(store);
        let again = Store::open(&dir.join("data").join("servers.sqlite")).unwrap();
        assert_eq!(again.stars().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_file_that_is_no_store_is_left_alone_and_the_stars_live_in_memory() {
        let dir = Scratch::new("servers-badstore");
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
