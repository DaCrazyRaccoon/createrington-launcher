use std::{
    collections::HashSet,
    path::Path,
    sync::{Arc, Mutex, PoisonError},
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use launcher_api::{
    ContentDependency, ContentFile, ContentKind, PackFiles, Project, ProjectSource,
};
use launcher_content::{InstalledContent, NewestFile};
use rusqlite::{params, Connection, OptionalExtension};

use crate::{
    content::Identified,
    inspect::{FileInfo, INSPECTOR_VERSION},
    sqlite::{open_or_recreate, SqliteError},
};

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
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
const REMEMBER_HASHES: &str = "INSERT OR REPLACE INTO hashes
    (instance, path, size, modified, sha1, fingerprint, seen_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
const LOOKUP_HASHES: &str =
    "SELECT path, size, modified, sha1, fingerprint FROM hashes WHERE instance = ?1";
const LIST_HASHED: &str = "SELECT path FROM hashes WHERE instance = ?1";
const TOUCH_HASHES: &str = "UPDATE hashes SET seen_at = ?3 WHERE instance = ?1 AND path = ?2";
const FORGET_HASHES: &str = "DELETE FROM hashes WHERE instance = ?1 AND path = ?2";
const SWEEP_HASHES: &str = "DELETE FROM hashes WHERE seen_at < ?1";
const REMEMBER_IDENTITY: &str = "INSERT INTO identities
    (sha1, source, project_id, file_id, unknown_on, seen_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6)
    ON CONFLICT (sha1) DO UPDATE SET source = excluded.source, project_id = excluded.project_id,
    file_id = excluded.file_id, unknown_on = excluded.unknown_on, seen_at = excluded.seen_at";
const LOOKUP_IDENTITY: &str =
    "SELECT source, project_id, file_id, unknown_on, seen_at FROM identities WHERE sha1 = ?1";
/// An identity nobody listed for as long as a reading is kept, and no file of any instance has the hash of, goes.
const SWEEP_IDENTITIES: &str =
    "DELETE FROM identities WHERE seen_at < ?1 AND sha1 NOT IN (SELECT sha1 FROM hashes)";
const REMEMBER_INSPECTION: &str = "INSERT OR REPLACE INTO inspections
    (instance, path, inspector, size, modified, name, mod_id, version, author, summary, logo, homepage, other_mod_ids, requires, seen_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15)";
const LOOKUP_INSPECTIONS: &str =
    "SELECT path, size, modified, name, mod_id, version, author, summary, logo, homepage, other_mod_ids, requires
    FROM inspections WHERE instance = ?1 AND inspector = ?2";
const LIST_INSPECTED: &str = "SELECT path FROM inspections WHERE instance = ?1";
const TOUCH_INSPECTION: &str =
    "UPDATE inspections SET seen_at = ?3 WHERE instance = ?1 AND path = ?2";
const FORGET_INSPECTION: &str = "DELETE FROM inspections WHERE instance = ?1 AND path = ?2";
const SWEEP_INSPECTIONS: &str = "DELETE FROM inspections WHERE seen_at < ?1";
/// How long a file's reading is kept after the last listing that held it: an instance that is gone leaves nothing behind for longer.
const INSPECTIONS_KEPT_FOR: Duration = Duration::from_secs(30 * 24 * 60 * 60);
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

/// What one file of an instance said about itself when it was last read, with the size and modification time it had then: the same file is not read again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CachedInspection {
    /// Relative to the instance, with forward slashes.
    pub path: String,
    pub size: u64,
    /// The modification time in nanoseconds since 1970.
    pub modified: u64,
    pub info: FileInfo,
}

/// The hashes of one file of an instance, with the size and modification time it had when they were read: the same file is not hashed again.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CachedHashes {
    /// Relative to the instance, with forward slashes.
    pub path: String,
    pub size: u64,
    /// The modification time in nanoseconds since 1970.
    pub modified: u64,
    /// As 40 hex characters.
    pub sha1: String,
    /// CurseForge's fingerprint.
    pub fingerprint: u32,
}

