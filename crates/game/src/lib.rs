mod crash;
mod error;
mod game;
mod java;
mod jvm;
mod jvm_settings;
mod memory;
mod settings;
mod share;
mod window;

pub use crash::CrashCause;
pub use error::{GameError, GameFailure, GameFailureKind};
pub use game::{Game, GameExit, Player, Playtime, QuickPlay};
pub use java::JavaInfo;
pub use jvm::{FlagPreset, FlagRefused, GarbageCollector, PresetInfo};
pub use jvm_settings::{JavaSetting, JvmContext, JvmSettings, OtherJava};
pub use memory::MemorySettings;
pub use settings::{LastView, ParallelDownloadsSetting};
pub use share::{LogShare, ShareError};

#[cfg(test)]
pub(crate) mod testing {
    use std::path::PathBuf;

    pub(crate) fn scratch_dir(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("launcher-game-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }
}
