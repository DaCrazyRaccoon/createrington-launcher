use launcher_api::ReleaseLevel;
use launcher_testing::Scratch;

use super::*;
use crate::{
    game_window::WhilePlaying,
    hooks::Hook,
    notices::{LauncherUpdates, Notice},
    preferences::{ReduceMotion, StartPage, Theme},
    sources::ContentSite,
    texts::Text,
};

#[test]
fn a_bug_report_names_only_whether_typed_text_is_set() {
    let stored = serde_json::json!({
        "format": 1,
        "javaPath": "C:\\Java\\bin\\javaw.exe",
        "extraJvmFlags": "-Dapi.key=secret",
        "environment": "GITHUB_TOKEN=ghp_secret\nOPENAI_API_KEY=sk-secret",
        "preLaunch": "curl -H 'Authorization: Bearer secret' https://example.com",
        "wrapper": "  ",
        "theme": "light"
    });

    let shown: Value = serde_json::from_str(&redacted(&stored.to_string()).unwrap()).unwrap();

    assert_eq!(
        shown,
        serde_json::json!({
            "format": 1,
            "javaPath": "C:\\Java\\bin\\javaw.exe",
            "extraJvmFlags": "set",
            "environment": "set",
            "preLaunch": "set",
            "wrapper": "empty",
            "theme": "light"
        })
    );
    assert_eq!(redacted("not json"), None);
    assert_eq!(redacted("[1, 2]"), None);
}

#[tokio::test]
async fn saved_settings_are_loaded_again() {
    let dir = Scratch::new("settings");
    let path = dir.join("instance").join("launcher.json");
    assert_eq!(
        load::<InstanceSettings>(&path).await,
        InstanceSettings::default()
    );

    let chosen = InstanceSettings {
        custom_memory_mb: Some(6144),
        ..InstanceSettings::default()
    };
    save(&path, &chosen).await.unwrap();

    assert_eq!(load::<InstanceSettings>(&path).await, chosen);
    assert!(!launcher_core::files::part_of(&path).exists());
}

#[tokio::test]
async fn last_view_is_stored_and_one_this_launcher_cannot_read_is_the_library() {
    let dir = Scratch::new("settings-view");
    let path = dir.join("settings.json");
    let opened = LauncherSettings {
        last_view: LastView::Instance {
            id: "a1b2".parse().unwrap(),
        },
        ..LauncherSettings::default()
    };
    save(&path, &opened).await.unwrap();

    let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        written["lastView"],
        serde_json::json!({ "kind": "instance", "id": "a1b2" })
    );
    assert_eq!(load::<LauncherSettings>(&path).await, opened);

    std::fs::write(
        &path,
        br#"{"memoryMb":4096,"lastView":{"kind":"featured"}}"#,
    )
    .unwrap();
    let read: LauncherSettings = load(&path).await;
    assert_eq!(read.memory_mb, Some(4096));
    assert_eq!(read.last_view, LastView::Library);
}

