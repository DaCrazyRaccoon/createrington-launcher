use serde::{de::DeserializeOwned, Deserialize, Serialize};

use crate::{
    error::SettingsError,
    hooks::{self, Hook},
    jvm,
    overridable::in_effect,
    stored::is_default,
};

/// The names the typed settings are stored under: what a bug report must not show as typed.
pub(crate) const STORED_TEXTS: [&str; 5] = [
    "extraJvmFlags",
    "environment",
    "preLaunch",
    "wrapper",
    "postExit",
];

/// A setting the player types as text and switches on or off: the JVM flags, the environment variables and the three hook commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Text {
    Flags,
    Environment,
    Hook(Hook),
}

impl Text {
    pub(crate) const ALL: [Self; 5] = [
        Self::Flags,
        Self::Environment,
        Self::Hook(Hook::PreLaunch),
        Self::Hook(Hook::Wrapper),
        Self::Hook(Hook::PostExit),
    ];

    /// Refuses text that a game could not be started with, so what is stored is always usable.
    pub(crate) fn check(self, typed: &str) -> Result<(), SettingsError> {
        match self {
            Self::Flags => jvm::check_flags(&jvm::split_flags(typed)?)?,
            Self::Environment => drop(jvm::split_environment(typed)?),
            Self::Hook(hook) => hooks::check(hook, typed)?,
        }
        Ok(())
    }
}

/// The switch of a typed setting as a settings file holds it.
pub(crate) trait Switch: Copy + Default + PartialEq + Serialize + DeserializeOwned {
    /// Whether a game gets `text`.
    fn is_on(self, text: &str) -> bool;

    /// The switch as the player set it.
    fn told(on: bool) -> Self;
}

/// The launcher's switch: off until the player turns it on.
impl Switch for bool {
    fn is_on(self, _text: &str) -> bool {
        self
    }

    fn told(on: bool) -> Self {
        on
    }
}

/// An instance's switch, on when the game gets the instance's own text, which may be none, instead of the launcher's. Unset, it is on once there is text: a file of an older launcher never says.
impl Switch for Option<bool> {
    fn is_on(self, text: &str) -> bool {
        self.unwrap_or(!text.is_empty())
    }

    fn told(on: bool) -> Self {
        Some(on)
    }
}

/// A typed setting as stored: the text, and whether a game gets it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Typed<'a> {
    pub text: &'a str,
    pub on: bool,
}

impl<'a> Typed<'a> {
    /// The text a game gets, which may be empty. `None` while the switch is off.
    pub(crate) fn in_use(self) -> Option<&'a str> {
        self.on.then_some(self.text)
    }
}

/// The typed settings of one settings file: each text as typed and checked when it was saved, and its switch. The launcher's file holds `bool` switches, an instance's `Option<bool>`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default, bound = "S: Switch")]
pub(crate) struct Texts<S> {
    #[serde(skip_serializing_if = "is_default")]
    pub extra_jvm_flags: String,
    #[serde(skip_serializing_if = "is_default")]
    pub extra_jvm_flags_on: S,
    /// `NAME=value` pairs.
    #[serde(skip_serializing_if = "is_default")]
    pub environment: String,
    #[serde(skip_serializing_if = "is_default")]
    pub environment_on: S,
    /// The command run before the game starts.
    #[serde(skip_serializing_if = "is_default")]
    pub pre_launch: String,
    #[serde(skip_serializing_if = "is_default")]
    pub pre_launch_on: S,
    /// The command the game is started through.
    #[serde(skip_serializing_if = "is_default")]
    pub wrapper: String,
    #[serde(skip_serializing_if = "is_default")]
    pub wrapper_on: S,
    /// The command run once the game has ended.
    #[serde(skip_serializing_if = "is_default")]
    pub post_exit: String,
    #[serde(skip_serializing_if = "is_default")]
    pub post_exit_on: S,
}

