use std::{
    collections::HashMap,
    fmt, io,
    path::{Path, PathBuf},
    process::Stdio,
    time::Duration,
};

use launcher_core::busy::Busy;
use launcher_install::LaunchProfile;
use serde::Serialize;
use tokio::{
    fs::{self, File},
    io::AsyncWriteExt,
    process::Command,
};

use crate::{
    crash::{self, CrashCause},
    error::GameError,
    memory::{self, MemorySettings},
    settings::{self, InstanceSettings, LauncherSettings},
    share::LogShare,
    window,
};

const SETTINGS_FILE: &str = "launcher.json";
const PREVIOUS_LOG_SUFFIX: &str = "previous.log";
const LAUNCHER_NAME: &str = "createrington-launcher";
const USER_TYPE: &str = "msa";
const WINDOW_POLL: Duration = Duration::from_millis(500);
const WINDOW_WAIT: Duration = Duration::from_secs(300);

/// Who plays. The access token is handed to the game and to nothing else.
#[derive(Clone)]
pub struct Player {
    pub name: String,
    pub uuid: String,
    pub access_token: String,
}

impl fmt::Debug for Player {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("Player")
            .field("name", &self.name)
            .field("uuid", &self.uuid)
            .finish_non_exhaustive()
    }
}

/// How a run of the game ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameExit {
    /// The game ended with an error code or was killed.
    pub crashed: bool,
    pub code: Option<i32>,
    /// Why it crashed, when its output says so.
    pub cause: Option<CrashCause>,
}

/// Starts the game in one instance folder and follows it until it ends.
pub struct Game {
    instance: PathBuf,
    settings: PathBuf,
    log: PathBuf,
    running: Busy,
    saving: tokio::sync::Mutex<()>,
}

impl Game {
    /// `instance` is the folder the game runs in, `settings` the file of the launcher's own settings, `log` the file the game's output goes to.
    pub fn new(
        instance: impl Into<PathBuf>,
        settings: impl Into<PathBuf>,
        log: impl Into<PathBuf>,
    ) -> Self {
        Self {
            instance: instance.into(),
            settings: settings.into(),
            log: log.into(),
            running: Busy::new(),
            saving: tokio::sync::Mutex::new(()),
        }
    }

    pub fn is_running(&self) -> bool {
        self.running.is_claimed()
    }

    /// The launcher's memory setting and this instance's own, when it has one.
    pub async fn memory(&self) -> MemorySettings {
        let _saving = self.saving.lock().await;
        let (launcher, instance) = self.settings().await;
        memory::settings(
            launcher.memory_mb,
            instance.custom_memory_mb,
            memory::total_memory_mb(),
        )
    }

    /// Stores how much memory the game may use in every instance without a setting of its own. The answer holds what was stored: a whole number of gigabytes within the machine.
    pub async fn set_launcher_memory(&self, memory_mb: u64) -> Result<MemorySettings, GameError> {
        let _saving = self.saving.lock().await;
        let (mut launcher, instance) = self.settings().await;
        let wanted = memory::settings(
            Some(memory_mb),
            instance.custom_memory_mb,
            memory::total_memory_mb(),
        );
        if launcher.memory_mb != Some(wanted.launcher_mb) {
            launcher.memory_mb = Some(wanted.launcher_mb);
            settings::save(&self.settings, &launcher)
                .await
                .map_err(GameError::Settings)?;
        }
        Ok(wanted)
    }

    /// Gives this instance a memory setting of its own. `None` takes it away, so the launcher's applies again.
    pub async fn set_custom_memory(
        &self,
        memory_mb: Option<u64>,
    ) -> Result<MemorySettings, GameError> {
        let _saving = self.saving.lock().await;
        let (launcher, mut instance) = self.settings().await;
        let wanted = memory::settings(launcher.memory_mb, memory_mb, memory::total_memory_mb());
        if instance.custom_memory_mb != wanted.custom_mb {
            instance.custom_memory_mb = wanted.custom_mb;
            self.save_instance(&instance)
                .await
                .map_err(GameError::Settings)?;
        }
        Ok(wanted)
    }

