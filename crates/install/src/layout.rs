use std::path::{Component, Path, PathBuf};

use launcher_core::files::is_folded_by_windows;

const SHARED_DIR: &str = "shared";
const INSTANCES_DIR: &str = "instances";
const DATA_DIR: &str = "data";
const CACHE_DIR: &str = "cache";
const SETTINGS_FILE: &str = "settings.json";
const DOWNLOADS_FILE: &str = "downloads.sqlite";
const PROJECTS_FILE: &str = "projects.sqlite";
const WEBVIEW_DIR: &str = "webview";

/// Where the launcher keeps its files, below its local data folder. Every channel has a data folder of its own, and the folder holds folders only.
#[derive(Debug, Clone)]
pub struct Layout {
    root: PathBuf,
}

impl Layout {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    /// The local data folder itself.
    pub(crate) fn root(&self) -> &Path {
        &self.root
    }

    /// Java, the Minecraft client and the loader, for every instance.
    pub fn shared(&self) -> PathBuf {
        self.root.join(SHARED_DIR)
    }

    /// The folder every instance has its game folder in.
    pub(crate) fn instances(&self) -> PathBuf {
        self.root.join(INSTANCES_DIR)
    }

    /// What cannot be asked for again: the settings, the download history and what the launcher notes for itself.
    pub fn data(&self) -> PathBuf {
        self.root.join(DATA_DIR)
    }

    /// What can be deleted at any time: the launcher makes it anew, or goes on without it.
    pub fn cache(&self) -> PathBuf {
        self.root.join(CACHE_DIR)
    }

    /// The launcher's own settings, which every instance starts from.
    pub fn settings(&self) -> PathBuf {
        self.data().join(SETTINGS_FILE)
    }

    /// The history of what was downloaded.
    pub(crate) fn downloads(&self) -> PathBuf {
        self.data().join(DOWNLOADS_FILE)
    }

    /// The cache of what the app and the content sites said about projects.
    pub(crate) fn projects(&self) -> PathBuf {
        self.cache().join(PROJECTS_FILE)
    }

    /// The browser profile of the launcher's window. What the window remembers for itself goes with it, like a collapsed sidebar: a player sets that again with a click, so it is not kept apart from the cache. A setting that must last belongs in `settings`.
    pub fn webview(&self) -> PathBuf {
        self.cache().join(WEBVIEW_DIR)
    }
}

/// `path` when it stays below the folder it is joined to and names there the file it spells: plain names with forward slashes between them. A backslash is refused wherever it stands and on every system: Windows reads it as a slash, so a check that splits the text at `/` does not see the folders it makes. So is a name Windows opens another file for (`is_folded_by_windows`), like `pack.json.`: a check that compares the text does not see the file it lands on. And so is a name of nothing, as in `config//create.toml` or `mods/`: every system skips it, so the path is a second spelling of a file, which a check that compares the text takes for two.
pub(crate) fn safe_relative(path: &str) -> Option<PathBuf> {
    let is_refused = |name: &str| name.is_empty() || is_folded_by_windows(name);
    if path.contains('\\') || path.split('/').any(is_refused) {
        return None;
    }
    let path = Path::new(path);
    let mut parts = path.components().peekable();
    parts.peek()?;
    parts
        .all(|part| matches!(part, Component::Normal(_)))
        .then(|| path.to_owned())
}

/// `name` when it is one plain name, which stays in the folder it is put in and names nothing below it. A slash of either kind is refused wherever it stands and on every system: `a/` has one part too, and a marker named after it would land inside the folder it belongs next to.
pub(crate) fn single_name(name: &str) -> Option<&str> {
    let plain = !name.contains('/') && safe_relative(name).is_some();
    plain.then_some(name)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_paths_that_stay_inside_their_folder_are_safe() {
        assert_eq!(safe_relative("bin/java.exe"), Some("bin/java.exe".into()));
        assert_eq!(
            safe_relative("java-runtime-delta"),
            Some("java-runtime-delta".into())
        );
        for path in ["", "..", "../x", "bin/../../x", "/x", "bin/../x"] {
            assert_eq!(safe_relative(path), None, "{path}");
        }
        for path in [r"bin\java.exe", r"pack.json\x", r"bin/..\x", r"a\"] {
            assert_eq!(safe_relative(path), None, "{path}");
        }
    }

    #[test]
    fn a_second_spelling_of_a_path_is_not_safe_on_any_system() {
        for path in [
            "config//create.toml",
            "config///create.toml",
            "mods/",
            "mods/create.jar/",
            "mods//",
        ] {
            assert_eq!(safe_relative(path), None, "{path:?}");
        }
    }

    #[test]
    fn a_name_windows_opens_another_file_for_is_not_safe_on_any_system() {
        for path in [
            "pack.json.",
            "pack.json ",
            "pack.json..",
            "pack.json::$DATA",
            "pack.json:notes",
            "config./create.toml",
            "config /create.toml",
            "config/create.toml.",
            "config/a/./b",
            "config/nul",
            "config/COM1.toml",
            "aux/create.toml",
        ] {
            assert_eq!(safe_relative(path), None, "{path:?}");
        }
        for path in [
            "config/.hidden",
            "config/ leading space.toml",
            "config/two  spaces.toml",
            "config/a.b.c",
            "config/console.toml",
            "kubejs/assets/icon.png",
        ] {
            assert_eq!(safe_relative(path), Some(path.into()), "{path:?}");
        }
    }

    #[test]
    fn only_one_plain_name_is_a_single_name() {
        for name in ["1.21.1", "java-runtime-delta", "create.jar"] {
            assert_eq!(single_name(name), Some(name));
        }
        for name in ["", ".", "..", "../x", "a/b", "/x", "a/../b"] {
            assert_eq!(single_name(name), None, "{name}");
        }
        for name in ["a/", "a/.", "a//", r"a\", r"a\b"] {
            assert_eq!(single_name(name), None, "{name}");
        }
        for name in ["a.", "a ", "a:b", "a::$DATA", "nul"] {
            assert_eq!(single_name(name), None, "{name:?}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn windows_drives_and_shares_are_not_safe() {
        for path in [
            r"C:\x",
            "C:x",
            r"\x",
            r"..\x",
            r"bin\..\..\x",
            r"\\server\share\x",
        ] {
            assert_eq!(safe_relative(path), None, "{path}");
        }
    }

    #[test]
    fn the_data_folder_holds_folders_only() {
        let root = Path::new("root");
        let layout = Layout::new(root);

        assert_eq!(layout.shared(), root.join("shared"));
        assert_eq!(layout.instances(), root.join("instances"));
        assert_eq!(layout.data(), root.join("data"));
        assert_eq!(layout.cache(), root.join("cache"));
        assert_eq!(layout.settings(), root.join("data").join("settings.json"));
        assert_eq!(
            layout.downloads(),
            root.join("data").join("downloads.sqlite")
        );
        assert_eq!(
            layout.projects(),
            root.join("cache").join("projects.sqlite")
        );
        assert_eq!(layout.webview(), root.join("cache").join("webview"));
    }
}
