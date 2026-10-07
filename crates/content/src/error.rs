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
    /// The player is not signed in at the app, so CurseForge cannot be asked through it.
    #[error("the player is not signed in at the app")]
    Session {
        site: ProjectSource,
        #[source]
        source: ApiError,
    },
}

impl ContentError {
    pub fn site(&self) -> &ProjectSource {
        match self {
            Self::Network { site, .. }
            | Self::Unavailable { site, .. }
            | Self::NotFound { site }
            | Self::Refused { site, .. }
            | Self::Response { site, .. }
            | Self::Session { site, .. } => site,
        }
    }
}
