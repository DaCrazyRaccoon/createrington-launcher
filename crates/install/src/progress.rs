use std::sync::{
    atomic::{AtomicU64, Ordering},
    Arc,
};

use serde::Serialize;

/// Bytes done and bytes expected, counted across every download that is handed the same `Progress`, and the files of the step that is on.
#[derive(Clone, Default)]
pub(crate) struct Progress(Arc<Counters>);

#[derive(Default)]
struct Counters {
    done: AtomicU64,
    total: AtomicU64,
    files_done: AtomicU64,
    files_total: AtomicU64,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ProgressSnapshot {
    pub done: u64,
    pub total: u64,
    /// Files of the step that is on that are in place or checked, or the loader's processors that have run.
    pub files_done: u64,
    /// Files the step that is on brings or checks, counted as each batch of it starts, or the loader's processors once its downloads are done.
    pub files_total: u64,
}

impl Progress {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn snapshot(&self) -> ProgressSnapshot {
        ProgressSnapshot {
            done: self.0.done.load(Ordering::Relaxed),
            total: self.0.total.load(Ordering::Relaxed),
            files_done: self.0.files_done.load(Ordering::Relaxed),
            files_total: self.0.files_total.load(Ordering::Relaxed),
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

    pub(crate) fn expect_files(&self, files: usize) {
        self.0
            .files_total
            .fetch_add(files as u64, Ordering::Relaxed);
    }

    pub(crate) fn advance_file(&self) {
        self.0.files_done.fetch_add(1, Ordering::Relaxed);
    }

    /// Starts the file count again for the next step, or for the next phase of a step, like the loader's processors after its downloads. The bytes go on counting the whole run.
    pub(crate) fn restart_files(&self) {
        self.0.files_done.store(0, Ordering::Relaxed);
        self.0.files_total.store(0, Ordering::Relaxed);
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
        progress.expect_files(2);
        clone.advance_file();

        assert_eq!(
            progress.snapshot(),
            ProgressSnapshot {
                done: 30,
                total: 150,
                files_done: 1,
                files_total: 2,
            }
        );
    }

    #[test]
    fn a_new_step_counts_its_own_files_and_keeps_the_bytes() {
        let progress = Progress::new();
        progress.expect(10);
        progress.advance(4);
        progress.expect_files(3);
        progress.advance_file();

        progress.restart_files();
        progress.expect_files(5);

        assert_eq!(
            progress.snapshot(),
            ProgressSnapshot {
                done: 4,
                total: 10,
                files_done: 0,
                files_total: 5,
            }
        );
    }

    #[test]
    fn snapshot_serialises_for_the_ui() {
        let progress = Progress::new();
        progress.expect(2);
        progress.advance(1);
        progress.expect_files(4);
        progress.advance_file();
        assert_eq!(
            serde_json::to_string(&progress.snapshot()).unwrap(),
            r#"{"done":1,"total":2,"filesDone":1,"filesTotal":4}"#
        );
    }
}
