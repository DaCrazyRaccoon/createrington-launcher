use std::{
    io,
    path::{Path, PathBuf},
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use serde_json::Value;
use tokio::fs;

use crate::{
    abandon, download::write_in_place, error::InstallError, hash::Sha1, progress::Progress,
};

const FORMAT_KEY: &str = "format";

/// A record the launcher writes for itself. Its format number is written into the file, and a file without one counts as format 1.
pub trait Versioned: Serialize + DeserializeOwned {
    /// The format this launcher writes, and the newest one it reads.
    const FORMAT: u32;

    /// Reads a record that was written in an older format. The file itself changes the next time the record is written.
    fn from_older(_format: u32, json: Value) -> serde_json::Result<Self> {
        serde_json::from_value(json)
    }
}

/// A record in a format that only a newer launcher knows. This launcher does not read it, rewrite it or remove it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Newer {
    pub format: u32,
}

/// A record of a part that launchers of different versions share.
#[derive(Debug, PartialEq, Eq)]
pub struct Shared<T> {
    pub record: T,
    /// A newer launcher wrote it. This launcher uses the part as it is and never installs it again.
    pub newer: bool,
}

impl<T> Shared<T> {
    /// The same record seen through `part`, still marked as the newer launcher's when it was.
    pub fn map<U>(self, part: impl FnOnce(T) -> U) -> Shared<U> {
        Shared {
            record: part(self.record),
            newer: self.newer,
        }
    }
}

#[derive(Serialize)]
struct Stamped<'a, T> {
    format: u32,
    #[serde(flatten)]
    record: &'a T,
}

/// One file an install step put on disk, as its record keeps it for later checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledFile {
    /// With forward slashes, relative to the base folder of its record: the runtime's own folder for Java, the shared folder for a Minecraft client.
    pub path: String,
    pub size: u64,
    pub sha1: Sha1,
}

/// Records that a part is completely installed, in the format of this launcher. Written last, after every file of the part passed its check.
pub async fn write<T: Versioned>(path: &Path, record: &T) -> io::Result<()> {
    let stamped = Stamped {
        format: T::FORMAT,
        record,
    };
    write_in_place(path, &serde_json::to_vec(&stamped)?).await
}

/// The record of a completed install. `None` when the marker is missing or unreadable: the part is not installed. A record in a newer format is not read at all.
pub async fn read<T: Versioned>(path: &Path) -> Result<Option<T>, Newer> {
    let Some((format, json)) = stored(path).await else {
        return Ok(None);
    };
    if format > T::FORMAT {
        return Err(newer::<T>(path, format));
    }
    Ok(known(path, format, json))
}

/// Like `read`, for a part in the shared folder. A record in a newer format is still used when this launcher finds in it what it reads from its own.
pub async fn read_shared<T: Versioned>(path: &Path) -> Result<Option<Shared<T>>, Newer> {
    let Some((format, json)) = stored(path).await else {
        return Ok(None);
    };
    if format > T::FORMAT {
        let record = serde_json::from_value(json).map_err(|_| newer::<T>(path, format))?;
        return Ok(Some(Shared {
            record,
            newer: true,
        }));
    }
    Ok(known(path, format, json).map(|record| Shared {
        record,
        newer: false,
    }))
}

/// Reads a record of a shared part again, for a change to it: a file that is gone, cannot be read or is no longer a record is an error that says why, since the record was there, instead of `None`. The caller changes nothing for a record it did not get.
pub async fn reread_shared<T: Versioned>(path: &Path) -> Result<Shared<T>, InstallError> {
    let (format, json) = read_stored(path)
        .await
        .map_err(|unread| InstallError::Disk(unread.into_io(path)))?;
    if format > T::FORMAT {
        let record = serde_json::from_value(json).map_err(|_| newer::<T>(path, format))?;
        return Ok(Shared {
            record,
            newer: true,
        });
    }
    let record = parse(format, json)
        .map_err(|error| InstallError::Disk(Unread::NotARecord(error).into_io(path)))?;
    Ok(Shared {
        record,
        newer: false,
    })
}

/// Refuses a record in a newer format without reading it. A file that is missing or unreadable passes.
pub async fn refuse_newer<T: Versioned>(path: &Path) -> Result<(), Newer> {
    match stored(path).await {
        Some((format, _)) if format > T::FORMAT => Err(newer::<T>(path, format)),
        _ => Ok(()),
    }
}

