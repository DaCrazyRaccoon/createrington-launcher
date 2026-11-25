use std::{
    collections::HashMap,
    time::{Duration, Instant},
};

use base64::{engine::general_purpose::STANDARD, Engine};
use launcher_auth::{texture_of, SkinVariant};
use reqwest::{Client, StatusCode};
use serde::{de::DeserializeOwned, Deserialize};
use tokio::sync::Mutex;

use crate::error::SkinsError;

pub(crate) const NAMES_URL: &str = "https://api.mojang.com/users/profiles/minecraft";
pub(crate) const PROFILES_URL: &str = "https://sessionserver.mojang.com/session/minecraft/profile";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const KNOWN_FOR: Duration = Duration::from_secs(5 * 60);
const LONGEST_NAME: usize = 16;
const TEXTURES: &str = "textures";
const SLIM: &str = "slim";

#[derive(Deserialize)]
struct Named {
    id: String,
    name: String,
}

#[derive(Deserialize)]
struct Profile {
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
    textures: Worn,
}

#[derive(Default, Deserialize)]
struct Worn {
    #[serde(rename = "SKIN")]
    skin: Option<WornSkin>,
}

#[derive(Deserialize)]
struct WornSkin {
    url: String,
    #[serde(default)]
    metadata: Option<Metadata>,
}

#[derive(Deserialize)]
struct Metadata {
    #[serde(default)]
    model: Option<String>,
}

/// What Minecraft says a player wears: the name as the player writes it, the texture, and the arms it is drawn with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Wearing {
    pub name: String,
    pub texture: String,
    pub variant: SkinVariant,
}

/// The players of Minecraft, asked by name at Mojang. One is asked at a time, and an answer is kept for five minutes.
pub(crate) struct Players {
    names_url: String,
    profiles_url: String,
    known: Mutex<HashMap<String, (Instant, Wearing)>>,
}

impl Players {
    pub(crate) fn asked_at(names_url: &str, profiles_url: &str) -> Self {
        Self {
            names_url: names_url.to_owned(),
            profiles_url: profiles_url.to_owned(),
            known: Mutex::default(),
        }
    }

    /// What the player `name` wears. `NoSuchPlayer` when nobody goes by that name, `NoPlayerSkin` when the player has no skin of their own, `AskedTooOften` when Mojang holds requests back.
    pub(crate) async fn wearing(&self, http: &Client, name: &str) -> Result<Wearing, SkinsError> {
        let name = name.trim();
        if !is_player_name(name) {
            return Err(SkinsError::NoSuchPlayer);
        }
        let key = name.to_ascii_lowercase();
        let mut known = self.known.lock().await;
        known.retain(|_, (answered, _)| answered.elapsed() < KNOWN_FOR);
        if let Some((_, wearing)) = known.get(&key) {
            return Ok(wearing.clone());
        }
        let named: Named = asked(http, &format!("{}/{name}", self.names_url)).await?;
        if !is_player_id(&named.id) {
            return Err(SkinsError::NoSuchPlayer);
        }
        let profile: Profile = asked(http, &format!("{}/{}", self.profiles_url, named.id)).await?;
        let wearing = worn_by(named.name, &profile).ok_or(SkinsError::NoPlayerSkin)?;
        known.insert(key, (Instant::now(), wearing.clone()));
        Ok(wearing)
    }
}

fn is_player_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= LONGEST_NAME
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

fn is_player_id(id: &str) -> bool {
    !id.is_empty() && id.bytes().all(|byte| byte.is_ascii_hexdigit())
}

async fn asked<T: DeserializeOwned>(http: &Client, url: &str) -> Result<T, SkinsError> {
    let response = http
        .get(url)
        .timeout(REQUEST_TIMEOUT)
        .send()
        .await
        .map_err(SkinsError::Download)?;
    match response.status() {
        StatusCode::NOT_FOUND | StatusCode::NO_CONTENT => Err(SkinsError::NoSuchPlayer),
        StatusCode::TOO_MANY_REQUESTS => Err(SkinsError::AskedTooOften),
        _ => response
            .error_for_status()
            .map_err(SkinsError::Download)?
            .json()
            .await
            .map_err(SkinsError::Download),
    }
}

