use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, SystemTime},
};

use serde::Serialize;
use tokio::{process::Command, sync::Mutex};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::hooks::spawn;

const PROBE_WAIT: Duration = Duration::from_secs(15);
const VERSION: &str = "-version";
const RELEASE_FILE: &str = "release";
const IMPLEMENTOR_KEY: &str = "IMPLEMENTOR=";
const JAVA_8_ONLY: u32 = 8;

/// A Java executable as it answered `java -version`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct JavaInfo {
    pub path: String,
    /// As Java prints it, `21.0.8` or `1.8.0_461`.
    pub version: String,
    pub major: u32,
    /// Who built it, from the `release` file next to it, when there is one.
    pub vendor: Option<String>,
}

impl JavaInfo {
    /// This Java when it can run a game that asks for the major version `needed`: no older one, and for a game of Java 8 that one alone.
    pub(crate) fn fitting(self, needed: u32) -> Result<Self, JavaProblem> {
        if self.major < needed {
            return Err(JavaProblem::TooOld { java: self, needed });
        }
        match needed == JAVA_8_ONLY && self.major != needed {
            true => Err(JavaProblem::Java8Only { java: self }),
            false => Ok(self),
        }
    }

    #[cfg(test)]
    pub(crate) fn for_tests(version: &str, major: u32) -> Self {
        Self {
            path: "java".to_owned(),
            version: version.to_owned(),
            major,
            vendor: None,
        }
    }
}

/// Why a program cannot be the game's Java. The text is what the player reads.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum JavaProblem {
    #[error("The file is not there any more.")]
    Missing,
    #[error("Could not run the program.")]
    Unrunnable,
    #[error("The program did not answer as Java does.")]
    NotJava,
    /// The Java answered and is older than the major version the game asks for.
    #[error(
        "Java {} is too old for this version of Minecraft, which asks for Java {needed}.",
        .java.version
    )]
    TooOld { java: JavaInfo, needed: u32 },
    /// The Java answered and is a later one than Java 8, the only one the game runs on.
    #[error(
        "Java {} cannot run this version of Minecraft, which runs on Java 8 only.",
        .java.version
    )]
    Java8Only { java: JavaInfo },
}

impl JavaProblem {
    /// The Java that answered, when the problem is that it does not fit the game.
    pub(crate) fn java(&self) -> Option<&JavaInfo> {
        match self {
            Self::Missing | Self::Unrunnable | Self::NotJava => None,
            Self::TooOld { java, .. } | Self::Java8Only { java } => Some(java),
        }
    }
}

struct Probed {
    modified: Option<SystemTime>,
    java: JavaInfo,
}

/// Asks Java executables what they are, once per file until it changes.
#[derive(Default)]
pub(crate) struct JavaProbe {
    known: Mutex<HashMap<PathBuf, Probed>>,
}

impl JavaProbe {
    pub(crate) async fn probe(&self, path: &Path) -> Result<JavaInfo, JavaProblem> {
        let modified = match tokio::fs::metadata(path).await {
            Ok(metadata) => metadata.modified().ok(),
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Err(JavaProblem::Missing)
            }
            Err(_) => None,
        };
        if let Some(known) = self.known.lock().await.get(path) {
            if known.modified == modified {
                return Ok(known.java.clone());
            }
        }
        let java = run(path).await?;
        self.known.lock().await.insert(
            path.to_owned(),
            Probed {
                modified,
                java: java.clone(),
            },
        );
        Ok(java)
    }
}

