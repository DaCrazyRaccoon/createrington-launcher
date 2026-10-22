use std::{
    collections::HashMap,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use launcher_install::sqlite::open_or_recreate;
use rusqlite::{params, Connection, OptionalExtension};

use crate::{motd::StyledText, ping::SampledPlayer, store::now};

const SCHEMA_VERSION: i64 = 2;
const RESET: &str = "DROP TABLE IF EXISTS statuses; DROP TABLE IF EXISTS skins;";
const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS statuses (
    key TEXT PRIMARY KEY,
    online INTEGER NOT NULL,
    players_online INTEGER NOT NULL,
    players_max INTEGER NOT NULL,
    sample TEXT NOT NULL,
    favicon TEXT,
    motd TEXT NOT NULL,
    checked_at INTEGER NOT NULL
);
CREATE TABLE IF NOT EXISTS skins (
    uuid TEXT PRIMARY KEY,
    skin_url TEXT,
    fetched_at INTEGER NOT NULL
);";
const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
const STATUSES_KEPT_FOR: Duration = Duration::from_secs(60 * 60 * 24 * 60);
const SKINS_KEPT_FOR: Duration = Duration::from_secs(60 * 60 * 24);

/// The last answer a server gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CachedStatus {
    pub online: bool,
    pub players_online: u32,
    pub players_max: u32,
    pub sample: Vec<SampledPlayer>,
    pub favicon: Option<String>,
    pub motd: Vec<Vec<StyledText>>,
    pub checked_at: u64,
}

/// The icon and the message the cache keeps for a server after an answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Kept {
    pub favicon: Option<String>,
    pub motd: Vec<Vec<StyledText>>,
}

/// What servers and players last said, so the page can draw them before asking again. Kept in the cache folder: it can go at any time.
#[derive(Clone)]
pub(crate) struct Cache {
    connection: Arc<Mutex<Connection>>,
}

impl Cache {
    /// Opens the cache at `path`, making it when it is missing. Only a file that is no database, or a damaged one, is set aside and made again. A file that cannot be opened for any other reason, a busy one for instance, is left as it is: the cache then lives in memory for this run.
    pub(crate) fn open(path: &Path) -> Result<Self, rusqlite::Error> {
        Self::open_within(path, BUSY_TIMEOUT)
    }

    fn open_within(path: &Path, wait: Duration) -> Result<Self, rusqlite::Error> {
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        open_or_recreate(
            path,
            "server cache",
            |path| Self::open_file(path, wait),
            Self::in_memory,
        )
    }

    pub(crate) fn in_memory() -> Result<Self, rusqlite::Error> {
        Self::prepared(Connection::open_in_memory()?, BUSY_TIMEOUT)
    }

    fn open_file(path: &Path, wait: Duration) -> Result<Self, rusqlite::Error> {
        Self::prepared(Connection::open(path)?, wait)
    }

    fn prepared(connection: Connection, wait: Duration) -> Result<Self, rusqlite::Error> {
        connection.busy_timeout(wait)?;
        let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version != SCHEMA_VERSION {
            if version != 0 {
                log::info!(
                    "the server cache is version {version}, it is emptied for version {SCHEMA_VERSION}"
                );
            }
            connection.execute_batch(RESET)?;
            connection.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}"))?;
        }
        connection.execute_batch(SCHEMA)?;
        let kept_since = |kept_for: Duration| {
            now().saturating_sub(i64::try_from(kept_for.as_secs()).unwrap_or(i64::MAX))
        };
        connection.execute(
            "DELETE FROM statuses WHERE checked_at < ?1",
            params![kept_since(STATUSES_KEPT_FOR)],
        )?;
        connection.execute(
            "DELETE FROM skins WHERE fetched_at < ?1",
            params![kept_since(SKINS_KEPT_FOR)],
        )?;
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

    /// The last answers of every server that gave one.
    pub(crate) async fn statuses(&self) -> Result<HashMap<String, CachedStatus>, rusqlite::Error> {
        self.blocking(|connection| {
            let mut query = connection.prepare(
                "SELECT key, online, players_online, players_max, sample, favicon, motd, checked_at FROM statuses",
            )?;
            let rows = query.query_map([], |row| {
                let sample: String = row.get(4)?;
                let motd: String = row.get(6)?;
                Ok((
                    row.get::<_, String>(0)?,
                    CachedStatus {
                        online: row.get::<_, i64>(1)? != 0,
                        players_online: row.get::<_, i64>(2)?.try_into().unwrap_or_default(),
                        players_max: row.get::<_, i64>(3)?.try_into().unwrap_or_default(),
                        sample: read_sample(&sample),
                        favicon: row.get(5)?,
                        motd: serde_json::from_str(&motd).unwrap_or_default(),
                        checked_at: row.get::<_, i64>(7)?.try_into().unwrap_or_default(),
                    },
                ))
            })?;
            rows.collect()
        })
        .await
    }