    /// Starts the game and returns when it has ended. `on_window` is called once, when the game shows its window.
    pub async fn play(
        &self,
        profile: &LaunchProfile,
        player: Player,
        on_window: impl FnOnce(),
    ) -> Result<GameExit, GameError> {
        let _running = self.running.claim().ok_or(GameError::AlreadyRunning)?;
        let memory_mb = self.memory().await.in_effect_mb();
        for folder in [&self.instance, &profile.natives_dir] {
            fs::create_dir_all(folder)
                .await
                .map_err(GameError::Folder)?;
        }
        let version = profile
            .values
            .get("version_name")
            .map_or("", String::as_str);
        let headline = format!(
            "Starting Minecraft {version} for {} with {memory_mb} MB",
            player.name
        );
        let (output, errors) = open_log(&self.log, &headline).await;

        let mut game = Command::new(&profile.java)
            .args(arguments(profile, &player, &self.instance, memory_mb))
            .current_dir(&self.instance)
            .stdin(Stdio::null())
            .stdout(output)
            .stderr(errors)
            .spawn()
            .map_err(GameError::Start)?;
        drop(player);
        log::info!("{headline}");

        let process = game.id();
        let mut on_window = Some(on_window);
        let mut poll = tokio::time::interval(WINDOW_POLL);
        let give_up = tokio::time::Instant::now() + WINDOW_WAIT;
        let status = loop {
            tokio::select! {
                status = game.wait() => break status.map_err(GameError::Wait)?,
                _ = poll.tick(), if on_window.is_some() => {
                    let shown = process.is_some_and(window::has_window);
                    if shown || tokio::time::Instant::now() > give_up {
                        if let Some(on_window) = on_window.take().filter(|_| shown) {
                            on_window();
                        }
                    }
                }
            }
        };

        let crashed = !status.success();
        let cause = match crashed {
            true => crash::cause(&self.log).await,
            false => None,
        };
        let exit = GameExit {
            crashed,
            code: status.code(),
            cause,
        };
        if exit.crashed {
            log::warn!(
                "Minecraft ended with code {:?}, known cause: {:?}",
                exit.code,
                exit.cause
            );
        } else {
            log::info!("Minecraft was closed");
        }
        Ok(exit)
    }

    /// Uploads the output of the last run and answers with the address it can be read at.
    pub async fn share_log(&self, share: &LogShare) -> Result<String, GameError> {
        Ok(share.share(&self.log).await?)
    }

    async fn settings(&self) -> (LauncherSettings, InstanceSettings) {
        let mut launcher: LauncherSettings = settings::load(&self.settings).await;
        let mut instance: InstanceSettings = settings::load(&self.instance_settings_path()).await;
        if let Some(before) = instance.memory_before_launcher_settings.take() {
            let moved = self.move_memory(before, &mut launcher, &mut instance).await;
            if let Err(error) = moved {
                log::warn!("could not move the memory setting to the launcher's settings: {error}");
            }
        }
        (launcher, instance)
    }

    async fn move_memory(
        &self,
        before: u64,
        launcher: &mut LauncherSettings,
        instance: &mut InstanceSettings,
    ) -> io::Result<()> {
        match launcher.memory_mb {
            None => {
                launcher.memory_mb = Some(before);
                settings::save(&self.settings, launcher).await?;
            }
            Some(now) if now != before && instance.custom_memory_mb.is_none() => {
                instance.custom_memory_mb = Some(before);
            }
            Some(_) => {}
        }
        self.save_instance(instance).await
    }

    async fn save_instance(&self, instance: &InstanceSettings) -> io::Result<()> {
        let path = self.instance_settings_path();
        if *instance == InstanceSettings::default() {
            return settings::remove(&path).await;
        }
        settings::save(&path, instance).await
    }

    fn instance_settings_path(&self) -> PathBuf {
        self.instance.join(SETTINGS_FILE)
    }
}

async fn open_log(log: &Path, headline: &str) -> (Stdio, Stdio) {
    let kept = fs::rename(log, log.with_extension(PREVIOUS_LOG_SUFFIX)).await;
    if let Err(error) = kept.as_ref().map_err(io::Error::kind) {
        if error != io::ErrorKind::NotFound {
            log::warn!("could not keep the game log of the run before: {error}");
        }
    }
    match create_log(log, headline).await {
        Ok(streams) => streams,
        Err(error) => {
            log::warn!("the game runs without a log file: {error}");
            (Stdio::null(), Stdio::null())
        }
    }
}

