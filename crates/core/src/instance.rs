use std::{
    fs::{self, File, TryLockError},
    io,
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::Path,
    thread,
    time::Duration,
};

const LOCK_FILE: &str = "launcher.lock";
const PORT_FILE: &str = "launcher.port";
const PORT_READ_ATTEMPTS: u32 = 10;
const PORT_READ_INTERVAL: Duration = Duration::from_millis(100);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(1);

/// The answer to asking to be the only launcher of a folder.
pub enum Claim {
    First(Running),
    /// Another launcher is running on this folder. `notified` tells whether it could be told to show its window.
    Second {
        notified: bool,
    },
}

/// Held by the one running launcher of a folder. Dropping it lets the next one start.
pub struct Running {
    _lock: File,
    listener: TcpListener,
}

impl Running {
    /// Blocks until another launcher is started on the same folder.
    pub fn wait_for_second(&self) -> io::Result<()> {
        self.listener.accept().map(|_| ())
    }
}

/// Claims the lock in `dir`. Each channel has a folder of its own, so channels do not block each other.
pub fn claim(dir: &Path) -> io::Result<Claim> {
    fs::create_dir_all(dir)?;
    let port_file = dir.join(PORT_FILE);
    let lock = File::create(dir.join(LOCK_FILE))?;

    match lock.try_lock() {
        Ok(()) => {
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            fs::write(&port_file, listener.local_addr()?.port().to_string())?;
            Ok(Claim::First(Running {
                _lock: lock,
                listener,
            }))
        }
        Err(TryLockError::WouldBlock) => {
            let notified = notify_first(&port_file);
            Ok(Claim::Second { notified })
        }
        Err(TryLockError::Error(error)) => Err(error),
    }
}

fn notify_first(port_file: &Path) -> bool {
    for attempt in 0..PORT_READ_ATTEMPTS {
        if attempt > 0 {
            thread::sleep(PORT_READ_INTERVAL);
        }
        let Some(port) = read_port(port_file) else {
            continue;
        };
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        if TcpStream::connect_timeout(&address, CONNECT_TIMEOUT).is_ok() {
            return true;
        }
    }
    false
}

fn read_port(port_file: &Path) -> Option<u16> {
    fs::read_to_string(port_file).ok()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    fn scratch_dir(test: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("launcher-instance-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn first(dir: &Path) -> Running {
        match claim(dir).unwrap() {
            Claim::First(running) => running,
            Claim::Second { .. } => panic!("the lock must be free"),
        }
    }

    #[test]
    fn second_launcher_is_refused_and_wakes_the_first() {
        let dir = scratch_dir("second");
        let running = first(&dir);

        assert!(matches!(
            claim(&dir).unwrap(),
            Claim::Second { notified: true }
        ));
        running.wait_for_second().unwrap();
        drop(running);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn second_launcher_reports_a_first_it_cannot_reach() {
        let dir = scratch_dir("unreachable");
        let running = first(&dir);
        fs::remove_file(dir.join("launcher.port")).unwrap();

        assert!(matches!(
            claim(&dir).unwrap(),
            Claim::Second { notified: false }
        ));
        drop(running);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn launchers_of_two_folders_run_side_by_side() {
        let staging_dir = scratch_dir("folders-staging");
        let dev_dir = scratch_dir("folders-dev");
        let staging = first(&staging_dir);
        let dev = first(&dev_dir);
        drop((staging, dev));
        let _ = fs::remove_dir_all(&staging_dir);
        let _ = fs::remove_dir_all(&dev_dir);
    }

    #[test]
    fn lock_is_free_again_once_the_first_launcher_is_gone() {
        let dir = scratch_dir("restart");
        drop(first(&dir));
        drop(first(&dir));
        let _ = fs::remove_dir_all(&dir);
    }
}
