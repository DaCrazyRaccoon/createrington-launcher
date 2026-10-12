use base64::Engine;
use serde::Deserialize;

/// Where the session server answers about a profile, followed by the account's ID.
pub(crate) const SESSION_PROFILE_URL: &str =
    "https://sessionserver.mojang.com/session/minecraft/profile/";
const TEXTURES_PROPERTY: &str = "textures";
const UUID_LENGTH: usize = 32;

#[derive(Deserialize)]
struct SessionProfile {
    #[serde(default)]
    properties: Vec<Property>,
}

#[derive(Deserialize)]
struct Property {
    name: String,
    value: String,
}

#[derive(Deserialize)]
struct Textures {
    #[serde(default)]
    textures: TextureSet,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "UPPERCASE")]
struct TextureSet {
    skin: Option<Texture>,
}

#[derive(Deserialize)]
struct Texture {
    url: String,
}

/// Whether a text is the ID of a Minecraft account, as a server's status sample writes it. The all-zero ID is none: servers put it on the lines of text they show in the sample.
pub(crate) fn is_uuid(text: &str) -> bool {
    text.len() == UUID_LENGTH
        && text.bytes().all(|byte| byte.is_ascii_hexdigit())
        && text.bytes().any(|byte| byte != b'0')
}

/// The address of the skin of the player with this ID, asked from the session server at `profile_url`. `None` for a player it does not know or one without a skin. An answer that says nothing about the player, such as a rate limit, is an error.
pub(crate) async fn skin_url(
    client: &reqwest::Client,
    profile_url: &str,
    uuid: &str,
) -> Result<Option<String>, reqwest::Error> {
    let response = client.get(format!("{profile_url}{uuid}")).send().await?;
    if matches!(
        response.status(),
        reqwest::StatusCode::NO_CONTENT | reqwest::StatusCode::NOT_FOUND
    ) {
        return Ok(None);
    }
    let text = response.error_for_status()?.text().await?;
    Ok(skin_in(&text))
}

fn skin_in(profile_json: &str) -> Option<String> {
    let profile: SessionProfile = serde_json::from_str(profile_json).ok()?;
    let encoded = profile
        .properties
        .into_iter()
        .find(|property| property.name == TEXTURES_PROPERTY)?
        .value;
    let decoded = base64::engine::general_purpose::STANDARD
        .decode(encoded)
        .ok()?;
    let textures: Textures = serde_json::from_slice(&decoded).ok()?;
    let url = textures.textures.skin?.url;
    Some(match url.strip_prefix("http://") {
        Some(rest) => format!("https://{rest}"),
        None => url,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile_with(textures: &str) -> String {
        let encoded = base64::engine::general_purpose::STANDARD.encode(textures);
        format!(
            r#"{{"id":"069a79f444e94726a5befca90e38aaf5","name":"matej","properties":[{{"name":"other","value":"x"}},{{"name":"textures","value":"{encoded}"}}]}}"#
        )
    }

    #[test]
    fn the_skin_is_read_out_of_the_textures_property_over_https() {
        let profile = profile_with(
            r#"{"timestamp":1,"profileId":"069a79f444e94726a5befca90e38aaf5","profileName":"matej","textures":{"SKIN":{"url":"http://textures.minecraft.net/texture/abc"},"CAPE":{"url":"http://textures.minecraft.net/texture/cape"}}}"#,
        );
        assert_eq!(
            skin_in(&profile).as_deref(),
            Some("https://textures.minecraft.net/texture/abc")
        );
    }

    #[test]
    fn a_profile_without_a_skin_or_with_broken_textures_has_none() {
        assert_eq!(skin_in(&profile_with(r#"{"textures":{}}"#)), None);
        assert_eq!(skin_in(&profile_with("not json")), None);
        assert_eq!(skin_in(r#"{"id":"x","name":"y"}"#), None);
        assert_eq!(skin_in("{"), None);
    }

    #[test]
    fn only_32_hex_digits_that_are_not_all_zero_are_an_account_id() {
        assert!(is_uuid("069a79f444e94726a5befca90e38aaf5"));
        assert!(!is_uuid("069a79f4-44e9-4726-a5be-fca90e38aaf5"));
        assert!(!is_uuid("00000000000000000000000000000000"));
        assert!(!is_uuid("anonymous"));
        assert!(!is_uuid(""));
    }

    async fn fake_session_server(status_line: &'static str, body: String) -> String {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let port = listener.local_addr().unwrap().port();
        tokio::spawn(async move {
            while let Ok((mut stream, _)) = listener.accept().await {
                let mut request = [0u8; 4096];
                let _ = stream.read(&mut request).await;
                let response = format!(
                    "HTTP/1.1 {status_line}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
                let _ = stream.write_all(response.as_bytes()).await;
            }
        });
        format!("http://127.0.0.1:{port}/profile/")
    }

    #[tokio::test]
    async fn a_player_without_a_profile_has_no_skin_and_a_server_error_is_no_answer() {
        let client = reqwest::Client::new();
        let uuid = "069a79f444e94726a5befca90e38aaf5";

        let profile = profile_with(
            r#"{"textures":{"SKIN":{"url":"http://textures.minecraft.net/texture/abc"}}}"#,
        );
        let known = fake_session_server("200 OK", profile).await;
        assert_eq!(
            skin_url(&client, &known, uuid).await.unwrap().as_deref(),
            Some("https://textures.minecraft.net/texture/abc")
        );

        let unknown = fake_session_server("204 No Content", String::new()).await;
        assert_eq!(skin_url(&client, &unknown, uuid).await.unwrap(), None);

        let limited = fake_session_server("429 Too Many Requests", String::new()).await;
        assert!(skin_url(&client, &limited, uuid).await.is_err());

        let down = fake_session_server("503 Service Unavailable", String::new()).await;
        assert!(skin_url(&client, &down, uuid).await.is_err());
    }
}
