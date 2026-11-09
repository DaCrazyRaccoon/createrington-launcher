use std::{
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use launcher_api::{
    ContentDependency, ContentFile, ContentKind, PackFiles, Project, ProjectSource,
};
use launcher_content::{InstalledContent, NewestFile};
use rusqlite::{params, Connection, OptionalExtension};

use crate::sqlite::{open_or_recreate, SqliteError};

mod files;

pub use files::CachedInspection;
pub(crate) use files::{CachedHashes, CachedIdentity, IdentityAnswer};
use files::{SWEEP_HASHES, SWEEP_IDENTITIES, SWEEP_INSPECTIONS};

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
/// How long a file's reading is kept after the last listing that held it: an instance that is gone leaves nothing behind for longer.
const INSPECTIONS_KEPT_FOR: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// The shape of the tables. A file with another number is emptied and made again: everything in it can be asked for again.
const SCHEMA_VERSION: i64 = 5;
const RESET: &str = "DROP TABLE IF EXISTS projects; DROP TABLE IF EXISTS pack_files; DROP TABLE IF EXISTS dependencies; DROP TABLE IF EXISTS updates; DROP TABLE IF EXISTS inspections; DROP TABLE IF EXISTS hashes; DROP TABLE IF EXISTS identities;";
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
);
CREATE TABLE IF NOT EXISTS dependencies (
    source TEXT NOT NULL,
    file_id TEXT NOT NULL,
    dep_source TEXT NOT NULL,
    dep_project_id TEXT NOT NULL,
    required INTEGER NOT NULL,
    seen_at INTEGER NOT NULL,
    PRIMARY KEY (source, file_id, dep_source, dep_project_id)
);
CREATE TABLE IF NOT EXISTS updates (
    source TEXT NOT NULL,
    target TEXT NOT NULL,
    project_id TEXT NOT NULL,
    installed_id TEXT NOT NULL,
    newest_id TEXT,
    newest_name TEXT,
    newest_version TEXT,
    seen_at INTEGER NOT NULL,
    PRIMARY KEY (source, target, project_id, installed_id)
);
CREATE TABLE IF NOT EXISTS inspections (
    instance TEXT NOT NULL,
    path TEXT NOT NULL,
    inspector INTEGER NOT NULL,
    size INTEGER NOT NULL,
    modified INTEGER NOT NULL,
    name TEXT,
    mod_id TEXT,
    version TEXT,
    author TEXT,
    summary TEXT,
    logo TEXT,
    homepage TEXT,
    other_mod_ids TEXT NOT NULL DEFAULT '',
    requires TEXT NOT NULL DEFAULT '',
    seen_at INTEGER NOT NULL,
    PRIMARY KEY (instance, path)
);
CREATE TABLE IF NOT EXISTS hashes (
    instance TEXT NOT NULL,
    path TEXT NOT NULL,
    size INTEGER NOT NULL,
    modified INTEGER NOT NULL,
    sha1 TEXT NOT NULL,
    fingerprint INTEGER NOT NULL,
    seen_at INTEGER NOT NULL,
    PRIMARY KEY (instance, path)
);
CREATE TABLE IF NOT EXISTS identities (
    sha1 TEXT PRIMARY KEY,
    source TEXT,
    project_id TEXT,
    file_id TEXT,
    unknown_on TEXT NOT NULL DEFAULT '',
    seen_at INTEGER NOT NULL
);";
const FORGET_DEPENDENCIES: &str = "DELETE FROM dependencies WHERE source = ?1 AND file_id = ?2";
const REMEMBER_DEPENDENCY: &str = "INSERT OR REPLACE INTO dependencies
    (source, file_id, dep_source, dep_project_id, required, seen_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6)";
const LOOKUP_DEPENDENCIES: &str =
    "SELECT dep_source, dep_project_id, required FROM dependencies WHERE source = ?1 AND file_id = ?2";
const REMEMBER_UPDATE: &str = "INSERT OR REPLACE INTO updates
    (source, target, project_id, installed_id, newest_id, newest_name, newest_version, seen_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)";
const LOOKUP_UPDATE: &str = "SELECT newest_id, newest_name, newest_version, seen_at
    FROM updates WHERE source = ?1 AND target = ?2 AND project_id = ?3 AND installed_id = ?4";
const REMEMBER: &str = "INSERT OR REPLACE INTO projects
    (source, id, slug, kind, name, summary, author, icon_url, url, seen_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)";
const REMEMBER_FILE: &str =
    "INSERT OR REPLACE INTO pack_files (file_id, source, project_id, seen_at)
    VALUES (?1, ?2, ?3, ?4)";
const LOOKUP: &str = "SELECT source, id, slug, kind, name, summary, author, icon_url, url, seen_at
    FROM projects WHERE source = ?1 AND id = ?2";
