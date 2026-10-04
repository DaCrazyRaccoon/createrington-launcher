use std::sync::{
    atomic::{AtomicBool, Ordering},
    Arc,
};

/// Held by the one who waits for work on a blocking thread. Dropping a future does not stop such work, so dropping this tells the work that nobody waits for it anymore.
pub(crate) struct Waiting(Arc<AtomicBool>);

/// What the work looks at between two files.
pub(crate) struct Abandoned(Arc<AtomicBool>);

pub(crate) fn waiting() -> (Waiting, Abandoned) {
    let flag = Arc::new(AtomicBool::new(false));
    (Waiting(flag.clone()), Abandoned(flag))
}

impl Abandoned {
    pub(crate) fn is_set(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

impl Drop for Waiting {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn work_is_abandoned_once_the_one_who_waits_is_gone() {
        let (waiting, abandoned) = waiting();
        assert!(!abandoned.is_set());

        drop(waiting);
        assert!(abandoned.is_set());
    }
}
