use std::{
    collections::{BTreeMap, BTreeSet},
    io,
    path::{Path, PathBuf},
    process::Stdio,
    time::{Duration, Instant},
};

use serde::Deserialize;
use tokio::process::Command;

use crate::{
    archive::{self, Extract},
    error::InstallError,
    job::Job,
    layout::safe_relative,
    maven,
    minecraft::LIBRARIES_DIR,
    mojang::{Library, Published},
};

const SIDE: &str = "client";
const PROCESSOR_TIMEOUT: Duration = Duration::from_secs(600);
const OUTPUT_LINES_LOGGED: usize = 40;
const TASK_FLAG: &str = "--task";
const OUTPUT_FLAG: &str = "--output";
const SIDE_FLAG: &str = "--side";
const VERSION_FLAG: &str = "--version";
const MAPPINGS_TASK: &str = "DOWNLOAD_MOJMAPS";
const MAPPINGS_FLAGS: [&str; 4] = [TASK_FLAG, VERSION_FLAG, SIDE_FLAG, OUTPUT_FLAG];
const MADE_DIR: &str = "made";

/// Where the processors of an install write their outputs: a folder of its own below the work folder, each output at the path it has in the shared folder. Nothing in the shared folder, where other builds run on files of the same name, is written before every processor has run.
pub(crate) fn made_dir(work: &Path) -> PathBuf {
    work.join(MADE_DIR)
}

/// The part of a loader installer's `install_profile.json` a client install reads.
#[derive(Debug, Deserialize)]
pub(crate) struct InstallProfile {
    pub minecraft: String,
    #[serde(default)]
    pub libraries: Vec<Library>,
    #[serde(default)]
    processors: Vec<Processor>,
    #[serde(default)]
    data: BTreeMap<String, Sided>,
}

#[derive(Debug, Deserialize)]
struct Sided {
    #[serde(default)]
    client: Option<String>,
}

#[derive(Debug, Deserialize)]
struct Processor {
    #[serde(default)]
    sides: Option<Vec<String>>,
    jar: String,
    #[serde(default)]
    classpath: Vec<String>,
    #[serde(default)]
    args: Vec<String>,
}

/// Where the processors of one install find their files.
pub(crate) struct Places<'a> {
    pub shared: &'a Path,
    pub minecraft_version: &'a str,
    pub client_jar: &'a Path,
    pub installer: &'a Path,
    /// Files the processors read from the installer are unpacked into this folder.
    pub work: &'a Path,
}

/// One Java program of the installer, ready to run.
#[derive(Debug)]
pub(crate) struct Run {
    name: String,
    jar: PathBuf,
    class_path: Vec<PathBuf>,
    arguments: Vec<String>,
}

/// A file the launcher downloads itself instead of letting a processor do it.
#[derive(Debug)]
pub(crate) struct OwnDownload {
    /// Relative to the shared folder, with forward slashes.
    pub path: String,
    pub source: Published,
}

/// Everything the processors of a profile need, worked out before any of them runs.
#[derive(Debug, Default)]
pub(crate) struct Prepared {
    pub runs: Vec<Run>,
    pub extracts: Vec<Extract>,
    pub downloads: Vec<OwnDownload>,
    /// Files the processors write: the ones they are told about through the profile's data and that the launcher does not download. Relative to the shared folder, with forward slashes, and the processors are pointed at the same path below `made_dir`, where all of them have to exist once the last one has run.
    pub outputs: Vec<String>,
}

enum Value {
    Text(String),
    Library(String),
}

struct Tokens<'a> {
    shared: &'a Path,
    made: PathBuf,
    written: BTreeSet<String>,
    values: BTreeMap<String, Value>,
}

