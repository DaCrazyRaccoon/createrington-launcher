use std::{
    collections::{BTreeMap, HashMap},
    path::Path,
    sync::OnceLock,
};

use launcher_install::{InstallError, Instance, LaunchProfile};

use super::{
    command_line::{arguments, java_args, substitute},
    stored_settings::seconds_now,
    *,
};
use crate::{
    changes::{LauncherChange, OptionsChange},
    error::GameError,
    game_window::{GameWindow, WindowSize},
    hooks::Hook,
    jvm_settings::{JavaSetting, JvmContext},
    settings::{self, LastView},
    testing::{game_in, hook_script, instance_in, other_instance_in, scratch_dir, wrapper_script},
};

const TOKEN: &str = "secret-token";

fn profile(java: PathBuf, natives_dir: PathBuf) -> LaunchProfile {
    LaunchProfile {
        java,
        java_major: 21,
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
        feature_arguments: BTreeMap::from([(
            "is_quick_play_multiplayer".to_owned(),
            vec![
                "--quickPlayMultiplayer".to_owned(),
                "${quickPlayMultiplayer}".to_owned(),
            ],
        )]),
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
    "@echo off\r\necho game output\r\necho %* | findstr /C:\"sleeper\" >nul && (ping -n 3 127.0.0.1 >nul & echo awake)\r\necho %* | findstr /C:\"crasher\" >nul && exit /b 3\r\necho %* | findstr /C:\"hungry\" >nul && echo java.lang.OutOfMemoryError: Java heap space&& exit /b 1\r\nexit /b 0\r\n",
);
#[cfg(not(windows))]
const FAKE_JAVA: (&str, &str) = (
    "java.sh",
    "#!/bin/sh\necho game output\ncase \"$*\" in *sleeper*) sleep 2; echo awake;; esac\ncase \"$*\" in *crasher*) exit 3;; esac\ncase \"$*\" in *hungry*) echo \"java.lang.OutOfMemoryError: Java heap space\"; exit 1;; esac\nexit 0\n",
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

const LOG: &str = "game-Createrington.log";
const PREVIOUS_LOG: &str = "game-Createrington.previous.log";

async fn game(test: &str) -> (Game, Instance, LaunchProfile, PathBuf) {
    let dir = scratch_dir(test);
    let game = game_in(&dir);
    let instance = instance_in(&dir).await;
    let profile = profile(fake_java(), dir.join("natives"));
    (game, instance, profile, dir)
}

const OTHER_LOG: &str = "game-Createrington (2).log";

async fn set_launcher_memory(game: &Game, memory_mb: u64) -> Result<(), GameError> {
    game.save_launcher_settings(LauncherChange {
        memory_mb: Some(memory_mb),
        ..LauncherChange::default()
    })
    .await
    .map(|_| ())
}

#[test]
fn command_line_fills_every_placeholder_it_knows() {
    let profile = profile(PathBuf::from("java"), PathBuf::from("natives"));
    let instance = Path::new("instances").join("staging");

    let flags = ["-XX:+UseZGC".to_owned(), "-Dfoo=bar".to_owned()];
    let arguments = arguments(
        &profile,
        &player("matej"),
        &instance,
        6144,
        &flags,
        None,
        &GameWindow::GAMES_OWN,
    );

    assert_eq!(
        arguments,
        [
            "-Djava.library.path=natives",
            "-Dminecraft.launcher.brand=createrington-launcher",
            "-cp",
            "lwjgl.jar;client.jar",
            "-Xmx6144M",
            "-XX:+UseZGC",
            "-Dfoo=bar",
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
fn the_window_is_asked_for_after_the_games_own_arguments_with_the_size_filled_in() {
    let mut profile = profile(PathBuf::from("java"), PathBuf::from("natives"));
    profile.feature_arguments.insert(
        "has_custom_resolution".to_owned(),
        vec![
            "--width".to_owned(),
            "${resolution_width}".to_owned(),
            "--height".to_owned(),
            "${resolution_height}".to_owned(),
        ],
    );
    let instance = Path::new("instances").join("staging");
    let window = GameWindow {
        size: Some(WindowSize {
            width: 1280,
            height: 720,
        }),
        fullscreen: true,
    };

    let sized = arguments(
        &profile,
        &player("matej"),
        &instance,
        6144,
        &[],
        Some(QuickPlay::Server("mc.createrington.com")),
        &window,
    );
    let games_own = arguments(
        &profile,
        &player("matej"),
        &instance,
        6144,
        &[],
        Some(QuickPlay::Server("mc.createrington.com")),
        &GameWindow::GAMES_OWN,
    );

    assert_eq!(sized[..games_own.len()], games_own[..]);
    assert_eq!(
        sized[games_own.len()..],
        ["--width", "1280", "--height", "720", "--fullscreen"]
    );
}

#[test]
fn a_server_is_joined_through_the_quick_play_arguments_of_the_version() {
    let mut profile = profile(PathBuf::from("java"), PathBuf::from("natives"));
    let instance = Path::new("instances").join("staging");

    let joining = arguments(
        &profile,
        &player("matej"),
        &instance,
        6144,
        &[],
        Some(QuickPlay::Server("mc.createrington.com")),
        &GameWindow::GAMES_OWN,
    );
    let title_screen = arguments(
        &profile,
        &player("matej"),
        &instance,
        6144,
        &[],
        None,
        &GameWindow::GAMES_OWN,
    );
    assert_eq!(
        joining[title_screen.len()..],
        ["--quickPlayMultiplayer", "mc.createrington.com"]
    );
    assert_eq!(joining[..title_screen.len()], title_screen[..]);

    profile.feature_arguments.clear();
    let too_old = arguments(
        &profile,
        &player("matej"),
        &instance,
        6144,
        &[],
        Some(QuickPlay::Server("mc.createrington.com")),
        &GameWindow::GAMES_OWN,
    );
    assert_eq!(too_old, title_screen);
}

#[test]
fn a_world_is_opened_through_the_singleplayer_quick_play_arguments() {
    let mut profile = profile(PathBuf::from("java"), PathBuf::from("natives"));
    profile.feature_arguments.insert(
        "is_quick_play_singleplayer".to_owned(),
        vec![
            "--quickPlaySingleplayer".to_owned(),
            "${quickPlaySingleplayer}".to_owned(),
        ],
    );
    let instance = Path::new("instances").join("staging");

    let opening = arguments(
        &profile,
        &player("matej"),
        &instance,
        6144,
        &[],
        Some(QuickPlay::World("New World (1)")),
        &GameWindow::GAMES_OWN,
    );
    let title_screen = arguments(
        &profile,
        &player("matej"),
        &instance,
        6144,
        &[],
        None,
        &GameWindow::GAMES_OWN,
    );
    assert_eq!(
        opening[title_screen.len()..],
        ["--quickPlaySingleplayer", "New World (1)"]
    );
    assert_eq!(
        QuickPlay::World("New World").to_string(),
        "in the world New World"
    );
    assert_eq!(
        QuickPlay::Server("mc.createrington.com").to_string(),
        "on mc.createrington.com"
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
    let (game, instance, profile, dir) = game("play-ok").await;
    assert_eq!(game.last_played(&instance).await, None);
    let before = seconds_now();

    let exit = game
        .play(&instance, &profile, player("matej"), None, || {})
        .await
        .unwrap();

    assert_eq!(
        exit,
        GameExit {
            crashed: false,
            stopped: false,
            code: Some(0),
            cause: None,
            post_exit: None,
            backups: None,
        }
    );
    assert!(!game.is_running(&instance.id));
    assert!(dir.join("natives").is_dir());
    let log = std::fs::read_to_string(dir.join("logs").join(LOG)).unwrap();
    assert!(log.starts_with("Starting Minecraft 1.21.1 for matej with "));
    assert!(log.contains("game output"));
    assert!(!log.contains(TOKEN));
    let played = game.last_played(&instance).await.unwrap();
    assert!(played >= before && played <= seconds_now());
    let other = other_instance_in(&dir).await;
    assert_eq!(game.last_played(&other).await, None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn game_that_ends_with_an_error_code_crashed() {
    let (game, instance, profile, dir) = game("play-crash").await;

    let exit = game
        .play(&instance, &profile, player("crasher"), None, || {})
        .await
        .unwrap();

    assert_eq!(
        exit,
        GameExit {
            crashed: true,
            stopped: false,
            code: Some(3),
            cause: None,
            post_exit: None,
            backups: None,
        }
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn game_that_ran_out_of_memory_crashed_with_that_cause() {
    let (game, instance, profile, dir) = game("play-out-of-memory").await;

    let exit = game
        .play(&instance, &profile, player("hungry"), None, || {})
        .await
        .unwrap();

    assert_eq!(
        exit,
        GameExit {
            crashed: true,
            stopped: false,
            code: Some(1),
            cause: Some(CrashCause::OutOfMemory),
            post_exit: None,
            backups: None,
        }
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn output_of_the_run_before_is_kept() {
    let (game, instance, profile, dir) = game("play-logs").await;

    game.play(&instance, &profile, player("first"), None, || {})
        .await
        .unwrap();
    game.play(&instance, &profile, player("second"), None, || {})
        .await
        .unwrap();

    let read = |name: &str| std::fs::read_to_string(dir.join("logs").join(name)).unwrap();
    assert!(read(LOG).contains("for second with"));
    assert!(read(PREVIOUS_LOG).contains("for first with"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn game_starts_even_when_its_log_cannot_be_written() {
    let dir = scratch_dir("play-no-log");
    std::fs::write(dir.join("logs"), b"a file where the folder should be").unwrap();
    let game = game_in(&dir);
    let instance = instance_in(&dir).await;
    let profile = profile(fake_java(), dir.join("natives"));

    let exit = game
        .play(&instance, &profile, player("matej"), None, || {})
        .await
        .unwrap();

    assert!(!exit.crashed);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn every_instance_has_its_own_log_and_takes_it_along_when_it_goes() {
    let (game, instance, profile, dir) = game("play-two-logs").await;
    let other = other_instance_in(&dir).await;
    let logs = dir.join("logs");

    for name in ["first", "again"] {
        game.play(&instance, &profile, player(name), None, || {})
            .await
            .unwrap();
    }
    game.play(&other, &profile, player("second"), None, || {})
        .await
        .unwrap();

    let read = |name: &str| std::fs::read_to_string(logs.join(name)).unwrap();
    assert!(read(LOG).contains("for again with"));
    assert!(read(PREVIOUS_LOG).contains("for first with"));
    assert!(read(OTHER_LOG).contains("for second with"));

    game.remove_logs(&instance).await;

    assert!(!logs.join(LOG).exists());
    assert!(!logs.join(PREVIOUS_LOG).exists());
    assert!(read(OTHER_LOG).contains("for second with"));
    game.remove_logs(&instance).await;
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[tokio::test]
async fn log_of_the_run_before_held_open_does_not_stop_the_game() {
    use std::os::windows::fs::OpenOptionsExt;

    let (game, instance, profile, dir) = game("play-held-log").await;
    game.play(&instance, &profile, player("first"), None, || {})
        .await
        .unwrap();
    game.play(&instance, &profile, player("second"), None, || {})
        .await
        .unwrap();
    let previous = dir.join("logs").join(PREVIOUS_LOG);
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&previous)
        .unwrap();

    let exit = game
        .play(&instance, &profile, player("third"), None, || {})
        .await
        .unwrap();

    assert!(!exit.crashed);
    drop(held);
    let read = |name: &str| std::fs::read_to_string(dir.join("logs").join(name)).unwrap();
    assert!(read(LOG).contains("for third with"));
    assert!(read(PREVIOUS_LOG).contains("for first with"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn one_game_runs_at_a_time_and_it_is_the_game_of_its_instance() {
    let (game, instance, profile, dir) = game("play-twice").await;
    let other = other_instance_in(&dir).await;
    let game = std::sync::Arc::new(game);
    assert!(!game.is_running(&instance.id));
    assert!(!game.is_any_running());
    let mut changes = game.running_changes();
    assert_eq!(*changes.borrow_and_update(), None);

    let first = tokio::spawn({
        let (game, instance, profile) = (game.clone(), instance.clone(), profile.clone());
        async move {
            game.play(&instance, &profile, player("sleeper"), None, || {})
                .await
        }
    });
    let started = async {
        while !game.is_running(&instance.id) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), started)
        .await
        .unwrap();
    assert!(!game.is_running(&other.id));
    assert!(game.is_any_running());
    assert!(changes.has_changed().unwrap());
    assert_eq!(*changes.borrow_and_update(), Some(instance.id.clone()));

    for refused in [&instance, &other] {
        let second = game
            .play(refused, &profile, player("matej"), None, || {})
            .await;
        assert!(matches!(second, Err(GameError::AlreadyRunning)));
    }
    assert!(game.is_running(&instance.id));
    assert!(!changes.has_changed().unwrap());

    assert!(!first.await.unwrap().unwrap().crashed);
    assert!(!game.is_running(&instance.id));
    assert!(!game.is_any_running());
    assert!(changes.has_changed().unwrap());
    assert_eq!(*changes.borrow_and_update(), None);
    let exit = game
        .play(&other, &profile, player("matej"), None, || {})
        .await;
    assert!(!exit.unwrap().crashed);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn game_stopped_by_the_player_ends_and_did_not_crash() {
    let (game, instance, profile, dir) = game("play-stop").await;
    let other = other_instance_in(&dir).await;
    let game = std::sync::Arc::new(game);
    assert!(!game.stop(&instance.id));

    let run = tokio::spawn({
        let (game, instance, profile) = (game.clone(), instance.clone(), profile.clone());
        async move {
            game.play(&instance, &profile, player("sleeper"), None, || {})
                .await
        }
    });
    let started = async {
        while !game.is_running(&instance.id) {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), started)
        .await
        .unwrap();
    assert!(!game.stop(&other.id));
    assert!(game.is_running(&instance.id));
    assert!(game.stop(&instance.id));

    let exit = tokio::time::timeout(Duration::from_secs(1), run)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(exit.stopped);
    assert!(!exit.crashed);
    assert_eq!(exit.cause, None);
    assert!(!game.is_any_running());
    assert!(!game.stop(&instance.id));

    let again = game
        .play(&instance, &profile, player("matej"), None, || {})
        .await
        .unwrap();
    assert!(!again.stopped);
    assert!(!again.crashed);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn game_starts_with_the_launchers_flags_and_variables_unless_the_instance_has_its_own() {
    let (game, instance, profile, dir) = game("play-launcher-jvm").await;
    let read_log = || std::fs::read_to_string(dir.join("logs").join(LOG)).unwrap();
    game.save_launcher_settings(LauncherChange {
        extra_flags: Some("-XX:+UseZGC".into()),
        extra_flags_on: Some(true),
        environment: Some("LAUNCHER_VAR=1".into()),
        environment_on: Some(true),
        ..LauncherChange::default()
    })
    .await
    .unwrap();

    game.play(&instance, &profile, player("matej"), None, || {})
        .await
        .unwrap();
    let headline = read_log();
    assert!(headline.contains("flags: -XX:+UseZGC"), "{headline}");
    assert!(headline.contains("environment: LAUNCHER_VAR"), "{headline}");

    game.save_options(
        &instance,
        JvmContext {
            profile: None,
            others: &[],
        },
        OptionsChange {
            extra_flags: Some("-Dfoo=bar".into()),
            extra_flags_on: Some(true),
            environment_on: Some(true),
            ..OptionsChange::default()
        },
    )
    .await
    .unwrap();
    game.play(&instance, &profile, player("matej"), None, || {})
        .await
        .unwrap();
    let headline = read_log();
    assert!(headline.contains("flags: -Dfoo=bar"), "{headline}");
    assert!(!headline.contains("UseZGC"), "{headline}");
    assert!(!headline.contains("environment:"), "{headline}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_java_picked_in_settings_that_cannot_start_the_game_yields_to_the_launchers_own() {
    let (game, instance, profile, dir) = game("play-launcher-java").await;
    let not_java = dir.join("not-java.txt");
    std::fs::write(&not_java, b"not a program").unwrap();
    let settings_file = dir.join("settings.json");
    std::fs::write(
        &settings_file,
        format!(
            r#"{{"javaPath":{}}}"#,
            serde_json::to_string(&not_java).unwrap()
        ),
    )
    .unwrap();

    let exit = game
        .play(&instance, &profile, player("matej"), None, || {})
        .await
        .unwrap();
    assert!(!exit.crashed);
    let headline = std::fs::read_to_string(dir.join("logs").join(LOG)).unwrap();
    assert!(
        headline.contains(&format!("using {}", profile.java.display())),
        "{headline}"
    );
    let shown = game
        .jvm(
            &instance,
            JvmContext {
                profile: Some(&profile),
                others: &[],
            },
        )
        .await;
    match shown.java {
        JavaSetting::Launcher { problem, .. } => {
            let problem = problem.unwrap();
            assert!(
                problem.contains("instead of the one picked in Settings"),
                "{problem}"
            );
        }
        own => panic!("{own:?}"),
    }

    std::fs::write(
        instance.folder().join("launcher.json"),
        format!(
            r#"{{"javaPath":{}}}"#,
            serde_json::to_string(&not_java).unwrap()
        ),
    )
    .unwrap();
    let refused = game
        .play(&instance, &profile, player("matej"), None, || {})
        .await;
    assert!(matches!(refused, Err(GameError::Java(_))), "{refused:?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn java_that_is_missing_is_reported() {
    let (game, instance, mut profile, dir) = game("play-missing").await;
    profile.java = dir.join("no-such-java");

    let result = game
        .play(&instance, &profile, player("matej"), None, || {})
        .await;

    assert!(matches!(result, Err(GameError::Start(_))));
    assert!(!game.is_running(&instance.id));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_game_that_is_not_allowed_is_asked_about_while_it_counts_as_running() {
    let (game, instance, profile, dir) = game("play-not-allowed").await;

    let result = game
        .play_when(
            &instance,
            &profile,
            player("matej"),
            None,
            || {
                assert!(game.is_running(&instance.id));
                Err(GameError::from(InstallError::Repairing))
            },
            || {},
            Around {
                before: || async {},
                after: |(), _| async { None },
            },
        )
        .await;

    assert!(matches!(
        result,
        Err(GameError::Install(InstallError::Repairing))
    ));
    assert!(!game.is_any_running());
    assert!(!dir.join("logs").join(LOG).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn instance_keeps_its_own_memory_until_it_is_taken_away() {
    let (game, instance, _profile, dir) = game("play-memory-custom").await;
    let launcher_mb = game.memory(&instance).await.min_mb;
    set_launcher_memory(&game, launcher_mb).await.unwrap();
    let instance_file = instance.folder().join("launcher.json");

    let custom = game
        .set_custom_memory(&instance, Some(launcher_mb + 1024))
        .await
        .unwrap();
    assert_eq!(custom.custom_mb, Some(launcher_mb + 1024));
    assert_eq!(custom.in_effect_mb(), launcher_mb + 1024);
    assert_eq!(custom.launcher_mb, launcher_mb);
    assert_eq!(game.memory(&instance).await, custom);
    assert!(instance_file.is_file());
    let other = other_instance_in(&dir).await;
    assert_eq!(game.memory(&other).await.custom_mb, None);
    assert_eq!(game.memory(&other).await.in_effect_mb(), launcher_mb);

    let back = game.set_custom_memory(&instance, None).await.unwrap();
    assert_eq!(back.custom_mb, None);
    assert_eq!(back.in_effect_mb(), launcher_mb);
    assert_eq!(game.memory(&instance).await, back);
    assert!(!instance_file.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn storing_what_is_already_stored_writes_no_file() {
    let (game, instance, _profile, dir) = game("play-memory-unchanged").await;

    game.set_custom_memory(&instance, None).await.unwrap();
    assert!(!instance.folder().join("launcher.json").exists());

    let stored = game.memory(&instance).await.min_mb;
    set_launcher_memory(&game, stored).await.unwrap();
    std::fs::write(
        dir.join("settings.json"),
        format!(r#"{{"memoryMb":{stored},"somethingNewer":true}}"#),
    )
    .unwrap();
    set_launcher_memory(&game, stored).await.unwrap();

    let untouched = std::fs::read_to_string(dir.join("settings.json")).unwrap();
    assert!(untouched.contains("somethingNewer"));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn memory_set_before_the_launcher_had_settings_becomes_the_launchers() {
    let (game, instance, _profile, dir) = game("play-memory-moved").await;
    let instance_file = instance.folder().join("launcher.json");
    std::fs::write(&instance_file, br#"{"memoryMb":3072}"#).unwrap();

    let moved = game.memory(&instance).await;

    assert_eq!(moved.launcher_mb, 3072);
    assert_eq!(moved.custom_mb, None);
    assert_eq!(
        std::fs::read_to_string(dir.join("settings.json")).unwrap(),
        "{\n  \"format\": 1,\n  \"memoryMb\": 3072\n}"
    );
    assert!(!instance_file.exists());
    assert_eq!(game.memory(&instance).await, moved);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn memory_that_cannot_be_moved_stays_in_effect_and_is_moved_later() {
    let (game, instance, _profile, dir) = game("play-memory-move-fails").await;
    let instance_file = instance.folder().join("launcher.json");
    std::fs::write(&instance_file, br#"{"memoryMb":3072}"#).unwrap();
    std::fs::create_dir_all(dir.join("settings.json")).unwrap();

    for _ in 0..2 {
        let waiting = game.memory(&instance).await;
        assert_eq!(waiting.launcher_mb, 3072);
        assert_eq!(waiting.custom_mb, None);
        assert_eq!(waiting.in_effect_mb(), 3072);
    }
    assert_eq!(
        std::fs::read_to_string(&instance_file).unwrap(),
        r#"{"memoryMb":3072}"#
    );

    std::fs::remove_dir(dir.join("settings.json")).unwrap();
    let moved = game.memory(&instance).await;

    assert_eq!(moved.launcher_mb, 3072);
    assert_eq!(moved.custom_mb, None);
    assert!(dir.join("settings.json").is_file());
    assert!(!instance_file.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn memory_that_cannot_be_moved_is_kept_by_a_setting_stored_meanwhile() {
    let (game, instance, _profile, dir) = game("play-memory-move-blocked").await;
    let instance_file = instance.folder().join("launcher.json");
    let older = br#"{"memoryMb":3072}"#;
    std::fs::write(&instance_file, older).unwrap();
    let launcher_file = dir.join("settings.json");
    let blocking = settings::part_of(&launcher_file);
    std::fs::create_dir_all(&blocking).unwrap();

    let refused = game.set_custom_memory(&instance, Some(2048)).await;

    assert!(
        matches!(refused, Err(GameError::Settings(_))),
        "{refused:?}"
    );
    assert_eq!(std::fs::read(&instance_file).unwrap(), older);
    assert!(!launcher_file.exists());
    let waiting = game.memory(&instance).await;
    assert_eq!(waiting.launcher_mb, 3072);
    assert_eq!(waiting.custom_mb, None);

    std::fs::remove_dir(&blocking).unwrap();
    let stored = game.set_custom_memory(&instance, Some(2048)).await.unwrap();

    assert_eq!(stored.launcher_mb, 3072);
    assert_eq!(stored.custom_mb, Some(2048));
    let launcher: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&launcher_file).unwrap()).unwrap();
    assert_eq!(launcher["memoryMb"], 3072);
    let own: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&instance_file).unwrap()).unwrap();
    assert_eq!(own["customMemoryMb"], 2048);
    assert!(own.get("memoryMb").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn settings_this_launcher_does_not_know_keep_the_instance_file() {
    let (game, instance, _profile, dir) = game("play-memory-newer-instance").await;
    let instance_file = instance.folder().join("launcher.json");
    std::fs::write(
        &instance_file,
        br#"{"format":2,"customMemoryMb":3072,"gameWindow":"fullscreen"}"#,
    )
    .unwrap();

    let back = game.set_custom_memory(&instance, None).await.unwrap();

    assert_eq!(back.custom_mb, None);
    assert_eq!(
        std::fs::read_to_string(&instance_file).unwrap(),
        "{\n  \"format\": 2,\n  \"gameWindow\": \"fullscreen\"\n}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_start_is_noted_next_to_the_settings_the_player_chose() {
    let (game, instance, profile, dir) = game("play-noted-keeps-settings").await;
    let instance_file = instance.folder().join("launcher.json");
    std::fs::write(
        &instance_file,
        br#"{"format":1,"customMemoryMb":3072,"contentManagement":true}"#,
    )
    .unwrap();

    game.play(&instance, &profile, player("matej"), None, || {})
        .await
        .unwrap();

    let stored: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&instance_file).unwrap()).unwrap();
    assert_eq!(stored["customMemoryMb"], 3072);
    assert_eq!(stored["contentManagement"], true);
    assert!(stored["lastPlayedAt"].is_u64());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_start_leaves_settings_it_cannot_read_as_they_are() {
    let (game, instance, profile, dir) = game("play-noted-unreadable").await;
    let instance_file = instance.folder().join("launcher.json");
    let broken = br#"{"customMemoryMb":3072,"#;
    std::fs::write(&instance_file, broken).unwrap();

    game.play(&instance, &profile, player("matej"), None, || {})
        .await
        .unwrap();

    assert_eq!(std::fs::read(&instance_file).unwrap(), broken);
    assert_eq!(game.last_played(&instance).await, None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_start_leaves_launcher_settings_it_cannot_read_as_they_are() {
    let (game, instance, profile, dir) = game("play-noted-launcher-unreadable").await;
    let launcher_file = dir.join("settings.json");
    std::fs::create_dir_all(&launcher_file).unwrap();
    let instance_file = instance.folder().join("launcher.json");
    let older = br#"{"memoryMb":6144}"#;
    std::fs::write(&instance_file, older).unwrap();

    game.play(&instance, &profile, player("matej"), None, || {})
        .await
        .unwrap();

    assert!(launcher_file.is_dir());
    assert_eq!(std::fs::read(&instance_file).unwrap(), older);
    assert_eq!(game.last_played(&instance).await, None);
    assert!(!has_part_files(&dir));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn only_a_change_sets_launcher_settings_that_are_not_valid_aside() {
    let (game, instance, profile, dir) = game("read-invalid-launcher").await;
    let launcher_file = dir.join("settings.json");
    let set_aside = dir.join("settings.json.broken");
    let broken = br#"{"memoryMb":4096,"#;
    std::fs::write(&launcher_file, broken).unwrap();

    assert_eq!(game.memory(&instance).await.custom_mb, None);
    assert!(!game.content_management(&instance).await);
    assert_eq!(game.playtime(&instance).await.played_seconds, 0);
    let _ = game.auto_backups(&instance).await;
    assert_eq!(std::fs::read(&launcher_file).unwrap(), broken);
    assert!(!set_aside.exists());

    game.play(&instance, &profile, player("matej"), None, || {})
        .await
        .unwrap();
    assert!(game.last_played(&instance).await.is_some());
    assert_eq!(std::fs::read(&launcher_file).unwrap(), broken);
    assert!(!set_aside.exists());

    let shown = LastView::Instance {
        id: instance.id.clone(),
    };
    let unstored = game.set_last_view(shown.clone()).await;
    assert!(
        matches!(unstored, Err(GameError::UnreadableSettings(_))),
        "{unstored:?}"
    );
    assert_eq!(std::fs::read(&launcher_file).unwrap(), broken);
    assert!(!set_aside.exists());

    set_launcher_memory(&game, 2048).await.unwrap();
    assert_eq!(std::fs::read(&set_aside).unwrap(), broken);
    assert_eq!(game.memory(&instance).await.launcher_mb, 2048);
    game.set_last_view(shown.clone()).await.unwrap();
    assert_eq!(game.opening().await.last, shown);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn memory_waits_in_the_instance_while_the_launcher_settings_are_not_valid() {
    let (game, instance, profile, dir) = game("read-invalid-launcher-older").await;
    let launcher_file = dir.join("settings.json");
    let broken = br#"{"memoryMb":4096,"#;
    std::fs::write(&launcher_file, broken).unwrap();
    let instance_file = instance.folder().join("launcher.json");
    let older = br#"{"memoryMb":3072}"#;
    std::fs::write(&instance_file, older).unwrap();

    let waiting = game.memory(&instance).await;
    assert_eq!(waiting.launcher_mb, 3072);
    assert_eq!(waiting.custom_mb, None);
    game.play(&instance, &profile, player("matej"), None, || {})
        .await
        .unwrap();

    assert_eq!(std::fs::read(&launcher_file).unwrap(), broken);
    assert!(!dir.join("settings.json.broken").exists());
    assert_eq!(std::fs::read(&instance_file).unwrap(), older);
    assert_eq!(game.last_played(&instance).await, None);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_setting_is_not_stored_over_settings_that_cannot_be_read() {
    let (game, instance, _profile, dir) = game("settings-unreadable").await;
    let launcher_file = dir.join("settings.json");
    let instance_file = instance.folder().join("launcher.json");
    std::fs::create_dir_all(&launcher_file).unwrap();
    std::fs::create_dir_all(&instance_file).unwrap();
    let min_mb = game.memory(&instance).await.min_mb;

    let refused = [
        game.save_launcher_settings(LauncherChange {
            discord_presence: Some(false),
            ..LauncherChange::default()
        })
        .await
        .map(|_| ()),
        game.set_last_view(LastView::Instance {
            id: instance.id.clone(),
        })
        .await,
        set_launcher_memory(&game, min_mb).await,
        game.set_custom_memory(&instance, Some(min_mb))
            .await
            .map(|_| ()),
        game.save_options(
            &instance,
            JvmContext {
                profile: None,
                others: &[],
            },
            OptionsChange {
                content_management: Some(true),
                ..OptionsChange::default()
            },
        )
        .await
        .map(|_| ()),
    ];

    for outcome in refused {
        assert!(
            matches!(outcome, Err(GameError::UnreadableSettings(_))),
            "{outcome:?}"
        );
    }
    assert!(launcher_file.is_dir());
    assert!(instance_file.is_dir());
    assert!(!has_part_files(&dir));
    assert!(game.launcher_settings().await.discord_presence);
    assert_eq!(game.opening().await.last, LastView::Library);
    assert!(!game.content_management(&instance).await);
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(windows)]
#[tokio::test]
async fn a_setting_is_not_stored_over_settings_another_program_holds() {
    use std::os::windows::fs::OpenOptionsExt;

    let (game, instance, _profile, dir) = game("settings-held").await;
    let launcher_file = dir.join("settings.json");
    let stored = br#"{"memoryMb":4096,"discordPresence":true,"somethingNewer":true}"#;
    std::fs::write(&launcher_file, stored).unwrap();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&launcher_file)
        .unwrap();

    let presence_off = || LauncherChange {
        discord_presence: Some(false),
        ..LauncherChange::default()
    };
    let refused = game.save_launcher_settings(presence_off()).await;
    let refused_too = game.set_custom_memory(&instance, Some(2048)).await;

    assert!(matches!(refused, Err(GameError::UnreadableSettings(_))));
    assert!(matches!(refused_too, Err(GameError::UnreadableSettings(_))));
    drop(held);
    assert_eq!(std::fs::read(&launcher_file).unwrap(), stored);
    assert!(!instance.folder().join("launcher.json").exists());
    assert!(!has_part_files(&dir));

    assert!(
        !game
            .save_launcher_settings(presence_off())
            .await
            .unwrap()
            .discord_presence
    );
    let written: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&launcher_file).unwrap()).unwrap();
    assert_eq!(written["memoryMb"], 4096);
    assert_eq!(written["discordPresence"], false);
    assert_eq!(written["somethingNewer"], true);
    let _ = std::fs::remove_dir_all(&dir);
}

fn has_part_files(dir: &Path) -> bool {
    walkdir(dir).any(|path| {
        path.extension()
            .is_some_and(|extension| extension == "part")
    })
}

fn walkdir(dir: &Path) -> Box<dyn Iterator<Item = PathBuf>> {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Box::new(std::iter::empty());
    };
    Box::new(entries.flatten().flat_map(|entry| {
        let path = entry.path();
        if path.is_dir() {
            walkdir(&path)
        } else {
            Box::new(std::iter::once(path))
        }
    }))
}

#[tokio::test]
async fn time_played_is_counted_from_the_window_on_and_adds_up_over_runs() {
    let (game, instance, profile, dir) = game("play-time").await;
    let game = game.seeing_windows(|_| true);
    assert_eq!(game.playtime(&instance).await.played_seconds, 0);

    game.play(&instance, &profile, player("sleeper"), None, || {})
        .await
        .unwrap();
    let first = game.playtime(&instance).await.played_seconds;
    assert!((1..=10).contains(&first), "{first}");

    game.play(&instance, &profile, player("sleeper"), None, || {})
        .await
        .unwrap();
    let second = game.playtime(&instance).await.played_seconds;
    assert!(second > first, "{second} after {first}");

    let stored: serde_json::Value =
        serde_json::from_slice(&std::fs::read(instance.folder().join("launcher.json")).unwrap())
            .unwrap();
    assert_eq!(stored["playedSeconds"], second);
    assert!(stored["lastPlayedAt"].is_u64());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn time_played_is_stored_while_the_game_runs() {
    let (game, instance, profile, dir) = game("play-time-saved").await;
    let game = game
        .seeing_windows(|_| true)
        .saving_playtime_every(Duration::from_millis(300));

    let game = std::sync::Arc::new(game);
    let run = tokio::spawn({
        let (game, instance, profile) = (game.clone(), instance.clone(), profile.clone());
        async move {
            game.play(&instance, &profile, player("sleeper"), None, || {})
                .await
        }
    });
    let while_running = loop {
        let played = game.playtime(&instance).await.played_seconds;
        if played >= 1 || run.is_finished() {
            break played;
        }
        tokio::time::sleep(Duration::from_millis(10)).await;
    };

    run.await.unwrap().unwrap();
    assert!(while_running >= 1, "{while_running}");
    assert!(game.playtime(&instance).await.played_seconds >= while_running);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_run_whose_window_never_shows_counts_nothing() {
    let (game, instance, profile, dir) = game("play-time-no-window").await;
    let game = game.seeing_windows(|_| false);

    game.play(&instance, &profile, player("sleeper"), None, || {})
        .await
        .unwrap();

    assert_eq!(game.playtime(&instance).await.played_seconds, 0);
    let stored: serde_json::Value =
        serde_json::from_slice(&std::fs::read(instance.folder().join("launcher.json")).unwrap())
            .unwrap();
    assert!(stored.get("playedSeconds").is_none());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn memory_of_a_second_instance_stays_its_own_when_the_launcher_has_another() {
    let (game, instance, _profile, dir) = game("play-memory-second").await;
    set_launcher_memory(&game, 2048).await.unwrap();
    let instance_file = instance.folder().join("launcher.json");
    std::fs::write(&instance_file, br#"{"memoryMb":3072}"#).unwrap();

    let kept = game.memory(&instance).await;

    assert_eq!(kept.launcher_mb, 2048);
    assert_eq!(kept.custom_mb, Some(3072));
    assert_eq!(kept.in_effect_mb(), 3072);
    assert_eq!(
        std::fs::read_to_string(&instance_file).unwrap(),
        "{\n  \"format\": 1,\n  \"customMemoryMb\": 3072\n}"
    );

    std::fs::write(&instance_file, br#"{"memoryMb":2048}"#).unwrap();
    let same = game.memory(&instance).await;
    assert_eq!(same.custom_mb, None);
    assert!(!instance_file.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

async fn set_launcher_hooks(game: &Game, pre_launch: &str, wrapper: &str, post_exit: &str) {
    game.save_launcher_settings(LauncherChange {
        pre_launch: Some(pre_launch.to_owned()),
        pre_launch_on: Some(true),
        wrapper: Some(wrapper.to_owned()),
        wrapper_on: Some(true),
        post_exit: Some(post_exit.to_owned()),
        post_exit_on: Some(true),
        ..LauncherChange::default()
    })
    .await
    .unwrap();
}

#[tokio::test]
async fn a_failing_pre_launch_command_cancels_the_launch_with_its_output() {
    let (game, instance, profile, dir) = game("play-pre-launch").await;
    let script = hook_script(&dir);
    set_launcher_hooks(&game, &format!("\"{script}\" fail"), "", "").await;

    let error = game
        .play(&instance, &profile, player("matej"), None, || {})
        .await
        .unwrap_err();

    let GameError::Hook(failure) = error else {
        panic!("{error}");
    };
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
    assert!(!dir.join("logs").join(LOG).exists());
    assert_eq!(game.last_played(&instance).await, None);
    assert!(!game.is_running(&instance.id));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn the_game_starts_through_the_wrapper_and_a_failing_post_exit_command_is_reported() {
    let (game, instance, profile, dir) = game("play-wrapper").await;
    let script = hook_script(&dir);
    let wrapper = wrapper_script(&dir);
    set_launcher_hooks(
        &game,
        &format!("\"{script}\" ok"),
        &format!("\"{wrapper}\""),
        &format!("\"{script}\" fail"),
    )
    .await;

    let exit = game
        .play(&instance, &profile, player("matej"), None, || {})
        .await
        .unwrap();

    assert!(!exit.crashed);
    assert_eq!(exit.code, Some(0));
    let post_exit = exit.post_exit.unwrap();
    assert_eq!(post_exit.hook, Hook::PostExit);
    assert_eq!(
        post_exit.problem,
        "The post-exit command ended with exit code 7."
    );
    let log = std::fs::read_to_string(dir.join("logs").join(LOG)).unwrap();
    assert!(log.contains(&format!(" through {wrapper}\n")), "{log}");
    assert!(log.contains("wrapped for Createrington"), "{log}");
    assert!(log.contains("game output"), "{log}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn a_wrapper_still_open_for_writing_starts_the_game_once_it_is_closed() {
    let (game, instance, profile, dir) = game("play-wrapper-busy").await;
    let wrapper = wrapper_script(&dir);
    set_launcher_hooks(&game, "", &format!("\"{wrapper}\""), "").await;
    let held = std::fs::OpenOptions::new()
        .append(true)
        .open(&wrapper)
        .unwrap();
    let playing = game.play(&instance, &profile, player("matej"), None, || {});
    let releasing = async {
        tokio::time::sleep(Duration::from_millis(150)).await;
        drop(held);
    };

    let (exit, ()) = tokio::join!(playing, releasing);

    assert_eq!(exit.unwrap().code, Some(0));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_wrapper_that_cannot_be_started_is_named_instead_of_the_game() {
    let (game, instance, profile, dir) = game("play-wrapper-missing").await;
    set_launcher_hooks(&game, "", "no-such-wrapper-anywhere", "").await;

    let error = game
        .play(&instance, &profile, player("matej"), None, || {})
        .await
        .unwrap_err();

    let GameError::Hook(failure) = error else {
        panic!("{error}");
    };
    assert_eq!(failure.hook, Hook::Wrapper);
    assert!(
        failure
            .problem
            .starts_with("The wrapper command could not be started: "),
        "{}",
        failure.problem
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn stop_ends_the_game_a_wrapper_started_and_not_only_the_wrapper() {
    let (game, instance, profile, dir) = game("play-wrapper-stop").await;
    let wrapper = wrapper_script(&dir);
    set_launcher_hooks(&game, "", &format!("\"{wrapper}\""), "").await;
    let game = std::sync::Arc::new(game);
    let read_log = || std::fs::read_to_string(dir.join("logs").join(LOG)).unwrap_or_default();

    let run = tokio::spawn({
        let (game, instance, profile) = (game.clone(), instance.clone(), profile.clone());
        async move {
            game.play(&instance, &profile, player("sleeper"), None, || {})
                .await
        }
    });
    let started = async {
        while !read_log().contains("game output") {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    };
    tokio::time::timeout(Duration::from_secs(10), started)
        .await
        .unwrap();
    assert!(game.stop(&instance.id));
    let exit = tokio::time::timeout(Duration::from_secs(10), run)
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert!(exit.stopped);
    assert!(!exit.crashed);

    tokio::time::sleep(Duration::from_secs(3)).await;
    let log = read_log();
    assert!(!log.contains("awake"), "{log}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[cfg(any(windows, target_os = "linux"))]
#[tokio::test]
async fn the_window_of_a_game_a_wrapper_started_is_looked_for_beyond_the_wrapper() {
    use std::sync::atomic::{AtomicBool, Ordering};

    static SHOWN: AtomicBool = AtomicBool::new(false);

    let (game, instance, profile, dir) = game("play-wrapper-window").await;
    let wrapper = wrapper_script(&dir);
    set_launcher_hooks(&game, "", &format!("\"{wrapper}\""), "").await;
    let game = game.seeing_windows(|processes| processes.len() > 1);

    let exit = game
        .play(&instance, &profile, player("sleeper"), None, || {
            SHOWN.store(true, Ordering::SeqCst)
        })
        .await
        .unwrap();

    assert!(!exit.crashed);
    assert!(SHOWN.load(Ordering::SeqCst));
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn stop_during_the_pre_launch_command_ends_the_run_before_the_game() {
    let (game, instance, profile, dir) = game("play-pre-launch-stop").await;
    let script = hook_script(&dir);
    set_launcher_hooks(&game, &format!("\"{script}\" sleep"), "", "").await;
    let playing = game.play(&instance, &profile, player("matej"), None, || {});
    let stopping = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(game.stop(&instance.id));
    };

    let (exit, ()) = tokio::join!(playing, stopping);

    assert_eq!(exit.unwrap(), GameExit::stopped_early());
    assert!(!dir.join("logs").join(LOG).exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn the_steps_around_the_game_run_after_the_pre_launch_command_and_before_the_post_exit_one() {
    let (game, instance, profile, dir) = game("play-around").await;
    let script = hook_script(&dir);
    let pre_launch = dir.join("pre-launch");
    set_launcher_hooks(
        &game,
        &format!("\"{script}\" touch \"{}\"", pre_launch.display()),
        "",
        &format!("\"{script}\" fail"),
    )
    .await;
    let marker = dir.join("after-exit");

    let exit = game
        .play_when(
            &instance,
            &profile,
            player("matej"),
            None,
            || Ok(()),
            || {},
            Around {
                before: || async {
                    assert!(game.is_running(&instance.id));
                    assert!(pre_launch.is_file());
                    7
                },
                after: |noted: u32, ended_badly: bool| {
                    let (game, instance, marker) = (&game, &instance, &marker);
                    async move {
                        assert_eq!(noted, 7);
                        assert!(!ended_badly);
                        assert!(game.is_running(&instance.id));
                        assert!(game.stop(&instance.id));
                        tokio::time::sleep(Duration::from_millis(300)).await;
                        std::fs::write(marker, "ran").unwrap();
                        Some(BackupsMade {
                            worlds: 2,
                            failed: 0,
                            problem: None,
                        })
                    }
                },
            },
        )
        .await
        .unwrap();

    assert!(!exit.crashed && !exit.stopped);
    assert_eq!(
        exit.backups,
        Some(BackupsMade {
            worlds: 2,
            failed: 0,
            problem: None,
        })
    );
    assert!(marker.is_file());
    assert_eq!(
        exit.post_exit.map(|failure| failure.problem),
        Some("The post-exit command ended with exit code 7.".to_owned())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn the_step_after_a_crashed_or_stopped_game_is_told_so() {
    let (game, instance, profile, dir) = game("play-around-crash").await;
    let told = std::sync::Arc::new(Mutex::new(Vec::new()));
    let around = || Around {
        before: || async {},
        after: {
            let told = Arc::clone(&told);
            move |(), ended_badly| async move {
                told.lock().unwrap().push(ended_badly);
                None
            }
        },
    };

    game.play_when(
        &instance,
        &profile,
        player("crasher"),
        None,
        || Ok(()),
        || {},
        around(),
    )
    .await
    .unwrap();
    let playing = game.play_when(
        &instance,
        &profile,
        player("sleeper"),
        None,
        || Ok(()),
        || {},
        around(),
    );
    let stopping = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(game.stop(&instance.id));
    };
    let (stopped, ()) = tokio::join!(playing, stopping);
    assert!(stopped.unwrap().stopped);
    game.play_when(
        &instance,
        &profile,
        player("matej"),
        None,
        || Ok(()),
        || {},
        around(),
    )
    .await
    .unwrap();

    assert_eq!(*told.lock().unwrap(), [true, true, false]);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn the_post_exit_command_runs_after_a_game_stopped_twice() {
    let (game, instance, profile, dir) = game("play-stop-twice").await;
    let script = hook_script(&dir);
    set_launcher_hooks(&game, "", "", &format!("\"{script}\" fail")).await;
    let playing = game.play(&instance, &profile, player("sleeper"), None, || {});
    let stopping = async {
        tokio::time::sleep(Duration::from_millis(300)).await;
        assert!(game.stop(&instance.id));
        assert!(game.stop(&instance.id));
    };

    let (exit, ()) = tokio::join!(playing, stopping);

    let exit = exit.unwrap();
    assert!(exit.stopped);
    assert_eq!(
        exit.post_exit.map(|failure| failure.problem),
        Some("The post-exit command ended with exit code 7.".to_owned())
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_java_arguments_a_hook_sees_are_the_memory_and_the_flags() {
    assert_eq!(java_args(6144, &[]), "-Xmx6144M");
    assert_eq!(
        java_args(2048, &["-XX:+UseZGC".to_owned(), "-Dname=a b".to_owned()]),
        "-Xmx2048M -XX:+UseZGC \"-Dname=a b\""
    );
}
