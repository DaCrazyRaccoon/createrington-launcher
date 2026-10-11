use std::time::{SystemTime, UNIX_EPOCH};

use serde::Serialize;

const LARGE_IMAGE: &str = "launcher";
const LARGE_TEXT: &str = "Createrington Launcher";
const IN_MENU: &str = "In the menu";
const LINE_MIN: usize = 2;
const LINE_MAX: usize = 128;

/// What Discord shows under the player's name while the game runs, in the shape `SET_ACTIVITY` takes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Activity {
    #[serde(skip_serializing_if = "Option::is_none")]
    details: Option<String>,
    state: &'static str,
    timestamps: Timestamps,
    assets: Assets,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Timestamps {
    start: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct Assets {
    large_image: &'static str,
    large_text: &'static str,
}

impl Activity {
    /// The player has been in the menus of this modpack since `started`.
    pub fn in_menu(modpack: &str, started: SystemTime) -> Self {
        Self {
            details: line(modpack),
            state: IN_MENU,
            timestamps: Timestamps {
                start: started
                    .duration_since(UNIX_EPOCH)
                    .map_or(0, |since| since.as_secs()),
            },
            assets: Assets {
                large_image: LARGE_IMAGE,
                large_text: LARGE_TEXT,
            },
        }
    }
}

fn line(text: &str) -> Option<String> {
    let text = text.trim();
    (text.chars().count() >= LINE_MIN).then(|| text.chars().take(LINE_MAX).collect())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use serde_json::json;

    use super::*;

    fn at(seconds: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(seconds)
    }

    #[test]
    fn in_menu_names_the_modpack_and_the_start() {
        assert_eq!(
            serde_json::to_value(Activity::in_menu(" Createrington 1.3 ", at(1_700_000_000)))
                .unwrap(),
            json!({
                "details": "Createrington 1.3",
                "state": "In the menu",
                "timestamps": { "start": 1_700_000_000 },
                "assets": { "large_image": "launcher", "large_text": "Createrington Launcher" }
            })
        );
    }

    #[test]
    fn a_name_discord_would_refuse_is_left_out_or_cut() {
        let short = serde_json::to_value(Activity::in_menu("x", at(0))).unwrap();
        assert_eq!(short.get("details"), None);

        let long = "n".repeat(200);
        let cut = serde_json::to_value(Activity::in_menu(&long, at(0))).unwrap();
        assert_eq!(cut["details"].as_str().unwrap().len(), LINE_MAX);
    }
}
