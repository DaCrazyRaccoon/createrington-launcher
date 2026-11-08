use std::time::{SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

const LAUNCHER_IMAGE: &str = "launcher";
const LAUNCHER_TEXT: &str = "Createrington Launcher";
const IMAGE_URL_SCHEME: &str = "https://";
const IMAGE_MAX: usize = 256;
const PLAYING: &str = "Playing";
const PLAYING_ON: &str = "Playing on ";
const LINE_MIN: usize = 2;
const LINE_MAX: usize = 128;

/// The modpack as Discord shows it: its name on the details line, its icon as the large image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Modpack {
    pub name: String,
    pub icon_url: Option<String>,
}

/// What the player lets Discord show: the modpack (its name and icon), and the server the launcher started the game on. Everything, until the player keeps something back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Detail {
    pub modpack: bool,
    pub server: bool,
}

impl Default for Detail {
    fn default() -> Self {
        Self {
            modpack: true,
            server: true,
        }
    }
}

/// The page of the launcher the player is on, as the window names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum Page {
    Overview,
    Versions,
    Contents,
    Options,
    Settings,
    Downloads,
    Servers,
    Screenshots,
    Schematics,
    Saves,
    Library,
}

impl Page {
    fn line(self) -> &'static str {
        match self {
            Self::Overview => "Browsing the modpack",
            Self::Versions => "Looking at versions",
            Self::Contents => "Browsing contents",
            Self::Options => "In the options",
            Self::Settings => "In the settings",
            Self::Downloads => "Looking at downloads",
            Self::Servers => "Browsing servers",
            Self::Screenshots => "Looking at screenshots",
            Self::Schematics => "Looking at schematics",
            Self::Saves => "Looking at worlds",
            Self::Library => "Browsing the library",
        }
    }
}

/// What the player does in the launcher, with everything Discord could be told of it. What is sent is rendered from it with the player's `Detail`, so a detail kept back is taken off what is shown already.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Activity {
    modpack: Option<Modpack>,
    doing: Doing,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Doing {
    Browsing(Page),
    Playing { server: Option<String> },
}

/// What Discord shows under the player's name, in the shape `SET_ACTIVITY` takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub(crate) struct Payload {
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<String>,
    state: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    timestamps: Option<Timestamps>,
    assets: Assets,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Timestamps {
    start: u64,
}

/// A hover text next to an image Discord cannot find hides the whole activity, so a text only goes
/// with the launcher's own asset or with an icon Discord reads as a URL and fetches itself.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Assets {
    large_image: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    large_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    small_image: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    small_text: Option<&'static str>,
}

impl Assets {
    fn of(modpack: &Modpack) -> Self {
        match modpack.icon_url.as_deref().filter(|url| is_image_url(url)) {
            Some(url) => Self {
                large_image: url.to_owned(),
                large_text: line(&modpack.name),
                small_image: Some(LAUNCHER_IMAGE),
                small_text: Some(LAUNCHER_TEXT),
            },
            None => Self::launcher(),
        }
    }

    fn launcher() -> Self {
        Self {
            large_image: LAUNCHER_IMAGE.to_owned(),
            large_text: Some(LAUNCHER_TEXT.to_owned()),
            small_image: None,
            small_text: None,
        }
    }
}

impl Activity {
    /// The player is on this page of the launcher with this modpack.
    pub fn browsing(modpack: &Modpack, page: Page) -> Self {
        Self {
            modpack: Some(modpack.clone()),
            doing: Doing::Browsing(page),
        }
    }

    /// The player is on this page of the launcher with no modpack open: the Library, or a page opened from it.
    pub fn browsing_launcher(page: Page) -> Self {
        Self {
            modpack: None,
            doing: Doing::Browsing(page),
        }
    }

