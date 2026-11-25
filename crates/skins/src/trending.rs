use std::{
    collections::HashSet,
    path::PathBuf,
    time::{Duration, Instant},
};

use launcher_auth::{is_texture, SkinVariant};
use launcher_core::{
    files::{blocking_or_none, write_whole},
    state::{self, Versioned},
    time::seconds_now,
};
use reqwest::Client;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::{sync::Mutex, task::JoinSet};

use crate::picture::arms_at;

pub(crate) const TRENDING_URL: &str = "https://api.crafty.gg/api/v2/skins/trending";
const FRESH_FOR: u64 = 7 * 24 * 60 * 60;
const ASK_AGAIN_AFTER: Duration = Duration::from_secs(10 * 60);
const REQUEST_TIMEOUT: Duration = Duration::from_secs(15);
const DAYS: u32 = 7;
const PAGES: u32 = 2;

#[derive(Deserialize)]
struct Page {
    #[serde(default)]
    data: Vec<Listed>,
}

#[derive(Deserialize)]
struct Listed {
    hash: String,
    #[serde(default)]
    slim: bool,
    #[serde(default)]
    players_count: u64,
    #[serde(default)]
    banned: bool,
    #[serde(default)]
    deleted_at: Option<Value>,
}

/// A skin of the kept list: its texture, its arms and how many players wore it when the list was asked for.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub(crate) struct Trend {
    pub texture: String,
    #[serde(default)]
    pub slim: bool,
    #[serde(default)]
    pub players: u64,
}

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Kept {
    #[serde(default)]
    asked_at: u64,
    #[serde(default)]
    arms_checked: bool,
    #[serde(default)]
    skins: Vec<Trend>,
}

impl Versioned for Kept {
    const FORMAT: u32 = 1;
}

impl Kept {
    fn is_fresh(&self) -> bool {
        self.arms_checked
            && !self.skins.is_empty()
            && seconds_now().saturating_sub(self.asked_at) < FRESH_FOR
    }
}

#[derive(Default)]
struct Known {
    kept: Option<Kept>,
    failed_at: Option<Instant>,
}

/// The skins many players took to wearing this week, as crafty.gg lists them. The list is kept in a file and asked for again once it is a week old, or when the arms of its skins were never checked.
pub(crate) struct Trending {
    path: PathBuf,
    url: String,
    known: Mutex<Known>,
}

impl Trending {
    pub(crate) fn kept_at(path: PathBuf, url: &str) -> Self {
        Self {
            path,
            url: url.to_owned(),
            known: Mutex::default(),
        }
    }

    /// The kept list while it is fresh, a new one after that, and the old one again when a new one cannot be had. Empty when there never was one. A skin a new list calls classic is slim all the same when its picture, asked of `textures_url`, was drawn for slim arms.
    pub(crate) async fn list(&self, http: &Client, textures_url: &str) -> Vec<Trend> {
        let mut known = self.known.lock().await;
        if known.kept.is_none() {
            let path = self.path.clone();
            known.kept = blocking_or_none("reading the trending skins", move || {
                state::read::<Kept>(&path).ok().flatten()
            })
            .await
            .flatten();
        }
        let fresh = known.kept.as_ref().is_some_and(Kept::is_fresh);
        let held = known
            .failed_at
            .is_some_and(|failed_at| failed_at.elapsed() < ASK_AGAIN_AFTER);
        if !fresh && !held {
            match self.asked(http).await {
                Ok(skins) if !skins.is_empty() => {
                    let kept = Kept {
                        asked_at: seconds_now(),
                        arms_checked: true,
                        skins: with_arms_checked(http, textures_url, skins).await,
                    };
                    let path = self.path.clone();
                    let written = state::to_pretty(&kept);
                    blocking_or_none("keeping the trending skins", move || {
                        let saved = written
                            .map_err(std::io::Error::from)
                            .and_then(|bytes| write_whole(&path, &bytes));
                        if let Err(error) = saved {
                            log::warn!("the trending skins could not be kept: {error}");
                        }
                    })
                    .await;
                    known.kept = Some(kept);
                    known.failed_at = None;
                }
                Ok(_) => {
                    log::warn!("the list of trending skins came back empty");
                    known.failed_at = Some(Instant::now());
                }
                Err(error) => {
                    log::warn!("the trending skins could not be asked for: {error}");
                    known.failed_at = Some(Instant::now());
                }
            }
        }
        known
            .kept
            .as_ref()
            .map(|kept| kept.skins.clone())
            .unwrap_or_default()
    }

