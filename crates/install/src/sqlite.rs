use std::{
    fmt::Display,
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use launcher_core::{files, time::seconds_now};
use rusqlite::{Connection, ErrorCode, Transaction};

const BUSY_TIMEOUT: Duration = Duration::from_secs(5);
const SIDE_FILES: [&str; 3] = ["-journal", "-wal", "-shm"];
const DAMAGED: &str = ".damaged";

/// Why an SQLite file of the launcher could not be opened, or did not answer.
#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sqlite(#[from] rusqlite::Error),
    #[error("the work on the file was lost before it answered")]
    Stopped,
    #[error("a newer launcher wrote the file")]
    Newer,
}

impl SqliteError for DbError {
    fn sqlite(&self) -> Option<&rusqlite::Error> {
        match self {
            Self::Sqlite(error) => Some(error),
            Self::Stopped | Self::Newer => None,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Damaged {
    SetAside,
    LeftAlone,
}

/// One SQLite file of the launcher: a connection behind a lock, whose work runs off the async runtime.
#[derive(Clone)]
pub struct Db {
    connection: Arc<Mutex<Connection>>,
}

impl Db {
    /// Opens the file at `path`, making it and its folder when they are missing, and lets `prepare` give it its tables. Only a file that is no database, or a damaged one, is set aside (`.damaged` after its name) and made again. A file that cannot be opened for any other reason, a busy one or one a newer launcher wrote, is left as it is: this run then keeps `what` in memory.
    pub fn open(
        path: &Path,
        what: &str,
        prepare: impl Fn(&mut Connection) -> Result<(), DbError>,
    ) -> Result<Self, DbError> {
        Self::open_within(path, what, BUSY_TIMEOUT, Damaged::SetAside, prepare)
    }

    /// Like `open`, for what only the player can make again: a damaged file is left as it is too.
    pub fn open_kept(
        path: &Path,
        what: &str,
        prepare: impl Fn(&mut Connection) -> Result<(), DbError>,
    ) -> Result<Self, DbError> {
        Self::open_within(path, what, BUSY_TIMEOUT, Damaged::LeftAlone, prepare)
    }

    /// A database that forgets everything when the launcher closes.
    pub fn in_memory(
        prepare: impl Fn(&mut Connection) -> Result<(), DbError>,
    ) -> Result<Self, DbError> {
        Self::prepared(Connection::open_in_memory()?, BUSY_TIMEOUT, prepare)
    }

    fn open_within(
        path: &Path,
        what: &str,
        wait: Duration,
        damaged: Damaged,
        prepare: impl Fn(&mut Connection) -> Result<(), DbError>,
    ) -> Result<Self, DbError> {
        if let Some(folder) = path.parent() {
            let _ = std::fs::create_dir_all(folder);
        }
        let open = || Self::prepared(Connection::open(path)?, wait, &prepare);
        let error = match open() {
            Ok(opened) => return Ok(opened),
            Err(error) => error,
        };
        if damaged == Damaged::LeftAlone || !error.is_damage() {
            log::warn!(
                "the {what} {} is left as it is and this run keeps its own in memory: {error}",
                path.display()
            );
            return Self::in_memory(&prepare);
        }
        log::warn!(
            "the {what} {} is damaged, it is set aside and made again: {error}",
            path.display()
        );
        if let Err(error) = set_aside(path) {
            log::warn!("the damaged {what} could not be set aside: {error}");
            return Self::in_memory(&prepare);
        }
        open().or_else(|error| {
            log::warn!("the {what} lives in memory for this run: {error}");
            Self::in_memory(&prepare)
        })
    }

    fn prepared(
        mut connection: Connection,
        wait: Duration,
        prepare: impl Fn(&mut Connection) -> Result<(), DbError>,
    ) -> Result<Self, DbError> {
        connection.busy_timeout(wait)?;
        prepare(&mut connection)?;
        Ok(Self {
            connection: Arc::new(Mutex::new(connection)),
        })
    }

    /// Runs `work` on the connection, off the async runtime. Work that never answers, because it panicked or the runtime is closing, is `DbError::Stopped`.
    pub async fn blocking<T: Send + 'static>(
        &self,
        work: impl FnOnce(&mut Connection) -> rusqlite::Result<T> + Send + 'static,
    ) -> Result<T, DbError> {
        let connection = Arc::clone(&self.connection);
        files::blocking(
            |_| DbError::Stopped,
            move || {
                let mut connection = connection.lock().unwrap_or_else(PoisonError::into_inner);
                Ok(work(&mut connection)?)
            },
        )
        .await
    }

    /// Runs `work` in one transaction: what it wrote is kept when it succeeds and undone when it fails.
    pub async fn transaction<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Transaction<'_>) -> rusqlite::Result<T> + Send + 'static,
    ) -> Result<T, DbError> {
        self.blocking(move |connection| {
            let transaction = connection.transaction()?;
            let done = work(&transaction)?;
            transaction.commit()?;
            Ok(done)
        })
        .await
    }
}

/// Brings the tables of a file up to the last of `steps`, each step in its own transaction, and keeps how far the file is in its `user_version`. A file that is further than `steps` go is `DbError::Newer` and stays untouched.
pub fn migrate(connection: &mut Connection, steps: &[&str]) -> Result<(), DbError> {
    let version: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    let done = usize::try_from(version).unwrap_or(usize::MAX);
    if done > steps.len() {
        return Err(DbError::Newer);
    }
    for (index, step) in steps.iter().enumerate().skip(done) {
        let transaction = connection.transaction()?;
        transaction.execute_batch(step)?;
        transaction.execute_batch(&format!("PRAGMA user_version = {}", index + 1))?;
        transaction.commit()?;
    }
    Ok(())
}

/// Empties a cache whose tables are of another version than `version`: runs `reset`, which drops them, and notes the version. `what` names it in the log. Only for what can be asked for again.
pub fn empty_unless_version(
    connection: &Connection,
    what: &str,
    version: i64,
    reset: &str,
) -> rusqlite::Result<()> {
    let found: i64 = connection.query_row("PRAGMA user_version", [], |row| row.get(0))?;
    if found == version {
        return Ok(());
    }
    if found != 0 {
        log::info!("the {what} is version {found}, it is emptied for version {version}");
    }
    connection.execute_batch(reset)?;
    connection.execute_batch(&format!("PRAGMA user_version = {version}"))
}

/// The moment as a column holds it, in seconds since 1970.
pub fn now() -> i64 {
    i64::try_from(seconds_now()).unwrap_or(i64::MAX)
}

/// The moment this long ago, as a column holds it.
pub fn ago(time: Duration) -> i64 {
    now().saturating_sub(i64::try_from(time.as_secs()).unwrap_or(i64::MAX))
}

/// Why an SQLite file could not be opened or answer. The error says whether SQLite itself failed, so an open can tell a damaged file from a busy one.
pub trait SqliteError: Display {
    /// The SQLite failure inside this error, when it is one.
    fn sqlite(&self) -> Option<&rusqlite::Error>;

