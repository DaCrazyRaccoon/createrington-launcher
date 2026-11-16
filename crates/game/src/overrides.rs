use launcher_install::Instance;
use serde::Serialize;

use crate::{
    game::{settings_of, Game},
    game_window::WindowSize,
    hooks::Hook,
    java::JavaInfo,
    memory,
    settings::{self, InstanceSettings},
};

/// An instance whose game takes its own memory setting instead of the launcher's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct OwnMemory {
    pub instance: Instance,
    pub memory_mb: u64,
}

/// An instance whose game starts with a Java of its own instead of the launcher's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct OwnJava {
    pub instance: Instance,
    pub path: String,
    /// What the Java answered, `None` when it did not.
    pub java: Option<JavaInfo>,
}

/// An instance whose game gets its own JVM flags or environment variables instead of the launcher's. `text` is empty when it gets none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct OwnText {
    pub instance: Instance,
    pub text: String,
}

/// An instance whose game window opens with a size of its own instead of the launcher's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct OwnWindowSize {
    pub instance: Instance,
    pub size: WindowSize,
}

/// An instance with its own choice of a switch instead of the launcher's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct OwnSwitch {
    pub instance: Instance,
    pub on: bool,
}

/// An instance with its own count instead of the launcher's.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct OwnCount {
    pub instance: Instance,
    pub count: u32,
}

/// The instances that use their own value of a launcher setting, one list per setting.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Overrides {
    pub memory: Vec<OwnMemory>,
    pub java: Vec<OwnJava>,
    pub flags: Vec<OwnText>,
    pub environment: Vec<OwnText>,
    pub pre_launch: Vec<OwnText>,
    pub wrapper: Vec<OwnText>,
    pub post_exit: Vec<OwnText>,
    pub window_size: Vec<OwnWindowSize>,
    pub fullscreen: Vec<OwnSwitch>,
    pub backups_on_exit: Vec<OwnSwitch>,
    pub backups_kept: Vec<OwnCount>,
}

impl Game {
    /// Reads the settings of every one of `instances` for the ones that do not take the launcher's value, in the order given.
    pub async fn overrides(&self, instances: &[Instance]) -> Overrides {
        let total_mb = memory::total_memory_mb();
        let mut overrides = Overrides::default();
        for instance in instances {
            let own: InstanceSettings = settings::load(&settings_of(instance)).await;
            if let Some(memory_mb) =
                memory::settings(None, own.custom_memory_mb, total_mb).custom_mb
            {
                overrides.memory.push(OwnMemory {
                    instance: instance.clone(),
                    memory_mb,
                });
            }
            if let Some(path) = &own.java_path {
                overrides.java.push(OwnJava {
                    instance: instance.clone(),
                    path: path.to_string_lossy().into_owned(),
                    java: self.java.probe(path).await.ok(),
                });
            }
            if own.uses_own_flags() {
                overrides.flags.push(OwnText {
                    instance: instance.clone(),
                    text: own.extra_jvm_flags.clone(),
                });
            }
            if own.uses_own_environment() {
                overrides.environment.push(OwnText {
                    instance: instance.clone(),
                    text: own.environment.clone(),
                });
            }
            for (hook, owners) in [
                (Hook::PreLaunch, &mut overrides.pre_launch),
                (Hook::Wrapper, &mut overrides.wrapper),
                (Hook::PostExit, &mut overrides.post_exit),
            ] {
                if own.uses_own_hook(hook) {
                    owners.push(OwnText {
                        instance: instance.clone(),
                        text: own.hook(hook).to_owned(),
                    });
                }
            }
            if let Some(size) = own.window_size {
                overrides.window_size.push(OwnWindowSize {
                    instance: instance.clone(),
                    size,
                });
            }
            if let Some(on) = own.fullscreen {
                overrides.fullscreen.push(OwnSwitch {
                    instance: instance.clone(),
                    on,
                });
            }
            if let Some(on) = own.backups_on_exit {
                overrides.backups_on_exit.push(OwnSwitch {
                    instance: instance.clone(),
                    on,
                });
            }
            if let Some(kept) = own.backups_kept {
                overrides.backups_kept.push(OwnCount {
                    instance: instance.clone(),
                    count: kept.count(),
                });
            }
        }
        overrides
    }
}

#[cfg(test)]
mod tests {
    use launcher_testing::Scratch;

    use super::*;
    use crate::{
        backups::{BackupsKeptChoice, SwitchChoice},
        changes::{MemoryChoice, OptionsChange},
        game_window::WindowSizeChoice,
        testing::{game_in, instance_in, other_instance_in},
        JvmContext,
    };

