use std::fmt;

use launcher_install::LaunchProfile;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::{
    overridable::in_effect,
    stored::{InstanceSettings, LauncherSettings},
};

const RESOLUTION_FEATURE: &str = "has_custom_resolution";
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
    "The window must be between {} and {} pixels wide and high.",
    WindowSize::LEAST,
    WindowSize::MOST
)]
pub struct WindowSizeRefused;

impl WindowSize {
    /// The smallest width and height a player can choose.
    pub(crate) const LEAST: u32 = 320;
    /// The largest width and height a player can choose.
    pub(crate) const MOST: u32 = 16384;

    /// The size, once both sides are within the range a player can choose.
    pub(crate) fn checked(width: u32, height: u32) -> Result<Self, WindowSizeRefused> {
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
    /// Hides once the game shows its window, and the launcher ends with the game unless it crashed or the launcher is still busy.
    Closed,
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
            while_playing: launcher.preferences.while_playing,
            back_after_game: launcher.preferences.back_after_game,
        }
    }
}

/// How a run of the game left the launcher's window, for `AfterGame::of` to decide on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RunOver {
    /// What the window did when the game showed its own. `Open` when the game never showed one.
    pub put_away: WhilePlaying,
    /// The game started and did not crash.
    pub ended_well: bool,
    /// The start asked the launcher to keep out of the way afterwards, as a shortcut's does.
    pub quiet: bool,
    /// `DuringGame::back_after_game` as it is stored now.
    pub back_after_game: bool,
    /// The player closed the launcher's window while the game ran, which only hid it: the run still needed the launcher.
    pub closed_by_player: bool,
    /// Nothing brought a hidden window back while the game ran.
    pub still_hidden: bool,
    /// The launcher is still at something its end would cut off: a run of another instance, a change of a world, the download of its own update.
    pub still_busy: bool,
}

/// What the launcher's window does once the game has ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterGame {
    /// Stays as it is.
    Stay,
    /// Comes back to the front. A game that crashed or did not start always brings it back, and so does a hidden launcher that is still busy, which then shows what it is at.
    Show,
    /// The launcher ends with the game.
    Quit,
}

