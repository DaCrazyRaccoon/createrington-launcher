use std::time::Duration;

use reqwest::{header::CONTENT_TYPE, Client, StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::{
    error::{log_service_failure, AuthError},
    lifetime::LONGEST_SESSION,
    membership::Membership,
    xbox::XstsToken,
};

pub(crate) const LOGIN_URL: &str =
    "https://api.minecraftservices.com/authentication/login_with_xbox";
pub(crate) const PROFILE_URL: &str = "https://api.minecraftservices.com/minecraft/profile";
pub(crate) const JOIN_URL: &str = "https://sessionserver.mojang.com/session/minecraft/join";
pub(crate) const SKINS_URL: &str = "https://api.minecraftservices.com/minecraft/profile/skins";
const SERVICE: &str = "Minecraft";
const LONGEST_TEXTURE: usize = 64;

/// Whether `text` can name a texture on Mojang's servers: lowercase hex, 64 characters at most.
pub fn is_texture(text: &str) -> bool {
    !text.is_empty()
        && text.len() <= LONGEST_TEXTURE
        && text
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// The texture the address of a skin names, `None` when its last part is not one.
pub fn texture_of(url: &str) -> Option<&str> {
    let last = url.rsplit('/').next()?;
    is_texture(last).then_some(last)
}

/// The arms a skin is drawn with: four pixels wide, or three.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum SkinVariant {
    #[default]
    Classic,
    Slim,
}

impl SkinVariant {
    const fn name(self) -> &'static str {
        match self {
            Self::Classic => "classic",
            Self::Slim => "slim",
        }
    }

    fn named(name: &str) -> Self {
        if name.eq_ignore_ascii_case("slim") {
            Self::Slim
        } else {
            Self::Classic
        }
    }
}

/// The signed-in player as the UI sees them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub name: String,
    pub uuid: String,
    pub skin_url: Option<String>,
    /// The texture `skin_url` names, by which a skin is told from another.
    pub skin_texture: Option<String>,
    pub skin_variant: SkinVariant,
    /// What the main app last said about the player, this run or an earlier one: `Unknown` when it never answered for this account.
    pub membership: Membership,
    /// False when the app could not be asked the last time, so the player runs on the remembered verdict.
    pub app_reachable: bool,
    /// True when Microsoft could not be reached the last time, so the player runs on the stored profile and on the stored Minecraft token while it lasts.
    pub offline: bool,
}

pub(crate) struct MinecraftToken {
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
            lifetime: Duration::from_secs(login.expires_in).min(LONGEST_SESSION),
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
    #[serde(default)]
    variant: String,
}

impl From<ProfileResponse> for Profile {
    fn from(response: ProfileResponse) -> Self {
        let active = response
            .skins
            .into_iter()
            .find(|skin| skin.state == "ACTIVE");
        let skin_variant = active
            .as_ref()
            .map(|skin| SkinVariant::named(&skin.variant))
            .unwrap_or_default();
        let skin_url = active.map(|skin| match skin.url.strip_prefix("http://") {
            Some(rest) => format!("https://{rest}"),
            None => skin.url,
        });
        Self {
            name: response.name,
            uuid: response.id,
            skin_texture: skin_url.as_deref().and_then(texture_of).map(str::to_owned),
            skin_url,
            skin_variant,
            membership: Membership::Unknown,
            app_reachable: false,
            offline: false,
        }
    }
}