impl<S: Switch> Texts<S> {
    pub(crate) fn typed(&self, which: Text) -> Typed<'_> {
        let (text, on) = match which {
            Text::Flags => (&self.extra_jvm_flags, self.extra_jvm_flags_on),
            Text::Environment => (&self.environment, self.environment_on),
            Text::Hook(Hook::PreLaunch) => (&self.pre_launch, self.pre_launch_on),
            Text::Hook(Hook::Wrapper) => (&self.wrapper, self.wrapper_on),
            Text::Hook(Hook::PostExit) => (&self.post_exit, self.post_exit_on),
        };
        Typed {
            text,
            on: on.is_on(text),
        }
    }

    /// The text of `which` a game gets from these settings, `None` while its switch is off.
    pub(crate) fn in_use(&self, which: Text) -> Option<&str> {
        self.typed(which).in_use()
    }

    /// Takes over what `change` names: a text without the space around it, a switch as the player set it.
    pub(crate) fn apply(&mut self, change: &TextsChange) {
        for which in Text::ALL {
            let told = change.told(which);
            let (text, on) = self.stored_mut(which);
            if let Some(typed) = told.text {
                *text = typed.trim().to_owned();
            }
            if let Some(told) = told.on {
                *on = S::told(told);
            }
        }
    }

    fn stored_mut(&mut self, which: Text) -> (&mut String, &mut S) {
        match which {
            Text::Flags => (&mut self.extra_jvm_flags, &mut self.extra_jvm_flags_on),
            Text::Environment => (&mut self.environment, &mut self.environment_on),
            Text::Hook(Hook::PreLaunch) => (&mut self.pre_launch, &mut self.pre_launch_on),
            Text::Hook(Hook::Wrapper) => (&mut self.wrapper, &mut self.wrapper_on),
            Text::Hook(Hook::PostExit) => (&mut self.post_exit, &mut self.post_exit_on),
        }
    }
}

impl Texts<Option<bool>> {
    /// Writes every switch out as it reads now, so a text that changes does not move a switch the player left alone.
    pub(crate) fn pin(&mut self) {
        for which in Text::ALL {
            let on = self.typed(which).on;
            *self.stored_mut(which).1 = Some(on);
        }
    }

    /// Drops a choice the text alone says, so the file holds only what an older launcher would not read the same.
    pub(crate) fn tidy(&mut self) {
        for which in Text::ALL {
            let (text, on) = self.stored_mut(which);
            if *on == Some(!text.is_empty()) {
                *on = None;
            }
        }
    }
}

/// The text of `which` the game of an instance gets: its own while that is in use, else the launcher's while that is on, else none.
pub(crate) fn text_in_effect<'a>(
    launcher: &'a Texts<bool>,
    own: &'a Texts<Option<bool>>,
    which: Text,
) -> &'a str {
    in_effect(
        own.in_use(which),
        launcher.in_use(which).unwrap_or_default(),
    )
}

/// The typed settings the player changed, in the launcher's settings or in an instance's: each text as typed, and whether a game gets it. A field left out keeps what is stored.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct TextsChange {
    /// JVM flags, refused when one of them is the launcher's to set.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub extra_flags: Option<String>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub extra_flags_on: Option<bool>,
    /// `NAME=value` pairs, refused when one is not well formed.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub environment: Option<String>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub environment_on: Option<bool>,
    /// The command run before the game starts, refused when a quote is not closed.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub pre_launch: Option<String>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub pre_launch_on: Option<bool>,
    /// The command the game is started through.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub wrapper: Option<String>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub wrapper_on: Option<bool>,
    /// The command run once the game has ended.
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub post_exit: Option<String>,
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub post_exit_on: Option<bool>,
}

struct Told<'a> {
    text: Option<&'a str>,
    on: Option<bool>,
}

impl TextsChange {
    /// Refuses the change when one of its texts could not start a game.
    pub(crate) fn check(&self) -> Result<(), SettingsError> {
        for which in Text::ALL {
            if let Some(typed) = self.told(which).text {
                which.check(typed)?;
            }
        }
        Ok(())
    }