    /// The player is in the game of this modpack, on `server` when the launcher started the game on one.
    pub fn playing(modpack: &Modpack, server: Option<&str>) -> Self {
        Self {
            modpack: Some(modpack.clone()),
            doing: Doing::Playing {
                server: server.map(str::to_owned),
            },
        }
    }

    /// What Discord is told of the activity, with what the player keeps back left out.
    pub(crate) fn render(&self, detail: Detail) -> Payload {
        let modpack = self.modpack.as_ref().filter(|_| detail.modpack);
        let state = match &self.doing {
            Doing::Browsing(page) => page.line().to_owned(),
            Doing::Playing { server } => server
                .as_deref()
                .map(str::trim)
                .filter(|server| detail.server && !server.is_empty())
                .and_then(|server| line(&format!("{PLAYING_ON}{server}")))
                .unwrap_or_else(|| PLAYING.to_owned()),
        };
        Payload {
            details: modpack.and_then(|modpack| line(&modpack.name)),
            state,
            timestamps: None,
            assets: modpack.map_or_else(Assets::launcher, Assets::of),
        }
    }
}

impl Payload {
    /// The same activity with Discord's counter running since `started`.
    pub(crate) fn since(self, started: SystemTime) -> Self {
        Self {
            timestamps: Some(Timestamps {
                start: started
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |since| since.as_secs()),
            }),
            ..self
        }
    }
}

fn is_image_url(url: &str) -> bool {
    url.starts_with(IMAGE_URL_SCHEME) && url.len() <= IMAGE_MAX
}

