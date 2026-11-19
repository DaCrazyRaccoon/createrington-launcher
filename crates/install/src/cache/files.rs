use std::collections::HashSet;

use launcher_api::ProjectSource;
use rusqlite::{params, OptionalExtension};

use crate::{
    content::Identified,
    inspect::{FileInfo, INSPECTOR_VERSION},
    sqlite::{now, DbError},
};

use super::{joined_ids, listed_ids, source_named, ProjectCache};

const REMEMBER_HASHES: &str = "INSERT OR REPLACE INTO hashes
    (instance, path, size, modified, sha1, fingerprint, seen_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)";
const LOOKUP_HASHES: &str =
    "SELECT path, size, modified, sha1, fingerprint FROM hashes WHERE instance = ?1";
const LIST_HASHED: &str = "SELECT path FROM hashes WHERE instance = ?1";
const TOUCH_HASHES: &str = "UPDATE hashes SET seen_at = ?3 WHERE instance = ?1 AND path = ?2";
const FORGET_HASHES: &str = "DELETE FROM hashes WHERE instance = ?1 AND path = ?2";
pub(super) const SWEEP_HASHES: &str = "DELETE FROM hashes WHERE seen_at < ?1";
const REMEMBER_IDENTITY: &str = "INSERT INTO identities
    (sha1, source, project_id, file_id, unknown_on, seen_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6)
    ON CONFLICT (sha1) DO UPDATE SET source = excluded.source, project_id = excluded.project_id,
    file_id = excluded.file_id, unknown_on = excluded.unknown_on, seen_at = excluded.seen_at";
const LOOKUP_IDENTITY: &str =
    "SELECT source, project_id, file_id, unknown_on, seen_at FROM identities WHERE sha1 = ?1";
/// An identity nobody listed for as long as a reading is kept, and no file of any instance has the hash of, goes.
pub(super) const SWEEP_IDENTITIES: &str =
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
pub(super) const SWEEP_INSPECTIONS: &str = "DELETE FROM inspections WHERE seen_at < ?1";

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

impl ProjectCache {
    /// What every file of the instance at `instance` said about itself when this inspector last read it. What an older inspector read is left out.
    pub async fn lookup_inspections(
        &self,
        instance: &str,
    ) -> Result<Vec<CachedInspection>, DbError> {
        let instance = instance.to_owned();
        self.db
            .blocking(move |connection| {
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
            .db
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
    pub(crate) async fn lookup_hashes(&self, instance: &str) -> Result<Vec<CachedHashes>, DbError> {
        let instance = instance.to_owned();
        self.db
            .blocking(move |connection| {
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
            .db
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
    ) -> Result<Vec<CachedIdentity>, DbError> {
        if sha1s.is_empty() {
            return Ok(Vec::new());
        }
        self.db
            .blocking(move |connection| {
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
                                (Some(source), Some(project_id), Some(file_id)) => {
                                    Some(Identified {
                                        source: source_named(source),
                                        project_id,
                                        file_id,
                                    })
                                }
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
            .db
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
}
