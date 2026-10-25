use serde::{Deserialize, Serialize};

use crate::java::JavaInfo;

const GC_FLAG_START: &str = "-XX:";
const GC_FLAG_END: &str = "GC";
/// Flags whose value is the word after them, so that word is no flag of its own.
const TAKES_A_VALUE: [&str; 9] = [
    "--add-opens",
    "--add-exports",
    "--add-modules",
    "--add-reads",
    "--enable-native-access",
    "--limit-modules",
    "--patch-module",
    "--module-path",
    "-p",
];

/// The garbage collector the game's Java runs with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum GarbageCollector {
    /// Java's own choice, G1 on every Java the game runs on.
    #[default]
    Default,
    /// Generational ZGC, Java 21 and newer.
    Zgc,
    /// Shenandoah, where the Java build ships it.
    Shenandoah,
}

impl GarbageCollector {
    pub const ALL: [Self; 3] = [Self::Default, Self::Zgc, Self::Shenandoah];

    pub(crate) fn flags(self, java: &JavaInfo) -> Vec<String> {
        match self {
            Self::Default => Vec::new(),
            Self::Zgc => {
                let mut flags = vec!["-XX:+UseZGC".to_owned()];
                if java.has_generational_flag() {
                    flags.push("-XX:+ZGenerational".to_owned());
                }
                flags
            }
            Self::Shenandoah => vec!["-XX:+UseShenandoahGC".to_owned()],
        }
    }
}

/// Why a flag the player typed was not kept. The text is what the player reads.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct FlagRefused(String);

/// Why an environment variable the player typed was not kept. The text is what the player reads.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct EnvironmentRefused(String);

/// The `NAME=value` pairs in `text`, split as flags are. A name is letters, digits and underscores and does not start with a digit.
pub(crate) fn split_environment(text: &str) -> Result<Vec<(String, String)>, EnvironmentRefused> {
    split_flags(text)
        .into_iter()
        .map(|entry| {
            let (name, value) = entry.split_once('=').ok_or_else(|| {
                EnvironmentRefused(format!("{entry} is not a variable. Write NAME=value."))
            })?;
            let mut characters = name.chars();
            let starts_well = characters
                .next()
                .is_some_and(|first| first.is_ascii_alphabetic() || first == '_');
            if !starts_well || !characters.all(|c| c.is_ascii_alphanumeric() || c == '_') {
                return Err(EnvironmentRefused(format!(
                    "{entry} has no valid name. A name is letters, digits and underscores."
                )));
            }
            Ok((name.to_owned(), value.to_owned()))
        })
        .collect()
}

/// The flags in `text`, split on whitespace. Double quotes keep what they enclose together and are dropped.
pub(crate) fn split_flags(text: &str) -> Vec<String> {
    let mut flags = Vec::new();
    let mut flag = String::new();
    let mut quoted = false;
    let mut had_quotes = false;
    for character in text.chars() {
        match character {
            '"' => {
                quoted = !quoted;
                had_quotes = true;
            }
            space if space.is_whitespace() && !quoted => {
                if !flag.is_empty() || had_quotes {
                    flags.push(std::mem::take(&mut flag));
                }
                had_quotes = false;
            }
            other => flag.push(other),
        }
    }
    if !flag.is_empty() || had_quotes {
        flags.push(flag);
    }
    flags
}

/// Refuses a flag the launcher sets itself, or a word that is no flag.
pub(crate) fn check_flags(flags: &[String]) -> Result<(), FlagRefused> {
    let mut value_next = false;
    for flag in flags {
        let name = flag.split('=').next().unwrap_or(flag);
        let is_value = value_next;
        value_next = TAKES_A_VALUE.contains(&flag.as_str());
        let reason = if is_value {
            continue;
        } else if !flag.starts_with('-') {
            format!("{flag} is not a flag. Flags start with a hyphen.")
        } else if flag.starts_with("-Xmx") || flag.starts_with("-Xms") {
            format!("{flag} sets the memory. The memory slider does that.")
        } else if ["-cp", "-classpath", "--class-path", "-jar"].contains(&name) {
            format!("{flag} names the game's files. The launcher does that.")
        } else if name == "-Djava.library.path" {
            format!("{flag} names the game's native code. The launcher does that.")
        } else if picks_collector(flag) {
            format!("{flag} picks the garbage collector. The row above does that.")
        } else {
            continue;
        };
        return Err(FlagRefused(reason));
    }
    Ok(())
}

