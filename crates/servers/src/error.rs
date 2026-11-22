use launcher_core::causes::log_causes;
use launcher_install::{sqlite::DbError, InstallError, InstallFailureKind};
use serde::Serialize;

use crate::{address::InvalidAddress, list::ListError};

/// Why the servers could not be listed or changed. The text is what the player reads.
#[derive(Debug, thiserror::Error)]
pub enum ServersError {
    #[error("The launcher could not read what it keeps about servers.")]
    Store(#[from] DbError),
    #[error("The launcher could not prepare to ask about players.")]
    Client(#[source] reqwest::Error),
    #[error("The server list of the instance could not be read.")]
    List(#[from] ListError),
    #[error(transparent)]
    Address(#[from] InvalidAddress),
    #[error(transparent)]
    Install(#[from] InstallError),
}

/// What a `ServersError` is to the window, which branches on it: its own reasons, or the kind of the install trouble underneath.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum ServersFailureKind {
    Store,
    Client,
    List,
    Address,
    #[serde(untagged)]
    Install(InstallFailureKind),
}

impl ServersError {
    pub(crate) fn kind(&self) -> ServersFailureKind {
        match self {
            Self::Store(_) => ServersFailureKind::Store,
            Self::Client(_) => ServersFailureKind::Client,
            Self::List(_) => ServersFailureKind::List,
            Self::Address(_) => ServersFailureKind::Address,
            Self::Install(error) => ServersFailureKind::Install(error.kind()),
        }
    }
}

/// What the UI receives when a request about servers fails. Carries no path.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct ServersFailure {
    pub kind: ServersFailureKind,
    pub message: String,
}

impl From<ServersError> for ServersFailure {
    fn from(error: ServersError) -> Self {
        log_causes(&error);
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
        assert_eq!(failure.kind, ServersFailureKind::Address);
        assert_eq!(
            failure.message,
            "The port has to be a number from 1 to 65535."
        );
        let value = serde_json::to_value(failure).unwrap();
        assert_eq!(value["kind"], "address");
        assert_eq!(value.as_object().unwrap().len(), 2);

        let gone = ServersFailure::from(InstallError::UnknownInstance);
        assert_eq!(
            gone.kind,
            ServersFailureKind::Install(InstallFailureKind::UnknownInstance)
        );
        let value = serde_json::to_value(gone).unwrap();
        assert_eq!(value["kind"], "unknown-instance");
    }
}
