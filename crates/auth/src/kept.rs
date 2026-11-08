use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

/// No token of the chain lasts longer than this; a longer one in the keyring was not written by this launcher.
const LONGEST_LIFETIME: Duration = Duration::from_secs(30 * 24 * 60 * 60);
/// How far the clock may have gone back since a token was kept before the token is no longer trusted.
const CLOCK_SLACK: Duration = Duration::from_secs(5 * 60);

/// A token of the sign-in chain as the keyring keeps it between runs.
pub(crate) struct Kept {
    pub token: String,
    pub user_hash: Option<String>,
    /// How long it still lasts, zero when it has run out.
    pub left: Duration,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    token: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    user_hash: Option<String>,
    kept_at: u64,
    expires_at: u64,
}

/// The keyring entry of a token that lasts `lifetime` from now, `None` when the lifetime cannot be one.
pub(crate) fn entry(token: &str, user_hash: Option<&str>, lifetime: Duration) -> Option<String> {
    entry_at(token, user_hash, lifetime, SystemTime::now())
}

/// The token in a keyring entry, `None` when the entry is damaged or cannot be trusted.
pub(crate) fn read(entry: &str) -> Option<Kept> {
    read_at(entry, SystemTime::now())
}

fn entry_at(
    token: &str,
    user_hash: Option<&str>,
    lifetime: Duration,
    now: SystemTime,
) -> Option<String> {
    if token.is_empty() || lifetime.is_zero() || lifetime > LONGEST_LIFETIME {
        return None;
    }
    let kept_at = seconds(now)?;
    serde_json::to_string(&Entry {
        token: token.to_owned(),
        user_hash: user_hash.map(str::to_owned),
        kept_at,
        expires_at: kept_at.checked_add(lifetime.as_secs())?,
    })
    .ok()
}

fn read_at(entry: &str, now: SystemTime) -> Option<Kept> {
    let entry: Entry = serde_json::from_str(entry).ok()?;
    let now = seconds(now)?;
    let lifetime = entry.expires_at.checked_sub(entry.kept_at)?;
    if entry.token.is_empty()
        || lifetime > LONGEST_LIFETIME.as_secs()
        || entry.kept_at > now.saturating_add(CLOCK_SLACK.as_secs())
    {
        return None;
    }
    Some(Kept {
        token: entry.token,
        user_hash: entry.user_hash,
        left: Duration::from_secs(entry.expires_at.saturating_sub(now)),
    })
}

fn seconds(now: SystemTime) -> Option<u64> {
    now.duration_since(UNIX_EPOCH)
        .ok()
        .map(|since| since.as_secs())
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: Duration = Duration::from_secs(24 * 60 * 60);

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    #[test]
    fn a_kept_token_lasts_as_long_as_its_service_said() {
        let entry = entry_at("token", Some("hash"), DAY, at(1_000_000)).unwrap();

        let kept = read_at(&entry, at(1_000_000 + 3_600)).unwrap();
        assert_eq!(kept.token, "token");
        assert_eq!(kept.user_hash.as_deref(), Some("hash"));
        assert_eq!(kept.left, DAY - Duration::from_secs(3_600));

        let ran_out = read_at(&entry, at(1_000_000 + DAY.as_secs() + 1)).unwrap();
        assert_eq!(ran_out.left, Duration::ZERO);
    }

    #[test]
    fn a_token_kept_in_the_future_is_not_trusted() {
        let entry = entry_at("token", None, DAY, at(1_000_000)).unwrap();
        assert!(read_at(&entry, at(1_000_000 - 60)).is_some());
        assert!(read_at(&entry, at(1_000_000 - 3_600)).is_none());
    }

    #[test]
    fn a_lifetime_no_service_gives_is_refused() {
        assert!(entry_at("token", None, LONGEST_LIFETIME * 2, at(0)).is_none());
        assert!(entry_at("token", None, Duration::ZERO, at(0)).is_none());
        assert!(entry_at("", None, DAY, at(0)).is_none());
        assert!(entry_at("token", None, Duration::MAX, at(0)).is_none());
        let forged = r#"{"token":"t","keptAt":0,"expiresAt":99999999999}"#;
        assert!(read_at(forged, at(10)).is_none());
    }

    #[test]
    fn a_damaged_entry_holds_no_token() {
        assert!(read_at("refresh-token", at(0)).is_none());
        assert!(read_at(r#"{"token":"","keptAt":0,"expiresAt":9}"#, at(0)).is_none());
        assert!(read_at(r#"{"token":"t","keptAt":9,"expiresAt":0}"#, at(0)).is_none());
    }

    #[test]
    fn the_entry_is_camel_case_and_leaves_out_a_missing_user_hash() {
        let entry = entry_at("token", None, Duration::from_secs(60), at(100)).unwrap();
        assert_eq!(entry, r#"{"token":"token","keptAt":100,"expiresAt":160}"#);
    }
}