const LOOKUP_FILE: &str = "SELECT source, project_id, seen_at FROM pack_files WHERE file_id = ?1";

/// Why the cache could not answer. Nothing depends on the cache, so callers log and carry on.
#[derive(Debug, thiserror::Error)]
pub enum CacheError {
    #[error("the project cache failed")]
    Sqlite(#[from] rusqlite::Error),
    #[error("the project cache stopped answering")]
    Stopped,
}

impl SqliteError for CacheError {
    fn sqlite(&self) -> Option<&rusqlite::Error> {
        match self {
            Self::Sqlite(error) => Some(error),
            Self::Stopped => None,
        }
    }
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

/// What a site last answered about the newest file of a project, for one installed file: `None` when nothing newer fits.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedUpdate {
    pub project_id: String,
    pub installed_id: String,
    pub newest: Option<NewestFile>,
    pub seen_at: u64,
}

/// What the app said about projects, kept across starts so the Contents page can name a file without waiting for an answer. Everything in it can be asked for again, so a damaged cache is set aside and made anew.
#[derive(Clone)]
pub struct ProjectCache {
    connection: Arc<Mutex<Connection>>,
}

impl ProjectCache {
    /// Opens the cache at `path`, making it when it is missing. Only a file that is no database, or a damaged one, is set aside and made again. A file that cannot be opened for any other reason, a busy one for instance, is left as it is: the cache then lives in memory for this run.
    pub fn open(path: &Path) -> Result<Self, CacheError> {
        Self::open_within(path, BUSY_TIMEOUT)
    }

    fn open_within(path: &Path, wait: Duration) -> Result<Self, CacheError> {
        open_or_recreate(
            path,
            "project cache",
            |path| Self::open_file(path, wait),
            Self::in_memory,
        )
    }

    /// A cache that forgets everything when the launcher closes.
    pub fn in_memory() -> Result<Self, CacheError> {
        Self::prepared(Connection::open_in_memory()?, BUSY_TIMEOUT)
    }

    fn open_file(path: &Path, wait: Duration) -> Result<Self, CacheError> {
        Self::prepared(Connection::open(path)?, wait)
    }

