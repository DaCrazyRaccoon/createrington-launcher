use std::path::{Path, PathBuf};

use launcher_install::{Instance, LaunchProfile};
use serde::Serialize;

use crate::{
    error::SettingsError,
    java::{self, JavaInfo, JavaProblem},
    jvm,
    settings::Settings,
    stored::{InstanceSettings, LauncherSettings},
    texts::{text_in_effect, Text},
};

const LAUNCHERS_OWN_INSTEAD: &str =
    "The launcher's own Java starts the game instead of the one picked in Settings.";

/// What the window needs besides the instance to show and change how Java runs its game.
#[derive(Clone, Copy)]
pub struct JvmContext<'a> {
    /// How the installed game starts, `None` until it is installed.
    pub profile: Option<&'a LaunchProfile>,
    /// The other instances, whose picked Javas are offered here too.
    pub others: &'a [Instance],
}

/// The Java the game of an instance starts with.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum JavaSetting {
    /// The launcher's setting: the Java picked in Settings when it can start this game, else the launcher's own for the Minecraft version. `java` is the one that starts the game, `None` until the version is installed; `problem` says why the picked one cannot.
    Launcher {
        java: Option<JavaInfo>,
        problem: Option<String>,
    },
    /// A Java the player picked. `problem` says why it cannot start the game, when it cannot.
    Own {
        path: String,
        java: Option<JavaInfo>,
        problem: Option<String>,
    },
}

/// A Java picked for another instance, offered for this one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct OtherJava {
    pub path: String,
    /// The name of the instance it was picked for.
    pub instance: String,
    pub java: Option<JavaInfo>,
}

/// How Java runs the game of an instance, as the window shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct JvmSettings {
    pub java: JavaSetting,
    pub other_javas: Vec<OtherJava>,
    /// The flags the launcher's settings pass to a game without flags of its own. Empty when they are off.
    pub launcher_flags: String,
    /// The environment variables of the launcher's settings, as `launcher_flags`.
    pub launcher_environment: String,
    /// The instance's own JVM flags as typed.
    pub extra_flags: String,
    /// Whether the game gets the instance's own flags instead of the launcher's.
    pub extra_flags_on: bool,
    /// The instance's own environment variables, `NAME=value` pairs as typed.
    pub environment: String,
    pub environment_on: bool,
    /// The major Java version the Minecraft version asks for, once it is installed.
    pub needed_major: Option<u32>,
}

/// How Java runs the game of every instance without a setting of its own, as the Settings window shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct LauncherJvm {
    /// The launcher's own Java, with nothing known about it, or the one picked in Settings.
    pub java: JavaSetting,
    pub extra_flags: String,
    /// Whether the flags are passed to the game. Off until the player turns it on.
    pub extra_flags_on: bool,
    pub environment: String,
    pub environment_on: bool,
}

/// What a launch starts Java with.
pub(crate) struct Jvm {
    pub java: PathBuf,
    /// The player's own flags, added after the memory.
    pub flags: Vec<String>,
    /// The environment variables the game gets on top of the launcher's.
    pub environment: Vec<(String, String)>,
    /// The Java, the flags and the variable names, for the first line of the game log.
    pub note: String,
}

impl Settings {
    /// How Java runs the game of this instance and what else it could run with.
    pub async fn jvm(&self, instance: &Instance, context: JvmContext<'_>) -> JvmSettings {
        let (launcher, own) = self.read(instance).await;
        self.jvm_settings(instance, &launcher, &own, context).await
    }

    /// The `java` or `javaw` executable next to `picked` that is to start the game, once it answers and can run the game of `profile`.
    pub(crate) async fn usable_java(
        &self,
        picked: &Path,
        profile: Option<&LaunchProfile>,
    ) -> Result<PathBuf, SettingsError> {
        let path = java::preferred(picked).await;
        match self.fit(&path, profile).await {
            Ok(_) => Ok(path),
            Err(problem) => Err(SettingsError::JavaRefused(problem)),
        }
    }

    async fn fit(
        &self,
        path: &Path,
        profile: Option<&LaunchProfile>,
    ) -> Result<JavaInfo, JavaProblem> {
        let java = self.java.probe(path).await?;
        match profile {
            Some(profile) => java.fitting(profile.java_major),
            None => Ok(java),
        }
    }

    pub(crate) async fn jvm_for_launch(
        &self,
        launcher: &LauncherSettings,
        own: &InstanceSettings,
        profile: &LaunchProfile,
    ) -> Result<Jvm, SettingsError> {
        let (java, info) = match (&own.java_path, &launcher.java_path) {
            (Some(path), _) => {
                let fit = self.fit(path, Some(profile)).await;
                (
                    path.clone(),
                    Some(fit.map_err(SettingsError::JavaUnusable)?),
                )
            }
            (None, Some(path)) => match self.fit(path, Some(profile)).await {
                Ok(java) => (path.clone(), Some(java)),
                Err(problem) => {
                    log::warn!(
                        "the Java picked in Settings cannot start this game, the launcher's own does: {problem}"
                    );
                    (profile.java.clone(), None)
                }
            },
            (None, None) => (profile.java.clone(), None),
        };
        let in_effect = |which| text_in_effect(&launcher.texts, &own.texts, which);
        let flags = jvm::split_flags(in_effect(Text::Flags)).unwrap_or_else(|refused| {
            log::warn!("the stored flags are not usable, the game runs without them: {refused}");
            Vec::new()
        });
        let environment =
            jvm::split_environment(in_effect(Text::Environment)).unwrap_or_else(|refused| {
                log::warn!(
                    "the stored environment is not usable, the game runs without it: {refused}"
                );
                Vec::new()
            });
        let mut note = match &info {
            Some(java) => format!("Java {} at {}", java.version, java.path),
            None => java.display().to_string(),
        };
        if !flags.is_empty() {
            let shown: Vec<String> = flags.iter().map(|flag| jvm::shown(flag)).collect();
            note.push_str(", flags: ");
            note.push_str(&shown.join(" "));
        }
        if !environment.is_empty() {
            let names: Vec<&str> = environment.iter().map(|(name, _)| name.as_str()).collect();
            note.push_str(", environment: ");
            note.push_str(&names.join(" "));
        }
        Ok(Jvm {
            java,
            flags,
            environment,
            note,
        })
    }

