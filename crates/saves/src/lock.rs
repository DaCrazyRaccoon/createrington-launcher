use std::path::Path;

/// Whether a running game holds the world's session lock, which it does while the world is open.
#[cfg(windows)]
pub(crate) fn held(path: &Path) -> bool {
    use std::fs::{OpenOptions, TryLockError};

    let Ok(file) = OpenOptions::new().read(true).write(true).open(path) else {
        return false;
    };
    match file.try_lock() {
        Ok(()) => {
            let _ = file.unlock();
            false
        }
        Err(TryLockError::WouldBlock) => true,
        Err(TryLockError::Error(_)) => false,
    }
}

/// Whether a running game holds the world's session lock. Java takes it as a record lock, which is asked about here without taking it.
#[cfg(unix)]
pub(crate) fn held(path: &Path) -> bool {
    use std::os::fd::AsRawFd;

    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    // SAFETY: `flock` is plain data and every field the call reads is set below.
    let mut lock: libc::flock = unsafe { std::mem::zeroed() };
    lock.l_type = libc::F_WRLCK as libc::c_short;
    lock.l_whence = libc::SEEK_SET as libc::c_short;
    // SAFETY: the descriptor is open for the whole call and `lock` outlives it.
    let asked = unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETLK, &mut lock) };
    asked == 0 && lock.l_type != libc::F_UNLCK as libc::c_short
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lock_nobody_holds_is_not_held_and_a_missing_file_neither() {
        let dir = std::env::temp_dir().join(format!("launcher-saves-lock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session.lock");
        std::fs::write(&path, "\u{2603}").unwrap();
        assert!(!held(&path));
        assert!(!held(&dir.join("missing.lock")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn a_lock_another_handle_holds_is_held() {
        let dir = std::env::temp_dir().join(format!("launcher-saves-held-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("session.lock");
        std::fs::write(&path, "\u{2603}").unwrap();
        let game = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        game.lock().unwrap();
        assert!(held(&path));
        game.unlock().unwrap();
        assert!(!held(&path));
        drop(game);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