async fn create_log(log: &Path, headline: &str) -> io::Result<(Stdio, Stdio)> {
    if let Some(folder) = log.parent() {
        fs::create_dir_all(folder).await?;
    }
    let mut file = File::create(log).await?;
    file.write_all(format!("{headline}\n").as_bytes()).await?;
    file.flush().await?;
    let file = file.into_std().await;
    Ok((file.try_clone()?.into(), file.into()))
}

fn arguments(
    profile: &LaunchProfile,
    player: &Player,
    game_directory: &Path,
    memory_mb: u64,
) -> Vec<String> {
    let mut values: HashMap<&str, &str> = profile
        .values
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    let game_directory = game_directory.to_string_lossy();
    values.extend([
        ("auth_player_name", player.name.as_str()),
        ("auth_uuid", player.uuid.as_str()),
        ("auth_access_token", player.access_token.as_str()),
        ("auth_xuid", ""),
        ("clientid", ""),
        ("user_type", USER_TYPE),
        ("game_directory", &*game_directory),
        ("launcher_name", LAUNCHER_NAME),
        ("launcher_version", env!("CARGO_PKG_VERSION")),
    ]);

    let fill = |argument: &String| substitute(argument, &values);
    let mut arguments: Vec<String> = profile.jvm_arguments.iter().map(fill).collect();
    arguments.push(format!("-Xmx{memory_mb}M"));
    arguments.push(profile.main_class.clone());
    arguments.extend(profile.game_arguments.iter().map(fill));
    arguments
}