    async fn asked(&self, http: &Client) -> Result<Vec<Trend>, reqwest::Error> {
        let mut seen = HashSet::new();
        let mut skins = Vec::new();
        for page in 1..=PAGES {
            let listed: Page = http
                .get(&self.url)
                .query(&[("days", DAYS), ("page", page)])
                .timeout(REQUEST_TIMEOUT)
                .send()
                .await?
                .error_for_status()?
                .json()
                .await?;
            for skin in listed.data {
                let shown = !skin.banned && skin.deleted_at.is_none() && is_texture(&skin.hash);
                if shown && seen.insert(skin.hash.clone()) {
                    skins.push(Trend {
                        texture: skin.hash,
                        slim: skin.slim,
                        players: skin.players_count,
                    });
                }
            }
        }
        Ok(skins)
    }
}

async fn with_arms_checked(http: &Client, textures_url: &str, mut skins: Vec<Trend>) -> Vec<Trend> {
    let mut asking = JoinSet::new();
    for (at, skin) in skins.iter().enumerate() {
        if skin.slim {
            continue;
        }
        let http = http.clone();
        let textures_url = textures_url.to_owned();
        let texture = skin.texture.clone();
        asking.spawn(async move { (at, arms_at(&http, &textures_url, &texture).await) });
    }
    while let Some(answered) = asking.join_next().await {
        if let Ok((at, Some(SkinVariant::Slim))) = answered {
            skins[at].slim = true;
        }
    }
    skins
}

#[cfg(test)]
mod tests {
    use launcher_testing::{Scratch, Site};

    use super::*;
    use crate::picture::tests::png;

