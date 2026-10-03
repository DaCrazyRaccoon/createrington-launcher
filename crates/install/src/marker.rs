use std::{io, path::Path};

use serde::{de::DeserializeOwned, Serialize};
use tokio::fs;

use crate::download::{move_into_place, part_path};

/// Records that a part is completely installed. Written last, after every file of the part passed its check.
pub async fn write<T: Serialize>(path: &Path, record: &T) -> io::Result<()> {
    let json = serde_json::to_vec(record)?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).await?;
    }
    let part = part_path(path);
    fs::write(&part, json).await?;
    move_into_place(&part, path).await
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

/// Takes the marker away before an installed part is changed. A missing marker is fine.
pub async fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path).await {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use serde::Deserialize;

    use super::*;
    use crate::testing::scratch_dir;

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
