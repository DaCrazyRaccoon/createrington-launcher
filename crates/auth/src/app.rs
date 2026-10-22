use std::time::{Duration, Instant};

use launcher_api::{ApiError, ErrorCode, SessionData};

use crate::{
    error::AuthError,
    membership::{plain_uuid, Membership},
};

const EXPIRY_MARGIN: Duration = Duration::from_secs(60);
/// An app session lasts this long at most, whatever the app says: an absurd lifetime would overflow the clock.
const LONGEST_LIFETIME: Duration = Duration::from_secs(24 * 60 * 60);

pub enum AppAnswer {
    Member(SessionData),
    NotAMember,
    Banned,
    /// The app no longer serves this build of the launcher.
    UpdateRequired,
    Unavailable,
}

impl From<Result<SessionData, ApiError>> for AppAnswer {
    fn from(result: Result<SessionData, ApiError>) -> Self {
        match result {
            Ok(session) => Self::Member(session),
            Err(error) => error.into(),
        }
    }
}

impl From<ApiError> for AppAnswer {
    fn from(error: ApiError) -> Self {
        match error.code() {
            Some(ErrorCode::NotAMember) => Self::NotAMember,
            Some(ErrorCode::Banned) => Self::Banned,
            Some(ErrorCode::UpdateRequired) => Self::UpdateRequired,
            _ => {
                if let ApiError::Network(source) | ApiError::Response(source) = &error {
                    log::warn!("{error}: {source}");
                }
                Self::Unavailable
            }
        }
    }
}

pub struct AppAccess {
    pub access_token: String,
    pub refresh_token: String,
    expires_at: Instant,
}

impl AppAccess {
    pub fn is_valid(&self) -> bool {
        Instant::now() + EXPIRY_MARGIN < self.expires_at
    }
}

impl From<SessionData> for AppAccess {
    fn from(session: SessionData) -> Self {
        Self {
            access_token: session.access_token,
            refresh_token: session.refresh_token,
            expires_at: Instant::now()
                + Duration::from_secs(session.expires_in).min(LONGEST_LIFETIME),
        }
    }
}

pub fn bind(uuid: &str, refresh_token: &str) -> String {
    format!("{}:{refresh_token}", plain_uuid(uuid))
}

pub fn refresh_token_of(entry: &str, uuid: &str) -> Option<String> {
    let (owner, refresh_token) = entry.split_once(':')?;
    (owner == plain_uuid(uuid)).then(|| refresh_token.to_owned())
}

pub fn refresh_token_in(entry: &str) -> Option<&str> {
    entry
        .split_once(':')
        .map(|(_, refresh_token)| refresh_token)
}

pub fn same_player(uuid: &str, other: &str) -> bool {
    plain_uuid(uuid) == plain_uuid(other)
}

/// What the app's answer makes of the player: the verdict, the app session a member gets, and whether the app answered at all this time.
pub struct Admitted {
    pub membership: Membership,
    pub access: Option<AppAccess>,
    pub reachable: bool,
}

/// The one rule on who may use the launcher: every verified Minecraft account gets in. A member
/// gets an app session, everybody else none, and while the app cannot be asked the player
/// starts from `remembered`, the app's last verdict on this account.
pub fn admit(answer: AppAnswer, remembered: Membership) -> Result<Admitted, AuthError> {
    let (membership, access, reachable) = match answer {
        AppAnswer::Member(session) => (Membership::Member, Some(session.into()), true),
        AppAnswer::NotAMember => (Membership::NotAMember, None, true),
        AppAnswer::Banned => (Membership::Banned, None, true),
        AppAnswer::UpdateRequired => return Err(AuthError::UpdateRequired),
        AppAnswer::Unavailable => (remembered, None, false),
    };
    Ok(Admitted {
        membership,
        access,
        reachable,
    })
}

#[cfg(test)]
mod tests {
    use launcher_api::Player;

    use super::*;

    fn session(expires_in: u64) -> SessionData {
        SessionData {
            access_token: "access".into(),
            expires_in,
            refresh_token: "refresh".into(),
            player: Player {
                minecraft_uuid: "01234567-89ab-cdef-0123-456789abcdef".into(),
                minecraft_username: "Steve".into(),
            },
        }
    }

    fn refused(status: u16, code: Option<ErrorCode>) -> ApiError {
        ApiError::Refused {
            status,
            code,
            message: String::new(),
            retry_after: None,
        }
    }

