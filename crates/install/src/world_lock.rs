use std::path::Path;

/// The file a running game holds locked while a world is open.
pub const SESSION_LOCK: &str = "session.lock";

/// Whether a running game, of this launcher or another, has the world in this folder open: it holds the world's session lock while it does.
pub fn world_open(world: &Path) -> bool {
    held(&world.join(SESSION_LOCK))
}

#[cfg(windows)]
fn held(path: &Path) -> bool {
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

/// Java takes the session lock as a record lock, which is asked about here without taking it.
#[cfg(unix)]
fn held(path: &Path) -> bool {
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
        let dir = std::env::temp_dir().join(format!("launcher-world-lock-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join(SESSION_LOCK), "\u{2603}").unwrap();
        assert!(!world_open(&dir));
        assert!(!world_open(&dir.join("missing")));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn a_lock_another_handle_holds_is_held() {
        let dir = std::env::temp_dir().join(format!("launcher-world-held-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(SESSION_LOCK);
        std::fs::write(&path, "\u{2603}").unwrap();
        let game = std::fs::OpenOptions::new().write(true).open(&path).unwrap();
        game.lock().unwrap();
        assert!(world_open(&dir));
        game.unlock().unwrap();
        assert!(!world_open(&dir));
        drop(game);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
