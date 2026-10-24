use launcher_api::{ApiError, ProjectSource};

/// Why a site did not answer what was asked.
#[derive(Debug, thiserror::Error)]
pub enum ContentError {
    #[error("{} could not be reached", .site.name())]
    Network {
        site: ProjectSource,
        #[source]
        source: reqwest::Error,
    },
    /// The site could not be reached a moment ago and is left alone for a little while: no request was made.
    #[error("{} could not be reached", .site.name())]
    Unreachable { site: ProjectSource },
    /// The site, or the app in front of it, is not answering right now: a server error or a rate limit.
    #[error("{} is not answering right now ({status})", .site.name())]
    Unavailable { site: ProjectSource, status: u16 },
    #[error("{} has no such project or file", .site.name())]
    NotFound { site: ProjectSource },
    #[error("{} refused the request ({status})", .site.name())]
    Refused {
        site: ProjectSource,
        status: u16,
        message: String,
    },
    #[error("{} answered in a form this launcher does not understand", .site.name())]
    Response {
        site: ProjectSource,
        #[source]
        source: reqwest::Error,
    },
    /// The app could not be asked as this player: nobody is signed in, or the player was signed out.
    #[error("the player is not signed in at the app")]
    Session {
        site: ProjectSource,
        #[source]
        source: ApiError,
    },
    /// The app no longer serves this version of the launcher. Only an update helps.
    #[error("the app no longer serves this version of the launcher")]
    UpdateRequired { site: ProjectSource },
    /// The site did not accept the player's own API key.
    #[error("{} refused the API key", .site.name())]
    KeyRefused { site: ProjectSource },
    /// The player has no way to ask the site: they are not a member, so the app does not ask CurseForge for them, and they have no key of their own.
    #[error("{} needs an API key. Add yours in Settings.", .site.name())]
    NoAccess { site: ProjectSource },
}

impl ContentError {
    pub fn site(&self) -> &ProjectSource {
        match self {
            Self::Network { site, .. }
            | Self::Unreachable { site }
            | Self::Unavailable { site, .. }
            | Self::NotFound { site }
            | Self::Refused { site, .. }
            | Self::Response { site, .. }
            | Self::Session { site, .. }
            | Self::UpdateRequired { site }
            | Self::KeyRefused { site }
            | Self::NoAccess { site } => site,
        }
    }
}