    /// Whether the file is no database, or a damaged one. A busy file, or one a newer launcher wrote, is not damaged.
    fn is_damage(&self) -> bool {
        let Some(rusqlite::Error::SqliteFailure(failure, _)) = self.sqlite() else {
            return false;
        };
        matches!(
            failure.code,
            ErrorCode::NotADatabase | ErrorCode::DatabaseCorrupt
        )
    }
}

impl SqliteError for rusqlite::Error {
    fn sqlite(&self) -> Option<&rusqlite::Error> {
        Some(self)
    }
}

/// Opens the SQLite file at `path` with `open`, which makes it when it is missing. Only a file that is no database, or a damaged one, is set aside (`.damaged` after its name) and made again. A file that cannot be opened for any other reason, a busy one for instance, is left as it is: this run then keeps `what` in memory, from `in_memory`.
pub fn open_or_recreate<T, E: SqliteError>(
    path: &Path,
    what: &str,
    open: impl Fn(&Path) -> Result<T, E>,
    in_memory: impl FnOnce() -> Result<T, E>,
) -> Result<T, E> {
    let error = match open(path) {
        Ok(opened) => return Ok(opened),
        Err(error) => error,
    };
    if !error.is_damage() {
        log::warn!(
            "the {what} {} is left as it is and this run keeps its own in memory: {error}",
            path.display()
        );
        return in_memory();
    }
    log::warn!(
        "the {what} {} is damaged, it is set aside and made again: {error}",
        path.display()
    );
    if let Err(error) = set_aside(path) {
        log::warn!("the damaged {what} could not be set aside: {error}");
        return in_memory();
    }
    match open(path) {
        Ok(opened) => Ok(opened),
        Err(error) => {
            log::warn!("the {what} lives in memory for this run: {error}");
            in_memory()
        }
    }
}

fn set_aside(path: &Path) -> std::io::Result<()> {
    let beside = |ending: &str| {
        let mut name = path.as_os_str().to_owned();
        name.push(ending);
        PathBuf::from(name)
    };
    for ending in SIDE_FILES {
        let side = beside(ending);
        let aside = beside(&format!("{ending}{DAMAGED}"));
        match std::fs::rename(side, aside) {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => return Err(error),
            _ => {}
        }
    }
    std::fs::rename(path, beside(DAMAGED))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use launcher_testing::Scratch;
    use rusqlite::Connection;

    use super::*;

    fn open_with(wait: Duration) -> impl Fn(&Path) -> Result<Connection, rusqlite::Error> {
        move |path| {
            let connection = Connection::open(path)?;
            connection.busy_timeout(wait)?;
            connection.execute_batch("CREATE TABLE IF NOT EXISTS notes (text TEXT)")?;
            Ok(connection)
        }
    }

    fn notes(connection: &Connection) -> i64 {
        connection
            .query_row("SELECT COUNT(*) FROM notes", [], |row| row.get(0))
            .unwrap()
    }

    #[test]
    fn only_a_file_that_is_no_database_counts_as_damage() {
        let damaged = rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_NOTADB),
            None,
        );
        let busy = rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
            None,
        );
        assert!(damaged.is_damage());
        assert!(!busy.is_damage());
        assert!(!rusqlite::Error::InvalidQuery.is_damage());
    }

    #[test]
    fn file_that_is_no_database_is_set_aside_and_made_again() {
        let dir = Scratch::new("sqlite-damaged");
        let path = dir.join("notes.sqlite");
        std::fs::write(&path, b"this is not a database").unwrap();

        let opened = open_or_recreate(
            &path,
            "note file",
            open_with(Duration::from_secs(1)),
            Connection::open_in_memory,
        )
        .unwrap();
        opened
            .execute("INSERT INTO notes (text) VALUES ('kept')", [])
            .unwrap();
        drop(opened);

        let aside = dir.join("notes.sqlite.damaged");
        assert_eq!(std::fs::read(aside).unwrap(), b"this is not a database");
        let reopened = Connection::open(&path).unwrap();
        assert_eq!(notes(&reopened), 1);
        drop(reopened);
    }

    #[test]
    fn side_files_go_aside_with_the_database_and_one_that_cannot_keeps_it_in_place() {
        let dir = Scratch::new("sqlite-side-files");
        let path = dir.join("notes.sqlite");
        let side = dir.join("notes.sqlite-shm");
        std::fs::write(&path, b"this is not a database").unwrap();
        std::fs::write(&side, b"a stale side file").unwrap();
        let blocking = dir.join("notes.sqlite-shm.damaged");
        std::fs::create_dir(&blocking).unwrap();
        std::fs::write(blocking.join("inside"), b"in the way").unwrap();

        let kept = open_or_recreate(
            &path,
            "note file",
            open_with(Duration::from_secs(1)),
            Connection::open_in_memory,
        )
        .unwrap();
        assert!(kept.execute_batch("SELECT 1").is_ok());
        drop(kept);

        assert_eq!(std::fs::read(&path).unwrap(), b"this is not a database");
        assert_eq!(std::fs::read(&side).unwrap(), b"a stale side file");
        assert!(!dir.join("notes.sqlite.damaged").exists());

        std::fs::remove_dir_all(&blocking).unwrap();
        let remade = open_or_recreate(
            &path,
            "note file",
            open_with(Duration::from_secs(1)),
            Connection::open_in_memory,
        )
        .unwrap();
        assert_eq!(notes(&remade), 0);
        drop(remade);

        assert!(!side.exists());
        assert_eq!(std::fs::read(blocking).unwrap(), b"a stale side file");
        assert_eq!(
            std::fs::read(dir.join("notes.sqlite.damaged")).unwrap(),
            b"this is not a database"
        );
    }

    #[test]
    fn busy_file_is_kept_and_this_run_lives_in_memory() {
        let dir = Scratch::new("sqlite-busy");
        let path = dir.join("notes.sqlite");
        let before = open_with(Duration::from_secs(1))(&path).unwrap();
        before
            .execute("INSERT INTO notes (text) VALUES ('before')", [])
            .unwrap();
        drop(before);
        let holder = Connection::open(&path).unwrap();
        holder.execute_batch("BEGIN EXCLUSIVE").unwrap();

        let opened = open_or_recreate(
            &path,
            "note file",
            open_with(Duration::from_millis(50)),
            || open_with(Duration::from_millis(50))(Path::new(":memory:")),
        )
        .unwrap();

        assert_eq!(notes(&opened), 0);
        drop(opened);
        holder.execute_batch("ROLLBACK").unwrap();
        drop(holder);
        assert!(!dir.join("notes.sqlite.damaged").exists());
        let reopened = Connection::open(&path).unwrap();
        assert_eq!(notes(&reopened), 1);
        drop(reopened);
    }

    const NOTES: [&str; 1] = ["CREATE TABLE notes (text TEXT)"];

    fn with_notes(connection: &mut Connection) -> Result<(), DbError> {
        migrate(connection, &NOTES)
    }

    async fn note(db: &Db, text: &'static str) {
        db.blocking(move |connection| {
            connection.execute("INSERT INTO notes (text) VALUES (?1)", [text])
        })
        .await
        .unwrap();
    }

    async fn noted(db: &Db) -> Vec<String> {
        db.blocking(|connection| {
            let mut list = connection.prepare("SELECT text FROM notes ORDER BY rowid")?;
            let rows = list.query_map([], |row| row.get(0))?;
            rows.collect()
        })
        .await
        .unwrap()
    }

    async fn version_of(db: &Db) -> i64 {
        db.blocking(|connection| connection.query_row("PRAGMA user_version", [], |row| row.get(0)))
            .await
            .unwrap()
    }

    #[tokio::test]
    async fn db_is_made_with_its_folder_and_keeps_what_it_held_across_an_open() {
        let dir = Scratch::new("db-kept");
        let path = dir.join("data").join("notes.sqlite");
        {
            let db = Db::open(&path, "note file", with_notes).unwrap();
            note(&db, "kept").await;
        }

        let reopened = Db::open(&path, "note file", with_notes).unwrap();

        assert_eq!(noted(&reopened).await, ["kept"]);
        drop(reopened);
    }

    #[tokio::test]
    async fn db_that_is_no_database_is_set_aside_and_made_again() {
        let dir = Scratch::new("db-damaged");
        let path = dir.join("notes.sqlite");
        std::fs::write(&path, b"this is not a database").unwrap();

        let remade = Db::open(&path, "note file", with_notes).unwrap();
        note(&remade, "kept").await;
        drop(remade);

        let aside = dir.join("notes.sqlite.damaged");
        assert_eq!(std::fs::read(aside).unwrap(), b"this is not a database");
        let reopened = Db::open(&path, "note file", with_notes).unwrap();
        assert_eq!(noted(&reopened).await, ["kept"]);
        drop(reopened);
    }

    #[tokio::test]
    async fn db_only_the_player_can_make_again_is_left_as_it_is_when_damaged() {
        let dir = Scratch::new("db-damaged-kept");
        let path = dir.join("notes.sqlite");
        std::fs::write(&path, b"this is not a database").unwrap();

        let opened = Db::open_kept(&path, "note file", with_notes).unwrap();
        note(&opened, "in memory").await;

        assert_eq!(noted(&opened).await, ["in memory"]);
        drop(opened);
        assert_eq!(std::fs::read(&path).unwrap(), b"this is not a database");
        assert!(!dir.join("notes.sqlite.damaged").exists());
    }

    #[tokio::test]
    async fn db_that_is_busy_is_left_as_it_is_and_this_run_lives_in_memory() {
        let dir = Scratch::new("db-busy");
        let path = dir.join("notes.sqlite");
        {
            let db = Db::open(&path, "note file", with_notes).unwrap();
            note(&db, "before").await;
        }
        let holder = Connection::open(&path).unwrap();
        holder.execute_batch("BEGIN EXCLUSIVE").unwrap();

        let opened = Db::open_within(
            &path,
            "note file",
            Duration::from_millis(50),
            Damaged::SetAside,
            with_notes,
        )
        .unwrap();

        assert!(noted(&opened).await.is_empty());
        note(&opened, "in memory").await;
        assert_eq!(noted(&opened).await, ["in memory"]);
        drop(opened);
        holder.execute_batch("ROLLBACK").unwrap();
        drop(holder);
        assert!(!dir.join("notes.sqlite.damaged").exists());
        let reopened = Db::open(&path, "note file", with_notes).unwrap();
        assert_eq!(noted(&reopened).await, ["before"]);
        drop(reopened);
    }

    #[tokio::test]
    async fn db_of_a_newer_launcher_is_left_as_it_is_and_this_run_lives_in_memory() {
        let dir = Scratch::new("db-newer");
        let path = dir.join("notes.sqlite");
        {
            let db = Db::open(&path, "note file", with_notes).unwrap();
            note(&db, "before").await;
            db.blocking(|connection| {
                connection.execute_batch(
                    "ALTER TABLE notes ADD COLUMN extra TEXT; PRAGMA user_version = 99",
                )
            })
            .await
            .unwrap();
        }

        let opened = Db::open(&path, "note file", with_notes).unwrap();

        assert!(noted(&opened).await.is_empty());
        assert_eq!(version_of(&opened).await, 1);
        drop(opened);
        assert!(!dir.join("notes.sqlite.damaged").exists());
        let file = Connection::open(&path).unwrap();
        let version: i64 = file
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .unwrap();
        assert_eq!((version, notes(&file)), (99, 1));
        drop(file);
    }

    #[tokio::test]
    async fn only_the_steps_a_file_has_not_seen_are_run() {
        let dir = Scratch::new("db-steps");
        let path = dir.join("notes.sqlite");
        {
            let db = Db::open(&path, "note file", with_notes).unwrap();
            note(&db, "before").await;
        }
        let steps = [NOTES[0], "ALTER TABLE notes ADD COLUMN read INTEGER"];

        let later = Db::open(&path, "note file", |connection| migrate(connection, &steps)).unwrap();

        assert_eq!(noted(&later).await, ["before"]);
        later
            .blocking(|connection| connection.execute("UPDATE notes SET read = 1", []))
            .await
            .unwrap();
        assert_eq!(version_of(&later).await, 2);
        drop(later);
    }

    #[tokio::test]
    async fn cache_of_another_version_is_emptied_and_one_of_this_version_is_kept() {
        fn cache_at(version: i64) -> impl Fn(&mut Connection) -> Result<(), DbError> {
            move |connection| {
                let reset = "DROP TABLE IF EXISTS notes";
                empty_unless_version(connection, "note cache", version, reset)?;
                Ok(connection.execute_batch("CREATE TABLE IF NOT EXISTS notes (text TEXT)")?)
            }
        }
        let dir = Scratch::new("db-version");
        let path = dir.join("notes.sqlite");
        {
            let db = Db::open(&path, "note cache", cache_at(3)).unwrap();
            note(&db, "kept").await;
        }
        {
            let same = Db::open(&path, "note cache", cache_at(3)).unwrap();
            assert_eq!(noted(&same).await, ["kept"]);
        }

        let other = Db::open(&path, "note cache", cache_at(2)).unwrap();

        assert!(noted(&other).await.is_empty());
        assert_eq!(version_of(&other).await, 2);
        drop(other);
    }

    #[tokio::test]
    async fn work_that_fails_in_a_transaction_leaves_nothing_behind() {
        let db = Db::in_memory(with_notes).unwrap();

        let failed = db
            .transaction(|transaction| {
                transaction.execute("INSERT INTO notes (text) VALUES ('half')", [])?;
                transaction.execute("INSERT INTO nowhere (text) VALUES ('lost')", [])
            })
            .await;
        db.transaction(|transaction| {
            transaction.execute("INSERT INTO notes (text) VALUES ('whole')", [])
        })
        .await
        .unwrap();

        assert!(matches!(failed, Err(DbError::Sqlite(_))));
        assert_eq!(noted(&db).await, ["whole"]);
    }

    #[tokio::test]
    async fn work_that_never_answers_is_stopped_and_the_db_answers_the_next() {
        let db = Db::in_memory(with_notes).unwrap();

        let lost = db
            .blocking(|_| -> rusqlite::Result<()> { panic!("the work fell over") })
            .await;

        assert!(matches!(lost, Err(DbError::Stopped)));
        note(&db, "after").await;
        assert_eq!(noted(&db).await, ["after"]);
    }

    #[test]
    fn a_moment_ago_is_that_many_seconds_before_now() {
        let before = now();
        let hour_ago = ago(Duration::from_secs(3600));
        assert!((before - 3600..=now() - 3600).contains(&hour_ago));
        assert!(ago(Duration::MAX) < 0);
    }
}