    fn told(&self, which: Text) -> Told<'_> {
        let (text, on) = match which {
            Text::Flags => (&self.extra_flags, self.extra_flags_on),
            Text::Environment => (&self.environment, self.environment_on),
            Text::Hook(Hook::PreLaunch) => (&self.pre_launch, self.pre_launch_on),
            Text::Hook(Hook::Wrapper) => (&self.wrapper, self.wrapper_on),
            Text::Hook(Hook::PostExit) => (&self.post_exit, self.post_exit_on),
        };
        Told {
            text: text.as_deref(),
            on,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn launchers(text: &str, on: bool) -> Texts<bool> {
        Texts {
            extra_jvm_flags: text.to_owned(),
            extra_jvm_flags_on: on,
            wrapper: text.to_owned(),
            wrapper_on: on,
            ..Texts::default()
        }
    }

    fn own(text: &str, on: Option<bool>) -> Texts<Option<bool>> {
        Texts {
            extra_jvm_flags: text.to_owned(),
            extra_jvm_flags_on: on,
            wrapper: text.to_owned(),
            wrapper_on: on,
            ..Texts::default()
        }
    }

    #[test]
    fn an_instances_text_is_in_use_once_there_is_some_unless_the_file_says() {
        for which in [Text::Flags, Text::Hook(Hook::Wrapper)] {
            assert_eq!(own("", None).in_use(which), None);
            assert_eq!(own("typed", None).in_use(which), Some("typed"));
            assert_eq!(own("", Some(true)).in_use(which), Some(""));
            assert_eq!(own("typed", Some(false)).in_use(which), None);
            assert_eq!(launchers("typed", false).in_use(which), None);
            assert_eq!(launchers("typed", true).in_use(which), Some("typed"));
        }
        assert_eq!(own("typed", None).in_use(Text::Environment), None);
    }

    #[test]
    fn the_instances_own_text_comes_before_the_launchers_which_counts_only_when_on() {
        let on = launchers("launcher", true);
        let off = launchers("launcher", false);
        for which in [Text::Flags, Text::Hook(Hook::Wrapper)] {
            assert_eq!(text_in_effect(&on, &own("", None), which), "launcher");
            assert_eq!(text_in_effect(&on, &own("own", None), which), "own");
            assert_eq!(text_in_effect(&on, &own("", Some(true)), which), "");
            assert_eq!(
                text_in_effect(&on, &own("own", Some(false)), which),
                "launcher"
            );
            assert_eq!(text_in_effect(&off, &own("", None), which), "");
            assert_eq!(text_in_effect(&off, &own("own", None), which), "own");
        }
    }

    #[test]
    fn a_choice_the_text_alone_says_is_not_written() {
        let tidied = |text: &str, on: Option<bool>| {
            let mut texts = own(text, on);
            texts.tidy();
            texts
        };
        assert_eq!(tidied("typed", Some(true)), own("typed", None));
        assert_eq!(tidied("", Some(true)), own("", Some(true)));
        assert_eq!(tidied("typed", Some(false)), own("typed", Some(false)));
        assert_eq!(tidied("", Some(false)), own("", None));
    }

    #[test]
    fn a_change_takes_over_only_what_it_names_and_a_new_text_moves_no_pinned_switch() {
        let change = TextsChange {
            extra_flags: Some("  -XX:+UseZGC ".into()),
            wrapper_on: Some(true),
            ..TextsChange::default()
        };

        let mut launcher = launchers("", false);
        launcher.apply(&change);
        assert_eq!(launcher.extra_jvm_flags, "-XX:+UseZGC");
        assert!(!launcher.extra_jvm_flags_on && launcher.wrapper_on);

        let mut instance = own("", None);
        instance.pin();
        instance.apply(&change);
        assert_eq!(instance.in_use(Text::Flags), None);
        assert_eq!(instance.in_use(Text::Hook(Hook::Wrapper)), Some(""));
        instance.tidy();
        assert_eq!(instance.extra_jvm_flags_on, Some(false));
        assert_eq!(instance.wrapper_on, Some(true));
        assert_eq!(instance.environment_on, None);
    }

    #[test]
    fn a_change_is_refused_for_the_first_text_that_could_not_start_a_game() {
        let refused = |change: TextsChange| change.check().unwrap_err();
        assert!(matches!(
            refused(TextsChange {
                extra_flags: Some("-Xmx4G".into()),
                environment: Some("not a pair".into()),
                ..TextsChange::default()
            }),
            SettingsError::Flag(_)
        ));
        assert!(matches!(
            refused(TextsChange {
                environment: Some("not a pair".into()),
                ..TextsChange::default()
            }),
            SettingsError::Environment(_)
        ));
        assert!(matches!(
            refused(TextsChange {
                post_exit: Some(r#"a "b"#.into()),
                ..TextsChange::default()
            }),
            SettingsError::HookRefused(_)
        ));
        TextsChange {
            extra_flags: Some("-XX:+UseZGC".into()),
            environment: Some("A=1".into()),
            wrapper: Some("gamemoderun".into()),
            extra_flags_on: Some(true),
            ..TextsChange::default()
        }
        .check()
        .unwrap();
    }
}
