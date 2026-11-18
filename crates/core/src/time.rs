use std::time::{SystemTime, UNIX_EPOCH};

/// The moment in seconds since 1970. Zero for a moment before that.
pub fn seconds_at(moment: SystemTime) -> u64 {
    moment
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

/// Now in seconds since 1970, by the clock of this computer.
pub fn seconds_now() -> u64 {
    seconds_at(SystemTime::now())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_moment_is_counted_from_1970() {
        assert_eq!(seconds_at(UNIX_EPOCH), 0);
        let moment = UNIX_EPOCH + Duration::from_millis(1_700_000_000_999);
        assert_eq!(seconds_at(moment), 1_700_000_000);
    }

    #[test]
    fn a_moment_before_1970_counts_as_its_start() {
        assert_eq!(seconds_at(UNIX_EPOCH - Duration::from_secs(60)), 0);
    }

    #[test]
    fn now_is_after_the_day_this_was_written() {
        assert!(seconds_now() > 1_790_000_000);
    }
}
