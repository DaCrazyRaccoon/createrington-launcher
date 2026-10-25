use std::time::Duration;

use serde::Deserialize;

/// The `code` of an error answer from the launcher endpoints of the main app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    AuthRequired,
    TokenExpired,
    InvalidToken,
    InvalidChallenge,
    InvalidClaim,
    NotAMember,
    Banned,
    InvalidRefreshToken,
    MojangUnavailable,
    /// The app offers no pack by this slug, or no longer does.
    PackNotFound,
    PackUnavailable,
    FileSourcesUnavailable,
    UpdateRequired,
    ContentUnavailable,
    ProjectNotFound,
    FileNotFound,
    /// A code this launcher version does not know.
    #[serde(other)]
    Unknown,
}

/// Why a call to the main app did not produce an answer the launcher can use.
#[derive(Debug, thiserror::Error)]
pub enum ApiError {
    #[error("the app could not be reached")]
    Network(#[source] reqwest::Error),
    /// Nobody is signed in at the app right now, for example because it was down when the player signed in.
    #[error("there is no session of the app")]
    NoSession,
    /// The player is no longer signed in. `code` is the app's reason when it gave one.
    #[error("the player is no longer signed in")]
    SignedOut { code: Option<ErrorCode> },
    #[error("the app answered in a form this launcher does not understand")]
    Response(#[source] reqwest::Error),
    #[error("the app refused the request ({status})")]
    Refused {
        status: u16,
        /// `None` when the answer carried no code, as for a rate limit or a server error.
        code: Option<ErrorCode>,
        message: String,
        /// The wait the app asked for before the next request, from the `Retry-After` of a rate limit.
        retry_after: Option<Duration>,
    },
    /// The app no longer serves this version of the launcher. Only an update helps.
    #[error("the app no longer serves this version of the launcher")]
    UpdateRequired,
}

impl ApiError {
    pub fn code(&self) -> Option<ErrorCode> {
        match self {
            Self::Refused { code, .. } | Self::SignedOut { code } => *code,
            Self::UpdateRequired => Some(ErrorCode::UpdateRequired),
            Self::Network(_) | Self::NoSession | Self::Response(_) => None,
        }
    }
}

impl From<reqwest::Error> for ApiError {
    fn from(error: reqwest::Error) -> Self {
        if error.is_decode() {
            Self::Response(error)
        } else {
            Self::Network(error)
        }
    }
}

#[derive(Deserialize)]
pub(crate) struct ErrorBody {
    #[serde(default)]
    pub message: String,
    #[serde(default)]
    pub error: ErrorDetail,
}

#[derive(Default, Deserialize)]
pub(crate) struct ErrorDetail {
    pub code: Option<ErrorCode>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_answer_is_read_with_its_code() {
        let body = r#"{"success":false,"message":"This Minecraft account is not a Createrington member","error":{"message":"This Minecraft account is not a Createrington member","statusCode":403,"code":"NOT_A_MEMBER"}}"#;
        let body: ErrorBody = serde_json::from_str(body).unwrap();
        assert_eq!(body.error.code, Some(ErrorCode::NotAMember));
        assert_eq!(
            body.message,
            "This Minecraft account is not a Createrington member"
        );
    }

    #[test]
    fn every_code_of_the_app_is_known() {
        let codes = [
            ("AUTH_REQUIRED", ErrorCode::AuthRequired),
            ("TOKEN_EXPIRED", ErrorCode::TokenExpired),
            ("INVALID_TOKEN", ErrorCode::InvalidToken),
            ("INVALID_CHALLENGE", ErrorCode::InvalidChallenge),
            ("INVALID_CLAIM", ErrorCode::InvalidClaim),
            ("NOT_A_MEMBER", ErrorCode::NotAMember),
            ("BANNED", ErrorCode::Banned),
            ("INVALID_REFRESH_TOKEN", ErrorCode::InvalidRefreshToken),
            ("MOJANG_UNAVAILABLE", ErrorCode::MojangUnavailable),
            ("PACK_NOT_FOUND", ErrorCode::PackNotFound),
            ("PACK_UNAVAILABLE", ErrorCode::PackUnavailable),
            (
                "FILE_SOURCES_UNAVAILABLE",
                ErrorCode::FileSourcesUnavailable,
            ),
            ("UPDATE_REQUIRED", ErrorCode::UpdateRequired),
        ];
        for (text, code) in codes {
            let parsed: ErrorCode = serde_json::from_str(&format!("\"{text}\"")).unwrap();
            assert_eq!(parsed, code);
        }
    }

    #[test]
    fn answer_without_a_code_or_with_a_new_one_is_still_read() {
        let rate_limit = r#"{"success":false,"message":"Too many requests, please try again later.","error":{"message":"Too many requests, please try again later.","statusCode":429}}"#;
        let body: ErrorBody = serde_json::from_str(rate_limit).unwrap();
        assert_eq!(body.error.code, None);

        let newer =
            r#"{"success":false,"message":"x","error":{"statusCode":403,"code":"SOMETHING_NEW"}}"#;
        let body: ErrorBody = serde_json::from_str(newer).unwrap();
        assert_eq!(body.error.code, Some(ErrorCode::Unknown));
    }
}
