mod changes;
mod crash;
mod error;
mod game;
mod game_window;
mod java;
mod jvm;
mod jvm_settings;
mod logs;
mod memory;
mod overrides;
mod preferences;
mod settings;
mod share;
mod window;

pub use changes::{
    InstanceOptions, JavaChoice, LauncherChange, LauncherValues, MemoryChoice, OptionsChange,
};
pub use crash::CrashCause;
pub use error::{GameError, GameFailure, GameFailureKind};
pub use game::{Game, GameExit, Player, Playtime, QuickPlay, WindowSettings};
pub use game_window::{
    DuringGame, FullscreenChoice, GameWindowSettings, WhilePlaying, WindowSize, WindowSizeChoice,
    WindowSizeRefused,
};
pub use java::JavaInfo;
pub use jvm::{EnvironmentRefused, FlagRefused};
pub use jvm_settings::{JavaSetting, JvmContext, JvmSettings, LauncherJvm, OtherJava};
pub use logs::LogsUsage;
pub use memory::MemorySettings;
pub use overrides::{Overrides, OwnJava, OwnMemory, OwnSwitch, OwnText, OwnWindowSize};
pub use preferences::{
    InterfaceScale, InterfaceScaleSetting, Opening, ReduceMotion, StartPage, Theme,
};
pub use settings::{LastView, ParallelDownloadsSetting};
pub use share::{LogShare, ShareError};

#[cfg(test)]
pub(crate) mod testing {
    use std::path::{Path, PathBuf};

    use launcher_core::config::Channel;
    use launcher_install::{Instance, Instances};

    use crate::Game;

    pub(crate) fn scratch_dir(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("launcher-game-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub(crate) fn game_in(dir: &Path) -> Game {
        Game::new(dir.join("settings.json"), dir.join("logs"))
    }

    pub(crate) async fn instance_in(dir: &Path) -> Instance {
        let instances = Instances::new(dir, Channel::Dev);
        instances.list().await.unwrap().remove(0)
    }

    pub(crate) async fn other_instance_in(dir: &Path) -> Instance {
        let instances = Instances::new(dir, Channel::Staging);
        instances.list().await.unwrap().remove(0)
    }
}
