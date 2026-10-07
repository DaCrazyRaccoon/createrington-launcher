use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use launcher_api::{ContentKind, PackFiles, Project, ProjectSource};
use rusqlite::{params, Connection, OptionalExtension};

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
/// The shape of the tables. A file with another number is emptied and made again: everything in it can be asked for again.
const SCHEMA_VERSION: i64 = 1;
const RESET: &str = "DROP TABLE IF EXISTS projects; DROP TABLE IF EXISTS pack_files;";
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
);
CREATE TABLE IF NOT EXISTS pack_files (
    file_id INTEGER PRIMARY KEY,
    source TEXT,
    project_id TEXT,
    seen_at INTEGER NOT NULL
);";
const REMEMBER: &str = "INSERT OR REPLACE INTO projects
    (source, id, slug, kind, name, summary, author, icon_url, url, seen_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)";
const REMEMBER_FILE: &str =
    "INSERT OR REPLACE INTO pack_files (file_id, source, project_id, seen_at)
    VALUES (?1, ?2, ?3, ?4)";
const LOOKUP: &str = "SELECT source, id, slug, kind, name, summary, author, icon_url, url, seen_at
    FROM projects WHERE source = ?1 AND id = ?2";
const LOOKUP_FILE: &str = "SELECT source, project_id, seen_at FROM pack_files WHERE file_id = ?1";
const SIDE_FILES: [&str; 3] = ["-journal", "-wal", "-shm"];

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

