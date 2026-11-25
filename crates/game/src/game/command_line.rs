use std::{collections::HashMap, path::Path};

use launcher_install::LaunchProfile;

use super::Player;
use crate::{game_window::GameWindow, target::Target};

const LAUNCHER_NAME: &str = "createrington-launcher";
const USER_TYPE: &str = "msa";

pub(super) fn arguments(
    profile: &LaunchProfile,
    player: &Player,
    game_directory: &Path,
    memory_mb: u64,
    jvm_flags: &[String],
    target: Option<&Target>,
    window: &GameWindow,
) -> Vec<String> {
    let width = window.size.map(|size| size.width.to_string());
    let height = window.size.map(|size| size.height.to_string());
    let mut values: HashMap<&str, &str> = profile
        .values
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    let game_directory = game_directory.to_string_lossy();
    values.extend([
        ("auth_player_name", player.name.as_str()),
        ("auth_uuid", player.uuid.as_str()),
        ("auth_access_token", player.access_token.as_str()),
        ("auth_xuid", ""),
        ("clientid", ""),
        ("user_type", USER_TYPE),
        ("game_directory", &*game_directory),
        ("launcher_name", LAUNCHER_NAME),
        ("launcher_version", env!("CARGO_PKG_VERSION")),
    ]);
    let joining = target.and_then(|target| {
        let arguments = profile.feature_arguments.get(target.feature());
        if arguments.is_none() {
            log::warn!(
                "this version of Minecraft cannot start {target}, it opens on the title screen"
            );
        }
        values.insert(target.placeholder(), target.place());
        arguments
    });
    if let (Some(width), Some(height)) = (&width, &height) {
        values.insert("resolution_width", width);
        values.insert("resolution_height", height);
    }

    let fill = |argument: &String| substitute(argument, &values);
    let mut arguments: Vec<String> = profile.jvm_arguments.iter().map(fill).collect();
    arguments.push(format!("-Xmx{memory_mb}M"));
    arguments.extend(jvm_flags.iter().cloned());
    arguments.push(profile.main_class.clone());
    arguments.extend(profile.game_arguments.iter().map(fill));
    arguments.extend(joining.into_iter().flatten().map(fill));
    arguments.extend(window.arguments(profile).iter().map(fill));
    arguments
}

/// The memory and the player's flags as one line for a hook, a flag with a space in it quoted.
pub(super) fn java_args(memory_mb: u64, flags: &[String]) -> String {
    let mut line = format!("-Xmx{memory_mb}M");
    for flag in flags {
        line.push(' ');
        match flag.contains(char::is_whitespace) {
            true => {
                line.push('"');
                line.push_str(flag);
                line.push('"');
            }
            false => line.push_str(flag),
        }
    }
    line
}

pub(super) fn substitute(argument: &str, values: &HashMap<&str, &str>) -> String {
    let mut filled = String::with_capacity(argument.len());
    let mut rest = argument;
    while let Some(start) = rest.find("${") {
        let Some(length) = rest[start..].find('}') else {
            break;
        };
        let name = &rest[start + 2..start + length];
        filled.push_str(&rest[..start]);
        match values.get(name) {
            Some(value) => filled.push_str(value),
            None => filled.push_str(&rest[start..=start + length]),
        }
        rest = &rest[start + length + 1..];
    }
    filled.push_str(rest);
    filled
}
