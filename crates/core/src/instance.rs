use std::{
    fs::{self, File, TryLockError},
    io::{self, Read, Write},
    net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream},
    path::Path,
    thread,
    time::{Duration, Instant},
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
    /// Blocks until another launcher is started on the same folder, then hands `on_second` the arguments it was started with. They are read on a thread of their own and within `ARGS_TIMEOUT` for all of them, so a sender that takes its time keeps no later launcher waiting. Arguments count only from a sender that read this launcher's token from the folder, which only the folder's owner can: any other sender, one that sent nothing and one that did not finish in time hand over none and only bring the window forward.
    pub fn wait_for_second(
        &self,
        on_second: impl FnOnce(Vec<String>) + Send + 'static,
    ) -> io::Result<()> {
        let (stream, _) = self.listener.accept()?;
        let token = self.token.clone();
        thread::Builder::new()
            .name("second-launcher".to_owned())
            .spawn(move || on_second(read_args(stream, &token).unwrap_or_default()))?;
        Ok(())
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

    // Removed first because the mode counts only for a file the open makes: a file that is there already would keep its wider permissions.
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
    let deadline = Instant::now() + ARGS_TIMEOUT;
    let mut sent = stream.take(ARGS_MAX_BYTES);
    let mut bytes = Vec::new();
    let mut chunk = [0; 4096];
    loop {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        sent.get_ref().set_read_timeout(Some(left))?;
        match sent.read(&mut chunk) {
            Ok(0) => break,
            Ok(read) => bytes.extend_from_slice(&chunk[..read]),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }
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
    use std::sync::mpsc;

    use launcher_testing::Scratch;

    use super::*;

    const LOCK_RELEASED_WITHIN: Duration = Duration::from_secs(10);
    const LOCK_RETRY_INTERVAL: Duration = Duration::from_millis(20);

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

    fn next_second(running: &Running) -> Vec<String> {
        let (told, heard) = mpsc::channel();
        running
            .wait_for_second(move |args| told.send(args).unwrap())
            .unwrap();
        heard.recv().unwrap()
    }

    fn lock_is_free(dir: &Path) -> bool {
        match File::create(dir.join(LOCK_FILE)) {
            Ok(probe) => probe.try_lock().is_ok(),
            Err(_) => true,
        }
    }

    #[test]
    fn second_launcher_is_refused_and_wakes_the_first() {
        let dir = Scratch::new("second");
        let running = first(&dir);

        assert!(matches!(
            claim(&dir, &[]).unwrap(),
            Claim::Second { notified: true }
        ));
        assert!(next_second(&running).is_empty());
        drop(running);
    }

    #[test]
    fn second_launcher_hands_its_arguments_to_the_first() {
        let dir = Scratch::new("arguments");
        let running = first(&dir);
        let args = ["--play".to_owned(), "Créé pack".to_owned()];

        assert!(matches!(
            claim(&dir, &args).unwrap(),
            Claim::Second { notified: true }
        ));
        assert_eq!(next_second(&running), args);
        drop(running);
    }

    #[test]
    fn first_launcher_reads_no_arguments_from_a_launcher_that_sends_none() {
        let dir = Scratch::new("silent");
        let running = first(&dir);
        let port = read_port(&dir.join("launcher.port")).unwrap();
        drop(TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap());

        assert!(next_second(&running).is_empty());
        let mut garbled = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        garbled.write_all(b"not json").unwrap();
        drop(garbled);
        assert!(next_second(&running).is_empty());
        drop(running);
    }

    #[test]
    fn first_launcher_ignores_arguments_from_a_sender_without_its_token() {
        let dir = Scratch::new("stranger");
        let running = first(&dir);
        let port = read_port(&dir.join("launcher.port")).unwrap();
        let args = ["--play".to_owned(), "abc".to_owned()];

        let stranger = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        send_args(stranger, "guessed", &args).unwrap();
        assert!(next_second(&running).is_empty());
        let bare = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        send_args(bare, "", &args).unwrap();
        assert!(next_second(&running).is_empty());
        drop(running);
    }

    #[test]
    fn a_sender_that_takes_its_time_keeps_no_later_launcher_waiting_and_is_given_up() {
        let dir = Scratch::new("trickle");
        let running = first(&dir);
        let port = read_port(&dir.join("launcher.port")).unwrap();
        let mut slow = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        let trickling = thread::spawn(move || {
            for _ in 0..40 {
                if slow.write_all(b" ").is_err() {
                    break;
                }
                thread::sleep(Duration::from_millis(200));
            }
        });
        let args = ["--play".to_owned(), "abc".to_owned()];
        assert!(matches!(
            claim(&dir, &args).unwrap(),
            Claim::Second { notified: true }
        ));

        let started = Instant::now();
        let (told, heard) = mpsc::channel();
        for _ in 0..2 {
            let told = told.clone();
            running
                .wait_for_second(move |args| told.send((args, started.elapsed())).unwrap())
                .unwrap();
        }

        let (handed, _) = heard.recv().unwrap();
        assert_eq!(handed, args);
        let (handed, after) = heard.recv().unwrap();
        assert!(handed.is_empty());
        assert!(after >= ARGS_TIMEOUT, "given up after {after:?}");
        assert!(after < ARGS_TIMEOUT * 3, "given up after {after:?}");
        trickling.join().unwrap();
        drop(running);
    }

    #[test]
    fn every_first_launcher_has_a_token_of_its_own() {
        let dir = Scratch::new("token");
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
    }

    #[test]
    fn second_launcher_reports_a_first_it_cannot_reach() {
        let dir = Scratch::new("unreachable");
        let running = first(&dir);
        fs::remove_file(dir.join("launcher.port")).unwrap();

        assert!(matches!(
            claim(&dir, &[]).unwrap(),
            Claim::Second { notified: false }
        ));
        drop(running);
    }

    #[test]
    fn launchers_of_two_folders_run_side_by_side() {
        let staging_dir = Scratch::new("folders-staging");
        let dev_dir = Scratch::new("folders-dev");
        let staging = first(&staging_dir);
        let dev = first(&dev_dir);
        drop((staging, dev));
    }

    #[test]
    fn lock_is_free_again_once_the_first_launcher_is_gone() {
        let dir = Scratch::new("restart");
        drop(first(&dir));
        drop(first(&dir));
    }
}