/// What the app last said about one pack file: the project it belongs to, or `None` when the app knows no project for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedFile {
    pub file_id: u64,
    pub project: Option<(ProjectSource, String)>,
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
        for ending in SIDE_FILES {
            let mut side = path.as_os_str().to_owned();
            side.push(ending);
            let _ = std::fs::remove_file(side);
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
        let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version != SCHEMA_VERSION {
            if version != 0 {
                log::info!("the project cache is version {version}, it is emptied for version {SCHEMA_VERSION}");
            }
            connection.execute_batch(RESET)?;
            connection.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}"))?;
        }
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
                        project.kind.name(),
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

    /// Keeps an answer of the app about pack files: the projects it named, and for every file asked about which project it belongs to, or that the app knows none, so the file is not asked about again for a while. A cache that fails is logged, nothing else depends on it.
    pub async fn remember_files(&self, answer: &PackFiles) {
        let projects: Vec<Project> = answer
            .files
            .iter()
            .filter_map(|file| file.project.clone())
            .collect();
        let mut files: Vec<(u64, Option<(ProjectSource, String)>)> = answer
            .files
            .iter()
            .map(|file| {
                let project = file
                    .project
                    .as_ref()
                    .map(|project| (project.source.clone(), project.id.clone()));
                (file.file_id, project)
            })
            .collect();
        files.extend(answer.unresolved_file_ids.iter().map(|id| (*id, None)));
        let seen_at = now();
        let kept = self
            .blocking(move |connection| {
                let transaction = connection.transaction()?;
                {
                    let mut remember = transaction.prepare(REMEMBER)?;
                    for project in &projects {
                        remember.execute(params![
                            project.source.name(),
                            project.id,
                            project.slug,
                            project.kind.name(),
                            project.name,
                            project.summary,
                            project.author,
                            project.icon_url,
                            project.url,
                            seen_at,
                        ])?;
                    }
                    let mut remember_file = transaction.prepare(REMEMBER_FILE)?;
                    for (file_id, project) in &files {
                        let (source, id) = match project {
                            Some((source, id)) => {
                                (Some(source.name().to_owned()), Some(id.clone()))
                            }
                            None => (None, None),
                        };
                        remember_file.execute(params![
                            i64::try_from(*file_id).unwrap_or(i64::MAX),
                            source,
                            id,
                            seen_at
                        ])?;
                    }
                }
                transaction.commit()
            })
            .await;
        if let Err(error) = kept {
            log::warn!("the project cache did not keep the app's answer: {error}");
        }
    }

    /// What the app last said about these pack files. A file it was never asked about is left out.
    pub async fn lookup_files(&self, file_ids: Vec<u64>) -> Result<Vec<CachedFile>, CacheError> {
        if file_ids.is_empty() {
            return Ok(Vec::new());
        }
        self.blocking(move |connection| {
            let mut lookup = connection.prepare(LOOKUP_FILE)?;
            let mut found = Vec::new();
            for file_id in file_ids {
                let row = lookup
                    .query_row(params![i64::try_from(file_id).unwrap_or(i64::MAX)], |row| {
                        let source: Option<String> = row.get(0)?;
                        let id: Option<String> = row.get(1)?;
                        let seen_at: i64 = row.get(2)?;
                        Ok(CachedFile {
                            file_id,
                            project: source
                                .zip(id)
                                .map(|(source, id)| (source_named(source), id)),
                            seen_at: u64::try_from(seen_at).unwrap_or_default(),
                        })
                    })
                    .optional()?;
                found.extend(row);
            }
            Ok(found)
        })
        .await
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
                        let kind: String = row.get(3)?;
                        let seen_at: i64 = row.get(9)?;
                        Ok(CachedProject {
                            project: Project {
                                source: source_named(source),
                                id: row.get(1)?,
                                slug: row.get(2)?,
                                kind: ContentKind::named(&kind),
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
            connection.execute(
                "UPDATE pack_files SET seen_at = seen_at - ?1",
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
            kind: ContentKind::Mod,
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
            kind: ContentKind::Mod,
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

    #[tokio::test]
    async fn cache_of_another_version_is_emptied_and_kept_working() {
        let dir = scratch_dir("cache-version");
        let path = dir.join("cache-dev.sqlite");
        {
            let cache = ProjectCache::open(&path).unwrap();
            cache.remember(vec![create()]).await.unwrap();
        }
        {
            let connection = Connection::open(&path).unwrap();
            connection
                .execute_batch(
                    "ALTER TABLE projects ADD COLUMN extra TEXT; PRAGMA user_version = 99",
                )
                .unwrap();
        }

        let reopened = ProjectCache::open(&path).unwrap();

        assert!(reopened
            .lookup(vec![key(&create())])
            .await
            .unwrap()
            .is_empty());
        reopened.remember(vec![create()]).await.unwrap();
        assert_eq!(
            reopened.lookup(vec![key(&create())]).await.unwrap()[0].project,
            create()
        );
        let connection = Connection::open(&path).unwrap();
        let version: i64 = connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!(version, SCHEMA_VERSION);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn what_the_app_said_about_each_pack_file_is_kept_with_or_without_a_project() {
        let cache = ProjectCache::in_memory().unwrap();
        let file = |file_id, project: Option<Project>| launcher_api::PackFile {
            project_id: 1,
            file_id,
            file_name: "x.jar".into(),
            size: 1,
            sha1: String::new(),
            folder: launcher_api::PackFolder::Mods,
            source: None,
            url: None,
            page_url: None,
            project,
        };
        let answer = PackFiles {
            files: vec![
                file(11, Some(create())),
                file(12, None),
                file(13, Some(sodium())),
            ],
            unresolved_file_ids: vec![14],
        };

        cache.remember_files(&answer).await;

        let mut files = cache.lookup_files(vec![11, 12, 13, 14, 15]).await.unwrap();
        files.sort_by_key(|file| file.file_id);
        let summary: Vec<_> = files
            .iter()
            .map(|file| (file.file_id, file.project.clone()))
            .collect();
        assert_eq!(
            summary,
            [
                (11, Some(key(&create()))),
                (12, None),
                (13, Some(key(&sodium()))),
                (14, None),
            ]
        );
        assert!(files.iter().all(|file| file.seen_at > 1_700_000_000));
        assert_eq!(
            cache.lookup(vec![key(&sodium())]).await.unwrap()[0].project,
            sodium()
        );
        cache.backdate(100).await;
        let aged = cache.lookup_files(vec![11]).await.unwrap();
        assert!(aged[0].seen_at <= files[0].seen_at - 100);
    }
}
