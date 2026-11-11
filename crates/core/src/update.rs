use std::time::{Duration, Instant};

const APPIMAGE_SUFFIX: &str = ".AppImage";
const DEB_SUFFIX: &str = ".deb";

/// Lets through one of the many steps of something that moves fast, at most once per `every`: the first one, and then each one that comes that long after the last one let through.
#[derive(Debug)]
pub struct Pace {
    every: Duration,
    last: Option<Instant>,
}

impl Pace {
    pub fn new(every: Duration) -> Self {
        Self { every, last: None }
    }

    /// Whether the step at `now` goes through. One that does counts as the last one let through.
    pub fn is_due(&mut self, now: Instant) -> bool {
        let due = self
            .last
            .is_none_or(|last| now.saturating_duration_since(last) >= self.every);
        if due {
            self.last = Some(now);
        }
        due
    }
}

/// The address of the `.deb` published next to the AppImage an update names, for a launcher installed from a package that cannot replace itself. `None` when the address does not name an AppImage.
pub fn deb_next_to(appimage_url: &str) -> Option<String> {
    appimage_url
        .strip_suffix(APPIMAGE_SUFFIX)
        .map(|stem| format!("{stem}{DEB_SUFFIX}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_pace_lets_the_first_step_through_and_then_one_per_interval() {
        let mut pace = Pace::new(Duration::from_millis(100));
        let start = Instant::now();
        let at = |ms: u64| start + Duration::from_millis(ms);

        assert!(pace.is_due(at(0)));
        assert!(!pace.is_due(at(40)));
        assert!(!pace.is_due(at(99)));
        assert!(pace.is_due(at(100)));
        assert!(!pace.is_due(at(180)));
        assert!(pace.is_due(at(230)));
    }

    #[test]
    fn the_deb_is_named_like_the_appimage() {
        assert_eq!(
            deb_next_to(
                "https://maven.createrington.com/launcher/staging/0.2.0/createrington-launcher_0.2.0_amd64.AppImage"
            )
            .as_deref(),
            Some(
                "https://maven.createrington.com/launcher/staging/0.2.0/createrington-launcher_0.2.0_amd64.deb"
            )
        );
    }

    #[test]
    fn only_an_appimage_has_a_deb_next_to_it() {
        assert_eq!(
            deb_next_to("https://example.com/launcher_0.2.0_x64-setup.exe"),
            None
        );
        assert_eq!(deb_next_to("https://example.com/launcher.appimage"), None);
    }
}