impl AfterGame {
    /// A launcher the player closed while the game ran ends with the game, as one hidden for it does, unless the game crashed or the window was brought back. A launcher that is still busy never ends: its hidden window comes back instead, since one that stayed hidden would be a launcher without a window.
    pub fn of(run: RunOver) -> Self {
        let stays_minimised = run.ended_well && (run.quiet || !run.back_after_game);
        let ends_with_game = run.ended_well && !run.still_busy;
        if run.closed_by_player && run.still_hidden {
            return match ends_with_game {
                true => Self::Quit,
                false => Self::Show,
            };
        }
        match run.put_away {
            WhilePlaying::Open => Self::Stay,
            WhilePlaying::Closed if ends_with_game && run.still_hidden => Self::Quit,
            WhilePlaying::Minimised if stays_minimised => Self::Stay,
            WhilePlaying::Closed | WhilePlaying::Minimised => Self::Show,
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
            size: in_effect(own.window_size.map(Some), launcher_size(launcher)),
            fullscreen: in_effect(own.fullscreen, launcher.preferences.fullscreen),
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
            launcher_fullscreen: launcher.preferences.fullscreen,
            size: own.window_size,
            fullscreen: own.fullscreen,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::*;
    use crate::preferences::Preferences;

    const RUN: RunOver = RunOver {
        put_away: WhilePlaying::Minimised,
        ended_well: true,
        quiet: false,
        back_after_game: true,
        closed_by_player: false,
        still_hidden: false,
        still_busy: false,
    };

    #[test]
    fn a_window_that_was_not_put_away_stays_as_it_is() {
        let open = RunOver {
            put_away: WhilePlaying::Open,
            ..RUN
        };
        assert_eq!(AfterGame::of(open), AfterGame::Stay);
        let crashed = RunOver {
            ended_well: false,
            ..open
        };
        assert_eq!(AfterGame::of(crashed), AfterGame::Stay);
    }

    #[test]
    fn a_minimised_window_comes_back_unless_the_player_or_the_start_said_not_to() {
        assert_eq!(AfterGame::of(RUN), AfterGame::Show);
        let not_wanted_back = RunOver {
            back_after_game: false,
            ..RUN
        };
        assert_eq!(AfterGame::of(not_wanted_back), AfterGame::Stay);
        let quiet = RunOver { quiet: true, ..RUN };
        assert_eq!(AfterGame::of(quiet), AfterGame::Stay);
        for crashed in [not_wanted_back, quiet] {
            let crashed = RunOver {
                ended_well: false,
                ..crashed
            };
            assert_eq!(AfterGame::of(crashed), AfterGame::Show);
        }
    }

    #[test]
    fn a_hidden_launcher_ends_with_the_game_unless_it_crashed_or_was_brought_back() {
        let hidden = RunOver {
            put_away: WhilePlaying::Closed,
            still_hidden: true,
            ..RUN
        };
        assert_eq!(AfterGame::of(hidden), AfterGame::Quit);
        let quiet = RunOver {
            quiet: true,
            back_after_game: false,
            ..hidden
        };
        assert_eq!(AfterGame::of(quiet), AfterGame::Quit);
        let crashed = RunOver {
            ended_well: false,
            ..hidden
        };
        assert_eq!(AfterGame::of(crashed), AfterGame::Show);
        let brought_back = RunOver {
            still_hidden: false,
            ..hidden
        };
        assert_eq!(AfterGame::of(brought_back), AfterGame::Show);
    }

    #[test]
    fn a_launcher_the_player_closed_ends_with_the_game_however_it_was_put_away() {
        for put_away in [
            WhilePlaying::Open,
            WhilePlaying::Minimised,
            WhilePlaying::Closed,
        ] {
            let closed = RunOver {
                put_away,
                closed_by_player: true,
                still_hidden: true,
                ..RUN
            };
            assert_eq!(AfterGame::of(closed), AfterGame::Quit, "{put_away:?}");
            let quiet = RunOver {
                quiet: true,
                back_after_game: false,
                ..closed
            };
            assert_eq!(AfterGame::of(quiet), AfterGame::Quit, "{put_away:?}");
            let crashed = RunOver {
                ended_well: false,
                ..closed
            };
            assert_eq!(AfterGame::of(crashed), AfterGame::Show, "{put_away:?}");
        }
    }

    #[test]
    fn a_hidden_launcher_that_is_still_busy_comes_back_instead_of_ending() {
        for put_away in [
            WhilePlaying::Open,
            WhilePlaying::Minimised,
            WhilePlaying::Closed,
        ] {
            for closed_by_player in [true, false] {
                let hidden = closed_by_player || put_away == WhilePlaying::Closed;
                let idle = RunOver {
                    put_away,
                    closed_by_player,
                    still_hidden: hidden,
                    ..RUN
                };
                let busy = RunOver {
                    still_busy: true,
                    ..idle
                };
                let what = format!("{put_away:?} {closed_by_player}");
                match hidden {
                    true => {
                        assert_eq!(AfterGame::of(idle), AfterGame::Quit, "{what}");
                        assert_eq!(AfterGame::of(busy), AfterGame::Show, "{what}");
                    }
                    false => assert_eq!(AfterGame::of(busy), AfterGame::of(idle), "{what}"),
                }
                let quiet = RunOver {
                    quiet: true,
                    back_after_game: false,
                    ..busy
                };
                assert_ne!(AfterGame::of(quiet), AfterGame::Quit, "{what}");
                let crashed = RunOver {
                    ended_well: false,
                    ..busy
                };
                let crashed_idle = RunOver {
                    ended_well: false,
                    ..idle
                };
                assert_eq!(
                    AfterGame::of(crashed),
                    AfterGame::of(crashed_idle),
                    "{what}"
                );
            }
        }
    }

    #[test]
    fn a_closed_launcher_that_was_brought_back_is_treated_as_one_that_was_never_closed() {
        for put_away in [
            WhilePlaying::Open,
            WhilePlaying::Minimised,
            WhilePlaying::Closed,
        ] {
            for ended_well in [true, false] {
                let never_closed = RunOver {
                    put_away,
                    ended_well,
                    ..RUN
                };
                let brought_back = RunOver {
                    closed_by_player: true,
                    ..never_closed
                };
                assert_eq!(
                    AfterGame::of(brought_back),
                    AfterGame::of(never_closed),
                    "{put_away:?} {ended_well}"
                );
            }
        }
    }

    fn launcher(size: Option<(u32, u32)>, on: bool, fullscreen: bool) -> LauncherSettings {
        LauncherSettings {
            window_size: size.map(|(width, height)| WindowSize { width, height }),
            window_size_on: on,
            preferences: Preferences {
                fullscreen,
                ..Preferences::default()
            },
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
            "The window must be between 320 and 16384 pixels wide and high."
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
}