    const FIRST: &str = r#"{"success":true,"data":[
        {"hash":"aa11","slim":true,"players_count":30559,"banned":false,"deleted_at":null},
        {"hash":"NOT-A-TEXTURE","players_count":5},
        {"hash":"bb22","players_count":7,"banned":true},
        {"hash":"cc33","players_count":9,"deleted_at":"2026-11-01T10:00:00Z"}]}"#;
    const SECOND: &str = r#"{"success":true,"data":[
        {"hash":"aa11","slim":true,"players_count":30559},
        {"hash":"dd44","players_count":12}]}"#;

    fn trend(texture: &str, slim: bool, players: u64) -> Trend {
        Trend {
            texture: texture.into(),
            slim,
            players,
        }
    }

    fn client() -> Client {
        Client::new()
    }

    #[tokio::test]
    async fn the_list_is_asked_for_once_and_then_read_from_its_file() {
        let scratch = Scratch::new("trending-kept");
        let path = scratch.join("cache").join("trending-skins.json");
        let site = Site::in_turn([(200, "", FIRST), (200, "", SECOND)]).await;
        let trending = Trending::kept_at(path.clone(), &site.url("/trending"));

        let listed = trending.list(&client(), &site.url("/texture")).await;

        assert_eq!(
            listed,
            [trend("aa11", true, 30559), trend("dd44", false, 12)]
        );
        assert_eq!(
            site.targets(),
            ["/trending?days=7&page=1", "/trending?days=7&page=2"]
        );
        assert_eq!(
            trending.list(&client(), &site.url("/texture")).await,
            listed
        );
        let next_start = Trending::kept_at(path, &site.url("/trending"));
        assert_eq!(
            next_start.list(&client(), &site.url("/texture")).await,
            listed
        );
        assert_eq!(site.targets().len(), 2);
    }

    #[tokio::test]
    async fn a_list_older_than_a_week_is_asked_for_again() {
        let scratch = Scratch::new("trending-old");
        let path = scratch.join("trending-skins.json");
        let old = Kept {
            asked_at: seconds_now() - FRESH_FOR - 60,
            arms_checked: true,
            skins: vec![trend("0ld", false, 1)],
        };
        state::write(&path, &old).unwrap();
        let site = Site::in_turn([(200, "", SECOND), (200, "", r#"{"data":[]}"#)]).await;
        let trending = Trending::kept_at(path, &site.url("/trending"));

        let listed = trending.list(&client(), &site.url("/texture")).await;

        assert_eq!(
            listed,
            [trend("aa11", true, 30559), trend("dd44", false, 12)]
        );
    }

    #[tokio::test]
    async fn the_old_list_stays_when_a_new_one_cannot_be_had_and_is_not_asked_for_at_once() {
        let scratch = Scratch::new("trending-stale");
        let path = scratch.join("trending-skins.json");
        let old = Kept {
            asked_at: seconds_now() - FRESH_FOR - 60,
            arms_checked: true,
            skins: vec![trend("0ld", false, 1)],
        };
        state::write(&path, &old).unwrap();
        let site = Site::open().await;
        site.answer("/trending?days=7&page=1", 503, "", "");
        let trending = Trending::kept_at(path, &site.url("/trending"));

        assert_eq!(
            trending.list(&client(), &site.url("/texture")).await,
            [trend("0ld", false, 1)]
        );
        assert_eq!(
            trending.list(&client(), &site.url("/texture")).await,
            [trend("0ld", false, 1)]
        );
        assert_eq!(site.targets().len(), 1);
    }

    #[tokio::test]
    async fn nothing_is_listed_when_there_never_was_a_list() {
        let scratch = Scratch::new("trending-none");
        let site = Site::open().await;
        site.answer("/trending?days=7&page=1", 500, "", "");
        let trending =
            Trending::kept_at(scratch.join("trending-skins.json"), &site.url("/trending"));

        assert!(trending
            .list(&client(), &site.url("/texture"))
            .await
            .is_empty());
    }

    #[tokio::test]
    async fn a_skin_listed_as_classic_is_slim_when_its_picture_was_drawn_for_slim_arms() {
        let scratch = Scratch::new("trending-arms");
        let site = Site::open().await;
        site.page(
            "/trending?days=7&page=1",
            r#"{"data":[
                {"hash":"aa11","players_count":4},
                {"hash":"bb22","players_count":3},
                {"hash":"cc33","slim":true,"players_count":2},
                {"hash":"dd44","players_count":1}]}"#,
        );
        site.page("/trending?days=7&page=2", r#"{"data":[]}"#);
        site.page("/texture/aa11", png(64, 64, 1, true));
        site.page("/texture/bb22", png(64, 64, 2, false));
        site.page("/texture/cc33", png(64, 64, 3, false));
        let trending =
            Trending::kept_at(scratch.join("trending-skins.json"), &site.url("/trending"));

        let listed = trending.list(&client(), &site.url("/texture")).await;

        assert_eq!(
            listed,
            [
                trend("aa11", true, 4),
                trend("bb22", false, 3),
                trend("cc33", true, 2),
                trend("dd44", false, 1)
            ]
        );
        assert_eq!(site.asked_for("/texture/cc33"), 0);
    }

    #[tokio::test]
    async fn a_fresh_list_whose_arms_were_never_checked_is_asked_for_again() {
        let scratch = Scratch::new("trending-unchecked");
        let path = scratch.join("trending-skins.json");
        let unchecked = Kept {
            asked_at: seconds_now(),
            arms_checked: false,
            skins: vec![trend("0ld", false, 1)],
        };
        state::write(&path, &unchecked).unwrap();
        let site = Site::in_turn([(200, "", SECOND), (200, "", r#"{"data":[]}"#)]).await;
        let trending = Trending::kept_at(path, &site.url("/trending"));

        let listed = trending.list(&client(), &site.url("/texture")).await;

        assert_eq!(
            listed,
            [trend("aa11", true, 30559), trend("dd44", false, 12)]
        );
    }
}
