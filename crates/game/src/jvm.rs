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

const UNCLOSED_QUOTE: &str = "A quote is not closed.";
const SECRET_WORDS: [&str; 4] = ["password", "passwd", "token", "secret"];
const HIDDEN: &str = "***";

/// Why a flag the player typed was not kept. The text is what the player reads.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct FlagRefused(String);

/// Why an environment variable the player typed was not kept. The text is what the player reads.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{0}")]
pub struct EnvironmentRefused(String);

/// The flags in `text`, split on whitespace. Double quotes keep what they enclose together and are dropped; a quote left open is refused.
pub(crate) fn split_flags(text: &str) -> Result<Vec<String>, FlagRefused> {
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
    if quoted {
        return Err(FlagRefused(UNCLOSED_QUOTE.to_owned()));
    }
    if !flag.is_empty() || had_quotes {
        flags.push(flag);
    }
    Ok(flags)
}

/// The flags as the game log may show them: the value of a `-D` property whose name says it is a secret is hidden.
pub(crate) fn shown(flag: &str) -> String {
    let Some((name, _)) = flag
        .strip_prefix("-D")
        .and_then(|property| property.split_once('='))
    else {
        return flag.to_owned();
    };
    let lower = name.to_ascii_lowercase();
    match SECRET_WORDS.iter().any(|word| lower.contains(word)) {
        true => format!("-D{name}={HIDDEN}"),
        false => flag.to_owned(),
    }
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
        } else {
            continue;
        };
        return Err(FlagRefused(reason));
    }
    Ok(())
}

/// The `NAME=value` pairs in `text`, split as flags are. A name is letters, digits and underscores and does not start with a digit.
pub(crate) fn split_environment(text: &str) -> Result<Vec<(String, String)>, EnvironmentRefused> {
    split_flags(text)
        .map_err(|FlagRefused(reason)| EnvironmentRefused(reason))?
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flags_split_on_whitespace_and_quotes_keep_a_value_together() {
        assert_eq!(split_flags("").unwrap(), Vec::<String>::new());
        assert_eq!(split_flags("   \n ").unwrap(), Vec::<String>::new());
        assert_eq!(
            split_flags("  -XX:+UseStringDeduplication\n-Dfoo=bar ").unwrap(),
            ["-XX:+UseStringDeduplication", "-Dfoo=bar"]
        );
        assert_eq!(
            split_flags(r#"-Djava.io.tmpdir="C:\My Temp" -Dempty="""#).unwrap(),
            [r"-Djava.io.tmpdir=C:\My Temp", "-Dempty="]
        );
        assert_eq!(
            split_flags(r#"-Dfoo="bar -XX:+UseZGC"#)
                .unwrap_err()
                .to_string(),
            "A quote is not closed."
        );
        assert_eq!(
            split_environment(r#"FOO="a b"#).unwrap_err().to_string(),
            "A quote is not closed."
        );
    }

    #[test]
    fn secret_property_values_are_hidden_from_the_log() {
        assert_eq!(shown("-XX:+UseZGC"), "-XX:+UseZGC");
        assert_eq!(shown("-Dfoo=bar"), "-Dfoo=bar");
        assert_eq!(
            shown("-Dhttp.proxyPassword=hunter2"),
            "-Dhttp.proxyPassword=***"
        );
        assert_eq!(shown("-DAPI_TOKEN=abc"), "-DAPI_TOKEN=***");
        assert_eq!(shown("-Dmy.secret=x=y"), "-Dmy.secret=***");
        assert_eq!(shown("-Dpassword"), "-Dpassword");
    }

    #[test]
    fn flags_of_the_launcher_are_refused_with_a_reason() {
        let refused = |text: &str| {
            check_flags(&split_flags(text).unwrap())
                .unwrap_err()
                .to_string()
        };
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
            refused("hello -Dfoo"),
            "hello is not a flag. Flags start with a hyphen."
        );
        assert_eq!(
            refused("--add-opens a/b=c d"),
            "d is not a flag. Flags start with a hyphen."
        );
        check_flags(
            &split_flags(
                "-XX:+UseZGC -XX:+ZGenerational -XX:+UseStringDeduplication -Dfml.earlyWindowControl=false --add-opens java.base/java.lang=ALL-UNNAMED -XX:+DisableExplicitGC",
            )
            .unwrap(),
        )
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
}