fn substitute(argument: &str, values: &HashMap<&str, &str>) -> String {
    let mut filled = String::with_capacity(argument.len());
    let mut rest = argument;
    while let Some(start) = rest.find("${") {
        let Some(length) = rest[start..].find('}') else {
            break;
        };
        let name = &rest[start + 2..start + length];
        filled.push_str(&rest[..start]);
        match values.get(name) {
            Some(value) => filled.push_str(value),
            None => filled.push_str(&rest[start..=start + length]),
        }
        rest = &rest[start + length + 1..];
    }
    filled.push_str(rest);
    filled
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeMap, sync::OnceLock};

    use super::*;
    use crate::testing::scratch_dir;

    const TOKEN: &str = "secret-token";

    fn profile(java: PathBuf, natives_dir: PathBuf) -> LaunchProfile {
        LaunchProfile {
            java,
            main_class: "net.minecraft.client.main.Main".into(),
            jvm_arguments: vec![
                "-Djava.library.path=${natives_directory}".into(),
                "-Dminecraft.launcher.brand=${launcher_name}".into(),
                "-cp".into(),
                "${classpath}".into(),
            ],
            game_arguments: vec![
                "--username".into(),
                "${auth_player_name}".into(),
                "--version".into(),
                "${version_name}".into(),
                "--gameDir".into(),
                "${game_directory}".into(),
                "--uuid".into(),
                "${auth_uuid}".into(),
                "--accessToken".into(),
                "${auth_access_token}".into(),
                "--clientId".into(),
                "${clientid}".into(),
                "--userType".into(),
                "${user_type}".into(),
                "--quickPlayPath".into(),
                "${quickPlayPath}".into(),
            ],
            values: BTreeMap::from([
                ("version_name", "1.21.1".to_owned()),
                ("natives_directory", "natives".to_owned()),
                ("classpath", "lwjgl.jar;client.jar".to_owned()),
            ]),
            natives_dir,
        }
    }

    fn player(name: &str) -> Player {
        Player {
            name: name.into(),
            uuid: "069a79f444e94726a5befca90e38aaf5".into(),
            access_token: TOKEN.into(),
        }
    }

    #[cfg(windows)]
    const FAKE_JAVA: (&str, &str) = (
        "java.cmd",
        "@echo off\r\necho game output\r\necho %* | findstr /C:\"sleeper\" >nul && ping -n 3 127.0.0.1 >nul\r\necho %* | findstr /C:\"crasher\" >nul && exit /b 3\r\necho %* | findstr /C:\"hungry\" >nul && echo java.lang.OutOfMemoryError: Java heap space&& exit /b 1\r\nexit /b 0\r\n",
    );
    #[cfg(not(windows))]
    const FAKE_JAVA: (&str, &str) = (
        "java.sh",
        "#!/bin/sh\necho game output\ncase \"$*\" in *sleeper*) sleep 2;; esac\ncase \"$*\" in *crasher*) exit 3;; esac\ncase \"$*\" in *hungry*) echo \"java.lang.OutOfMemoryError: Java heap space\"; exit 1;; esac\nexit 0\n",
    );

    fn fake_java() -> PathBuf {
        static JAVA: OnceLock<PathBuf> = OnceLock::new();
        JAVA.get_or_init(|| {
            let path = scratch_dir("fake-java").join(FAKE_JAVA.0);
            std::fs::write(&path, FAKE_JAVA.1).unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
            }
            path
        })
        .clone()
    }

    fn game(test: &str) -> (Game, LaunchProfile, PathBuf) {
        let dir = scratch_dir(test);
        let game = game_in(&dir);
        let profile = profile(fake_java(), dir.join("natives"));
        (game, profile, dir)
    }

    fn game_in(dir: &Path) -> Game {
        Game::new(
            dir.join("instance"),
            dir.join("settings.json"),
            dir.join("logs").join("game.log"),
        )
    }

    #[test]
    fn command_line_fills_every_placeholder_it_knows() {
        let profile = profile(PathBuf::from("java"), PathBuf::from("natives"));
        let instance = Path::new("instances").join("staging");

        let arguments = arguments(&profile, &player("matej"), &instance, 6144);

        assert_eq!(
            arguments,
            [
                "-Djava.library.path=natives",
                "-Dminecraft.launcher.brand=createrington-launcher",
                "-cp",
                "lwjgl.jar;client.jar",
                "-Xmx6144M",
                "net.minecraft.client.main.Main",
                "--username",
                "matej",
                "--version",
                "1.21.1",
                "--gameDir",
                &*instance.to_string_lossy(),
                "--uuid",
                "069a79f444e94726a5befca90e38aaf5",
                "--accessToken",
                TOKEN,
                "--clientId",
                "",
                "--userType",
                "msa",
                "--quickPlayPath",
                "${quickPlayPath}",
            ]
        );
    }

    #[test]
    fn placeholders_are_filled_wherever_they_stand() {
        let values = HashMap::from([("a", "1"), ("b", "2")]);
        assert_eq!(substitute("${a}", &values), "1");
        assert_eq!(substitute("x=${a}:${b}:${c}!", &values), "x=1:2:${c}!");
        assert_eq!(substitute("no placeholder", &values), "no placeholder");
        assert_eq!(substitute("open ${a", &values), "open ${a");
        assert_eq!(substitute("", &values), "");
    }

    #[test]
    fn token_is_not_printed_with_the_player() {
        let printed = format!("{:?}", player("matej"));
        assert!(printed.contains("matej"));
        assert!(!printed.contains(TOKEN));
    }

    #[tokio::test]
    async fn game_that_closes_normally_did_not_crash_and_left_its_output() {
        let (game, profile, dir) = game("play-ok");

        let exit = game.play(&profile, player("matej"), || {}).await.unwrap();

        assert_eq!(
            exit,
            GameExit {
                crashed: false,
                code: Some(0),
                cause: None,
            }
        );
        assert!(!game.is_running());
        assert!(dir.join("instance").is_dir());
        assert!(dir.join("natives").is_dir());
        let log = std::fs::read_to_string(dir.join("logs").join("game.log")).unwrap();
        assert!(log.starts_with("Starting Minecraft 1.21.1 for matej with "));
        assert!(log.contains("game output"));
        assert!(!log.contains(TOKEN));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn game_that_ends_with_an_error_code_crashed() {
        let (game, profile, dir) = game("play-crash");

        let exit = game.play(&profile, player("crasher"), || {}).await.unwrap();

        assert_eq!(
            exit,
            GameExit {
                crashed: true,
                code: Some(3),
                cause: None,
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn game_that_ran_out_of_memory_crashed_with_that_cause() {
        let (game, profile, dir) = game("play-out-of-memory");

        let exit = game.play(&profile, player("hungry"), || {}).await.unwrap();

        assert_eq!(
            exit,
            GameExit {
                crashed: true,
                code: Some(1),
                cause: Some(CrashCause::OutOfMemory),
            }
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn output_of_the_run_before_is_kept() {
        let (game, profile, dir) = game("play-logs");

        game.play(&profile, player("first"), || {}).await.unwrap();
        game.play(&profile, player("second"), || {}).await.unwrap();

        let read = |name: &str| std::fs::read_to_string(dir.join("logs").join(name)).unwrap();
        assert!(read("game.log").contains("for second with"));
        assert!(read("game.previous.log").contains("for first with"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn game_starts_even_when_its_log_cannot_be_written() {
        let dir = scratch_dir("play-no-log");
        std::fs::write(dir.join("logs"), b"a file where the folder should be").unwrap();
        let game = game_in(&dir);
        let profile = profile(fake_java(), dir.join("natives"));

        let exit = game.play(&profile, player("matej"), || {}).await.unwrap();

        assert!(!exit.crashed);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(windows)]
    #[tokio::test]
    async fn log_of_the_run_before_held_open_does_not_stop_the_game() {
        use std::os::windows::fs::OpenOptionsExt;

        let (game, profile, dir) = game("play-held-log");
        game.play(&profile, player("first"), || {}).await.unwrap();
        game.play(&profile, player("second"), || {}).await.unwrap();
        let previous = dir.join("logs").join("game.previous.log");
        let held = std::fs::OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&previous)
            .unwrap();

        let exit = game.play(&profile, player("third"), || {}).await.unwrap();

        assert!(!exit.crashed);
        drop(held);
        let read = |name: &str| std::fs::read_to_string(dir.join("logs").join(name)).unwrap();
        assert!(read("game.log").contains("for third with"));
        assert!(read("game.previous.log").contains("for first with"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn game_cannot_be_started_twice() {
        let (game, profile, dir) = game("play-twice");
        let game = std::sync::Arc::new(game);

        let first = tokio::spawn({
            let (game, profile) = (game.clone(), profile.clone());
            async move { game.play(&profile, player("sleeper"), || {}).await }
        });
        let started = async {
            while !game.is_running() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        };
        tokio::time::timeout(Duration::from_secs(10), started)
            .await
            .unwrap();

        let second = game.play(&profile, player("matej"), || {}).await;
        assert!(matches!(second, Err(GameError::AlreadyRunning)));

        assert!(!first.await.unwrap().unwrap().crashed);
        assert!(!game.is_running());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn java_that_is_missing_is_reported() {
        let (game, mut profile, dir) = game("play-missing");
        profile.java = dir.join("no-such-java");

        let result = game.play(&profile, player("matej"), || {}).await;

        assert!(matches!(result, Err(GameError::Start(_))));
        assert!(!game.is_running());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn launchers_memory_is_stored_outside_the_instance() {
        let (game, _profile, dir) = game("play-memory");
        let default = game.memory().await;
        assert!(default.launcher_mb >= default.min_mb && default.launcher_mb <= default.max_mb);
        assert_eq!(default.custom_mb, None);
        assert!(!dir.join("settings.json").exists());

        let stored = game
            .set_launcher_memory(default.min_mb + 100)
            .await
            .unwrap();

        assert_eq!(stored.launcher_mb, default.min_mb);
        assert_eq!(stored.in_effect_mb(), default.min_mb);
        assert_eq!(game.memory().await, stored);
        assert!(dir.join("settings.json").is_file());
        assert!(!dir.join("instance").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn instance_keeps_its_own_memory_until_it_is_taken_away() {
        let (game, _profile, dir) = game("play-memory-custom");
        let launcher_mb = game.memory().await.min_mb;
        game.set_launcher_memory(launcher_mb).await.unwrap();
        let instance_file = dir.join("instance").join("launcher.json");

        let custom = game
            .set_custom_memory(Some(launcher_mb + 1024))
            .await
            .unwrap();
        assert_eq!(custom.custom_mb, Some(launcher_mb + 1024));
        assert_eq!(custom.in_effect_mb(), launcher_mb + 1024);
        assert_eq!(custom.launcher_mb, launcher_mb);
        assert_eq!(game.memory().await, custom);
        assert!(instance_file.is_file());

        let back = game.set_custom_memory(None).await.unwrap();
        assert_eq!(back.custom_mb, None);
        assert_eq!(back.in_effect_mb(), launcher_mb);
        assert_eq!(game.memory().await, back);
        assert!(!instance_file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn storing_what_is_already_stored_writes_no_file() {
        let (game, _profile, dir) = game("play-memory-unchanged");

        game.set_custom_memory(None).await.unwrap();
        assert!(!dir.join("instance").exists());

        let stored = game.memory().await.min_mb;
        game.set_launcher_memory(stored).await.unwrap();
        std::fs::write(
            dir.join("settings.json"),
            format!(r#"{{"memoryMb":{stored},"somethingNewer":true}}"#),
        )
        .unwrap();
        game.set_launcher_memory(stored).await.unwrap();

        let untouched = std::fs::read_to_string(dir.join("settings.json")).unwrap();
        assert!(untouched.contains("somethingNewer"));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn memory_set_before_the_launcher_had_settings_becomes_the_launchers() {
        let (game, _profile, dir) = game("play-memory-moved");
        let instance_file = dir.join("instance").join("launcher.json");
        std::fs::create_dir_all(dir.join("instance")).unwrap();
        std::fs::write(&instance_file, br#"{"memoryMb":3072}"#).unwrap();

        let moved = game.memory().await;

        assert_eq!(moved.launcher_mb, 3072);
        assert_eq!(moved.custom_mb, None);
        assert_eq!(
            std::fs::read_to_string(dir.join("settings.json")).unwrap(),
            "{\n  \"format\": 1,\n  \"memoryMb\": 3072\n}"
        );
        assert!(!instance_file.exists());
        assert_eq!(game.memory().await, moved);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn memory_that_cannot_be_moved_stays_in_effect_and_is_moved_later() {
        let (game, _profile, dir) = game("play-memory-move-fails");
        let instance_file = dir.join("instance").join("launcher.json");
        std::fs::create_dir_all(dir.join("instance")).unwrap();
        std::fs::write(&instance_file, br#"{"memoryMb":3072}"#).unwrap();
        std::fs::create_dir_all(dir.join("settings.json")).unwrap();

        for _ in 0..2 {
            let waiting = game.memory().await;
            assert_eq!(waiting.launcher_mb, 3072);
            assert_eq!(waiting.custom_mb, None);
            assert_eq!(waiting.in_effect_mb(), 3072);
        }
        assert_eq!(
            std::fs::read_to_string(&instance_file).unwrap(),
            r#"{"memoryMb":3072}"#
        );

        std::fs::remove_dir(dir.join("settings.json")).unwrap();
        let moved = game.memory().await;

        assert_eq!(moved.launcher_mb, 3072);
        assert_eq!(moved.custom_mb, None);
        assert!(dir.join("settings.json").is_file());
        assert!(!instance_file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn settings_this_launcher_does_not_know_keep_the_instance_file() {
        let (game, _profile, dir) = game("play-memory-newer-instance");
        let instance_file = dir.join("instance").join("launcher.json");
        std::fs::create_dir_all(dir.join("instance")).unwrap();
        std::fs::write(
            &instance_file,
            br#"{"format":2,"customMemoryMb":3072,"gameWindow":"fullscreen"}"#,
        )
        .unwrap();

        let back = game.set_custom_memory(None).await.unwrap();

        assert_eq!(back.custom_mb, None);
        assert_eq!(
            std::fs::read_to_string(&instance_file).unwrap(),
            "{\n  \"format\": 2,\n  \"gameWindow\": \"fullscreen\"\n}"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn memory_of_a_second_instance_stays_its_own_when_the_launcher_has_another() {
        let (game, _profile, dir) = game("play-memory-second");
        game.set_launcher_memory(2048).await.unwrap();
        let instance_file = dir.join("instance").join("launcher.json");
        std::fs::create_dir_all(dir.join("instance")).unwrap();
        std::fs::write(&instance_file, br#"{"memoryMb":3072}"#).unwrap();

        let kept = game.memory().await;

        assert_eq!(kept.launcher_mb, 2048);
        assert_eq!(kept.custom_mb, Some(3072));
        assert_eq!(kept.in_effect_mb(), 3072);
        assert_eq!(
            std::fs::read_to_string(&instance_file).unwrap(),
            "{\n  \"format\": 1,\n  \"customMemoryMb\": 3072\n}"
        );

        std::fs::write(&instance_file, br#"{"memoryMb":2048}"#).unwrap();
        let same = game.memory().await;
        assert_eq!(same.custom_mb, None);
        assert!(!instance_file.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
