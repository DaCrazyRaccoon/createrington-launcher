mod error;
mod library;
mod picture;
mod players;
mod trending;

use std::{
    future::Future,
    path::{Path, PathBuf},
    sync::OnceLock,
    time::Duration,
};

use launcher_auth::{Auth, AuthError, Profile, SkinVariant};
use launcher_core::{files::write_whole, http::client_builder};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use tokio::sync::Mutex;

pub use error::{SkinsError, SkinsFailure, SkinsFailureKind};
pub use library::SavedSkin;

use error::blocking;
use library::Library;
use picture::{arms_at, decoded, download, url_of, TEXTURES_URL};
use players::{Players, NAMES_URL, PROFILES_URL};
use trending::{Trending, TRENDING_URL};

const SKINS_DIR: &str = "skins";
const TRENDING_FILE: &str = "trending-skins.json";
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
const KEPT_NAME: &str = "Earlier skin";
const DEFAULTS: [(&str, &str, SkinVariant); 2] = [
    (
        "Steve",
        "31f477eb1a7beee631c2ca64d06f8f68fa93a3386d04452ab27f43acdf1b60cb",
        SkinVariant::Classic,
    ),
    (
        "Alex",
        "46acd06e8483b176e8ea39fc12fe105eb3a2a4970f5100057e9d84d4b60bdfa7",
        SkinVariant::Slim,
    ),
];

/// A skin every player may wear: one of Minecraft's own.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct DefaultSkin {
    pub name: String,
    pub texture: String,
    pub url: String,
    pub variant: SkinVariant,
}

/// A skin many players took to wearing this week.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct TrendingSkin {
    pub texture: String,
    pub url: String,
    pub variant: SkinVariant,
    /// How many players wore it when the list was asked for.
    pub players: u64,
}

/// The skin another player wears, found by the player's name.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PlayerSkin {
    /// The name as the player writes it.
    pub name: String,
    pub texture: String,
    pub url: String,
    pub variant: SkinVariant,
}

/// The skins the launcher offers besides the player's own. `trending` is empty when the list could not be had.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct OfferedSkins {
    pub defaults: Vec<DefaultSkin>,
    pub trending: Vec<TrendingSkin>,
}

/// Where a skin to wear comes from: one the player keeps, or a texture on Mojang's servers.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "from", rename_all = "kebab-case")]
pub enum SkinSource {
    Saved { id: String },
    Texture { texture: String },
}

/// The account a skin is put on.
pub trait Wearer: Sync {
    /// The player as they are now, `None` when nobody is signed in.
    fn worn(&self) -> impl Future<Output = Option<Profile>> + Send;

    /// Puts the picture on the account and answers the profile that wears it.
    fn wear(
        &self,
        png: &[u8],
        variant: SkinVariant,
    ) -> impl Future<Output = Result<Profile, AuthError>> + Send;
}

impl Wearer for Auth {
    fn worn(&self) -> impl Future<Output = Option<Profile>> + Send {
        self.profile()
    }

    fn wear(
        &self,
        png: &[u8],
        variant: SkinVariant,
    ) -> impl Future<Output = Result<Profile, AuthError>> + Send {
        self.change_skin(png, variant)
    }
}

/// The skins of the launcher: the ones the player keeps, the ones it offers, and putting one on the account.
pub struct Skins {
    library: Library,
    trending: Trending,
    players: Players,
    http: OnceLock<Client>,
    textures_url: String,
    changing: Mutex<()>,
}

impl Skins {
    /// Kept skins live under `data`, the list of trending skins under `cache`. Nothing is read or asked for until a skin is.
    pub fn new(data: &Path, cache: &Path) -> Self {
        Self::asking(
            data,
            cache,
            TEXTURES_URL,
            TRENDING_URL,
            Players::asked_at(NAMES_URL, PROFILES_URL),
        )
    }

    fn asking(
        data: &Path,
        cache: &Path,
        textures_url: &str,
        trending_url: &str,
        players: Players,
    ) -> Self {
        Self {
            library: Library::at(data.join(SKINS_DIR)),
            trending: Trending::kept_at(cache.join(TRENDING_FILE), trending_url),
            players,
            http: OnceLock::new(),
            textures_url: textures_url.to_owned(),
            changing: Mutex::new(()),
        }
    }

