use launcher_install::Instance;
use serde::Serialize;

use crate::{
    game_window::WindowSize, hooks::Hook, java::JavaInfo, memory, overridable::Own,
    settings::Settings, texts::Text,
};

/// A Java the player picked for an instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PickedJava {
    pub path: String,
    /// What the Java answered, `None` when it did not.
    pub java: Option<JavaInfo>,
}

/// The instances that use their own value of a launcher setting, one list per setting. A text is empty when the game gets none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Overrides {
    /// In megabytes.
    pub memory: Vec<Own<u64>>,
    pub java: Vec<Own<PickedJava>>,
    pub flags: Vec<Own<String>>,
    pub environment: Vec<Own<String>>,
    pub pre_launch: Vec<Own<String>>,
    pub wrapper: Vec<Own<String>>,
    pub post_exit: Vec<Own<String>>,
    pub window_size: Vec<Own<WindowSize>>,
    pub fullscreen: Vec<Own<bool>>,
    pub backups_on_exit: Vec<Own<bool>>,
    pub backups_kept: Vec<Own<u32>>,
}

impl Settings {
    /// Reads the settings of every one of `instances` for the ones that do not take the launcher's value, in the order given.
    pub async fn overrides(&self, instances: &[Instance]) -> Overrides {
        let total_mb = memory::total_memory_mb().await;
        let mut overrides = Overrides::default();
        for instance in instances {
            let own = self.read_own(instance).await;
            let memory_mb = memory::settings(None, own.custom_memory_mb, total_mb).custom_mb;
            overrides.memory.extend(named(instance, memory_mb));
            if let Some(path) = &own.java_path {
                let picked = PickedJava {
                    path: path.to_string_lossy().into_owned(),
                    java: self.java.probe(path).await.ok(),
                };
                overrides.java.push(Own::of(instance, picked));
            }
            for (which, owners) in [
                (Text::Flags, &mut overrides.flags),
                (Text::Environment, &mut overrides.environment),
                (Text::Hook(Hook::PreLaunch), &mut overrides.pre_launch),
                (Text::Hook(Hook::Wrapper), &mut overrides.wrapper),
                (Text::Hook(Hook::PostExit), &mut overrides.post_exit),
            ] {
                let text = own.texts.in_use(which).map(str::to_owned);
                owners.extend(named(instance, text));
            }
            overrides
                .window_size
                .extend(named(instance, own.window_size));
            overrides.fullscreen.extend(named(instance, own.fullscreen));
            overrides
                .backups_on_exit
                .extend(named(instance, own.backups_on_exit));
            let kept = own.backups_kept.map(|kept| kept.count());
            overrides.backups_kept.extend(named(instance, kept));
        }
        overrides
    }
}

fn named<T>(instance: &Instance, own: Option<T>) -> Option<Own<T>> {
    own.map(|value| Own::of(instance, value))
}

#[cfg(test)]
mod tests {
    use launcher_testing::Scratch;

    use super::*;
    use crate::{
        changes::OptionsChange,
        overridable::Choice,
        testing::{instance_in, other_instance_in, settings_in},
        texts::TextsChange,
        JvmContext,
    };