async fn run(path: &Path) -> Result<JavaInfo, JavaProblem> {
    let mut command = Command::new(path);
    command
        .arg(VERSION)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let answer = async { spawn(&mut command).await?.wait_with_output().await };
    let output = match tokio::time::timeout(PROBE_WAIT, answer).await {
        Ok(Ok(output)) => output,
        Ok(Err(error)) => {
            log::warn!(
                "{} could not be started to ask what Java it is: {error}",
                path.display()
            );
            return Err(JavaProblem::Unrunnable);
        }
        Err(_) => {
            log::warn!(
                "{} did not say what Java it is within {} seconds",
                path.display(),
                PROBE_WAIT.as_secs()
            );
            return Err(JavaProblem::Unrunnable);
        }
    };
    if !output.status.success() {
        return Err(JavaProblem::NotJava);
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let (version, major) = version_of(&stderr).ok_or(JavaProblem::NotJava)?;
    Ok(JavaInfo {
        path: path.to_string_lossy().into_owned(),
        version,
        major,
        vendor: vendor_of(path).await,
    })
}

fn version_of(stderr: &str) -> Option<(String, u32)> {
    let line = stderr.lines().find(|line| line.contains(" version \""))?;
    let start = line.find('"')? + 1;
    let end = start + line[start..].find('"')?;
    let version = &line[start..end];
    let mut parts = version.split(['.', '_', '+', '-']);
    let first: u32 = parts.next()?.parse().ok()?;
    let major = match first {
        1 => parts.next()?.parse().ok()?,
        major => major,
    };
    Some((version.to_owned(), major))
}

async fn vendor_of(executable: &Path) -> Option<String> {
    let home = executable.parent()?.parent()?;
    let release = tokio::fs::read_to_string(home.join(RELEASE_FILE))
        .await
        .ok()?;
    let line = release
        .lines()
        .find_map(|line| line.strip_prefix(IMPLEMENTOR_KEY))?;
    let vendor = line.trim().trim_matches('"').trim();
    (!vendor.is_empty()).then(|| vendor.to_owned())
}

/// The executable to run the game with when `picked` is a Java: on Windows the `javaw` next to a picked `java`, which opens no console window.
pub(crate) async fn preferred(picked: &Path) -> PathBuf {
    if !cfg!(windows) {
        return picked.to_owned();
    }
    let name = picked
        .file_name()
        .map(|name| name.to_string_lossy().to_ascii_lowercase());
    if name.as_deref() != Some("java.exe") {
        return picked.to_owned();
    }
    let windowless = picked.with_file_name("javaw.exe");
    let found = tokio::fs::metadata(&windowless).await;
    match found.is_ok_and(|found| found.is_file()) {
        true => windowless,
        false => picked.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use launcher_testing::Scratch;

    use super::*;

    const VERSION_21: &str = "openjdk version \"21.0.8\" 2025-07-15 LTS\nOpenJDK Runtime Environment Temurin-21.0.8+9 (build 21.0.8+9-LTS)\nOpenJDK 64-Bit Server VM Temurin-21.0.8+9 (build 21.0.8+9-LTS, mixed mode, sharing)\n";
    const VERSION_8: &str =
        "java version \"1.8.0_461\"\nJava(TM) SE Runtime Environment (build 1.8.0_461-b11)\n";

    #[test]
    fn version_line_tells_the_major() {
        assert_eq!(version_of(VERSION_21), Some(("21.0.8".to_owned(), 21)));
        assert_eq!(version_of(VERSION_8), Some(("1.8.0_461".to_owned(), 8)));
        assert_eq!(
            version_of("openjdk version \"17\" 2021-09-14\n"),
            Some(("17".to_owned(), 17))
        );
        assert_eq!(
            version_of("openjdk version \"25-ea\" 2025-09-16\n"),
            Some(("25-ea".to_owned(), 25))
        );
        assert_eq!(version_of("game output\n"), None);
        assert_eq!(version_of(""), None);
    }

    #[test]
    fn info_serialises_for_the_ui() {
        let java = JavaInfo::for_tests("21.0.8", 21);
        let value = serde_json::to_value(&java).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "path": "java",
                "version": "21.0.8",
                "major": 21,
                "vendor": null
            })
        );
    }

    #[test]
    fn an_older_java_does_not_fit_and_a_newer_one_does_except_for_java_8_versions() {
        let java = JavaInfo::for_tests("17.0.15", 17);
        assert_eq!(java.clone().fitting(17), Ok(java.clone()));
        let too_old = java.clone().fitting(21).unwrap_err();
        assert_eq!(too_old.java(), Some(&java));
        assert_eq!(
            too_old.to_string(),
            "Java 17.0.15 is too old for this version of Minecraft, which asks for Java 21."
        );
        assert_eq!(too_old, JavaProblem::TooOld { java, needed: 21 });

        let newer = JavaInfo::for_tests("21.0.8", 21);
        assert_eq!(newer.clone().fitting(17), Ok(newer.clone()));
        let not_eight = newer.clone().fitting(8).unwrap_err();
        assert_eq!(
            not_eight.to_string(),
            "Java 21.0.8 cannot run this version of Minecraft, which runs on Java 8 only."
        );
        assert_eq!(not_eight, JavaProblem::Java8Only { java: newer });
        let eight = JavaInfo::for_tests("1.8.0_461", 8);
        assert_eq!(eight.clone().fitting(8), Ok(eight));
        assert_eq!(JavaProblem::Missing.java(), None);
    }

    #[tokio::test]
    async fn program_that_is_not_java_is_told_apart_from_one_that_is_missing() {
        let probe = JavaProbe::default();
        let missing = probe.probe(Path::new("no-such-java-anywhere")).await;
        assert_eq!(missing, Err(JavaProblem::Missing));

        let dir = Scratch::new("java-probe");
        let not_java = dir.join("notes.txt");
        std::fs::write(&not_java, "hello").unwrap();
        let result = probe.probe(&not_java).await;
        assert!(
            matches!(result, Err(JavaProblem::Unrunnable | JavaProblem::NotJava)),
            "{result:?}"
        );
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn picked_java_exe_becomes_the_javaw_next_to_it() {
        let dir = Scratch::new("java-preferred");
        let java = dir.join("java.exe");
        std::fs::write(&java, "").unwrap();
        assert_eq!(preferred(&java).await, java);
        let javaw = dir.join("javaw.exe");
        std::fs::write(&javaw, "").unwrap();
        assert_eq!(preferred(&java).await, javaw);
        assert_eq!(preferred(&javaw).await, javaw);
    }
}
