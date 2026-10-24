use std::io;

use launcher_auth::PlayerError;
use launcher_install::InstallError;
use serde::Serialize;

use crate::share::ShareError;

/// Why the game did not start or could not be followed. The text is what the player reads.
#[derive(Debug, thiserror::Error)]
pub enum GameError {
    #[error("The game is already running.")]
    AlreadyRunning,
    #[error("Your sign-in has expired. Sign in again to play.")]
    SignedOut,
    #[error(transparent)]
    Install(#[from] InstallError),
    #[error(transparent)]
    Share(#[from] ShareError),
    #[error("Could not prepare the game folder. Check that the disk is not full.")]
    Folder(#[source] io::Error),
    #[error("Could not start the game.")]
    Start(#[source] io::Error),
    #[error("The launcher lost track of the game.")]
    Wait(#[source] io::Error),
    #[error("Could not save the setting.")]
    Settings(#[source] io::Error),
    #[error("Could not read the stored settings, so the setting was not changed.")]
    UnreadableSettings(#[source] io::Error),
}

impl GameError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::AlreadyRunning => "already-running",
            Self::SignedOut => "signed-out",
            Self::Install(error) => error.kind(),
            Self::Share(error) => error.kind(),
            Self::Folder(_) => "folder",
            Self::Start(_) => "start",
            Self::Wait(_) => "wait",
            Self::Settings(_) => "settings",
            Self::UnreadableSettings(_) => "settings-unreadable",
        }
    }
}

/// What the UI receives when the game cannot be started. Carries no token and no path.
#[derive(Debug, Clone, Serialize)]
pub struct GameFailure {
    pub kind: &'static str,
    pub message: String,
}

impl From<GameError> for GameFailure {
    fn from(error: GameError) -> Self {
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

impl From<PlayerError> for GameFailure {
    fn from(error: PlayerError) -> Self {
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn install_failure_keeps_its_own_kind_and_message() {
        let failure = GameFailure::from(GameError::from(InstallError::NotInstalled));
        assert_eq!(failure.kind, "not-installed");
        assert_eq!(failure.message, "The game is not installed yet.");
    }

    #[test]
    fn failure_serialises_kind_and_message_only() {
        let value = serde_json::to_value(GameFailure::from(GameError::AlreadyRunning)).unwrap();
        assert_eq!(value["kind"], "already-running");
        assert_eq!(value.as_object().unwrap().len(), 2);
    }
}