    pub(crate) async fn jvm_settings(
        &self,
        instance: &Instance,
        launcher: &LauncherSettings,
        own: &InstanceSettings,
        context: JvmContext<'_>,
    ) -> JvmSettings {
        let mut other_javas: Vec<OtherJava> = Vec::new();
        for other in context
            .others
            .iter()
            .filter(|other| other.id != instance.id)
        {
            let Some(path) = self.read_own(other).await.java_path else {
                continue;
            };
            let path = path.to_string_lossy().into_owned();
            if other_javas.iter().any(|known| known.path == path) {
                continue;
            }
            let java = self.java.probe(path.as_ref()).await.ok();
            other_javas.push(OtherJava {
                path,
                instance: other.name.clone(),
                java,
            });
        }
        let launchers = |which| launcher.texts.in_use(which).unwrap_or_default().to_owned();
        let flags = own.texts.typed(Text::Flags);
        let environment = own.texts.typed(Text::Environment);
        JvmSettings {
            java: self.java_setting(launcher, own, context).await,
            other_javas,
            launcher_flags: launchers(Text::Flags),
            launcher_environment: launchers(Text::Environment),
            extra_flags: flags.text.to_owned(),
            extra_flags_on: flags.on,
            environment: environment.text.to_owned(),
            environment_on: environment.on,
            needed_major: context.profile.map(|profile| profile.java_major),
        }
    }

    /// The launcher's Java settings as the Settings window shows them, with the picked Java asked what it is.
    pub(crate) async fn launcher_jvm(&self, launcher: &LauncherSettings) -> LauncherJvm {
        let java = match &launcher.java_path {
            Some(path) => self.own_java(path, None).await,
            None => JavaSetting::Launcher {
                java: None,
                problem: None,
            },
        };
        let flags = launcher.texts.typed(Text::Flags);
        let environment = launcher.texts.typed(Text::Environment);
        LauncherJvm {
            java,
            extra_flags: flags.text.to_owned(),
            extra_flags_on: flags.on,
            environment: environment.text.to_owned(),
            environment_on: environment.on,
        }
    }

    async fn java_setting(
        &self,
        launcher: &LauncherSettings,
        own: &InstanceSettings,
        context: JvmContext<'_>,
    ) -> JavaSetting {
        if let Some(path) = &own.java_path {
            return self.own_java(path, context.profile).await;
        }
        let Some(path) = &launcher.java_path else {
            return JavaSetting::Launcher {
                java: self.launcher_java(context).await,
                problem: None,
            };
        };
        match self.fit(path, context.profile).await {
            Ok(java) => JavaSetting::Launcher {
                java: Some(java),
                problem: None,
            },
            Err(problem) => JavaSetting::Launcher {
                java: self.launcher_java(context).await,
                problem: Some(format!("{problem} {LAUNCHERS_OWN_INSTEAD}")),
            },
        }
    }

    async fn own_java(&self, path: &Path, profile: Option<&LaunchProfile>) -> JavaSetting {
        let (java, problem) = match self.fit(path, profile).await {
            Ok(java) => (Some(java), None),
            Err(problem) => (problem.java().cloned(), Some(problem.to_string())),
        };
        JavaSetting::Own {
            path: path.to_string_lossy().into_owned(),
            java,
            problem,
        }
    }

    async fn launcher_java(&self, context: JvmContext<'_>) -> Option<JavaInfo> {
        let profile = context.profile?;
        match self.java.probe(&profile.java).await {
            Ok(java) => Some(java),
            Err(problem) => {
                log::warn!(
                    "the launcher's Java at {} did not answer: {problem}",
                    profile.java.display()
                );
                None
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_serialise_for_the_ui() {
        let settings = JvmSettings {
            java: JavaSetting::Own {
                path: "C:\\Java\\javaw.exe".into(),
                java: None,
                problem: Some("The file is not there any more.".into()),
            },
            other_javas: vec![OtherJava {
                path: "D:\\jdk\\bin\\javaw.exe".into(),
                instance: "All the Mods 10".into(),
                java: None,
            }],
            launcher_flags: "-XX:+UseZGC".into(),
            launcher_environment: String::new(),
            extra_flags: String::new(),
            extra_flags_on: true,
            environment: String::new(),
            environment_on: false,
            needed_major: Some(21),
        };
        let value = serde_json::to_value(&settings).unwrap();
        assert_eq!(
            value["java"],
            serde_json::json!({
                "kind": "own",
                "path": "C:\\Java\\javaw.exe",
                "java": null,
                "problem": "The file is not there any more."
            })
        );
        assert_eq!(value["otherJavas"][0]["instance"], "All the Mods 10");
        assert_eq!(value["launcherFlags"], "-XX:+UseZGC");
        assert_eq!(value["extraFlagsOn"], true);
        assert_eq!(value["environmentOn"], false);
        assert_eq!(value["neededMajor"], 21);
        let launcher = serde_json::to_value(JavaSetting::Launcher {
            java: None,
            problem: None,
        })
        .unwrap();
        assert_eq!(
            launcher,
            serde_json::json!({ "kind": "launcher", "java": null, "problem": null })
        );
    }
}
