use std::{
    fmt, io,
    path::{Path, PathBuf},
    process::Stdio,
    sync::{Arc, Mutex, PoisonError},
    time::Duration,
};

use serde::{Deserialize, Serialize};
use tokio::{
    io::{AsyncRead, AsyncReadExt},
    process::{Child, Command},
    sync::Notify,
    task::JoinHandle,
};
#[cfg(windows)]
use windows_sys::Win32::System::Threading::CREATE_NO_WINDOW;

use crate::{
    jvm,
    stored::{InstanceSettings, LauncherSettings},
    texts::{text_in_effect, Text},
};

const OUTPUT_KEPT: usize = 4 * 1024;
const OUTPUT_WAIT: Duration = Duration::from_secs(2);
const BUSY_TRIES: u32 = 10;
const BUSY_PAUSE: Duration = Duration::from_millis(50);

/// A command the player has the launcher run around a start of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum Hook {
    /// Runs before the game starts. The launch waits for it, and a failure cancels the launch.
    PreLaunch,
    /// The game is started through it: the wrapper, then Java with its arguments.
    Wrapper,
    /// Runs once the game has ended.
    PostExit,
}

impl Hook {
    pub(crate) const ALL: [Self; 3] = [Self::PreLaunch, Self::Wrapper, Self::PostExit];
}

impl fmt::Display for Hook {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::PreLaunch => "pre-launch",
            Self::Wrapper => "wrapper",
            Self::PostExit => "post-exit",
        })
    }
}

/// Why a hook command the player typed was not kept. The text is what the player reads.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{reason}")]
pub struct HookRefused {
    pub hook: Hook,
    reason: String,
}

/// A hook command that did not run through. `problem` is what the player reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
#[error("{problem}")]
pub struct HookFailure {
    pub hook: Hook,
    pub problem: String,
    /// The end of what the command printed, empty when it printed nothing.
    pub output: String,
}

/// The launcher's hook commands as the Settings window shows them, as typed and whether each is on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct LauncherHooks {
    pub pre_launch: String,
    pub pre_launch_on: bool,
    pub wrapper: String,
    pub wrapper_on: bool,
    pub post_exit: String,
    pub post_exit_on: bool,
}

impl LauncherHooks {
    pub(crate) fn of(launcher: &LauncherSettings) -> Self {
        let [pre_launch, wrapper, post_exit] =
            Hook::ALL.map(|hook| launcher.texts.typed(Text::Hook(hook)));
        Self {
            pre_launch: pre_launch.text.to_owned(),
            pre_launch_on: pre_launch.on,
            wrapper: wrapper.text.to_owned(),
            wrapper_on: wrapper.on,
            post_exit: post_exit.text.to_owned(),
            post_exit_on: post_exit.on,
        }
    }
}

/// The hook commands of an instance as its Options page shows them: the launcher's for a game without its own, and its own as typed with whether each is the one in effect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct HookSettings {
    /// Empty when the launcher's command is off.
    pub launcher_pre_launch: String,
    pub launcher_wrapper: String,
    pub launcher_post_exit: String,
    pub pre_launch: String,
    pub pre_launch_on: bool,
    pub wrapper: String,
    pub wrapper_on: bool,
    pub post_exit: String,
    pub post_exit_on: bool,
}

impl HookSettings {
    pub(crate) fn of(launcher: &LauncherSettings, own: &InstanceSettings) -> Self {
        let launchers = |hook| {
            let in_use = launcher.texts.in_use(Text::Hook(hook));
            in_use.unwrap_or_default().to_owned()
        };
        let [pre_launch, wrapper, post_exit] =
            Hook::ALL.map(|hook| own.texts.typed(Text::Hook(hook)));
        Self {
            launcher_pre_launch: launchers(Hook::PreLaunch),
            launcher_wrapper: launchers(Hook::Wrapper),
            launcher_post_exit: launchers(Hook::PostExit),
            pre_launch: pre_launch.text.to_owned(),
            pre_launch_on: pre_launch.on,
            wrapper: wrapper.text.to_owned(),
            wrapper_on: wrapper.on,
            post_exit: post_exit.text.to_owned(),
            post_exit_on: post_exit.on,
        }
    }
}

/// The hook commands a launch runs: the instance's own when it has them, else the launcher's when they are on. A command is empty when there is none.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Hooks {
    pub pre_launch: String,
    pub wrapper: String,
    pub post_exit: String,
}

