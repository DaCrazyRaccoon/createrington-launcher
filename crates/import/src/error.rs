use std::io;

use launcher_install::{InstallError, InstallFailureKind};
use serde::Serialize;

use crate::Launcher;

/// Why another launcher's instances could not be listed, or one of them not imported. The text is what the player reads.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    #[error("The instances of the {} could not be read.", .launcher.label())]
    Unreadable {
        launcher: Launcher,
        #[source]
        source: io::Error,
    },
    #[error("This instance is no longer there. Look for it again.")]
    Gone,
    #[error(transparent)]
    Install(#[from] InstallError),
}

/// What an `ImportError` is to the window, which branches on it: its own reasons, or the kind of the install trouble underneath.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum ImportFailureKind {
    Unreadable,
    Gone,
    #[serde(untagged)]
    Install(InstallFailureKind),
}

impl ImportError {
    pub fn kind(&self) -> ImportFailureKind {
        match self {
            Self::Unreadable { .. } => ImportFailureKind::Unreadable,
            Self::Gone => ImportFailureKind::Gone,
            Self::Install(error) => ImportFailureKind::Install(error.kind()),
        }
    }
}

/// What the UI receives when listing or importing fails. Carries no path.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct ImportFailure {
    pub kind: ImportFailureKind,
    pub message: String,
}

impl From<ImportError> for ImportFailure {
    fn from(error: ImportError) -> Self {
        match &error {
            ImportError::Unreadable { source, .. } => log::warn!("{error}: {source}"),
            ImportError::Gone | ImportError::Install(_) => log::warn!("{error}"),
        }
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

impl From<InstallError> for ImportFailure {
    fn from(error: InstallError) -> Self {
        Self::from(ImportError::from(error))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn failure_carries_the_kind_and_the_text_the_player_reads() {
        let unreadable = ImportError::Unreadable {
            launcher: Launcher::Modrinth,
            source: io::Error::other("locked"),
        };
        let value = serde_json::to_value(ImportFailure::from(unreadable)).unwrap();
        assert_eq!(value["kind"], "unreadable");
        assert_eq!(
            value["message"],
            "The instances of the Modrinth App could not be read."
        );
        let open = ImportFailure::from(InstallError::WorldOpen("CurseForge app".into()));
        let value = serde_json::to_value(open).unwrap();
        assert_eq!(value["kind"], "world-open");
        assert_eq!(
            value["message"],
            "The game of the CurseForge app has a world open. Close it, then import again."
        );
    }
}
