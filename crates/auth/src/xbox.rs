use reqwest::{Client, StatusCode};
use serde::Deserialize;
use serde_json::json;

use crate::error::{log_service_failure, AuthError, XstsError};

pub(crate) const USER_AUTHENTICATE_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
pub(crate) const XSTS_AUTHORIZE_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MINECRAFT_RELYING_PARTY: &str = "rp://api.minecraftservices.com/";
const SERVICE: &str = "Xbox Live";

pub struct XstsToken {
    pub token: String,
    pub user_hash: String,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct TokenResponse {
    token: String,
    display_claims: DisplayClaims,
}

#[derive(Deserialize)]
struct DisplayClaims {
    xui: Vec<UserClaim>,
}

#[derive(Deserialize)]
struct UserClaim {
    uhs: String,
}

#[derive(Deserialize)]
struct Refusal {
    #[serde(rename = "XErr")]
    code: u64,
}

/// Signs the Microsoft account in at Xbox Live, at `url`. The answer is the user token XSTS takes.
pub async fn authenticate(
    http: &Client,
    url: &str,
    microsoft_token: &str,
) -> Result<String, AuthError> {
    let user = http
        .post(url)
        .json(&json!({
            "Properties": {
                "AuthMethod": "RPS",
                "SiteName": "user.auth.xboxlive.com",
                "RpsTicket": format!("d={microsoft_token}"),
            },
            "RelyingParty": "http://auth.xboxlive.com",
            "TokenType": "JWT",
        }))
        .send()
        .await?;
    if !user.status().is_success() {
        return Err(AuthError::service(SERVICE, user).await);
    }
    let user: TokenResponse = user.json().await?;
    Ok(user.token)
}

/// Asks XSTS at `url` for the token Minecraft takes.
pub async fn authorize(http: &Client, url: &str, user_token: &str) -> Result<XstsToken, AuthError> {
    let xsts = http
        .post(url)
        .json(&json!({
            "Properties": {
                "SandboxId": "RETAIL",
                "UserTokens": [user_token],
            },
            "RelyingParty": MINECRAFT_RELYING_PARTY,
            "TokenType": "JWT",
        }))
        .send()
        .await?;
    let status = xsts.status();
    if status == StatusCode::UNAUTHORIZED {
        let body = xsts.text().await?;
        log_service_failure(SERVICE, status.as_u16(), &body);
        return Err(refusal(&body).unwrap_or_else(|| unexpected(status)));
    }
    if !status.is_success() {
        return Err(AuthError::service(SERVICE, xsts).await);
    }

    let xsts: TokenResponse = xsts.json().await?;
    let user_hash = xsts
        .display_claims
        .xui
        .into_iter()
        .next()
        .map(|claim| claim.uhs)
        .ok_or_else(|| unexpected(status))?;
    Ok(XstsToken {
        token: xsts.token,
        user_hash,
    })
}

fn refusal(body: &str) -> Option<AuthError> {
    let refusal: Refusal = serde_json::from_str(body).ok()?;
    Some(XstsError::from_xerr(refusal.code).into())
}

fn unexpected(status: StatusCode) -> AuthError {
    AuthError::Service {
        service: SERVICE,
        status: status.as_u16(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refusal_body_maps_to_the_xsts_error() {
        let body = r#"{"Identity":"0","XErr":2148916238,"Message":"","Redirect":"https://start.ui.xboxlive.com/AddChildToFamily"}"#;
        assert!(matches!(
            refusal(body),
            Some(AuthError::Xsts(XstsError::ChildAccount))
        ));
    }

    #[test]
    fn body_without_a_code_is_not_a_refusal() {
        assert!(refusal("").is_none());
        assert!(refusal(r#"{"Message":"nope"}"#).is_none());
    }

    #[test]
    fn token_response_is_read_in_xbox_casing() {
        let body = r#"{"IssueInstant":"2026-09-29T10:00:00Z","NotAfter":"2026-10-13T10:00:00Z","Token":"token","DisplayClaims":{"xui":[{"uhs":"hash"}]}}"#;
        let response: TokenResponse = serde_json::from_str(body).unwrap();
        assert_eq!(response.token, "token");
        assert_eq!(response.display_claims.xui[0].uhs, "hash");
    }
}
