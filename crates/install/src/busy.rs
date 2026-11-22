use std::sync::atomic::{AtomicBool, Ordering};

/// Marks that something which must not run twice is running. Asking about it never changes it.
#[derive(Debug, Default)]
pub(crate) struct Busy(AtomicBool);

/// Held by the one that runs. Dropping it lets the next one in.
#[derive(Debug)]
pub(crate) struct Claimed<'a>(&'a AtomicBool);

impl Busy {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    /// `None` while another claim is held.
    pub(crate) fn claim(&self) -> Option<Claimed<'_>> {
        self.0
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .ok()
            .map(|_| Claimed(&self.0))
    }

    pub(crate) fn is_claimed(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
}

impl Drop for Claimed<'_> {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_claim_is_held_at_a_time() {
        let busy = Busy::new();
        assert!(!busy.is_claimed());

        let first = busy.claim().unwrap();
        assert!(busy.is_claimed());
        assert!(busy.claim().is_none());
        assert!(busy.is_claimed());

        drop(first);
        assert!(!busy.is_claimed());
        assert!(busy.claim().is_some());
    }

    #[test]
    fn asking_does_not_get_in_the_way_of_a_claim() {
        let busy = Busy::new();
        for _ in 0..1000 {
            assert!(!busy.is_claimed());
            assert!(busy.claim().is_some());
        }
    }
}
