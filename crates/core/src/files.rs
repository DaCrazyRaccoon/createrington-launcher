mod kept;
mod name;

use std::{
    fs::{self, File, Metadata, OpenOptions},
    io::{self, Write},
    path::{Path, PathBuf},
    thread,
    time::Duration,
};

use crate::time::seconds_at;

pub use kept::{KeepError, Kept, Key};
pub use name::{
    file_stem_from, is_device_name, is_folded_by_windows, is_plain_name, is_refused_in_names,
    windows_name_of,
};

const MOST_SAME_NAMES: u32 = 1000;
const MOVE_ATTEMPTS: u32 = 5;
const MOVE_WAIT: Duration = Duration::from_millis(200);
const PART_SUFFIX: &str = ".part";

/// How a file is named when its first name is taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Numbering {
    /// `name_1.png`, as the game numbers a second screenshot of one second.
    Underscore,
    /// `name (1).nbt`, as the game names a second world.
    Brackets,
}

/// When the file was last written, in seconds since 1970. Zero when the system does not say.
pub fn modified_at(metadata: &Metadata) -> u64 {
    metadata.modified().map_or(0, seconds_at)
}

/// Every byte at `path`: a file's own, or every file under a folder, links not followed. Nothing for what is not there or cannot be read.
pub fn size_of(path: &Path) -> u64 {
    let Ok(found) = fs::symlink_metadata(path) else {
        return 0;
    };
    if found.is_file() {
        return found.len();
    }
    if !found.is_dir() {
        return 0;
    }
    let mut size = 0;
    let mut folders = vec![path.to_owned()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            match entry.file_type() {
                Ok(kind) if kind.is_dir() => folders.push(entry.path()),
                Ok(kind) if kind.is_file() => {
                    size += entry.metadata().map_or(0, |metadata| metadata.len());
                }
                _ => {}
            }
        }
    }
    size
}

/// Runs work that blocks off the async runtime. `lost` makes the error of work that never answered: it panicked, or the runtime is closing.
pub async fn blocking<T, E>(
    lost: impl FnOnce(io::Error) -> E,
    work: impl FnOnce() -> Result<T, E> + Send + 'static,
) -> Result<T, E>
where
    T: Send + 'static,
    E: Send + 'static,
{
    match tokio::task::spawn_blocking(work).await {
        Ok(done) => done,
        Err(error) => Err(lost(io::Error::other(error))),
    }
}

/// Runs work that cannot fail off the async runtime. `None` when it never answered, and the log then names it by `what`, so the answer the caller puts in its place is not read as a real one.
pub async fn blocking_or_none<T: Send + 'static>(
    what: &str,
    work: impl FnOnce() -> T + Send + 'static,
) -> Option<T> {
    match tokio::task::spawn_blocking(work).await {
        Ok(done) => Some(done),
        Err(error) => {
            log_lost(what, &error);
            None
        }
    }
}

#[cold]
#[inline(never)]
fn log_lost(what: &str, error: &tokio::task::JoinError) {
    log::error!("{what} never answered: {error}");
}

/// Moves a finished file into its place, trying again for a second when the move is refused: on Windows a scanner may hold either file for a moment. A file that is not there is not waited for. Blocks.
pub fn move_into_place(part: &Path, path: &Path) -> io::Result<()> {
    let mut attempt = 1;
    loop {
        match fs::rename(part, path) {
            Err(error) if attempt < MOVE_ATTEMPTS && error.kind() != io::ErrorKind::NotFound => {
                log::warn!(
                    "could not move {} into place, trying again: {error}",
                    path.display()
                );
                attempt += 1;
                thread::sleep(MOVE_WAIT);
            }
            result => return result,
        }
    }
}

/// Writes a whole file so that it is either complete at `path` or not there at all: into the file `part_of` names, which is then moved into place. A folder that is missing is made, and nothing is left behind when the write fails. One writer at a time per file, which the caller sees to. Blocks.
pub fn write_whole(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_through(&part_of(path), path, bytes, Flush::Later)
}

