use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use launcher_api::{PackFile, Project, ProjectSource};
use rusqlite::{params, Connection, OptionalExtension};

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS projects (
    source TEXT NOT NULL,
    id TEXT NOT NULL,
    slug TEXT NOT NULL,
    kind TEXT NOT NULL,
    name TEXT NOT NULL,
    summary TEXT,
    author TEXT,
    icon_url TEXT,
    url TEXT NOT NULL,
    seen_at INTEGER NOT NULL,
    PRIMARY KEY (source, id)
)";
const REMEMBER: &str = "INSERT OR REPLACE INTO projects
    (source, id, slug, kind, name, summary, author, icon_url, url, seen_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)";
const LOOKUP: &str = "SELECT source, id, slug, kind, name, summary, author, icon_url, url, seen_at
    FROM projects WHERE source = ?1 AND id = ?2";

/// Why the cache could not answer. Nothing depends on the cache, so callers log and carry on.
#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    #[error("the project cache failed")]
    Sqlite(#[from] rusqlite::Error),
    #[error("the project cache stopped answering")]
    Stopped,
}

/// A project as the cache holds it, with when the app last confirmed it, in seconds since 1970.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedProject {
    pub project: Project,
    pub seen_at: u64,
}

/// What the app said about projects, kept across starts so the Contents page can name a file without waiting for an answer. Everything in it can be asked for again, so a damaged cache is thrown away and made anew.
#[derive(Clone)]
pub struct ProjectCache {
    connection: Arc<Mutex<Connection>>,
}

impl ProjectCache {
    /// Opens the cache at `path`, making it when it is missing. A file that cannot be opened is deleted and made again; when that fails too, the cache lives in memory for this run.
    pub fn open(path: &Path) -> Result<Self, CacheError> {
        let first = Self::open_file(path);
        let Err(error) = first else {
            return first;
        };
        log::warn!(
            "the project cache {} could not be opened and is made again: {error}",
            path.display()
        );
        if let Err(error) = std::fs::remove_file(path) {
            log::warn!("the project cache could not be deleted: {error}");
        }
        match Self::open_file(path) {
            Ok(cache) => Ok(cache),
            Err(error) => {
                log::warn!("the project cache lives in memory for this run: {error}");
                Self::in_memory()
            }
        }
    }

    /// A cache that forgets everything when the launcher closes.
    pub fn in_memory() -> Result<Self, CacheError> {
        Self::prepared(Connection::open_in_memory()?)
    }

    fn open_file(path: &Path) -> Result<Self, CacheError> {
        Self::prepared(Connection::open(path)?)
    }

    fn prepared(connection: Connection) -> Result<Self, CacheError> {
        connection.busy_timeout(BUSY_TIMEOUT)?;
        connection.execute_batch(SCHEMA)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    /// Keeps what the app just said about these projects, in place of what it said before.
    pub async fn remember(&self, projects: Vec<Project>) -> Result<(), CacheError> {
        if projects.is_empty() {
            return Ok(());
        }
        let seen_at = now();
        self.blocking(move |connection| {
            let transaction = connection.transaction()?;
            {
                let mut remember = transaction.prepare(REMEMBER)?;
                for project in &projects {
                    remember.execute(params![
                        project.source.name(),
                        project.id,
                        project.slug,
                        project.kind,
                        project.name,
                        project.summary,
                        project.author,
                        project.icon_url,
                        project.url,
                        seen_at,
                    ])?;
                }
            }
            transaction.commit()
        })
        .await
    }

    /// Keeps the projects the app named in an answer about pack files. A cache that fails is logged, nothing else depends on it.
    pub async fn remember_files(&self, files: &[PackFile]) {
        let projects: Vec<Project> = files
            .iter()
            .filter_map(|file| file.project.clone())
            .collect();
        if let Err(error) = self.remember(projects).await {
            log::warn!("the project cache did not keep the app's answer: {error}");
        }
    }

    /// What the cache holds about these projects. A project it does not hold is left out.
    pub async fn lookup(
        &self,
        keys: Vec<(ProjectSource, String)>,
    ) -> Result<Vec<CachedProject>, CacheError> {
        if keys.is_empty() {
            return Ok(Vec::new());
        }
        self.blocking(move |connection| {
            let mut lookup = connection.prepare(LOOKUP)?;
            let mut found = Vec::new();
            for (source, id) in &keys {
                let cached = lookup
                    .query_row(params![source.name(), id], |row| {
                        let source: String = row.get(0)?;
                        let seen_at: i64 = row.get(9)?;
                        Ok(CachedProject {
                            project: Project {
                                source: source_named(source),
                                id: row.get(1)?,
                                slug: row.get(2)?,
                                kind: row.get(3)?,
                                name: row.get(4)?,
                                summary: row.get(5)?,
                                author: row.get(6)?,
                                icon_url: row.get(7)?,
                                url: row.get(8)?,
                            },
                            seen_at: u64::try_from(seen_at).unwrap_or_default(),
                        })
                    })
                    .optional()?;
                found.extend(cached);
            }
            Ok(found)
        })
        .await
    }

    #[cfg(test)]
    pub(crate) async fn backdate(&self, seconds: u64) {
        let seconds = i64::try_from(seconds).unwrap_or(i64::MAX);
        self.blocking(move |connection| {
            connection.execute(
                "UPDATE projects SET seen_at = seen_at - ?1",
                params![seconds],
            )?;
            Ok(())
        })
        .await
        .unwrap();
    }

    async fn blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Connection) -> rusqlite::Result<T> + Send + 'static,
    ) -> Result<T, CacheError> {
        let connection = Arc::clone(&self.connection);
        let done = tokio::task::spawn_blocking(move || {
            let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
            work(&mut connection)
        })
        .await
        .map_err(|_| CacheError::Stopped)?;
        Ok(done?)
    }
}