impl Tokens<'_> {
    fn text(&self, name: &str) -> Option<String> {
        Some(match self.values.get(name)? {
            Value::Text(text) => text.clone(),
            Value::Library(path) if self.written.contains(path) => absolute(&self.made, path),
            Value::Library(path) => absolute(self.shared, path),
        })
    }

    fn library(&self, argument: &str) -> Option<&str> {
        let name = argument.strip_prefix('{')?.strip_suffix('}')?;
        match self.values.get(name)? {
            Value::Library(path) => Some(path),
            Value::Text(_) => None,
        }
    }
}

fn absolute(shared: &Path, relative: &str) -> String {
    shared.join(relative).to_string_lossy().into_owned()
}

fn library_path(name: &str) -> Result<String, InstallError> {
    let path = maven::artifact_path(name).ok_or(InstallError::UnsafePath)?;
    Ok(format!("{LIBRARIES_DIR}/{path}"))
}

fn bracketed(text: &str) -> Option<&str> {
    text.strip_prefix('[')?.strip_suffix(']')
}

fn quoted(text: &str) -> Option<&str> {
    text.strip_prefix('\'')?.strip_suffix('\'')
}

fn fill(argument: &str, tokens: &Tokens) -> Result<String, InstallError> {
    let unknown = |name: &str| {
        log::error!("a processor argument names {{{name}}}, which the installer does not define");
        InstallError::Profile
    };
    let mut filled = String::with_capacity(argument.len());
    let mut characters = argument.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => filled.extend(characters.next()),
            '\'' => filled.extend(characters.by_ref().take_while(|next| *next != '\'')),
            '{' => {
                let name: String = characters
                    .by_ref()
                    .take_while(|next| *next != '}')
                    .collect();
                filled.push_str(&tokens.text(&name).ok_or_else(|| unknown(&name))?);
            }
            other => filled.push(other),
        }
    }
    Ok(filled)
}

/// Works out what the client processors of a profile run with. `mappings` is what Mojang publishes as the client mappings of the Minecraft version: with it, the launcher downloads them itself and the processor that would is left out, unless the processor is asked to change them on the way (Forge's `--sanitize`). `is_downloaded` says whether the launcher downloads the file at a path of the shared folder: such a file is read where it lies, every other file the processors are told about is one they write, below `made_dir`.
pub(crate) fn prepare(
    profile: &InstallProfile,
    places: &Places,
    mappings: Option<&Published>,
    is_downloaded: impl Fn(&str) -> bool,
) -> Result<Prepared, InstallError> {
    let mut prepared = Prepared::default();
    let mut tokens = Tokens {
        shared: places.shared,
        made: made_dir(places.work),
        written: BTreeSet::new(),
        values: BTreeMap::new(),
    };
    let text = |path: &Path| Value::Text(path.to_string_lossy().into_owned());

    for (name, value) in &profile.data {
        let Some(value) = &value.client else {
            continue;
        };
        let value = if let Some(artifact) = bracketed(value) {
            Value::Library(library_path(artifact)?)
        } else if let Some(literal) = quoted(value) {
            Value::Text(literal.to_owned())
        } else {
            let entry = value.trim_start_matches('/');
            let target = places
                .work
                .join(safe_relative(entry).ok_or(InstallError::UnsafePath)?);
            let value = text(&target);
            prepared.extracts.push(Extract {
                entry: entry.to_owned(),
                target,
                measured: None,
            });
            value
        };
        tokens.values.insert(name.clone(), value);
    }
    tokens.values.extend([
        ("SIDE".to_owned(), Value::Text(SIDE.to_owned())),
        (
            "MINECRAFT_VERSION".to_owned(),
            Value::Text(places.minecraft_version.to_owned()),
        ),
        ("MINECRAFT_JAR".to_owned(), text(places.client_jar)),
        ("ROOT".to_owned(), text(places.shared)),
        ("INSTALLER".to_owned(), text(places.installer)),
        (
            "LIBRARY_DIR".to_owned(),
            text(&places.shared.join(LIBRARIES_DIR)),
        ),
    ]);

    let on_this_side = |processor: &&Processor| {
        processor
            .sides
            .as_ref()
            .is_none_or(|sides| sides.iter().any(|side| side == SIDE))
    };
    let mut named = BTreeSet::new();
    let mut running = Vec::new();
    for processor in profile.processors.iter().filter(on_this_side) {
        let libraries = processor
            .args
            .iter()
            .filter_map(|argument| tokens.library(argument));
        named.extend(libraries.map(str::to_owned));
        match own_download(processor, &tokens, places, mappings)? {
            Some(download) => prepared.downloads.push(download),
            None => running.push(processor),
        }
    }
    let downloads = &prepared.downloads;
    named.retain(|path| {
        !is_downloaded(path) && !downloads.iter().any(|download| download.path == *path)
    });
    tokens.written = named;

    for processor in running {
        let mut class_path = Vec::new();
        for name in std::iter::once(&processor.jar).chain(&processor.classpath) {
            let path = places.shared.join(library_path(name)?);
            if !class_path.contains(&path) {
                class_path.push(path);
            }
        }
        let arguments = processor
            .args
            .iter()
            .map(|argument| match bracketed(argument) {
                Some(artifact) => Ok(absolute(places.shared, &library_path(artifact)?)),
                None => fill(argument, &tokens),
            })
            .collect::<Result<_, InstallError>>()?;
        prepared.runs.push(Run {
            name: processor.jar.clone(),
            jar: class_path[0].clone(),
            class_path,
            arguments,
        });
    }
    prepared.outputs = tokens.written.into_iter().collect();
    Ok(prepared)
}