/// Like `write_whole`, and the bytes are on the disk before the file is moved into place: for a file of the player's own, and for a record the launcher trusts from then on, that a power cut must not leave empty.
pub fn write_whole_to_disk(path: &Path, bytes: &[u8]) -> io::Result<()> {
    write_through(&part_of(path), path, bytes, Flush::ToDisk)
}

/// Where `write_whole` writes a file before it moves it into place: next to it, under a name of this process.
pub fn part_of(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}{PART_SUFFIX}", std::process::id()));
    path.with_file_name(name)
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Flush {
    ToDisk,
    Later,
}

pub(crate) fn write_through(
    part: &Path,
    path: &Path,
    bytes: &[u8],
    flush: Flush,
) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder)?;
    }
    let written = File::create(part)
        .and_then(|mut file| {
            file.write_all(bytes)?;
            match flush {
                Flush::ToDisk => file.sync_all(),
                Flush::Later => Ok(()),
            }
        })
        .and_then(|()| move_into_place(part, path));
    if written.is_err() {
        let _ = fs::remove_file(part);
    }
    written
}

/// The outcome of a removal for which nothing to remove is as good as removed.
pub fn missing_is_fine(removed: io::Result<()>) -> io::Result<()> {
    match removed {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Makes the new file `<stem>.<extension>` in `folder`, under the first numbered name when that one is taken, lets `write` fill it and answers its name. A file `write` failed on is removed.
pub fn write_numbered(
    folder: &Path,
    stem: &str,
    extension: &str,
    numbering: Numbering,
    write: impl FnOnce(&mut File) -> io::Result<()>,
) -> io::Result<String> {
    for attempt in 0..MOST_SAME_NAMES {
        let name = match (attempt, numbering) {
            (0, _) => format!("{stem}.{extension}"),
            (count, Numbering::Underscore) => format!("{stem}_{count}.{extension}"),
            (count, Numbering::Brackets) => format!("{stem} ({count}).{extension}"),
        };
        let target = folder.join(&name);
        let mut file = match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&target)
        {
            Ok(file) => file,
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        };
        if let Err(error) = write(&mut file) {
            drop(file);
            let _ = fs::remove_file(&target);
            return Err(error);
        }
        return Ok(name);
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "every name for the file is taken",
    ))
}

#[cfg(test)]
mod tests {
    use std::time::UNIX_EPOCH;

    use launcher_testing::Scratch;

    use super::*;

    fn left_in(folder: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(folder)
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    #[test]
    fn a_whole_file_is_written_into_a_folder_made_for_it_and_replaces_the_one_before() {
        let dir = Scratch::new("files-whole");
        let path = dir.join("data/deep/accounts.json");

        write_whole(&path, b"first").unwrap();
        write_whole(&path, b"second, longer").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"second, longer");
        assert_eq!(left_in(&dir.join("data/deep")), ["accounts.json"]);
    }

    #[test]
    fn a_file_written_to_the_disk_first_lands_the_same_way() {
        let dir = Scratch::new("files-whole-disk");
        let path = dir.join("schematics/ship.nbt");

        write_whole_to_disk(&path, b"first").unwrap();
        write_whole_to_disk(&path, b"second").unwrap();

        assert_eq!(fs::read(&path).unwrap(), b"second");
        assert_eq!(left_in(&dir.join("schematics")), ["ship.nbt"]);
    }

    #[test]
    fn a_write_that_cannot_land_leaves_what_was_there_and_no_part() {
        let dir = Scratch::new("files-whole-failed");
        let path = dir.join("settings.json");
        fs::create_dir_all(path.join("a folder where the file would be")).unwrap();

        let failed = write_whole(&path, b"new");

        assert!(failed.is_err());
        assert_eq!(left_in(&dir), ["settings.json"]);
        assert!(path.is_dir());
    }

