use launcher_testing::Scratch;

use super::*;
use crate::{
    changes::{LauncherChange, OptionsChange},
    jvm_settings::JvmContext,
    preferences::PreferencesChange,
    testing::{has_part_files, instance_in, other_instance_in, settings_in},
};

const NO_CONTEXT: JvmContext<'static> = JvmContext {
    profile: None,
    others: &[],
};

async fn set_launcher_memory(settings: &Settings, memory_mb: u64) -> Result<(), SettingsError> {
    settings
        .save_launcher_settings(LauncherChange {
            memory_mb: Some(memory_mb),
            ..LauncherChange::default()
        })
        .await
        .map(|_| ())
}

#[tokio::test]
async fn the_report_says_whether_no_settings_were_saved_or_they_are_not_valid() {
    let dir = Scratch::new("diagnostics-settings");
    let settings = settings_in(&dir);
    let path = dir.join("settings.json");

    let missing = settings.shown_in_report().await;
    std::fs::write(&path, r#"{"environment": "TOKEN=secret"}"#).unwrap();
    let saved = settings.shown_in_report().await;
    std::fs::write(&path, "not json").unwrap();
    let broken = settings.shown_in_report().await;

    assert_eq!(missing.as_deref(), Some(NO_SETTINGS));
    let saved: serde_json::Value = serde_json::from_str(&saved.unwrap()).unwrap();
    assert_eq!(saved, serde_json::json!({"environment": "set"}));
    assert_eq!(broken.as_deref(), Some(NOT_SETTINGS));
}

#[tokio::test]
async fn instance_keeps_its_own_memory_until_it_is_taken_away() {
    let dir = Scratch::new("play-memory-custom");
    let settings = settings_in(&dir);
    let instance = instance_in(&dir).await;
    let launcher_mb = settings.memory(&instance).await.min_mb;
    set_launcher_memory(&settings, launcher_mb).await.unwrap();
    let instance_file = instance.folder().join("launcher.json");

    let custom = settings
        .set_custom_memory(&instance, Some(launcher_mb + 1024))
        .await
        .unwrap();
    assert_eq!(custom.custom_mb, Some(launcher_mb + 1024));
    assert_eq!(custom.in_effect_mb(), launcher_mb + 1024);
    assert_eq!(custom.launcher_mb, launcher_mb);
    assert_eq!(settings.memory(&instance).await, custom);
    assert!(instance_file.is_file());
    let other = other_instance_in(&dir).await;
    assert_eq!(settings.memory(&other).await.custom_mb, None);
    assert_eq!(settings.memory(&other).await.in_effect_mb(), launcher_mb);

    let back = settings.set_custom_memory(&instance, None).await.unwrap();
    assert_eq!(back.custom_mb, None);
    assert_eq!(back.in_effect_mb(), launcher_mb);
    assert_eq!(settings.memory(&instance).await, back);
    assert!(!instance_file.exists());
}

#[tokio::test]
async fn storing_what_is_already_stored_writes_no_file() {
    let dir = Scratch::new("play-memory-unchanged");
    let settings = settings_in(&dir);
    let instance = instance_in(&dir).await;

    settings.set_custom_memory(&instance, None).await.unwrap();
    assert!(!instance.folder().join("launcher.json").exists());

    let stored = settings.memory(&instance).await.min_mb;
    set_launcher_memory(&settings, stored).await.unwrap();
    std::fs::write(
        dir.join("settings.json"),
        format!(r#"{{"memoryMb":{stored},"somethingNewer":true}}"#),
    )
    .unwrap();
    set_launcher_memory(&settings, stored).await.unwrap();

    let untouched = std::fs::read_to_string(dir.join("settings.json")).unwrap();
    assert!(untouched.contains("somethingNewer"));
}

#[tokio::test]
async fn settings_this_launcher_does_not_know_keep_the_instance_file() {
    let dir = Scratch::new("play-memory-newer-instance");
    let settings = settings_in(&dir);
    let instance = instance_in(&dir).await;
    let instance_file = instance.folder().join("launcher.json");
    std::fs::write(
        &instance_file,
        br#"{"format":2,"customMemoryMb":3072,"gameWindow":"fullscreen"}"#,
    )
    .unwrap();

    let back = settings.set_custom_memory(&instance, None).await.unwrap();

    assert_eq!(back.custom_mb, None);
    assert_eq!(
        std::fs::read_to_string(&instance_file).unwrap(),
        "{\n  \"format\": 2,\n  \"gameWindow\": \"fullscreen\"\n}"
    );
}

#[tokio::test]
async fn memory_an_instance_held_before_the_launcher_had_settings_is_not_applied_and_stays_in_its_file(
) {
    let dir = Scratch::new("settings-older-memory");
    let settings = settings_in(&dir);
    let instance = instance_in(&dir).await;
    let instance_file = instance.folder().join("launcher.json");
    let launcher_file = dir.join("settings.json");
    let older = br#"{"memoryMb":4096}"#;
    std::fs::write(&instance_file, older).unwrap();

    let memory = settings.memory(&instance).await;
    let shown = settings.options(&instance, NO_CONTEXT).await;
    let _ = settings.auto_backups(&instance).await;

    assert_eq!(memory.custom_mb, None);
    assert_eq!(shown.memory, memory);
    assert_eq!(std::fs::read(&instance_file).unwrap(), older);
    assert!(!launcher_file.exists());

    let saved = settings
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

    assert_eq!(saved.memory, memory);
    let written: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&instance_file).unwrap()).unwrap();
    assert_eq!(
        written,
        serde_json::json!({"format": 1, "contentManagement": true, "memoryMb": 4096})
    );
    assert!(!launcher_file.exists());
}