    /// Keeps what a server just answered, and says which icon and message it keeps for it: a server that did not answer keeps the ones it showed before.
    pub(crate) async fn remember_status(
        &self,
        key: &str,
        status: CachedStatus,
    ) -> Result<Kept, rusqlite::Error> {
        let key = key.to_owned();
        self.blocking(move |connection| {
            let before = connection
                .query_row(
                    "SELECT favicon, motd FROM statuses WHERE key = ?1",
                    params![key],
                    |row| Ok((row.get::<_, Option<String>>(0)?, row.get::<_, String>(1)?)),
                )
                .optional()?;
            let favicon = status
                .favicon
                .or_else(|| before.as_ref().and_then(|(favicon, _)| favicon.clone()));
            let motd = if status.online {
                serde_json::to_string(&status.motd).unwrap_or_else(|_| "[]".to_owned())
            } else {
                before.map_or_else(|| "[]".to_owned(), |(_, motd)| motd)
            };
            connection.execute(
                "INSERT OR REPLACE INTO statuses (key, online, players_online, players_max, sample, favicon, motd, checked_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    key,
                    i64::from(status.online),
                    i64::from(status.players_online),
                    i64::from(status.players_max),
                    write_sample(&status.sample),
                    favicon,
                    motd,
                    i64::try_from(status.checked_at).unwrap_or(i64::MAX)
                ],
            )?;
            Ok(Kept {
                favicon,
                motd: serde_json::from_str(&motd).unwrap_or_default(),
            })
        })
        .await
    }

    /// The skins looked up within the last day, by player: `None` for a player without a skin or one the session server does not know.
    pub(crate) async fn skins(
        &self,
        uuids: Vec<String>,
    ) -> Result<HashMap<String, Option<String>>, rusqlite::Error> {
        self.blocking(move |connection| {
            let since =
                now().saturating_sub(i64::try_from(SKINS_KEPT_FOR.as_secs()).unwrap_or(i64::MAX));
            let mut query = connection
                .prepare("SELECT skin_url FROM skins WHERE uuid = ?1 AND fetched_at >= ?2")?;
            let mut found = HashMap::new();
            for uuid in uuids {
                let skin = query
                    .query_row(params![uuid, since], |row| row.get::<_, Option<String>>(0))
                    .optional()?;
                if let Some(skin) = skin {
                    found.insert(uuid, skin);
                }
            }
            Ok(found)
        })
        .await
    }

    pub(crate) async fn remember_skin(
        &self,
        uuid: &str,
        skin_url: Option<String>,
    ) -> Result<(), rusqlite::Error> {
        let uuid = uuid.to_owned();
        self.blocking(move |connection| {
            connection.execute(
                "INSERT OR REPLACE INTO skins (uuid, skin_url, fetched_at) VALUES (?1, ?2, ?3)",
                params![uuid, skin_url, now()],
            )?;
            Ok(())
        })
        .await
    }
}

fn write_sample(sample: &[SampledPlayer]) -> String {
    let players: Vec<_> = sample
        .iter()
        .map(|player| serde_json::json!({"name": player.name, "uuid": player.uuid}))
        .collect();
    serde_json::Value::Array(players).to_string()
}