    fn prepared(connection: Connection, wait: Duration) -> Result<Self, CacheError> {
        connection.busy_timeout(wait)?;
        let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if version != SCHEMA_VERSION {
            if version != 0 {
                log::info!("the project cache is version {version}, it is emptied for version {SCHEMA_VERSION}");
            }
            connection.execute_batch(RESET)?;
            connection.execute_batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}"))?;
        }
        connection.execute_batch(SCHEMA)?;
        let kept_since =
            now().saturating_sub(i64::try_from(INSPECTIONS_KEPT_FOR.as_secs()).unwrap_or(i64::MAX));
        connection.execute(SWEEP_INSPECTIONS, params![kept_since])?;
        connection.execute(SWEEP_HASHES, params![kept_since])?;
        connection.execute(SWEEP_IDENTITIES, params![kept_since])?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    /// Forgets everything, so the app and the sites are asked anew. The file stays open and keeps its shape.
    pub async fn clear(&self) -> Result<(), CacheError> {
        self.blocking(|connection| {
            connection.execute_batch(RESET)?;
            connection.execute_batch(SCHEMA)?;
            connection.execute_batch("VACUUM")
        })
        .await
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
                                latest_files: Vec::new(),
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

    /// Keeps what a site said each of these files needs or works with, in place of what it said before. A cache that fails is logged.
    pub async fn remember_dependencies(&self, files: &[ContentFile]) {
        if files.is_empty() {
            return;
        }
        let files: Vec<(String, String, Vec<ContentDependency>)> = files
            .iter()
            .map(|file| {
                (
                    file.source.name().to_owned(),
                    file.id.clone(),
                    file.dependencies.clone(),
                )
            })
            .collect();
        let seen_at = now();
        let kept = self
            .blocking(move |connection| {
                let transaction = connection.transaction()?;
                {
                    let mut forget = transaction.prepare(FORGET_DEPENDENCIES)?;
                    let mut remember = transaction.prepare(REMEMBER_DEPENDENCY)?;
                    for (source, file_id, dependencies) in &files {
                        forget.execute(params![source, file_id])?;
                        for dependency in dependencies {
                            remember.execute(params![
                                source,
                                file_id,
                                dependency.source.name(),
                                dependency.project_id,
                                dependency.required,
                                seen_at
                            ])?;
                        }
                    }
                }
                transaction.commit()
            })
            .await;
        if let Err(error) = kept {
            log::warn!("the project cache did not keep the dependencies: {error}");
        }
    }

    /// What a site last said one file needs or works with. Empty for a file never asked about, or without dependencies.
    pub async fn lookup_dependencies(
        &self,
        source: ProjectSource,
        file_id: &str,
    ) -> Result<Vec<ContentDependency>, CacheError> {
        let file_id = file_id.to_owned();
        self.blocking(move |connection| {
            let mut lookup = connection.prepare(LOOKUP_DEPENDENCIES)?;
            let rows = lookup.query_map(params![source.name(), file_id], |row| {
                let dep_source: String = row.get(0)?;
                Ok(ContentDependency {
                    source: source_named(dep_source),
                    project_id: row.get(1)?,
                    required: row.get(2)?,
                })
            })?;
            rows.collect()
        })
        .await
    }

    /// Keeps what a site said about the newest file of each installed file for one target (Minecraft version and loader), nothing newer included. A cache that fails is logged.
    pub async fn remember_updates(
        &self,
        source: ProjectSource,
        target: &str,
        answers: Vec<(InstalledContent, Option<NewestFile>)>,
    ) {
        if answers.is_empty() {
            return;
        }
        let seen_at = now();
        let target = target.to_owned();
        let kept = self
            .blocking(move |connection| {
                let transaction = connection.transaction()?;
                {
                    let mut remember = transaction.prepare(REMEMBER_UPDATE)?;
                    for (installed, newest) in &answers {
                        remember.execute(params![
                            source.name(),
                            target,
                            installed.project_id,
                            installed.file_id,
                            newest.as_ref().map(|newest| &newest.file_id),
                            newest.as_ref().map(|newest| &newest.file_name),
                            newest.as_ref().and_then(|newest| newest.version.as_ref()),
                            seen_at
                        ])?;
                    }
                }
                transaction.commit()
            })
            .await;
        if let Err(error) = kept {
            log::warn!("the project cache did not keep the newest files: {error}");
        }
    }

    /// What a site last said about the newest file of these installed files for one target. One never asked about is left out.
    pub async fn lookup_updates(
        &self,
        source: ProjectSource,
        target: &str,
        installed: Vec<InstalledContent>,
    ) -> Result<Vec<CachedUpdate>, CacheError> {
        if installed.is_empty() {
            return Ok(Vec::new());
        }
        let target = target.to_owned();
        self.blocking(move |connection| {
            let mut lookup = connection.prepare(LOOKUP_UPDATE)?;
            let mut found = Vec::new();
            for file in installed {
                let row = lookup
                    .query_row(
                        params![source.name(), target, file.project_id, file.file_id],
                        |row| {
                            let newest_id: Option<String> = row.get(0)?;
                            let newest_name: Option<String> = row.get(1)?;
                            let newest_version: Option<String> = row.get(2)?;
                            let seen_at: i64 = row.get(3)?;
                            let newest =
                                newest_id
                                    .zip(newest_name)
                                    .map(|(file_id, file_name)| NewestFile {
                                        project_id: file.project_id.clone(),
                                        installed_id: file.file_id.clone(),
                                        file_id,
                                        file_name,
                                        version: newest_version,
                                    });
                            Ok(CachedUpdate {
                                project_id: file.project_id.clone(),
                                installed_id: file.file_id.clone(),
                                newest,
                                seen_at: u64::try_from(seen_at).unwrap_or_default(),
                            })
                        },
                    )
                    .optional()?;
                found.extend(row);
            }
            Ok(found)
        })
        .await
    }

    #[cfg(test)]
    pub(crate) async fn backdate(&self, seconds: u64) {
        let seconds = i64::try_from(seconds).unwrap_or(i64::MAX);
        self.blocking(move |connection| {
            for table in [
                "projects",
                "pack_files",
                "dependencies",
                "updates",
                "identities",
            ] {
                connection.execute(
                    &format!("UPDATE {table} SET seen_at = seen_at - ?1"),
                    params![seconds],
                )?;
            }
            Ok(())
        })
        .await
        .unwrap();
    }

    #[cfg(test)]
    pub(crate) async fn forget_file(&self, file_id: u64) {
        self.blocking(move |connection| {
            connection.execute(
                "DELETE FROM pack_files WHERE file_id = ?1",
                params![i64::try_from(file_id).unwrap_or(i64::MAX)],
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

fn joined_ids(ids: &[String]) -> String {
    let kept: Vec<&str> = ids
        .iter()
        .map(String::as_str)
        .filter(|id| !id.is_empty() && !id.contains(','))
        .collect();
    kept.join(",")
}

fn listed_ids(joined: &str) -> Vec<String> {
    joined
        .split(',')
        .filter(|id| !id.is_empty())
        .map(str::to_owned)
        .collect()
}

fn now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| {
            i64::try_from(since.as_secs()).unwrap_or(i64::MAX)
        })
}

#[cfg(test)]
mod tests;
