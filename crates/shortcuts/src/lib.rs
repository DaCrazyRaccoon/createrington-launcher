mod error;
mod icon;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

use std::path::{Path, PathBuf};

use launcher_core::{
    files::{is_device_name, is_refused_in_names},
    launch::LaunchRequest,
};
use launcher_game::Target;
use launcher_install::Instance;

use error::blocking;

pub use error::{ShortcutError, ShortcutFailure, ShortcutFailureKind};
pub use icon::{IconError, Icons};

const FALLBACK_NAME: &str = "Createrington";

/// The extension of a shortcut file on this system, `None` where the launcher makes none.
pub const EXTENSION: Option<&str> = if cfg!(windows) {
    Some("lnk")
} else if cfg!(target_os = "linux") {
    Some("desktop")
} else {
    None
};

/// A file that starts the launcher with arguments, as the system's desktop shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Shortcut {
    pub program: PathBuf,
    pub arguments: Vec<String>,
    pub name: String,
    pub description: String,
    /// The picture the shortcut shows. `None` shows the launcher's own.
    pub icon: Option<PathBuf>,
}

impl Shortcut {
    /// The shortcut called `name` that has the launcher at `program` start `instance`, on `target` when there is one. Its description says which: a server joined, a world played, or the instance alone.
    pub fn to(
        instance: &Instance,
        target: Option<&Target>,
        name: &str,
        program: PathBuf,
        icon: Option<PathBuf>,
    ) -> Self {
        let description = match target {
            Some(Target::Server { .. }) => format!("Join {name} in {}", instance.name),
            Some(Target::World { .. }) => format!("Play {name} in {}", instance.name),
            None => format!("Play {}", instance.name),
        };
        let request = LaunchRequest {
            instance: instance.id.to_string(),
            server: target.and_then(Target::server).map(str::to_owned),
            world: target.and_then(Target::world).map(str::to_owned),
        };
        Self {
            program,
            arguments: request.args(),
            name: name.to_owned(),
            description,
            icon,
        }
    }
}

/// The program a shortcut starts: the launcher's executable, or the AppImage it runs from. An error on a system the launcher makes no shortcuts on.
pub fn program() -> Result<PathBuf, ShortcutError> {
    if EXTENSION.is_none() {
        return Err(ShortcutError::Unsupported);
    }
    if cfg!(target_os = "linux") {
        if let Some(image) = std::env::var_os("APPIMAGE").filter(|image| !image.is_empty()) {
            return Ok(PathBuf::from(image));
        }
    }
    std::env::current_exe().map_err(ShortcutError::Program)
}

/// The file name a shortcut called `name` is offered under: what no system refuses in a name, a `_` in front of the name of a device, with the shortcut extension.
pub fn file_name(name: &str) -> Option<String> {
    let extension = EXTENSION?;
    let cleaned: String = name
        .chars()
        .filter(|character| !is_refused_in_names(*character))
        .collect();
    let stem = match cleaned.trim().trim_end_matches(['.', ' ']) {
        "" => FALLBACK_NAME.to_owned(),
        device if is_device_name(device) => format!("_{device}"),
        stem => stem.to_owned(),
    };
    Some(format!("{stem}.{extension}"))
}

/// Where a shortcut picked at `path` is written: the path with the shortcut extension added when it has none. A path with another extension is refused, since a save dialog may answer the program behind an existing shortcut.
pub(crate) fn place(path: &Path) -> Result<PathBuf, ShortcutError> {
    let extension = EXTENSION.ok_or(ShortcutError::Unsupported)?;
    match path.extension() {
        None => {
            let mut named = path.as_os_str().to_owned();
            named.push(".");
            named.push(extension);
            Ok(PathBuf::from(named))
        }
        Some(found) if found.eq_ignore_ascii_case(extension) && !path.is_dir() => {
            Ok(path.to_path_buf())
        }
        Some(_) => Err(ShortcutError::Place(extension)),
    }
}

/// Writes the shortcut at the `place` of `path`, replacing a file there. Answers the name it has there, without the extension: the player may have typed another than the shortcut's own.
pub async fn write(shortcut: Shortcut, path: PathBuf) -> Result<String, ShortcutError> {
    let path = place(&path)?;
    let written = path.clone();
    let name = shortcut.name.clone();
    blocking(move || write_now(&shortcut, &path)).await?;
    log::info!("shortcut {name} written at {}", written.display());
    let stem = written.file_stem().map(|stem| stem.to_string_lossy());
    Ok(stem.map_or(name, |stem| stem.into_owned()))
}

#[cfg(windows)]
fn write_now(shortcut: &Shortcut, path: &Path) -> Result<(), ShortcutError> {
    windows::write(shortcut, path).map_err(ShortcutError::Write)
}

