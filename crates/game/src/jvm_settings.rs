use std::path::PathBuf;

use launcher_install::{Instance, LaunchProfile};
use serde::Serialize;

use crate::{
    error::GameError,
    game::{save_own, settings_of, Game},
    java::{self, JavaInfo},
    jvm::{self, GarbageCollector},
    settings::{self, InstanceSettings},
};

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
    /// The launcher's own Java for the Minecraft version. `java` is `None` until the version is installed.
    Launcher { java: Option<JavaInfo> },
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

/// How Java runs the game of an instance, as the window shows it: what is chosen and what can be.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct JvmSettings {
    pub java: JavaSetting,
    pub other_javas: Vec<OtherJava>,
    pub collector: GarbageCollector,
    /// The collectors the Java in effect has, Java's default first and alone while that Java is unknown.
    pub collectors: Vec<GarbageCollector>,
    pub extra_flags: String,
    /// Whether the extra flags are passed to the game.
    pub extra_flags_on: bool,
    /// Environment variables for the game, `NAME=value` pairs as typed.
    pub environment: String,
    pub environment_on: bool,
    /// The major Java version the Minecraft version asks for, once it is installed.
    pub needed_major: Option<u32>,
}

/// What a launch starts Java with.
pub(crate) struct Jvm {
    pub java: PathBuf,
    /// The flags added after the memory: the collector's, then the player's own.
    pub flags: Vec<String>,
    /// The environment variables the game gets on top of the launcher's.
    pub environment: Vec<(String, String)>,
    /// The Java, the flags and the variable names, for the first line of the game log.
    pub note: String,
}

impl Game {
    /// How Java runs the game of this instance and what else it could run with.
    pub async fn jvm(&self, instance: &Instance, context: JvmContext<'_>) -> JvmSettings {
        let own = {
            let _saving = self.saving.lock().await;
            self.settings(instance).await.1
        };
        self.jvm_settings(instance, &own, context).await
    }

    /// Picks the Java that starts this instance's game: `None` for the launcher's own, else a `java` or `javaw` executable, which is checked first. A collector the new Java does not have falls back to Java's default.
    pub async fn set_java(
        &self,
        instance: &Instance,
        context: JvmContext<'_>,
        picked: Option<PathBuf>,
    ) -> Result<JvmSettings, GameError> {
        let chosen = match picked {
            None => None,
            Some(picked) => {
                let path = java::preferred(&picked);
                let java = self.java.probe(&path).await.map_err(|problem| {
                    GameError::Java(format!("This program cannot start the game. {problem}"))
                })?;
                if let Some(problem) = mismatch(&java, context.profile) {
                    return Err(GameError::Java(problem));
                }
                Some((path, java))
            }
        };
        let in_effect = match &chosen {
            Some((_, java)) => Some(java.clone()),
            None => self.launcher_java(context).await,
        };
        let _saving = self.saving.lock().await;
        let (_, mut own) = self.settings_to_change(instance).await?;
        own.java_path = chosen.map(|(path, _)| path);
        if in_effect.is_some_and(|java| !java.supports(own.garbage_collector)) {
            own.garbage_collector = GarbageCollector::Default;
        }
        save_own(instance, &own)
            .await
            .map_err(GameError::Settings)?;
        Ok(self.jvm_settings(instance, &own, context).await)
    }

    /// Chooses the garbage collector, one the Java in effect has.
    pub async fn set_collector(
        &self,
        instance: &Instance,
        context: JvmContext<'_>,
        collector: GarbageCollector,
    ) -> Result<JvmSettings, GameError> {
        let own = {
            let _saving = self.saving.lock().await;
            self.settings_to_change(instance).await?.1
        };
        let java = self.java_in_effect(&own, context).await;
        let supported = match &java {
            Some(java) => java.supports(collector),
            None => collector == GarbageCollector::Default,
        };
        if !supported {
            return Err(GameError::Collector);
        }
        let _saving = self.saving.lock().await;
        let (_, mut own) = self.settings_to_change(instance).await?;
        own.garbage_collector = collector;
        save_own(instance, &own)
            .await
            .map_err(GameError::Settings)?;
        Ok(self.jvm_settings(instance, &own, context).await)
    }

    /// Stores the player's own JVM flags, once none of them is the launcher's to set.
    pub async fn set_extra_flags(
        &self,
        instance: &Instance,
        context: JvmContext<'_>,
        flags: String,
    ) -> Result<JvmSettings, GameError> {
        jvm::check_flags(&jvm::split_flags(&flags))?;
        self.change(instance, context, |own| {
            own.extra_jvm_flags = flags.trim().to_owned();
        })
        .await
    }

    /// Passes the player's own JVM flags to the game, or keeps them without passing them.
    pub async fn set_extra_flags_on(
        &self,
        instance: &Instance,
        context: JvmContext<'_>,
        on: bool,
    ) -> Result<JvmSettings, GameError> {
        self.change(instance, context, |own| own.extra_jvm_flags_on = on)
            .await
    }

    /// Stores the environment variables the game gets, `NAME=value` pairs, once every one is well formed.
    pub async fn set_environment(
        &self,
        instance: &Instance,
        context: JvmContext<'_>,
        environment: String,
    ) -> Result<JvmSettings, GameError> {
        jvm::split_environment(&environment)?;
        self.change(instance, context, |own| {
            own.environment = environment.trim().to_owned();
        })
        .await
    }

    /// Gives the game the environment variables, or keeps them without.
    pub async fn set_environment_on(
        &self,
        instance: &Instance,
        context: JvmContext<'_>,
        on: bool,
    ) -> Result<JvmSettings, GameError> {
        self.change(instance, context, |own| own.environment_on = on)
            .await
    }

