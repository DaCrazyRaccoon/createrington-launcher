use std::time::Duration;

use reqwest::{header::RETRY_AFTER, Response};

pub(crate) const RETRIES: u32 = 3;
const FIRST_WAIT: Duration = Duration::from_secs(2);
const LONGEST_WAIT: Duration = Duration::from_secs(30);

/// How long to wait before each retry of a request.
#[derive(Clone, Copy)]
pub(crate) struct Waits {
    first: Duration,
    longest: Duration,
}

impl Waits {
    pub(crate) fn new() -> Self {
        Self {
            first: FIRST_WAIT,
            longest: LONGEST_WAIT,
        }
    }

    #[cfg(test)]
    pub(crate) fn for_tests() -> Self {
        Self {
            first: Duration::from_millis(1),
            longest: Duration::from_secs(1),
        }
    }

    /// The wait before retry number `retry`, counted from 1: what the server asked for, or else a wait that doubles with every retry. Never shorter than the first wait and never longer than the longest.
    pub(crate) fn before(&self, retry: u32, asked: Option<Duration>) -> Duration {
        let doublings = retry.saturating_sub(1);
        let grown = self.first.saturating_mul(2u32.saturating_pow(doublings));
        asked
            .map_or(grown, |asked| asked.max(self.first))
            .min(self.longest)
    }
}

/// A failed request, with the wait its server asked for before the next one.
pub(crate) struct Failed<E> {
    pub(crate) error: E,
    pub(crate) asked: Option<Duration>,
}

impl<E> From<E> for Failed<E> {
    fn from(error: E) -> Self {
        Self { error, asked: None }
    }
}

/// Whether a request that was answered with `status` can succeed when it is sent again.
pub(crate) fn is_temporary(status: u16) -> bool {
    matches!(status, 408 | 425 | 429 | 500..=599)
}

/// The wait a server asks for with `Retry-After`. Only the form in seconds is read, a date counts as not asked.
pub(crate) fn asked_wait(response: &Response) -> Option<Duration> {
    let seconds = response.headers().get(RETRY_AFTER)?.to_str().ok()?;
    seconds.trim().parse().ok().map(Duration::from_secs)
}

#[cfg(test)]
mod tests {
    use super::*;

    const WAITS: Waits = Waits {
        first: Duration::from_secs(2),
        longest: Duration::from_secs(30),
    };

    #[test]
    fn wait_doubles_with_every_retry_up_to_the_longest() {
        assert_eq!(WAITS.before(1, None), Duration::from_secs(2));
        assert_eq!(WAITS.before(2, None), Duration::from_secs(4));
        assert_eq!(WAITS.before(3, None), Duration::from_secs(8));
        assert_eq!(WAITS.before(5, None), Duration::from_secs(30));
        assert_eq!(WAITS.before(u32::MAX, None), Duration::from_secs(30));
    }

    #[test]
    fn wait_the_server_asks_for_is_kept_between_the_first_and_the_longest() {
        let asked = |seconds| Some(Duration::from_secs(seconds));
        assert_eq!(WAITS.before(1, asked(11)), Duration::from_secs(11));
        assert_eq!(WAITS.before(3, asked(3)), Duration::from_secs(3));
        assert_eq!(WAITS.before(3, asked(0)), Duration::from_secs(2));
        assert_eq!(WAITS.before(1, asked(3600)), Duration::from_secs(30));
    }

    #[test]
    fn only_a_refusal_that_can_pass_is_temporary() {
        for status in [408, 425, 429, 500, 502, 503, 504, 599] {
            assert!(is_temporary(status), "{status}");
        }
        for status in [400, 401, 403, 404, 410, 418, 451] {
            assert!(!is_temporary(status), "{status}");
        }
    }
}
