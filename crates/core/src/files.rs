mod kept;
mod name;

use std::{
    fs::{self, File, Metadata, OpenOptions},
    io,
    path::Path,
    time::UNIX_EPOCH,
};

pub use kept::{KeepError, Kept, Key};
pub use name::{file_stem_from, is_device_name, is_plain_name, is_refused_in_names};

const MOST_SAME_NAMES: u32 = 1000;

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
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(0, |since| since.as_secs())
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
    use std::io::Write;

    use launcher_testing::Scratch;

    use super::*;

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