fn own_download(
    processor: &Processor,
    tokens: &Tokens,
    places: &Places,
    mappings: Option<&Published>,
) -> Result<Option<OwnDownload>, InstallError> {
    let after = |flag: &str| {
        let position = processor
            .args
            .iter()
            .position(|argument| argument == flag)?;
        processor.args.get(position + 1)
    };
    let only_mapping_flags = processor.args.len() == 2 * MAPPINGS_FLAGS.len()
        && processor
            .args
            .iter()
            .step_by(2)
            .all(|flag| MAPPINGS_FLAGS.contains(&flag.as_str()));
    let downloads_mappings =
        only_mapping_flags && after(TASK_FLAG).is_some_and(|task| task == MAPPINGS_TASK);
    let (true, Some(mappings), Some(output)) = (downloads_mappings, mappings, after(OUTPUT_FLAG))
    else {
        return Ok(None);
    };
    let Some(path) = tokens.library(output) else {
        return Ok(None);
    };
    for (flag, expected) in [(SIDE_FLAG, SIDE), (VERSION_FLAG, places.minecraft_version)] {
        let value = after(flag).map(|value| fill(value, tokens)).transpose()?;
        if value.as_deref() != Some(expected) {
            return Ok(None);
        }
    }
    Ok(Some(OwnDownload {
        path: path.to_owned(),
        source: mappings.clone(),
    }))
}

