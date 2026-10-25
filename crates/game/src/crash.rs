use std::{io::SeekFrom, path::Path};

use serde::Serialize;
use tokio::{
    fs::File,
    io::{AsyncReadExt, AsyncSeekExt},
};

const TAIL_BYTES: u64 = 512 * 1024;
const OUT_OF_MEMORY: [&str; 2] = [
    "java.lang.OutOfMemoryError: Java heap space",
    "java.lang.OutOfMemoryError: GC overhead limit exceeded",
];

/// What made the game crash, as far as its output tells.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum CrashCause {
    /// The game used up the memory it was given.
    OutOfMemory,
}

/// Reads the end of the game's output for a cause the launcher knows.
pub(crate) async fn cause(log: &Path) -> Option<CrashCause> {
    let tail = tail(log).await.ok()?;
    let tail = String::from_utf8_lossy(&tail);
    OUT_OF_MEMORY
        .iter()
        .any(|sign| tail.contains(sign))
        .then_some(CrashCause::OutOfMemory)
}

async fn tail(log: &Path) -> std::io::Result<Vec<u8>> {
    let mut file = File::open(log).await?;
    let length = file.metadata().await?.len();
    file.seek(SeekFrom::Start(length.saturating_sub(TAIL_BYTES)))
        .await?;
    let mut tail = Vec::new();
    file.take(TAIL_BYTES).read_to_end(&mut tail).await?;
    Ok(tail)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::scratch_dir;

    #[tokio::test]
    async fn game_that_ran_out_of_memory_says_so_at_the_end_of_its_output() {
        let dir = scratch_dir("crash-cause");
        let log = dir.join("game.log");
        let write = |text: &str| std::fs::write(&log, text).unwrap();

        assert_eq!(cause(&log).await, None);

        write("[Render thread/INFO]: Stopping!\n");
        assert_eq!(cause(&log).await, None);

        write("Exception in thread \"main\" java.lang.OutOfMemoryError: Java heap space\n\tat x\n");
        assert_eq!(cause(&log).await, Some(CrashCause::OutOfMemory));

        write("java.lang.OutOfMemoryError: GC overhead limit exceeded\n");
        assert_eq!(cause(&log).await, Some(CrashCause::OutOfMemory));

        write("java.lang.OutOfMemoryError: unable to create native thread\n");
        assert_eq!(cause(&log).await, None);

        let long_ago = format!(
            "java.lang.OutOfMemoryError: Java heap space\n{}",
            "a line of the game\n".repeat(40_000)
        );
        write(&long_ago);
        assert_eq!(cause(&log).await, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cause_serialises_for_the_ui() {
        let value = serde_json::to_value(CrashCause::OutOfMemory).unwrap();
        assert_eq!(value, "out-of-memory");
    }
}