#[tokio::test]
async fn parallel_downloads_are_stored_unless_the_default_and_read_within_the_range() {
    let dir = Scratch::new("settings-parallel");
    let path = dir.join("settings.json");
    let chosen = LauncherSettings {
        parallel_downloads: ParallelDownloads::nearest(32),
        ..LauncherSettings::default()
    };
    save(&path, &chosen).await.unwrap();

    let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(written["parallelDownloads"], serde_json::json!(32));
    assert_eq!(load::<LauncherSettings>(&path).await, chosen);

    save(&path, &LauncherSettings::default()).await.unwrap();
    let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(written.get("parallelDownloads"), None);
    let read: LauncherSettings = load(&path).await;
    assert_eq!(read.parallel_downloads.count(), 16);

    for (stored, count) in [("0", 1), ("999", 64), ("-5", 1), ("\"many\"", 16)] {
        std::fs::write(&path, format!(r#"{{"parallelDownloads":{stored}}}"#)).unwrap();
        let read: LauncherSettings = load(&path).await;
        assert_eq!(read.parallel_downloads.count(), count, "stored {stored}");
    }
}

#[tokio::test]
async fn preferences_are_stored_unless_the_default_and_unknown_ones_read_as_the_default() {
    let dir = Scratch::new("settings-preferences");
    let path = dir.join("settings.json");
    let chosen = LauncherSettings {
        interface_scale: InterfaceScale::nearest(120.0),
        preferences: Preferences {
            start_page: StartPage::Library,
            servers_shown: false,
            schematics_shown: false,
            createrington_packs_shown: false,
            curseforge_shown: false,
            default_site: ContentSite::Modrinth,
            update_releases: ReleaseLevel::Beta,
            content_updates_on_start: true,
            launcher_updates: LauncherUpdates::Automatic,
            release_notes_shown: false,
            update_notifications: false,
            desktop_notifications: false,
            system_window_frame: true,
            verbose_logging: true,
            reduce_motion: ReduceMotion::On,
            theme: Theme::Light,
            ..Preferences::default()
        },
        ..LauncherSettings::default()
    };
    save(&path, &chosen).await.unwrap();

    let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({
            "format": 1,
            "startPage": "library",
            "serversShown": false,
            "schematicsShown": false,
            "createringtonPacksShown": false,
            "curseforgeShown": false,
            "defaultSite": "modrinth",
            "updateReleases": "beta",
            "contentUpdatesOnStart": true,
            "launcherUpdates": "automatic",
            "releaseNotesShown": false,
            "updateNotifications": false,
            "desktopNotifications": false,
            "systemWindowFrame": true,
            "verboseLogging": true,
            "interfaceScale": 120,
            "reduceMotion": "on",
            "theme": "light"
        })
    );
    assert_eq!(load::<LauncherSettings>(&path).await, chosen);

    std::fs::write(
        &path,
        br#"{"memoryMb":4096,"startPage":"servers","interfaceScale":137,"reduceMotion":2,"theme":"sepia","defaultSite":"createrington","updateReleases":"nightly","launcherUpdates":"silent"}"#,
    )
    .unwrap();
    let read: LauncherSettings = load(&path).await;
    assert_eq!(read.memory_mb, Some(4096));
    assert_eq!(read.interface_scale.percent(), 140);
    let chosen = read.preferences;
    assert_eq!(chosen.start_page, StartPage::LastOpened);
    assert_eq!(chosen.reduce_motion, ReduceMotion::System);
    assert_eq!(chosen.theme, Theme::Dark);
    assert_eq!(chosen.default_site, ContentSite::Curseforge);
    assert_eq!(chosen.update_releases, ReleaseLevel::Alpha);
    assert_eq!(chosen.launcher_updates, LauncherUpdates::Ask);
}

#[tokio::test]
async fn unreadable_settings_fall_back_to_the_defaults() {
    let dir = Scratch::new("settings-broken");
    let path = dir.join("settings.json");

    std::fs::write(&path, b"{\"memoryMb\":").unwrap();
    assert_eq!(
        load::<LauncherSettings>(&path).await,
        LauncherSettings::default()
    );
}

#[tokio::test]
async fn a_file_without_valid_settings_is_set_aside_at_start_and_an_older_one_replaced() {
    let dir = Scratch::new("settings-at-start");
    let path = dir.join("settings.json");
    let kept = dir.join("settings.json.broken");

    let (read, set_aside) = load_at_start::<LauncherSettings>(&path).await;
    assert_eq!(read, LauncherSettings::default());
    assert_eq!(set_aside, None);

    std::fs::write(&path, br#"{"memoryMb":4096}"#).unwrap();
    let (read, set_aside) = load_at_start::<LauncherSettings>(&path).await;
    assert_eq!(read.memory_mb, Some(4096));
    assert_eq!(set_aside, None);

    std::fs::write(&kept, b"an older broken file").unwrap();
    std::fs::write(&path, b"{\"memoryMb\": 4096,}").unwrap();
    let (read, set_aside) = load_at_start::<LauncherSettings>(&path).await;
    assert_eq!(read, LauncherSettings::default());
    assert_eq!(set_aside.as_deref(), Some(kept.as_path()));
    assert!(!path.exists());
    assert_eq!(std::fs::read(&kept).unwrap(), b"{\"memoryMb\": 4096,}");

    let unreadable = dir.join("unreadable.json");
    std::fs::create_dir_all(&unreadable).unwrap();
    let (read, set_aside) = load_at_start::<LauncherSettings>(&unreadable).await;
    assert_eq!(read, LauncherSettings::default());
    assert_eq!(set_aside, None);
    assert!(unreadable.is_dir());
}

#[tokio::test]
async fn a_change_starts_from_the_defaults_without_a_valid_file_and_refuses_one_it_cannot_read() {
    let dir = Scratch::new("settings-to-change");
    let path = dir.join("settings.json");
    let read: LauncherSettings = load_to_change(&path).await.unwrap();
    assert_eq!(read, LauncherSettings::default());

    std::fs::write(&path, b"{\"memoryMb\":").unwrap();
    let read: LauncherSettings = load_to_change(&path).await.unwrap();
    assert_eq!(read, LauncherSettings::default());
    assert!(!path.exists());
    assert_eq!(
        std::fs::read(dir.join("settings.json.broken")).unwrap(),
        b"{\"memoryMb\":"
    );

    std::fs::write(&path, br#"{"memoryMb":4096}"#).unwrap();
    let read: LauncherSettings = load_to_change(&path).await.unwrap();
    assert_eq!(read.memory_mb, Some(4096));

    let unreadable = dir.join("unreadable.json");
    std::fs::create_dir_all(&unreadable).unwrap();
    let refused = load_to_change::<LauncherSettings>(&unreadable).await;
    assert!(refused.is_err());
    assert!(load_readable::<LauncherSettings>(&unreadable)
        .await
        .is_none());
    assert_eq!(
        load::<LauncherSettings>(&unreadable).await,
        LauncherSettings::default()
    );
}

#[tokio::test]
async fn settings_of_a_newer_launcher_are_kept_when_the_file_is_written_again() {
    let dir = Scratch::new("settings-newer");
    let path = dir.join("settings.json");
    std::fs::write(
        &path,
        br#"{"format":2,"memoryMb":4096,"gameWindow":{"width":1280},"closeWhilePlaying":true}"#,
    )
    .unwrap();

    let mut newer: LauncherSettings = load(&path).await;
    assert_eq!(newer.memory_mb, Some(4096));
    newer.memory_mb = Some(6144);
    save(&path, &newer).await.unwrap();

    let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({
            "format": 2,
            "memoryMb": 6144,
            "gameWindow": { "width": 1280 },
            "closeWhilePlaying": true
        })
    );
}

#[tokio::test]
async fn settings_with_a_lower_number_are_written_with_the_number_of_this_launcher() {
    let dir = Scratch::new("settings-lower");
    let launcher = dir.join("settings.json");
    let instance = dir.join("launcher.json");
    std::fs::write(&launcher, br#"{"format":0,"memoryMb":4096}"#).unwrap();
    std::fs::write(&instance, br#"{"format":0,"customMemoryMb":6144}"#).unwrap();

    let read: LauncherSettings = load(&launcher).await;
    save(&launcher, &read).await.unwrap();
    let read: InstanceSettings = load(&instance).await;
    save(&instance, &read).await.unwrap();

    assert_eq!(
        std::fs::read_to_string(&launcher).unwrap(),
        "{\n  \"format\": 1,\n  \"memoryMb\": 4096\n}"
    );
    assert_eq!(
        std::fs::read_to_string(&instance).unwrap(),
        "{\n  \"format\": 1,\n  \"customMemoryMb\": 6144\n}"
    );
}

#[tokio::test]
async fn file_that_could_not_replace_the_settings_is_not_left_behind() {
    let dir = Scratch::new("settings-blocked");
    let path = dir.join("settings.json");
    std::fs::create_dir_all(&path).unwrap();

    let saved = save(&path, &LauncherSettings::default()).await;

    assert!(saved.is_err());
    assert!(!launcher_core::files::part_of(&path).exists());
}

#[tokio::test]
async fn memory_an_instance_held_before_the_launcher_had_settings_is_kept_and_is_no_setting() {
    let dir = Scratch::new("settings-older");
    let path = dir.join("launcher.json");
    std::fs::write(&path, br#"{"memoryMb":6144}"#).unwrap();

    let older: InstanceSettings = load(&path).await;
    assert_eq!(older.format, 1);
    assert_eq!(older.custom_memory_mb, None);

    save(&path, &older).await.unwrap();
    let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(written, serde_json::json!({"format": 1, "memoryMb": 6144}));
}

#[tokio::test]
async fn jvm_settings_are_stored_unless_the_default_and_unknown_ones_read_as_the_default() {
    let dir = Scratch::new("settings-jvm");
    let path = dir.join("launcher.json");
    let chosen = InstanceSettings {
        java_path: Some(PathBuf::from("C:\\Java\\bin\\javaw.exe")),
        texts: Texts {
            extra_jvm_flags: "-XX:+UseStringDeduplication".into(),
            extra_jvm_flags_on: Some(false),
            environment: "MESA_GL_VERSION_OVERRIDE=4.5".into(),
            environment_on: Some(false),
            ..Texts::default()
        },
        ..InstanceSettings::default()
    };
    save(&path, &chosen).await.unwrap();
    let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({
            "format": 1,
            "javaPath": "C:\\Java\\bin\\javaw.exe",
            "extraJvmFlags": "-XX:+UseStringDeduplication",
            "extraJvmFlagsOn": false,
            "environment": "MESA_GL_VERSION_OVERRIDE=4.5",
            "environmentOn": false
        })
    );
    assert_eq!(load::<InstanceSettings>(&path).await, chosen);

    save(&path, &InstanceSettings::default()).await.unwrap();
    assert_eq!(
        std::fs::read_to_string(&path).unwrap(),
        "{\n  \"format\": 1\n}"
    );

    std::fs::write(
        &path,
        br#"{"garbageCollector":"zgc","customMemoryMb":6144}"#,
    )
    .unwrap();
    let read: InstanceSettings = load(&path).await;
    assert_eq!(read.unknown["garbageCollector"], "zgc");
    assert_eq!(read.unknown.len(), 1);
    assert_eq!(read.texts.extra_jvm_flags_on, None);
    assert_eq!(read.texts.in_use(Text::Flags), None);
    assert_eq!(read.texts.in_use(Text::Environment), None);
    assert_eq!(read.custom_memory_mb, Some(6144));
}

#[tokio::test]
async fn launcher_jvm_settings_are_stored_unless_the_default() {
    let dir = Scratch::new("settings-launcher-jvm");
    let path = dir.join("settings.json");
    let chosen = LauncherSettings {
        java_path: Some(PathBuf::from("C:\\Java\\bin\\javaw.exe")),
        texts: Texts {
            extra_jvm_flags: "-XX:+UseZGC".into(),
            environment: "A=1".into(),
            environment_on: true,
            ..Texts::default()
        },
        ..LauncherSettings::default()
    };
    save(&path, &chosen).await.unwrap();
    let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({
            "format": 1,
            "javaPath": "C:\\Java\\bin\\javaw.exe",
            "extraJvmFlags": "-XX:+UseZGC",
            "environment": "A=1",
            "environmentOn": true
        })
    );
    assert_eq!(load::<LauncherSettings>(&path).await, chosen);
}

#[tokio::test]
async fn game_window_settings_are_stored_unless_the_default_and_a_size_out_of_range_is_dropped() {
    let dir = Scratch::new("settings-game-window");
    let launcher = dir.join("settings.json");
    let instance = dir.join("launcher.json");
    let size = WindowSize {
        width: 1280,
        height: 720,
    };
    let chosen = LauncherSettings {
        window_size: Some(size),
        window_size_on: true,
        preferences: Preferences {
            fullscreen: true,
            while_playing: WhilePlaying::Closed,
            back_after_game: false,
            ..Preferences::default()
        },
        ..LauncherSettings::default()
    };
    save(&launcher, &chosen).await.unwrap();
    let written: Value = serde_json::from_slice(&std::fs::read(&launcher).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({
            "format": 1,
            "windowSize": { "width": 1280, "height": 720 },
            "windowSizeOn": true,
            "fullscreen": true,
            "whilePlaying": "closed",
            "backAfterGame": false
        })
    );
    assert_eq!(load::<LauncherSettings>(&launcher).await, chosen);

    let own = InstanceSettings {
        window_size: Some(size),
        fullscreen: Some(false),
        ..InstanceSettings::default()
    };
    save(&instance, &own).await.unwrap();
    let written: Value = serde_json::from_slice(&std::fs::read(&instance).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({
            "format": 1,
            "windowSize": { "width": 1280, "height": 720 },
            "fullscreen": false
        })
    );
    assert_eq!(load::<InstanceSettings>(&instance).await, own);

    std::fs::write(
        &launcher,
        br#"{"windowSize":{"width":40,"height":720},"windowSizeOn":true,"whilePlaying":"gone"}"#,
    )
    .unwrap();
    let read: LauncherSettings = load(&launcher).await;
    assert_eq!(read.window_size, None);
    assert!(read.window_size_on);
    assert_eq!(read.preferences.while_playing, WhilePlaying::Minimised);
    assert!(read.preferences.back_after_game);
    std::fs::write(&instance, br#"{"windowSize":"big","fullscreen":true}"#).unwrap();
    let read: InstanceSettings = load(&instance).await;
    assert_eq!(read.window_size, None);
    assert_eq!(read.fullscreen, Some(true));
}

#[tokio::test]
async fn backup_settings_are_stored_unless_the_default_and_a_count_is_read_within_the_range() {
    let dir = Scratch::new("settings-backups");
    let launcher = dir.join("settings.json");
    let instance = dir.join("launcher.json");
    let chosen = LauncherSettings {
        backups_kept: BackupsKept::nearest(3),
        preferences: Preferences {
            backups_on_exit: true,
            ..Preferences::default()
        },
        ..LauncherSettings::default()
    };
    save(&launcher, &chosen).await.unwrap();
    let written: Value = serde_json::from_slice(&std::fs::read(&launcher).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({
            "format": 1,
            "backupsOnExit": true,
            "backupsKept": 3
        })
    );
    assert_eq!(load::<LauncherSettings>(&launcher).await, chosen);

    let own = InstanceSettings {
        backups_on_exit: Some(false),
        backups_kept: Some(BackupsKept::nearest(8)),
        ..InstanceSettings::default()
    };
    save(&instance, &own).await.unwrap();
    let written: Value = serde_json::from_slice(&std::fs::read(&instance).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({
            "format": 1,
            "backupsOnExit": false,
            "backupsKept": 8
        })
    );
    assert_eq!(load::<InstanceSettings>(&instance).await, own);

    std::fs::write(&launcher, br#"{"backupsOnExit":true,"backupsKept":999}"#).unwrap();
    let read: LauncherSettings = load(&launcher).await;
    assert!(read.preferences.backups_on_exit);
    assert_eq!(read.backups_kept.count(), 20);
    std::fs::write(&launcher, br#"{"backupsKept":"many"}"#).unwrap();
    let read: LauncherSettings = load(&launcher).await;
    assert_eq!(read.backups_kept.count(), 5);
    std::fs::write(&instance, br#"{"backupsKept":"many","backupsOnExit":true}"#).unwrap();
    let read: InstanceSettings = load(&instance).await;
    assert_eq!(read.backups_kept, None);
    assert_eq!(read.backups_on_exit, Some(true));
    std::fs::write(&instance, br#"{"backupsKept":0}"#).unwrap();
    let read: InstanceSettings = load(&instance).await;
    assert_eq!(read.backups_kept, Some(BackupsKept::nearest(1)));
}

#[tokio::test]
async fn removing_a_file_that_is_not_there_is_fine() {
    let dir = Scratch::new("settings-remove");
    let path = dir.join("launcher.json");

    remove(&path).await.unwrap();
    std::fs::write(&path, b"{}").unwrap();
    remove(&path).await.unwrap();

    assert!(!path.exists());
}

#[tokio::test]
async fn every_launcher_setting_is_read_from_its_name_and_written_back_under_it() {
    let dir = Scratch::new("settings-every-name");
    let path = dir.join("settings.json");
    let stored: Value = serde_json::from_str(
        r#"{
        "format": 1,
        "memoryMb": 6144,
        "javaPath": "C:\\Java\\bin\\javaw.exe",
        "extraJvmFlags": "-XX:+UseZGC",
        "extraJvmFlagsOn": true,
        "environment": "A=1",
        "environmentOn": true,
        "preLaunch": "sync.exe pull",
        "preLaunchOn": true,
        "wrapper": "gamemoderun",
        "wrapperOn": true,
        "postExit": "sync.exe push",
        "postExitOn": true,
        "windowSize": { "width": 1280, "height": 720 },
        "windowSizeOn": true,
        "fullscreen": true,
        "whilePlaying": "closed",
        "backAfterGame": false,
        "backupsOnExit": true,
        "backupsKept": 3,
        "discordPresence": false,
        "discordShowsModpack": false,
        "discordShowsServer": true,
        "parallelDownloads": 32,
        "lastView": { "kind": "instance", "id": "a1b2" },
        "startPage": "library",
        "serversShown": false,
        "savesShown": false,
        "screenshotsShown": false,
        "schematicsShown": false,
        "createringtonPacksShown": false,
        "curseforgeShown": false,
        "modrinthShown": false,
        "defaultSite": "modrinth",
        "updateReleases": "beta",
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
        "interfaceScale": 120,
        "reduceMotion": "on",
        "theme": "light",
        "ofANewerLauncher": [1, 2]
    }"#,
    )
    .unwrap();
    std::fs::write(&path, stored.to_string()).unwrap();

    let read: LauncherSettings = load(&path).await;
    save(&path, &read).await.unwrap();

    let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(written, stored);
    assert_eq!(read.unknown.len(), 1);
    assert_eq!(
        read.texts.in_use(Text::Hook(Hook::PostExit)),
        Some("sync.exe push")
    );
    assert_eq!(read.preferences.theme, Theme::Light);
    assert!(!read.preferences.modrinth_shown && read.preferences.verbose_logging);
    assert!(!read.notifications().wants(Notice::Crash));
}

#[tokio::test]
async fn every_instance_setting_is_read_from_its_name_and_written_back_under_it() {
    let dir = Scratch::new("settings-every-own-name");
    let path = dir.join("launcher.json");
    let stored = serde_json::json!({
        "format": 1,
        "customMemoryMb": 6144,
        "contentManagement": true,
        "lastPlayedAt": 1_700_000_000,
        "playedSeconds": 90,
        "javaPath": "C:\\Java\\bin\\javaw.exe",
        "extraJvmFlags": "-XX:+UseZGC",
        "extraJvmFlagsOn": false,
        "environment": "A=1",
        "environmentOn": false,
        "preLaunch": "sync.exe pull",
        "preLaunchOn": false,
        "wrapper": "gamemoderun",
        "wrapperOn": false,
        "postExitOn": true,
        "windowSize": { "width": 1280, "height": 720 },
        "fullscreen": false,
        "backupsOnExit": false,
        "backupsKept": 8,
        "ofANewerLauncher": "kept"
    });
    std::fs::write(&path, stored.to_string()).unwrap();

    let read: InstanceSettings = load(&path).await;
    save(&path, &read).await.unwrap();

    let written: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    assert_eq!(written, stored);
    assert_eq!(read.unknown.len(), 1);
    assert_eq!(read.texts.in_use(Text::Hook(Hook::PostExit)), Some(""));
    assert_eq!(read.texts.in_use(Text::Hook(Hook::Wrapper)), None);
    assert_eq!(read.fullscreen, Some(false));
}

#[test]
fn a_setting_at_its_default_is_left_out_of_the_file() {
    assert!(is_default(&None::<u64>));
    assert!(is_default(&String::new()));
    assert!(is_default(&BackupsKept::nearest(5)));
    assert!(is_default(&LastView::Library));
    assert!(!is_default(&Some(false)));
    assert!(!is_default(&InterfaceScale::nearest(120.0)));
    assert_eq!(
        serde_json::to_value(LauncherSettings::default()).unwrap(),
        serde_json::json!({})
    );
}