fn line(text: &str) -> Option<String> {
    let text = text.trim();
    (text.chars().count() >= LINE_MIN).then(|| text.chars().take(LINE_MAX).collect())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::{json, Value};

    use super::*;

    const SERVER: &str = "play.createrington.com";

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    fn modpack(name: &str, icon_url: Option<&str>) -> Modpack {
        Modpack {
            name: name.into(),
            icon_url: icon_url.map(str::to_owned),
        }
    }

    fn shown(activity: &Activity) -> Value {
        serde_json::to_value(activity.render(Detail::default())).unwrap()
    }

    fn shown_with(activity: &Activity, detail: Detail) -> Value {
        serde_json::to_value(activity.render(detail)).unwrap()
    }

    #[test]
    fn playing_names_the_modpack_the_start_and_both_images_with_their_texts() {
        let pack = modpack(
            " Createrington 1.3 ",
            Some("https://media.example/pack.png"),
        );
        let playing = Activity::playing(&pack, None);
        assert_eq!(shown(&playing).get("timestamps"), None);
        assert_eq!(
            serde_json::to_value(playing.render(Detail::default()).since(at(1_700_000_000)))
                .unwrap(),
            json!({
                "details": "Createrington 1.3",
                "state": "Playing",
                "timestamps": { "start": 1_700_000_000 },
                "assets": {
                    "large_image": "https://media.example/pack.png",
                    "large_text": "Createrington 1.3",
                    "small_image": "launcher",
                    "small_text": "Createrington Launcher"
                }
            })
        );
    }

    #[test]
    fn playing_on_a_server_the_launcher_started_the_game_on_names_it() {
        let pack = modpack("Createrington", None);
        let on_server = Activity::playing(&pack, Some(SERVER));
        assert_eq!(
            shown(&on_server)["state"],
            "Playing on play.createrington.com"
        );

        let long = format!("{}.example", "s".repeat(200));
        let cut = shown(&Activity::playing(&pack, Some(&long)));
        assert_eq!(cut["state"].as_str().unwrap().len(), LINE_MAX);
        assert!(cut["state"].as_str().unwrap().starts_with("Playing on sss"));

        for blank in ["", "  "] {
            assert_eq!(
                shown(&Activity::playing(&pack, Some(blank)))["state"],
                "Playing"
            );
        }
    }

    #[test]
    fn a_detail_kept_back_is_left_out_of_what_is_shown() {
        let pack = modpack("Createrington", Some("https://media.example/pack.png"));
        let launcher = json!({ "large_image": "launcher", "large_text": "Createrington Launcher" });
        let no_modpack = Detail {
            modpack: false,
            server: true,
        };
        let no_server = Detail {
            modpack: true,
            server: false,
        };

        let playing = shown_with(&Activity::playing(&pack, Some(SERVER)), no_modpack);
        assert_eq!(
            playing,
            json!({ "state": "Playing on play.createrington.com", "assets": launcher })
        );
        let browsing = shown_with(&Activity::browsing(&pack, Page::Contents), no_modpack);
        assert_eq!(
            browsing,
            json!({ "state": "Browsing contents", "assets": launcher })
        );

        let playing = shown_with(&Activity::playing(&pack, Some(SERVER)), no_server);
        assert_eq!(playing["state"], "Playing");
        assert_eq!(playing["details"], "Createrington");
        assert_eq!(playing["assets"]["large_text"], "Createrington");
    }

    #[test]
    fn browsing_without_a_modpack_names_only_the_page_and_the_launcher() {
        assert_eq!(
            shown(&Activity::browsing_launcher(Page::Library)),
            json!({
                "state": "Browsing the library",
                "assets": { "large_image": "launcher", "large_text": "Createrington Launcher" }
            })
        );
    }

    #[test]
    fn browsing_names_the_page_and_runs_the_same_counter() {
        let pack = modpack("Createrington", None);
        assert_eq!(
            serde_json::to_value(
                Activity::browsing(&pack, Page::Contents)
                    .render(Detail::default())
                    .since(at(5))
            )
            .unwrap(),
            json!({
                "details": "Createrington",
                "state": "Browsing contents",
                "timestamps": { "start": 5 },
                "assets": { "large_image": "launcher", "large_text": "Createrington Launcher" }
            })
        );
        let lines: Vec<&str> = [
            Page::Overview,
            Page::Versions,
            Page::Options,
            Page::Settings,
            Page::Downloads,
            Page::Servers,
            Page::Screenshots,
            Page::Schematics,
            Page::Saves,
            Page::Library,
        ]
        .into_iter()
        .map(Page::line)
        .collect();
        assert_eq!(
            lines,
            [
                "Browsing the modpack",
                "Looking at versions",
                "In the options",
                "In the settings",
                "Looking at downloads",
                "Browsing servers",
                "Looking at screenshots",
                "Looking at schematics",
                "Looking at worlds",
                "Browsing the library"
            ]
        );
        assert_eq!(
            serde_json::from_str::<Page>("\"versions\"").unwrap(),
            Page::Versions
        );
    }

    #[test]
    fn an_icon_discord_would_take_for_an_asset_name_is_replaced_by_the_launcher() {
        let launcher = json!({ "large_image": "launcher", "large_text": "Createrington Launcher" });
        let long = format!("https://media.example/{}.png", "p".repeat(IMAGE_MAX));
        for icon in [
            "",
            "pack.png",
            "http://media.example/pack.png",
            long.as_str(),
        ] {
            let playing = Activity::playing(&modpack("Createrington", Some(icon)), None);
            assert_eq!(shown(&playing)["assets"], launcher, "{icon}");
        }
    }

    #[test]
    fn a_name_discord_would_refuse_is_left_out_or_cut() {
        let icon = Some("https://media.example/pack.png");
        let short = shown(&Activity::browsing(&modpack("x", icon), Page::Overview));
        assert_eq!(short.get("details"), None);
        assert_eq!(short["assets"].get("large_text"), None);
        assert_eq!(short["assets"]["small_text"], "Createrington Launcher");

        let long = "n".repeat(200);
        let cut = shown(&Activity::browsing(&modpack(&long, icon), Page::Overview));
        assert_eq!(cut["details"].as_str().unwrap().len(), LINE_MAX);
        assert_eq!(
            cut["assets"]["large_text"].as_str().unwrap().len(),
            LINE_MAX
        );
    }
}
