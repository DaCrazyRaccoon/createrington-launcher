use std::{
    io,
    path::{Path, PathBuf},
};

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use tokio::fs;

use crate::{download::write_in_place, hash::Sha1, progress::Progress};

/// One file an install step put on disk, as its record keeps it for later checks.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledFile {
    /// With forward slashes, relative to the base folder of its record: the runtime's own folder for Java, the shared folder for a Minecraft client.
    pub path: String,
    pub size: u64,
    pub sha1: Sha1,
}

/// Records that a part is completely installed. Written last, after every file of the part passed its check.
pub async fn write<T: Serialize>(path: &Path, record: &T) -> io::Result<()> {
    write_in_place(path, &serde_json::to_vec(record)?).await
}

/// The record of a completed install. `None` when the marker is missing or unreadable: the part is not installed.
pub async fn read<T: DeserializeOwned>(path: &Path) -> Option<T> {
    let json = match fs::read(path).await {
        Ok(json) => json,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => {
            log::warn!("could not read {}: {error}", path.display());
            return None;
        }
    };
    serde_json::from_slice(&json)
        .inspect_err(|error| log::warn!("{} is not a valid record: {error}", path.display()))
        .ok()
}

/// Whether every recorded file is still below `base` with its recorded size. Nothing is hashed, so it is quick enough for every launch.
pub(crate) async fn files_in_place(base: &Path, files: Vec<InstalledFile>) -> bool {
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
}

impl Recorded {
    pub(crate) fn size(&self) -> u64 {
        self.files.iter().map(|file| file.size).sum()
    }

    /// Hashes every recorded file and counts it into `progress`. A part with a damaged file loses its marker, so the install that follows brings it back.
    pub(crate) async fn check(self, progress: &Progress) -> io::Result<()> {
        let (base, files, progress) = (self.base, self.files, progress.clone());
        let hash = move || {
            let mut damaged = Vec::new();
            for file in files {
                let path = base.join(&file.path);
                let sound = std::fs::metadata(&path)
                    .is_ok_and(|found| found.is_file() && found.len() == file.size)
                    && Sha1::read(&path).is_ok_and(|sha1| sha1 == file.sha1);
                progress.advance(file.size);
                if !sound {
                    damaged.push(file.path);
                }
            }
            damaged
        };
        let damaged = tokio::task::spawn_blocking(hash)
            .await
            .map_err(io::Error::other)?;
        if let Some(first) = damaged.first() {
            log::warn!(
                "{} has {} damaged files, the first is {first}: it is installed again",
                self.name,
                damaged.len()
            );
            remove(&self.marker).await?;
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
    use super::*;
    use crate::{download::part_path, testing::scratch_dir};

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Record {
        release: String,
        files: Vec<String>,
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

        assert_eq!(read::<Record>(&path).await, None);
        write(&path, &record()).await.unwrap();
        assert_eq!(read::<Record>(&path).await, Some(record()));
        assert!(!part_path(&path).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn marker_that_cannot_be_read_counts_as_not_installed() {
        let dir = scratch_dir("marker-unreadable");
        let path = dir.join("installed.json");

        std::fs::write(&path, b"{\"release\":").unwrap();
        assert_eq!(read::<Record>(&path).await, None);
        std::fs::write(&path, b"{\"other\":true}").unwrap();
        assert_eq!(read::<Record>(&path).await, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn removed_marker_is_gone_and_removing_it_again_is_fine() {
        let dir = scratch_dir("marker-remove");
        let path = dir.join("installed.json");
        write(&path, &record()).await.unwrap();

        remove(&path).await.unwrap();
        assert_eq!(read::<Record>(&path).await, None);
        remove(&path).await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