impl Hooks {
    pub(crate) fn of(launcher: &LauncherSettings, own: &InstanceSettings) -> Self {
        let pick = |hook| text_in_effect(&launcher.texts, &own.texts, Text::Hook(hook)).to_owned();
        Self {
            pre_launch: pick(Hook::PreLaunch),
            wrapper: pick(Hook::Wrapper),
            post_exit: pick(Hook::PostExit),
        }
    }

    pub(crate) fn command(&self, hook: Hook) -> &str {
        match hook {
            Hook::PreLaunch => &self.pre_launch,
            Hook::Wrapper => &self.wrapper,
            Hook::PostExit => &self.post_exit,
        }
    }
}

/// What a hook can refer to: `$INST_NAME` and the others in its command, and the same names in its environment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct HookContext {
    pub name: String,
    pub id: String,
    pub dir: PathBuf,
    pub java: PathBuf,
    /// The memory and the Java arguments the game gets, as one line.
    pub java_args: String,
}

impl HookContext {
    pub(crate) fn variables(&self) -> Vec<(&'static str, String)> {
        let dir = self.dir.to_string_lossy().into_owned();
        vec![
            ("INST_NAME", self.name.clone()),
            ("INST_ID", self.id.clone()),
            ("INST_DIR", dir.clone()),
            ("INST_MC_DIR", dir),
            ("INST_JAVA", self.java.to_string_lossy().into_owned()),
            ("INST_JAVA_ARGS", self.java_args.clone()),
        ]
    }
}

/// How a hook that was run came out.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Ran {
    Done,
    /// The player stopped it through the launcher.
    Stopped,
}

/// Refuses a command whose quotes do not close, so the stored one always splits into words.
pub(crate) fn check(hook: Hook, command: &str) -> Result<(), HookRefused> {
    jvm::split_flags(command)
        .map(|_| ())
        .map_err(|refused| HookRefused {
            hook,
            reason: refused.to_string(),
        })
}