    const VERDICTS: [Membership; 4] = [
        Membership::Member,
        Membership::NotAMember,
        Membership::Banned,
        Membership::Unknown,
    ];

    #[test]
    fn member_gets_an_app_session_whatever_was_remembered() {
        for remembered in VERDICTS {
            let admitted = admit(AppAnswer::Member(session(900)), remembered).unwrap();
            assert_eq!(admitted.membership, Membership::Member);
            assert!(admitted.reachable);
            let access = admitted.access.unwrap();
            assert_eq!(access.access_token, "access");
            assert_eq!(access.refresh_token, "refresh");
            assert!(access.is_valid());
        }
    }

    #[test]
    fn an_absurd_lifetime_from_the_app_is_cut_short_instead_of_overflowing_the_clock() {
        let access = AppAccess::from(session(u64::MAX));

        assert!(access.is_valid());
        assert!(access.expires_at <= Instant::now() + LONGEST_LIFETIME);
    }

    #[test]
    fn definite_refusal_lets_the_player_in_without_an_app_session() {
        for remembered in VERDICTS {
            let admitted = admit(AppAnswer::NotAMember, remembered).unwrap();
            assert_eq!(admitted.membership, Membership::NotAMember);
            assert!(admitted.access.is_none());
            assert!(admitted.reachable);
            let admitted = admit(AppAnswer::Banned, remembered).unwrap();
            assert_eq!(admitted.membership, Membership::Banned);
            assert!(admitted.access.is_none());
            assert!(admitted.reachable);
        }
    }

    #[test]
    fn outdated_launcher_is_kept_out_whatever_was_remembered() {
        for remembered in VERDICTS {
            assert!(matches!(
                admit(AppAnswer::UpdateRequired, remembered),
                Err(AuthError::UpdateRequired)
            ));
        }
        assert!(matches!(
            AppAnswer::from(Err(ApiError::UpdateRequired)),
            AppAnswer::UpdateRequired
        ));
        assert!(!AuthError::UpdateRequired.invalidates_stored_token());
    }

    #[test]
    fn unreachable_app_lets_the_player_in_with_the_last_verdict() {
        for remembered in VERDICTS {
            let admitted = admit(AppAnswer::Unavailable, remembered).unwrap();
            assert_eq!(admitted.membership, remembered);
            assert!(admitted.access.is_none());
            assert!(!admitted.reachable);
        }
    }

    #[test]
    fn only_membership_answers_are_definite() {
        let not_a_member = refused(403, Some(ErrorCode::NotAMember));
        assert!(matches!(
            AppAnswer::from(Err(not_a_member)),
            AppAnswer::NotAMember
        ));
        let banned = refused(403, Some(ErrorCode::Banned));
        assert!(matches!(AppAnswer::from(Err(banned)), AppAnswer::Banned));

        let unclear = [
            refused(503, Some(ErrorCode::MojangUnavailable)),
            refused(401, Some(ErrorCode::InvalidClaim)),
            refused(401, Some(ErrorCode::InvalidChallenge)),
            refused(403, Some(ErrorCode::Unknown)),
            refused(429, None),
            refused(404, None),
            refused(500, None),
        ];
        for error in unclear {
            assert!(matches!(
                AppAnswer::from(Err(error)),
                AppAnswer::Unavailable
            ));
        }
    }

    #[test]
    fn stored_token_is_only_handed_to_the_player_it_belongs_to() {
        let entry = bind("01234567-89AB-cdef-0123-456789abcdef", "refresh");
        assert_eq!(entry, "0123456789abcdef0123456789abcdef:refresh");
        assert_eq!(
            refresh_token_of(&entry, "0123456789abcdef0123456789abcdef").as_deref(),
            Some("refresh")
        );
        assert_eq!(
            refresh_token_of(&entry, "ffffffffffffffffffffffffffffffff"),
            None
        );
        assert_eq!(refresh_token_of("refresh", "refresh"), None);
        assert_eq!(refresh_token_in(&entry), Some("refresh"));
    }

    #[test]
    fn player_ids_match_with_or_without_dashes() {
        assert!(same_player(
            "01234567-89ab-cdef-0123-456789abcdef",
            "0123456789ABCDEF0123456789abcdef"
        ));
        assert!(!same_player("abc", "abd"));
    }

    #[test]
    fn access_token_close_to_its_end_is_not_used() {
        assert!(!AppAccess::from(session(30)).is_valid());
    }
}
