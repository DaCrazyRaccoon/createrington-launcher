use std::time::Duration;

use reqwest::{Client, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    error::{log_service_failure, AuthError},
    membership::Membership,
    xbox::XstsToken,
};

pub(crate) const LOGIN_URL: &str =
    "https://api.minecraftservices.com/authentication/login_with_xbox";
pub(crate) const PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
pub(crate) const JOIN_URL: &str = "https://sessionserver.mojang.com/session/minecraft/join";
const SERVICE: &str = "Minecraft";
/// A Minecraft token lasts a day; a longer lifetime from Mojang is cut to it, so an absurd one cannot overflow the clock.
const LONGEST_LIFETIME: Duration = Duration::from_secs(24 * 60 * 60);

/// The signed-in player as the UI sees them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    pub uuid: String,
    pub skin_url: Option<String>,
    /// What the main app last said about the player, this run or an earlier one: `Unknown` when it never answered for this account.
    pub membership: Membership,
    /// False when the app could not be asked the last time, so the player runs on the remembered verdict.
    pub app_reachable: bool,
    /// True when Microsoft could not be reached the last time, so the player runs on the stored profile and on the stored Minecraft token while it lasts.
    pub offline: bool,
}

pub struct MinecraftToken {
    pub access_token: String,
    pub lifetime: Duration,
}

#[derive(Deserialize)]
struct LoginResponse {
    access_token: String,
    expires_in: u64,
}

impl From<LoginResponse> for MinecraftToken {
    fn from(login: LoginResponse) -> Self {
        Self {
            access_token: login.access_token,
            lifetime: Duration::from_secs(login.expires_in).min(LONGEST_LIFETIME),
        }
    }
}

#[derive(Deserialize)]
struct ProfileResponse {
    id: String,
    name: String,
    #[serde(default)]
    skins: Vec<Skin>,
}

#[derive(Deserialize)]
struct JoinRefusal {
    error: String,
}

#[derive(Deserialize)]
struct Skin {
    state: String,
    url: String,
}

impl From<ProfileResponse> for Profile {
    fn from(response: ProfileResponse) -> Self {
        let skin_url = response
            .skins
            .into_iter()
            .find(|skin| skin.state == "ACTIVE")
            .map(|skin| match skin.url.strip_prefix("http://") {
                Some(rest) => format!("https://{rest}"),
                None => skin.url,
            });
        Self {
            name: response.name,
            uuid: response.id,
            skin_url,
            membership: Membership::Unknown,
            app_reachable: false,
            offline: false,
        }
    }
}

pub async fn login(
    http: &Client,
    url: &str,
    xsts: &XstsToken,
) -> Result<MinecraftToken, AuthError> {
    let response = http
        .post(url)
        .json(&json!({
            "identityToken": format!("XBL3.0 x={};{}", xsts.user_hash, xsts.token),
        }))
        .send()
        .await?;
    if !response.status().is_success() {
        return Err(AuthError::service(SERVICE, response).await);
    }
    let login: LoginResponse = response.json().await?;
    Ok(login.into())
}

/// `NotOwned` when the account has no Minecraft.
pub async fn profile(http: &Client, url: &str, access_token: &str) -> Result<Profile, AuthError> {
    let response = http.get(url).bearer_auth(access_token).send().await?;
    match response.status() {
        StatusCode::NOT_FOUND => Err(AuthError::NotOwned),
        status if !status.is_success() => Err(AuthError::service(SERVICE, response).await),
        _ => Ok(response.json::<ProfileResponse>().await?.into()),
    }
}

/// Proves the player's identity to the server `server_id`, the way the game does on joining one.
pub async fn join(
    http: &Client,
    url: &str,
    access_token: &str,
    uuid: &str,
    server_id: &str,
) -> Result<(), AuthError> {
    let response = http
        .post(url)
        .json(&json!({
            "accessToken": access_token,
            "selectedProfile": uuid,
            "serverId": server_id,
        }))
        .send()
        .await?;
    let status = response.status();
    if status.is_success() {
        return Ok(());
    }
    let body = response.text().await.unwrap_or_default();
    log_service_failure(SERVICE, status.as_u16(), &body);
    Err(join_refusal(&body).unwrap_or(AuthError::Service {
        service: SERVICE,
        status: status.as_u16(),
    }))
}

fn join_refusal(body: &str) -> Option<AuthError> {
    let refusal: JoinRefusal = serde_json::from_str(body).ok()?;
    match refusal.error.as_str() {
        "InsufficientPrivilegesException" => Some(AuthError::MultiplayerDisabled),
        "UserBannedException" => Some(AuthError::MultiplayerBanned),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROFILE: &str = r#"{
        "id": "0123456789abcdef0123456789abcdef",
        "name": "saunhardy",
        "skins": [
            {"id": "1", "state": "INACTIVE", "url": "http://textures.minecraft.net/texture/old", "variant": "CLASSIC"},
            {"id": "2", "state": "ACTIVE", "url": "http://textures.minecraft.net/texture/current", "variant": "SLIM"}
        ],
        "capes": []
    }"#;

    #[test]
    fn an_absurd_lifetime_from_mojang_is_cut_short_instead_of_overflowing_the_clock() {
        let token: MinecraftToken = serde_json::from_str::<LoginResponse>(
            r#"{"access_token":"token","expires_in":18446744073709551615}"#,
        )
        .unwrap()
        .into();

        assert_eq!(token.lifetime, LONGEST_LIFETIME);
    }

    #[test]
    fn profile_uses_the_active_skin_over_https() {
        let profile: Profile = serde_json::from_str::<ProfileResponse>(PROFILE)
            .unwrap()
            .into();
        assert_eq!(profile.name, "saunhardy");
        assert_eq!(profile.uuid, "0123456789abcdef0123456789abcdef");
        assert_eq!(
            profile.skin_url.as_deref(),
            Some("https://textures.minecraft.net/texture/current")
        );
    }

    #[test]
    fn join_refusal_for_the_account_is_told_apart_from_a_failed_request() {
        let disabled =
            r#"{"error":"InsufficientPrivilegesException","path":"/session/minecraft/join"}"#;
        assert!(matches!(
            join_refusal(disabled),
            Some(AuthError::MultiplayerDisabled)
        ));
        let banned = r#"{"error":"UserBannedException","path":"/session/minecraft/join"}"#;
        assert!(matches!(
            join_refusal(banned),
            Some(AuthError::MultiplayerBanned)
        ));
        let invalid_token =
            r#"{"error":"ForbiddenOperationException","errorMessage":"Invalid token"}"#;
        assert!(join_refusal(invalid_token).is_none());
        assert!(join_refusal("").is_none());
    }

    #[test]
    fn profile_without_skins_has_no_skin_url() {
        let profile: Profile =
            serde_json::from_str::<ProfileResponse>(r#"{"id":"abc","name":"Steve"}"#)
                .unwrap()
                .into();
        assert_eq!(profile.skin_url, None);
    }

    #[test]
    fn profile_reaches_the_ui_in_camel_case_without_a_token() {
        let profile = Profile {
            name: "Steve".into(),
            uuid: "abc".into(),
            skin_url: None,
            membership: Membership::NotAMember,
            app_reachable: true,
            offline: false,
        };
        let value = serde_json::to_value(profile).unwrap();
        let mut keys: Vec<_> = value.as_object().unwrap().keys().cloned().collect();
        keys.sort();
        assert_eq!(
            keys,
            [
                "appReachable",
                "membership",
                "name",
                "offline",
                "skinUrl",
                "uuid"
            ]
        );
        assert_eq!(value["membership"], "not-a-member");
    }
}