fn source_named(name: String) -> ProjectSource {
    match name.as_str() {
        "curseforge" => ProjectSource::Curseforge,
        "modrinth" => ProjectSource::Modrinth,
        _ => ProjectSource::Other(name),
    }
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::scratch_dir;

    fn create() -> Project {
        Project {
            source: ProjectSource::Curseforge,
            id: "328085".into(),
            slug: "create".into(),
            kind: "mod".into(),
            name: "Create".into(),
            summary: Some("Building Tools and Aesthetic Technology".into()),
            author: Some("simibubi".into()),
            icon_url: Some("https://media.forgecdn.net/avatars/create.png".into()),
            url: "https://www.curseforge.com/minecraft/mc-mods/create".into(),
        }
    }

    fn sodium() -> Project {
        Project {
            source: ProjectSource::Modrinth,
            id: "AANobbMI".into(),
            slug: "sodium".into(),
            kind: "mod".into(),
            name: "Sodium".into(),
            summary: None,
            author: None,
            icon_url: None,
            url: "https://modrinth.com/mod/sodium".into(),
        }
    }

    fn key(project: &Project) -> (ProjectSource, String) {
        (project.source.clone(), project.id.clone())
    }

    #[tokio::test]
    async fn projects_are_kept_and_found_by_source_and_id() {
        let cache = ProjectCache::in_memory().unwrap();
        cache.remember(vec![create(), sodium()]).await.unwrap();

        let found = cache
            .lookup(vec![
                key(&sodium()),
                (ProjectSource::Curseforge, "1".into()),
                key(&create()),
            ])
            .await
            .unwrap();

        let mut projects: Vec<_> = found.iter().map(|cached| cached.project.clone()).collect();
        projects.sort_by(|one, other| one.name.cmp(&other.name));
        assert_eq!(projects, [create(), sodium()]);
        assert!(found.iter().all(|cached| cached.seen_at > 1_700_000_000));
        assert!(cache.lookup(Vec::new()).await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn what_the_app_says_later_replaces_what_it_said_before() {
        let cache = ProjectCache::in_memory().unwrap();
        cache.remember(vec![create()]).await.unwrap();
        let renamed = Project {
            name: "Create: Rails".into(),
            icon_url: None,
            ..create()
        };

        cache.remember(vec![renamed.clone()]).await.unwrap();

        let found = cache.lookup(vec![key(&create())]).await.unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].project, renamed);
        let other = Project {
            source: ProjectSource::Other("gitea".into()),
            ..create()
        };
        cache.remember(vec![other.clone()]).await.unwrap();
        let found = cache.lookup(vec![key(&other)]).await.unwrap();
        assert_eq!(found[0].project.source, other.source);
    }

    #[tokio::test]
    async fn cache_survives_the_launcher_and_a_damaged_one_is_made_again() {
        let dir = scratch_dir("cache-file");
        let path = dir.join("cache-dev.sqlite");
        {
            let cache = ProjectCache::open(&path).unwrap();
            cache.remember(vec![create()]).await.unwrap();
        }
        let reopened = ProjectCache::open(&path).unwrap();
        let found = reopened.lookup(vec![key(&create())]).await.unwrap();
        assert_eq!(found[0].project, create());
        drop(reopened);

        std::fs::write(&path, b"not a database at all, just text").unwrap();
        let remade = ProjectCache::open(&path).unwrap();
        assert!(remade
            .lookup(vec![key(&create())])
            .await
            .unwrap()
            .is_empty());
        remade.remember(vec![sodium()]).await.unwrap();
        assert_eq!(
            remade.lookup(vec![key(&sodium())]).await.unwrap()[0].project,
            sodium()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }
}
