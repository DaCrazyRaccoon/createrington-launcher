//! What a bug report needs to know about this launcher and the machine it runs on, as text to paste.

use std::{
    fs::File,
    io::{self, Read, Seek, SeekFrom},
    path::Path,
};

use crate::config::{self, Channel};

const UNKNOWN: &str = "unknown";
const BYTES_PER_GB: f64 = 1_000_000_000.0;
const TAIL_READ_BYTES: u64 = 256 * 1024;

/// One instance as a bug report lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstanceFacts {
    pub name: String,
    /// What it runs on, like "Minecraft 1.21.1, NeoForge 21.1.249". `None` when it is not known.
    pub game: Option<String>,
    /// The installed release of its modpack, when it has one.
    pub release: Option<String>,
    /// When its game was last started, in seconds since 1970.
    pub last_played: Option<u64>,
}

/// The end of the game log of the instance that ran last.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameLog {
    pub instance: String,
    pub lines: String,
}

/// What the caller found on this machine for a bug report. Each part is `None` (or empty) when it could not be read.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Collected {
    pub memory_mb: Option<u64>,
    /// Free space of the drive that holds the launcher's data, in bytes.
    pub free_bytes: Option<u64>,
    /// Every Java runtime the launcher installed, as "21.0.3 (java-runtime-delta)".
    pub java: Vec<String>,
    pub instances: Vec<InstanceFacts>,
    /// The launcher's settings file as stored.
    pub settings: Option<String>,
    /// The end of the launcher's own log.
    pub launcher_log: Option<String>,
    pub game_log: Option<GameLog>,
}

/// The facts a bug report asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostics {
    pub version: String,
    pub channel: Channel,
    pub os: String,
    pub collected: Collected,
}

impl Diagnostics {
    /// The facts about this build and this machine, with what the caller found.
    pub fn of(collected: Collected) -> Self {
        let info = config::launcher_info();
        Self {
            version: info.version.to_owned(),
            channel: info.channel,
            os: os(),
            collected,
        }
    }

    /// A summary line per fact, then a section each for the instances, the settings and the ends of the logs, for a bug report. `lines` is how many lines of each log the caller kept, for the headings.
    pub fn text(&self, lines: usize) -> String {
        let found = &self.collected;
        let java = match found.java.is_empty() {
            true => "none".to_owned(),
            false => found.java.join(", "),
        };
        let memory = found
            .memory_mb
            .map_or_else(|| UNKNOWN.to_owned(), |mb| format!("{mb} MB"));
        let free = found.free_bytes.map_or_else(
            || UNKNOWN.to_owned(),
            |bytes| format!("{:.1} GB", bytes as f64 / BYTES_PER_GB),
        );
        let mut text = format!(
            "Createrington Launcher {} ({})\nOS: {}\nMemory: {memory}\nFree space: {free}\nJava: {java}\nInstances: {}",
            self.version,
            self.channel.name(),
            self.os,
            found.instances.len()
        );
        if !found.instances.is_empty() {
            text.push_str("\n\n--- Instances ---");
            for instance in &found.instances {
                text.push('\n');
                text.push_str(&instance_line(instance));
            }
        }
        section(&mut text, "Settings", found.settings.as_deref());
        section(
            &mut text,
            &format!("Launcher log, last {lines} lines"),
            found.launcher_log.as_deref(),
        );
        if let Some(game) = &found.game_log {
            section(
                &mut text,
                &format!("Game log of {}, last {lines} lines", game.instance),
                Some(&game.lines),
            );
        }
        text
    }
}

fn instance_line(instance: &InstanceFacts) -> String {
    let mut parts = vec![instance.game.clone().unwrap_or_else(|| UNKNOWN.to_owned())];
    if let Some(release) = &instance.release {
        parts.push(format!("release {release}"));
    }
    let played = instance
        .last_played
        .and_then(|seconds| chrono::DateTime::from_timestamp(i64::try_from(seconds).ok()?, 0))
        .map_or_else(
            || "never played".to_owned(),
            |at| format!("last played {}", at.format("%Y-%m-%d %H:%M UTC")),
        );
    parts.push(played);
    format!("{}: {}", instance.name, parts.join(", "))
}

fn section(text: &mut String, heading: &str, body: Option<&str>) {
    text.push_str(&format!("\n\n--- {heading} ---\n"));
    text.push_str(body.map_or(UNKNOWN, str::trim_end));
}

/// The name a saved bug report is offered under, dated by `now` in seconds since 1970.
pub fn file_name(now: u64) -> String {
    let day = i64::try_from(now)
        .ok()
        .and_then(|seconds| chrono::DateTime::from_timestamp(seconds, 0))
        .map(|at| format!("-{}", at.format("%Y-%m-%d")))
        .unwrap_or_default();
    format!("createrington-diagnostics{day}.txt")
}

