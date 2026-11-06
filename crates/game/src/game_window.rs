use std::fmt;

use launcher_install::LaunchProfile;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::settings::{InstanceSettings, LauncherSettings};

/// The feature of a Minecraft version whose arguments take a window size.
const RESOLUTION_FEATURE: &str = "has_custom_resolution";
/// The arguments of that feature, for a version that does not name them.
const RESOLUTION_ARGUMENTS: [&str; 4] = [
    "--width",
    "${resolution_width}",
    "--height",
    "${resolution_height}",
];
const FULLSCREEN_ARGUMENT: &str = "--fullscreen";

/// The size the game window opens with, in pixels.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct WindowSize {
    pub width: u32,
    pub height: u32,
}

/// Why a window size the player typed was not kept. The text is what the player reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error(
    "The window is between {} and {} pixels wide and high.",
    WindowSize::LEAST,
    WindowSize::MOST
)]
pub struct WindowSizeRefused;

impl WindowSize {
    /// The smallest width and height a player can choose.
    pub const LEAST: u32 = 320;
    /// The largest width and height a player can choose.
    pub const MOST: u32 = 16384;

    /// The size, once both sides are within the range a player can choose.
    pub fn checked(width: u32, height: u32) -> Result<Self, WindowSizeRefused> {
        let size = Self { width, height };
        match size.is_within_range() {
            true => Ok(size),
            false => Err(WindowSizeRefused),
        }
    }

    fn is_within_range(self) -> bool {
        let range = Self::LEAST..=Self::MOST;
        range.contains(&self.width) && range.contains(&self.height)
    }
}

impl fmt::Display for WindowSize {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{}x{}", self.width, self.height)
    }
}

/// A stored size this launcher can use, or none: a size outside the range leaves the game to decide.
pub(crate) fn readable_size<'de, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<WindowSize>, D::Error> {
    let stored = Value::deserialize(deserializer)?;
    Ok(serde_json::from_value::<WindowSize>(stored)
        .ok()
        .filter(|size| size.is_within_range()))
}

/// What the launcher's window does while the game runs.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub enum WhilePlaying {
    /// Stays where it is.
    Open,
    /// Minimises once the game shows its window.
    #[default]
    Minimised,
    /// Hides once the game shows its window, and the launcher ends with the game unless it crashed.
    Closed,
}

impl WhilePlaying {
    pub(crate) fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// What the launcher does with its window around a run of the game.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DuringGame {
    pub while_playing: WhilePlaying,
    /// Whether a window minimised for the game comes back once the game closes.
    pub back_after_game: bool,
}

impl DuringGame {
    pub(crate) fn of(launcher: &LauncherSettings) -> Self {
        Self {
            while_playing: launcher.while_playing,
            back_after_game: launcher.back_after_game,
        }
    }
}

/// The window the game opens, as the launch asks for it: the instance's own choices over the launcher's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct GameWindow {
    /// `None` leaves the size to the game.
    pub size: Option<WindowSize>,
    pub fullscreen: bool,
}

impl GameWindow {
    /// What the game decides on its own.
    #[cfg(test)]
    pub(crate) const GAMES_OWN: Self = Self {
        size: None,
        fullscreen: false,
    };

    pub(crate) fn of(launcher: &LauncherSettings, own: &InstanceSettings) -> Self {
        Self {
            size: own.window_size.or(launcher_size(launcher)),
            fullscreen: own.fullscreen.unwrap_or(launcher.fullscreen),
        }
    }

    /// The game arguments that ask for this window, with `${resolution_width}` and `${resolution_height}` still to fill.
    pub(crate) fn arguments(&self, profile: &LaunchProfile) -> Vec<String> {
        let mut arguments = Vec::new();
        if self.size.is_some() {
            match profile.feature_arguments.get(RESOLUTION_FEATURE) {
                Some(named) => arguments.extend(named.iter().cloned()),
                None => {
                    arguments.extend(RESOLUTION_ARGUMENTS.iter().map(|text| (*text).to_owned()))
                }
            }
        }
        if self.fullscreen {
            arguments.push(FULLSCREEN_ARGUMENT.to_owned());
        }
        arguments
    }
}

impl fmt::Display for GameWindow {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (self.size, self.fullscreen) {
            (None, false) => Ok(()),
            (None, true) => write!(formatter, " in fullscreen"),
            (Some(size), false) => write!(formatter, " in a {size} window"),
            (Some(size), true) => write!(formatter, " in fullscreen over a {size} window"),
        }
    }
}

fn launcher_size(launcher: &LauncherSettings) -> Option<WindowSize> {
    launcher.window_size.filter(|_| launcher.window_size_on)
}

/// How the game window of an instance opens, as its Options page shows it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct GameWindowSettings {
    /// The launcher's size for a game without one of its own, `None` when the launcher leaves it to the game.
    pub launcher_size: Option<WindowSize>,
    pub launcher_fullscreen: bool,
    /// The instance's own size, `None` when it takes the launcher's.
    pub size: Option<WindowSize>,
    /// Whether the instance's game starts in fullscreen, `None` when it takes the launcher's choice.
    pub fullscreen: Option<bool>,
}

impl GameWindowSettings {
    pub(crate) fn of(launcher: &LauncherSettings, own: &InstanceSettings) -> Self {
        Self {
            launcher_size: launcher_size(launcher),
            launcher_fullscreen: launcher.fullscreen,
            size: own.window_size,
            fullscreen: own.fullscreen,
        }
    }
}