fn newer<T: Versioned>(path: &Path, format: u32) -> Newer {
    log::warn!(
        "{} is format {format}, this launcher reads up to {}",
        path.display(),
        T::FORMAT
    );
    Newer { format }
}

enum Unread {
    Io(io::Error),
    NotARecord(serde_json::Error),
    NoFormat,
}

impl Unread {
    fn warn(&self, path: &Path) {
        match self {
            Self::Io(error) if error.kind() == io::ErrorKind::NotFound => {}
            Self::Io(error) => log::warn!("could not read {}: {error}", path.display()),
            Self::NotARecord(error) => {
                log::warn!("{} is not a valid record: {error}", path.display())
            }
            Self::NoFormat => log::warn!("{} has no readable format number", path.display()),
        }
    }

    fn into_io(self, path: &Path) -> io::Error {
        let invalid = |what: String| io::Error::new(io::ErrorKind::InvalidData, what);
        match self {
            Self::Io(error) => error,
            Self::NotARecord(error) => {
                invalid(format!("{} is not a valid record: {error}", path.display()))
            }
            Self::NoFormat => invalid(format!("{} has no readable format number", path.display())),
        }
    }
}

async fn stored(path: &Path) -> Option<(u32, Value)> {
    read_stored(path)
        .await
        .inspect_err(|unread| unread.warn(path))
        .ok()
}

async fn read_stored(path: &Path) -> Result<(u32, Value), Unread> {
    let bytes = fs::read(path).await.map_err(Unread::Io)?;
    let json: Value = serde_json::from_slice(&bytes).map_err(Unread::NotARecord)?;
    let format = match json.get(FORMAT_KEY) {
        None => Some(launcher_core::format::FIRST),
        Some(format) => format
            .as_u64()
            .and_then(|format| u32::try_from(format).ok()),
    };
    Ok((format.ok_or(Unread::NoFormat)?, json))
}

fn known<T: Versioned>(path: &Path, format: u32, json: Value) -> Option<T> {
    parse(format, json)
        .map_err(Unread::NotARecord)
        .inspect_err(|unread| unread.warn(path))
        .ok()
}

fn parse<T: Versioned>(format: u32, json: Value) -> serde_json::Result<T> {
    match format < T::FORMAT {
        true => T::from_older(format, json),
        false => serde_json::from_value(json),
    }
}

/// Takes away the marker of a part that has to be installed again. A part that a newer launcher installed is left as it is: that is an error.
pub(crate) async fn discard(path: &Path, newer: bool) -> Result<(), InstallError> {
    if newer {
        return Err(InstallError::NewerLauncher);
    }
    remove(path).await.map_err(InstallError::Disk)
}

/// The answer for a part whose files cannot be used: one of this launcher's own counts as not installed, a newer launcher's is an error.
pub(crate) fn unusable<T>(newer: bool) -> Result<Option<T>, InstallError> {
    match newer {
        true => Err(InstallError::NewerLauncher),
        false => Ok(None),
    }
}

/// Whether every recorded file is still below `base` with its recorded size. Nothing is hashed, so it is quick enough for every launch.
pub(crate) async fn are_files_in_place(base: &Path, files: Vec<InstalledFile>) -> bool {
    let base = base.to_owned();
    let check = move || {
        files.iter().all(|file| {
            std::fs::metadata(base.join(&file.path))
                .is_ok_and(|found| found.is_file() && found.len() == file.size)
        })
    };
    tokio::task::spawn_blocking(check).await.unwrap_or(false)
}

/// The files a completely installed part recorded, for the full check of a repair.
pub(crate) struct Recorded {
    /// What the part is called in the log.
    pub name: String,
    pub base: PathBuf,
    pub marker: PathBuf,
    pub files: Vec<InstalledFile>,
    /// A newer launcher installed the part, so this one never installs it again.
    pub newer: bool,
}

