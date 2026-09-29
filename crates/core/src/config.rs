use serde::Serialize;

pub const MSA_AUTHORITY: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
pub const MSA_SCOPE: &str = "XboxLive.signin offline_access";

const DEFAULT_API_BASE_URL: &str = "http://localhost:5001";

/// Which audience a build is for. Decided at build time by `LAUNCHER_CHANNEL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Channel {
    Dev,
    Staging,
    Production,
}

impl Channel {
    /// The release notes file this channel ships, relative to `release-notes/`.
    pub fn notes_file(self) -> Option<&'static str> {
        match self {
            Self::Dev => None,
            Self::Staging => Some("testers.json"),
            Self::Production => Some("players.json"),
        }
    }
}

pub fn channel() -> Channel {
    match option_env!("LAUNCHER_CHANNEL") {
        Some("staging") => Channel::Staging,
        Some("production") => Channel::Production,
        _ => Channel::Dev,
    }
}

pub fn api_base_url() -> &'static str {
    option_env!("LAUNCHER_API_BASE_URL").unwrap_or(DEFAULT_API_BASE_URL)
}

pub fn msa_client_id() -> Option<&'static str> {
    option_env!("MSA_CLIENT_ID").filter(|id| !id.is_empty())
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LauncherInfo {
    pub version: &'static str,
    pub channel: Channel,
    pub api_base_url: &'static str,
}

pub fn launcher_info() -> LauncherInfo {
    LauncherInfo {
        version: env!("CARGO_PKG_VERSION"),
        channel: channel(),
        api_base_url: api_base_url(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_channel_ships_its_own_notes() {
        assert_eq!(Channel::Dev.notes_file(), None);
        assert_eq!(Channel::Staging.notes_file(), Some("testers.json"));
        assert_eq!(Channel::Production.notes_file(), Some("players.json"));
    }

    #[test]
    fn launcher_info_serialises_for_the_ui() {
        let value = serde_json::to_value(launcher_info()).unwrap();
        assert!(value["version"].is_string());
        assert!(value["apiBaseUrl"].is_string());
        assert!(["dev", "staging", "production"].contains(&value["channel"].as_str().unwrap()));
    }
}
