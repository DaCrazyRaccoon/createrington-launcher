use std::time::Duration;

pub(crate) const EXPIRY_MARGIN: Duration = Duration::from_secs(60);
pub(crate) const LONGEST_SESSION: Duration = Duration::from_secs(24 * 60 * 60);
