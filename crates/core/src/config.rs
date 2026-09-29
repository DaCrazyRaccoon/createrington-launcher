use serde::Serialize;

pub const MSA_AUTHORITY: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
pub const MSA_SCOPE: &str = "XboxLive.signin offline_access";

const DEFAULT_API_BASE_URL: &str = "http://localhost:5001";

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
    pub api_base_url: &'static str,
}

pub fn launcher_info() -> LauncherInfo {
    LauncherInfo {
        version: env!("CARGO_PKG_VERSION"),
        api_base_url: api_base_url(),
    }
}
