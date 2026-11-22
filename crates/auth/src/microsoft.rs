use reqwest::Client;
use serde::Deserialize;

use crate::error::{log_service_failure, AuthError};

const SERVICE: &str = "Microsoft";
const MSA_AUTHORITY: &str = "https://login.microsoftonline.com/consumers/oauth2/v2.0";
const MSA_SCOPE: &str = "XboxLive.signin offline_access";

#[derive(Deserialize)]
pub(crate) struct Tokens {
    pub access_token: String,
    pub refresh_token: String,
}

#[derive(Deserialize)]
struct TokenError {
    error: String,
    error_description: Option<String>,
}

pub(crate) fn authorize_url(
    client_id: &str,
    redirect_uri: &str,
    challenge: &str,
    state: &str,
) -> String {
    let query = url::form_urlencoded::Serializer::new(String::new())
        .append_pair("client_id", client_id)
        .append_pair("response_type", "code")
        .append_pair("response_mode", "query")
        .append_pair("redirect_uri", redirect_uri)
        .append_pair("scope", MSA_SCOPE)
        .append_pair("prompt", "select_account")
        .append_pair("code_challenge", challenge)
        .append_pair("code_challenge_method", "S256")
        .append_pair("state", state)
        .finish();
    format!("{MSA_AUTHORITY}/authorize?{query}")
}

/// Where Microsoft hands out tokens for a code or a refresh token.
pub(crate) fn token_url() -> String {
    format!("{MSA_AUTHORITY}/token")
}

pub(crate) async fn exchange_code(
    http: &Client,
    token_url: &str,
    client_id: &str,
    redirect_uri: &str,
    code: &str,
    verifier: &str,
) -> Result<Tokens, AuthError> {
    let form = [
        ("client_id", client_id),
        ("grant_type", "authorization_code"),
        ("code", code),
        ("redirect_uri", redirect_uri),
        ("code_verifier", verifier),
        ("scope", MSA_SCOPE),
    ];
    match request_tokens(http, token_url, &form).await? {
        Ok(tokens) => Ok(tokens),
        Err((_, refusal)) => Err(AuthError::Denied {
            error: refusal.error,
            description: refusal.error_description,
        }),
    }
}

pub(crate) async fn refresh(
    http: &Client,
    token_url: &str,
    client_id: &str,
    refresh_token: &str,
) -> Result<Tokens, AuthError> {
    let form = [
        ("client_id", client_id),
        ("grant_type", "refresh_token"),
        ("refresh_token", refresh_token),
        ("scope", MSA_SCOPE),
    ];
    match request_tokens(http, token_url, &form).await? {
        Ok(tokens) => Ok(tokens),
        Err((_, refusal)) if is_dead_grant(&refusal.error) => {
            log::info!("stored sign-in is no longer valid ({})", refusal.error);
            Err(AuthError::SessionExpired)
        }
        Err((status, refusal)) => {
            log::warn!(
                "{SERVICE} refused the refresh with {status}: {}: {}",
                refusal.error,
                refusal.error_description.as_deref().unwrap_or_default()
            );
            Err(AuthError::Service {
                service: SERVICE,
                status,
            })
        }
    }
}

fn is_dead_grant(error: &str) -> bool {
    matches!(error, "invalid_grant" | "interaction_required")
}

async fn request_tokens(
    http: &Client,
    token_url: &str,
    form: &[(&str, &str)],
) -> Result<Result<Tokens, (u16, TokenError)>, AuthError> {
    let response = http.post(token_url).form(form).send().await?;
    let status = response.status();
    if status.is_success() {
        return Ok(Ok(response.json().await?));
    }
    let body = response.text().await.unwrap_or_default();
    match serde_json::from_str::<TokenError>(&body) {
        Ok(refusal) if status.is_client_error() => Ok(Err((status.as_u16(), refusal))),
        _ => {
            log_service_failure(SERVICE, status.as_u16(), &body);
            Err(AuthError::Service {
                service: SERVICE,
                status: status.as_u16(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use url::Url;

    use super::*;

    #[test]
    fn authorize_url_carries_the_whole_request() {
        let url = authorize_url("client", "http://localhost:51234", "challenge", "state-1");
        let url = Url::parse(&url).unwrap();
        assert_eq!(url.host_str(), Some("login.microsoftonline.com"));
        assert_eq!(url.path(), "/consumers/oauth2/v2.0/authorize");

        let query: HashMap<_, _> = url.query_pairs().into_owned().collect();
        assert_eq!(query["client_id"], "client");
        assert_eq!(query["response_type"], "code");
        assert_eq!(query["redirect_uri"], "http://localhost:51234");
        assert_eq!(query["scope"], "XboxLive.signin offline_access");
        assert_eq!(query["prompt"], "select_account");
        assert_eq!(query["code_challenge"], "challenge");
        assert_eq!(query["code_challenge_method"], "S256");
        assert_eq!(query["state"], "state-1");
        assert!(!query.contains_key("client_secret"));
    }

    #[test]
    fn only_a_dead_grant_ends_the_session() {
        assert!(is_dead_grant("invalid_grant"));
        assert!(is_dead_grant("interaction_required"));
        assert!(!is_dead_grant("temporarily_unavailable"));
        assert!(!is_dead_grant("invalid_client"));
    }
}