    fn http(&self) -> Result<&Client, SkinsError> {
        if let Some(http) = self.http.get() {
            return Ok(http);
        }
        let built = client_builder()
            .timeout(REQUEST_TIMEOUT)
            .build()
            .map_err(SkinsError::Download)?;
        Ok(self.http.get_or_init(|| built))
    }

    async fn in_library<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Library) -> Result<T, SkinsError> + Send + 'static,
    ) -> Result<T, SkinsError> {
        let library = self.library.clone();
        blocking(move || work(&library)).await
    }

    /// The skins the player keeps, the newest first.
    pub async fn saved(&self) -> Result<Vec<SavedSkin>, SkinsError> {
        let _changing = self.changing.lock().await;
        self.in_library(Library::list).await
    }

    /// Minecraft's own skins and the ones trending this week.
    pub async fn offered(&self) -> OfferedSkins {
        let defaults = DEFAULTS
            .iter()
            .map(|(name, texture, variant)| DefaultSkin {
                name: (*name).to_owned(),
                texture: (*texture).to_owned(),
                url: url_of(&self.textures_url, texture),
                variant: *variant,
            })
            .collect();
        let listed = match self.http() {
            Ok(http) => self.trending.list(http, &self.textures_url).await,
            Err(error) => {
                log::warn!("the trending skins could not be asked for: {error}");
                Vec::new()
            }
        };
        let trending = listed
            .into_iter()
            .map(|trend| TrendingSkin {
                url: url_of(&self.textures_url, &trend.texture),
                texture: trend.texture,
                variant: match trend.slim {
                    true => SkinVariant::Slim,
                    false => SkinVariant::Classic,
                },
                players: trend.players,
            })
            .collect();
        OfferedSkins { defaults, trending }
    }

    /// The skin the player `name` wears, asked of Mojang. Its arms are the ones Minecraft has for it, or slim when its picture was drawn for slim arms. `NoSuchPlayer` when nobody goes by that name.
    pub async fn of_player(&self, name: &str) -> Result<PlayerSkin, SkinsError> {
        let http = self.http()?;
        let wearing = self.players.wearing(http, name).await?;
        let variant = match wearing.variant {
            SkinVariant::Slim => SkinVariant::Slim,
            SkinVariant::Classic => arms_at(http, &self.textures_url, &wearing.texture)
                .await
                .unwrap_or_default(),
        };
        Ok(PlayerSkin {
            url: url_of(&self.textures_url, &wearing.texture),
            name: wearing.name,
            texture: wearing.texture,
            variant,
        })
    }

    /// Keeps the skin in the file at `path`. `NotASkin` when the file is no skin.
    pub async fn add_file(&self, path: PathBuf) -> Result<SavedSkin, SkinsError> {
        let _changing = self.changing.lock().await;
        self.in_library(move |library| library.keep_file(&path))
            .await
    }

    /// Keeps the picture the player painted, sent by the window as base64 in `image`, under `name`. With `replaces` the kept skin of that id gets the picture and the name; without it the picture is kept as a new skin. `NotASkin` when the picture is no skin.
    pub async fn keep_painted(
        &self,
        name: String,
        variant: SkinVariant,
        image: &str,
        replaces: Option<String>,
    ) -> Result<SavedSkin, SkinsError> {
        let png = decoded(image)?;
        let _changing = self.changing.lock().await;
        self.in_library(move |library| match replaces {
            Some(id) => library.repaint(&id, &name, variant, &png),
            None => library.keep_painted(&name, variant, &png),
        })
        .await
    }

    /// Writes the picture the player painted, sent as base64 in `image`, to the file at `path`.
    pub async fn export(&self, path: PathBuf, image: &str) -> Result<(), SkinsError> {
        let png = decoded(image)?;
        blocking(move || write_whole(&path, &png).map_err(SkinsError::Save)).await
    }

    /// Names the kept skin `id` anew.
    pub async fn rename(&self, id: String, name: String) -> Result<SavedSkin, SkinsError> {
        let _changing = self.changing.lock().await;
        self.in_library(move |library| library.rename(&id, &name))
            .await
    }

    /// Forgets the kept skin `id`.
    pub async fn remove(&self, id: String) -> Result<(), SkinsError> {
        let _changing = self.changing.lock().await;
        self.in_library(move |library| library.remove(&id)).await
    }

    /// Puts the skin of `source` on the account of `wearer`, drawn with the arms of `variant`. The skin it replaces is kept first, unless it is kept already, is Steve or Alex, or is the very skin being put on. A trending skin is kept too: the list changes and may drop it. Nothing is replaced when keeping fails.
    pub async fn wear(
        &self,
        wearer: &impl Wearer,
        source: SkinSource,
        variant: SkinVariant,
    ) -> Result<Profile, SkinsError> {
        let _changing = self.changing.lock().await;
        let png = match &source {
            SkinSource::Saved { id } => {
                let id = id.clone();
                self.in_library(move |library| library.picture(&id)).await?
            }
            SkinSource::Texture { texture } => {
                download(self.http()?, &self.textures_url, texture).await?
            }
        };
        self.keep_worn(wearer, &source)
            .await
            .map_err(|error| SkinsError::KeepWorn(Box::new(error)))?;
        let profile = wearer.wear(&png, variant).await?;
        if let SkinSource::Saved { id } = source {
            let texture = profile.skin_texture.clone();
            let noted = self
                .in_library(move |library| library.worn_as(&id, texture.as_deref(), variant))
                .await;
            if let Err(error) = noted {
                log::warn!("the worn skin could not be noted in the list of kept skins: {error}");
            }
        }
        Ok(profile)
    }

    async fn keep_worn(&self, wearer: &impl Wearer, next: &SkinSource) -> Result<(), SkinsError> {
        let Some(profile) = wearer.worn().await else {
            return Ok(());
        };
        let Some(texture) = profile.skin_texture.clone() else {
            return Ok(());
        };
        let is_always_there = DEFAULTS.iter().any(|(_, default, _)| *default == texture)
            || matches!(next, SkinSource::Texture { texture: next } if *next == texture);
        if is_always_there {
            return Ok(());
        }
        let asked = texture.clone();
        if self
            .in_library(move |library| library.holds_texture(&asked))
            .await?
        {
            return Ok(());
        }
        let png = download(self.http()?, &self.textures_url, &texture).await?;
        let variant = profile.skin_variant;
        self.in_library(move |library| library.keep(KEPT_NAME, variant, Some(&texture), &png))
            .await?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex as StdMutex;

    use launcher_auth::Membership;
    use launcher_testing::{Scratch, Site};

    use super::*;
    use crate::picture::tests::png;

    const WORN: &str = "aaaa";
    const NEXT: &str = "bbbb";
    const STEVE: &str = DEFAULTS[0].1;

    struct Player {
        wearing: StdMutex<Option<Profile>>,
        refusal: Option<fn() -> AuthError>,
        sent: StdMutex<Vec<(Vec<u8>, SkinVariant)>>,
        textures_url: String,
    }

    impl Player {
        fn wearing(texture: Option<&str>, site: &Site) -> Self {
            let textures_url = site.url("/texture");
            Self {
                wearing: StdMutex::new(Some(profile(
                    texture.map(|texture| url_of(&textures_url, texture)),
                    SkinVariant::Classic,
                ))),
                refusal: None,
                sent: StdMutex::default(),
                textures_url,
            }
        }

        fn refusing(mut self, refusal: fn() -> AuthError) -> Self {
            self.refusal = Some(refusal);
            self
        }
    }

    impl Wearer for Player {
        async fn worn(&self) -> Option<Profile> {
            self.wearing.lock().unwrap().clone()
        }

        async fn wear(&self, png: &[u8], variant: SkinVariant) -> Result<Profile, AuthError> {
            if let Some(refusal) = self.refusal {
                return Err(refusal());
            }
            self.sent.lock().unwrap().push((png.to_vec(), variant));
            let changed = profile(Some(url_of(&self.textures_url, "cccc")), variant);
            *self.wearing.lock().unwrap() = Some(changed.clone());
            Ok(changed)
        }
    }

    fn profile(skin_url: Option<String>, skin_variant: SkinVariant) -> Profile {
        Profile {
            name: "Steve".into(),
            uuid: "abc".into(),
            skin_texture: skin_url
                .as_deref()
                .and_then(launcher_auth::texture_of)
                .map(str::to_owned),
            skin_url,
            skin_variant,
            membership: Membership::Member,
            app_reachable: true,
            offline: false,
        }
    }

    async fn site() -> Site {
        let site = Site::open().await;
        site.page(&format!("/texture/{WORN}"), png(64, 64, 1, false));
        site.page(&format!("/texture/{NEXT}"), png(64, 64, 2, true));
        site.page(&format!("/texture/{STEVE}"), png(64, 64, 3, false));
        site
    }

    fn skins(scratch: &Scratch, site: &Site) -> Skins {
        Skins::asking(
            &scratch.join("data"),
            &scratch.join("cache"),
            &site.url("/texture"),
            &site.url("/trending"),
            Players::asked_at(&site.url("/names"), &site.url("/profiles")),
        )
    }

    fn texture(texture: &str) -> SkinSource {
        SkinSource::Texture {
            texture: texture.into(),
        }
    }

    #[tokio::test]
    async fn a_texture_is_put_on_and_the_skin_it_replaces_is_kept() {
        let scratch = Scratch::new("wear-texture");
        let site = site().await;
        let skins = skins(&scratch, &site);
        let player = Player::wearing(Some(WORN), &site);

        let profile = skins
            .wear(&player, texture(NEXT), SkinVariant::Slim)
            .await
            .unwrap();

        assert_eq!(profile.skin_variant, SkinVariant::Slim);
        assert_eq!(
            *player.sent.lock().unwrap(),
            [(png(64, 64, 2, true), SkinVariant::Slim)]
        );
        let saved = skins.saved().await.unwrap();
        assert_eq!(saved.len(), 1);
        assert_eq!(saved[0].name, "Earlier skin");
        assert_eq!(saved[0].texture.as_deref(), Some(WORN));
        assert_eq!(saved[0].variant, SkinVariant::Classic);
    }

    #[tokio::test]
    async fn a_skin_the_launcher_offers_or_keeps_already_is_not_kept_again() {
        let scratch = Scratch::new("wear-known");
        let site = site().await;
        let skins = skins(&scratch, &site);

        let wears_steve = Player::wearing(Some(STEVE), &site);
        skins
            .wear(&wears_steve, texture(NEXT), SkinVariant::Slim)
            .await
            .unwrap();
        let wears_the_same = Player::wearing(Some(NEXT), &site);
        skins
            .wear(&wears_the_same, texture(NEXT), SkinVariant::Classic)
            .await
            .unwrap();
        let wears_none = Player::wearing(None, &site);
        skins
            .wear(&wears_none, texture(NEXT), SkinVariant::Slim)
            .await
            .unwrap();

        assert!(skins.saved().await.unwrap().is_empty());

        let wears_worn = Player::wearing(Some(WORN), &site);
        skins
            .wear(&wears_worn, texture(NEXT), SkinVariant::Slim)
            .await
            .unwrap();
        let wears_worn_again = Player::wearing(Some(WORN), &site);
        skins
            .wear(&wears_worn_again, texture(NEXT), SkinVariant::Slim)
            .await
            .unwrap();

        assert_eq!(skins.saved().await.unwrap().len(), 1);
        assert_eq!(site.asked_for(&format!("/texture/{WORN}")), 1);
    }

    #[tokio::test]
    async fn a_kept_skin_is_put_on_and_remembers_what_minecraft_calls_it() {
        let scratch = Scratch::new("wear-saved");
        let site = site().await;
        let skins = skins(&scratch, &site);
        let file = scratch.join("Mine.png");
        std::fs::write(&file, png(64, 64, 9, false)).unwrap();
        let kept = skins.add_file(file).await.unwrap();
        let player = Player::wearing(None, &site);

        skins
            .wear(
                &player,
                SkinSource::Saved {
                    id: kept.id.clone(),
                },
                SkinVariant::Slim,
            )
            .await
            .unwrap();

        assert_eq!(
            *player.sent.lock().unwrap(),
            [(png(64, 64, 9, false), SkinVariant::Slim)]
        );
        let saved = skins.saved().await.unwrap();
        assert_eq!(saved[0].texture.as_deref(), Some("cccc"));
        assert_eq!(saved[0].variant, SkinVariant::Slim);

        skins.remove(kept.id).await.unwrap();
        assert!(skins.saved().await.unwrap().is_empty());
    }

    #[tokio::test]
    async fn a_painted_skin_is_kept_as_new_or_in_place_of_the_one_it_was_painted_from() {
        use base64::{engine::general_purpose::STANDARD, Engine};

        let scratch = Scratch::new("painted");
        let site = site().await;
        let skins = skins(&scratch, &site);
        let first = STANDARD.encode(png(64, 64, 4, false));
        let second = STANDARD.encode(png(64, 64, 5, true));

        let kept = skins
            .keep_painted("Mine".into(), SkinVariant::Classic, &first, None)
            .await
            .unwrap();
        let repainted = skins
            .keep_painted(
                "Mine, at night".into(),
                SkinVariant::Slim,
                &second,
                Some(kept.id.clone()),
            )
            .await
            .unwrap();

        assert_eq!(kept.name, "Mine");
        assert_eq!(repainted.name, "Mine, at night");
        assert_eq!(repainted.variant, SkinVariant::Slim);
        assert_eq!(skins.saved().await.unwrap(), [repainted]);
        let refused = skins
            .keep_painted("Bad".into(), SkinVariant::Classic, "YWJj", None)
            .await
            .unwrap_err();
        assert!(matches!(refused, SkinsError::NotASkin), "{refused:?}");

        let file = scratch.join("out").join("mine.png");
        skins.export(file.clone(), &second).await.unwrap();
        assert_eq!(std::fs::read(file).unwrap(), png(64, 64, 5, true));
    }

    #[tokio::test]
    async fn nothing_is_replaced_when_the_worn_skin_cannot_be_kept() {
        let scratch = Scratch::new("wear-unkept");
        let site = site().await;
        site.answer(&format!("/texture/{WORN}"), 503, "", "");
        let skins = skins(&scratch, &site);
        let player = Player::wearing(Some(WORN), &site);

        let error = skins
            .wear(&player, texture(NEXT), SkinVariant::Slim)
            .await
            .unwrap_err();

        assert!(matches!(error, SkinsError::KeepWorn(_)), "{error:?}");
        assert!(player.sent.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn what_minecraft_refuses_reaches_the_player_in_its_own_words() {
        let scratch = Scratch::new("wear-refused");
        let site = site().await;
        let skins = skins(&scratch, &site);
        let player = Player::wearing(None, &site).refusing(|| AuthError::SkinTooOften);

        let error = skins
            .wear(&player, texture(NEXT), SkinVariant::Slim)
            .await
            .unwrap_err();

        assert_eq!(
            error.to_string(),
            "Too many skin changes in a short time. Try again in a minute."
        );
    }

    #[tokio::test]
    async fn a_texture_that_is_no_skin_or_no_texture_is_never_sent() {
        let scratch = Scratch::new("wear-bad");
        let site = site().await;
        site.page("/texture/dddd", "<html>");
        let skins = skins(&scratch, &site);
        let player = Player::wearing(None, &site);

        let no_skin = skins
            .wear(&player, texture("dddd"), SkinVariant::Slim)
            .await
            .unwrap_err();
        let no_texture = skins
            .wear(&player, texture("../profile"), SkinVariant::Slim)
            .await
            .unwrap_err();

        assert!(matches!(no_skin, SkinsError::NotASkin), "{no_skin:?}");
        assert!(matches!(no_texture, SkinsError::Unknown), "{no_texture:?}");
        assert!(player.sent.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn the_skin_of_a_player_comes_with_the_arms_its_picture_was_drawn_for() {
        use crate::players::tests::{named, profile_of, ID};

        let scratch = Scratch::new("of-player");
        let site = site().await;
        named(&site, "notch", "Notch");
        site.page(&format!("/profiles/{ID}"), profile_of(NEXT, None));
        let skins = skins(&scratch, &site);

        let found = skins.of_player("notch").await.unwrap();

        assert_eq!(
            found,
            PlayerSkin {
                name: "Notch".into(),
                texture: NEXT.into(),
                url: site.url(&format!("/texture/{NEXT}")),
                variant: SkinVariant::Slim,
            }
        );
        let nobody = skins.of_player("Nobody").await.unwrap_err();
        assert_eq!(
            nobody.to_string(),
            "Could not find a player with this name."
        );
    }

    #[tokio::test]
    async fn the_offer_names_steve_and_alex_and_hides_a_trending_list_it_cannot_have() {
        let scratch = Scratch::new("offered");
        let site = site().await;
        site.answer("/trending?days=7&page=1", 500, "", "");
        let skins = skins(&scratch, &site);

        let offered = skins.offered().await;

        assert_eq!(
            offered
                .defaults
                .iter()
                .map(|skin| (&*skin.name, skin.variant))
                .collect::<Vec<_>>(),
            [("Steve", SkinVariant::Classic), ("Alex", SkinVariant::Slim)]
        );
        assert_eq!(
            offered.defaults[0].url,
            site.url(&format!("/texture/{STEVE}"))
        );
        assert!(offered.trending.is_empty());
    }
}
