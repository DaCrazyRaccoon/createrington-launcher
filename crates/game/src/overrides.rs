use launcher_install::Instance;
use serde::Serialize;

use crate::{
    game::{settings_of, Game},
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

/// The instances that use their own value of a launcher setting, one list per setting.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Overrides {
    pub memory: Vec<OwnMemory>,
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
        }
        overrides
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        changes::{MemoryChoice, OptionsChange},
        testing::{game_in, instance_in, other_instance_in, scratch_dir},
        JvmContext,
    };

    const NO_CONTEXT: JvmContext<'static> = JvmContext {
        profile: None,
        others: &[],
    };

    #[tokio::test]
    async fn only_instances_with_their_own_memory_are_named() {
        let dir = scratch_dir("overrides");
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
    }

    #[tokio::test]
    async fn an_instance_without_a_settings_file_takes_the_launchers_value() {
        let dir = scratch_dir("overrides-none");
        let game = game_in(&dir);
        let instance = instance_in(&dir).await;

        assert_eq!(game.overrides(&[instance]).await, Overrides::default());
    }
}
