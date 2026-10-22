use std::{
    fmt::Display,
    path::{Path, PathBuf},
};

use rusqlite::ErrorCode;

const SIDE_FILES: [&str; 3] = ["-journal", "-wal", "-shm"];
const DAMAGED: &str = ".damaged";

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

/// The side files go first and the database last: a side file that cannot be moved leaves the database where it is, so the next start never makes a new one beside a stale journal that SQLite would roll back into it.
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

    use rusqlite::Connection;

    use super::*;
    use crate::testing::scratch_dir;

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
        let dir = scratch_dir("sqlite-damaged");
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
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn side_files_go_aside_with_the_database_and_one_that_cannot_keeps_it_in_place() {
        let dir = scratch_dir("sqlite-side-files");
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
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn busy_file_is_kept_and_this_run_lives_in_memory() {
        let dir = scratch_dir("sqlite-busy");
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
        let _ = std::fs::remove_dir_all(&dir);
    }
}
