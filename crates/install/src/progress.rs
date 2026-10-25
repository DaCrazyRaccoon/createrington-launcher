use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

use serde::Serialize;

/// Bytes done and bytes expected, counted across every download that is handed the same `Progress`.
#[derive(Clone, Default)]
pub struct Progress(Arc<Counters>);

#[derive(Default)]
struct Counters {
    done: AtomicU64,
    total: AtomicU64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ProgressSnapshot {
    pub done: u64,
    pub total: u64,
}

impl Progress {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn snapshot(&self) -> ProgressSnapshot {
        ProgressSnapshot {
            done: self.0.done.load(Ordering::Relaxed),
            total: self.0.total.load(Ordering::Relaxed),
        }
    }

    pub(crate) fn expect(&self, bytes: u64) {
        self.0.total.fetch_add(bytes, Ordering::Relaxed);
    }

    pub(crate) fn advance(&self, bytes: u64) {
        self.0.done.fetch_add(bytes, Ordering::Relaxed);
    }

    pub(crate) fn retreat(&self, bytes: u64) {
        self.0.done.fetch_sub(bytes, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clones_count_into_the_same_progress() {
        let progress = Progress::new();
        let clone = progress.clone();
        progress.expect(100);
        clone.expect(50);
        clone.advance(30);
        clone.advance(20);
        progress.retreat(20);

        assert_eq!(
            progress.snapshot(),
            ProgressSnapshot {
                done: 30,
                total: 150
            }
        );
    }

    #[test]
    fn snapshot_serialises_for_the_ui() {
        let progress = Progress::new();
        progress.expect(2);
        progress.advance(1);
        assert_eq!(
            serde_json::to_string(&progress.snapshot()).unwrap(),
            r#"{"done":1,"total":2}"#
        );
    }
}