/// Runs one processor with `java` and waits for it. Its output goes to the launcher log when it fails.
pub(crate) async fn run(java: &Path, work: &Path, run: &Run) -> Result<(), InstallError> {
    let failed = |reason: String| {
        log::error!("processor {} failed: {reason}", run.name);
        InstallError::Processor(io::Error::other(reason))
    };
    let main_class = archive::main_class(&run.jar).await?;
    let separator = if cfg!(windows) { ";" } else { ":" };
    let class_path: Vec<_> = run
        .class_path
        .iter()
        .map(|path| path.to_string_lossy())
        .collect();

    let untied = |error: io::Error| {
        log::warn!(
            "processor {} may keep running after the launcher is closed: {error}",
            run.name
        )
    };
    let job = Job::new().map_err(untied).ok();
    let started = Instant::now();
    let mut command = Command::new(java);
    command
        .arg("-cp")
        .arg(class_path.join(separator))
        .arg(&main_class)
        .args(&run.arguments)
        .current_dir(work)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    if let Some(job) = &job {
        job.prepare(&mut command);
    }
    let child = command.spawn().map_err(InstallError::Processor)?;
    if let Some(Err(error)) = job.as_ref().map(|job| job.hold(&child)) {
        untied(error);
    }
    let output = tokio::time::timeout(PROCESSOR_TIMEOUT, child.wait_with_output())
        .await
        .map_err(|_| failed("it did not finish in time".to_owned()))?
        .map_err(InstallError::Processor)?;

    if !output.status.success() {
        for stream in [&output.stdout, &output.stderr] {
            let text = String::from_utf8_lossy(stream);
            let lines: Vec<_> = text.lines().collect();
            for line in &lines[lines.len().saturating_sub(OUTPUT_LINES_LOGGED)..] {
                log::error!("{}: {line}", run.name);
            }
        }
        return Err(failed(format!("it ended with {}", output.status)));
    }
    log::info!(
        "processor {} finished in {:.1?}",
        run.name,
        started.elapsed()
    );
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::json;

    use launcher_testing::Scratch;

    use super::*;
    use crate::{
        hash::Sha1,
        testing::{archive_of, calls, fake_java},
    };

    pub(crate) const TOOL: &str = "net.neoforged.installertools:installertools:2.1.2";
    pub(crate) const TOOL_PATH: &str =
        "net/neoforged/installertools/installertools/2.1.2/installertools-2.1.2.jar";
    pub(crate) const TOOL_CLASS: &str = "net.neoforged.installertools.ConsoleTool";
    const PATCHED: &str = "libraries/net/neoforged/neoforge/21.1.249/neoforge-21.1.249-client.jar";
    const MOJMAPS: &str =
        "libraries/net/minecraft/client/1.21.1-20240808/client-1.21.1-20240808-mappings.txt";

    pub(crate) fn tool_jar() -> Vec<u8> {
        let manifest = format!("Manifest-Version: 1.0\nMain-Class: {TOOL_CLASS}\n");
        archive_of(&[("META-INF/MANIFEST.MF", manifest.as_bytes())])
    }

    fn profile(processors: serde_json::Value) -> InstallProfile {
        serde_json::from_value(json!({
            "minecraft": "1.21.1",
            "data": {
                "MOJMAPS": {
                    "client": "[net.minecraft:client:1.21.1-20240808:mappings@txt]",
                    "server": "[net.minecraft:server:1.21.1-20240808:mappings@txt]",
                },
                "PATCHED": {"client": "[net.neoforged:neoforge:21.1.249:client]"},
                "BINPATCH": {"client": "/data/client.lzma", "server": "/data/server.lzma"},
                "MCP_VERSION": {"client": "'1.21.1-20240808'"},
                "SERVER_ONLY": {"server": "[net.minecraft:server:1.21.1:unpacked]"},
            },
            "processors": processors,
        }))
        .unwrap()
    }

    fn places(shared: &Path) -> (PathBuf, PathBuf, PathBuf) {
        (
            shared.join("minecraft").join("1.21.1").join("client.jar"),
            shared.join("neoforge").join("installer.jar"),
            shared.join("neoforge").join("work"),
        )
    }

    fn prepare_in(
        shared: &Path,
        profile: &InstallProfile,
        mappings: Option<&Published>,
    ) -> Result<Prepared, InstallError> {
        let (client_jar, installer, work) = places(shared);
        let places = Places {
            shared,
            minecraft_version: "1.21.1",
            client_jar: &client_jar,
            installer: &installer,
            work: &work,
        };
        prepare(profile, &places, mappings, |_| false)
    }

    fn mappings() -> Published {
        Published {
            url: "https://example.com/client.txt".into(),
            size: 8,
            sha1: Sha1::of(b"mappings"),
        }
    }

    #[test]
    fn client_processors_get_their_class_path_and_filled_arguments() {
        let shared = Path::new("shared");
        let profile = profile(json!([
            {"sides": ["server"], "jar": TOOL, "classpath": [TOOL], "args": ["--task", "EXTRACT_FILES", "--to", "{SERVER_ONLY}"]},
            {"sides": ["client"], "jar": TOOL, "classpath": [TOOL, "net.sf.jopt-simple:jopt-simple:5.0.4"], "args": [
                "--input", "{MINECRAFT_JAR}", "--side", "{SIDE}", "--version", "{MINECRAFT_VERSION}",
                "--mcp", "{MCP_VERSION}", "--to", "{ROOT}/libraries/", "--from", "{INSTALLER}", "--in", "{LIBRARY_DIR}",
            ]},
            {"jar": "net.neoforged.installertools:binarypatcher:2.1.2:fatjar", "args": [
                "--clean", "[net.neoforged:neoform:1.21.1-20240808@zip]", "--output", "{PATCHED}", "--apply", "{BINPATCH}",
            ]},
        ]));

        let prepared = prepare_in(shared, &profile, None).unwrap();

        let (client_jar, installer, work) = places(shared);
        let text = |path: &Path| path.to_string_lossy().into_owned();
        let libraries = shared.join("libraries");
        assert_eq!(prepared.runs.len(), 2);
        let first = &prepared.runs[0];
        assert_eq!(first.name, TOOL);
        assert_eq!(first.jar, libraries.join(TOOL_PATH));
        assert_eq!(
            first.class_path,
            [
                libraries.join(TOOL_PATH),
                libraries.join("net/sf/jopt-simple/jopt-simple/5.0.4/jopt-simple-5.0.4.jar")
            ]
        );
        assert_eq!(
            first.arguments,
            [
                "--input",
                &text(&client_jar),
                "--side",
                "client",
                "--version",
                "1.21.1",
                "--mcp",
                "1.21.1-20240808",
                "--to",
                &format!("{}/libraries/", text(shared)),
                "--from",
                &text(&installer),
                "--in",
                &text(&libraries),
            ]
        );
        let second = &prepared.runs[1];
        assert_eq!(
            second.class_path,
            [libraries.join(
                "net/neoforged/installertools/binarypatcher/2.1.2/binarypatcher-2.1.2-fatjar.jar"
            )]
        );
        assert_eq!(
            second.arguments,
            [
                "--clean",
                &text(&shared.join(
                    "libraries/net/neoforged/neoform/1.21.1-20240808/neoform-1.21.1-20240808.zip"
                )),
                "--output",
                &text(&made_dir(&work).join(PATCHED)),
                "--apply",
                &text(&work.join("data/client.lzma")),
            ]
        );

        assert_eq!(prepared.outputs, [PATCHED]);
        assert_eq!(prepared.extracts.len(), 1);
        assert_eq!(prepared.extracts[0].entry, "data/client.lzma");
        assert_eq!(prepared.extracts[0].target, work.join("data/client.lzma"));
        assert!(prepared.downloads.is_empty());
    }

    #[test]
    fn mappings_are_downloaded_by_the_launcher_instead_of_a_processor() {
        let shared = Path::new("shared");
        let download = json!({"jar": TOOL, "args": [
            "--task", "DOWNLOAD_MOJMAPS", "--version", "1.21.1", "--side", "{SIDE}", "--output", "{MOJMAPS}",
        ]});
        let merge =
            json!({"jar": TOOL, "args": ["--task", "MERGE_MAPPING", "--right", "{MOJMAPS}"]});
        let profile = profile(json!([download, merge]));

        let prepared = prepare_in(shared, &profile, Some(&mappings())).unwrap();
        assert_eq!(prepared.runs.len(), 1);
        assert_eq!(prepared.runs[0].arguments[1], "MERGE_MAPPING");
        assert_eq!(prepared.downloads.len(), 1);
        assert_eq!(prepared.downloads[0].path, MOJMAPS);
        assert_eq!(prepared.downloads[0].source.sha1, Sha1::of(b"mappings"));
        assert!(prepared.outputs.is_empty());
        let text = |path: &Path| path.to_string_lossy().into_owned();
        assert_eq!(
            prepared.runs[0].arguments[3],
            text(&shared.join(MOJMAPS)),
            "what the launcher downloads is read where it lies"
        );

        let left_to_the_processor = prepare_in(shared, &profile, None).unwrap();
        assert_eq!(left_to_the_processor.runs.len(), 2);
        assert!(left_to_the_processor.downloads.is_empty());
        assert_eq!(left_to_the_processor.outputs, [MOJMAPS]);
        let made = text(&made_dir(&places(shared).2).join(MOJMAPS));
        assert_eq!(left_to_the_processor.runs[0].arguments[7], made);
        assert_eq!(
            left_to_the_processor.runs[1].arguments[3], made,
            "a later processor reads an output where the earlier one wrote it"
        );
    }

    #[test]
    fn file_the_launcher_downloads_as_a_library_is_no_output() {
        let shared = Path::new("shared");
        let profile = profile(json!([{"jar": TOOL, "args": [
            "--clean", "{MOJMAPS}", "--output", "{PATCHED}",
        ]}]));
        let (client_jar, installer, work) = places(shared);
        let places = Places {
            shared,
            minecraft_version: "1.21.1",
            client_jar: &client_jar,
            installer: &installer,
            work: &work,
        };

        let prepared = prepare(&profile, &places, None, |path| path == MOJMAPS).unwrap();

        let text = |path: &Path| path.to_string_lossy().into_owned();
        assert_eq!(prepared.outputs, [PATCHED]);
        assert_eq!(
            prepared.runs[0].arguments,
            [
                "--clean",
                &text(&shared.join(MOJMAPS)),
                "--output",
                &text(&made_dir(&work).join(PATCHED)),
            ]
        );
    }

    #[test]
    fn mappings_of_another_version_or_side_are_left_to_the_processor() {
        let shared = Path::new("shared");
        for (version, side, output) in [
            ("1.21.4", "{SIDE}", "{MOJMAPS}"),
            ("1.21.1", "server", "{MOJMAPS}"),
            ("1.21.1", "{SIDE}", "{ROOT}/mappings.txt"),
        ] {
            let profile = profile(json!([{"jar": TOOL, "args": [
                "--task", "DOWNLOAD_MOJMAPS", "--version", version, "--side", side, "--output", output,
            ]}]));
            let prepared = prepare_in(shared, &profile, Some(&mappings())).unwrap();
            assert_eq!(prepared.runs.len(), 1, "{version} {side} {output}");
            assert!(prepared.downloads.is_empty());
        }
    }

    #[test]
    fn mappings_the_processor_changes_on_the_way_are_left_to_it() {
        let shared = Path::new("shared");
        let profile = profile(json!([{"jar": TOOL, "args": [
            "--task", "DOWNLOAD_MOJMAPS", "--sanitize", "--version", "1.21.1", "--side", "{SIDE}", "--output", "{MOJMAPS}",
        ]}]));

        let prepared = prepare_in(shared, &profile, Some(&mappings())).unwrap();

        assert_eq!(prepared.runs.len(), 1);
        assert!(prepared.runs[0]
            .arguments
            .contains(&"--sanitize".to_owned()));
        assert!(prepared.downloads.is_empty());
        assert_eq!(prepared.outputs, [MOJMAPS]);
    }

    #[test]
    fn profile_that_points_outside_its_folders_is_refused() {
        let shared = Path::new("shared");
        let unsafe_profiles = [
            json!({"data": {"BINPATCH": {"client": "/../../evil.lzma"}}}),
            json!({"data": {"BINPATCH": {"client": "/data/../../../evil.lzma"}}}),
            json!({"data": {"PATCHED": {"client": "[net.neoforged:../../../evil:1.0]"}}}),
            json!({"data": {"PATCHED": {"client": "[..:evil:1.0]"}}}),
            json!({"processors": [{"jar": "..:evil:1.0"}]}),
            json!({"processors": [{"jar": TOOL, "classpath": ["a:b"]}]}),
            json!({"processors": [{"jar": TOOL, "args": ["[a:../../b:1.0]"]}]}),
        ];
        for mut value in unsafe_profiles {
            value["minecraft"] = json!("1.21.1");
            let profile: InstallProfile = serde_json::from_value(value.clone()).unwrap();
            assert!(
                matches!(
                    prepare_in(shared, &profile, None),
                    Err(InstallError::UnsafePath)
                ),
                "{value}"
            );
        }
    }

    #[test]
    fn arguments_are_filled_the_way_the_installer_does() {
        let tokens = Tokens {
            shared: Path::new("shared"),
            made: PathBuf::from("made"),
            written: BTreeSet::from(["libraries/b.jar".to_owned()]),
            values: BTreeMap::from([
                ("SIDE".to_owned(), Value::Text("client".to_owned())),
                (
                    "PATCHED".to_owned(),
                    Value::Library("libraries/a.jar".to_owned()),
                ),
                (
                    "MC_SRG".to_owned(),
                    Value::Library("libraries/b.jar".to_owned()),
                ),
            ]),
        };
        let patched = absolute(Path::new("shared"), "libraries/a.jar");
        assert_eq!(
            fill("{MC_SRG}", &tokens).unwrap(),
            absolute(Path::new("made"), "libraries/b.jar")
        );

        assert_eq!(fill("--task", &tokens).unwrap(), "--task");
        assert_eq!(fill("{SIDE}", &tokens).unwrap(), "client");
        assert_eq!(
            fill("{PATCHED}.{SIDE}!", &tokens).unwrap(),
            format!("{patched}.client!")
        );
        assert_eq!(fill("'{SIDE}' it's", &tokens).unwrap(), "{SIDE} its");
        assert_eq!(fill(r"\{SIDE\} \\", &tokens).unwrap(), r"{SIDE} \");
        assert!(matches!(
            fill("{UNKNOWN}", &tokens),
            Err(InstallError::Profile)
        ));
    }

    #[tokio::test]
    async fn processor_runs_with_java_and_its_failure_is_reported() {
        let dir = Scratch::new("processors-run");
        let java = fake_java(&dir);
        let work = dir.join("work");
        std::fs::create_dir(&work).unwrap();
        let jar = dir.join("tool.jar");
        std::fs::write(&jar, tool_jar()).unwrap();
        let output = dir.join("out").join("patched.jar");
        let trigger = dir.join("trigger");
        let run_of = |arguments: &[&str]| Run {
            name: TOOL.into(),
            jar: jar.clone(),
            class_path: vec![jar.clone(), dir.join("other.jar")],
            arguments: arguments.iter().map(|text| (*text).to_owned()).collect(),
        };
        let text = |path: &Path| path.to_string_lossy().into_owned();

        let writes = run_of(&["--task", "PATCH", "--output", &text(&output)]);
        run(&java, &work, &writes).await.unwrap();

        assert!(output.is_file());
        let calls = calls(&dir);
        assert_eq!(calls.len(), 1);
        let separator = if cfg!(windows) { ";" } else { ":" };
        let class_path = format!("{}{separator}{}", text(&jar), text(&dir.join("other.jar")));
        assert!(calls[0].contains(&class_path), "{}", calls[0]);
        assert!(calls[0].contains(&format!("{TOOL_CLASS} --task PATCH --output")));

        std::fs::write(&trigger, b"").unwrap();
        let fails = run_of(&["--fail-if-exists", &text(&trigger)]);
        assert!(matches!(
            run(&java, &work, &fails).await,
            Err(InstallError::Processor(_))
        ));

        let missing_java = dir.join("no-such-java");
        assert!(matches!(
            run(&missing_java, &work, &writes).await,
            Err(InstallError::Processor(_))
        ));
    }
}
