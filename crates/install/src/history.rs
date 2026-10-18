use std::{
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, PoisonError,
    },
    time::Duration,
};

use launcher_api::{ContentFile, ContentKind, Project};
use rusqlite::{params, Connection, ErrorCode};
use serde::{Deserialize, Serialize};

use crate::{error::InstallError, installer::seconds_now};

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
/// How many ended downloads the history keeps. The oldest go first.
const KEPT_ENTRIES: i64 = 1000;
const SIDE_FILES: [&str; 3] = ["-journal", "-wal", "-shm"];
const DAMAGED: &str = ".damaged";
/// One step per version of the file, in order. The history cannot be asked for again, so a file is brought forward step by step and never emptied: a released step is not changed, a new shape is a new step.
const MIGRATIONS: [&str; 1] = ["CREATE TABLE downloads (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    run TEXT NOT NULL,
    position INTEGER NOT NULL,
    kind TEXT NOT NULL,
    action TEXT NOT NULL,
    name TEXT NOT NULL,
    file TEXT NOT NULL,
    icon_url TEXT,
    status TEXT NOT NULL,
    failure TEXT,
    started_at INTEGER NOT NULL,
    finished_at INTEGER,
    UNIQUE (run, position)
);"];
const RUNNING: &str = "running";
const INTERRUPTED: &str = "interrupted";
const INTERRUPT: &str =
    "UPDATE downloads SET status = ?1, finished_at = started_at WHERE status = ?2";
const START: &str = "INSERT OR IGNORE INTO downloads
    (run, position, kind, action, name, file, icon_url, status, started_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)";
const FINISH: &str = "INSERT INTO downloads
    (run, position, kind, action, name, file, icon_url, status, failure, started_at, finished_at)
    VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?10)
    ON CONFLICT (run, position) DO UPDATE SET
    status = excluded.status, failure = excluded.failure, finished_at = excluded.finished_at";
const TRIM: &str = "DELETE FROM downloads WHERE status != ?1 AND id NOT IN
    (SELECT id FROM downloads WHERE status != ?1 ORDER BY finished_at DESC, id DESC LIMIT ?2)";
const LIST: &str = "SELECT id, kind, action, name, file, icon_url, status, failure, finished_at
    FROM downloads AS listed WHERE status != ?1 ORDER BY finished_at DESC,
    (SELECT MAX(id) FROM downloads WHERE run = listed.run) DESC, position ASC";
const FORGET: &str = "DELETE FROM downloads WHERE id = ?1 AND status != ?2";
const LEAVE_OUT: &str = "DELETE FROM downloads WHERE run = ?1 AND position = ?2";

/// Why the download history could not answer. No install depends on it, so a run logs and carries on.
#[derive(Debug, thiserror::Error)]
pub enum HistoryError {
    #[error("the download history failed")]
    Sqlite(#[from] rusqlite::Error),
    #[error("the download history stopped answering")]
    Stopped,
    #[error("the download history was written by a newer launcher")]
    Newer,
}

impl HistoryError {
    fn is_damage(&self) -> bool {
        let Self::Sqlite(rusqlite::Error::SqliteFailure(failure, _)) = self else {
            return false;
        };
        matches!(
            failure.code,
            ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt
        )
    }
}

fn set_aside(path: &Path) -> std::io::Result<()> {
    let beside = |ending: &str| {
        let mut name = path.as_os_str().to_owned();
        name.push(ending);
        PathBuf::from(name)
    };
    std::fs::rename(path, beside(DAMAGED))?;
    for ending in SIDE_FILES {
        let side = beside(ending);
        let aside = beside(&format!("{ending}{DAMAGED}"));
        match std::fs::rename(side, aside) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    Ok(())
}

/// What a download is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadKind {
    Modpack,
    Mod,
    Resourcepack,
    Shader,
    Other,
}

impl DownloadKind {
    pub fn of_content(kind: &ContentKind) -> Self {
        match kind {
            ContentKind::Mod => Self::Mod,
            ContentKind::Resourcepack => Self::Resourcepack,
            ContentKind::Shader => Self::Shader,
            ContentKind::Modpack => Self::Modpack,
            ContentKind::Other(_) => Self::Other,
        }
    }

    fn name(self) -> &'static str {
        match self {
            Self::Modpack => "modpack",
            Self::Mod => "mod",
            Self::Resourcepack => "resourcepack",
            Self::Shader => "shader",
            Self::Other => "other",
        }
    }