#[cfg(target_os = "linux")]
fn write_now(shortcut: &Shortcut, path: &Path) -> Result<(), ShortcutError> {
    linux::write(shortcut, path).map_err(ShortcutError::Write)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn write_now(_shortcut: &Shortcut, _path: &Path) -> Result<(), ShortcutError> {
    Err(ShortcutError::Unsupported)
}

#[cfg(test)]
mod tests {
    use launcher_saves::Saves;
    use launcher_testing::{instance_in, remove, Scratch};

    use super::*;

    #[test]
    fn a_name_loses_what_a_file_name_cannot_hold() {
        let extension = EXTENSION.unwrap();
        assert_eq!(
            file_name("Create: Above & Beyond").unwrap(),
            format!("Create Above & Beyond.{extension}")
        );
        assert_eq!(file_name("a/b\\c?.. ").unwrap(), format!("abc.{extension}"));
        assert_eq!(
            file_name(" ?* ").unwrap(),
            format!("Createrington.{extension}")
        );
    }

    #[test]
    fn a_shortcut_is_never_named_as_a_device_is() {
        let extension = EXTENSION.unwrap();
        for (name, stem) in [
            ("CON", "_CON"),
            ("nul", "_nul"),
            ("COM1", "_COM1"),
            ("lpt¹", "_lpt¹"),
            ("aux?.", "_aux"),
            ("Console", "Console"),
        ] {
            assert_eq!(file_name(name).unwrap(), format!("{stem}.{extension}"));
        }
    }

    #[test]
    fn a_place_without_an_extension_gets_one() {
        let extension = EXTENSION.unwrap();
        let place = place(Path::new("desktop/Createrington")).unwrap();
        assert_eq!(
            place,
            PathBuf::from(format!("desktop/Createrington.{extension}"))
        );
        let named = format!("desktop/Pack 1.2.{}", extension.to_uppercase());
        assert_eq!(
            super::place(Path::new(&named)).unwrap(),
            PathBuf::from(&named)
        );
    }

    #[test]
    fn a_place_with_another_extension_is_refused() {
        assert!(matches!(
            place(Path::new("install/createrington-launcher.exe")),
            Err(ShortcutError::Place(_))
        ));
    }

    #[cfg(any(windows, target_os = "linux"))]
    #[tokio::test]
    async fn a_shortcut_is_written_where_it_was_asked() {
        let dir = Scratch::new("shortcut");
        std::fs::create_dir_all(&dir).unwrap();
        let shortcut = Shortcut {
            program: std::env::current_exe().unwrap(),
            arguments: vec!["--play".into(), "abc".into()],
            name: "Pack".into(),
            description: "Play Pack".into(),
            icon: None,
        };

        let written = write(shortcut.clone(), dir.join("Pack")).await.unwrap();

        assert_eq!(written, "Pack");
        let file = dir.join(format!("Pack.{}", EXTENSION.unwrap()));
        assert!(std::fs::metadata(&file).unwrap().len() > 0);
        let renamed = write(shortcut, dir.join("My pack")).await.unwrap();
        assert_eq!(renamed, "My pack");
    }

    async fn checked(instance: &Instance, server: Option<&str>, world: Option<&str>) -> Target {
        let saves = Saves::new(remove);
        let asked = |text: Option<&str>| text.map(str::to_owned);
        Target::checked(instance, asked(server), asked(world), &saves)
            .await
            .unwrap()
            .unwrap()
    }

    #[tokio::test]
    async fn a_shortcut_asks_the_launcher_for_the_instance_and_says_what_it_starts() {
        let dir = Scratch::new("shortcut-to");
        let mut instance = instance_in(&dir).await;
        instance.name = "Rails 'n Sails".to_owned();
        let world = Saves::folder(&instance).join("New World");
        std::fs::create_dir_all(&world).unwrap();
        std::fs::write(world.join("level.dat"), b"level").unwrap();
        let id = instance.id.to_string();
        let program = PathBuf::from("launcher");

        let alone = Shortcut::to(&instance, None, "Rails", program.clone(), None);
        assert_eq!(alone.arguments, ["--play", id.as_str()]);
        assert_eq!(alone.description, "Play Rails 'n Sails");
        assert_eq!(alone.name, "Rails");
        assert_eq!(alone.program, program);

        let server = checked(&instance, Some("MC.Example.com"), None).await;
        let icon = Some(PathBuf::from("icon.ico"));
        let joining = Shortcut::to(&instance, Some(&server), "Friends", program.clone(), icon);
        assert_eq!(
            joining.arguments,
            ["--play", id.as_str(), "--server", "mc.example.com"]
        );
        assert_eq!(joining.description, "Join Friends in Rails 'n Sails");
        assert_eq!(joining.icon, Some(PathBuf::from("icon.ico")));

        let world = checked(&instance, None, Some("New World")).await;
        let opening = Shortcut::to(&instance, Some(&world), "Base", program, None);
        assert_eq!(
            opening.arguments,
            ["--play", id.as_str(), "--world", "New World"]
        );
        assert_eq!(opening.description, "Play Base in Rails 'n Sails");
        assert_eq!(
            LaunchRequest::from_args(opening.arguments).unwrap().world,
            Some("New World".to_owned())
        );
    }
}
