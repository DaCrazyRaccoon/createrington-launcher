use std::{
    fs::{self, File, TryLockError},
    io::{self, Read, Write},
    net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream},
    path::Path,
    thread,
    time::Duration,
};

use serde::{Deserialize, Serialize};

const LOCK_FILE: &str = "launcher.lock";
const PORT_FILE: &str = "launcher.port";
const TOKEN_FILE: &str = "launcher.token";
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
    token: String,
}

#[derive(Serialize, Deserialize)]
struct Handover {
    token: String,
    args: Vec<String>,
}

impl Running {
    /// Blocks until another launcher is started on the same folder, and answers the arguments it was started with. Arguments count only from a sender that read this launcher's token from the folder, which only the folder's owner can: any other sender, and one that sent nothing, answers none and only brings the window forward.
    pub fn wait_for_second(&self) -> io::Result<Vec<String>> {
        let (stream, _) = self.listener.accept()?;
        Ok(read_args(stream, &self.token).unwrap_or_default())
    }
}

/// Claims the lock in `dir`. Each channel has a folder of its own, so channels do not block each other. When another launcher holds it, `args` are handed to that one.
pub fn claim(dir: &Path, args: &[String]) -> io::Result<Claim> {
    fs::create_dir_all(dir)?;
    let port_file = dir.join(PORT_FILE);
    let token_file = dir.join(TOKEN_FILE);
    let lock = File::create(dir.join(LOCK_FILE))?;

    match lock.try_lock() {
        Ok(()) => {
            let token = uuid::Uuid::new_v4().simple().to_string();
            write_private(&token_file, &token)?;
            let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
            fs::write(&port_file, listener.local_addr()?.port().to_string())?;
            Ok(Claim::First(Running {
                _lock: lock,
                listener,
                token,
            }))
        }
        Err(TryLockError::WouldBlock) => {
            let token = fs::read_to_string(&token_file).unwrap_or_default();
            let notified = notify_first(&port_file, token.trim(), args);
            Ok(Claim::Second { notified })
        }
        Err(TryLockError::Error(error)) => Err(error),
    }
}

#[cfg(unix)]
fn write_private(path: &Path, contents: &str) -> io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;

    let _ = fs::remove_file(path);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    file.write_all(contents.as_bytes())
}

#[cfg(not(unix))]
fn write_private(path: &Path, contents: &str) -> io::Result<()> {
    fs::write(path, contents)
}

fn notify_first(port_file: &Path, token: &str, args: &[String]) -> bool {
    for attempt in 0..PORT_READ_ATTEMPTS {
        if attempt > 0 {
            thread::sleep(PORT_READ_INTERVAL);
        }
        let Some(port) = read_port(port_file) else {
            continue;
        };
        let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
        if let Ok(stream) = TcpStream::connect_timeout(&address, CONNECT_TIMEOUT) {
            if let Err(error) = send_args(stream, token, args) {
                log::warn!("the running launcher could not be handed the arguments: {error}");
            }
            return true;
        }
    }
    false
}

fn send_args(mut stream: TcpStream, token: &str, args: &[String]) -> io::Result<()> {
    stream.set_write_timeout(Some(ARGS_TIMEOUT))?;
    let handover = Handover {
        token: token.to_owned(),
        args: args.to_vec(),
    };
    stream.write_all(&serde_json::to_vec(&handover)?)?;
    stream.shutdown(Shutdown::Write)
}

fn read_args(stream: TcpStream, token: &str) -> io::Result<Vec<String>> {
    stream.set_read_timeout(Some(ARGS_TIMEOUT))?;
    let mut bytes = Vec::new();
    stream.take(ARGS_MAX_BYTES).read_to_end(&mut bytes)?;
    if bytes.is_empty() {
        return Ok(Vec::new());
    }
    let handover: Handover = serde_json::from_slice(&bytes)?;
    if handover.token != token {
        log::warn!(
            "a launcher without this folder's token asked for a start, showing the window only"
        );
        return Ok(Vec::new());
    }
    Ok(handover.args)
}

fn read_port(port_file: &Path) -> Option<u16> {
    fs::read_to_string(port_file).ok()?.trim().parse().ok()
}

#[cfg(test)]
mod tests {
    use std::{path::PathBuf, time::Instant};

    use super::*;

    const LOCK_RELEASED_WITHIN: Duration = Duration::from_secs(10);
    const LOCK_RETRY_INTERVAL: Duration = Duration::from_millis(20);

    fn scratch_dir(test: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("launcher-instance-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn first(dir: &Path) -> Running {
        let deadline = Instant::now() + LOCK_RELEASED_WITHIN;
        loop {
            if lock_is_free(dir) {
                let _ = fs::remove_file(dir.join(PORT_FILE));
                if let Claim::First(running) = claim(dir, &[]).unwrap() {
                    return running;
                }
            }
            assert!(Instant::now() < deadline, "the lock must be free");
            thread::sleep(LOCK_RETRY_INTERVAL);
        }
    }

    fn lock_is_free(dir: &Path) -> bool {
        match File::create(dir.join(LOCK_FILE)) {
            Ok(probe) => probe.try_lock().is_ok(),
            Err(_) => true,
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
    fn first_launcher_ignores_arguments_from_a_sender_without_its_token() {
        let dir = scratch_dir("stranger");
        let running = first(&dir);
        let port = read_port(&dir.join("launcher.port")).unwrap();
        let args = ["--play".to_owned(), "abc".to_owned()];

        let stranger = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        send_args(stranger, "guessed", &args).unwrap();
        assert!(running.wait_for_second().unwrap().is_empty());
        let bare = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        send_args(bare, "", &args).unwrap();
        assert!(running.wait_for_second().unwrap().is_empty());
        drop(running);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn every_first_launcher_has_a_token_of_its_own() {
        let dir = scratch_dir("token");
        let before = first(&dir);
        let token = fs::read_to_string(dir.join("launcher.token")).unwrap();
        assert_eq!(token, before.token);
        assert_eq!(token.len(), 32);
        drop(before);
        let after = first(&dir);
        assert_ne!(after.token, token);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(dir.join("launcher.token"))
                .unwrap()
                .permissions()
                .mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        drop(after);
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