    fn parse(name: &str) -> Option<Self> {
        [
            Self::Modpack,
            Self::Mod,
            Self::Resourcepack,
            Self::Shader,
            Self::Other,
        ]
        .into_iter()
        .find(|kind| kind.name() == name)
    }
}

/// What a run does with what it downloads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadAction {
    Install,
    Update,
    Repair,
}

impl DownloadAction {
    fn name(self) -> &'static str {
        match self {
            Self::Install => "install",
            Self::Update => "update",
            Self::Repair => "repair",
        }
    }

    fn parse(name: &str) -> Option<Self> {
        [Self::Install, Self::Update, Self::Repair]
            .into_iter()
            .find(|action| action.name() == name)
    }
}

/// How a download ended. `Interrupted` is a run the launcher did not see the end of: it was closed, or it crashed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum DownloadStatus {
    Completed,
    Cancelled,
    Failed,
    Interrupted,
}

impl DownloadStatus {
    fn name(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Cancelled => "cancelled",
            Self::Failed => "failed",
            Self::Interrupted => INTERRUPTED,
        }
    }

    fn parse(name: &str) -> Option<Self> {
        [
            Self::Completed,
            Self::Cancelled,
            Self::Failed,
            Self::Interrupted,
        ]
        .into_iter()
        .find(|status| status.name() == name)
    }
}

/// One thing a run downloads, as the player knows it: a modpack, or one mod, resource pack or shader.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadItem {
    pub kind: DownloadKind,
    pub action: DownloadAction,
    pub name: String,
    /// The name of the file that is downloaded.
    pub file: String,
    /// The picture of a project on its site: for a modpack, the picture of the instance's project, which an instance the app has not described yet lacks.
    pub icon_url: Option<String>,
}

impl DownloadItem {
    pub(crate) fn of_content(
        project: &Project,
        file: &ContentFile,
        action: DownloadAction,
    ) -> Self {
        Self {
            kind: DownloadKind::of_content(&project.kind),
            action,
            name: project.name.clone(),
            file: file.file_name.clone(),
            icon_url: project.icon_url.clone(),
        }
    }
}

/// A download that ended, as the history lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadEntry {
    pub id: i64,
    #[serde(flatten)]
    pub item: DownloadItem,
    pub status: DownloadStatus,
    /// The kind of the `InstallError` a failed run ended with.
    pub failure: Option<String>,
    /// In seconds since 1970. For an interrupted run, when it started.
    pub finished_at: u64,
}

/// How a run ended, for the history to keep.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ending {
    Completed,
    Cancelled,
    Failed(&'static str),
}

impl Ending {
    pub(crate) fn of<T>(result: &Result<T, InstallError>) -> Self {
        match result {
            Ok(_) => Self::Completed,
            Err(InstallError::Cancelled) => Self::Cancelled,
            Err(error) => Self::Failed(error.kind()),
        }
    }

    fn status(self) -> DownloadStatus {
        match self {
            Self::Completed => DownloadStatus::Completed,
            Self::Cancelled => DownloadStatus::Cancelled,
            Self::Failed(_) => DownloadStatus::Failed,
        }
    }

    fn failure(self) -> Option<&'static str> {
        match self {
            Self::Failed(kind) => Some(kind),
            Self::Completed | Self::Cancelled => None,
        }
    }
}

/// What the launcher downloaded, kept across starts for the Downloads page. One list for every instance of a channel.
#[derive(Clone)]
pub struct DownloadHistory {
    connection: Arc<Mutex<Connection>>,
    revision: Arc<AtomicU64>,
}

impl DownloadHistory {
    /// Opens the history at `path`, making it when it is missing, and marks every run that never ended as interrupted. Only a file that is no database, or a damaged one, is set aside (`.damaged` after its name) and made again. A file that cannot be opened for any other reason, or that a newer launcher wrote, is left as it is: this run of the launcher then keeps its history in memory.
    pub fn open(path: &Path) -> Result<Self, HistoryError> {
        Self::open_within(path, BUSY_TIMEOUT)
    }

    fn open_within(path: &Path, wait: Duration) -> Result<Self, HistoryError> {
        let error = match Self::open_file(path, wait) {
            Ok(history) => return Ok(history),
            Err(error) => error,
        };
        if !error.is_damage() {
            log::warn!(
                "the download history {} is left as it is and this run keeps its own in memory: {error}",
                path.display()
            );
            return Self::in_memory();
        }
        log::warn!(
            "the download history {} is damaged, it is set aside and made again: {error}",
            path.display()
        );
        if let Err(error) = set_aside(path) {
            log::warn!("the damaged download history could not be set aside: {error}");
            return Self::in_memory();
        }
        match Self::open_file(path, wait) {
            Ok(history) => Ok(history),
            Err(error) => {
                log::warn!("the download history lives in memory for this run: {error}");
                Self::in_memory()
            }
        }
    }