fn worn_by(name: String, profile: &Profile) -> Option<Wearing> {
    let property = profile
        .properties
        .iter()
        .find(|property| property.name == TEXTURES)?;
    let decoded = STANDARD.decode(&property.value).ok()?;
    let skin = serde_json::from_slice::<Textures>(&decoded)
        .ok()?
        .textures
        .skin?;
    let is_slim = skin.metadata.and_then(|metadata| metadata.model).as_deref() == Some(SLIM);
    Some(Wearing {
        name,
        texture: texture_of(&skin.url)?.to_owned(),
        variant: match is_slim {
            true => SkinVariant::Slim,
            false => SkinVariant::Classic,
        },
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use launcher_testing::Site;

    use super::*;

    pub(crate) const ID: &str = "069a79f444e94726a5befca90e38aaf5";

    /// The answer of the session server for a player who wears `texture` with the arms `model` names.
    pub(crate) fn profile_of(texture: &str, model: Option<&str>) -> String {
        let metadata = model
            .map(|model| format!(r#","metadata":{{"model":"{model}"}}"#))
            .unwrap_or_default();
        let textures = format!(
            r#"{{"textures":{{"SKIN":{{"url":"http://textures.minecraft.net/texture/{texture}"{metadata}}}}}}}"#
        );
        format!(
            r#"{{"id":"{ID}","name":"Notch","properties":[{{"name":"textures","value":"{}"}}]}}"#,
            STANDARD.encode(textures)
        )
    }

    pub(crate) fn named(site: &Site, asked: &str, written: &str) {
        site.page(
            &format!("/names/{asked}"),
            format!(r#"{{"id":"{ID}","name":"{written}"}}"#),
        );
    }

    fn players(site: &Site) -> Players {
        Players::asked_at(&site.url("/names"), &site.url("/profiles"))
    }

    #[tokio::test]
    async fn a_player_is_found_by_name_and_asked_for_once_in_a_while() {
        let site = Site::open().await;
        named(&site, "notch", "Notch");
        site.page(&format!("/profiles/{ID}"), profile_of("aa11", Some("slim")));
        let players = players(&site);

        let wearing = players.wearing(&Client::new(), " notch ").await.unwrap();

        assert_eq!(
            wearing,
            Wearing {
                name: "Notch".into(),
                texture: "aa11".into(),
                variant: SkinVariant::Slim,
            }
        );
        named(&site, "NOTCH", "Notch");
        let again = players.wearing(&Client::new(), "NOTCH").await.unwrap();
        assert_eq!(again, wearing);
        assert_eq!(site.targets().len(), 2);
    }

    #[tokio::test]
    async fn a_skin_without_a_model_has_classic_arms() {
        let site = Site::open().await;
        named(&site, "Notch", "Notch");
        site.page(&format!("/profiles/{ID}"), profile_of("bb22", None));

        let wearing = players(&site)
            .wearing(&Client::new(), "Notch")
            .await
            .unwrap();

        assert_eq!(wearing.variant, SkinVariant::Classic);
    }

    #[tokio::test]
    async fn a_name_nobody_has_or_nobody_could_have_says_so() {
        let site = Site::open().await;
        let players = players(&site);

        for name in ["Nobody", "", "not a name", "../profiles", &"a".repeat(17)] {
            let refused = players.wearing(&Client::new(), name).await.unwrap_err();
            assert!(matches!(refused, SkinsError::NoSuchPlayer), "{name}");
        }
        assert_eq!(site.targets(), ["/names/Nobody"]);
    }

    #[tokio::test]
    async fn a_player_without_a_skin_and_a_busy_mojang_say_so() {
        let site = Site::open().await;
        named(&site, "Bare", "Bare");
        site.page(
            &format!("/profiles/{ID}"),
            format!(r#"{{"id":"{ID}","name":"Bare","properties":[]}}"#),
        );
        site.answer("/names/Busy", 429, "", "");
        let players = players(&site);

        let bare = players.wearing(&Client::new(), "Bare").await.unwrap_err();
        let busy = players.wearing(&Client::new(), "Busy").await.unwrap_err();

        assert!(matches!(bare, SkinsError::NoPlayerSkin), "{bare:?}");
        assert!(matches!(busy, SkinsError::AskedTooOften), "{busy:?}");
    }
}
