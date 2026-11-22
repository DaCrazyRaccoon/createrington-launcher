use std::{cmp::Reverse, path::Path};

const NAME_MIN_CHARS: usize = 3;
const MASK: &str = "********";
const USER_FOLDERS: [&str; 2] = ["users", "home"];
const TOKEN_START: &str = "eyJ";
const TOKEN_MIN_LENGTH: usize = 40;

/// Masks what must not leave the machine in a text: access tokens, the name of the system's user and the name in folder paths.
#[derive(Debug, Clone)]
pub struct Mask {
    user_names: Vec<String>,
}

impl Mask {
    /// A mask that knows the user the launcher runs as, by the names the environment gives.
    pub fn of_this_user() -> Self {
        Self::of(user_names())
    }

    pub(crate) fn of(user_names: Vec<String>) -> Self {
        Self { user_names }
    }

    /// The text with access tokens, the name of the system's user and the name in folder paths masked.
    pub(crate) fn masked(&self, text: &str) -> String {
        scrubbed(text, &self.user_names)
    }
}

fn user_names() -> Vec<String> {
    let named = |variable: &str| std::env::var(variable).ok();
    let folder = |variable: &str| {
        let home = std::env::var_os(variable)?;
        let name = Path::new(&home).file_name()?;
        Some(name.to_string_lossy().into_owned())
    };
    let names = [
        named("USERNAME"),
        named("USER"),
        folder("USERPROFILE"),
        folder("HOME"),
    ];
    let mut names: Vec<String> = names
        .into_iter()
        .flatten()
        .map(|name| name.to_ascii_lowercase())
        .filter(|name| name.chars().count() >= NAME_MIN_CHARS)
        .collect();
    names.sort_by_key(|name| (Reverse(name.len()), name.clone()));
    names.dedup();
    names
}

fn scrubbed(text: &str, user_names: &[String]) -> String {
    text.split_inclusive('\n')
        .map(|line| {
            let line = without_names(line, user_names);
            let line = without_user_folders(&line);
            let line = masked_after(&line, "--accesstoken", " ,=:", " ,]\r\n");
            let line = masked_after(&line, "session id is token:", "", " )\r\n");
            let line = masked_after(&line, "username=", "", " \t\r\n");
            without_tokens(&line)
        })
        .collect()
}

fn without_names(line: &str, names: &[String]) -> String {
    let mut line = line.to_owned();
    for name in names {
        let lower = line.to_ascii_lowercase();
        if !lower.contains(name.as_str()) {
            continue;
        }
        let mut masked = String::with_capacity(line.len());
        let mut copied = 0;
        let mut from = 0;
        while let Some(found) = lower[from..].find(name.as_str()) {
            let start = from + found;
            let end = start + name.len();
            let stands_alone = !line[..start].ends_with(char::is_alphanumeric)
                && !line[end..].starts_with(char::is_alphanumeric);
            if stands_alone {
                masked.push_str(&line[copied..start]);
                masked.push_str(MASK);
                copied = end;
            }
            from = end;
        }
        masked.push_str(&line[copied..]);
        line = masked;
    }
    line
}

fn is_separator(c: char) -> bool {
    matches!(c, '\\' | '/')
}

fn without_user_folders(line: &str) -> String {
    let lower = line.to_ascii_lowercase();
    let mut scrubbed = String::with_capacity(line.len());
    let mut copied = 0;
    let mut at = 0;
    while at < line.len() {
        let found = USER_FOLDERS
            .iter()
            .find(|folder| lower[at..].starts_with(**folder))
            .filter(|_| line[..at].ends_with(is_separator));
        let Some(folder) = found else {
            at += lower[at..].chars().next().map_or(1, char::len_utf8);
            continue;
        };
        let after = at + folder.len();
        let separators = line[after..]
            .find(|c| !is_separator(c))
            .unwrap_or(line.len() - after);
        let name_start = after + separators;
        let name_length = line[name_start..]
            .find(|c| is_separator(c) || "\"',;)]\r\n".contains(c))
            .unwrap_or(line.len() - name_start);
        if separators == 0 || name_length == 0 {
            at = after;
            continue;
        }
        scrubbed.push_str(&line[copied..name_start]);
        scrubbed.push_str(MASK);
        copied = name_start + name_length;
        at = copied;
    }
    scrubbed.push_str(&line[copied..]);
    scrubbed
}

fn masked_after(line: &str, marker: &str, skipped: &str, ends: &str) -> String {
    let lower = line.to_ascii_lowercase();
    let mut masked = String::with_capacity(line.len());
    let mut copied = 0;
    let mut from = 0;
    while let Some(found) = lower[from..].find(marker) {
        let after = from + found + marker.len();
        let start = line[after..]
            .find(|c| !skipped.contains(c))
            .map_or(line.len(), |skip| after + skip);
        let length = line[start..]
            .find(|c| ends.contains(c))
            .unwrap_or(line.len() - start);
        if length > 0 {
            masked.push_str(&line[copied..start]);
            masked.push_str(MASK);
            copied = start + length;
        }
        from = start + length;
    }
    masked.push_str(&line[copied..]);
    masked
}