    /// A history that forgets everything when the launcher closes.
    pub fn in_memory() -> Result<Self, HistoryError> {
        Self::prepared(Connection::open_in_memory()?, BUSY_TIMEOUT)
    }

    fn open_file(path: &Path, wait: Duration) -> Result<Self, HistoryError> {
        Self::prepared(Connection::open(path)?, wait)
    }

    fn prepared(mut connection: Connection, wait: Duration) -> Result<Self, HistoryError> {
        connection.busy_timeout(wait)?;
        let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
        let done = usize::try_from(version).unwrap_or(usize::MAX);
        if done > MIGRATIONS.len() {
            return Err(HistoryError::Newer);
        }
        for (index, step) in MIGRATIONS.iter().enumerate().skip(done) {
            let transaction = connection.transaction()?;
            transaction.execute_batch(step)?;
            transaction.execute_batch(&format!("PRAGMA user_version = {}", index + 1))?;
            transaction.commit()?;
        }
        let interrupted = connection.execute(INTERRUPT, params![INTERRUPTED, RUNNING])?;
        if interrupted > 0 {
            log::info!("{interrupted} downloads did not end before the launcher closed");
        }
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
            revision: Arc::default(),
        })
    }

    /// A number that changes whenever the list of ended downloads does, so a reader knows when to read it again.
    pub fn revision(&self) -> u64 {
        self.revision.load(Ordering::Relaxed)
    }

    /// Keeps that the run with this ID downloads these, so they are known as interrupted when the launcher never sees the run end. A history that fails is logged.
    pub(crate) async fn started(&self, run: &str, items: &[DownloadItem]) {
        let run = run.to_owned();
        let items = items.to_vec();
        let at = now();
        let kept = self
            .blocking(move |connection| {
                let transaction = connection.transaction()?;
                {
                    let mut start = transaction.prepare(START)?;
                    for (position, item) in items.iter().enumerate() {
                        start.execute(params![
                            run,
                            i64::try_from(position).unwrap_or(i64::MAX),
                            item.kind.name(),
                            item.action.name(),
                            item.name,
                            item.file,
                            item.icon_url,
                            RUNNING,
                            at,
                        ])?;
                    }
                }
                transaction.commit()
            })
            .await;
        if let Err(error) = kept {
            log::warn!("the download history did not keep a run that started: {error}");
        }
    }

    /// Keeps a download that was cancelled while it still waited for its turn, so no run ever declared it.
    pub async fn never_started(&self, item: DownloadItem) {
        let run = uuid::Uuid::new_v4().to_string();
        self.finished(&run, &[item], Ending::Cancelled).await;
    }

    /// Keeps that the run with this ID ended like this for everything it downloaded.
    pub(crate) async fn finished(&self, run: &str, items: &[DownloadItem], ending: Ending) {
        let ended = items.iter().map(|item| (item.clone(), Some(ending)));
        self.ended(run, ended.collect()).await;
    }

    /// Keeps how each download of the run with this ID ended, in the order they were declared. One without an ending was left out by the run and leaves no entry. It does not matter whether `started` was heard of first. A history that fails is logged.
    pub(crate) async fn ended(&self, run: &str, items: Vec<(DownloadItem, Option<Ending>)>) {
        let run = run.to_owned();
        let at = now();
        let kept = self
            .blocking(move |connection| {
                let transaction = connection.transaction()?;
                {
                    let mut finish = transaction.prepare(FINISH)?;
                    let mut leave_out = transaction.prepare(LEAVE_OUT)?;
                    for (position, (item, ending)) in items.iter().enumerate() {
                        let position = i64::try_from(position).unwrap_or(i64::MAX);
                        let Some(ending) = ending else {
                            leave_out.execute(params![run, position])?;
                            continue;
                        };
                        finish.execute(params![
                            run,
                            position,
                            item.kind.name(),
                            item.action.name(),
                            item.name,
                            item.file,
                            item.icon_url,
                            ending.status().name(),
                            ending.failure(),
                            at,
                        ])?;
                    }
                }
                transaction.execute(TRIM, params![RUNNING, KEPT_ENTRIES])?;
                transaction.commit()
            })
            .await;
        match kept {
            Ok(()) => self.changed(),
            Err(error) => log::warn!("the download history did not keep a run that ended: {error}"),
        }
    }

    /// Every download that ended, the newest first.
    pub async fn entries(&self) -> Result<Vec<DownloadEntry>, HistoryError> {
        self.blocking(|connection| {
            let mut list = connection.prepare(LIST)?;
            let rows = list.query_map(params![RUNNING], |row| {
                let kind: String = row.get(1)?;
                let action: String = row.get(2)?;
                let status: String = row.get(6)?;
                let finished_at: Option<i64> = row.get(8)?;
                let item = DownloadKind::parse(&kind)
                    .zip(DownloadAction::parse(&action))
                    .zip(DownloadStatus::parse(&status));
                let Some(((kind, action), status)) = item else {
                    return Ok(None);
                };
                Ok(Some(DownloadEntry {
                    id: row.get(0)?,
                    item: DownloadItem {
                        kind,
                        action,
                        name: row.get(3)?,
                        file: row.get(4)?,
                        icon_url: row.get(5)?,
                    },
                    status,
                    failure: row.get(7)?,
                    finished_at: finished_at
                        .and_then(|at| u64::try_from(at).ok())
                        .unwrap_or(0),
                }))
            })?;
            let mut entries = Vec::new();
            for row in rows {
                entries.extend(row?);
            }
            Ok(entries)
        })
        .await
    }

    /// Takes these downloads off the list. Nothing on the disk changes, and a run that is still on stays.
    pub async fn forget(&self, ids: Vec<i64>) -> Result<(), HistoryError> {
        self.blocking(move |connection| {
            let transaction = connection.transaction()?;
            {
                let mut forget = transaction.prepare(FORGET)?;
                for id in ids {
                    forget.execute(params![id, RUNNING])?;
                }
            }
            transaction.commit()
        })
        .await?;
        self.changed();
        Ok(())
    }

    fn changed(&self) {
        self.revision.fetch_add(1, Ordering::Relaxed);
    }

    async fn blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Connection) -> rusqlite::Result<T> + Send + 'static,
    ) -> Result<T, HistoryError> {
        let connection = Arc::clone(&self.connection);
        let done = tokio::task::spawn_blocking(move || {
            let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
            work(&mut connection)
        })
        .await
        .map_err(|_| HistoryError::Stopped)?;
        Ok(done?)
    }
}

