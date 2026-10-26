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
/// What Java prints about a flag it refuses, each followed by the flag in quotes.
const QUOTED_FLAG: [&str; 2] = [
    "Unrecognized VM option '",
    "Improperly specified VM option '",
];
const UNQUOTED_FLAG: &str = "Unrecognized option: ";
const NO_VM: [&str; 2] = [
    "Could not create the Java Virtual Machine",
    "Error occurred during initialization of VM",
];

/// What made the game crash, as far as its output tells.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum CrashCause {
    /// The game used up the memory it was given.
    OutOfMemory,
    /// Java refused to start with the flags it was given. `flag` is the one it named, when it named one.
    BadFlag { flag: Option<String> },
}

/// Reads the end of the game's output for a cause the launcher knows. `flags` are the player's own that the launch added: a flag Java names is reported as the player wrote it, and a Java that would not start is blamed on the flags only while there are some.
pub(crate) async fn cause(log: &Path, flags: &[String]) -> Option<CrashCause> {
    let tail = tail(log).await.ok()?;
    let tail = String::from_utf8_lossy(&tail);
    if !flags.is_empty() {
        if let Some(named) = refused_flag(&tail) {
            let flag = flags.iter().find(|flag| flag.contains(named)).cloned();
            return Some(CrashCause::BadFlag { flag });
        }
        if NO_VM.iter().any(|sign| tail.contains(sign)) {
            return Some(CrashCause::BadFlag { flag: None });
        }
    }
    OUT_OF_MEMORY
        .iter()
        .any(|sign| tail.contains(sign))
        .then_some(CrashCause::OutOfMemory)
}

fn refused_flag(tail: &str) -> Option<&str> {
    for sign in QUOTED_FLAG {
        if let Some(rest) = tail.split(sign).nth(1) {
            let flag = rest.split('\'').next()?;
            if !flag.is_empty() {
                return Some(flag);
            }
        }
    }
    let rest = tail.split(UNQUOTED_FLAG).nth(1)?;
    rest.split_whitespace().next()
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

        assert_eq!(cause(&log, &[]).await, None);

        write("[Render thread/INFO]: Stopping!\n");
        assert_eq!(cause(&log, &[]).await, None);

        write("Exception in thread \"main\" java.lang.OutOfMemoryError: Java heap space\n\tat x\n");
        assert_eq!(cause(&log, &[]).await, Some(CrashCause::OutOfMemory));

        write("java.lang.OutOfMemoryError: GC overhead limit exceeded\n");
        assert_eq!(cause(&log, &[]).await, Some(CrashCause::OutOfMemory));

        write("java.lang.OutOfMemoryError: unable to create native thread\n");
        assert_eq!(cause(&log, &[]).await, None);

        let long_ago = format!(
            "java.lang.OutOfMemoryError: Java heap space\n{}",
            "a line of the game\n".repeat(40_000)
        );
        write(&long_ago);
        assert_eq!(cause(&log, &[]).await, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn java_that_refused_a_flag_names_it_as_the_player_wrote_it() {
        let dir = scratch_dir("crash-flag");
        let log = dir.join("game.log");
        let write = |text: &str| std::fs::write(&log, text).unwrap();
        let flags = ["-XX:+UseZGC".to_owned(), "-XX:+NoSuchFlag".to_owned()];
        let bad = |flag: &str| {
            Some(CrashCause::BadFlag {
                flag: Some(flag.to_owned()),
            })
        };

        write("Starting Minecraft\nUnrecognized VM option 'NoSuchFlag'\nError: Could not create the Java Virtual Machine.\nError: A fatal exception has occurred. Program will exit.\n");
        assert_eq!(cause(&log, &flags).await, bad("-XX:+NoSuchFlag"));
        assert_eq!(cause(&log, &[]).await, None);
        assert_eq!(
            cause(&log, &["-Dfoo=bar".to_owned()]).await,
            Some(CrashCause::BadFlag { flag: None })
        );

        write("Unrecognized option: -Xfoo\nError: Could not create the Java Virtual Machine.\n");
        assert_eq!(cause(&log, &["-Xfoo".to_owned()]).await, bad("-Xfoo"));

        write("Improperly specified VM option 'MaxGCPauseMillis=abc'\nError: Could not create the Java Virtual Machine.\n");
        assert_eq!(
            cause(&log, &["-XX:MaxGCPauseMillis=abc".to_owned()]).await,
            bad("-XX:MaxGCPauseMillis=abc")
        );

        write("Error occurred during initialization of VM\nMultiple garbage collectors selected\n");
        assert_eq!(
            cause(&log, &flags).await,
            Some(CrashCause::BadFlag { flag: None })
        );

        write("Error: Could not create the Java Virtual Machine.\nError: A fatal exception has occurred. Program will exit.\n");
        assert_eq!(
            cause(&log, &flags).await,
            Some(CrashCause::BadFlag { flag: None })
        );

        write("Error occurred during initialization of VM\nCould not reserve enough space for 8388608KB object heap\n");
        assert_eq!(cause(&log, &[]).await, None);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cause_serialises_for_the_ui() {
        let value = serde_json::to_value(CrashCause::OutOfMemory).unwrap();
        assert_eq!(value, serde_json::json!({ "kind": "out-of-memory" }));
        let value = serde_json::to_value(CrashCause::BadFlag {
            flag: Some("-Xfoo".into()),
        })
        .unwrap();
        assert_eq!(
            value,
            serde_json::json!({ "kind": "bad-flag", "flag": "-Xfoo" })
        );
    }
}
