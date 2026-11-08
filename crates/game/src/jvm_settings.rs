use std::path::{Path, PathBuf};

use launcher_install::{Instance, LaunchProfile};
use serde::Serialize;

use crate::{
    error::GameError,
    game::{settings_of, Game},
    java::{self, JavaInfo},
    jvm,
    settings::{self, InstanceSettings, LauncherSettings},
};

/// Minecraft versions built for Java 8 do not start on a newer Java.
const JAVA_8_ONLY: u32 = 8;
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

/// The flags and the environment the game of an instance gets: its own when it has them, else the launcher's when they are on.
struct InEffect {
    flags: String,
    environment: String,
}

impl InEffect {
    fn of(launcher: &LauncherSettings, own: &InstanceSettings) -> Self {
        let pick = |own_on: bool, own_text: &str, launcher_on: bool, launcher_text: &str| match (
            own_on,
            launcher_on,
        ) {
            (true, _) => own_text.to_owned(),
            (false, true) => launcher_text.to_owned(),
            (false, false) => String::new(),
        };
        Self {
            flags: pick(
                own.flags_own(),
                &own.extra_jvm_flags,
                launcher.extra_jvm_flags_on,
                &launcher.extra_jvm_flags,
            ),
            environment: pick(
                own.environment_own(),
                &own.environment,
                launcher.environment_on,
                &launcher.environment,
            ),
        }
    }
}

impl Game {
    /// How Java runs the game of this instance and what else it could run with.
    pub async fn jvm(&self, instance: &Instance, context: JvmContext<'_>) -> JvmSettings {
        let (launcher, own) = {
            let _saving = self.saving.lock().await;
            self.settings(instance).await
        };
        self.jvm_settings(instance, &launcher, &own, context).await
    }

    /// The `java` or `javaw` executable next to `picked` that is to start the game, once it answers and can run the game of `profile`.
    pub(crate) async fn usable_java(
        &self,
        picked: &Path,
        profile: Option<&LaunchProfile>,
    ) -> Result<PathBuf, GameError> {
        let path = java::preferred(picked);
        let java = self.java.probe(&path).await.map_err(|problem| {
            GameError::Java(format!("This program cannot start the game. {problem}"))
        })?;
        match mismatch(&java, profile) {
            Some(problem) => Err(GameError::Java(problem)),
            None => Ok(path),
        }
    }

    /// What `path` is, once it answers as Java and can run the game of `profile`, else why not.
    async fn fit(&self, path: &Path, profile: Option<&LaunchProfile>) -> Result<JavaInfo, String> {
        let java = self
            .java
            .probe(path)
            .await
            .map_err(|problem| problem.to_string())?;
        match mismatch(&java, profile) {
            Some(problem) => Err(problem),
            None => Ok(java),
        }
    }

