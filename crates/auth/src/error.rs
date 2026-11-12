use serde::Serialize;

/// Everything that can stop a sign-in. The display text is written for the player.
#[derive(Debug, thiserror::Error)]
pub enum AuthError {
    #[error("This build was made without a Microsoft client id, so sign-in is unavailable.")]
    NotConfigured,
    #[error("A sign-in is already waiting in your browser.")]
    InProgress,
    #[error("Sign-in was cancelled.")]
    Cancelled,
    #[error("Sign-in timed out. Try again and finish it in the browser window.")]
    TimedOut,
    #[error("Could not open your browser.")]
    Browser(String),
    #[error("Microsoft did not complete the sign-in. Try again.")]
    Denied {
        error: String,
        description: Option<String>,
    },
    #[error("The sign-in response could not be verified. Try again.")]
    Redirect(RedirectError),
    #[error("Your sign-in has expired. Sign in again.")]
    SessionExpired,
    #[error(transparent)]
    Xsts(#[from] XstsError),
    #[error("This Microsoft account does not own Minecraft: Java Edition.")]
    NotOwned,
    #[error("Could not reach the sign-in servers. Check your connection and try again.")]
    Network(#[source] reqwest::Error),
    #[error("The sign-in servers answered in a form this launcher does not understand. Check for a launcher update.")]
    Response(#[source] reqwest::Error),
    #[error("{service} answered with an unexpected error ({status}).")]
    Service { service: &'static str, status: u16 },
    #[error(transparent)]
    Store(#[from] StoreError),
    #[error("Could not start the local sign-in listener.")]
    Listener(#[from] std::io::Error),
    #[error("Could not generate the sign-in challenge.")]
    Random,
    #[error("Could not reach Createrington. Try again in a moment.")]
    AppUnavailable,
    #[error("Multiplayer is turned off for this account. Allow it in your Xbox privacy settings, then try again.")]
    MultiplayerDisabled,
    #[error("This Minecraft account is banned from multiplayer.")]
    MultiplayerBanned,
    #[error(
        "This version of the launcher is no longer supported. Update the launcher to continue."
    )]
    UpdateRequired,
    #[error("That account is no longer signed in on this computer.")]
    UnknownAccount,
    #[error("Wait for the downloads to finish before switching accounts.")]
    Downloading,
    #[error("Microsoft cannot be reached and the last sign-in on this computer is more than a day old. Connect to the internet, then try again.")]
    OfflineTooLong,
}

/// What an `AuthError` is to the window, which branches on it. Travels in kebab-case, `NotOwned` as `not-owned`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum AuthFailureKind {
    NotConfigured,
    InProgress,
    Cancelled,
    TimedOut,
    Browser,
    Denied,
    Redirect,
    SessionExpired,
    NoXboxProfile,
    RegionNotSupported,
    AdultVerification,
    ChildAccount,
    Xbox,
    NotOwned,
    Network,
    Response,
    Service,
    Store,
    Listener,
    Random,
    AppUnavailable,
    MultiplayerDisabled,
    MultiplayerBanned,
    UpdateRequired,
    UnknownAccount,
    Downloading,
    OfflineTooLong,
}

impl AuthError {
    /// Stable identifier the UI can branch on.
    pub fn kind(&self) -> AuthFailureKind {
        use AuthFailureKind as Kind;
        match self {
            Self::NotConfigured => Kind::NotConfigured,
            Self::InProgress => Kind::InProgress,
            Self::Cancelled => Kind::Cancelled,
            Self::TimedOut => Kind::TimedOut,
            Self::Browser(_) => Kind::Browser,
            Self::Denied { .. } => Kind::Denied,
            Self::Redirect(_) => Kind::Redirect,
            Self::SessionExpired => Kind::SessionExpired,
            Self::Xsts(XstsError::NoXboxProfile) => Kind::NoXboxProfile,
            Self::Xsts(XstsError::RegionNotSupported) => Kind::RegionNotSupported,
            Self::Xsts(XstsError::AdultVerification) => Kind::AdultVerification,
            Self::Xsts(XstsError::ChildAccount) => Kind::ChildAccount,
            Self::Xsts(XstsError::Other(_)) => Kind::Xbox,
            Self::NotOwned => Kind::NotOwned,
            Self::Network(_) => Kind::Network,
            Self::Response(_) => Kind::Response,
            Self::Service { .. } => Kind::Service,
            Self::Store(_) => Kind::Store,
            Self::Listener(_) => Kind::Listener,
            Self::Random => Kind::Random,
            Self::AppUnavailable => Kind::AppUnavailable,
            Self::MultiplayerDisabled => Kind::MultiplayerDisabled,
            Self::MultiplayerBanned => Kind::MultiplayerBanned,
            Self::UpdateRequired => Kind::UpdateRequired,
            Self::UnknownAccount => Kind::UnknownAccount,
            Self::Downloading => Kind::Downloading,
            Self::OfflineTooLong => Kind::OfflineTooLong,
        }
    }

    pub(crate) fn detail(&self) -> String {
        match self {
            Self::Browser(reason) => reason.clone(),
            Self::Denied { error, description } => match description {
                Some(description) => format!("{error}: {description}"),
                None => error.clone(),
            },
            Self::Redirect(error) => error.to_string(),
            other => {
                let mut causes = Vec::new();
                let mut source = std::error::Error::source(other);
                while let Some(cause) = source {
                    causes.push(cause.to_string());
                    source = cause.source();
                }
                if causes.is_empty() {
                    other.to_string()
                } else {
                    causes.join(": ")
                }
            }
        }
    }

    pub(crate) fn is_expected(&self) -> bool {
        matches!(
            self,
            Self::InProgress | Self::Cancelled | Self::UpdateRequired
        )
    }

    pub(crate) async fn service(service: &'static str, response: reqwest::Response) -> Self {
        let status = response.status().as_u16();
        let body = response.text().await.unwrap_or_default();
        log_service_failure(service, status, &body);
        Self::Service { service, status }
    }

    /// True when the service could not be reached or failed on its own side, so the stored sign-in still holds.
    pub(crate) fn is_unreachable(&self) -> bool {
        match self {
            Self::Network(_) => true,
            Self::Service { status, .. } => *status >= 500 || matches!(status, 408 | 429),
            _ => false,
        }
    }

    /// True when the stored refresh token must not be kept.
    pub(crate) fn invalidates_stored_token(&self) -> bool {
        matches!(
            self,
            Self::Cancelled | Self::SessionExpired | Self::Xsts(_) | Self::NotOwned
        )
    }
}

const LOGGED_BODY_CHARS: usize = 500;

pub(crate) fn log_service_failure(service: &str, status: u16, body: &str) {
    let excerpt: String = body
        .chars()
        .take(LOGGED_BODY_CHARS)
        .map(|character| {
            if character.is_control() {
                ' '
            } else {
                character
            }
        })
        .collect();
    log::warn!("{service} answered {status}: {excerpt}");
}

impl From<reqwest::Error> for AuthError {
    fn from(error: reqwest::Error) -> Self {
        if error.is_decode() {
            Self::Response(error)
        } else {
            Self::Network(error)
        }
    }
}

impl From<RedirectError> for AuthError {
    fn from(error: RedirectError) -> Self {
        match error {
            RedirectError::Denied { error, description } => Self::Denied { error, description },
            other => Self::Redirect(other),
        }
    }
}

/// Why the request that reached the loopback listener was not accepted.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RedirectError {
    #[error("the request is not a valid redirect")]
    Malformed,
    #[error("the state does not match this sign-in")]
    StateMismatch,
    #[error("the redirect carries no authorization code")]
    MissingCode,
    #[error("Microsoft answered with {error}")]
    Denied {
        error: String,
        description: Option<String>,
    },
}

/// XSTS refusals, identified by the `XErr` code in the response body.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum XstsError {
    #[error(
        "This Microsoft account has no Xbox profile. Create one at xbox.com, then sign in again."
    )]
    NoXboxProfile,
    #[error("Xbox Live is not available in the country or region of this account.")]
    RegionNotSupported,
    #[error("This account needs adult verification at xbox.com before it can sign in.")]
    AdultVerification,
    #[error("This is a child account. An adult has to add it to a Microsoft family before it can sign in.")]
    ChildAccount,
    #[error("Xbox Live refused the sign-in (error {0}).")]
    Other(u64),
}

