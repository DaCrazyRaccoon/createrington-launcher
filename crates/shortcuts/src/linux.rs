use std::{fs, io, os::unix::fs::PermissionsExt, path::Path};

use crate::Shortcut;

const EXECUTABLE: u32 = 0o755;

fn value(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

fn exec_argument(argument: &str) -> String {
    let mut quoted = String::from("\"");
    for character in argument.chars() {
        match character {
            '"' | '`' | '$' | '\\' => {
                quoted.push('\\');
                quoted.push(character);
            }
            '%' => quoted.push_str("%%"),
            _ => quoted.push(character),
        }
    }
    quoted.push('"');
    quoted
}

fn entry(shortcut: &Shortcut) -> String {
    let exec = std::iter::once(shortcut.program.to_string_lossy().into_owned())
        .chain(shortcut.arguments.iter().cloned())
        .map(|argument| exec_argument(&argument))
        .collect::<Vec<_>>()
        .join(" ");
    let icon = match &shortcut.icon {
        Some(icon) => icon.to_string_lossy().into_owned(),
        None => shortcut
            .program
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default(),
    };
    format!(
        "[Desktop Entry]\nType=Application\nName={}\nComment={}\nExec={}\nIcon={}\nTerminal=false\nCategories=Game;\n",
        value(&shortcut.name),
        value(&shortcut.description),
        value(&exec),
        value(&icon),
    )
}

pub(crate) fn write(shortcut: &Shortcut, path: &Path) -> io::Result<()> {
    fs::write(path, entry(shortcut))?;
    fs::set_permissions(path, fs::Permissions::from_mode(EXECUTABLE))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;

    #[test]
    fn an_entry_starts_the_program_with_quoted_arguments() {
        let shortcut = Shortcut {
            program: PathBuf::from("/opt/Createrington Launcher/launcher"),
            arguments: vec![
                "--play".into(),
                "abc".into(),
                "--server".into(),
                "a%b".into(),
            ],
            name: "Pack".into(),
            description: "Play Pack".into(),
            icon: Some(PathBuf::from("/data/shortcuts/abc.png")),
        };
        let entry = entry(&shortcut);
        assert!(entry.contains(
            "Exec=\"/opt/Createrington Launcher/launcher\" \"--play\" \"abc\" \"--server\" \"a%%b\"\n"
        ));
        assert!(entry.contains("Icon=/data/shortcuts/abc.png\n"));
        assert!(entry.contains("Name=Pack\n"));
    }

    #[test]
    fn a_backslash_is_escaped_twice_in_exec() {
        assert_eq!(value(&exec_argument("a\\b")), "\"a\\\\\\\\b\"");
    }
}
