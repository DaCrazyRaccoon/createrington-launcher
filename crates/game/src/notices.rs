use serde::{Deserialize, Serialize};

/// How a new version of the launcher reaches the player: offered in the sidebar, or installed on the start screen before the launcher opens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum LauncherUpdates {
    #[default]
    Ask,
    Automatic,
}

impl LauncherUpdates {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Something the launcher tells the player about, in a toast inside the window or in a desktop notification outside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum Notice {
    /// An install, update or repair finished.
    Finished,
    /// A newer launcher, modpack or content is available.
    Update,
    /// The game ended with a crash.
    Crash,
    /// An install, update or repair failed.
    Failure,
}

/// Which notices the player wants, and whether they also leave the window as desktop notifications.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Notifications {
    pub finished: bool,
    pub updates: bool,
    pub crashes: bool,
    pub failures: bool,
    pub desktop: bool,
}

impl Notifications {
    /// Whether `notice` is wanted at all.
    pub fn wants(&self, notice: Notice) -> bool {
        match notice {
            Notice::Finished => self.finished,
            Notice::Update => self.updates,
            Notice::Crash => self.crashes,
            Notice::Failure => self.failures,
        }
    }

    /// Whether `notice` becomes a desktop notification while the window is in the background.
    pub fn shows_on_desktop(&self, notice: Notice) -> bool {
        self.desktop && self.wants(notice)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL: Notifications = Notifications {
        finished: true,
        updates: true,
        crashes: true,
        failures: true,
        desktop: true,
    };

    #[test]
    fn a_notice_switched_off_reaches_neither_the_window_nor_the_desktop() {
        let quiet = Notifications {
            crashes: false,
            ..ALL
        };

        assert!(!quiet.wants(Notice::Crash));
        assert!(!quiet.shows_on_desktop(Notice::Crash));
        assert!(quiet.shows_on_desktop(Notice::Failure));
    }

    #[test]
    fn desktop_off_keeps_every_notice_inside_the_window() {
        let inside = Notifications {
            desktop: false,
            ..ALL
        };

        for notice in [
            Notice::Finished,
            Notice::Update,
            Notice::Crash,
            Notice::Failure,
        ] {
            assert!(inside.wants(notice));
            assert!(!inside.shows_on_desktop(notice));
        }
    }
}
