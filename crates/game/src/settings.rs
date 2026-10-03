use std::{io, path::Path};

use serde::{Deserialize, Serialize};
use tokio::fs;

const PART_EXTENSION: &str = "json.part";

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct Settings {
    pub memory_mb: Option<u64>,
}

pub(crate) async fn load(path: &Path) -> Settings {
    let json = match fs::read(path).await {
        Ok(json) => json,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Settings::default(),
        Err(error) => {
            log::warn!("could not read {}: {error}", path.display());
            return Settings::default();
        }
    };
    serde_json::from_slice(&json)
        .inspect_err(|error| {
            log::warn!(
                "{} is not valid, using the defaults: {error}",
                path.display()
            )
        })
        .unwrap_or_default()
}

pub(crate) async fn save(path: &Path, settings: &Settings) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).await?;
    }
    let part = path.with_extension(PART_EXTENSION);
    fs::write(&part, serde_json::to_vec_pretty(settings)?).await?;
    fs::rename(&part, path).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::scratch_dir;

    #[tokio::test]
    async fn saved_settings_are_loaded_again() {
        let dir = scratch_dir("settings");
        let path = dir.join("instance").join("launcher.json");
        assert_eq!(load(&path).await, Settings::default());

        let chosen = Settings {
            memory_mb: Some(6144),
        };
        save(&path, &chosen).await.unwrap();

        assert_eq!(load(&path).await, chosen);
        assert!(!path.with_extension(PART_EXTENSION).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn unreadable_or_newer_settings_fall_back_to_the_defaults() {
        let dir = scratch_dir("settings-broken");
        let path = dir.join("launcher.json");

        std::fs::write(&path, b"{\"memoryMb\":").unwrap();
        assert_eq!(load(&path).await, Settings::default());
        std::fs::write(&path, br#"{"somethingNew":true}"#).unwrap();
        assert_eq!(load(&path).await, Settings::default());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