/// What the sites last said a hash is: the match, or the sites that did not know it then.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct CachedIdentity {
    pub sha1: String,
    pub identified: Option<Identified>,
    /// The sites that answered that they do not know the hash, when nothing matched it.
    pub unknown_on: Vec<ProjectSource>,
    pub seen_at: u64,
}

/// What to keep about one hash: the match, or the sites that said they do not know it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct IdentityAnswer {
    pub sha1: String,
    pub identified: Option<Identified>,
    pub unknown_on: Vec<ProjectSource>,
    /// When the first of these sites said so, when it was said before: the day they are believed counts from then, not from now.
    pub since: Option<u64>,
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

    /// What every file of the instance at `instance` said about itself when this inspector last read it. What an older inspector read is left out.
    pub async fn lookup_inspections(
        &self,
        instance: &str,
    ) -> Result<Vec<CachedInspection>, CacheError> {
        let instance = instance.to_owned();
        self.blocking(move |connection| {
            let mut lookup = connection.prepare(LOOKUP_INSPECTIONS)?;
            let rows = lookup.query_map(params![instance, INSPECTOR_VERSION], |row| {
                let size: i64 = row.get(1)?;
                let modified: i64 = row.get(2)?;
                let other_mod_ids: String = row.get(10)?;
                let requires: String = row.get(11)?;
                Ok(CachedInspection {
                    path: row.get(0)?,
                    size: u64::try_from(size).unwrap_or_default(),
                    modified: u64::try_from(modified).unwrap_or_default(),
                    info: FileInfo {
                        name: row.get(3)?,
                        mod_id: row.get(4)?,
                        version: row.get(5)?,
                        author: row.get(6)?,
                        summary: row.get(7)?,
                        logo: row.get(8)?,
                        homepage: row.get(9)?,
                        other_mod_ids: listed_ids(&other_mod_ids),
                        requires: listed_ids(&requires),
                    },
                })
            })?;
            rows.collect()
        })
        .await
    }

    /// Keeps what these files of the instance at `instance` said about themselves, notes that every file among `listed` is still there, and forgets every other file of the instance. A cache that fails is logged.
    pub async fn remember_inspections(
        &self,
        instance: &str,
        inspections: Vec<CachedInspection>,
        listed: HashSet<String>,
    ) {
        let instance = instance.to_owned();
        let seen_at = now();
        let kept = self
            .blocking(move |connection| {
                let transaction = connection.transaction()?;
                {
                    let mut remember = transaction.prepare(REMEMBER_INSPECTION)?;
                    for inspection in &inspections {
                        let info = &inspection.info;
                        remember.execute(params![
                            instance,
                            inspection.path,
                            INSPECTOR_VERSION,
                            i64::try_from(inspection.size).unwrap_or(i64::MAX),
                            i64::try_from(inspection.modified).unwrap_or(i64::MAX),
                            info.name,
                            info.mod_id,
                            info.version,
                            info.author,
                            info.summary,
                            info.logo,
                            info.homepage,
                            joined_ids(&info.other_mod_ids),
                            joined_ids(&info.requires),
                            seen_at
                        ])?;
                    }
                    let known: Vec<String> = transaction
                        .prepare(LIST_INSPECTED)?
                        .query_map(params![instance], |row| row.get(0))?
                        .collect::<rusqlite::Result<_>>()?;
                    let mut touch = transaction.prepare(TOUCH_INSPECTION)?;
                    let mut forget = transaction.prepare(FORGET_INSPECTION)?;
                    for path in known {
                        if listed.contains(&path) {
                            touch.execute(params![instance, path, seen_at])?;
                        } else {
                            forget.execute(params![instance, path])?;
                        }
                    }
                }
                transaction.commit()
            })
            .await;
        if let Err(error) = kept {
            log::warn!("the project cache did not keep what the files said: {error}");
        }
    }

    /// The hashes of every file of the instance at `instance` as they were last read.
    pub(crate) async fn lookup_hashes(
        &self,
        instance: &str,
    ) -> Result<Vec<CachedHashes>, CacheError> {
        let instance = instance.to_owned();
        self.blocking(move |connection| {
            let mut lookup = connection.prepare(LOOKUP_HASHES)?;
            let rows = lookup.query_map(params![instance], |row| {
                let size: i64 = row.get(1)?;
                let modified: i64 = row.get(2)?;
                let fingerprint: i64 = row.get(4)?;
                Ok(CachedHashes {
                    path: row.get(0)?,
                    size: u64::try_from(size).unwrap_or_default(),
                    modified: u64::try_from(modified).unwrap_or_default(),
                    sha1: row.get(3)?,
                    fingerprint: u32::try_from(fingerprint).unwrap_or_default(),
                })
            })?;
            rows.collect()
        })
        .await
    }

    /// Keeps the hashes of these files of the instance at `instance`, notes that every file among `listed` still needs them, and forgets every other file of the instance. A cache that fails is logged.
    pub(crate) async fn remember_hashes(
        &self,
        instance: &str,
        hashes: Vec<CachedHashes>,
        listed: HashSet<String>,
    ) {
        let instance = instance.to_owned();
        let seen_at = now();
        let kept = self
            .blocking(move |connection| {
                let transaction = connection.transaction()?;
                {
                    let mut remember = transaction.prepare(REMEMBER_HASHES)?;
                    for hashed in &hashes {
                        remember.execute(params![
                            instance,
                            hashed.path,
                            i64::try_from(hashed.size).unwrap_or(i64::MAX),
                            i64::try_from(hashed.modified).unwrap_or(i64::MAX),
                            hashed.sha1,
                            i64::from(hashed.fingerprint),
                            seen_at
                        ])?;
                    }
                    let known: Vec<String> = transaction
                        .prepare(LIST_HASHED)?
                        .query_map(params![instance], |row| row.get(0))?
                        .collect::<rusqlite::Result<_>>()?;
                    let mut touch = transaction.prepare(TOUCH_HASHES)?;
                    let mut forget = transaction.prepare(FORGET_HASHES)?;
                    for path in known {
                        if listed.contains(&path) {
                            touch.execute(params![instance, path, seen_at])?;
                        } else {
                            forget.execute(params![instance, path])?;
                        }
                    }
                }
                transaction.commit()
            })
            .await;
        if let Err(error) = kept {
            log::warn!("the project cache did not keep the hashes of the files: {error}");
        }
    }

    /// What the sites last said these hashes are. A hash never asked about is left out.
    pub(crate) async fn lookup_identities(
        &self,
        sha1s: Vec<String>,
    ) -> Result<Vec<CachedIdentity>, CacheError> {
        if sha1s.is_empty() {
            return Ok(Vec::new());
        }
        self.blocking(move |connection| {
            let mut lookup = connection.prepare(LOOKUP_IDENTITY)?;
            let mut found = Vec::new();
            for sha1 in sha1s {
                let row = lookup
                    .query_row(params![sha1], |row| {
                        let source: Option<String> = row.get(0)?;
                        let project_id: Option<String> = row.get(1)?;
                        let file_id: Option<String> = row.get(2)?;
                        let unknown_on: String = row.get(3)?;
                        let seen_at: i64 = row.get(4)?;
                        let identified = match (source, project_id, file_id) {
                            (Some(source), Some(project_id), Some(file_id)) => Some(Identified {
                                source: source_named(source),
                                project_id,
                                file_id,
                            }),
                            _ => None,
                        };
                        Ok(CachedIdentity {
                            sha1: sha1.clone(),
                            identified,
                            unknown_on: unknown_on
                                .split(',')
                                .filter(|name| !name.is_empty())
                                .map(|name| source_named(name.to_owned()))
                                .collect(),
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

    /// Keeps what the sites said each hash is: the match, or the sites that do not know it, dated from `since` when that was first said. A cache that fails is logged.
    pub(crate) async fn remember_identities(&self, identities: Vec<IdentityAnswer>) {
        if identities.is_empty() {
            return;
        }
        let seen_at = now();
        let kept = self
            .blocking(move |connection| {
                let transaction = connection.transaction()?;
                {
                    let mut remember = transaction.prepare(REMEMBER_IDENTITY)?;
                    for answer in &identities {
                        let identified = answer.identified.as_ref();
                        let unknown_on: Vec<&str> =
                            answer.unknown_on.iter().map(ProjectSource::name).collect();
                        let since = answer
                            .since
                            .and_then(|since| i64::try_from(since).ok())
                            .filter(|_| identified.is_none())
                            .unwrap_or(seen_at);
                        remember.execute(params![
                            answer.sha1,
                            identified.map(|found| found.source.name()),
                            identified.map(|found| &found.project_id),
                            identified.map(|found| &found.file_id),
                            unknown_on.join(","),
                            since
                        ])?;
                    }
                }
                transaction.commit()
            })
            .await;
        if let Err(error) = kept {
            log::warn!("the project cache did not keep what the files are: {error}");
        }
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
            latest_files: Vec::new(),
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
            latest_files: Vec::new(),
        }
    }

    fn key(project: &Project) -> (ProjectSource, String) {
        (project.source.clone(), project.id.clone())
    }

    #[tokio::test]
    async fn what_a_file_said_is_kept_per_instance_and_path_and_forgotten_with_the_file() {
        let cache = ProjectCache::in_memory().unwrap();
        let read = |path: &str, size: u64, version: &str| CachedInspection {
            path: path.into(),
            size,
            modified: 1_790_000_000,
            info: FileInfo {
                name: Some("Create".into()),
                version: Some(version.into()),
                other_mod_ids: vec!["create_extras".into()],
                requires: vec!["neoforge".into(), "flywheel".into()],
                ..FileInfo::default()
            },
        };
        let listed = |paths: &[&str]| paths.iter().map(|path| (*path).to_owned()).collect();
        let both = ["mods/create.jar", "mods/sodium.jar"];
        cache
            .remember_inspections(
                "one",
                vec![
                    read("mods/create.jar", 10, "6.0.6"),
                    read("mods/sodium.jar", 5, "0.6"),
                ],
                listed(&both),
            )
            .await;
        cache
            .remember_inspections(
                "two",
                vec![read("mods/create.jar", 11, "6.0.7")],
                listed(&["mods/create.jar"]),
            )
            .await;

        let mut found = cache.lookup_inspections("one").await.unwrap();
        found.sort_by(|a, b| a.path.cmp(&b.path));
        assert_eq!(
            found,
            [
                read("mods/create.jar", 10, "6.0.6"),
                read("mods/sodium.jar", 5, "0.6")
            ]
        );
        let other = cache.lookup_inspections("two").await.unwrap();
        assert_eq!(
            other,
            [read("mods/create.jar", 11, "6.0.7")],
            "instances are kept apart"
        );

        cache
            .remember_inspections(
                "one",
                vec![read("mods/create.jar", 12, "6.0.8")],
                listed(&["mods/create.jar"]),
            )
            .await;
        let after = cache.lookup_inspections("one").await.unwrap();
        assert_eq!(
            after,
            [read("mods/create.jar", 12, "6.0.8")],
            "a file read again replaces its row, a file no longer listed is forgotten"
        );
        cache
            .remember_inspections("one", Vec::new(), listed(&["mods/sodium.jar"]))
            .await;
        assert_eq!(
            cache.lookup_inspections("one").await.unwrap(),
            [],
            "a listing that read nothing still forgets what is gone"
        );

        cache
            .connection
            .lock()
            .unwrap()
            .execute(
                "UPDATE inspections SET inspector = ?1",
                params![INSPECTOR_VERSION - 1],
            )
            .unwrap();
        assert_eq!(
            cache.lookup_inspections("two").await.unwrap(),
            [],
            "what an older inspector read is not believed"
        );
        let old = now() - i64::try_from(INSPECTIONS_KEPT_FOR.as_secs()).unwrap() - 1;
        cache
            .connection
            .lock()
            .unwrap()
            .execute(
                "UPDATE inspections SET inspector = ?1, seen_at = ?2",
                params![INSPECTOR_VERSION, old],
            )
            .unwrap();
        let later = ProjectCache::prepared(
            Arc::try_unwrap(cache.connection)
                .ok()
                .unwrap()
                .into_inner()
                .unwrap(),
            BUSY_TIMEOUT,
        )
        .unwrap();
        assert_eq!(
            later.lookup_inspections("two").await.unwrap(),
            [],
            "a reading nobody listed for a month is swept on open"
        );
    }

    #[tokio::test]
    async fn hashes_are_kept_per_instance_and_path_and_identities_per_hash() {
        let cache = ProjectCache::in_memory().unwrap();
        let hashed = |path: &str, size: u64| CachedHashes {
            path: path.into(),
            size,
            modified: 1_790_000_000,
            sha1: format!("{size:040}"),
            fingerprint: u32::MAX,
        };
        let listed = |paths: &[&str]| paths.iter().map(|path| (*path).to_owned()).collect();
        cache
            .remember_hashes(
                "one",
                vec![hashed("mods/a.jar", 1), hashed("mods/b.jar", 2)],
                listed(&["mods/a.jar", "mods/b.jar"]),
            )
            .await;
        cache
            .remember_hashes(
                "two",
                vec![hashed("mods/a.jar", 3)],
                listed(&["mods/a.jar"]),
            )
            .await;

        let mut found = cache.lookup_hashes("one").await.unwrap();
        found.sort_by(|a, b| a.path.cmp(&b.path));
        assert_eq!(found, [hashed("mods/a.jar", 1), hashed("mods/b.jar", 2)]);
        assert_eq!(
            cache.lookup_hashes("two").await.unwrap(),
            [hashed("mods/a.jar", 3)],
            "instances are kept apart and a fingerprint survives the trip whole"
        );
        cache
            .remember_hashes("one", Vec::new(), listed(&["mods/b.jar"]))
            .await;
        assert_eq!(
            cache.lookup_hashes("one").await.unwrap(),
            [hashed("mods/b.jar", 2)],
            "a file no longer listed is forgotten"
        );

        let sodium = Identified {
            source: ProjectSource::Modrinth,
            project_id: "AANobbMI".into(),
            file_id: "uMOpc5uV".into(),
        };
        let answer = |sha1: &str, identified: Option<Identified>, unknown_on: &[ProjectSource]| {
            IdentityAnswer {
                sha1: sha1.into(),
                identified,
                unknown_on: unknown_on.to_vec(),
                since: None,
            }
        };
        cache
            .remember_identities(vec![
                answer("aaaa", Some(sodium.clone()), &[]),
                answer("bbbb", None, &[ProjectSource::Modrinth]),
                answer("dddd", None, &[]),
            ])
            .await;
        let first = cache.lookup_identities(vec!["bbbb".into()]).await.unwrap()[0].seen_at;
        cache
            .remember_identities(vec![IdentityAnswer {
                sha1: "bbbb".into(),
                identified: None,
                unknown_on: vec![ProjectSource::Modrinth, ProjectSource::Curseforge],
                since: Some(first - 100),
            }])
            .await;
        let found = cache
            .lookup_identities(vec![
                "aaaa".into(),
                "bbbb".into(),
                "cccc".into(),
                "dddd".into(),
            ])
            .await
            .unwrap();
        assert_eq!(found.len(), 3, "a hash never asked about is left out");
        assert_eq!(found[0].sha1, "aaaa");
        assert_eq!(found[0].identified, Some(sodium));
        assert!(found[0].unknown_on.is_empty());
        assert!(found[0].seen_at > 0);
        assert_eq!(found[1].sha1, "bbbb");
        assert_eq!(found[1].identified, None);
        assert_eq!(
            found[1].unknown_on,
            [ProjectSource::Modrinth, ProjectSource::Curseforge]
        );
        assert_eq!(
            found[1].seen_at,
            first - 100,
            "a site joining the unknown ones keeps the date the first one said so"
        );
        assert!(found[2].unknown_on.is_empty());
        assert!(cache
            .lookup_identities(Vec::new())
            .await
            .unwrap()
            .is_empty());

        cache
            .remember_hashes(
                "one",
                vec![CachedHashes {
                    path: "mods/held.jar".into(),
                    size: 1,
                    modified: 1,
                    sha1: "aaaa".into(),
                    fingerprint: 1,
                }],
                listed(&["mods/held.jar"]),
            )
            .await;
        let old = now() - i64::try_from(INSPECTIONS_KEPT_FOR.as_secs()).unwrap() - 1;
        cache
            .connection
            .lock()
            .unwrap()
            .execute("UPDATE identities SET seen_at = ?1", params![old])
            .unwrap();
        let later = ProjectCache::prepared(
            Arc::try_unwrap(cache.connection)
                .ok()
                .unwrap()
                .into_inner()
                .unwrap(),
            BUSY_TIMEOUT,
        )
        .unwrap();
        let kept: Vec<String> = later
            .lookup_identities(vec!["aaaa".into(), "bbbb".into(), "dddd".into()])
            .await
            .unwrap()
            .into_iter()
            .map(|found| found.sha1)
            .collect();
        assert_eq!(
            kept,
            ["aaaa"],
            "an old identity goes on open unless a file still has its hash"
        );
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
        let path = dir.join("projects.sqlite");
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
        drop(remade);
        let aside = dir.join("projects.sqlite.damaged");
        assert_eq!(
            std::fs::read(aside).unwrap(),
            b"not a database at all, just text"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn cache_that_cannot_be_opened_right_now_is_left_as_it_is() {
        let dir = scratch_dir("cache-busy");
        let path = dir.join("projects.sqlite");
        {
            let cache = ProjectCache::open(&path).unwrap();
            cache.remember(vec![create()]).await.unwrap();
        }
        let holder = Connection::open(&path).unwrap();
        holder.execute_batch("BEGIN EXCLUSIVE").unwrap();

        let opened = ProjectCache::open_within(&path, Duration::from_millis(50)).unwrap();

        assert!(opened
            .lookup(vec![key(&create())])
            .await
            .unwrap()
            .is_empty());
        opened.remember(vec![sodium()]).await.unwrap();
        assert_eq!(
            opened.lookup(vec![key(&sodium())]).await.unwrap()[0].project,
            sodium()
        );
        drop(opened);
        holder.execute_batch("ROLLBACK").unwrap();
        drop(holder);
        assert!(!dir.join("projects.sqlite.damaged").exists());
        let reopened = ProjectCache::open(&path).unwrap();
        let found = reopened.lookup(vec![key(&create())]).await.unwrap();
        assert_eq!(found[0].project, create());
        drop(reopened);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn cache_of_another_version_is_emptied_and_kept_working() {
        let dir = scratch_dir("cache-version");
        let path = dir.join("projects.sqlite");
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

    fn content_file(id: &str, dependencies: Vec<(&str, bool)>) -> ContentFile {
        ContentFile {
            source: ProjectSource::Modrinth,
            project_id: "AANobbMI".into(),
            id: id.into(),
            file_name: format!("{id}.jar"),
            size: 1,
            sha1: String::new(),
            page_url: String::new(),
            download: launcher_api::ContentDownload {
                served_by: launcher_api::PackFileSource::Modrinth,
                url: None,
            },
            display_name: id.into(),
            version: None,
            release_type: launcher_api::ReleaseType::Release,
            published_at: None,
            game_versions: Vec::new(),
            loaders: Vec::new(),
            dependencies: dependencies
                .into_iter()
                .map(|(project_id, required)| ContentDependency {
                    source: ProjectSource::Modrinth,
                    project_id: project_id.into(),
                    required,
                })
                .collect(),
            downloads: None,
            changelog: None,
        }
    }

    #[tokio::test]
    async fn dependencies_of_a_file_replace_what_the_site_said_before() {
        let cache = ProjectCache::in_memory().unwrap();
        cache
            .remember_dependencies(&[
                content_file("v1", vec![("P7dR8mSH", true), ("EE4vxUHj", false)]),
                content_file("v2", vec![]),
            ])
            .await;

        let first = cache
            .lookup_dependencies(ProjectSource::Modrinth, "v1")
            .await
            .unwrap();
        assert_eq!(first.len(), 2);
        assert!(first
            .iter()
            .any(|dependency| dependency.project_id == "P7dR8mSH" && dependency.required));
        assert!(first
            .iter()
            .any(|dependency| dependency.project_id == "EE4vxUHj" && !dependency.required));
        assert!(cache
            .lookup_dependencies(ProjectSource::Modrinth, "v2")
            .await
            .unwrap()
            .is_empty());

        cache
            .remember_dependencies(&[content_file("v1", vec![("P7dR8mSH", true)])])
            .await;
        let again = cache
            .lookup_dependencies(ProjectSource::Modrinth, "v1")
            .await
            .unwrap();
        assert_eq!(again.len(), 1);
        assert!(cache
            .lookup_dependencies(ProjectSource::Curseforge, "v1")
            .await
            .unwrap()
            .is_empty());
    }

    #[tokio::test]
    async fn newest_files_are_kept_per_installed_file_with_nothing_newer_as_an_answer_too() {
        let cache = ProjectCache::in_memory().unwrap();
        let installed = |project_id: &str, file_id: &str| InstalledContent {
            project_id: project_id.into(),
            file_id: file_id.into(),
            sha1: String::new(),
            kind: ContentKind::Mod,
        };
        let newest = NewestFile {
            project_id: "1".into(),
            installed_id: "10".into(),
            file_id: "20".into(),
            file_name: "one-2.0.jar".into(),
            version: Some("2.0".into()),
        };
        let target = "1.21.1/neoforge";
        cache
            .remember_updates(
                ProjectSource::Curseforge,
                target,
                vec![
                    (installed("1", "10"), Some(newest.clone())),
                    (installed("2", "30"), None),
                ],
            )
            .await;

        let mut found = cache
            .lookup_updates(
                ProjectSource::Curseforge,
                target,
                vec![
                    installed("1", "10"),
                    installed("2", "30"),
                    installed("3", "1"),
                    installed("1", "20"),
                ],
            )
            .await
            .unwrap();
        found.sort_by(|one, other| one.project_id.cmp(&other.project_id));

        assert_eq!(found.len(), 2);
        assert_eq!(found[0].newest, Some(newest));
        assert_eq!(found[0].installed_id, "10");
        assert_eq!(found[1].newest, None);
        assert!(found.iter().all(|update| update.seen_at > 1_700_000_000));
        assert!(cache
            .lookup_updates(ProjectSource::Modrinth, target, vec![installed("1", "10")])
            .await
            .unwrap()
            .is_empty());
        assert!(cache
            .lookup_updates(
                ProjectSource::Curseforge,
                "1.21.4/neoforge",
                vec![installed("1", "10")]
            )
            .await
            .unwrap()
            .is_empty());
    }
}
