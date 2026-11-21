use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, SystemTime},
};

use serde::Serialize;
use tokio::{process::Command, sync::Mutex};

const PROBE_WAIT: Duration = Duration::from_secs(15);
const VERSION: &str = "-version";
const RELEASE_FILE: &str = "release";
const IMPLEMENTOR_KEY: &str = "IMPLEMENTOR=";
#[cfg(windows)]
const CREATE_NO_WINDOW: u32 = 0x0800_0000;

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
pub(crate) enum JavaProblem {
    #[error("The file is not there any more.")]
    Missing,
    #[error("Could not run the program.")]
    Unrunnable,
    #[error("The program did not answer as Java does.")]
    NotJava,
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
    let output = match tokio::time::timeout(PROBE_WAIT, command.output()).await {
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
pub(crate) fn preferred(picked: &Path) -> PathBuf {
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
    match windowless.is_file() {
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
    #[test]
    fn picked_java_exe_becomes_the_javaw_next_to_it() {
        let dir = Scratch::new("java-preferred");
        let java = dir.join("java.exe");
        std::fs::write(&java, "").unwrap();
        assert_eq!(preferred(&java), java);
        let javaw = dir.join("javaw.exe");
        std::fs::write(&javaw, "").unwrap();
        assert_eq!(preferred(&java), javaw);
        assert_eq!(preferred(&javaw), javaw);
    }
}
