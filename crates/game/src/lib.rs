mod error;
mod game;
mod memory;
mod settings;
mod window;

pub use error::{GameError, GameFailure};
pub use game::{Game, GameExit, Player};
pub use memory::MemorySetting;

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
