use std::io;

use launcher_auth::{AuthFailureKind, PlayerError};
use launcher_core::causes::log_causes;
use launcher_install::{InstallError, InstallFailureKind};
use serde::Serialize;

use crate::{
    game_window::WindowSizeRefused,
    hooks::{Hook, HookFailure, HookRefused},
    java::JavaProblem,
    jvm::{EnvironmentRefused, FlagRefused},
    share::ShareError,
    sources::SitesHidden,
    target::TargetRefused,
};

/// Why the game did not start or could not be followed. The text is what the player reads.
#[derive(Debug, thiserror::Error)]
pub enum GameError {
    #[error("The game is already running.")]
    AlreadyRunning,
    /// A stored setting keeps the game from starting: the Java picked for the instance cannot run it.
    #[error(transparent)]
    Settings(#[from] SettingsError),
    /// The pre-launch command failed, so the game was not started, or the wrapper could not start it.
    #[error(transparent)]
    Hook(#[from] HookFailure),
    #[error(transparent)]
    Install(#[from] InstallError),
    #[error("Could not prepare the game folder. Check that the disk is not full.")]
    Folder(#[source] io::Error),
    #[error("Could not start the game.")]
    Start(#[source] io::Error),
    #[error("The launcher lost track of the game.")]
    Wait(#[source] io::Error),
    #[error("A world of this instance is still being changed. Try again when that is done.")]
    WorldInUse,
    /// An update of the launcher is being installed, which ends this launcher.
    #[error("The launcher is about to restart for an update. Try again after the restart.")]
    LauncherUpdating,
    #[error(transparent)]
    Target(#[from] TargetRefused),
}

/// Why a setting was refused, was not stored or cannot be used. The text is what the player reads.
#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    /// The program the player picks as the Java cannot start the game, so it is not kept.
    #[error("{}", pick_text_of(.0))]
    JavaRefused(JavaProblem),
    /// The Java kept for the instance cannot start its game.
    #[error("{}", launch_text_of(.0))]
    JavaUnusable(JavaProblem),
    #[error(transparent)]
    Flag(#[from] FlagRefused),
    #[error(transparent)]
    Environment(#[from] EnvironmentRefused),
    #[error(transparent)]
    HookRefused(#[from] HookRefused),
    #[error(transparent)]
    WindowSize(#[from] WindowSizeRefused),
    #[error(transparent)]
    SitesHidden(#[from] SitesHidden),
    #[error("Could not save the settings.")]
    Save(#[source] io::Error),
    #[error("Could not read the stored settings, so nothing was changed.")]
    Unreadable(#[source] io::Error),
}

fn pick_text_of(problem: &JavaProblem) -> String {
    match problem.java() {
        Some(_) => problem.to_string(),
        None => format!("This program cannot start the game. {problem}"),
    }
}

fn launch_text_of(problem: &JavaProblem) -> String {
    match problem.java() {
        Some(_) => format!("{problem} Select another in Options."),
        None => format!(
            "The Java selected for this instance cannot start it. {problem} Select another in Options."
        ),
    }
}

/// What a failure of a game, settings or log command is to the window, which branches on it: the command's own reasons, or the kind of the install or sign-in trouble underneath. Travels in kebab-case, `AlreadyRunning` as `already-running`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "kebab-case")]
pub enum GameFailureKind {
    AlreadyRunning,
    /// The Java picked for the instance cannot start its game.
    Java,
    /// A JVM flag the player typed is the launcher's to set, or no flag.
    Flag,
    /// An environment variable the player typed is not `NAME=value`.
    Environment,
    /// A pre-launch command the player typed cannot be split into words.
    PreLaunch,
    /// A wrapper command the player typed cannot be split into words.
    Wrapper,
    /// A post-exit command the player typed cannot be split into words.
    PostExit,
    /// A hook command did not run through. The failure says which and what it printed.
    Hook,
    /// A window size the player typed is outside the range.
    WindowSize,
    /// The change would hide CurseForge and Modrinth both.
    SitesHidden,
    SignedOut,
    Folder,
    Start,
    Wait,
    Settings,
    SettingsUnreadable,
    NoLog,
    LogRead,
    ShareNetwork,
    ShareRefused,
    /// The server address the game was asked to join is not one.
    Address,
    /// The world the game was asked to open is not one of the instance, or came with a server to join as well.
    World,
    WorldInUse,
    LauncherUpdating,
    #[serde(untagged)]
    Install(InstallFailureKind),
    /// Renewing the sign-in failed for a reason of its own while the player stays signed in.
    #[serde(untagged)]
    Auth(AuthFailureKind),
}

impl GameError {
    pub(crate) fn kind(&self) -> GameFailureKind {
        match self {
            Self::AlreadyRunning => GameFailureKind::AlreadyRunning,
            Self::Settings(error) => error.kind(),
            Self::Hook(_) => GameFailureKind::Hook,
            Self::Install(error) => GameFailureKind::Install(error.kind()),
            Self::Folder(_) => GameFailureKind::Folder,
            Self::Start(_) => GameFailureKind::Start,
            Self::Wait(_) => GameFailureKind::Wait,
            Self::WorldInUse => GameFailureKind::WorldInUse,
            Self::LauncherUpdating => GameFailureKind::LauncherUpdating,
            Self::Target(TargetRefused::Address(_)) => GameFailureKind::Address,
            Self::Target(TargetRefused::World(_) | TargetRefused::Both) => GameFailureKind::World,
        }
    }
}

impl SettingsError {
    pub(crate) fn kind(&self) -> GameFailureKind {
        match self {
            Self::JavaRefused(_) | Self::JavaUnusable(_) => GameFailureKind::Java,
            Self::Flag(_) => GameFailureKind::Flag,
            Self::Environment(_) => GameFailureKind::Environment,
            Self::HookRefused(refused) => match refused.hook {
                Hook::PreLaunch => GameFailureKind::PreLaunch,
                Hook::Wrapper => GameFailureKind::Wrapper,
                Hook::PostExit => GameFailureKind::PostExit,
            },
            Self::WindowSize(_) => GameFailureKind::WindowSize,
            Self::SitesHidden(_) => GameFailureKind::SitesHidden,
            Self::Save(_) => GameFailureKind::Settings,
            Self::Unreadable(_) => GameFailureKind::SettingsUnreadable,
        }
    }
}

/// What the UI receives when the game cannot be started, a setting is refused or a log is not shared. Carries no token, and no path but what a failed hook command printed itself.
#[derive(Debug, Clone, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct GameFailure {
    pub kind: GameFailureKind,
    pub message: String,
    /// The hook command that failed and what it printed, with the kind `Hook`.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "bindings", ts(optional))]
    pub hook: Option<HookFailure>,
}

impl From<GameError> for GameFailure {
    fn from(error: GameError) -> Self {
        log_causes(&error);
        let kind = error.kind();
        let message = error.to_string();
        let hook = match error {
            GameError::Hook(failure) => Some(failure),
            _ => None,
        };
        Self {
            kind,
            message,
            hook,
        }
    }
}

impl From<SettingsError> for GameFailure {
    fn from(error: SettingsError) -> Self {
        log_causes(&error);
        Self {
            kind: error.kind(),
            message: error.to_string(),
            hook: None,
        }
    }
}

impl From<ShareError> for GameFailure {
    fn from(error: ShareError) -> Self {
        log_causes(&error);
        Self {
            kind: error.kind(),
            message: error.to_string(),
            hook: None,
        }
    }
}

impl From<PlayerError> for GameFailure {
    fn from(error: PlayerError) -> Self {
        let kind = match &error {
            PlayerError::SignedOut | PlayerError::Lost(_) => GameFailureKind::SignedOut,
            PlayerError::Renewal(error) => GameFailureKind::Auth(error.kind()),
        };
        Self {
            kind,
            message: error.to_string(),
            hook: None,
        }
    }
}

#[cfg(test)]
mod tests {
    use launcher_auth::AuthError;

    use super::*;
    use crate::java::JavaInfo;

    #[test]
    fn install_failure_keeps_its_own_kind_and_message() {
        let failure = GameFailure::from(GameError::from(InstallError::NotInstalled));
        assert_eq!(
            failure.kind,
            GameFailureKind::Install(InstallFailureKind::NotInstalled)
        );
        assert_eq!(failure.message, "The game is not installed yet.");
        let value = serde_json::to_value(failure).unwrap();
        assert_eq!(value["kind"], "not-installed");
    }

    #[test]
    fn player_failure_is_signed_out_unless_the_renewal_alone_failed() {
        let lost = GameFailure::from(PlayerError::Lost(AuthError::NotOwned));
        assert_eq!(lost.kind, GameFailureKind::SignedOut);
        let renewal = GameFailure::from(PlayerError::Renewal(AuthError::AppUnavailable));
        assert_eq!(
            renewal.kind,
            GameFailureKind::Auth(AuthFailureKind::AppUnavailable)
        );
        let value = serde_json::to_value(renewal).unwrap();
        assert_eq!(value["kind"], "app-unavailable");
    }

    #[test]
    fn a_java_problem_reads_as_a_refused_pick_or_as_a_launch_that_cannot_start() {
        let too_old = JavaProblem::TooOld {
            java: JavaInfo::for_tests("17.0.15", 17),
            needed: 21,
        };
        let texts = [
            SettingsError::JavaRefused(JavaProblem::Missing),
            SettingsError::JavaRefused(too_old.clone()),
            SettingsError::JavaUnusable(JavaProblem::NotJava),
            SettingsError::JavaUnusable(too_old),
        ]
        .map(|error| {
            assert_eq!(error.kind(), GameFailureKind::Java);
            error.to_string()
        });
        assert_eq!(
            texts,
            [
                "This program cannot start the game. The file no longer exists.",
                "Java 17.0.15 is too old for this version of Minecraft, which needs Java 21.",
                "The Java selected for this instance cannot start it. The program does not respond like Java. Select another in Options.",
                "Java 17.0.15 is too old for this version of Minecraft, which needs Java 21. Select another in Options.",
            ]
        );
    }

    #[test]
    fn a_refused_target_is_an_address_or_a_world_to_the_window() {
        let both = GameFailure::from(GameError::from(TargetRefused::Both));
        assert_eq!(both.kind, GameFailureKind::World);
        assert_eq!(
            both.message,
            "The game joins a server or opens a world, not both."
        );
        let address = launcher_servers::ServerAddress::parse("a b").unwrap_err();
        let address = GameFailure::from(GameError::from(TargetRefused::Address(address)));
        assert_eq!(address.kind, GameFailureKind::Address);
        assert_eq!(address.message, "This server address cannot be joined.");
        assert_eq!(serde_json::to_value(address).unwrap()["kind"], "address");
    }

    #[test]
    fn failure_serialises_kind_and_message_only() {
        let value = serde_json::to_value(GameFailure::from(GameError::AlreadyRunning)).unwrap();
        assert_eq!(value["kind"], "already-running");
        assert_eq!(value.as_object().unwrap().len(), 2);
    }

    #[test]
    fn a_failed_hook_travels_with_what_it_printed() {
        let failure = GameFailure::from(GameError::Hook(HookFailure {
            hook: Hook::PreLaunch,
            problem: "The pre-launch command ended with exit code 1.".into(),
            output: "fatal: not a git repository".into(),
        }));
        assert_eq!(failure.kind, GameFailureKind::Hook);
        assert_eq!(
            failure.message,
            "The pre-launch command ended with exit code 1."
        );
        let value = serde_json::to_value(failure).unwrap();
        assert_eq!(value["kind"], "hook");
        assert_eq!(value["hook"]["hook"], "pre-launch");
        assert_eq!(value["hook"]["output"], "fatal: not a git repository");
        let value = serde_json::to_value(GameFailure::from(SettingsError::HookRefused(
            crate::hooks::check(Hook::PostExit, "a \"b").unwrap_err(),
        )))
        .unwrap();
        assert_eq!(value["kind"], "post-exit");
        assert_eq!(value["message"], "Missing closing quote.");
    }
}
