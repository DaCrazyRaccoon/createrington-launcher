use std::{
    fs::{self, File, TryLockError},
    io,
    path::Path,
    time::Duration,
};

const LOCK_FILE: &str = "install.lock";
const WAIT_INTERVAL: Duration = Duration::from_millis(500);

/// Held while an install puts Java, Minecraft or the loader into the shared folder. Dropping it lets the next install in, of this launcher or of another.
#[derive(Debug)]
pub struct SharedLock {
    _file: File,
}

impl SharedLock {
    /// `None` while the lock is held, by a launcher of another channel or by an earlier claim in this process.
    pub fn try_claim(shared: &Path) -> io::Result<Option<Self>> {
        fs::create_dir_all(shared)?;
        let file = File::create(shared.join(LOCK_FILE))?;
        match file.try_lock() {
            Ok(()) => Ok(Some(Self { _file: file })),
            Err(TryLockError::WouldBlock) => Ok(None),
            Err(TryLockError::Error(error)) => Err(error),
        }
    }

    /// Waits until no other install holds the lock. `on_wait` is called on every try that finds it held, so the one who holds it can be asked again each time.
    pub async fn claim(shared: &Path, mut on_wait: impl FnMut()) -> io::Result<Self> {
        let mut waited = false;
        loop {
            let dir = shared.to_owned();
            let claimed = tokio::task::spawn_blocking(move || Self::try_claim(&dir))
                .await
                .map_err(io::Error::other)??;
            if let Some(lock) = claimed {
                return Ok(lock);
            }
            if !waited {
                log::info!("another install holds the shared folder, waiting for it");
                waited = true;
            }
            on_wait();
            tokio::time::sleep(WAIT_INTERVAL).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    };

    use super::*;
    use crate::testing::scratch_dir;

    #[test]
    fn only_one_launcher_holds_the_lock() {
        let dir = scratch_dir("lock-exclusive");
        let shared = dir.join("shared");

        let first = SharedLock::try_claim(&shared).unwrap().unwrap();
        assert!(SharedLock::try_claim(&shared).unwrap().is_none());
        drop(first);
        assert!(SharedLock::try_claim(&shared).unwrap().is_some());
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn free_lock_is_claimed_without_waiting() {
        let dir = scratch_dir("lock-free");

        let lock = SharedLock::claim(&dir.join("shared"), || panic!("nothing to wait for")).await;
        assert!(lock.is_ok());
        drop(lock);
        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn second_launcher_waits_and_says_so() {
        let dir = scratch_dir("lock-wait");
        let shared = dir.join("shared");
        let first = SharedLock::try_claim(&shared).unwrap().unwrap();
        let waited = Arc::new(AtomicBool::new(false));

        let second = tokio::spawn({
            let (shared, waited) = (shared.clone(), waited.clone());
            async move { SharedLock::claim(&shared, || waited.store(true, Ordering::SeqCst)).await }
        });
        while !waited.load(Ordering::SeqCst) {
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        assert!(!second.is_finished());
        drop(first);

        let second = tokio::time::timeout(Duration::from_secs(5), second).await;
        assert!(second.unwrap().unwrap().is_ok());
        let _ = fs::remove_dir_all(&dir);
    }
}