fn read_sample(text: &str) -> Vec<SampledPlayer> {
    let Ok(serde_json::Value::Array(players)) = serde_json::from_str(text) else {
        return Vec::new();
    };
    players
        .iter()
        .filter_map(|player| {
            Some(SampledPlayer {
                name: player.get("name")?.as_str()?.to_owned(),
                uuid: player.get("uuid")?.as_str()?.to_owned(),
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(online: bool, favicon: Option<&str>) -> CachedStatus {
        CachedStatus {
            online,
            players_online: 3,
            players_max: 40,
            sample: vec![SampledPlayer {
                name: "matej".into(),
                uuid: "069a79f444e94726a5befca90e38aaf5".into(),
            }],
            favicon: favicon.map(str::to_owned),
            motd: vec![vec![StyledText {
                text: "Welcome".into(),
                color: Some("#ffaa00".into()),
                bold: true,
                ..StyledText::default()
            }]],
            checked_at: 1_700_000_000,
        }
    }

    #[tokio::test]
    async fn file_that_is_no_cache_is_set_aside_and_made_again() {
        let dir = std::env::temp_dir().join(format!(
            "launcher-servers-cache-damaged-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("servers.sqlite");
        std::fs::write(&path, b"this is not a database").unwrap();

        let remade = Cache::open(&path).unwrap();
        assert!(remade.statuses().await.unwrap().is_empty());
        remade
            .remember_status(
                "a.example",
                CachedStatus {
                    checked_at: u64::try_from(now()).unwrap(),
                    ..status(true, None)
                },
            )
            .await
            .unwrap();
        drop(remade);

        let aside = dir.join("servers.sqlite.damaged");
        assert_eq!(std::fs::read(aside).unwrap(), b"this is not a database");
        let reopened = Cache::open(&path).unwrap();
        assert!(reopened.statuses().await.unwrap().contains_key("a.example"));
        drop(reopened);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn cache_that_cannot_be_opened_right_now_is_left_as_it_is() {
        let dir = std::env::temp_dir().join(format!(
            "launcher-servers-cache-busy-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("servers.sqlite");
        let fresh = |online: bool| CachedStatus {
            checked_at: u64::try_from(now()).unwrap(),
            ..status(online, None)
        };
        {
            let cache = Cache::open(&path).unwrap();
            cache
                .remember_status("a.example", fresh(true))
                .await
                .unwrap();
        }
        let holder = Connection::open(&path).unwrap();
        holder.execute_batch("BEGIN EXCLUSIVE").unwrap();

        let opened = Cache::open_within(&path, Duration::from_millis(50)).unwrap();

        assert!(opened.statuses().await.unwrap().is_empty());
        opened
            .remember_status("b.example", fresh(false))
            .await
            .unwrap();
        assert!(opened.statuses().await.unwrap().contains_key("b.example"));
        drop(opened);
        holder.execute_batch("ROLLBACK").unwrap();
        drop(holder);
        assert!(!dir.join("servers.sqlite.damaged").exists());
        let reopened = Cache::open(&path).unwrap();
        let kept = reopened.statuses().await.unwrap();
        assert!(kept.contains_key("a.example"));
        assert!(!kept.contains_key("b.example"));
        drop(reopened);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn an_unanswered_check_keeps_the_message_of_the_day() {
        let cache = Cache::in_memory().unwrap();
        let first = cache
            .remember_status("a.example", status(true, None))
            .await
            .unwrap();
        assert_eq!(first.motd, status(true, None).motd);
        let again = cache
            .remember_status(
                "a.example",
                CachedStatus {
                    motd: Vec::new(),
                    ..status(false, None)
                },
            )
            .await
            .unwrap();
        assert_eq!(again.motd, status(true, None).motd);
        let kept = cache.statuses().await.unwrap();
        assert_eq!(kept["a.example"].motd, status(true, None).motd);
        assert!(!kept["a.example"].online);
    }

    #[tokio::test]
    async fn a_status_is_kept_whole_and_an_unanswered_check_keeps_the_icon() {
        let cache = Cache::in_memory().unwrap();
        assert!(cache.statuses().await.unwrap().is_empty());

        cache
            .remember_status(
                "a.example",
                status(true, Some("data:image/png;base64,aWNvbg==")),
            )
            .await
            .unwrap();
        let kept = cache.statuses().await.unwrap();
        assert_eq!(
            kept["a.example"],
            status(true, Some("data:image/png;base64,aWNvbg=="))
        );

        let again = cache
            .remember_status("a.example", status(false, None))
            .await
            .unwrap();
        assert_eq!(
            again.favicon.as_deref(),
            Some("data:image/png;base64,aWNvbg==")
        );
        let kept = cache.statuses().await.unwrap();
        assert_eq!(
            kept["a.example"],
            status(false, Some("data:image/png;base64,aWNvbg=="))
        );
    }

    #[tokio::test]
    async fn skins_are_answered_for_the_players_that_were_looked_up() {
        let cache = Cache::in_memory().unwrap();
        cache
            .remember_skin(
                "aaaa",
                Some("https://textures.minecraft.net/texture/a".into()),
            )
            .await
            .unwrap();
        cache.remember_skin("bbbb", None).await.unwrap();
        let skins = cache
            .skins(vec!["aaaa".into(), "bbbb".into(), "cccc".into()])
            .await
            .unwrap();
        assert_eq!(
            skins,
            HashMap::from([
                (
                    "aaaa".to_owned(),
                    Some("https://textures.minecraft.net/texture/a".to_owned())
                ),
                ("bbbb".to_owned(), None),
            ])
        );
    }

    #[test]
    fn a_sample_that_cannot_be_read_is_empty() {
        assert_eq!(read_sample("nonsense"), []);
        assert_eq!(read_sample(r#"[{"name": 1}]"#), []);
        let written = write_sample(&status(true, None).sample);
        assert_eq!(read_sample(&written), status(true, None).sample);
    }
}