    const NO_CONTEXT: JvmContext<'static> = JvmContext {
        profile: None,
        others: &[],
    };

    #[tokio::test]
    async fn only_instances_with_their_own_memory_are_named() {
        let dir = Scratch::new("overrides");
        let game = game_in(&dir);
        let first = instance_in(&dir).await;
        let second = other_instance_in(&dir).await;
        game.save_options(
            &second,
            NO_CONTEXT,
            OptionsChange {
                memory: Some(MemoryChoice::Custom {
                    memory_mb: 3 * 1024,
                }),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap();

        let overrides = game.overrides(&[first, second.clone()]).await;

        assert_eq!(
            overrides.memory,
            vec![OwnMemory {
                instance: second,
                memory_mb: 3 * 1024,
            }]
        );
        assert!(overrides.java.is_empty());
        assert!(overrides.flags.is_empty());
        assert!(overrides.environment.is_empty());
        assert!(overrides.pre_launch.is_empty());
        assert!(overrides.wrapper.is_empty());
        assert!(overrides.post_exit.is_empty());
        assert!(overrides.window_size.is_empty());
        assert!(overrides.fullscreen.is_empty());
        assert!(overrides.backups_on_exit.is_empty());
        assert!(overrides.backups_kept.is_empty());
    }

    #[tokio::test]
    async fn instances_with_their_own_backup_choices_are_named_with_them() {
        let dir = Scratch::new("overrides-backups");
        let game = game_in(&dir);
        let first = instance_in(&dir).await;
        let second = other_instance_in(&dir).await;
        game.save_options(
            &first,
            NO_CONTEXT,
            OptionsChange {
                backups_on_exit: Some(SwitchChoice::Custom { on: true }),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap();
        game.save_options(
            &second,
            NO_CONTEXT,
            OptionsChange {
                backups_kept: Some(BackupsKeptChoice::Custom { count: 3 }),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap();

        let overrides = game.overrides(&[first.clone(), second.clone()]).await;

        assert_eq!(
            overrides.backups_on_exit,
            vec![OwnSwitch {
                instance: first,
                on: true,
            }]
        );
        assert_eq!(
            overrides.backups_kept,
            vec![OwnCount {
                instance: second,
                count: 3,
            }]
        );
        assert!(overrides.fullscreen.is_empty());
    }

    #[tokio::test]
    async fn instances_with_their_own_hook_commands_are_named_with_them() {
        let dir = Scratch::new("overrides-hooks");
        let game = game_in(&dir);
        let first = instance_in(&dir).await;
        let second = other_instance_in(&dir).await;
        game.save_options(
            &first,
            NO_CONTEXT,
            OptionsChange {
                pre_launch: Some("sync.exe pull".into()),
                pre_launch_on: Some(true),
                post_exit_on: Some(true),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap();
        game.save_options(
            &second,
            NO_CONTEXT,
            OptionsChange {
                wrapper: Some("gamemoderun".into()),
                wrapper_on: Some(false),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap();

        let overrides = game.overrides(&[first.clone(), second]).await;

        assert_eq!(
            overrides.pre_launch,
            vec![OwnText {
                instance: first.clone(),
                text: "sync.exe pull".into(),
            }]
        );
        assert_eq!(
            overrides.post_exit,
            vec![OwnText {
                instance: first,
                text: String::new(),
            }]
        );
        assert!(overrides.wrapper.is_empty());
        assert!(overrides.flags.is_empty());
    }

    #[tokio::test]
    async fn instances_with_their_own_window_are_named_with_it() {
        let dir = Scratch::new("overrides-window");
        let game = game_in(&dir);
        let first = instance_in(&dir).await;
        let second = other_instance_in(&dir).await;
        game.save_options(
            &first,
            NO_CONTEXT,
            OptionsChange {
                window_size: Some(WindowSizeChoice::Custom {
                    width: 1280,
                    height: 720,
                }),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap();
        game.save_options(
            &second,
            NO_CONTEXT,
            OptionsChange {
                fullscreen: Some(SwitchChoice::Custom { on: false }),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap();

        let overrides = game.overrides(&[first.clone(), second.clone()]).await;

        assert_eq!(
            overrides.window_size,
            vec![OwnWindowSize {
                instance: first,
                size: WindowSize {
                    width: 1280,
                    height: 720
                },
            }]
        );
        assert_eq!(
            overrides.fullscreen,
            vec![OwnSwitch {
                instance: second,
                on: false,
            }]
        );
        assert!(overrides.memory.is_empty());
    }

    #[tokio::test]
    async fn instances_with_their_own_flags_or_variables_are_named_with_them() {
        let dir = Scratch::new("overrides-jvm");
        let game = game_in(&dir);
        let first = instance_in(&dir).await;
        let second = other_instance_in(&dir).await;
        game.save_options(
            &first,
            NO_CONTEXT,
            OptionsChange {
                extra_flags: Some("-XX:+UseZGC".into()),
                extra_flags_on: Some(true),
                environment_on: Some(true),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap();
        game.save_options(
            &second,
            NO_CONTEXT,
            OptionsChange {
                extra_flags: Some("-Dfoo=bar".into()),
                extra_flags_on: Some(false),
                environment: Some("A=1".into()),
                environment_on: Some(true),
                ..OptionsChange::default()
            },
        )
        .await
        .unwrap();

        let overrides = game.overrides(&[first.clone(), second.clone()]).await;

        assert_eq!(
            overrides.flags,
            vec![OwnText {
                instance: first.clone(),
                text: "-XX:+UseZGC".into(),
            }]
        );
        assert_eq!(
            overrides.environment,
            vec![
                OwnText {
                    instance: first,
                    text: String::new(),
                },
                OwnText {
                    instance: second,
                    text: "A=1".into(),
                }
            ]
        );
        assert!(overrides.java.is_empty());
    }

    #[tokio::test]
    async fn an_instance_without_a_settings_file_takes_the_launchers_value() {
        let dir = Scratch::new("overrides-none");
        let game = game_in(&dir);
        let instance = instance_in(&dir).await;

        assert_eq!(game.overrides(&[instance]).await, Overrides::default());
    }
}