fn is_token_character(c: char) -> bool {
    c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.')
}

fn without_tokens(line: &str) -> String {
    let mut scrubbed = String::with_capacity(line.len());
    let mut copied = 0;
    let mut from = 0;
    while let Some(found) = line[from..].find(TOKEN_START) {
        let start = from + found;
        let length = line[start..]
            .find(|c| !is_token_character(c))
            .unwrap_or(line.len() - start);
        let token = &line[start..start + length];
        let stands_alone = !line[..start].ends_with(is_token_character);
        if stands_alone && length >= TOKEN_MIN_LENGTH && token.matches('.').count() >= 2 {
            scrubbed.push_str(&line[copied..start]);
            scrubbed.push_str(MASK);
            copied = start + length;
        }
        from = start + length.max(TOKEN_START.len());
    }
    scrubbed.push_str(&line[copied..]);
    scrubbed
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "eyJraWQiOiJhYzg0YSIsImFsZyI6IkhTMjU2In0.eyJ4dWlkIjoiMjUzNTQyMzQ1Njc4OTAxMiJ9.c2lnbmF0dXJl-_x";

    #[test]
    fn user_name_is_masked_in_every_form_of_a_folder_path() {
        let scrub = |line: &str| scrubbed(line, &[]);
        assert_eq!(
            scrub(
                r"--gameDir, C:\Users\matej\AppData\Local\com.createrington.launcher\instances\dev,"
            ),
            r"--gameDir, C:\Users\********\AppData\Local\com.createrington.launcher\instances\dev,"
        );
        assert_eq!(
            scrub(r#"{"path":"C:\\Users\\John Doe\\AppData\\x.jar"}"#),
            r#"{"path":"C:\\Users\\********\\AppData\\x.jar"}"#
        );
        assert_eq!(
            scrub("file:///C:/Users/matej/AppData/x.jar and c:/users/MATEJ~1/y"),
            "file:///C:/Users/********/AppData/x.jar and c:/users/********/y"
        );
        assert_eq!(
            scrub("user.home=C:\\Users\\matej\nnext line"),
            "user.home=C:\\Users\\********\nnext line"
        );
        assert_eq!(
            scrub("/home/matej/.local and /Users/matej/Library"),
            "/home/********/.local and /Users/********/Library"
        );
        assert_eq!(
            scrub("USERNAME=matej USERDOMAIN=PC"),
            "USERNAME=******** USERDOMAIN=PC"
        );
    }

    #[test]
    fn text_that_only_looks_like_a_user_folder_stays() {
        for line in [
            "12 users online, homes are set",
            "Loading net.minecraft.users.Cache",
            r"C:\Users\",
            "homework/users",
            "[Render thread/INFO]: Stopping!",
            "žluťoučký kůň \\Usersž",
        ] {
            assert_eq!(scrubbed(line, &[]), line, "{line}");
        }
    }

    #[test]
    fn name_of_the_systems_user_is_masked_wherever_it_stands_alone() {
        let names = ["d'angelo".to_owned(), "smith, john".to_owned()];
        let scrub = |line: &str| scrubbed(line, &names);
        assert_eq!(
            scrub(r"C:\Users\D'Angelo\AppData and C:\Users\Smith, John\AppData"),
            r"C:\Users\********\AppData and C:\Users\********\AppData"
        );
        assert_eq!(
            scrub("user.name=D'Angelo, LOGNAME=d'angelo (D'ANGELO)"),
            "user.name=********, LOGNAME=******** (********)"
        );
        assert_eq!(
            scrub("D'Angelos and McD'Angelo stay"),
            "D'Angelos and McD'Angelo stay"
        );

        let names = user_names();
        assert!(names
            .iter()
            .all(|name| name.chars().count() >= NAME_MIN_CHARS));
        assert!(names.iter().all(|name| *name == name.to_ascii_lowercase()));
    }

    #[test]
    fn access_token_is_masked_wherever_the_game_prints_it() {
        let scrub = |line: &str| scrubbed(line, &[]);
        assert_eq!(
            scrub(&format!(
                "args [--username, matej, --accessToken, {TOKEN}, --clientId, x]"
            )),
            "args [--username, matej, --accessToken, ********, --clientId, x]"
        );
        assert_eq!(
            scrub("java --accessToken secret-token --userType msa"),
            "java --accessToken ******** --userType msa"
        );
        assert_eq!(
            scrub("(Session ID is token:secret-token:069a79f444e94726a5befca90e38aaf5)"),
            "(Session ID is token:********)"
        );
        assert_eq!(
            scrub(&format!(
                "Authorization: Bearer {TOKEN}\n\"token\":\"{TOKEN}\""
            )),
            "Authorization: Bearer ********\n\"token\":\"********\""
        );
        assert_eq!(
            scrub("--accessToken, ❄❄❄❄❄❄❄❄, --clientId"),
            "--accessToken, ********, --clientId"
        );
        for line in [
            "eyJ is how a token starts",
            "keyJoint.model.json loaded",
            "eyJhbGciOiJIUzI1NiJ9.short",
            "--accessToken",
        ] {
            assert_eq!(scrub(line), line, "{line}");
        }
    }
}