    async fn change(
        &self,
        instance: &Instance,
        context: JvmContext<'_>,
        apply: impl FnOnce(&mut InstanceSettings),
    ) -> Result<JvmSettings, GameError> {
        let _saving = self.saving.lock().await;
        let (_, mut own) = self.settings_to_change(instance).await?;
        apply(&mut own);
        save_own(instance, &own)
            .await
            .map_err(GameError::Settings)?;
        drop(_saving);
        Ok(self.jvm_settings(instance, &own, context).await)
    }

    /// Puts the Java, the collector, the flags and the environment of this instance back to the defaults.
    pub async fn reset_jvm(
        &self,
        instance: &Instance,
        context: JvmContext<'_>,
    ) -> Result<JvmSettings, GameError> {
        self.change(instance, context, InstanceSettings::reset_jvm)
            .await
    }

    pub(crate) async fn jvm_for_launch(
        &self,
        own: &InstanceSettings,
        profile: &LaunchProfile,
    ) -> Result<Jvm, GameError> {
        let tuned = own.garbage_collector != GarbageCollector::Default;
        let (java, info) = match &own.java_path {
            Some(path) => {
                let java = self.java.probe(path).await.map_err(|problem| {
                    GameError::Java(format!(
                        "The Java picked for this modpack cannot start it. {problem} Pick another in Options."
                    ))
                })?;
                if let Some(problem) = mismatch(&java, Some(profile)) {
                    return Err(GameError::Java(format!(
                        "{problem} Pick another in Options."
                    )));
                }
                (path.clone(), Some(java))
            }
            None if tuned => (
                profile.java.clone(),
                self.java.probe(&profile.java).await.ok(),
            ),
            None => (profile.java.clone(), None),
        };
        let mut flags = Vec::new();
        if tuned {
            match &info {
                Some(java) if java.supports(own.garbage_collector) => {
                    flags.extend(own.garbage_collector.flags(java));
                }
                Some(java) => log::warn!(
                    "Java {} has no {:?} collector, the game runs on Java's default",
                    java.version,
                    own.garbage_collector
                ),
                None => log::warn!(
                    "the launcher's Java did not answer, the game runs on Java's default collector"
                ),
            }
        }
        if own.extra_jvm_flags_on {
            flags.extend(jvm::split_flags(&own.extra_jvm_flags));
        }
        let environment = match own.environment_on {
            true => jvm::split_environment(&own.environment).unwrap_or_else(|refused| {
                log::warn!(
                    "the stored environment is not usable, the game runs without it: {refused}"
                );
                Vec::new()
            }),
            false => Vec::new(),
        };
        let mut note = match &info {
            Some(java) => format!("Java {} at {}", java.version, java.path),
            None => java.display().to_string(),
        };
        if !flags.is_empty() {
            note.push_str(", flags: ");
            note.push_str(&flags.join(" "));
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

    async fn jvm_settings(
        &self,
        instance: &Instance,
        own: &InstanceSettings,
        context: JvmContext<'_>,
    ) -> JvmSettings {
        let java = self.java_setting(own, context).await;
        let in_effect = match &java {
            JavaSetting::Launcher { java } => java.as_ref(),
            JavaSetting::Own {
                java,
                problem: None,
                ..
            } => java.as_ref(),
            JavaSetting::Own { .. } => None,
        };
        let collectors = in_effect.map_or_else(
            || vec![GarbageCollector::Default],
            |java| java.collectors.clone(),
        );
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
        JvmSettings {
            java,
            other_javas,
            collector: own.garbage_collector,
            collectors,
            extra_flags: own.extra_jvm_flags.clone(),
            extra_flags_on: own.extra_jvm_flags_on,
            environment: own.environment.clone(),
            environment_on: own.environment_on,
            needed_major: context.profile.map(|profile| profile.java_major),
        }
    }

    async fn java_setting(&self, own: &InstanceSettings, context: JvmContext<'_>) -> JavaSetting {
        let Some(path) = &own.java_path else {
            return JavaSetting::Launcher {
                java: self.launcher_java(context).await,
            };
        };
        match self.java.probe(path).await {
            Ok(java) => JavaSetting::Own {
                path: path.to_string_lossy().into_owned(),
                problem: mismatch(&java, context.profile),
                java: Some(java),
            },
            Err(problem) => JavaSetting::Own {
                path: path.to_string_lossy().into_owned(),
                java: None,
                problem: Some(problem.to_string()),
            },
        }
    }

    async fn java_in_effect(
        &self,
        own: &InstanceSettings,
        context: JvmContext<'_>,
    ) -> Option<JavaInfo> {
        match &own.java_path {
            Some(path) => self.java.probe(path).await.ok(),
            None => self.launcher_java(context).await,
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

fn mismatch(java: &JavaInfo, profile: Option<&LaunchProfile>) -> Option<String> {
    let needed = profile?.java_major;
    (java.major != needed).then(|| {
        format!(
            "Java {} cannot run this version of Minecraft, which asks for Java {needed}.",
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
            collector: GarbageCollector::Default,
            collectors: vec![GarbageCollector::Default],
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
        assert_eq!(value["collectors"], serde_json::json!(["default"]));
        assert_eq!(value["extraFlagsOn"], true);
        assert_eq!(value["environmentOn"], false);
        assert_eq!(value["neededMajor"], 21);
        let launcher = serde_json::to_value(JavaSetting::Launcher { java: None }).unwrap();
        assert_eq!(
            launcher,
            serde_json::json!({ "kind": "launcher", "java": null })
        );
    }

    #[test]
    fn java_of_another_major_does_not_fit() {
        let java = JavaInfo::for_tests("17.0.15", 17, &[]);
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
                "Java 17.0.15 cannot run this version of Minecraft, which asks for Java 21."
                    .to_owned()
            )
        );
    }
}