impl XstsError {
    pub fn from_xerr(code: u64) -> Self {
        match code {
            2148916233 => Self::NoXboxProfile,
            2148916235 => Self::RegionNotSupported,
            2148916236 | 2148916237 => Self::AdultVerification,
            2148916238 => Self::ChildAccount,
            other => Self::Other(other),
        }
    }
}

/// Why what the sign-in keeps on this computer could not be read or written. The message is for the player, the cause for the log.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    #[error("Could not use the system credential store.")]
    Failed(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("No keyring answered on this desktop. Install GNOME Keyring or turn on the KWallet Secret Service, sign in to the desktop again, and open the launcher.")]
    NoProvider(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("The keyring of this desktop is locked. Unlock it, then try again.")]
    Locked(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("Could not read or save your sign-in on this computer.")]
    File(#[source] Box<dyn std::error::Error + Send + Sync>),
}

/// What the UI receives when a command fails. Carries no token and no raw response.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct AuthFailure {
    pub kind: AuthFailureKind,
    pub message: String,
}

impl From<AuthError> for AuthFailure {
    fn from(error: AuthError) -> Self {
        Self {
            kind: error.kind(),
            message: error.to_string(),
        }
    }
}

/// Why there is nobody to start the game as.
#[derive(Debug, thiserror::Error)]
pub enum PlayerError {
    /// Nobody is signed in, or the sign-in had run out and could not be renewed.
    #[error("Your sign-in has expired. Sign in again to play.")]
    SignedOut,
    /// Renewing the sign-in failed and ended it: the player signs in again, and reads why.
    #[error(transparent)]
    Lost(AuthError),
    /// Renewing the sign-in failed while the player stays signed in: what failed is the reason, not the sign-in.
    #[error(transparent)]
    Renewal(AuthError),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_xsts_codes_map_to_their_own_variant() {
        assert_eq!(XstsError::from_xerr(2148916233), XstsError::NoXboxProfile);
        assert_eq!(
            XstsError::from_xerr(2148916235),
            XstsError::RegionNotSupported
        );
        assert_eq!(
            XstsError::from_xerr(2148916236),
            XstsError::AdultVerification
        );
        assert_eq!(
            XstsError::from_xerr(2148916237),
            XstsError::AdultVerification
        );
        assert_eq!(XstsError::from_xerr(2148916238), XstsError::ChildAccount);
    }

