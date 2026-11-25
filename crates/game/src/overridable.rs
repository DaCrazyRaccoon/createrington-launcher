use launcher_install::Instance;
use serde::{Deserialize, Serialize};

/// An instance that has a value of its own for a launcher setting, with that value.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Own<T> {
    pub instance: Instance,
    pub value: T,
}

impl<T> Own<T> {
    pub(crate) fn of(instance: &Instance, value: T) -> Self {
        Self {
            instance: instance.clone(),
            value,
        }
    }
}

/// Where an instance takes a setting from: the launcher, or a value of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Choice<T> {
    Launcher,
    Custom { value: T },
}

impl<T> Choice<T> {
    /// The instance's own value, `None` when it takes the launcher's.
    pub(crate) fn own(self) -> Option<T> {
        match self {
            Self::Launcher => None,
            Self::Custom { value } => Some(value),
        }
    }
}

/// What a game runs with: the instance's own value when it has one, else the launcher's.
pub(crate) fn in_effect<T>(own: Option<T>, launchers: T) -> T {
    own.unwrap_or(launchers)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_choice_reads_what_the_window_sends_and_names_the_instances_own_value() {
        let custom: Choice<u32> =
            serde_json::from_value(serde_json::json!({ "kind": "custom", "value": 3 })).unwrap();
        let launcher: Choice<u32> =
            serde_json::from_value(serde_json::json!({ "kind": "launcher" })).unwrap();

        assert_eq!(custom, Choice::Custom { value: 3 });
        assert_eq!(custom.own(), Some(3));
        assert_eq!(launcher.own(), None);
    }

    #[test]
    fn the_instances_own_value_comes_before_the_launchers() {
        assert_eq!(in_effect(Some(8), 3), 8);
        assert_eq!(in_effect(None, 3), 3);
        assert!(!in_effect(Some(false), true));
    }
}
