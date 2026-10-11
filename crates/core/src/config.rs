use serde::{Deserialize, Serialize};

pub const MSA_AUTHORITY: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
pub const MSA_SCOPE: &str = "XboxLive.signin offline_access";

const DEFAULT_API_BASE_URL: &str = "http://localhost:5001";
const APPLY_PATH: &str = "/apply-to-join";
const UPDATE_CHECK_PATH: &str = "/api/launcher/updates/{{target}}-{{arch}}/{{current_version}}";

/// Which audience a build is for. Decided at build time by `LAUNCHER_CHANNEL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

    /// Name of this channel's log file, without the extension. Channels share one log folder.
    pub fn log_file_name(self) -> &'static str {
        match self {
            Self::Dev => "launcher-dev",
            Self::Staging => "launcher-staging",
            Self::Production => "launcher",
        }
    }

    /// Name of the game folder this channel had while a channel held one modpack. A folder of that name becomes an instance of the channel.
    pub fn first_instance_name(self) -> &'static str {
        match self {
            Self::Dev => "dev",
            Self::Staging => "staging",
            Self::Production => "production",
        }
    }

    /// What the name of a new instance folder of this channel starts with. Channels share one folder of instances.
    pub fn instance_prefix(self) -> &'static str {
        match self {
            Self::Dev => "dev-",
            Self::Staging => "staging-",
            Self::Production => "",
        }
    }

    /// Name of this channel's project cache in the data folder. Channels share the folder, not the cache.
    pub fn cache_file_name(self) -> &'static str {
        match self {
            Self::Dev => "cache-dev.sqlite",
            Self::Staging => "cache-staging.sqlite",
            Self::Production => "cache.sqlite",
        }
    }

    /// Name of this channel's download history in the data folder.
    pub fn downloads_file_name(self) -> &'static str {
        match self {
            Self::Dev => "downloads-dev.sqlite",
            Self::Staging => "downloads-staging.sqlite",
            Self::Production => "downloads.sqlite",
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

/// The page of the main app where a player applies to join Createrington.
pub fn apply_url() -> String {
    format!("{}{APPLY_PATH}", api_base_url().trim_end_matches('/'))
}

pub fn msa_client_id() -> Option<&'static str> {
    option_env!("MSA_CLIENT_ID").filter(|id| !id.is_empty())
}

/// The launcher's application on the Discord developer portal, for Rich Presence. Public, like the client ID of Microsoft.
pub fn discord_client_id() -> Option<&'static str> {
    option_env!("DISCORD_CLIENT_ID").filter(|id| !id.is_empty())
}

/// The `{target}-{arch}` string of this build, as the update check path carries it: `windows-x86_64`.
/// The names are the ones the updater fills into the path, so the app sees one platform everywhere.
pub fn platform() -> String {
    let target = if cfg!(target_os = "windows") {
        "windows"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    };
    let arch = if cfg!(target_arch = "x86") {
        "i686"
    } else if cfg!(target_arch = "arm") {
        "armv7"
    } else {
        std::env::consts::ARCH
    };
    format!("{target}-{arch}")
}

/// Where a build looks for a newer version of itself, and the key an update has to be signed with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateSource {
    /// Address of the update check. The updater fills in the `{{...}}` placeholders.
    pub endpoint: String,
    pub public_key: &'static str,
}

/// `None` for development builds and for builds without an updater key: those never check for updates.
pub fn update_source() -> Option<UpdateSource> {
    update_source_for(
        channel(),
        api_base_url(),
        option_env!("LAUNCHER_UPDATER_PUBLIC_KEY"),
    )
}

fn update_source_for(
    channel: Channel,
    api_base_url: &str,
    public_key: Option<&'static str>,
) -> Option<UpdateSource> {
    let public_key = public_key.filter(|key| !key.is_empty())?;
    match channel {
        Channel::Dev => None,
        Channel::Staging | Channel::Production => Some(UpdateSource {
            endpoint: format!("{}{UPDATE_CHECK_PATH}", api_base_url.trim_end_matches('/')),
            public_key,
        }),
    }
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
    fn each_channel_writes_its_own_log_file() {
        assert_eq!(Channel::Dev.log_file_name(), "launcher-dev");
        assert_eq!(Channel::Staging.log_file_name(), "launcher-staging");
        assert_eq!(Channel::Production.log_file_name(), "launcher");
    }

    #[test]
    fn each_channel_had_its_own_game_folder() {
        assert_eq!(Channel::Dev.first_instance_name(), "dev");
        assert_eq!(Channel::Staging.first_instance_name(), "staging");
        assert_eq!(Channel::Production.first_instance_name(), "production");
    }

    #[test]
    fn only_a_production_build_names_its_folders_without_the_channel() {
        assert_eq!(Channel::Dev.instance_prefix(), "dev-");
        assert_eq!(Channel::Staging.instance_prefix(), "staging-");
        assert_eq!(Channel::Production.instance_prefix(), "");
    }

    #[test]
    fn a_channel_is_stored_by_its_lowercase_name() {
        for (channel, name) in [
            (Channel::Dev, "\"dev\""),
            (Channel::Staging, "\"staging\""),
            (Channel::Production, "\"production\""),
        ] {
            assert_eq!(serde_json::to_string(&channel).unwrap(), name);
            assert_eq!(serde_json::from_str::<Channel>(name).unwrap(), channel);
        }
    }

    #[test]
    fn platform_is_the_target_and_arch_of_the_update_check_path() {
        let platform = platform();
        let (target, arch) = platform.split_once('-').unwrap();
        assert!(["windows", "darwin", "linux"].contains(&target));
        assert!(["x86_64", "aarch64", "i686", "armv7"].contains(&arch));
        if cfg!(all(target_os = "windows", target_arch = "x86_64")) {
            assert_eq!(platform, "windows-x86_64");
        }
    }

    #[test]
    fn a_development_build_never_checks_for_updates() {
        assert_eq!(
            update_source_for(Channel::Dev, "http://localhost:5001", Some("key")),
            None
        );
    }

    #[test]
    fn a_build_without_an_updater_key_never_checks_for_updates() {
        let base = "https://dev.createrington.com";
        assert_eq!(update_source_for(Channel::Staging, base, None), None);
        assert_eq!(update_source_for(Channel::Staging, base, Some("")), None);
    }

    #[test]
    fn a_release_build_asks_the_app_it_was_built_for() {
        let staging = update_source_for(
            Channel::Staging,
            "https://dev.createrington.com/",
            Some("key"),
        )
        .unwrap();
        assert_eq!(
            staging.endpoint,
            "https://dev.createrington.com/api/launcher/updates/{{target}}-{{arch}}/{{current_version}}"
        );
        assert_eq!(staging.public_key, "key");

        let production = update_source_for(
            Channel::Production,
            "https://createrington.com",
            Some("key"),
        )
        .unwrap();
        assert!(production
            .endpoint
            .starts_with("https://createrington.com/api/launcher/updates/"));
    }

    #[test]
    fn apply_page_is_on_the_app_of_this_build() {
        let url = apply_url();
        assert!(url.starts_with(api_base_url().trim_end_matches('/')));
        assert!(url.ends_with("/apply-to-join"));
        assert!(!url.ends_with("//apply-to-join"));
    }

    #[test]
    fn launcher_info_serialises_for_the_ui() {
        let value = serde_json::to_value(launcher_info()).unwrap();
        assert!(value["version"].is_string());
        assert!(value["apiBaseUrl"].is_string());
        assert!(["dev", "staging", "production"].contains(&value["channel"].as_str().unwrap()));
    }
}