impl Recorded {
    pub(crate) fn size(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    /// Hashes every recorded file and counts it into `progress`. A part with a damaged file loses its marker, so the install that follows brings it back. A damaged part of a newer launcher is an error instead. A check that is dropped stops after the file it is at.
    pub(crate) async fn check(self, progress: &Progress) -> Result<(), InstallError> {
        let (base, files, progress) = (self.base, self.files, progress.clone());
        let (_waiting, abandoned) = abandon::waiting();
        let hash = move || {
            let mut damaged = Vec::new();
            for file in files {
                if abandoned.is_set() {
                    break;
                }
                let path = base.join(&file.path);
                let sound = std::fs::metadata(&path)
                    .is_ok_and(|found| found.is_file() && found.len() == file.size)
                    && Sha1::read(&path).is_ok_and(|sha1| sha1 == file.sha1);
                progress.advance(file.size);
                progress.advance_file();
                if !sound {
                    damaged.push(file.path);
                }
            }
            damaged
        };
        let damaged = tokio::task::spawn_blocking(hash)
            .await
            .map_err(|error| InstallError::Disk(io::Error::other(error)))?;
        if let Some(first) = damaged.first() {
            log::warn!(
                "{} has {} damaged files, the first is {first}",
                self.name,
                damaged.len()
            );
            discard(&self.marker, self.newer).await?;
        }
        Ok(())
    }
}

/// Takes the marker away before an installed part is changed. A missing marker is fine.
pub async fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path).await {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;
    use crate::{download::part_path, testing::scratch_dir};

    const CHECKED_FILES: usize = 256;
    const CHECKED_FILE_BYTES: usize = 256 * 1024;

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Record {
        release: String,
        files: Vec<String>,
    }

    impl Versioned for Record {
        const FORMAT: u32 = 1;
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Renamed {
        version: String,
        files: Vec<String>,
    }

    impl Versioned for Renamed {
        const FORMAT: u32 = 2;

        fn from_older(_format: u32, mut json: Value) -> serde_json::Result<Self> {
            if let Some(release) = json.get_mut("release").map(Value::take) {
                json["version"] = release;
            }
            serde_json::from_value(json)
        }
    }

    fn part(dir: &Path, newer: bool) -> Recorded {
        std::fs::write(dir.join("part.json"), b"{}").unwrap();
        std::fs::write(dir.join("file.bin"), b"damaged").unwrap();
        Recorded {
            name: "a part".into(),
            base: dir.to_owned(),
            marker: dir.join("part.json"),
            files: vec![InstalledFile {
                path: "file.bin".into(),
                size: 7,
                sha1: Sha1::of(b"as it was installed"),
            }],
            newer,
        }
    }

    fn record() -> Record {
        Record {
            release: "1.3.4".into(),
            files: vec!["mods/create.jar".into()],
        }
    }

    #[tokio::test]
    async fn written_record_is_read_back() {
        let dir = scratch_dir("marker-round-trip");
        let path = dir.join("java").join("installed.json");

        assert_eq!(read::<Record>(&path).await, Ok(None));
        write(&path, &record()).await.unwrap();
        assert_eq!(read::<Record>(&path).await, Ok(Some(record())));
        assert!(!part_path(&path).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn written_record_carries_the_format_of_this_launcher() {
        let dir = scratch_dir("marker-format");
        let path = dir.join("installed.json");

        write(&path, &record()).await.unwrap();

        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            r#"{"format":1,"release":"1.3.4","files":["mods/create.jar"]}"#
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn record_without_a_format_is_the_first_format() {
        let dir = scratch_dir("marker-no-format");
        let path = dir.join("installed.json");
        std::fs::write(&path, br#"{"release":"1.3.4","files":["mods/create.jar"]}"#).unwrap();

        assert_eq!(read::<Record>(&path).await, Ok(Some(record())));
        let shared = read_shared::<Record>(&path).await.unwrap().unwrap();
        assert_eq!(shared.record, record());
        assert!(!shared.newer);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn record_of_an_older_format_is_brought_up_when_it_is_read() {
        let dir = scratch_dir("marker-older");
        let path = dir.join("installed.json");
        let older = br#"{"release":"1.3.4","files":["mods/create.jar"]}"#;
        std::fs::write(&path, older).unwrap();

        let read = read::<Renamed>(&path).await.unwrap().unwrap();

        assert_eq!(read.version, "1.3.4");
        assert_eq!(std::fs::read(&path).unwrap(), older);
        write(&path, &read).await.unwrap();
        assert_eq!(
            std::fs::read_to_string(&path).unwrap(),
            r#"{"format":2,"version":"1.3.4","files":["mods/create.jar"]}"#
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn record_of_a_newer_format_is_not_read() {
        let dir = scratch_dir("marker-newer");
        let path = dir.join("installed.json");
        let newer = br#"{"format":2,"release":"1.3.4","files":["mods/create.jar"]}"#;
        std::fs::write(&path, newer).unwrap();

        assert_eq!(read::<Record>(&path).await, Err(Newer { format: 2 }));
        assert_eq!(std::fs::read(&path).unwrap(), newer);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn shared_record_of_a_newer_format_is_used_when_it_holds_what_this_launcher_reads() {
        let dir = scratch_dir("marker-newer-shared");
        let path = dir.join("installed.json");
        std::fs::write(
            &path,
            br#"{"format":2,"release":"1.3.4","files":["mods/create.jar"],"origin":"modrinth"}"#,
        )
        .unwrap();

        let shared = read_shared::<Record>(&path).await.unwrap().unwrap();
        assert_eq!(shared.record, record());
        assert!(shared.newer);

        std::fs::write(&path, br#"{"format":2,"releases":["1.3.4"]}"#).unwrap();
        assert_eq!(read_shared::<Record>(&path).await, Err(Newer { format: 2 }));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn format_that_is_not_a_number_makes_the_record_unreadable() {
        let dir = scratch_dir("marker-bad-format");
        let path = dir.join("installed.json");
        std::fs::write(&path, br#"{"format":"two","release":"1.3.4","files":[]}"#).unwrap();

        assert_eq!(read::<Record>(&path).await, Ok(None));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn damaged_part_loses_its_marker_unless_a_newer_launcher_installed_it() {
        let dir = scratch_dir("marker-check-damaged");
        let own = part(&dir, false);
        own.check(&Progress::new()).await.unwrap();
        assert!(!dir.join("part.json").exists());

        let newer = part(&dir, true);
        let refused = newer.check(&Progress::new()).await;
        assert!(matches!(refused, Err(InstallError::NewerLauncher)));
        assert!(dir.join("part.json").is_file());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn marker_that_cannot_be_read_counts_as_not_installed() {
        let dir = scratch_dir("marker-unreadable");
        let path = dir.join("installed.json");

        std::fs::write(&path, b"{\"release\":").unwrap();
        assert_eq!(read::<Record>(&path).await, Ok(None));
        std::fs::write(&path, b"{\"other\":true}").unwrap();
        assert_eq!(read::<Record>(&path).await, Ok(None));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn removed_marker_is_gone_and_removing_it_again_is_fine() {
        let dir = scratch_dir("marker-remove");
        let path = dir.join("installed.json");
        write(&path, &record()).await.unwrap();

        remove(&path).await.unwrap();
        assert_eq!(read::<Record>(&path).await, Ok(None));
        remove(&path).await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn check_that_is_dropped_stops_hashing() {
        let dir = scratch_dir("marker-check-dropped");
        let contents = vec![b'x'; CHECKED_FILE_BYTES];
        let sha1 = Sha1::of(&contents);
        let files = (0..CHECKED_FILES)
            .map(|index| {
                let path = format!("{index}.bin");
                std::fs::write(dir.join(&path), &contents).unwrap();
                InstalledFile {
                    path,
                    size: contents.len() as u64,
                    sha1,
                }
            })
            .collect();
        let part = Recorded {
            name: "a part".into(),
            base: dir.clone(),
            marker: dir.join("part.json"),
            files,
            newer: false,
        };
        let total = part.size();
        let progress = Progress::new();
        let started = async {
            while progress.snapshot().done == 0 {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        };

        tokio::select! {
            result = part.check(&progress) => panic!("the check must still run: {result:?}"),
            () = started => {}
        }
        let held_still = async {
            let mut seen = progress.snapshot().done;
            loop {
                tokio::time::sleep(Duration::from_millis(500)).await;
                let done = progress.snapshot().done;
                if done == seen {
                    return done;
                }
                seen = done;
            }
        };
        let stopped_at = tokio::time::timeout(Duration::from_secs(30), held_still)
            .await
            .expect("the hashing must stop");

        assert!(stopped_at < total);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
