use std::io;

use thiserror::Error;

/// Why Discord does not show the presence.
#[derive(Debug, Error)]
pub(crate) enum PresenceError {
    #[error("no Discord client is running")]
    NotRunning,
    #[error("the connection to Discord failed: {0}")]
    Io(#[from] io::Error),
    #[error("Discord did not answer in time")]
    Timeout,
    #[error("Discord closed the connection: {0}")]
    Closed(String),
    #[error("Discord refused the activity: {0}")]
    Refused(String),
    #[error("Discord sent something unreadable: {0}")]
    Malformed(String),
}

impl PresenceError {
    pub(crate) fn is_lost_connection(&self) -> bool {
        matches!(self, Self::Io(_) | Self::Closed(_) | Self::Timeout)
    }
}

impl From<serde_json::Error> for PresenceError {
    fn from(error: serde_json::Error) -> Self {
        Self::Malformed(error.to_string())
    }
}
