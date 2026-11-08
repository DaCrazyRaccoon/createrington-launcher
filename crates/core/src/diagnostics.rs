//! What a bug report needs to know about this launcher and the machine it runs on, as text to paste.

use crate::config::{self, Channel};

/// The facts a bug report asks for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostics {
    pub version: String,
    pub channel: Channel,
    pub os: String,
    /// Every Java runtime the launcher installed, as "21.0.3 (java-runtime-delta)".
    pub java: Vec<String>,
    pub instances: usize,
}

impl Diagnostics {
    /// The facts about this build and this machine, with what the caller knows about the data folder.
    pub fn of(java: Vec<String>, instances: usize) -> Self {
        let info = config::launcher_info();
        Self {
            version: info.version.to_owned(),
            channel: info.channel,
            os: os(),
            java,
            instances,
        }
    }

    /// One line per fact, for a bug report.
    pub fn text(&self) -> String {
        let java = match self.java.is_empty() {
            true => "none".to_owned(),
            false => self.java.join(", "),
        };
        format!(
            "Createrington Launcher {} ({})\nOS: {}\nJava: {java}\nInstances: {}",
            self.version,
            self.channel.name(),
            self.os,
            self.instances
        )
    }
}

fn os() -> String {
    let info = os_info::get();
    let bits = info
        .bitness()
        .to_string()
        .trim_matches(|character| character == '(' || character == ')')
        .to_owned();
    format!(
        "{} {} ({}, {bits})",
        info.os_type(),
        info.version(),
        std::env::consts::ARCH
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_names_every_fact_one_per_line() {
        let diagnostics = Diagnostics {
            version: "0.5.0".into(),
            channel: Channel::Staging,
            os: "Windows 11 (x86_64, 64-bit)".into(),
            java: vec![
                "21.0.3 (java-runtime-delta)".into(),
                "17.0.8 (java-runtime-gamma)".into(),
            ],
            instances: 3,
        };
        assert_eq!(
            diagnostics.text(),
            "Createrington Launcher 0.5.0 (staging)\nOS: Windows 11 (x86_64, 64-bit)\nJava: 21.0.3 (java-runtime-delta), 17.0.8 (java-runtime-gamma)\nInstances: 3"
        );
        let bare = Diagnostics {
            java: Vec::new(),
            instances: 0,
            ..diagnostics
        };
        assert!(bare.text().contains("\nJava: none\n"));
    }

    #[test]
    fn the_machine_is_named_with_its_architecture() {
        let described = Diagnostics::of(Vec::new(), 0);
        assert!(
            described.os.contains(std::env::consts::ARCH),
            "{}",
            described.os
        );
        assert!(!described.os.contains("Unknown"), "{}", described.os);
        assert_eq!(described.version, env!("CARGO_PKG_VERSION"));
    }
}
