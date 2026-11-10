use super::*;
use crate::{
    error::GameFailureKind,
    jvm_settings::JavaSetting,
    testing::{game_in, instance_in, other_instance_in, scratch_dir},
};

const NO_CONTEXT: JvmContext<'static> = JvmContext {
    profile: None,
    others: &[],
};

fn launcher_memory(memory_mb: u64) -> LauncherChange {
    LauncherChange {
        memory_mb: Some(memory_mb),
        ..LauncherChange::default()
    }
}

#[tokio::test]
async fn launchers_memory_is_stored_outside_the_instance() {
    let dir = scratch_dir("save-launcher-memory");
    let game = game_in(&dir);
    let instance = instance_in(&dir).await;
    let default = game.memory(&instance).await;
    assert!(default.launcher_mb >= default.min_mb && default.launcher_mb <= default.max_mb);
    assert!(!dir.join("settings.json").exists());

    let stored = game
        .save_launcher_settings(launcher_memory(default.min_mb + 100))
        .await
        .unwrap();

    assert_eq!(stored.memory.launcher_mb, default.min_mb);
    assert_eq!(game.memory(&instance).await.in_effect_mb(), default.min_mb);
    assert!(dir.join("settings.json").is_file());
    assert!(!instance.folder().join("launcher.json").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn start_settings_are_read_from_the_file_in_one_go() {
    let dir = scratch_dir("start-settings");
    let game = game_in(&dir);
    let defaults = game.start_settings().await;
    assert_eq!(defaults.window.theme, Theme::Dark);
    assert!(!defaults.verbose_logging);
    assert_eq!(defaults.parallel_downloads.count(), 16);

    std::fs::write(
        dir.join("settings.json"),
        br#"{"theme":"light","interfaceScale":120,"systemWindowFrame":true,"verboseLogging":true,"parallelDownloads":4}"#,
    )
    .unwrap();
    let stored = game.start_settings().await;

    assert_eq!(stored.window.theme, Theme::Light);
    assert_eq!(stored.window.interface_scale.percent(), 120);
    assert!(stored.window.system_window_frame);
    assert!(stored.verbose_logging);
    assert_eq!(stored.parallel_downloads.count(), 4);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn every_launcher_change_is_stored_in_one_write_and_defaults_are_left_out() {
    let dir = scratch_dir("save-launcher-all");
    let game = game_in(&dir);
    let settings_file = dir.join("settings.json");
    let defaults = game.launcher_settings().await;
    assert!(defaults.discord_presence);
    assert!(defaults.discord_shows_modpack && !defaults.discord_shows_server);
    assert_eq!(game.start_settings().await.parallel_downloads.count(), 16);

    let stored = game
        .save_launcher_settings(LauncherChange {
            memory_mb: None,
            java: None,
            extra_flags: Some(" -XX:+UseZGC ".into()),
            extra_flags_on: None,
            environment: Some("A=1".into()),
            environment_on: Some(true),
            pre_launch: Some(" sync.exe pull \"$INST_DIR\" ".into()),
            pre_launch_on: Some(true),
            wrapper: Some("gamemoderun".into()),
            wrapper_on: None,
            post_exit: None,
            post_exit_on: Some(true),
            window_size: Some(WindowSize {
                width: 1280,
                height: 720,
            }),
            window_size_on: Some(true),
            fullscreen: Some(true),
            while_playing: Some(WhilePlaying::Open),
            back_after_game: Some(false),
            backups_on_exit: Some(true),
            backups_kept: Some(50),
            discord_presence: Some(false),
            discord_shows_modpack: Some(false),
            discord_shows_server: Some(true),
            parallel_downloads: Some(32),
            start_page: Some(StartPage::Library),
            servers_shown: Some(false),
            saves_shown: Some(true),
            screenshots_shown: Some(false),
            schematics_shown: None,
            createrington_packs_shown: Some(false),
            curseforge_shown: Some(false),
            modrinth_shown: None,
            default_site: Some(ContentSite::Modrinth),
            update_releases: Some(ReleaseLevel::Release),
            content_updates_on_start: Some(true),
            launcher_updates: Some(LauncherUpdates::Automatic),
            release_notes_shown: Some(false),
            finished_notifications: Some(false),
            update_notifications: Some(false),
            crash_notifications: Some(false),
            failure_notifications: Some(false),
            desktop_notifications: Some(false),
            system_window_frame: Some(true),
            verbose_logging: Some(true),
            interface_scale: Some(126),
            reduce_motion: Some(ReduceMotion::Off),
            theme: Some(Theme::System),
        })
        .await
        .unwrap();

    assert_eq!(stored.theme, Theme::System);
    assert!(!stored.curseforge_shown && stored.modrinth_shown);
    assert_eq!(stored.default_site, ContentSite::Modrinth);
    assert_eq!(stored.update_releases, ReleaseLevel::Release);
    assert!(stored.content_updates_on_start);
    assert_eq!(game.release_level().await, ReleaseLevel::Release);
    assert_eq!(stored.launcher_updates, LauncherUpdates::Automatic);
    assert_eq!(game.launcher_updates().await, LauncherUpdates::Automatic);
    let notifications = game.notifications().await;
    assert!(
        !notifications.finished
            && !notifications.updates
            && !notifications.crashes
            && !notifications.failures
            && !notifications.desktop
    );
    assert_eq!(
        stored.window_size,
        Some(WindowSize {
            width: 1280,
            height: 720
        })
    );
    assert!(stored.window_size_on && stored.fullscreen);
    assert_eq!(stored.while_playing, WhilePlaying::Open);
    assert!(!stored.back_after_game);
    assert!(stored.backups_on_exit);
    assert_eq!(stored.backups_kept.count, 20);
    assert_eq!(stored.jvm.extra_flags, "-XX:+UseZGC");
    assert!(!stored.jvm.extra_flags_on);
    assert_eq!(stored.jvm.environment, "A=1");
    assert!(stored.jvm.environment_on);
    assert_eq!(stored.hooks.pre_launch, "sync.exe pull \"$INST_DIR\"");
    assert!(stored.hooks.pre_launch_on);
    assert_eq!(stored.hooks.wrapper, "gamemoderun");
    assert!(!stored.hooks.wrapper_on);
    assert_eq!(stored.hooks.post_exit, "");
    assert!(stored.hooks.post_exit_on);
    assert_eq!(
        stored.jvm.java,
        JavaSetting::Launcher {
            java: None,
            problem: None
        }
    );
    assert!(!stored.discord_presence);
    assert!(!stored.discord_shows_modpack && stored.discord_shows_server);
    assert_eq!(stored.parallel_downloads.count, 32);
    assert_eq!(stored.start_page, StartPage::Library);
    assert!(!stored.servers_shown && stored.saves_shown && !stored.screenshots_shown);
    assert!(stored.schematics_shown);
    assert_eq!(stored.interface_scale.percent, 130);
    assert_eq!(stored.reduce_motion, ReduceMotion::Off);
    assert_eq!(game.launcher_settings().await, stored);
    assert_eq!(game.interface_scale().await.percent(), 130);
    assert!(game.opening().await.library);
    let written: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&settings_file).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({
            "format": 1,
            "extraJvmFlags": "-XX:+UseZGC",
            "environment": "A=1",
            "environmentOn": true,
            "preLaunch": "sync.exe pull \"$INST_DIR\"",
            "preLaunchOn": true,
            "wrapper": "gamemoderun",
            "postExitOn": true,
            "windowSize": { "width": 1280, "height": 720 },
            "windowSizeOn": true,
            "fullscreen": true,
            "whilePlaying": "open",
            "backAfterGame": false,
            "backupsOnExit": true,
            "backupsKept": 20,
            "discordPresence": false,
            "discordShowsModpack": false,
            "discordShowsServer": true,
            "parallelDownloads": 32,
            "startPage": "library",
            "serversShown": false,
            "screenshotsShown": false,
            "createringtonPacksShown": false,
            "curseforgeShown": false,
            "defaultSite": "modrinth",
            "updateReleases": "release",
            "contentUpdatesOnStart": true,
            "launcherUpdates": "automatic",
            "releaseNotesShown": false,
            "finishedNotifications": false,
            "updateNotifications": false,
            "crashNotifications": false,
            "failureNotifications": false,
            "desktopNotifications": false,
            "systemWindowFrame": true,
            "verboseLogging": true,
            "interfaceScale": 130,
            "reduceMotion": "off",
            "theme": "system"
        })
    );
    let refused = game_in(&dir)
        .save_launcher_settings(LauncherChange {
            modrinth_shown: Some(false),
            ..LauncherChange::default()
        })
        .await
        .unwrap_err();
    assert_eq!(refused.kind(), GameFailureKind::SitesHidden);
    assert!(game.launcher_settings().await.modrinth_shown);

    game_in(&dir)
        .save_launcher_settings(LauncherChange {
            memory_mb: None,
            java: Some(JavaChoice::Launcher),
            extra_flags: Some(String::new()),
            extra_flags_on: Some(false),
            environment: Some(String::new()),
            environment_on: Some(false),
            pre_launch: Some(String::new()),
            pre_launch_on: Some(false),
            wrapper: Some(String::new()),
            wrapper_on: Some(false),
            post_exit: Some(String::new()),
            post_exit_on: Some(false),
            window_size: None,
            window_size_on: Some(false),
            fullscreen: Some(false),
            while_playing: Some(WhilePlaying::Minimised),
            back_after_game: Some(true),
            backups_on_exit: Some(false),
            backups_kept: Some(5),
            discord_presence: Some(true),
            discord_shows_modpack: Some(true),
            discord_shows_server: Some(false),
            parallel_downloads: Some(16),
            start_page: Some(StartPage::LastOpened),
            servers_shown: Some(true),
            saves_shown: None,
            screenshots_shown: Some(true),
            schematics_shown: Some(true),
            createrington_packs_shown: Some(true),
            curseforge_shown: Some(true),
            modrinth_shown: Some(true),
            default_site: Some(ContentSite::Curseforge),
            update_releases: Some(ReleaseLevel::Alpha),
            content_updates_on_start: Some(false),
            launcher_updates: Some(LauncherUpdates::Ask),
            release_notes_shown: Some(true),
            finished_notifications: Some(true),
            update_notifications: Some(true),
            crash_notifications: Some(true),
            failure_notifications: Some(true),
            desktop_notifications: Some(true),
            system_window_frame: Some(false),
            verbose_logging: Some(false),
            interface_scale: Some(100),
            reduce_motion: Some(ReduceMotion::System),
            theme: Some(Theme::Dark),
        })
        .await
        .unwrap();
    assert_eq!(
        std::fs::read_to_string(&settings_file).unwrap(),
        "{\n  \"format\": 1,\n  \"windowSize\": {\n    \"width\": 1280,\n    \"height\": 720\n  }\n}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn an_instance_takes_the_launchers_window_unless_it_has_its_own() {
    let dir = scratch_dir("save-options-window");
    let game = game_in(&dir);
    let instance = instance_in(&dir).await;
    let instance_file = instance.folder().join("launcher.json");
    let size = WindowSize {
        width: 1280,
        height: 720,
    };
    game.save_launcher_settings(LauncherChange {
        window_size: Some(size),
        fullscreen: Some(true),
        ..LauncherChange::default()
    })
    .await
    .unwrap();

    let off = game.options(&instance, NO_CONTEXT).await.window;
    assert_eq!(off.launcher_size, None);
    assert!(off.launcher_fullscreen);
    assert_eq!(off.size, None);
    assert_eq!(off.fullscreen, None);

    game.save_launcher_settings(LauncherChange {
        window_size_on: Some(true),
        ..LauncherChange::default()
    })
    .await
    .unwrap();
    let on = game.options(&instance, NO_CONTEXT).await.window;
    assert_eq!(on.launcher_size, Some(size));

    let own = game
        .save_options(
            &instance,
            NO_CONTEXT,
            OptionsChange {
                window_size: Some(WindowSizeChoice::Custom {
                    width: 1920,
                    height: 1080,
                }),
                fullscreen: Some(SwitchChoice::Custom { on: false }),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap()
        .window;
    assert_eq!(
        own.size,
        Some(WindowSize {
            width: 1920,
            height: 1080
        })
    );
    assert_eq!(own.fullscreen, Some(false));
    assert_eq!(
        std::fs::read_to_string(&instance_file).unwrap(),
        "{\n  \"format\": 1,\n  \"windowSize\": {\n    \"width\": 1920,\n    \"height\": 1080\n  },\n  \"fullscreen\": false\n}"
    );

    let refused = game
        .save_options(
            &instance,
            NO_CONTEXT,
            OptionsChange {
                content_management: Some(true),
                window_size: Some(WindowSizeChoice::Custom {
                    width: 100,
                    height: 100,
                }),
                ..OptionsChange::default()
            },
        )
        .await;
    assert!(
        matches!(refused, Err(GameError::WindowSize(_))),
        "{refused:?}"
    );
    assert!(!game.options(&instance, NO_CONTEXT).await.content_management);

    let back = game
        .save_options(
            &instance,
            NO_CONTEXT,
            OptionsChange {
                window_size: Some(WindowSizeChoice::Launcher),
                fullscreen: Some(SwitchChoice::Launcher),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap()
        .window;
    assert_eq!(back.size, None);
    assert_eq!(back.fullscreen, None);
    assert!(!instance_file.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_refused_launcher_change_stores_none_of_the_others() {
    let dir = scratch_dir("save-launcher-refused");
    let game = game_in(&dir);
    let settings_file = dir.join("settings.json");

    let flags = game
        .save_launcher_settings(LauncherChange {
            discord_presence: Some(false),
            extra_flags: Some("-Xmx4G".into()),
            ..LauncherChange::default()
        })
        .await;
    let environment = game
        .save_launcher_settings(LauncherChange {
            discord_presence: Some(false),
            environment: Some("not a pair".into()),
            ..LauncherChange::default()
        })
        .await;
    let java = game
        .save_launcher_settings(LauncherChange {
            discord_presence: Some(false),
            java: Some(JavaChoice::Own {
                path: dir.join("missing").join("javaw.exe"),
            }),
            ..LauncherChange::default()
        })
        .await;
    let size = game
        .save_launcher_settings(LauncherChange {
            discord_presence: Some(false),
            window_size: Some(WindowSize {
                width: 1280,
                height: 20000,
            }),
            ..LauncherChange::default()
        })
        .await;

    assert!(matches!(flags, Err(GameError::Flag(_))), "{flags:?}");
    assert!(
        matches!(environment, Err(GameError::Environment(_))),
        "{environment:?}"
    );
    assert!(matches!(java, Err(GameError::Java(_))), "{java:?}");
    assert!(matches!(size, Err(GameError::WindowSize(_))), "{size:?}");
    assert!(!settings_file.exists());
    assert!(game.launcher_settings().await.discord_presence);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn an_instance_takes_the_launchers_flags_unless_it_has_its_own_which_may_be_none() {
    let dir = scratch_dir("save-options-launcher-flags");
    let game = game_in(&dir);
    let instance = instance_in(&dir).await;
    let instance_file = instance.folder().join("launcher.json");
    game.save_launcher_settings(LauncherChange {
        extra_flags: Some("-XX:+UseZGC".into()),
        extra_flags_on: Some(true),
        environment: Some("A=1".into()),
        environment_on: Some(true),
        ..LauncherChange::default()
    })
    .await
    .unwrap();

    let untouched = game.options(&instance, NO_CONTEXT).await.jvm;
    assert_eq!(untouched.launcher_flags, "-XX:+UseZGC");
    assert_eq!(untouched.launcher_environment, "A=1");
    assert!(!untouched.extra_flags_on && !untouched.environment_on);

    let own = game
        .save_options(
            &instance,
            NO_CONTEXT,
            OptionsChange {
                extra_flags: Some("-Dfoo=bar".into()),
                extra_flags_on: Some(true),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap()
        .jvm;
    assert!(own.extra_flags_on);
    assert_eq!(own.extra_flags, "-Dfoo=bar");
    assert_eq!(
        std::fs::read_to_string(&instance_file).unwrap(),
        "{\n  \"format\": 1,\n  \"extraJvmFlags\": \"-Dfoo=bar\"\n}"
    );

    let none = game
        .save_options(
            &instance,
            NO_CONTEXT,
            OptionsChange {
                extra_flags: Some(String::new()),
                environment_on: Some(true),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap()
        .jvm;
    assert!(none.extra_flags_on && none.environment_on);
    assert_eq!(none.extra_flags, "");
    assert_eq!(
        std::fs::read_to_string(&instance_file).unwrap(),
        "{\n  \"format\": 1,\n  \"extraJvmFlagsOn\": true,\n  \"environmentOn\": true\n}"
    );

    let back = game
        .save_options(
            &instance,
            NO_CONTEXT,
            OptionsChange {
                extra_flags_on: Some(false),
                environment_on: Some(false),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap()
        .jvm;
    assert!(!back.extra_flags_on && !back.environment_on);
    assert!(!instance_file.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_launcher_change_that_changes_nothing_writes_no_file() {
    let dir = scratch_dir("save-launcher-unchanged");
    let game = game_in(&dir);

    let stored = game
        .save_launcher_settings(LauncherChange {
            discord_presence: Some(true),
            ..LauncherChange::default()
        })
        .await
        .unwrap();

    assert!(stored.discord_presence);
    assert!(!dir.join("settings.json").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_reset_forgets_every_launcher_setting_and_leaves_an_instance_its_own() {
    let dir = scratch_dir("reset-launcher");
    let game = game_in(&dir);
    let instance = instance_in(&dir).await;
    let settings_file = dir.join("settings.json");
    game.save_launcher_settings(LauncherChange {
        discord_presence: Some(false),
        theme: Some(Theme::System),
        ..LauncherChange::default()
    })
    .await
    .unwrap();
    game.set_custom_memory(&instance, Some(2048)).await.unwrap();
    assert!(settings_file.is_file());

    let reset = game.reset_launcher_settings().await.unwrap();

    assert!(reset.discord_presence);
    assert_eq!(reset.theme, Theme::Dark);
    assert_eq!(game.launcher_settings().await, reset);
    assert!(!settings_file.exists());
    assert_eq!(game.memory(&instance).await.in_effect_mb(), 2048);
    assert!(game.reset_launcher_settings().await.is_ok());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn content_management_is_off_until_it_is_turned_on_and_stays_with_the_instance() {
    let dir = scratch_dir("save-content-management");
    let game = game_in(&dir);
    let instance = instance_in(&dir).await;
    let instance_file = instance.folder().join("launcher.json");
    assert!(!game.content_management(&instance).await);

    let saved = game
        .save_options(
            &instance,
            NO_CONTEXT,
            OptionsChange {
                content_management: Some(true),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap();

    assert!(saved.content_management);
    assert!(game.content_management(&instance).await);
    assert_eq!(
        std::fs::read_to_string(&instance_file).unwrap(),
        "{\n  \"format\": 1,\n  \"contentManagement\": true\n}"
    );
    assert!(
        !game
            .content_management(&other_instance_in(&dir).await)
            .await
    );

    game.save_options(
        &instance,
        NO_CONTEXT,
        OptionsChange {
            content_management: Some(false),
            ..OptionsChange::default()
        },
    )
    .await
    .unwrap();
    assert!(!instance_file.exists());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn every_option_is_stored_in_one_write() {
    let dir = scratch_dir("save-options-all");
    let game = game_in(&dir);
    let instance = instance_in(&dir).await;
    let min_mb = game.memory(&instance).await.min_mb;

    let saved = game
        .save_options(
            &instance,
            NO_CONTEXT,
            OptionsChange {
                content_management: Some(true),
                memory: Some(MemoryChoice::Custom { memory_mb: min_mb }),
                java: Some(JavaChoice::Launcher),
                extra_flags: Some("  -XX:+UseStringDeduplication ".into()),
                extra_flags_on: Some(false),
                environment: Some("MESA_GL_VERSION_OVERRIDE=4.5".into()),
                environment_on: Some(false),
                pre_launch: Some(" sync.exe pull ".into()),
                pre_launch_on: Some(true),
                wrapper: Some("gamemoderun".into()),
                wrapper_on: Some(false),
                post_exit: None,
                post_exit_on: Some(true),
                window_size: Some(WindowSizeChoice::Custom {
                    width: 1280,
                    height: 720,
                }),
                fullscreen: Some(SwitchChoice::Custom { on: true }),
                backups_on_exit: Some(SwitchChoice::Custom { on: true }),
                backups_kept: Some(BackupsKeptChoice::Custom { count: 0 }),
            },
        )
        .await
        .unwrap();

    assert_eq!(game.options(&instance, NO_CONTEXT).await, saved);
    assert_eq!(saved.backups.on, Some(true));
    assert_eq!(saved.backups.kept, Some(1));
    assert!(!saved.backups.launcher_on);
    assert_eq!(saved.backups.launcher_kept.count, 5);
    assert_eq!(saved.hooks.pre_launch, "sync.exe pull");
    assert!(saved.hooks.pre_launch_on);
    assert_eq!(saved.hooks.wrapper, "gamemoderun");
    assert!(!saved.hooks.wrapper_on);
    assert_eq!(saved.hooks.post_exit, "");
    assert!(saved.hooks.post_exit_on);
    assert_eq!(saved.hooks.launcher_pre_launch, "");
    assert_eq!(
        saved.window.size,
        Some(WindowSize {
            width: 1280,
            height: 720
        })
    );
    assert_eq!(saved.window.fullscreen, Some(true));
    assert!(saved.content_management);
    assert_eq!(saved.memory.custom_mb, Some(min_mb));
    assert_eq!(saved.jvm.extra_flags, "-XX:+UseStringDeduplication");
    assert!(!saved.jvm.extra_flags_on);
    assert_eq!(saved.jvm.environment, "MESA_GL_VERSION_OVERRIDE=4.5");
    assert!(!saved.jvm.environment_on);
    let written: serde_json::Value =
        serde_json::from_slice(&std::fs::read(instance.folder().join("launcher.json")).unwrap())
            .unwrap();
    assert_eq!(
        written,
        serde_json::json!({
            "format": 1,
            "customMemoryMb": min_mb,
            "contentManagement": true,
            "extraJvmFlags": "-XX:+UseStringDeduplication",
            "extraJvmFlagsOn": false,
            "environment": "MESA_GL_VERSION_OVERRIDE=4.5",
            "environmentOn": false,
            "preLaunch": "sync.exe pull",
            "wrapper": "gamemoderun",
            "wrapperOn": false,
            "postExitOn": true,
            "windowSize": { "width": 1280, "height": 720 },
            "fullscreen": true,
            "backupsOnExit": true,
            "backupsKept": 1
        })
    );

    let back = game
        .save_options(
            &instance,
            NO_CONTEXT,
            OptionsChange {
                memory: Some(MemoryChoice::Launcher),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap();
    assert_eq!(back.memory.custom_mb, None);
    assert!(back.content_management);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn a_refused_change_stores_none_of_the_others() {
    let dir = scratch_dir("save-options-refused");
    let game = game_in(&dir);
    let instance = instance_in(&dir).await;
    let instance_file = instance.folder().join("launcher.json");

    let flags = game
        .save_options(
            &instance,
            NO_CONTEXT,
            OptionsChange {
                content_management: Some(true),
                extra_flags: Some("-Xmx4G".into()),
                ..OptionsChange::default()
            },
        )
        .await;
    let environment = game
        .save_options(
            &instance,
            NO_CONTEXT,
            OptionsChange {
                content_management: Some(true),
                environment: Some("not a pair".into()),
                ..OptionsChange::default()
            },
        )
        .await;
    let java = game
        .save_options(
            &instance,
            NO_CONTEXT,
            OptionsChange {
                content_management: Some(true),
                java: Some(JavaChoice::Own {
                    path: dir.join("missing").join("javaw.exe"),
                }),
                ..OptionsChange::default()
            },
        )
        .await;

    assert!(matches!(flags, Err(GameError::Flag(_))), "{flags:?}");
    assert!(
        matches!(environment, Err(GameError::Environment(_))),
        "{environment:?}"
    );
    assert!(matches!(java, Err(GameError::Java(_))), "{java:?}");
    assert!(!instance_file.exists());
    assert!(!game.content_management(&instance).await);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn changes_read_what_the_window_sends() {
    let launcher: LauncherChange =
        serde_json::from_value(serde_json::json!({ "parallelDownloads": 8 })).unwrap();
    assert_eq!(
        launcher,
        LauncherChange {
            parallel_downloads: Some(8),
            ..LauncherChange::default()
        }
    );

    let options: OptionsChange = serde_json::from_value(serde_json::json!({
        "memory": { "kind": "custom", "memoryMb": 6144 },
        "java": { "kind": "own", "path": "C:\\Java\\bin\\javaw.exe" },
        "extraFlagsOn": false
    }))
    .unwrap();
    assert_eq!(
        options,
        OptionsChange {
            memory: Some(MemoryChoice::Custom { memory_mb: 6144 }),
            java: Some(JavaChoice::Own {
                path: PathBuf::from("C:\\Java\\bin\\javaw.exe")
            }),
            extra_flags_on: Some(false),
            ..OptionsChange::default()
        }
    );
    let launcher_java: OptionsChange =
        serde_json::from_value(serde_json::json!({ "java": { "kind": "launcher" } })).unwrap();
    assert_eq!(launcher_java.java, Some(JavaChoice::Launcher));
}