    pub(crate) async fn jvm_for_launch(
        &self,
        launcher: &LauncherSettings,
        own: &InstanceSettings,
        profile: &LaunchProfile,
    ) -> Result<Jvm, GameError> {
        let (java, info) = match (&own.java_path, &launcher.java_path) {
            (Some(path), _) => {
                let java = self.java.probe(path).await.map_err(|problem| {
                    GameError::Java(format!(
                        "The Java picked for this instance cannot start it. {problem} Pick another in Options."
                    ))
                })?;
                if let Some(problem) = mismatch(&java, Some(profile)) {
                    return Err(GameError::Java(format!(
                        "{problem} Pick another in Options."
                    )));
                }
                (path.clone(), Some(java))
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
        let in_effect = InEffect::of(launcher, own);
        let flags = jvm::split_flags(&in_effect.flags).unwrap_or_else(|refused| {
            log::warn!("the stored flags are not usable, the game runs without them: {refused}");
            Vec::new()
        });
        let environment =
            jvm::split_environment(&in_effect.environment).unwrap_or_else(|refused| {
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
            let settings: InstanceSettings = settings::load(&settings_of(other)).await;
            let Some(path) = settings.java_path else {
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
        let launcher_only = InEffect::of(launcher, &InstanceSettings::default());
        JvmSettings {
            java: self.java_setting(launcher, own, context).await,
            other_javas,
            launcher_flags: launcher_only.flags,
            launcher_environment: launcher_only.environment,
            extra_flags: own.extra_jvm_flags.clone(),
            extra_flags_on: own.flags_own(),
            environment: own.environment.clone(),
            environment_on: own.environment_own(),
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
        LauncherJvm {
            java,
            extra_flags: launcher.extra_jvm_flags.clone(),
            extra_flags_on: launcher.extra_jvm_flags_on,
            environment: launcher.environment.clone(),
            environment_on: launcher.environment_on,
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
        match self.java.probe(path).await {
            Ok(java) => JavaSetting::Own {
                path: path.to_string_lossy().into_owned(),
                problem: mismatch(&java, profile),
                java: Some(java),
            },
            Err(problem) => JavaSetting::Own {
                path: path.to_string_lossy().into_owned(),
                java: None,
                problem: Some(problem.to_string()),
            },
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

/// Why `java` cannot run the game of `profile`: it is older than the Java the Minecraft version asks for, or the version asks for Java 8, which nothing newer runs. A newer Java than asked for is fine from Java 16 on.
fn mismatch(java: &JavaInfo, profile: Option<&LaunchProfile>) -> Option<String> {
    let needed = profile?.java_major;
    if java.major < needed {
        return Some(format!(
            "Java {} is too old for this version of Minecraft, which asks for Java {needed}.",
            java.version
        ));
    }
    (needed == JAVA_8_ONLY && java.major != needed).then(|| {
        format!(
            "Java {} cannot run this version of Minecraft, which runs on Java {needed} only.",
            java.version
        )
    })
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

    #[test]
    fn the_instances_own_flags_and_environment_come_before_the_launchers() {
        let launcher = LauncherSettings {
            extra_jvm_flags: "-XX:+UseZGC".into(),
            extra_jvm_flags_on: true,
            environment: "A=1".into(),
            environment_on: true,
            ..LauncherSettings::default()
        };
        let untouched = InstanceSettings::default();
        let in_effect = InEffect::of(&launcher, &untouched);
        assert_eq!(in_effect.flags, "-XX:+UseZGC");
        assert_eq!(in_effect.environment, "A=1");

        let own = InstanceSettings {
            extra_jvm_flags: "-Dfoo=bar".into(),
            environment: "B=2".into(),
            ..InstanceSettings::default()
        };
        let in_effect = InEffect::of(&launcher, &own);
        assert_eq!(in_effect.flags, "-Dfoo=bar");
        assert_eq!(in_effect.environment, "B=2");

        let none = InstanceSettings {
            extra_jvm_flags_on: Some(true),
            environment_on: Some(true),
            ..InstanceSettings::default()
        };
        let in_effect = InEffect::of(&launcher, &none);
        assert_eq!(in_effect.flags, "");
        assert_eq!(in_effect.environment, "");

        let kept = InstanceSettings {
            extra_jvm_flags: "-Dfoo=bar".into(),
            extra_jvm_flags_on: Some(false),
            ..InstanceSettings::default()
        };
        assert_eq!(InEffect::of(&launcher, &kept).flags, "-XX:+UseZGC");

        let off = LauncherSettings {
            extra_jvm_flags_on: false,
            environment_on: false,
            ..launcher
        };
        let in_effect = InEffect::of(&off, &untouched);
        assert_eq!(in_effect.flags, "");
        assert_eq!(in_effect.environment, "");
        assert_eq!(InEffect::of(&off, &own).flags, "-Dfoo=bar");
    }

    #[test]
    fn an_older_java_does_not_fit_and_a_newer_one_does_except_for_java_8_versions() {
        let java = JavaInfo::for_tests("17.0.15", 17);
        assert_eq!(mismatch(&java, None), None);
        let mut profile = LaunchProfile {
            java: PathBuf::from("java"),
            java_major: 17,
            main_class: "net.minecraft.client.main.Main".into(),
            jvm_arguments: Vec::new(),
            game_arguments: Vec::new(),
            feature_arguments: Default::default(),
            values: Default::default(),
            natives_dir: PathBuf::from("natives"),
        };
        assert_eq!(mismatch(&java, Some(&profile)), None);
        profile.java_major = 21;
        assert_eq!(
            mismatch(&java, Some(&profile)),
            Some(
                "Java 17.0.15 is too old for this version of Minecraft, which asks for Java 21."
                    .to_owned()
            )
        );

        let newer = JavaInfo::for_tests("21.0.8", 21);
        profile.java_major = 17;
        assert_eq!(mismatch(&newer, Some(&profile)), None);
        profile.java_major = 8;
        assert_eq!(
            mismatch(&newer, Some(&profile)),
            Some(
                "Java 21.0.8 cannot run this version of Minecraft, which runs on Java 8 only."
                    .to_owned()
            )
        );
        let eight = JavaInfo::for_tests("1.8.0_461", 8);
        assert_eq!(mismatch(&eight, Some(&profile)), None);
    }
}