    #[test]
    fn unknown_xsts_code_keeps_its_number() {
        let error = XstsError::from_xerr(2148916299);
        assert_eq!(error, XstsError::Other(2148916299));
        assert!(error.to_string().contains("2148916299"));
    }

    #[test]
    fn each_known_failure_has_its_own_kind_and_message() {
        let failures: Vec<AuthFailure> = [
            AuthError::Xsts(XstsError::NoXboxProfile),
            AuthError::Xsts(XstsError::RegionNotSupported),
            AuthError::Xsts(XstsError::AdultVerification),
            AuthError::Xsts(XstsError::ChildAccount),
            AuthError::NotOwned,
        ]
        .into_iter()
        .map(AuthFailure::from)
        .collect();

        let kinds: Vec<_> = failures.iter().map(|failure| failure.kind).collect();
        assert_eq!(
            kinds,
            [
                AuthFailureKind::NoXboxProfile,
                AuthFailureKind::RegionNotSupported,
                AuthFailureKind::AdultVerification,
                AuthFailureKind::ChildAccount,
                AuthFailureKind::NotOwned,
            ]
        );
        assert_eq!(
            serde_json::to_value(AuthFailureKind::NoXboxProfile).unwrap(),
            "no-xbox-profile"
        );
        for (index, failure) in failures.iter().enumerate() {
            assert!(!failure.message.is_empty());
            assert!(failures[index + 1..]
                .iter()
                .all(|other| other.message != failure.message));
        }
    }

