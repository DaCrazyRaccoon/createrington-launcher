use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, SystemTime},
};

use serde::Serialize;
use tokio::{process::Command, sync::Mutex};

use crate::jvm::GarbageCollector;

const PROBE_WAIT: Duration = Duration::from_secs(15);
const PRINT_FLAGS: &str = "-XX:+PrintFlagsFinal";
const VERSION: &str = "-version";
const RELEASE_FILE: &str = "release";
const IMPLEMENTOR_KEY: &str = "IMPLEMENTOR=";
const GENERATIONAL_FLAG: &str = "ZGenerational";
/// ZGC is generational by default from this Java on, without a flag to say so.
const GENERATIONAL_DEFAULT_FROM: u32 = 24;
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
    /// The collectors this Java can run the game with, Java's default first.
    pub collectors: Vec<GarbageCollector>,
    #[serde(skip)]
    generational_flag: bool,
}

impl JavaInfo {
    pub(crate) fn has_generational_flag(&self) -> bool {
        self.generational_flag
    }

    pub(crate) fn supports(&self, collector: GarbageCollector) -> bool {
        self.collectors.contains(&collector)
    }

    #[cfg(test)]
    pub(crate) fn for_tests(version: &str, major: u32, flags: &[&str]) -> Self {
        let flags: Vec<String> = flags.iter().map(|flag| (*flag).to_owned()).collect();
        Self::from_parts(
            PathBuf::from("java"),
            version.to_owned(),
            major,
            None,
            &flags,
        )
    }

    fn from_parts(
        path: PathBuf,
        version: String,
        major: u32,
        vendor: Option<String>,
        flags: &[String],
    ) -> Self {
        let has = |flag: &str| flags.iter().any(|known| known == flag);
        let generational_flag = has(GENERATIONAL_FLAG);
        let mut collectors = vec![GarbageCollector::Default];
        if has("UseZGC") && (generational_flag || major >= GENERATIONAL_DEFAULT_FROM) {
            collectors.push(GarbageCollector::Zgc);
        }
        if has("UseShenandoahGC") {
            collectors.push(GarbageCollector::Shenandoah);
        }
        Self {
            path: path.to_string_lossy().into_owned(),
            version,
            major,
            vendor,
            collectors,
            generational_flag,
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
        .args([PRINT_FLAGS, VERSION])
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let output = tokio::time::timeout(PROBE_WAIT, command.output())
        .await
        .map_err(|_| JavaProblem::Unrunnable)?
        .map_err(|_| JavaProblem::Unrunnable)?;
    if !output.status.success() {
        return Err(JavaProblem::NotJava);
    }
    let stdout = String::from_utf8_lossy(&output.stdout);
    let stderr = String::from_utf8_lossy(&output.stderr);
    let (version, major) = version_of(&stderr).ok_or(JavaProblem::NotJava)?;
    let flags = flags_of(&stdout);
    let vendor = vendor_of(path).await;
    Ok(JavaInfo::from_parts(
        path.to_owned(),
        version,
        major,
        vendor,
        &flags,
    ))
}

/// The version Java prints in quotes on its first line, and its major: `1.8.0_461` is Java 8, `21.0.8` Java 21.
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

/// The names of the flags `-XX:+PrintFlagsFinal` lists, one per line as `type Name = value {kind}`.
fn flags_of(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter_map(|line| {
            let mut words = line.split_whitespace();
            let _kind = words.next()?;
            let name = words.next()?;
            (words.next()? == "=").then(|| name.to_owned())
        })
        .collect()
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
    use super::*;

    const VERSION_21: &str = "openjdk version \"21.0.8\" 2025-07-15 LTS\nOpenJDK Runtime Environment Temurin-21.0.8+9 (build 21.0.8+9-LTS)\nOpenJDK 64-Bit Server VM Temurin-21.0.8+9 (build 21.0.8+9-LTS, mixed mode, sharing)\n";
    const VERSION_8: &str =
        "java version \"1.8.0_461\"\nJava(TM) SE Runtime Environment (build 1.8.0_461-b11)\n";
    const FLAGS: &str = "[Global flags]\n     intx ActiveProcessorCount                     = -1                                        {product} {default}\n     bool UseG1GC                                  = true                                      {product} {ergonomic}\n     bool UseShenandoahGC                          = false                                     {product} {default}\n     bool UseZGC                                   = false                                     {product} {default}\n     bool ZGenerational                            = false                                     {product} {default}\n    ccstr ZStatisticsInterval                      =                                           {product} {default}\nopenjdk version \"21.0.8\" 2025-07-15 LTS\n";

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
    fn flags_are_read_by_name_and_decide_the_collectors() {
        let flags = flags_of(FLAGS);
        assert_eq!(
            flags,
            [
                "ActiveProcessorCount",
                "UseG1GC",
                "UseShenandoahGC",
                "UseZGC",
                "ZGenerational",
                "ZStatisticsInterval"
            ]
        );
        let java = JavaInfo::from_parts(
            PathBuf::from("javaw.exe"),
            "21.0.8".into(),
            21,
            Some("Eclipse Adoptium".into()),
            &flags,
        );
        assert_eq!(java.collectors, GarbageCollector::ALL);
        assert!(java.has_generational_flag());
        assert!(java.supports(GarbageCollector::Zgc));

        let seventeen = JavaInfo::for_tests("17.0.15", 17, &["UseZGC", "UseShenandoahGC"]);
        assert_eq!(
            seventeen.collectors,
            [GarbageCollector::Default, GarbageCollector::Shenandoah]
        );
        let eight = JavaInfo::for_tests("1.8.0_461", 8, &["UseG1GC"]);
        assert_eq!(eight.collectors, [GarbageCollector::Default]);
        let newest = JavaInfo::for_tests("25", 25, &["UseZGC"]);
        assert_eq!(
            newest.collectors,
            [GarbageCollector::Default, GarbageCollector::Zgc]
        );
        assert!(!newest.has_generational_flag());
    }

    #[test]
    fn info_serialises_without_the_flag_detail() {
        let java = JavaInfo::for_tests("21.0.8", 21, &["UseZGC", "ZGenerational"]);
        let value = serde_json::to_value(&java).unwrap();
        assert_eq!(
            value,
            serde_json::json!({
                "path": "java",
                "version": "21.0.8",
                "major": 21,
                "vendor": null,
                "collectors": ["default", "zgc"]
            })
        );
    }

    #[tokio::test]
    async fn program_that_is_not_java_is_told_apart_from_one_that_is_missing() {
        let probe = JavaProbe::default();
        let missing = probe.probe(Path::new("no-such-java-anywhere")).await;
        assert_eq!(missing, Err(JavaProblem::Missing));

        let dir = crate::testing::scratch_dir("java-probe");
        let not_java = dir.join("notes.txt");
        std::fs::write(&not_java, "hello").unwrap();
        let result = probe.probe(&not_java).await;
        assert!(
            matches!(result, Err(JavaProblem::Unrunnable | JavaProblem::NotJava)),
            "{result:?}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[test]
    fn picked_java_exe_becomes_the_javaw_next_to_it() {
        let dir = crate::testing::scratch_dir("java-preferred");
        let java = dir.join("java.exe");
        std::fs::write(&java, "").unwrap();
        assert_eq!(preferred(&java), java);
        let javaw = dir.join("javaw.exe");
        std::fs::write(&javaw, "").unwrap();
        assert_eq!(preferred(&java), javaw);
        assert_eq!(preferred(&javaw), javaw);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
