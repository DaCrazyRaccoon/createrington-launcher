use std::path::PathBuf;

use launcher_core::config::Channel;

const SHARED_DIR: &str = "shared";
const INSTANCES_DIR: &str = "instances";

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
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::*;

    #[test]
    fn channels_share_game_files_and_keep_their_own_instance() {
        let layout = Layout::new("data");

        assert_eq!(layout.shared(), Path::new("data").join("shared"));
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
