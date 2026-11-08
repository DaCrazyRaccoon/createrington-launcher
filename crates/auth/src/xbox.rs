use std::time::Duration;

use reqwest::{Client, StatusCode};
use serde::Deserialize;
use serde_json::json;

use crate::error::{log_service_failure, AuthError, XstsError};

pub(crate) const USER_AUTHENTICATE_URL: &str = "https://user.auth.xboxlive.com/user/authenticate";
pub(crate) const XSTS_AUTHORIZE_URL: &str = "https://xsts.auth.xboxlive.com/xsts/authorize";
const MINECRAFT_RELYING_PARTY: &str = "rp://api.minecraftservices.com/";
const SERVICE: &str = "Xbox Live";

pub struct UserToken {
    pub token: String,
    /// How long Xbox Live said it lasts, zero when it did not say.
    pub lifetime: Duration,
}

pub struct XstsToken {
    pub token: String,
    pub user_hash: String,
    /// How long Xbox Live said it lasts, zero when it did not say.
    pub lifetime: Duration,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct TokenResponse {
    token: String,
    display_claims: DisplayClaims,
    #[serde(default)]
    issue_instant: Option<String>,
    #[serde(default)]
    not_after: Option<String>,
}

impl TokenResponse {
    /// Counted between the two times Xbox Live gave, so a wrong clock on either side does not shorten or stretch it.
    fn lifetime(&self) -> Duration {
        let parse = |time: &Option<String>| {
            chrono::DateTime::parse_from_rfc3339(time.as_deref()?)
                .ok()
                .map(|time| time.timestamp())
        };
        match (parse(&self.issue_instant), parse(&self.not_after)) {
            (Some(issued), Some(ends)) if ends > issued => {
                Duration::from_secs(u64::try_from(ends - issued).unwrap_or(0))
            }
            _ => Duration::ZERO,
        }
    }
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

pub async fn authenticate(
    http: &Client,
    url: &str,
    microsoft_token: &str,
) -> Result<UserToken, AuthError> {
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
    Ok(UserToken {
        lifetime: user.lifetime(),
        token: user.token,
    })
}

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
    let lifetime = xsts.lifetime();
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
        lifetime,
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
        assert_eq!(response.lifetime(), Duration::from_secs(14 * 24 * 60 * 60));
    }

    #[test]
    fn lifetime_is_read_from_xbox_times_with_seven_digit_fractions() {
        let body = r#"{"IssueInstant":"2026-11-08T19:27:11.1234567Z","NotAfter":"2026-11-09T11:27:11.1234567Z","Token":"t","DisplayClaims":{"xui":[{"uhs":"h"}]}}"#;
        let response: TokenResponse = serde_json::from_str(body).unwrap();
        assert_eq!(response.lifetime(), Duration::from_secs(16 * 60 * 60));
    }

    #[test]
    fn missing_or_backward_times_give_no_lifetime() {
        let missing = r#"{"Token":"t","DisplayClaims":{"xui":[]}}"#;
        let response: TokenResponse = serde_json::from_str(missing).unwrap();
        assert_eq!(response.lifetime(), Duration::ZERO);
        let backward = r#"{"IssueInstant":"2026-11-09T00:00:00Z","NotAfter":"2026-11-08T00:00:00Z","Token":"t","DisplayClaims":{"xui":[]}}"#;
        let response: TokenResponse = serde_json::from_str(backward).unwrap();
        assert_eq!(response.lifetime(), Duration::ZERO);
    }
}