/// The words of a stored command with the variables filled in: a program and its arguments. Empty when there is no command, or when the stored one cannot be split, which is logged.
pub(crate) fn words(
    hook: Hook,
    command: &str,
    variables: &[(&'static str, String)],
) -> Vec<String> {
    let words = jvm::split_flags(command).unwrap_or_else(|refused| {
        log::warn!("the stored {hook} command is not usable, the game runs without it: {refused}");
        Vec::new()
    });
    words.iter().map(|word| fill(word, variables)).collect()
}

/// The file name of the program a command starts, without its folder and its arguments: all a log says of a command, because a log can be shared and the arguments may hold a password or a key. Empty for no command.
pub(crate) fn program_of(words: &[String]) -> String {
    let name = words
        .first()
        .and_then(|program| Path::new(program).file_name());
    name.map_or_else(String::new, |name| name.to_string_lossy().into_owned())
}

/// `word` with every `$NAME` and `${NAME}` that names a variable replaced by its value. Other dollar signs stay.
pub(crate) fn fill(word: &str, variables: &[(&'static str, String)]) -> String {
    let value_of = |name: &str| {
        variables
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, value)| value.as_str())
    };
    let mut filled = String::with_capacity(word.len());
    let mut rest = word;
    while let Some(start) = rest.find('$') {
        filled.push_str(&rest[..start]);
        let after = &rest[start + 1..];
        let (name, end) = match after.strip_prefix('{') {
            Some(braced) => match braced.find('}') {
                Some(close) => (&braced[..close], start + 1 + close + 2),
                None => ("", 0),
            },
            None => {
                let length = after
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
                    .unwrap_or(after.len());
                (&after[..length], start + 1 + length)
            }
        };
        match value_of(name) {
            Some(value) if !name.is_empty() => {
                filled.push_str(value);
                rest = &rest[end..];
            }
            _ => {
                filled.push('$');
                rest = after;
            }
        }
    }
    filled.push_str(rest);
    filled
}

/// Starts the command, and tries again for a moment while its file is still open for writing.
pub(crate) async fn spawn(command: &mut Command) -> io::Result<Child> {
    let mut tried = 0;
    loop {
        match command.spawn() {
            Err(error)
                if error.kind() == io::ErrorKind::ExecutableFileBusy && tried < BUSY_TRIES =>
            {
                tried += 1;
                tokio::time::sleep(BUSY_PAUSE).await;
            }
            started => return started,
        }
    }
}

/// Runs the command of `hook` in `folder` with `variables` in its environment and waits for it. When it fails, its output is kept for the player and stays out of the log. `stop` ends it early.
pub(crate) async fn run(
    hook: Hook,
    words: &[String],
    folder: &Path,
    environment: &[(String, String)],
    variables: &[(&'static str, String)],
    stop: &Notify,
) -> Result<Ran, HookFailure> {
    let Some((program, arguments)) = words.split_first() else {
        return Ok(Ran::Done);
    };
    let mut command = Command::new(program);
    command
        .args(arguments)
        .current_dir(folder)
        .envs(environment.iter().map(|(name, value)| (name, value)))
        .envs(variables.iter().map(|(name, value)| (*name, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    #[cfg(windows)]
    command.creation_flags(CREATE_NO_WINDOW);
    let mut child = spawn(&mut command).await.map_err(|error| HookFailure {
        hook,
        problem: format!("The {hook} command could not be started: {error}."),
        output: String::new(),
    })?;
    log::info!("running the {hook} command: {}", program_of(words));
    let printed = Printed::default();
    let mut readers = [
        child.stdout.take().map(|out| printed.read(out)),
        child.stderr.take().map(|err| printed.read(err)),
    ];
    let status = tokio::select! {
        status = child.wait() => status,
        _ = stop.notified() => {
            log::info!("the {hook} command was stopped");
            abandon(&readers);
            return Ok(Ran::Stopped);
        }
    };
    let status = match status {
        Ok(status) => status,
        Err(error) => {
            abandon(&readers);
            return Err(HookFailure {
                hook,
                problem: format!("The launcher lost track of the {hook} command: {error}."),
                output: String::new(),
            });
        }
    };
    let read_out = async {
        for reader in readers.iter_mut().flatten() {
            let _ = reader.await;
        }
    };
    if tokio::time::timeout(OUTPUT_WAIT, read_out).await.is_err() {
        log::warn!("the {hook} command left a process behind that still holds its output");
        abandon(&readers);
    }
    if status.success() {
        return Ok(Ran::Done);
    }
    let printed = printed.tail();
    let problem = match status.code() {
        Some(code) => format!("The {hook} command ended with exit code {code}."),
        None => format!("The {hook} command was ended from outside."),
    };
    log::warn!("{problem}");
    Err(HookFailure {
        hook,
        problem,
        output: printed,
    })
}

fn abandon(readers: &[Option<JoinHandle<()>>; 2]) {
    for reader in readers.iter().flatten() {
        reader.abort();
    }
}

#[derive(Debug, Clone, Default)]
struct Printed(Arc<Mutex<Vec<u8>>>);

impl Printed {
    fn read(&self, mut stream: impl AsyncRead + Unpin + Send + 'static) -> JoinHandle<()> {
        let printed = self.clone();
        tokio::spawn(async move {
            let mut chunk = [0; 4096];
            loop {
                match stream.read(&mut chunk).await {
                    Ok(0) | Err(_) => break,
                    Ok(length) => printed.keep(&chunk[..length]),
                }
            }
        })
    }

    fn keep(&self, chunk: &[u8]) {
        let mut kept = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        kept.extend_from_slice(chunk);
        if kept.len() > 2 * OUTPUT_KEPT {
            let over = kept.len() - OUTPUT_KEPT;
            kept.drain(..over);
        }
    }

    fn tail(&self) -> String {
        tail(&self.0.lock().unwrap_or_else(PoisonError::into_inner))
    }
}

fn tail(printed: &[u8]) -> String {
    let text = String::from_utf8_lossy(printed);
    let text = text.trim();
    let start = text
        .char_indices()
        .map(|(index, _)| index)
        .rev()
        .take_while(|index| text.len() - index <= OUTPUT_KEPT)
        .last()
        .unwrap_or(text.len());
    text[start..].trim_start().to_owned()
}

#[cfg(test)]
mod tests {
    use launcher_testing::Scratch;

    use super::*;
    use crate::{testing::hook_script, texts::Texts};

    fn variables() -> Vec<(&'static str, String)> {
        vec![
            ("INST_NAME", "Createrington".to_owned()),
            ("INST_DIR", r"C:\Games\Createrington Test".to_owned()),
        ]
    }

    #[test]
    fn variables_are_filled_in_both_spellings_and_other_dollars_stay() {
        let variables = variables();
        assert_eq!(fill("$INST_NAME", &variables), "Createrington");
        assert_eq!(fill("${INST_NAME}", &variables), "Createrington");
        assert_eq!(
            fill("$INST_DIR/saves", &variables),
            r"C:\Games\Createrington Test/saves"
        );
        assert_eq!(
            fill("name=${INST_NAME}:$INST_NAME!", &variables),
            "name=Createrington:Createrington!"
        );
        assert_eq!(fill("$INST_NAMES", &variables), "$INST_NAMES");
        assert_eq!(fill("$OTHER $", &variables), "$OTHER $");
        assert_eq!(fill("${INST_NAME", &variables), "${INST_NAME");
        assert_eq!(fill("${}", &variables), "${}");
        assert_eq!(fill("", &variables), "");
    }

    #[test]
    fn a_command_splits_into_words_after_the_variables_are_filled() {
        let split = words(
            Hook::PreLaunch,
            r#"sync.exe "$INST_DIR/saves" --name $INST_NAME"#,
            &variables(),
        );
        assert_eq!(
            split,
            [
                "sync.exe",
                r"C:\Games\Createrington Test/saves",
                "--name",
                "Createrington"
            ]
        );
        assert!(words(Hook::Wrapper, "", &[]).is_empty());
        assert!(words(Hook::Wrapper, r#"a "b"#, &[]).is_empty());
        assert_eq!(
            check(Hook::PostExit, r#"a "b"#).unwrap_err().to_string(),
            "A quote is not closed."
        );
        assert_eq!(
            check(Hook::PostExit, r#"a "b"#).unwrap_err().hook,
            Hook::PostExit
        );
        check(Hook::PostExit, "a b").unwrap();
    }

    #[test]
    fn a_log_is_told_the_file_name_of_a_commands_program_and_nothing_else() {
        let named = |words: &[&str]| {
            let words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
            program_of(&words)
        };
        #[cfg(windows)]
        let in_a_folder = r"C:\Tools\My Sync\sync.exe";
        #[cfg(not(windows))]
        let in_a_folder = "/opt/my sync/sync.exe";
        assert_eq!(named(&[in_a_folder, "--password", "hunter2"]), "sync.exe");
        assert_eq!(named(&["tools/sync.exe", "--key=hunter2"]), "sync.exe");
        assert_eq!(named(&["sh", "-c", "curl -u me:hunter2"]), "sh");
        assert_eq!(named(&[".."]), "");
        assert_eq!(named(&[]), "");
    }

    #[test]
    fn the_hooks_in_effect_are_the_instances_own_else_the_launchers_when_on() {
        let launcher = LauncherSettings {
            texts: Texts {
                pre_launch: "pre".into(),
                pre_launch_on: true,
                wrapper: "wrap".into(),
                wrapper_on: false,
                post_exit: "post".into(),
                post_exit_on: true,
                ..Texts::default()
            },
            ..LauncherSettings::default()
        };
        let own = InstanceSettings {
            texts: Texts {
                pre_launch: "own-pre".into(),
                post_exit_on: Some(true),
                ..Texts::default()
            },
            ..InstanceSettings::default()
        };
        let hooks = Hooks::of(&launcher, &own);
        assert_eq!(hooks.pre_launch, "own-pre");
        assert_eq!(hooks.wrapper, "");
        assert_eq!(hooks.post_exit, "");
        assert_eq!(hooks.command(Hook::PreLaunch), "own-pre");

        let launchers = Hooks::of(&launcher, &InstanceSettings::default());
        assert_eq!(launchers.pre_launch, "pre");
        assert_eq!(launchers.wrapper, "");
        assert_eq!(launchers.post_exit, "post");
        assert_eq!(
            Hooks::of(&LauncherSettings::default(), &own).pre_launch,
            "own-pre"
        );
    }

    #[test]
    fn the_end_of_the_output_is_kept() {
        assert_eq!(tail(b"  hello\nworld \n"), "hello\nworld");
        assert_eq!(tail(b""), "");
        let long = "x".repeat(OUTPUT_KEPT + 100);
        let kept = tail(long.as_bytes());
        assert_eq!(kept.len(), OUTPUT_KEPT);
        let accented = "é".repeat(OUTPUT_KEPT);
        assert!(tail(accented.as_bytes()).len() <= OUTPUT_KEPT);
    }

    #[test]
    fn hook_names_travel_in_kebab_case() {
        assert_eq!(
            serde_json::to_value(Hook::PreLaunch).unwrap(),
            serde_json::json!("pre-launch")
        );
        assert_eq!(
            serde_json::to_value(Hook::PostExit).unwrap(),
            serde_json::json!("post-exit")
        );
        assert_eq!(Hook::Wrapper.to_string(), "wrapper");
        let failure = HookFailure {
            hook: Hook::PreLaunch,
            problem: "The pre-launch command ended with exit code 1.".into(),
            output: "no such folder".into(),
        };
        assert_eq!(
            serde_json::to_value(&failure).unwrap(),
            serde_json::json!({
                "hook": "pre-launch",
                "problem": "The pre-launch command ended with exit code 1.",
                "output": "no such folder"
            })
        );
    }

    #[tokio::test]
    async fn a_command_runs_in_the_folder_with_the_variables_and_fails_with_its_output() {
        let dir = Scratch::new("hooks-run");
        let script = hook_script(&dir);
        let variables = variables();
        let stop = Notify::new();
        let run_with = |argument: &str| {
            let words = vec![script.clone(), argument.to_owned()];
            let (folder, variables, stop) = (&dir, &variables, &stop);
            async move {
                run(
                    Hook::PreLaunch,
                    &words,
                    folder,
                    &[("UNUSED".to_owned(), "1".to_owned())],
                    variables,
                    stop,
                )
                .await
            }
        };

        assert_eq!(run_with("ok").await, Ok(Ran::Done));

        let failure = run_with("fail").await.unwrap_err();
        assert_eq!(failure.hook, Hook::PreLaunch);
        assert_eq!(
            failure.problem,
            "The pre-launch command ended with exit code 7."
        );
        assert!(
            failure.output.contains("for Createrington"),
            "{}",
            failure.output
        );
        assert!(failure.output.contains("something went wrong"));
        assert!(
            failure
                .output
                .contains(&dir.file_name().unwrap().to_string_lossy().to_string()),
            "{}",
            failure.output
        );

        let missing = run(
            Hook::PostExit,
            &["no-such-program-anywhere".to_owned()],
            &dir,
            &[],
            &variables,
            &stop,
        )
        .await
        .unwrap_err();
        assert!(
            missing
                .problem
                .starts_with("The post-exit command could not be started: "),
            "{}",
            missing.problem
        );
        assert_eq!(missing.output, "");

        assert_eq!(
            run(Hook::Wrapper, &[], &dir, &[], &variables, &stop).await,
            Ok(Ran::Done)
        );
    }

    #[tokio::test]
    async fn a_command_that_leaves_a_process_behind_does_not_hold_the_launch() {
        let dir = Scratch::new("hooks-linger");
        let script = hook_script(&dir);
        let stop = Notify::new();
        let words = vec![script, "linger".to_owned()];
        let started = std::time::Instant::now();

        let ran = run(Hook::PreLaunch, &words, &dir, &[], &[], &stop).await;

        assert_eq!(ran, Ok(Ran::Done));
        assert!(
            started.elapsed() < Duration::from_secs(6),
            "took {:?}",
            started.elapsed()
        );
    }

    #[cfg(target_os = "linux")]
    #[tokio::test]
    async fn a_script_still_open_for_writing_is_run_once_it_is_closed() {
        let dir = Scratch::new("hooks-busy");
        let script = hook_script(&dir);
        let stop = Notify::new();
        let words = vec![script.clone()];
        let held = std::fs::OpenOptions::new()
            .append(true)
            .open(&script)
            .unwrap();
        let running = run(Hook::PreLaunch, &words, &dir, &[], &[], &stop);
        let releasing = async {
            tokio::time::sleep(Duration::from_millis(150)).await;
            drop(held);
        };

        let (ran, ()) = tokio::join!(running, releasing);

        assert_eq!(ran, Ok(Ran::Done));
    }

    #[tokio::test]
    async fn a_command_ends_early_when_the_player_stops_it() {
        let dir = Scratch::new("hooks-stop");
        let script = hook_script(&dir);
        let stop = Notify::new();
        let words = vec![script, "sleep".to_owned()];
        let running = run(Hook::PreLaunch, &words, &dir, &[], &[], &stop);
        let stopping = async {
            tokio::time::sleep(std::time::Duration::from_millis(300)).await;
            stop.notify_one();
        };

        let (ran, ()) = tokio::join!(running, stopping);

        assert_eq!(ran, Ok(Ran::Stopped));
    }
}