    const NO_CONTEXT: JvmContext<'static> = JvmContext {
        profile: None,
        others: &[],
    };

    #[tokio::test]
    async fn only_instances_with_their_own_memory_are_named() {
        let dir = Scratch::new("overrides");
        let settings = settings_in(&dir);
        let first = instance_in(&dir).await;
        let second = other_instance_in(&dir).await;
        settings
            .save_options(
                &second,
                NO_CONTEXT,
                OptionsChange {
                    memory: Some(Choice::Custom { value: 3 * 1024 }),
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap();

        let overrides = settings.overrides(&[first, second.clone()]).await;

        assert_eq!(overrides.memory, vec![Own::of(&second, 3 * 1024)]);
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
        let settings = settings_in(&dir);
        let first = instance_in(&dir).await;
        let second = other_instance_in(&dir).await;
        settings
            .save_options(
                &first,
                NO_CONTEXT,
                OptionsChange {
                    backups_on_exit: Some(Choice::Custom { value: true }),
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap();
        settings
            .save_options(
                &second,
                NO_CONTEXT,
                OptionsChange {
                    backups_kept: Some(Choice::Custom { value: 3 }),
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap();

        let overrides = settings.overrides(&[first.clone(), second.clone()]).await;

        assert_eq!(overrides.backups_on_exit, vec![Own::of(&first, true)]);
        assert_eq!(overrides.backups_kept, vec![Own::of(&second, 3)]);
        assert!(overrides.fullscreen.is_empty());
    }

    #[tokio::test]
    async fn instances_with_their_own_hook_commands_are_named_with_them() {
        let dir = Scratch::new("overrides-hooks");
        let settings = settings_in(&dir);
        let first = instance_in(&dir).await;
        let second = other_instance_in(&dir).await;
        settings
            .save_options(
                &first,
                NO_CONTEXT,
                OptionsChange {
                    texts: TextsChange {
                        pre_launch: Some("sync.exe pull".into()),
                        pre_launch_on: Some(true),
                        post_exit_on: Some(true),
                        ..TextsChange::default()
                    },
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap();
        settings
            .save_options(
                &second,
                NO_CONTEXT,
                OptionsChange {
                    texts: TextsChange {
                        wrapper: Some("gamemoderun".into()),
                        wrapper_on: Some(false),
                        ..TextsChange::default()
                    },
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap();

        let overrides = settings.overrides(&[first.clone(), second]).await;

        assert_eq!(
            overrides.pre_launch,
            vec![Own::of(&first, "sync.exe pull".into())]
        );
        assert_eq!(overrides.post_exit, vec![Own::of(&first, String::new())]);
        assert!(overrides.wrapper.is_empty());
        assert!(overrides.flags.is_empty());
    }

    #[tokio::test]
    async fn instances_with_their_own_window_are_named_with_it() {
        let dir = Scratch::new("overrides-window");
        let settings = settings_in(&dir);
        let first = instance_in(&dir).await;
        let second = other_instance_in(&dir).await;
        settings
            .save_options(
                &first,
                NO_CONTEXT,
                OptionsChange {
                    window_size: Some(Choice::Custom {
                        value: WindowSize {
                            width: 1280,
                            height: 720,
                        },
                    }),
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap();
        settings
            .save_options(
                &second,
                NO_CONTEXT,
                OptionsChange {
                    fullscreen: Some(Choice::Custom { value: false }),
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap();

        let overrides = settings.overrides(&[first.clone(), second.clone()]).await;

        assert_eq!(
            overrides.window_size,
            vec![Own::of(
                &first,
                WindowSize {
                    width: 1280,
                    height: 720
                }
            )]
        );
        assert_eq!(overrides.fullscreen, vec![Own::of(&second, false)]);
        assert!(overrides.memory.is_empty());
    }

    #[tokio::test]
    async fn instances_with_their_own_flags_or_variables_are_named_with_them() {
        let dir = Scratch::new("overrides-jvm");
        let settings = settings_in(&dir);
        let first = instance_in(&dir).await;
        let second = other_instance_in(&dir).await;
        settings
            .save_options(
                &first,
                NO_CONTEXT,
                OptionsChange {
                    texts: TextsChange {
                        extra_flags: Some("-XX:+UseZGC".into()),
                        extra_flags_on: Some(true),
                        environment_on: Some(true),
                        ..TextsChange::default()
                    },
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap();
        settings
            .save_options(
                &second,
                NO_CONTEXT,
                OptionsChange {
                    texts: TextsChange {
                        extra_flags: Some("-Dfoo=bar".into()),
                        extra_flags_on: Some(false),
                        environment: Some("A=1".into()),
                        environment_on: Some(true),
                        ..TextsChange::default()
                    },
                    ..OptionsChange::default()
                },
            )
            .await
            .unwrap();

        let overrides = settings.overrides(&[first.clone(), second.clone()]).await;

        assert_eq!(overrides.flags, vec![Own::of(&first, "-XX:+UseZGC".into())]);
        assert_eq!(
            overrides.environment,
            vec![
                Own::of(&first, String::new()),
                Own::of(&second, "A=1".into())
            ]
        );
        assert!(overrides.java.is_empty());
    }

    #[tokio::test]
    async fn an_instance_without_a_settings_file_takes_the_launchers_value() {
        let dir = Scratch::new("overrides-none");
        let settings = settings_in(&dir);
        let instance = instance_in(&dir).await;

        assert_eq!(settings.overrides(&[instance]).await, Overrides::default());
    }
}
