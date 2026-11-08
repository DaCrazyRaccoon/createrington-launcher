use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct StoredToken {
    access_token: String,
    expires_at: u64,
}

/// The last Minecraft access token of an account as the keyring keeps it, for a start while Microsoft cannot be reached.
pub(crate) fn entry(access_token: &str, lifetime: Duration) -> Option<String> {
    entry_at(access_token, lifetime, SystemTime::now())
}

/// The stored token and how long it still lasts, zero when it has run out.
pub(crate) fn read(entry: &str) -> Option<(String, Duration)> {
    read_at(entry, SystemTime::now())
}

fn entry_at(access_token: &str, lifetime: Duration, now: SystemTime) -> Option<String> {
    let expires_at = seconds(now)?.checked_add(lifetime.as_secs())?;
    serde_json::to_string(&StoredToken {
        access_token: access_token.to_owned(),
        expires_at,
    })
    .ok()
}

fn read_at(entry: &str, now: SystemTime) -> Option<(String, Duration)> {
    let stored: StoredToken = serde_json::from_str(entry).ok()?;
    if stored.access_token.is_empty() {
        return None;
    }
    let left = stored.expires_at.saturating_sub(seconds(now)?);
    Some((stored.access_token, Duration::from_secs(left)))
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
    fn a_stored_token_lasts_as_long_as_minecraft_said() {
        let entry = entry_at("minecraft-token", DAY, at(1_000)).unwrap();

        assert_eq!(
            read_at(&entry, at(1_000 + 3_600)),
            Some(("minecraft-token".into(), DAY - Duration::from_secs(3_600)))
        );
        assert_eq!(
            read_at(&entry, at(1_000 + DAY.as_secs() + 1)),
            Some(("minecraft-token".into(), Duration::ZERO))
        );
    }

    #[test]
    fn a_damaged_or_empty_entry_holds_no_token() {
        assert_eq!(read_at("refresh-token", at(0)), None);
        assert_eq!(read_at(r#"{"accessToken":"","expiresAt":9}"#, at(0)), None);
        assert_eq!(entry_at("token", Duration::MAX, at(1)), None);
    }

    #[test]
    fn the_entry_names_the_token_and_its_end_in_camel_case() {
        let entry = entry_at("token", Duration::from_secs(60), at(100)).unwrap();
        assert_eq!(entry, r#"{"accessToken":"token","expiresAt":160}"#);
    }
}