fn picks_collector(flag: &str) -> bool {
    let Some(rest) = flag.strip_prefix(GC_FLAG_START) else {
        return false;
    };
    let Some(rest) = rest.strip_prefix(['+', '-']) else {
        return false;
    };
    rest.starts_with("Use") && rest.ends_with(GC_FLAG_END)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn java(flags: &[&str]) -> JavaInfo {
        JavaInfo::for_tests("21.0.8", 21, flags)
    }

    #[test]
    fn collector_flags_fit_the_java() {
        let modern = java(&["UseZGC", "ZGenerational", "UseShenandoahGC"]);
        assert_eq!(
            GarbageCollector::Default.flags(&modern),
            Vec::<String>::new()
        );
        assert_eq!(
            GarbageCollector::Zgc.flags(&modern),
            ["-XX:+UseZGC", "-XX:+ZGenerational"]
        );
        assert_eq!(
            GarbageCollector::Shenandoah.flags(&modern),
            ["-XX:+UseShenandoahGC"]
        );

        let newest = java(&["UseZGC"]);
        assert_eq!(GarbageCollector::Zgc.flags(&newest), ["-XX:+UseZGC"]);
    }

    #[test]
    fn flags_split_on_whitespace_and_quotes_keep_a_value_together() {
        assert_eq!(split_flags(""), Vec::<String>::new());
        assert_eq!(split_flags("   \n "), Vec::<String>::new());
        assert_eq!(
            split_flags("  -XX:+UseStringDeduplication\n-Dfoo=bar "),
            ["-XX:+UseStringDeduplication", "-Dfoo=bar"]
        );
        assert_eq!(
            split_flags(r#"-Djava.io.tmpdir="C:\My Temp" -Dempty="""#),
            [r"-Djava.io.tmpdir=C:\My Temp", "-Dempty="]
        );
    }

    #[test]
    fn flags_of_the_launcher_are_refused_with_a_reason() {
        let refused = |text: &str| check_flags(&split_flags(text)).unwrap_err().to_string();
        assert_eq!(
            refused("-XX:+UseStringDeduplication -Xmx4G"),
            "-Xmx4G sets the memory. The memory slider does that."
        );
        assert_eq!(
            refused("-Xms2G"),
            "-Xms2G sets the memory. The memory slider does that."
        );
        assert_eq!(
            refused("-cp a.jar"),
            "-cp names the game's files. The launcher does that."
        );
        assert_eq!(
            refused("-jar game.jar"),
            "-jar names the game's files. The launcher does that."
        );
        assert_eq!(
            refused("-Djava.library.path=natives"),
            "-Djava.library.path=natives names the game's native code. The launcher does that."
        );
        assert_eq!(
            refused("-XX:+UseZGC"),
            "-XX:+UseZGC picks the garbage collector. The row above does that."
        );
        assert_eq!(
            refused("-XX:-UseG1GC"),
            "-XX:-UseG1GC picks the garbage collector. The row above does that."
        );
        assert_eq!(
            refused("hello -Dfoo"),
            "hello is not a flag. Flags start with a hyphen."
        );
        assert_eq!(
            refused("--add-opens a/b=c d"),
            "d is not a flag. Flags start with a hyphen."
        );
        check_flags(&split_flags(
            "-XX:+UseStringDeduplication -Dfml.earlyWindowControl=false --add-opens java.base/java.lang=ALL-UNNAMED -XX:+DisableExplicitGC",
        ))
        .unwrap();
        check_flags(&[]).unwrap();
    }

    #[test]
    fn environment_is_name_value_pairs_with_a_valid_name() {
        assert_eq!(
            split_environment("").unwrap(),
            Vec::<(String, String)>::new()
        );
        assert_eq!(
            split_environment(r#"MESA_GL_VERSION_OVERRIDE=4.5 _X= "JAVA_TOOL_OPTIONS=-Da=b c""#)
                .unwrap(),
            [
                ("MESA_GL_VERSION_OVERRIDE".to_owned(), "4.5".to_owned()),
                ("_X".to_owned(), String::new()),
                ("JAVA_TOOL_OPTIONS".to_owned(), "-Da=b c".to_owned()),
            ]
        );
        let refused = |text: &str| split_environment(text).unwrap_err().to_string();
        assert_eq!(
            refused("FOO=1 BAR"),
            "BAR is not a variable. Write NAME=value."
        );
        assert_eq!(
            refused("1ST=x"),
            "1ST=x has no valid name. A name is letters, digits and underscores."
        );
        assert_eq!(
            refused("=x"),
            "=x has no valid name. A name is letters, digits and underscores."
        );
        assert_eq!(
            refused("A-B=x"),
            "A-B=x has no valid name. A name is letters, digits and underscores."
        );
    }

    #[test]
    fn collector_serialises_for_the_ui() {
        assert_eq!(serde_json::to_value(GarbageCollector::Zgc).unwrap(), "zgc");
        assert_eq!(
            serde_json::from_str::<GarbageCollector>("\"shenandoah\"").unwrap(),
            GarbageCollector::Shenandoah
        );
    }
}
