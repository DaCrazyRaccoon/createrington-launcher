use serde::Deserialize;

use crate::share::LogShare;

const TARGET: &str = "ui";
const MAX_MESSAGE_BYTES: usize = 8_000;
const CUT_SHORT: &str = " (cut short)";

/// How bad a failure the window reports is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum UiLevel {
    Error,
    Warn,
}

/// Where in the window a failure was caught.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum UiSource {
    /// A component threw while rendering, and the window shows its problem screen.
    Render,
    /// A script error nothing caught.
    Script,
    /// A promise rejected and nothing handled it.
    Promise,
    /// A command the window called failed.
    Command,
    /// A part of the window that loads on demand could not be loaded.
    Chunk,
    /// A schematic, or one block of it, could not be drawn.
    Schematic,
}

impl UiSource {
    fn name(self) -> &'static str {
        match self {
            Self::Render => "render",
            Self::Script => "script",
            Self::Promise => "promise",
            Self::Command => "command",
            Self::Chunk => "chunk",
            Self::Schematic => "schematic",
        }
    }
}

/// One failure the window reports for the launcher log.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct UiReport {
    pub level: UiLevel,
    pub source: UiSource,
    pub message: String,
}

impl UiReport {
    /// Writes the report into the launcher log under the `ui` target, masked as a shared log is.
    pub fn write(&self, share: &LogShare) {
        let level = match self.level {
            UiLevel::Error => log::Level::Error,
            UiLevel::Warn => log::Level::Warn,
        };
        log::log!(target: TARGET, level, "{}", self.line(share));
    }

    fn line(&self, share: &LogShare) -> String {
        let message = share.masked(self.message.trim_end());
        format!("{}: {}", self.source.name(), cut(message))
    }
}

fn cut(mut message: String) -> String {
    if message.len() <= MAX_MESSAGE_BYTES {
        return message;
    }
    let mut end = MAX_MESSAGE_BYTES;
    while !message.is_char_boundary(end) {
        end -= 1;
    }
    message.truncate(end);
    message.push_str(CUT_SHORT);
    message
}

#[cfg(test)]
mod tests {
    use super::*;

    const TOKEN: &str = "eyJraWQiOiJhYzg0YSIsImFsZyI6IkhTMjU2In0.eyJ4dWlkIjoiMjUzNTQyMzQ1Njc4OTAxMiJ9.c2lnbmF0dXJl-_x";

    fn report(source: UiSource, message: &str) -> UiReport {
        UiReport {
            level: UiLevel::Error,
            source,
            message: message.to_owned(),
        }
    }

    fn share() -> LogShare {
        LogShare::at("http://127.0.0.1:9", vec!["matej".to_owned()]).expect("client")
    }

    #[test]
    fn report_arrives_in_the_form_the_window_sends() {
        let sent =
            r#"{"level":"warn","source":"command","message":"auth_restore failed: network"}"#;
        let report: UiReport = serde_json::from_str(sent).expect("report");
        assert_eq!(report.level, UiLevel::Warn);
        assert_eq!(
            report.line(&share()),
            "command: auth_restore failed: network"
        );
    }

    #[test]
    fn schematic_that_could_not_be_drawn_is_named_as_one() {
        let sent = r#"{"level":"error","source":"schematic","message":"Error: no shader\nSchematic: house"}"#;
        let report: UiReport = serde_json::from_str(sent).expect("report");
        assert_eq!(report.source, UiSource::Schematic);
        assert_eq!(
            report.line(&share()),
            "schematic: Error: no shader\nSchematic: house"
        );
    }

    #[test]
    fn token_and_user_name_never_reach_the_log() {
        let message = format!(
            "TypeError: x is undefined\n    at C:\\Users\\Matej\\AppData\\x.js\nBearer {TOKEN} for matej\n"
        );
        let line = report(UiSource::Render, &message).line(&share());
        assert!(!line.contains(TOKEN));
        assert!(!line.to_ascii_lowercase().contains("matej"));
        assert!(line.starts_with("render: TypeError: x is undefined\n"));
        assert!(!line.ends_with('\n'));
    }

    #[test]
    fn long_message_is_cut_short_on_a_character() {
        let message = "é".repeat(MAX_MESSAGE_BYTES);
        let line = report(UiSource::Script, &message).line(&share());
        assert!(line.ends_with(CUT_SHORT));
        assert!(line.len() <= "script: ".len() + MAX_MESSAGE_BYTES + CUT_SHORT.len());
    }
}