pub(crate) async fn login(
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
pub(crate) async fn profile(
    http: &Client,
    url: &str,
    access_token: &str,
) -> Result<Profile, AuthError> {
    let response = http.get(url).bearer_auth(access_token).send().await?;
    match response.status() {
        StatusCode::NOT_FOUND => Err(AuthError::NotOwned),
        status if !status.is_success() => Err(AuthError::service(SERVICE, response).await),
        _ => Ok(response.json::<ProfileResponse>().await?.into()),
    }
}

/// Puts the picture `png` on the account as its skin and answers the profile that wears it. `urls` are where skins are sent and where the profile is read. `SkinRefused` when Minecraft does not take the picture, `SkinTooOften` when it was changed too often.
pub(crate) async fn change_skin(
    http: &Client,
    urls: (&str, &str),
    access_token: &str,
    png: &[u8],
    variant: SkinVariant,
) -> Result<Profile, AuthError> {
    let (skins_url, profile_url) = urls;
    let boundary = boundary()?;
    let response = http
        .post(skins_url)
        .bearer_auth(access_token)
        .header(
            CONTENT_TYPE,
            format!("multipart/form-data; boundary={boundary}"),
        )
        .body(skin_form(&boundary, png, variant))
        .send()
        .await?;
    match response.status() {
        StatusCode::BAD_REQUEST => {
            let body = response.text().await.unwrap_or_default();
            log_service_failure(SERVICE, StatusCode::BAD_REQUEST.as_u16(), &body);
            Err(AuthError::SkinRefused)
        }
        StatusCode::TOO_MANY_REQUESTS => Err(AuthError::SkinTooOften),
        status if !status.is_success() => Err(AuthError::service(SERVICE, response).await),
        _ => match serde_json::from_slice::<ProfileResponse>(&response.bytes().await?) {
            Ok(changed) => Ok(changed.into()),
            Err(_) => profile(http, profile_url, access_token).await,
        },
    }
}

fn boundary() -> Result<String, AuthError> {
    let mut random = [0u8; 16];
    getrandom::fill(&mut random).map_err(|_| AuthError::Random)?;
    let hex: String = random.iter().map(|byte| format!("{byte:02x}")).collect();
    Ok(format!("launcher-{hex}"))
}

fn skin_form(boundary: &str, png: &[u8], variant: SkinVariant) -> Vec<u8> {
    let mut form = format!(
        "--{boundary}\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\n{}\r\n--{boundary}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n",
        variant.name()
    )
    .into_bytes();
    form.extend_from_slice(png);
    form.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
    form
}

/// Proves the player's identity to the server `server_id`, the way the game does on joining one.
pub(crate) async fn join(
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

        assert_eq!(token.lifetime, LONGEST_SESSION);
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
        assert_eq!(profile.skin_texture, None);
        assert_eq!(profile.skin_variant, SkinVariant::Slim);
    }

    #[test]
    fn a_texture_is_read_from_the_end_of_a_skin_address() {
        assert_eq!(
            texture_of("https://textures.minecraft.net/texture/31f477eb"),
            Some("31f477eb")
        );
        assert_eq!(texture_of("https://example.com/skin.png"), None);
        assert_eq!(texture_of("https://example.com/"), None);
        assert!(!is_texture("31F477EB"));
        assert!(!is_texture(&"a".repeat(65)));

        let wears: Profile = serde_json::from_str::<ProfileResponse>(
            r#"{"id":"abc","name":"Steve","skins":[{"state":"ACTIVE","url":"http://textures.minecraft.net/texture/31f477eb"}]}"#,
        )
        .unwrap()
        .into();
        assert_eq!(wears.skin_texture.as_deref(), Some("31f477eb"));
    }

    #[test]
    fn skin_form_carries_the_arms_and_the_picture_between_its_boundaries() {
        let form = skin_form("edge", b"\x89PNG", SkinVariant::Slim);

        assert_eq!(
            form,
            b"--edge\r\nContent-Disposition: form-data; name=\"variant\"\r\n\r\nslim\r\n--edge\r\nContent-Disposition: form-data; name=\"file\"; filename=\"skin.png\"\r\nContent-Type: image/png\r\n\r\n\x89PNG\r\n--edge--\r\n"
        );
    }

    #[test]
    fn two_forms_never_share_a_boundary() {
        assert_ne!(boundary().unwrap(), boundary().unwrap());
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
        assert_eq!(profile.skin_variant, SkinVariant::Classic);
    }

    #[test]
    fn profile_reaches_the_ui_in_camel_case_without_a_token() {
        let profile = Profile {
            name: "Steve".into(),
            uuid: "abc".into(),
            skin_url: None,
            skin_texture: None,
            skin_variant: SkinVariant::Slim,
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
                "skinTexture",
                "skinUrl",
                "skinVariant",
                "uuid"
            ]
        );
        assert_eq!(value["membership"], "not-a-member");
        assert_eq!(value["skinVariant"], "slim");
    }
}
