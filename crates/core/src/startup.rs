//! How long a start took, stamped by the shell and written to the log once, so a bug report carries it.

use std::{
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
    time::{Duration, Instant},
};

/// How the restore of the last session ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Restored {
    /// A player is signed in, so the window lists the instances next.
    SignedIn,
    /// Nobody is signed in: the window stays on the sign-in screen and lists nothing.
    SignedOut,
    /// The restore failed, and the window stays on the sign-in screen.
    Failed,
}

/// The points of one start, each counted from the process start and kept the first time it is reached.
#[derive(Debug)]
pub struct Startup {
    began: Instant,
    window: OnceLock<Duration>,
    session: OnceLock<(Duration, Restored)>,
    instances: OnceLock<Duration>,
    written: AtomicBool,
}

impl Startup {
    /// Starts counting. Call it first thing in `main`.
    pub fn begin() -> Self {
        Self {
            began: Instant::now(),
            window: OnceLock::new(),
            session: OnceLock::new(),
            instances: OnceLock::new(),
            written: AtomicBool::new(false),
        }
    }

    pub fn window_shown(&self) {
        let _ = self.window.set(self.began.elapsed());
        self.report();
    }

    pub fn session_restored(&self, restored: Restored) {
        let _ = self.session.set((self.began.elapsed(), restored));
        self.report();
    }

    pub fn instances_listed(&self) {
        let _ = self.instances.set(self.began.elapsed());
        self.report();
    }

    /// The line for the log, once every point this start can reach is stamped.
    pub fn summary(&self) -> Option<String> {
        let window = *self.window.get()?;
        let (session, restored) = *self.session.get()?;
        let session = match restored {
            Restored::SignedIn => {
                let instances = *self.instances.get()?;
                format!(
                    "session restored after {} ms, first instance list after {} ms",
                    session.as_millis(),
                    instances.as_millis()
                )
            }
            Restored::SignedOut => {
                format!("nobody signed in after {} ms", session.as_millis())
            }
            Restored::Failed => {
                format!("session not restored after {} ms", session.as_millis())
            }
        };
        Some(format!(
            "startup: window shown after {} ms, {session}",
            window.as_millis()
        ))
    }

    fn report(&self) {
        let Some(summary) = self.summary() else {
            return;
        };
        if !self.written.swap(true, Ordering::Relaxed) {
            log::info!("{summary}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stamped(startup: &Startup) -> bool {
        startup.written.load(Ordering::Relaxed)
    }

    #[test]
    fn a_signed_in_start_waits_for_the_instance_list() {
        let startup = Startup::begin();
        startup.window_shown();
        startup.session_restored(Restored::SignedIn);
        assert_eq!(startup.summary(), None);
        assert!(!stamped(&startup));

        startup.instances_listed();
        let summary = startup.summary().unwrap();
        assert!(summary.starts_with("startup: window shown after "));
        assert!(summary.contains(" ms, session restored after "));
        assert!(summary.contains(" ms, first instance list after "));
        assert!(stamped(&startup));
    }

    #[test]
    fn a_signed_out_start_is_complete_without_a_list() {
        let startup = Startup::begin();
        startup.session_restored(Restored::SignedOut);
        assert_eq!(startup.summary(), None);

        startup.window_shown();
        let summary = startup.summary().unwrap();
        assert!(summary.contains("nobody signed in after "));
        assert!(!summary.contains("instance list"));
    }

    #[test]
    fn a_failed_restore_is_said_so() {
        let startup = Startup::begin();
        startup.window_shown();
        startup.session_restored(Restored::Failed);
        let summary = startup.summary().unwrap();
        assert!(summary.contains("session not restored after "));
    }

    #[test]
    fn a_point_keeps_its_first_stamp() {
        let startup = Startup::begin();
        startup.window_shown();
        startup.session_restored(Restored::SignedOut);
        let first = startup.summary();

        std::thread::sleep(Duration::from_millis(5));
        startup.window_shown();
        startup.session_restored(Restored::Failed);
        startup.instances_listed();
        assert_eq!(startup.summary(), first);
    }
}
