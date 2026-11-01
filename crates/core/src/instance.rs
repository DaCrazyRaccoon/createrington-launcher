use std::{
    fs::{self, File, TryLockError},
    io::{self, Read, Write},
    net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream},
    path::Path,
    thread,
    time::Duration,
};

const LOCK_FILE: &str = "launcher.lock";
const PORT_FILE: &str = "launcher.port";
const PORT_READ_ATTEMPTS: u32 = 10;
const PORT_READ_INTERVAL: Duration = Duration::from_millis(100);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(1);
const ARGS_TIMEOUT: Duration = Duration::from_secs(2);
const ARGS_MAX_BYTES: u64 = 64 * 1024;

/// The answer to asking to be the only launcher of a folder.
pub enum Claim {
    First(Running),
    /// Another launcher is running on this folder. `notified` tells whether it could be handed this launcher's arguments, which also shows its window.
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
    /// Blocks until another launcher is started on the same folder, and answers the arguments it was started with. A launcher that sent none, or none this one can read, answers none.
    pub fn wait_for_second(&self) -> io::Result<Vec<String>> {
        let (stream, _) = self.listener.accept()?;
        Ok(read_args(stream).unwrap_or_default())
    }
}

/// Claims the lock in `dir`. Each channel has a folder of its own, so channels do not block each other. When another launcher holds it, `args` are handed to that one.
pub fn claim(dir: &Path, args: &[String]) -> io::Result<Claim> {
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
            let notified = notify_first(&port_file, args);
            Ok(Claim::Second { notified })
        }
        Err(TryLockError::Error(error)) => Err(error),
    }
}

fn notify_first(port_file: &Path, args: &[String]) -> bool {
    for attempt in 0..PORT_READ_ATTEMPTS {
        if attempt > 0 {
            thread::sleep(PORT_READ_INTERVAL);
        }
        let Some(port) = read_port(port_file) else {
            continue;
        };
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        if let Ok(stream) = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
            if let Err(error) = send_args(stream, args) {
                log::warn!("the running launcher could not be handed the arguments: {error}");
            }
            return true;
        }
    }
    false
}

fn send_args(mut stream: TcpStream, args: &[String]) -> io::Result<()> {
    stream.set_write_timeout(Some(ARGS_TIMEOUT))?;
    stream.write_all(&serde_json::to_vec(args)?)?;
    stream.shutdown(Shutdown::Write)
}

fn read_args(stream: TcpStream) -> io::Result<Vec<String>> {
    stream.set_read_timeout(Some(ARGS_TIMEOUT))?;
    let mut bytes = Vec::new();
    stream.take(ARGS_MAX_BYTES).read_to_end(&mut bytes)?;
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    Ok(serde_json::from_slice(&bytes)?)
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
        match claim(dir, &[]).unwrap() {
            Claim::First(running) => running,
            Claim::Second { .. } => panic!("the lock must be free"),
        }
    }

    #[test]
    fn second_launcher_is_refused_and_wakes_the_first() {
        let dir = scratch_dir("second");
        let running = first(&dir);

        assert!(matches!(
            claim(&dir, &[]).unwrap(),
            Claim::Second { notified: true }
        ));
        assert!(running.wait_for_second().unwrap().is_empty());
        drop(running);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn second_launcher_hands_its_arguments_to_the_first() {
        let dir = scratch_dir("arguments");
        let running = first(&dir);
        let args = ["--play".to_owned(), "Créé pack".to_owned()];

        assert!(matches!(
            claim(&dir, &args).unwrap(),
            Claim::Second { notified: true }
        ));
        assert_eq!(running.wait_for_second().unwrap(), args);
        drop(running);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn first_launcher_reads_no_arguments_from_a_launcher_that_sends_none() {
        let dir = scratch_dir("silent");
        let running = first(&dir);
        let port = read_port(&dir.join("launcher.port")).unwrap();
        drop(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap());

        assert!(running.wait_for_second().unwrap().is_empty());
        let mut garbled = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        garbled.write_all(b"not json").unwrap();
        drop(garbled);
        assert!(running.wait_for_second().unwrap().is_empty());
        drop(running);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn second_launcher_reports_a_first_it_cannot_reach() {
        let dir = scratch_dir("unreachable");
        let running = first(&dir);
        fs::remove_file(dir.join("launcher.port")).unwrap();

        assert!(matches!(
            claim(&dir, &[]).unwrap(),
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