/// The last `lines` lines of a text file, read from its end so a long log costs no more than a short one.
pub fn tail(path: &Path, lines: usize) -> io::Result<String> {
    let mut file = File::open(path)?;
    let length = file.metadata()?.len();
    let start = length.saturating_sub(TAIL_READ_BYTES);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)?;
    let text = String::from_utf8_lossy(&bytes);
    let mut kept: Vec<&str> = text.lines().collect();
    if start > 0 && !kept.is_empty() {
        kept.remove(0);
    }
    let from = kept.len().saturating_sub(lines);
    Ok(kept[from..].join("\n"))
}

fn os() -> String {
    let info = os_info::get();
    let bits = info
        .bitness()
        .to_string()
        .trim_matches(|character| character == '(' || character == ')')
        .to_owned();
    format!(
        "{} {} ({}, {bits})",
        info.os_type(),
        info.version(),
        std::env::consts::ARCH
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn diagnostics(collected: Collected) -> Diagnostics {
        Diagnostics {
            version: "0.5.0".into(),
            channel: Channel::Staging,
            os: "Windows 11 (x86_64, 64-bit)".into(),
            collected,
        }
    }

    #[test]
    fn the_text_names_every_fact_and_a_section_per_part() {
        let text = diagnostics(Collected {
            memory_mb: Some(32_768),
            free_bytes: Some(120_500_000_000),
            java: vec![
                "21.0.3 (java-runtime-delta)".into(),
                "17.0.8 (java-runtime-gamma)".into(),
            ],
            instances: vec![
                InstanceFacts {
                    name: "Createrington".into(),
                    game: Some("Minecraft 1.21.1, NeoForge 21.1.249".into()),
                    release: Some("1.4.0".into()),
                    last_played: Some(1_762_632_840),
                },
                InstanceFacts {
                    name: "Test".into(),
                    game: None,
                    release: None,
                    last_played: None,
                },
            ],
            settings: Some("{\"theme\": \"light\"}\n".into()),
            launcher_log: Some("line one\nline two\n".into()),
            game_log: Some(GameLog {
                instance: "Createrington".into(),
                lines: "game line".into(),
            }),
        })
        .text(200);

        assert_eq!(
            text,
            "Createrington Launcher 0.5.0 (staging)\nOS: Windows 11 (x86_64, 64-bit)\nMemory: 32768 MB\nFree space: 120.5 GB\nJava: 21.0.3 (java-runtime-delta), 17.0.8 (java-runtime-gamma)\nInstances: 2\n\n--- Instances ---\nCreaterington: Minecraft 1.21.1, NeoForge 21.1.249, release 1.4.0, last played 2025-11-08 20:14 UTC\nTest: unknown, never played\n\n--- Settings ---\n{\"theme\": \"light\"}\n\n--- Launcher log, last 200 lines ---\nline one\nline two\n\n--- Game log of Createrington, last 200 lines ---\ngame line"
        );
    }

    #[test]
    fn a_part_that_could_not_be_read_says_so() {
        let text = diagnostics(Collected::default()).text(200);

        assert!(text.contains("\nMemory: unknown\nFree space: unknown\nJava: none\nInstances: 0"));
        assert!(text.contains("\n--- Settings ---\nunknown"));
        assert!(text.ends_with("--- Launcher log, last 200 lines ---\nunknown"));
        assert!(!text.contains("--- Instances ---"));
        assert!(!text.contains("Game log"));
    }

    #[test]
    fn a_saved_report_is_named_by_its_day() {
        assert_eq!(
            file_name(1_762_632_840),
            "createrington-diagnostics-2025-11-08.txt"
        );
    }

    #[test]
    fn the_tail_keeps_the_last_lines() {
        let dir = std::env::temp_dir().join(format!("launcher-tail-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("launcher.log");
        let written: Vec<String> = (1..=500).map(|n| format!("line {n}")).collect();
        std::fs::write(&log, written.join("\n") + "\n").unwrap();

        let kept = tail(&log, 200).unwrap();
        let short = tail(&log, 1000).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        assert_eq!(kept.lines().count(), 200);
        assert!(kept.starts_with("line 301\n"));
        assert!(kept.ends_with("line 500"));
        assert_eq!(short.lines().count(), 500);
    }

    #[test]
    fn the_tail_of_a_long_log_starts_on_a_whole_line() {
        let dir = std::env::temp_dir().join(format!("launcher-tail-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let log = dir.join("launcher.log");
        let line = "x".repeat(99);
        let written: Vec<String> = (0..5_000).map(|n| format!("{n:04}{line}")).collect();
        std::fs::write(&log, written.join("\n")).unwrap();

        let kept = tail(&log, 10_000).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();

        let first = kept.lines().next().unwrap();
        assert_eq!(first.len(), 103, "{first}");
        assert!(kept.ends_with(&format!("4999{line}")));
    }

    #[test]
    fn the_machine_is_named_with_its_architecture() {
        let described = Diagnostics::of(Collected::default());
        assert!(
            described.os.contains(std::env::consts::ARCH),
            "{}",
            described.os
        );
        assert!(!described.os.contains("Unknown"), "{}", described.os);
        assert_eq!(described.version, env!("CARGO_PKG_VERSION"));
    }
}
