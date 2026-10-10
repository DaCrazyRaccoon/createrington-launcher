use std::path::{Component, Path, PathBuf};

const SHARED_DIR: &str = "shared";
const INSTANCES_DIR: &str = "instances";
const SETTINGS_FILE: &str = "settings.json";

/// Where the launcher keeps game files, below its local data folder.
#[derive(Debug, Clone)]
pub struct Layout {
    root: PathBuf,
}

impl Layout {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// Java, the Minecraft client and the loader. Common to all channels.
    pub fn shared(&self) -> PathBuf {
        self.root.join(SHARED_DIR)
    }

    /// The folder every instance has its game folder in. Common to all channels.
    pub fn instances(&self) -> PathBuf {
        self.root.join(INSTANCES_DIR)
    }

    /// The launcher's own settings, which every instance starts from. Common to all channels.
    pub fn settings(&self) -> PathBuf {
        self.root.join(SETTINGS_FILE)
    }

    /// The cache of what the app and the content sites said about projects. One per channel, and it can be thrown away at any time.
    pub fn cache(&self, file_name: &str) -> PathBuf {
        self.root.join(file_name)
    }

    /// The history of what was downloaded. One per channel, and unlike the cache it cannot be asked for again.
    pub fn downloads(&self, file_name: &str) -> PathBuf {
        self.root.join(file_name)
    }
}

pub(crate) fn safe_relative(path: &str) -> Option<PathBuf> {
    let path = Path::new(path);
    let mut parts = path.components().peekable();
    parts.peek()?;
    parts
        .all(|part| matches!(part, Component::Normal(_)))
        .then(|| path.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_paths_that_stay_inside_their_folder_are_safe() {
        assert_eq!(safe_relative("bin/java.exe"), Some("bin/java.exe".into()));
        assert_eq!(
            safe_relative("java-runtime-delta"),
            Some("java-runtime-delta".into())
        );
        for path in ["", "..", "../x", "bin/../../x", "/x", "bin/../x"] {
            assert_eq!(safe_relative(path), None, "{path}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_drives_and_shares_are_not_safe() {
        for path in [
            r"C:\x",
            "C:x",
            r"\x",
            r"..\x",
            r"bin\..\..\x",
            r"\\server\share\x",
        ] {
            assert_eq!(safe_relative(path), None, "{path}");
        }
    }

    #[test]
    fn game_files_settings_and_instances_have_their_place_in_the_data_folder() {
        let layout = Layout::new("data");

        assert_eq!(layout.shared(), Path::new("data").join("shared"));
        assert_eq!(layout.settings(), Path::new("data").join("settings.json"));
        assert_eq!(layout.instances(), Path::new("data").join("instances"));
    }
}