    #[test]
    fn account_level_failures_invalidate_the_stored_token() {
        assert!(AuthError::SessionExpired.invalidates_stored_token());
        assert!(AuthError::Cancelled.invalidates_stored_token());
        assert!(AuthError::NotOwned.invalidates_stored_token());
        assert!(AuthError::Xsts(XstsError::ChildAccount).invalidates_stored_token());
        assert!(!AuthError::AppUnavailable.invalidates_stored_token());
        assert!(!AuthError::TimedOut.invalidates_stored_token());
        assert!(!AuthError::Service {
            service: "Xbox Live",
            status: 503
        }
        .invalidates_stored_token());
    }

    #[test]
    fn only_a_service_that_is_down_counts_as_unreachable() {
        let service = |status| AuthError::Service {
            service: "Xbox Live",
            status,
        };
        assert!(service(503).is_unreachable());
        assert!(service(500).is_unreachable());
        assert!(service(429).is_unreachable());
        assert!(service(408).is_unreachable());
        assert!(!service(401).is_unreachable());
        assert!(!service(400).is_unreachable());
        assert!(!AuthError::SessionExpired.is_unreachable());
        assert!(!AuthError::NotOwned.is_unreachable());
        assert!(!AuthError::AppUnavailable.is_unreachable());
    }

    #[tokio::test]
    async fn unreadable_response_is_not_blamed_on_the_connection() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let _ = stream.read(&mut [0u8; 1024]).await;
            let response = "HTTP/1.1 200 OK\r\nContent-Length: 4\r\nConnection: close\r\n\r\nnope";
            stream.write_all(response.as_bytes()).await.unwrap();
        });

        let response = reqwest::get(format!("http://{address}")).await.unwrap();
        let error = response.json::<serde_json::Value>().await.unwrap_err();
        assert_eq!(AuthError::from(error).kind(), AuthFailureKind::Response);

        let error = reqwest::get(format!("http://{address}")).await.unwrap_err();
        let error = AuthError::from(error);
        assert_eq!(error.kind(), AuthFailureKind::Network);
        assert!(error.is_unreachable());
    }

    #[test]
    fn denied_redirect_becomes_a_denied_sign_in() {
        let error = AuthError::from(RedirectError::Denied {
            error: "access_denied".into(),
            description: None,
        });
        assert_eq!(error.kind(), AuthFailureKind::Denied);
        assert_eq!(
            AuthError::from(RedirectError::StateMismatch).kind(),
            AuthFailureKind::Redirect
        );
    }

    #[test]
    fn detail_keeps_what_the_player_message_drops() {
        let denied = AuthError::Denied {
            error: "access_denied".into(),
            description: Some("The user denied access".into()),
        };
        assert_eq!(denied.detail(), "access_denied: The user denied access");
        assert!(!denied.to_string().contains("access_denied"));

        let store = AuthError::Store(StoreError::Failed("keyring is locked".into()));
        assert_eq!(store.detail(), "keyring is locked");
        let missing = AuthError::Store(StoreError::NoProvider("no secret service".into()));
        assert!(missing.to_string().contains("GNOME Keyring"));
        assert_eq!(missing.detail(), "no secret service");
        let locked = AuthError::Store(StoreError::Locked("collection locked".into()));
        assert!(locked.to_string().contains("Unlock it"));
        assert_eq!(locked.detail(), "collection locked");
        let file = AuthError::Store(StoreError::File("the disk is full".into()));
        assert!(!file.to_string().contains("credential store"));
        assert_eq!(file.detail(), "the disk is full");

        assert_eq!(
            AuthError::Redirect(RedirectError::StateMismatch).detail(),
            "the state does not match this sign-in"
        );
        assert_eq!(
            AuthError::NotOwned.detail(),
            AuthError::NotOwned.to_string()
        );
    }

    #[test]
    fn failure_serialises_kind_and_message_only() {
        let value = serde_json::to_value(AuthFailure::from(AuthError::NotOwned)).unwrap();
        assert_eq!(value["kind"], "not-owned");
        assert_eq!(value.as_object().unwrap().len(), 2);
    }
}
