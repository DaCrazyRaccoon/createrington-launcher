use std::{io, path::PathBuf};

use crate::error::PresenceError;

const PIPE_NAME: &str = "discord-ipc-";
const PIPES_TRIED: u8 = 10;

#[cfg(windows)]
pub(crate) type Stream = tokio::net::windows::named_pipe::NamedPipeClient;
#[cfg(unix)]
pub(crate) type Stream = tokio::net::UnixStream;

#[cfg(windows)]
pub(crate) fn candidates() -> Vec<PathBuf> {
    (0..PIPES_TRIED)
        .map(|number| PathBuf::from(format!(r"\\.\pipe\{PIPE_NAME}{number}")))
        .collect()
}

#[cfg(unix)]
pub(crate) fn candidates() -> Vec<PathBuf> {
    const RUNTIME_DIRS: [&str; 4] = ["XDG_RUNTIME_DIR", "TMPDIR", "TMP", "TEMP"];
    const SANDBOXES: [&str; 4] = [
        "",
        "app/com.discordapp.Discord",
        "snap.discord",
        "snap.discord-canary",
    ];
    let runtime = RUNTIME_DIRS
        .iter()
        .find_map(|name| std::env::var_os(name).filter(|dir| !dir.is_empty()))
        .map_or_else(|| PathBuf::from("/tmp"), PathBuf::from);
    SANDBOXES
        .iter()
        .flat_map(|sandbox| {
            let folder = runtime.join(sandbox);
            (0..PIPES_TRIED).map(move |number| folder.join(format!("{PIPE_NAME}{number}")))
        })
        .collect()
}

pub(crate) async fn connect(pipes: &[PathBuf]) -> Result<Stream, PresenceError> {
    for pipe in pipes {
        match open(pipe).await {
            Ok(stream) => return Ok(stream),
            Err(error) => log::trace!("no Discord at {}: {error}", pipe.display()),
        }
    }
    Err(PresenceError::NotRunning)
}

#[cfg(windows)]
async fn open(pipe: &PathBuf) -> io::Result<Stream> {
    tokio::net::windows::named_pipe::ClientOptions::new().open(pipe)
}

#[cfg(unix)]
async fn open(pipe: &PathBuf) -> io::Result<Stream> {
    tokio::net::UnixStream::connect(pipe).await
}
