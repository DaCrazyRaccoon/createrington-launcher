use std::{future::Future, pin::Pin};

use serde::{Deserialize, Serialize};

use crate::{client::ApiClient, error::ApiError};

const CHALLENGE_PATH: &str = "/api/launcher/auth/challenge";
const VERIFY_PATH: &str = "/api/launcher/auth/verify";
const REFRESH_PATH: &str = "/api/launcher/auth/refresh";
const LOGOUT_PATH: &str = "/api/launcher/auth/logout";

/// A one-time server id the player joins at Mojang to prove who they are.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Challenge {
    pub server_id: String,
}

/// A launcher session of the main app. Holds tokens, so it has no `Debug`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionData {
    pub access_token: String,
    /// Lifetime of the access token in seconds.
    pub expires_in: u64,
    /// Replaces the refresh token that was used to get this session.
    pub refresh_token: String,
    pub player: Player,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Player {
    pub minecraft_uuid: String,
    pub minecraft_username: String,
}

/// The player's session with the app, for a request outside `ApiClient`: a download of a file the app serves itself.
pub trait AppSession: Send + Sync {
    /// The bearer for a request to the app, renewed when the last one has run out. `None` while nobody is signed in at the app.
    fn bearer(&self) -> Pin<Box<dyn Future<Output = Option<String>> + Send + '_>>;

    /// The app did not take `bearer`. The next one is renewed, unless another call has renewed it already.
    fn refused<'a>(&'a self, bearer: &'a str) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>>;
}

#[derive(Serialize)]
struct NoBody {}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct VerifyBody<'a> {
    username: &'a str,
    server_id: &'a str,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct RefreshTokenBody<'a> {
    refresh_token: &'a str,
}

impl ApiClient {
    pub async fn challenge(&self) -> Result<Challenge, ApiError> {
        self.post(CHALLENGE_PATH, &NoBody {}).await
    }

    /// Exchanges a server id the player has joined at Mojang for a session.
    pub async fn verify(&self, username: &str, server_id: &str) -> Result<SessionData, ApiError> {
        let body = VerifyBody {
            username,
            server_id,
        };
        self.post(VERIFY_PATH, &body).await
    }

    pub async fn refresh(&self, refresh_token: &str) -> Result<SessionData, ApiError> {
        self.post(REFRESH_PATH, &RefreshTokenBody { refresh_token })
            .await
    }

    pub async fn logout(&self, refresh_token: &str) -> Result<(), ApiError> {
        self.send(LOGOUT_PATH, &RefreshTokenBody { refresh_token })
            .await
            .map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{client::tests::serve, error::ErrorCode};

    const SESSION: &str = r#"{"success":true,"data":{"accessToken":"access","expiresIn":900,"refreshToken":"refresh-2","player":{"minecraftUuid":"01234567-89ab-cdef-0123-456789abcdef","minecraftUsername":"saunhardy"}}}"#;

    #[tokio::test]
    async fn challenge_returns_the_server_id() {
        let body = r#"{"success":true,"data":{"serverId":"abc123","expiresIn":60}}"#;
        let (api, request) = serve(200, body).await;

        let challenge = api.challenge().await.ok().unwrap();
        assert_eq!(challenge.server_id, "abc123");
        let request = request.await.unwrap();
        assert!(request.starts_with("POST /api/launcher/auth/challenge "));
        assert!(request.ends_with("{}"));
    }

    #[tokio::test]
    async fn verify_sends_the_claim_and_reads_the_session() {
        let (api, request) = serve(200, SESSION).await;

        let session = api.verify("saunhardy", "abc123").await.ok().unwrap();
        assert_eq!(session.access_token, "access");
        assert_eq!(session.expires_in, 900);
        assert_eq!(session.refresh_token, "refresh-2");
        assert_eq!(session.player.minecraft_username, "saunhardy");

        let request = request.await.unwrap();
        assert!(request.starts_with("POST /api/launcher/auth/verify "));
        assert!(request.ends_with(r#"{"username":"saunhardy","serverId":"abc123"}"#));
    }

    #[tokio::test]
    async fn refresh_sends_the_refresh_token() {
        let (api, request) = serve(200, SESSION).await;

        assert!(api.refresh("refresh-1").await.is_ok());
        let request = request.await.unwrap();
        assert!(request.starts_with("POST /api/launcher/auth/refresh "));
        assert!(request.ends_with(r#"{"refreshToken":"refresh-1"}"#));
    }

    #[tokio::test]
    async fn refusal_keeps_the_code_of_the_app() {
        let body = r#"{"success":false,"message":"This player is banned","error":{"message":"This player is banned","statusCode":403,"code":"BANNED"}}"#;
        let (api, _request) = serve(403, body).await;

        let Err(error) = api.refresh("refresh-1").await else {
            panic!("the refresh must be refused");
        };
        assert_eq!(error.code(), Some(ErrorCode::Banned));
        assert!(matches!(error, ApiError::Refused { status: 403, .. }));
    }

    #[tokio::test]
    async fn logout_needs_no_data_in_the_answer() {
        let body = r#"{"success":true,"message":"Logged out successfully"}"#;
        let (api, request) = serve(200, body).await;

        assert!(api.logout("refresh-1").await.is_ok());
        assert!(request
            .await
            .unwrap()
            .starts_with("POST /api/launcher/auth/logout "));
    }
}