#[tokio::test]
async fn a_setting_is_not_stored_over_settings_that_cannot_be_read() {
    let dir = Scratch::new("settings-unreadable");
    let settings = settings_in(&dir);
    let instance = instance_in(&dir).await;
    let launcher_file = dir.join("settings.json");
    let instance_file = instance.folder().join("launcher.json");
    std::fs::create_dir_all(&launcher_file).unwrap();
    std::fs::create_dir_all(&instance_file).unwrap();
    let min_mb = settings.memory(&instance).await.min_mb;

    let refused = [
        settings
            .save_launcher_settings(LauncherChange {
                preferences: PreferencesChange {
                    discord_presence: Some(false),
                    ..PreferencesChange::default()
                },
                ..LauncherChange::default()
            })
            .await
            .map(|_| ()),
        settings
            .set_last_view(LastView::Instance {
                id: instance.id.clone(),
            })
            .await,
        set_launcher_memory(&settings, min_mb).await,
        settings
            .set_custom_memory(&instance, Some(min_mb))
            .await
            .map(|_| ()),
        settings
            .save_options(
                &instance,
                NO_CONTEXT,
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
            matches!(outcome, Err(SettingsError::Unreadable(_))),
            "{outcome:?}"
        );
    }
    assert!(launcher_file.is_dir());
    assert!(instance_file.is_dir());
    assert!(!has_part_files(&dir));
    assert!(
        settings
            .launcher_settings()
            .await
            .preferences
            .discord_presence
    );
    assert_eq!(settings.opening().await.last, LastView::Library);
    assert!(!settings.content_management(&instance).await);
}

#[cfg(windows)]
#[tokio::test]
async fn a_setting_is_not_stored_over_settings_another_program_holds() {
    use std::os::windows::fs::OpenOptionsExt;

    let dir = Scratch::new("settings-held");
    let settings = settings_in(&dir);
    let instance = instance_in(&dir).await;
    let launcher_file = dir.join("settings.json");
    let stored = br#"{"memoryMb":4096,"discordPresence":true,"somethingNewer":true}"#;
    std::fs::write(&launcher_file, stored).unwrap();
    let held = std::fs::OpenOptions::new()
        .read(true)
        .share_mode(0)
        .open(&launcher_file)
        .unwrap();

    let presence_off = || LauncherChange {
        preferences: PreferencesChange {
            discord_presence: Some(false),
            ..PreferencesChange::default()
        },
        ..LauncherChange::default()
    };
    let refused = settings.save_launcher_settings(presence_off()).await;
    let refused_too = settings.set_custom_memory(&instance, Some(2048)).await;

    assert!(matches!(refused, Err(SettingsError::Unreadable(_))));
    assert!(matches!(refused_too, Err(SettingsError::Unreadable(_))));
    drop(held);
    assert_eq!(std::fs::read(&launcher_file).unwrap(), stored);
    assert!(!instance.folder().join("launcher.json").exists());
    assert!(!has_part_files(&dir));

    assert!(
        !settings
            .save_launcher_settings(presence_off())
            .await
            .unwrap()
            .preferences
            .discord_presence
    );
    let written: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&launcher_file).unwrap()).unwrap();
    assert_eq!(written["memoryMb"], 4096);
    assert_eq!(written["discordPresence"], false);
    assert_eq!(written["somethingNewer"], true);
}
