use std::io;

use launcher_auth::{AuthError, AuthFailureKind};
use launcher_core::{causes::log_causes, files};
use serde::Serialize;

/// Why a skin could not be listed, kept or put on the account. The text is what the player reads.
#[derive(Debug, thiserror::Error)]
pub enum SkinsError {
    #[error("Could not load your skins.")]
    Read(#[source] io::Error),
    #[error("Could not save the skin.")]
    Save(#[source] io::Error),
    #[error("Could not remove the skin.")]
    Remove(#[source] io::Error),
    #[error("Could not read the file.")]
    File(#[source] io::Error),
    #[error("This file is not a skin. A skin must be a PNG file of 64 x 64 or 64 x 32 pixels.")]
    NotASkin,
    #[error("This skin no longer exists.")]
    Unknown,
    #[error("Could not download the skin. Check your connection and try again.")]
    Download(#[source] reqwest::Error),
    #[error("Could not save your current skin, so it was not replaced.")]
    KeepWorn(#[source] Box<SkinsError>),
    #[error("Could not find a player with this name.")]
    NoSuchPlayer,
    #[error("This player has no custom skin.")]
    NoPlayerSkin,
    #[error("Too many requests to Minecraft. Try again in a minute.")]
    AskedTooOften,
    #[error("The game is running. Close it to change your skin.")]
    GameRunning,
    #[error("Could not reach Minecraft. Check your connection and try again.")]
    Unreachable(#[source] AuthError),
    /// Work off the async runtime never answered: it panicked, or the launcher is closing.
    #[error("Working on the skins stopped unexpectedly. Try again.")]
    Stopped(#[source] io::Error),
    #[error(transparent)]
    Auth(AuthError),
}

impl From<AuthError> for SkinsError {
    fn from(error: AuthError) -> Self {
        match error {
            unreachable @ AuthError::Network(_) => Self::Unreachable(unreachable),
            other => Self::Auth(other),
        }
    }
}

/// What a `SkinsError` is to the window: its own reasons, or the kind of the sign-in trouble underneath.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum SkinsFailureKind {
    Read,
    Save,
    Remove,
    File,
    NotASkin,
    UnknownSkin,
    Download,
    KeepWorn,
    NoSuchPlayer,
    NoPlayerSkin,
    AskedTooOften,
    GameRunning,
    Unreachable,
    Stopped,
    #[serde(untagged)]
    Auth(AuthFailureKind),
}

impl SkinsError {
    pub fn kind(&self) -> SkinsFailureKind {
        match self {
            Self::Read(_) => SkinsFailureKind::Read,
            Self::Save(_) => SkinsFailureKind::Save,
            Self::Remove(_) => SkinsFailureKind::Remove,
            Self::File(_) => SkinsFailureKind::File,
            Self::NotASkin => SkinsFailureKind::NotASkin,
            Self::Unknown => SkinsFailureKind::UnknownSkin,
            Self::Download(_) => SkinsFailureKind::Download,
            Self::KeepWorn(_) => SkinsFailureKind::KeepWorn,
            Self::NoSuchPlayer => SkinsFailureKind::NoSuchPlayer,
            Self::NoPlayerSkin => SkinsFailureKind::NoPlayerSkin,
            Self::AskedTooOften => SkinsFailureKind::AskedTooOften,
            Self::GameRunning => SkinsFailureKind::GameRunning,
            Self::Unreachable(_) => SkinsFailureKind::Unreachable,
            Self::Stopped(_) => SkinsFailureKind::Stopped,
            Self::Auth(error) => SkinsFailureKind::Auth(error.kind()),
        }
    }
}

pub(crate) async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, SkinsError> + Send + 'static,
) -> Result<T, SkinsError> {
    files::blocking(SkinsError::Stopped, work).await
}

/// What the UI receives when a request about skins fails. Carries no path.
#[derive(Debug, Clone, Serialize)]
pub struct SkinsFailure {
    pub kind: SkinsFailureKind,
    pub message: String,
}

impl From<SkinsError> for SkinsFailure {
    fn from(error: SkinsError) -> Self {
        log_causes(&error);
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
    fn failure_carries_the_kind_and_the_text_the_player_reads() {
        let failure = SkinsFailure::from(SkinsError::NotASkin);
        assert_eq!(failure.kind, SkinsFailureKind::NotASkin);
        let value = serde_json::to_value(failure).unwrap();
        assert_eq!(value["kind"], "not-a-skin");
        assert_eq!(
            value["message"],
            "This file is not a skin. A skin must be a PNG file of 64 x 64 or 64 x 32 pixels."
        );

        let refused = SkinsFailure::from(SkinsError::from(AuthError::SkinTooOften));
        assert_eq!(
            serde_json::to_value(refused).unwrap()["kind"],
            "skin-too-often"
        );
    }

    #[test]
    fn a_skin_that_could_not_be_kept_says_that_nothing_was_replaced() {
        let error = SkinsError::KeepWorn(Box::new(SkinsError::NotASkin));
        assert_eq!(error.kind(), SkinsFailureKind::KeepWorn);
        assert_eq!(
            error.to_string(),
            "Could not save your current skin, so it was not replaced."
        );
    }
}
