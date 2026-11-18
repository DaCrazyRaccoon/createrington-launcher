mod error;
mod icon;
#[cfg(target_os = "linux")]
mod linux;
#[cfg(windows)]
mod windows;

use std::path::{Path, PathBuf};

use launcher_core::files::{blocking, is_device_name, is_refused_in_names};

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

/// The program a shortcut starts: the launcher's executable, or the AppImage it runs from.
pub fn program() -> Result<PathBuf, ShortcutError> {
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
pub fn place(path: &Path) -> Result<PathBuf, ShortcutError> {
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

/// Writes the shortcut at the `place` of `path`, replacing a file there. Answers where it was written.
pub async fn write(shortcut: Shortcut, path: PathBuf) -> Result<PathBuf, ShortcutError> {
    let path = place(&path)?;
    blocking(ShortcutError::Write, move || {
        write_now(&shortcut, &path).map(|()| path)
    })
    .await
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
    use launcher_testing::Scratch;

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

        let written = write(shortcut, dir.join("Pack")).await.unwrap();

        assert_eq!(written, dir.join(format!("Pack.{}", EXTENSION.unwrap())));
        assert!(std::fs::metadata(&written).unwrap().len() > 0);
    }
}
