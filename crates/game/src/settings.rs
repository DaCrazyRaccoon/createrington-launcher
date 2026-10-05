use std::{io, path::Path};

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use tokio::fs;

const PART_EXTENSION: &str = "json.part";

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct LauncherSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub memory_mb: Option<u64>,
}

#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(crate) struct InstanceSettings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub custom_memory_mb: Option<u64>,
    #[serde(rename = "memoryMb", skip_serializing)]
    pub memory_before_launcher_settings: Option<u64>,
}

pub(crate) async fn load<T: DeserializeOwned + Default>(path: &Path) -> T {
    let json = match fs::read(path).await {
        Ok(json) => json,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return T::default(),
        Err(error) => {
            log::warn!("could not read {}: {error}", path.display());
            return T::default();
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

pub(crate) async fn save<T: Serialize>(path: &Path, settings: &T) -> io::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).await?;
    }
    let part = path.with_extension(PART_EXTENSION);
    fs::write(&part, serde_json::to_vec_pretty(settings)?).await?;
    fs::rename(&part, path).await
}

pub(crate) async fn remove(path: &Path) -> io::Result<()> {
    match fs::remove_file(path).await {
        Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::scratch_dir;

    #[tokio::test]
    async fn saved_settings_are_loaded_again() {
        let dir = scratch_dir("settings");
        let path = dir.join("instance").join("launcher.json");
        assert_eq!(
            load::<InstanceSettings>(&path).await,
            InstanceSettings::default()
        );

        let chosen = InstanceSettings {
            custom_memory_mb: Some(6144),
            memory_before_launcher_settings: None,
        };
        save(&path, &chosen).await.unwrap();

        assert_eq!(load::<InstanceSettings>(&path).await, chosen);
        assert!(!path.with_extension(PART_EXTENSION).exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn unreadable_or_newer_settings_fall_back_to_the_defaults() {
        let dir = scratch_dir("settings-broken");
        let path = dir.join("settings.json");

        std::fs::write(&path, b"{\"memoryMb\":").unwrap();
        assert_eq!(
            load::<LauncherSettings>(&path).await,
            LauncherSettings::default()
        );
        std::fs::write(&path, br#"{"somethingNew":true}"#).unwrap();
        assert_eq!(
            load::<LauncherSettings>(&path).await,
            LauncherSettings::default()
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn memory_stored_by_an_older_launcher_is_read_and_never_written_again() {
        let dir = scratch_dir("settings-older");
        let path = dir.join("launcher.json");
        std::fs::write(&path, br#"{"memoryMb":6144}"#).unwrap();

        let older: InstanceSettings = load(&path).await;
        assert_eq!(older.memory_before_launcher_settings, Some(6144));
        assert_eq!(older.custom_memory_mb, None);

        save(&path, &older).await.unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), "{}");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn removing_a_file_that_is_not_there_is_fine() {
        let dir = scratch_dir("settings-remove");
        let path = dir.join("launcher.json");

        remove(&path).await.unwrap();
        std::fs::write(&path, b"{}").unwrap();
        remove(&path).await.unwrap();

        assert!(!path.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