    #[test]
    fn a_part_is_named_after_its_file_and_this_process() {
        let part = part_of(Path::new("data/settings.json"));
        assert_eq!(
            part,
            Path::new("data").join(format!("settings.json.{}.part", std::process::id()))
        );
    }

    #[test]
    fn a_write_whose_part_cannot_be_made_changes_nothing() {
        let dir = Scratch::new("files-whole-blocked");
        let path = dir.join("settings.json");
        fs::create_dir_all(part_of(&path)).unwrap();

        let failed = write_whole(&path, b"new");

        assert!(failed.is_err());
        assert!(!path.exists());
        assert!(part_of(&path).is_dir());
    }

    #[test]
    fn a_file_that_is_not_there_is_not_waited_for() {
        let dir = Scratch::new("files-move-missing");
        fs::create_dir_all(&dir).unwrap();
        let started = std::time::Instant::now();

        let failed = move_into_place(&dir.join("gone.part"), &dir.join("file"));

        assert_eq!(failed.unwrap_err().kind(), io::ErrorKind::NotFound);
        assert!(started.elapsed() < MOVE_WAIT);
    }

    #[test]
    fn a_move_goes_through_once_what_was_in_its_way_is_gone() {
        let dir = Scratch::new("files-move-held");
        fs::create_dir_all(dir.join("file")).unwrap();
        fs::write(dir.join("file/inside"), b"in the way").unwrap();
        fs::write(dir.join("file.part"), b"new").unwrap();
        let (part, path) = (dir.join("file.part"), dir.join("file"));
        let clearing = thread::spawn({
            let path = path.clone();
            move || {
                thread::sleep(MOVE_WAIT / 2);
                fs::remove_dir_all(path).unwrap();
            }
        });

        move_into_place(&part, &path).unwrap();

        clearing.join().unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"new");
    }

    #[cfg(windows)]
    #[test]
    fn a_file_another_program_holds_for_a_moment_is_still_replaced() {
        use std::os::windows::fs::OpenOptionsExt;

        let dir = Scratch::new("files-whole-held");
        let path = dir.join("accounts.json");
        write_whole(&path, b"before").unwrap();
        let held = File::options()
            .read(true)
            .share_mode(0)
            .open(&path)
            .unwrap();
        let letting_go = thread::spawn(move || {
            thread::sleep(MOVE_WAIT * 2);
            drop(held);
        });

        write_whole(&path, b"after").unwrap();

        letting_go.join().unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"after");
        assert_eq!(left_in(&dir), ["accounts.json"]);
    }

    #[test]
    fn nothing_to_remove_is_as_good_as_removed() {
        assert!(missing_is_fine(Ok(())).is_ok());
        assert!(missing_is_fine(Err(io::ErrorKind::NotFound.into())).is_ok());
        let denied = missing_is_fine(Err(io::ErrorKind::PermissionDenied.into()));
        assert_eq!(denied.unwrap_err().kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn modified_time_is_read_in_seconds_since_1970() {
        let dir = Scratch::new("files-modified");
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("a.txt");
        fs::write(&file, b"a").unwrap();
        let moment = UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
        File::options()
            .write(true)
            .open(&file)
            .unwrap()
            .set_modified(moment)
            .unwrap();
        assert_eq!(modified_at(&fs::metadata(&file).unwrap()), 1_700_000_000);
    }

    #[test]
    fn size_is_a_files_own_or_everything_under_a_folder() {
        let dir = Scratch::new("files-size");
        fs::create_dir_all(dir.join("world/region/deep")).unwrap();
        fs::write(dir.join("world/level.dat"), [0; 10]).unwrap();
        fs::write(dir.join("world/region/r.0.0.mca"), [0; 200]).unwrap();
        fs::write(dir.join("world/region/deep/x"), [0; 3]).unwrap();
        fs::create_dir_all(dir.join("empty")).unwrap();

        assert_eq!(size_of(&dir.join("world")), 213);
        assert_eq!(size_of(&dir.join("world/level.dat")), 10);
        assert_eq!(size_of(&dir.join("empty")), 0);
        assert_eq!(size_of(&dir.join("not there")), 0);
    }

    #[cfg(unix)]
    #[test]
    fn size_does_not_follow_a_link() {
        let dir = Scratch::new("files-size-link");
        fs::create_dir_all(dir.join("outside")).unwrap();
        fs::create_dir_all(dir.join("inside")).unwrap();
        fs::write(dir.join("outside/big"), [0; 500]).unwrap();
        fs::write(dir.join("inside/small"), [0; 5]).unwrap();
        std::os::unix::fs::symlink(dir.join("outside"), dir.join("inside/folder")).unwrap();
        std::os::unix::fs::symlink(dir.join("outside/big"), dir.join("inside/file")).unwrap();

        assert_eq!(size_of(&dir.join("inside")), 5);
        assert_eq!(size_of(&dir.join("inside/file")), 0);
    }

    #[tokio::test]
    async fn blocking_work_answers_and_lost_work_gets_the_callers_error() {
        let done = blocking(|_| "lost".to_owned(), || Ok::<_, String>(7)).await;
        assert_eq!(done, Ok(7));

        let failed = blocking(|_| "lost".to_owned(), || Err::<u8, _>("own".to_owned())).await;
        assert_eq!(failed, Err("own".to_owned()));

        let lost = blocking(
            |error| format!("lost: {error}"),
            || -> Result<u8, String> { panic!("the work fell over") },
        )
        .await;
        assert!(lost.unwrap_err().starts_with("lost: "));
    }

    #[tokio::test]
    async fn work_that_cannot_fail_answers_or_is_none_when_lost() {
        assert_eq!(blocking_or_none("the sum", || 7).await, Some(7));
        let lost = blocking_or_none("the sum", || -> u8 { panic!("the work fell over") }).await;
        assert_eq!(lost, None);
    }

    #[test]
    fn a_taken_name_is_numbered_as_asked() {
        let dir = Scratch::new("files-numbered");
        fs::create_dir_all(&dir).unwrap();
        let write = |folder: &Path, numbering| {
            write_numbered(folder, "shot", "png", numbering, |file| {
                file.write_all(b"png")
            })
            .unwrap()
        };

        assert_eq!(write(&dir, Numbering::Underscore), "shot.png");
        assert_eq!(write(&dir, Numbering::Underscore), "shot_1.png");
        assert_eq!(write(&dir, Numbering::Underscore), "shot_2.png");
        assert_eq!(write(&dir, Numbering::Brackets), "shot (1).png");
        assert_eq!(write(&dir, Numbering::Brackets), "shot (2).png");
        assert_eq!(fs::read(dir.join("shot (2).png")).unwrap(), b"png");
    }

    #[test]
    fn a_file_that_could_not_be_written_is_not_left_behind() {
        let dir = Scratch::new("files-numbered-failed");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("shot.png"), b"first").unwrap();

        let failed = write_numbered(&dir, "shot", "png", Numbering::Underscore, |file| {
            file.write_all(b"half")?;
            Err(io::ErrorKind::StorageFull.into())
        });

        assert_eq!(failed.unwrap_err().kind(), io::ErrorKind::StorageFull);
        assert!(!dir.join("shot_1.png").exists());
        assert_eq!(fs::read(dir.join("shot.png")).unwrap(), b"first");
    }

    #[test]
    fn a_missing_folder_is_an_error_and_not_a_taken_name() {
        let dir = Scratch::new("files-numbered-missing");
        let failed = write_numbered(
            &dir.join("not there"),
            "shot",
            "png",
            Numbering::Underscore,
            |_| Ok(()),
        );
        assert_eq!(failed.unwrap_err().kind(), io::ErrorKind::NotFound);
    }
}
