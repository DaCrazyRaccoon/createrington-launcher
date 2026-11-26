use std::path::{Component, Path};

const REFUSED_CHARACTERS: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
const DEVICE_NAMES: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
const PORT_NAMES: [&str; 2] = ["COM", "LPT"];
const LONGEST_NAME: usize = 255;

/// Whether some system refuses the character in a file name: a control character, or one of `< > : " / \ | ? *`.
pub fn is_refused_in_names(character: char) -> bool {
    character.is_control() || REFUSED_CHARACTERS.contains(&character)
}

/// Whether a name is one plain folder or file name on every system: no path that leaves its folder, no drive, no stream of another file, no hidden file.
pub fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= LONGEST_NAME
        && !name.starts_with('.')
        && !name
            .chars()
            .any(|character| matches!(character, '/' | '\\' | ':') || character.is_control())
        && matches!(
            Path::new(name).components().collect::<Vec<_>>().as_slice(),
            [Component::Normal(part)] if *part == name
        )
}

/// Whether Windows reads the name as a device and not a file, whatever its ending: `CON`, `NUL.txt`, `COM1`, `LPT¹`.
pub fn is_device_name(name: &str) -> bool {
    let name = name.split('.').next().unwrap_or_default().trim_end();
    let name = name.to_uppercase();
    if DEVICE_NAMES.contains(&name.as_str()) {
        return true;
    }
    let mut characters = name.chars();
    let port: String = characters.by_ref().take(3).collect();
    let number = (characters.next(), characters.next());
    PORT_NAMES.contains(&port.as_str())
        && matches!(number, (Some('0'..='9' | '¹' | '²' | '³'), None))
}

/// The name of the file Windows opens when it is asked for `name`: what follows a colon names a stream of the file before it, and the dots and spaces at the end are dropped.
pub fn windows_name_of(name: &str) -> &str {
    let file = name.split(':').next().unwrap_or_default();
    file.trim_end_matches(['.', ' '])
}

/// Whether Windows opens something else than a file of exactly this name: the file of another name (`windows_name_of`), or a device.
pub fn is_folded_by_windows(name: &str) -> bool {
    windows_name_of(name) != name || is_device_name(name)
}

/// A file name without its ending that every system takes, made from `text`: a refused character becomes `_`, dots at the ends go, a device name gets a `_` in front, and `fallback` stands in when nothing is left.
pub fn file_stem_from(text: &str, fallback: &str) -> String {
    let cleaned: String = text
        .chars()
        .map(|character| match is_refused_in_names(character) {
            true => '_',
            false => character,
        })
        .collect();
    match cleaned.trim().trim_start_matches('.').trim_end_matches('.') {
        "" => fallback.to_owned(),
        stem if is_device_name(stem) => format!("_{stem}"),
        stem => stem.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_name_is_one() {
        for good in [
            "New World",
            "New World (1)",
            "2026-10-07_18.32.11.png",
            "a.b",
            "what?",
            "š 🚂",
        ] {
            assert!(is_plain_name(good), "{good}");
        }
        for bad in [
            "",
            ".",
            "..",
            ".hidden",
            "a/b",
            "..\\b",
            "/abs",
            "C:x",
            "C:\\x",
            "a.png:stream",
            "a\0b",
            "a\nb",
            "a\tb",
        ] {
            assert!(!is_plain_name(bad), "{bad:?}");
        }
        assert!(is_plain_name(&"a".repeat(255)));
        assert!(!is_plain_name(&"a".repeat(256)));
    }

    #[test]
    fn device_names_are_known_whatever_their_case_or_ending() {
        for device in [
            "con",
            "CON",
            "Prn",
            "aux",
            "NUL",
            "nul.txt",
            "con.tar.gz",
            "COM1",
            "com9",
            "COM0",
            "lpt0",
            "LPT9",
            "com¹",
            "LPT²",
            "lpt³",
            "nul ",
            "com1 .nbt",
        ] {
            assert!(is_device_name(device), "{device:?}");
        }
        for file in [
            "", "console", "con1", "com", "com10", "lpt", "lpt12", "comx", "nulls", "a.con",
            "_con", "icon",
        ] {
            assert!(!is_device_name(file), "{file:?}");
        }
    }

    #[test]
    fn a_name_windows_opens_another_file_for_is_folded() {
        for (name, opened) in [
            ("launcher.json.", "launcher.json"),
            ("launcher.json ", "launcher.json"),
            ("launcher.json..", "launcher.json"),
            ("launcher.json. .", "launcher.json"),
            ("launcher.json::$DATA", "launcher.json"),
            ("launcher.json:notes", "launcher.json"),
            ("launcher.json .:notes", "launcher.json"),
            ("...", ""),
            (" ", ""),
        ] {
            assert_eq!(windows_name_of(name), opened, "{name:?}");
            assert!(is_folded_by_windows(name), "{name:?}");
        }
        for name in ["nul", "COM1", "con.txt"] {
            assert_eq!(windows_name_of(name), name);
            assert!(is_folded_by_windows(name), "{name:?}");
        }
        for name in [
            "launcher.json",
            " launcher.json",
            ".hidden",
            "a.b.c",
            "New World (1)",
            "v1.2",
            "š 🚂",
            "",
        ] {
            assert_eq!(windows_name_of(name), name);
            assert!(!is_folded_by_windows(name), "{name:?}");
        }
    }

    #[test]
    fn refused_characters_are_the_ones_windows_keeps_and_the_control_ones() {
        for refused in [
            '<', '>', ':', '"', '/', '\\', '|', '?', '*', '\0', '\n', '\u{7f}',
        ] {
            assert!(is_refused_in_names(refused), "{refused:?}");
        }
        for taken in ['a', ' ', '.', '_', '(', '&', 'š', '🚂'] {
            assert!(!is_refused_in_names(taken), "{taken:?}");
        }
    }

    #[test]
    fn a_stem_keeps_what_a_file_name_can_hold() {
        assert_eq!(file_stem_from("My Base", "file"), "My Base");
        assert_eq!(
            file_stem_from("a/b\\c:d*e?f\"g<h>i|j", "file"),
            "a_b_c_d_e_f_g_h_i_j"
        );
        assert_eq!(file_stem_from("line\nbreak", "file"), "line_break");
        assert_eq!(file_stem_from("  ..hidden.. ", "file"), "hidden");
        assert_eq!(file_stem_from("v1.2", "file"), "v1.2");
        assert_eq!(file_stem_from("š 🚂", "file"), "š 🚂");
    }

    #[test]
    fn nothing_left_of_a_stem_is_the_fallback() {
        for nameless in ["", "   ", "...", " . "] {
            assert_eq!(
                file_stem_from(nameless, "schematic"),
                "schematic",
                "{nameless:?}"
            );
        }
        assert_eq!(file_stem_from("", "screenshot"), "screenshot");
    }

    #[test]
    fn a_stem_that_names_a_device_gets_a_mark_in_front() {
        assert_eq!(file_stem_from("con", "file"), "_con");
        assert_eq!(file_stem_from("COM1", "file"), "_COM1");
        assert_eq!(file_stem_from("nul.backup", "file"), "_nul.backup");
        assert_eq!(file_stem_from("console", "file"), "console");
    }
}
