use launcher_install::InstallError;
use serde::Serialize;

use crate::{address::InvalidAddress, list::ListError};

/// Why the servers could not be listed or changed. The text is what the player reads.
#[derive(Debug, thiserror::Error)]
pub enum ServersError {
    #[error("The launcher could not read what it keeps about servers.")]
    Store(#[from] rusqlite::Error),
    #[error("The launcher could not prepare to ask about players.")]
    Client(#[source] reqwest::Error),
    #[error("The server list of the modpack could not be read.")]
    List(#[from] ListError),
    #[error(transparent)]
    Address(#[from] InvalidAddress),
    #[error(transparent)]
    Install(#[from] InstallError),
    #[error("This server is already in the list.")]
    AlreadyListed,
    #[error("This server is not in the list any more.")]
    UnknownServer,
    #[error("Only a server added in the launcher can be removed here.")]
    NotAdded,
}

impl ServersError {
    pub fn kind(&self) -> &'static str {
        match self {
            Self::Store(_) => "store",
            Self::Client(_) => "client",
            Self::List(_) => "list",
            Self::Address(_) => "address",
            Self::Install(error) => error.kind(),
            Self::AlreadyListed => "already-listed",
            Self::UnknownServer => "unknown-server",
            Self::NotAdded => "not-added",
        }
    }
}

/// What the UI receives when a request about servers fails. Carries no path.
#[derive(Debug, Clone, Serialize)]
pub struct ServersFailure {
    pub kind: &'static str,
    pub message: String,
}

impl From<ServersError> for ServersFailure {
    fn from(error: ServersError) -> Self {
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

impl From<InstallError> for ServersFailure {
    fn from(error: InstallError) -> Self {
        Self::from(ServersError::from(error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_carries_the_kind_and_the_text_the_player_reads() {
        let failure = ServersFailure::from(ServersError::Address(InvalidAddress::BadPort));
        assert_eq!(failure.kind, "address");
        assert_eq!(
            failure.message,
            "The port has to be a number from 1 to 65535."
        );
        let value = serde_json::to_value(failure).unwrap();
        assert_eq!(value.as_object().unwrap().len(), 2);

        let gone = ServersFailure::from(InstallError::UnknownInstance);
        assert_eq!(gone.kind, "unknown-instance");
    }
}