fn now() -> i64 {
    i64::try_from(seconds_now()).unwrap_or(i64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::scratch_dir;

    fn item(name: &str, action: DownloadAction) -> DownloadItem {
        DownloadItem {
            kind: DownloadKind::Mod,
            action,
            name: name.to_owned(),
            file: format!("{name}.jar"),
            icon_url: Some(format!("https://cdn.example/{name}.png")),
        }
    }

    fn names(entries: &[DownloadEntry]) -> Vec<&str> {
        entries
            .iter()
            .map(|entry| entry.item.name.as_str())
            .collect()
    }

    #[tokio::test]
    async fn run_that_ended_is_listed_with_how_it_ended_and_its_first_file_first() {
        let history = DownloadHistory::in_memory().unwrap();
        let items = [
            item("supplementaries", DownloadAction::Install),
            item("moonlight", DownloadAction::Install),
        ];
        history.started("one", &items).await;
        assert!(history.entries().await.unwrap().is_empty());
        assert_eq!(history.revision(), 0);

        history.finished("one", &items, Ending::Completed).await;

        let entries = history.entries().await.unwrap();
        assert_eq!(names(&entries), ["supplementaries", "moonlight"]);
        assert_eq!(entries[0].item, items[0]);
        assert_eq!(entries[0].status, DownloadStatus::Completed);
        assert_eq!(entries[0].failure, None);
        assert!(entries[0].finished_at > 0);
        assert_eq!(history.revision(), 1);
    }

    #[tokio::test]
    async fn failed_run_keeps_the_kind_of_its_failure_and_a_cancelled_one_none() {
        let history = DownloadHistory::in_memory().unwrap();
        let failed = [item("jade", DownloadAction::Update)];
        let cancelled = [item("sodium", DownloadAction::Install)];
        history.started("failed", &failed).await;
        history.started("cancelled", &cancelled).await;

        let mismatch: Result<(), InstallError> = Err(InstallError::Mismatch);
        history
            .finished("failed", &failed, Ending::of(&mismatch))
            .await;
        let stopped: Result<(), InstallError> = Err(InstallError::Cancelled);
        history
            .finished("cancelled", &cancelled, Ending::of(&stopped))
            .await;

        let entries = history.entries().await.unwrap();
        let of = |name: &str| {
            entries
                .iter()
                .find(|entry| entry.item.name == name)
                .unwrap()
        };
        assert_eq!(of("jade").status, DownloadStatus::Failed);
        assert_eq!(of("jade").failure.as_deref(), Some("mismatch"));
        assert_eq!(of("sodium").status, DownloadStatus::Cancelled);
        assert_eq!(of("sodium").failure, None);
    }

    #[tokio::test]
    async fn ending_is_kept_whether_or_not_the_start_was_heard_of_first() {
        let history = DownloadHistory::in_memory().unwrap();
        let items = [item("jade", DownloadAction::Install)];

        history.finished("late", &items, Ending::Cancelled).await;
        history.started("late", &items).await;

        let entries = history.entries().await.unwrap();
        assert_eq!(names(&entries), ["jade"]);
        assert_eq!(entries[0].status, DownloadStatus::Cancelled);
    }

    #[tokio::test]
    async fn run_the_launcher_never_saw_the_end_of_is_interrupted_on_the_next_start() {
        let dir = scratch_dir("history-interrupted");
        let path = dir.join("downloads.sqlite");
        let items = [item("jade", DownloadAction::Install)];
        {
            let history = DownloadHistory::open(&path).unwrap();
            history.started("lost", &items).await;
            history
                .finished(
                    "done",
                    &[item("sodium", DownloadAction::Install)],
                    Ending::Completed,
                )
                .await;
        }

        let reopened = DownloadHistory::open(&path).unwrap();

        let entries = reopened.entries().await.unwrap();
        let of = |name: &str| {
            entries
                .iter()
                .find(|entry| entry.item.name == name)
                .unwrap()
        };
        assert_eq!(entries.len(), 2);
        assert_eq!(of("jade").status, DownloadStatus::Interrupted);
        assert!(of("jade").finished_at > 0);
        assert_eq!(of("sodium").status, DownloadStatus::Completed);
        drop(reopened);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn forgotten_downloads_leave_the_list_and_a_run_that_is_on_stays() {
        let history = DownloadHistory::in_memory().unwrap();
        for name in ["jade", "sodium", "create"] {
            let items = [item(name, DownloadAction::Install)];
            history.finished(name, &items, Ending::Completed).await;
        }
        history
            .started("running", &[item("lithium", DownloadAction::Install)])
            .await;
        let entries = history.entries().await.unwrap();
        let mut forgotten: Vec<i64> = entries
            .iter()
            .filter(|entry| entry.item.name != "sodium")
            .map(|entry| entry.id)
            .collect();
        let running: i64 = history
            .connection
            .lock()
            .unwrap()
            .query_row(
                "SELECT id FROM downloads WHERE status = ?1",
                params![RUNNING],
                |row| row.get(0),
            )
            .unwrap();
        forgotten.push(running);
        let revision = history.revision();

        history.forget(forgotten).await.unwrap();

        assert_eq!(names(&history.entries().await.unwrap()), ["sodium"]);
        assert!(history.revision() > revision);
        history
            .finished(
                "running",
                &[item("lithium", DownloadAction::Install)],
                Ending::Completed,
            )
            .await;
        assert_eq!(history.entries().await.unwrap().len(), 2);
    }

    #[tokio::test]
    async fn only_the_newest_downloads_are_kept() {
        let history = DownloadHistory::in_memory().unwrap();
        let kept = usize::try_from(KEPT_ENTRIES).unwrap();
        {
            let connection = history.connection.lock().unwrap();
            for index in 0..kept + 5 {
                connection
                    .execute(
                        FINISH,
                        params![
                            format!("run-{index}"),
                            0,
                            "mod",
                            "install",
                            format!("mod-{index}"),
                            "file.jar",
                            None::<String>,
                            "completed",
                            None::<String>,
                            i64::try_from(index).unwrap(),
                        ],
                    )
                    .unwrap();
            }
        }

        let items = [item("newest", DownloadAction::Install)];
        history.finished("newest", &items, Ending::Completed).await;

        let entries = history.entries().await.unwrap();
        assert_eq!(entries.len(), kept);
        assert_eq!(entries[0].item.name, "newest");
        assert_eq!(entries[kept - 1].item.name, "mod-6");
    }

    #[tokio::test]
    async fn history_of_a_newer_launcher_is_left_alone() {
        let dir = scratch_dir("history-newer");
        let path = dir.join("downloads.sqlite");
        {
            let history = DownloadHistory::open(&path).unwrap();
            let items = [item("jade", DownloadAction::Install)];
            history.finished("one", &items, Ending::Completed).await;
            let connection = history.connection.lock().unwrap();
            connection
                .execute_batch(
                    "ALTER TABLE downloads ADD COLUMN extra TEXT; PRAGMA user_version = 99",
                )
                .unwrap();
        }

        let opened = DownloadHistory::open(&path).unwrap();

        assert!(opened.entries().await.unwrap().is_empty());
        drop(opened);
        let file = Connection::open(&path).unwrap();
        let version: i64 = file
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        let rows: i64 = file
            .query_row("SELECT COUNT(*) FROM downloads", [], |row| row.get(0))
            .unwrap();
        assert_eq!((version, rows), (99, 1));
        drop(file);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn file_that_is_no_history_is_set_aside_and_made_again() {
        let dir = scratch_dir("history-damaged");
        let path = dir.join("downloads.sqlite");
        std::fs::write(&path, b"this is not a database").unwrap();

        let history = DownloadHistory::open(&path).unwrap();
        let items = [item("jade", DownloadAction::Install)];
        history.finished("one", &items, Ending::Completed).await;
        drop(history);

        let aside = dir.join("downloads.sqlite.damaged");
        assert_eq!(std::fs::read(aside).unwrap(), b"this is not a database");
        let reopened = DownloadHistory::open(&path).unwrap();
        assert_eq!(names(&reopened.entries().await.unwrap()), ["jade"]);
        drop(reopened);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn history_that_cannot_be_opened_right_now_is_left_as_it_is() {
        let dir = scratch_dir("history-busy");
        let path = dir.join("downloads.sqlite");
        {
            let history = DownloadHistory::open(&path).unwrap();
            let items = [item("jade", DownloadAction::Install)];
            history.finished("one", &items, Ending::Completed).await;
        }
        let holder = Connection::open(&path).unwrap();
        holder.execute_batch("BEGIN EXCLUSIVE").unwrap();

        let opened = DownloadHistory::open_within(&path, Duration::from_millis(50)).unwrap();

        assert!(opened.entries().await.unwrap().is_empty());
        let items = [item("sodium", DownloadAction::Install)];
        opened.finished("two", &items, Ending::Completed).await;
        assert_eq!(names(&opened.entries().await.unwrap()), ["sodium"]);
        drop(opened);
        holder.execute_batch("ROLLBACK").unwrap();
        drop(holder);
        assert!(!dir.join("downloads.sqlite.damaged").exists());
        let reopened = DownloadHistory::open(&path).unwrap();
        assert_eq!(names(&reopened.entries().await.unwrap()), ["jade"]);
        drop(reopened);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn file_a_run_left_out_leaves_no_entry_and_each_other_one_keeps_its_own_ending() {
        let history = DownloadHistory::in_memory().unwrap();
        let items = [
            item("sodium", DownloadAction::Install),
            item("lithium", DownloadAction::Install),
            item("iris", DownloadAction::Install),
        ];
        history.started("one", &items).await;

        let [sodium, lithium, iris] = items;
        let ended = vec![
            (sodium, Some(Ending::Completed)),
            (lithium, None),
            (iris, Some(Ending::Failed("disk"))),
        ];
        history.ended("one", ended).await;

        let entries = history.entries().await.unwrap();
        let listed: Vec<_> = entries
            .iter()
            .map(|entry| (entry.item.name.as_str(), entry.status))
            .collect();
        assert_eq!(
            listed,
            [
                ("sodium", DownloadStatus::Completed),
                ("iris", DownloadStatus::Failed)
            ]
        );
        let left: i64 = history
            .connection
            .lock()
            .unwrap()
            .query_row("SELECT COUNT(*) FROM downloads", [], |row| row.get(0))
            .unwrap();
        assert_eq!(left, 2);
    }

    #[tokio::test]
    async fn download_cancelled_before_its_run_began_is_listed_as_cancelled() {
        let history = DownloadHistory::in_memory().unwrap();

        history
            .never_started(item("jade", DownloadAction::Update))
            .await;

        let entries = history.entries().await.unwrap();
        assert_eq!(names(&entries), ["jade"]);
        assert_eq!(entries[0].status, DownloadStatus::Cancelled);
        assert_eq!(history.revision(), 1);
    }
}
