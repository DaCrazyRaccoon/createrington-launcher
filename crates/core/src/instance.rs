use std::{
    fs::{self, File, TryLockError},
    io,
    net::{Ipv4Addr, SocketAddr, TcpListener, TcpStream},
    path::Path,
    thread,
    time::Duration,
};

use crate::config::Channel;

const PORT_READ_ATTEMPTS: u32 = 10;
const PORT_READ_INTERVAL: Duration = Duration::from_millis(100);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(1);

/// The answer to asking to be the only launcher of a channel.
pub enum Claim {
    First(Running),
    /// Another launcher of this channel is running. `notified` tells whether it could be told to show its window.
    Second {
        notified: bool,
    },
}

/// Held by the one running launcher of a channel. Dropping it lets the next one start.
pub struct Running {
    _lock: File,
    listener: TcpListener,
}

impl Running {
    /// Blocks until another launcher of the same channel is started.
    pub fn wait_for_second(&self) -> io::Result<()> {
        self.listener.accept().map(|_| ())
    }
}

/// Claims the channel's lock in `dir`. Channels do not block each other.
pub fn claim(dir: &Path, channel: Channel) -> io::Result<Claim> {
    fs::create_dir_all(dir)?;
    let name = channel.log_file_name();
    let port_file = dir.join(format!("{name}.port"));
    let lock = File::create(dir.join(format!("{name}.lock")))?;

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

    fn first(dir: &Path, channel: Channel) -> Running {
        match claim(dir, channel).unwrap() {
            Claim::First(running) => running,
            Claim::Second { .. } => panic!("the lock must be free"),
        }
    }

    #[test]
    fn second_launcher_is_refused_and_wakes_the_first() {
        let dir = scratch_dir("second");
        let running = first(&dir, Channel::Staging);

        assert!(matches!(
            claim(&dir, Channel::Staging).unwrap(),
            Claim::Second { notified: true }
        ));
        running.wait_for_second().unwrap();
        drop(running);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn second_launcher_reports_a_first_it_cannot_reach() {
        let dir = scratch_dir("unreachable");
        let running = first(&dir, Channel::Staging);
        fs::remove_file(dir.join("launcher-staging.port")).unwrap();

        assert!(matches!(
            claim(&dir, Channel::Staging).unwrap(),
            Claim::Second { notified: false }
        ));
        drop(running);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn channels_run_side_by_side() {
        let dir = scratch_dir("channels");
        let staging = first(&dir, Channel::Staging);
        let dev = first(&dir, Channel::Dev);
        drop((staging, dev));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn lock_is_free_again_once_the_first_launcher_is_gone() {
        let dir = scratch_dir("restart");
        drop(first(&dir, Channel::Production));
        drop(first(&dir, Channel::Production));
        let _ = fs::remove_dir_all(&dir);
    }
}
