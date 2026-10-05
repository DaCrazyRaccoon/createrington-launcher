use std::path::{Component, Path, PathBuf};

use launcher_core::config::Channel;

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

    /// The game folder of a channel: mods, config, saves, options.
    pub fn instance(&self, channel: Channel) -> PathBuf {
        self.root.join(INSTANCES_DIR).join(channel.instance_name())
    }

    /// The launcher's own settings, which every instance starts from. Common to all channels.
    pub fn settings(&self) -> PathBuf {
        self.root.join(SETTINGS_FILE)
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
    fn channels_share_game_files_and_keep_their_own_instance() {
        let layout = Layout::new("data");

        assert_eq!(layout.shared(), Path::new("data").join("shared"));
        assert_eq!(layout.settings(), Path::new("data").join("settings.json"));
        assert_eq!(
            layout.instance(Channel::Production),
            Path::new("data").join("instances").join("production")
        );
        assert_ne!(
            layout.instance(Channel::Staging),
            layout.instance(Channel::Production)
        );
        assert_ne!(
            layout.instance(Channel::Dev),
            layout.instance(Channel::Staging)
        );
    }
}