/// Where the game window of an instance takes its size from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum WindowSizeChoice {
    Launcher,
    Custom { width: u32, height: u32 },
}

impl WindowSizeChoice {
    pub(crate) fn checked(self) -> Result<Option<WindowSize>, WindowSizeRefused> {
        match self {
            Self::Launcher => Ok(None),
            Self::Custom { width, height } => WindowSize::checked(width, height).map(Some),
        }
    }
}

/// Where the game of an instance takes its fullscreen choice from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum FullscreenChoice {
    Launcher,
    Custom { on: bool },
}

impl FullscreenChoice {
    pub(crate) fn own(self) -> Option<bool> {
        match self {
            Self::Launcher => None,
            Self::Custom { on } => Some(on),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;

    fn launcher(size: Option<(u32, u32)>, on: bool, fullscreen: bool) -> LauncherSettings {
        LauncherSettings {
            window_size: size.map(|(width, height)| WindowSize { width, height }),
            window_size_on: on,
            fullscreen,
            ..LauncherSettings::default()
        }
    }

    fn own(size: Option<(u32, u32)>, fullscreen: Option<bool>) -> InstanceSettings {
        InstanceSettings {
            window_size: size.map(|(width, height)| WindowSize { width, height }),
            fullscreen,
            ..InstanceSettings::default()
        }
    }

    #[test]
    fn a_size_is_kept_only_within_the_range() {
        assert_eq!(
            WindowSize::checked(1280, 720),
            Ok(WindowSize {
                width: 1280,
                height: 720
            })
        );
        assert!(WindowSize::checked(320, 16384).is_ok());
        assert_eq!(WindowSize::checked(319, 720), Err(WindowSizeRefused));
        assert_eq!(WindowSize::checked(1280, 16385), Err(WindowSizeRefused));
        assert_eq!(WindowSize::checked(0, 0), Err(WindowSizeRefused));
        assert_eq!(
            WindowSizeRefused.to_string(),
            "The window is between 320 and 16384 pixels wide and high."
        );
    }

    #[test]
    fn the_instances_own_window_comes_before_the_launchers_which_counts_only_when_on() {
        let size = |width, height| Some(WindowSize { width, height });
        let games_own = GameWindow::of(&launcher(None, false, false), &own(None, None));
        assert_eq!(games_own, GameWindow::GAMES_OWN);

        let launchers = GameWindow::of(&launcher(Some((1280, 720)), true, true), &own(None, None));
        assert_eq!(launchers.size, size(1280, 720));
        assert!(launchers.fullscreen);

        let off = GameWindow::of(&launcher(Some((1280, 720)), false, false), &own(None, None));
        assert_eq!(off.size, None);

        let instances = GameWindow::of(
            &launcher(Some((1280, 720)), true, true),
            &own(Some((1920, 1080)), Some(false)),
        );
        assert_eq!(instances.size, size(1920, 1080));
        assert!(!instances.fullscreen);
    }

    #[test]
    fn the_window_is_asked_for_through_the_versions_own_arguments_when_it_names_them() {
        let mut profile = LaunchProfile {
            java: "java".into(),
            java_major: 21,
            main_class: "net.minecraft.client.main.Main".into(),
            jvm_arguments: Vec::new(),
            game_arguments: Vec::new(),
            feature_arguments: BTreeMap::new(),
            values: BTreeMap::new(),
            natives_dir: "natives".into(),
        };
        let window = GameWindow {
            size: Some(WindowSize {
                width: 1280,
                height: 720,
            }),
            fullscreen: true,
        };
        assert_eq!(
            window.arguments(&profile),
            [
                "--width",
                "${resolution_width}",
                "--height",
                "${resolution_height}",
                "--fullscreen"
            ]
        );
        assert!(GameWindow::GAMES_OWN.arguments(&profile).is_empty());

        profile.feature_arguments.insert(
            RESOLUTION_FEATURE.to_owned(),
            vec!["--size".to_owned(), "${resolution_width}".to_owned()],
        );
        assert_eq!(
            window.arguments(&profile),
            ["--size", "${resolution_width}", "--fullscreen"]
        );
        assert_eq!(window.to_string(), " in fullscreen over a 1280x720 window");
        assert_eq!(GameWindow::GAMES_OWN.to_string(), "");
    }

    #[test]
    fn the_options_page_sees_the_launchers_size_only_when_it_is_on() {
        let shown = GameWindowSettings::of(
            &launcher(Some((1280, 720)), false, true),
            &own(Some((800, 600)), None),
        );
        assert_eq!(shown.launcher_size, None);
        assert!(shown.launcher_fullscreen);
        assert_eq!(
            shown.size,
            Some(WindowSize {
                width: 800,
                height: 600
            })
        );
        assert_eq!(shown.fullscreen, None);
    }

    #[test]
    fn a_choice_is_checked_before_it_is_stored() {
        assert_eq!(WindowSizeChoice::Launcher.checked(), Ok(None));
        assert_eq!(
            WindowSizeChoice::Custom {
                width: 100,
                height: 100
            }
            .checked(),
            Err(WindowSizeRefused)
        );
        assert_eq!(FullscreenChoice::Launcher.own(), None);
        assert_eq!(FullscreenChoice::Custom { on: true }.own(), Some(true));
    }
}
