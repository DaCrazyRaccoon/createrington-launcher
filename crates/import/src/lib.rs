mod curseforge;
mod error;
mod holdings;
mod modrinth;
mod prism;
mod start;

use std::{
    io,
    path::{Path, PathBuf},
};

use launcher_api::ProjectSource;
use launcher_core::files::blocking;
use serde::{Deserialize, Serialize};

pub use error::{ImportError, ImportFailure, ImportFailureKind};
pub use holdings::{holdings, sizes, Holding, Kind, KindSize};
pub use start::{start, Started};

/// A launcher whose instances the player can import.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(
    feature = "bindings",
    derive(ts_rs::TS),
    ts(export, rename = "OtherLauncher")
)]
#[serde(rename_all = "kebab-case")]
pub enum Launcher {
    Curseforge,
    Modrinth,
    Prism,
}

impl Launcher {
    /// What the player calls it.
    pub(crate) fn label(self) -> &'static str {
        match self {
            Self::Curseforge => "CurseForge app",
            Self::Modrinth => "Modrinth App",
            Self::Prism => "Prism Launcher",
        }
    }
}

/// The folders the other launchers keep their instances under: the user's home folder and the user's application data folder (`%APPDATA%` on Windows).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Roots {
    pub home: PathBuf,
    pub data: PathBuf,
}

impl Roots {
    /// The folders of the user the launcher runs as. `None` when the system does not say where they are.
    pub fn of_user() -> Option<Self> {
        #[cfg(windows)]
        {
            Some(Self {
                home: std::env::var_os("USERPROFILE")?.into(),
                data: std::env::var_os("APPDATA")?.into(),
            })
        }
        #[cfg(target_os = "macos")]
        {
            let home = PathBuf::from(std::env::var_os("HOME")?);
            let data = home.join("Library").join("Application Support");
            Some(Self { home, data })
        }
        #[cfg(all(unix, not(target_os = "macos")))]
        {
            let home = PathBuf::from(std::env::var_os("HOME")?);
            let data = std::env::var_os("XDG_DATA_HOME")
                .map(PathBuf::from)
                .unwrap_or_else(|| home.join(".local").join("share"));
            Some(Self { home, data })
        }
    }
}

/// The modpack an instance of another launcher was installed from, as that launcher links it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct LinkedPack {
    pub site: ProjectSource,
    pub project_id: String,
    /// The ID of the version on the site: a CurseForge file ID, a Modrinth version ID.
    pub version_id: String,
    /// The modpack's name, when the launcher keeps it.
    pub name: Option<String>,
    /// The version as the modpack names it, like `1.5.2`, when the launcher keeps it.
    pub version: Option<String>,
}

/// One instance of another launcher.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(
    feature = "bindings",
    derive(ts_rs::TS),
    ts(export, rename = "FoundInstance")
)]
#[serde(rename_all = "camelCase")]
pub struct Found {
    pub launcher: Launcher,
    pub name: String,
    /// The game folder: worlds, options, mods. It tells the instances apart.
    pub folder: String,
    pub minecraft_version: String,
    /// The loader as a pack manifest names it, like `neoforge-21.1.249`. `None` for plain Minecraft.
    pub loader: Option<String>,
    pub pack: Option<LinkedPack>,
    /// Whether importing the instance installs a modpack before it copies, as `start` goes about it: always for an instance linked to a modpack, whose new instance installs it, and never for one without.
    pub installs: bool,
    /// In seconds since 1970. `None` when it was never played.
    pub last_played: Option<u64>,
    pub worlds: u32,
    /// The memory the launcher gives the game, in megabytes, when the instance has a setting of its own.
    pub memory_mb: Option<u64>,
    /// The modpack's picture on its site.
    pub icon_url: Option<String>,
}

/// What one launcher has on this computer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(
    feature = "bindings",
    derive(ts_rs::TS),
    ts(export, rename = "LauncherScan")
)]
#[serde(rename_all = "camelCase")]
pub struct Scan {
    pub launcher: Launcher,
    /// Whether the launcher's folder is there at all.
    pub installed: bool,
    /// The last played first, then by name.
    pub found: Vec<Found>,
}

/// Every instance of `launcher` under `roots`, each marked with whether importing it installs a modpack. An instance whose game folder is gone is left out. Blocking work runs off the runtime.
pub async fn scan(roots: &Roots, launcher: Launcher) -> Result<Scan, ImportError> {
    let roots = roots.clone();
    let scanned = reading(launcher, move || match launcher {
        Launcher::Curseforge => curseforge::scan(&roots.home, &roots.data),
        Launcher::Modrinth => modrinth::scan(&roots.data),
        Launcher::Prism => prism::scan(&roots.data),
    });
    let (installed, mut found) = scanned.await?;
    for instance in &mut found {
        instance.installs = instance.pack.is_some();
    }
    found.sort_by(|a, b| {
        b.last_played
            .cmp(&a.last_played)
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    Ok(Scan {
        launcher,
        installed,
        found,
    })
}

/// The instance of `launcher` whose game folder is `folder`, as a scan finds it now. `Gone` when there is none.
pub async fn find(roots: &Roots, launcher: Launcher, folder: &str) -> Result<Found, ImportError> {
    scan(roots, launcher)
        .await?
        .found
        .into_iter()
        .find(|found| found.folder == folder)
        .ok_or(ImportError::Gone)
}

/// Runs work that reads the files of `launcher` off the async runtime. Work that fails, or never answers, is `Unreadable`.
pub(crate) async fn reading<T: Send + 'static>(
    launcher: Launcher,
    work: impl FnOnce() -> io::Result<T> + Send + 'static,
) -> Result<T, ImportError> {
    let unreadable = move |source| ImportError::Unreadable { launcher, source };
    blocking(unreadable, move || work().map_err(unreadable)).await
}

/// The worlds of a game folder: the folders in `saves` that hold a `level.dat`, by name.
pub(crate) fn worlds_in(folder: &Path) -> Vec<String> {
    let Ok(entries) = std::fs::read_dir(folder.join("saves")) else {
        return Vec::new();
    };
    let mut worlds: Vec<String> = entries
        .flatten()
        .filter(|entry| entry.path().join("level.dat").is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    worlds.sort_by_key(|name| name.to_lowercase());
    worlds
}

/// A loader as a pack manifest names it, from the loader's name and version as a launcher keeps them. `None` for plain Minecraft.
pub(crate) fn loader_named(loader: &str, version: Option<&str>) -> Option<String> {
    let loader = loader.trim().to_lowercase();
    let version = version.map(str::trim).filter(|version| !version.is_empty());
    match (loader.as_str(), version) {
        ("" | "vanilla" | "minecraft", _) | (_, None) => None,
        (loader, Some(version)) => Some(format!("{loader}-{version}")),
    }
}

/// Seconds since 1970 of a time a launcher wrote as RFC 3339. `None` for one it cannot read, and for the zero time of .NET a launcher writes for never.
pub(crate) fn seconds_of(time: &str) -> Option<u64> {
    let at = time.parse::<jiff::Timestamp>().ok()?;
    u64::try_from(at.as_second())
        .ok()
        .filter(|seconds| *seconds > 0)
}

#[cfg(test)]
pub(crate) mod testing {
    use std::{
        future::Future,
        path::{Path, PathBuf},
        pin::Pin,
        sync::Arc,
    };

    use launcher_api::{AppSession, Build};
    use launcher_content::Modrinth;
    use launcher_core::config::Channel;
    use launcher_install::{AppHost, Installers, Instances, PackSites};

    struct NoSession;

    impl AppSession for NoSession {
        fn bearer(&self) -> Pin<Box<dyn Future<Output = Option<String>> + Send + '_>> {
            Box::pin(async { None })
        }

        fn refused<'a>(&'a self, _: &'a str) -> Pin<Box<dyn Future<Output = ()> + Send + 'a>> {
            Box::pin(async {})
        }
    }

    /// The installers and instances of a launcher whose data folder is `root`, with the app and Modrinth out of reach.
    pub(crate) fn launcher_in(root: &Path) -> (Installers, Instances) {
        let nowhere = launcher_testing::unreachable_url();
        let instances = Instances::new(root, Channel::Dev);
        let app = AppHost {
            base_url: nowhere.clone(),
            build: Build {
                version: "0.5.4".into(),
                platform: "windows-x86_64".into(),
            },
            session: Arc::new(NoSession),
        };
        let sites = PackSites {
            modrinth: Arc::new(Modrinth::at(&nowhere).unwrap()),
            curseforge_key: None,
        };
        let installers = Installers::new(root, instances.clone(), app, sites).unwrap();
        (installers, instances)
    }

    pub(crate) fn write(path: &Path, contents: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }

    pub(crate) fn world(game: &Path, name: &str) {
        write(&game.join("saves").join(name).join("level.dat"), "level");
    }

    /// Every file under `folder` with what it holds, by its path from there, in order.
    pub(crate) fn files_under(folder: &Path) -> Vec<(PathBuf, Vec<u8>)> {
        let mut files = Vec::new();
        let mut folders = vec![folder.to_owned()];
        while let Some(next) = folders.pop() {
            for entry in std::fs::read_dir(next).unwrap() {
                let path = entry.unwrap().path();
                if path.is_dir() {
                    folders.push(path);
                } else {
                    let name = path.strip_prefix(folder).unwrap().to_owned();
                    files.push((name, std::fs::read(&path).unwrap()));
                }
            }
        }
        files.sort();
        files
    }
}

#[cfg(test)]
mod tests {
    use launcher_testing::Scratch;

    use super::*;

    #[test]
    fn loaders_are_named_as_a_manifest_names_them() {
        assert_eq!(
            loader_named("neoforge", Some("21.1.222")).as_deref(),
            Some("neoforge-21.1.222")
        );
        assert_eq!(
            loader_named("Fabric", Some("0.16.10")).as_deref(),
            Some("fabric-0.16.10")
        );
        assert_eq!(loader_named("vanilla", Some("1.21.1")), None);
        assert_eq!(loader_named("forge", None), None);
    }

    #[test]
    fn times_are_read_and_the_zero_time_is_never() {
        assert_eq!(seconds_of("2026-10-03T12:39:48.316Z"), Some(1_791_031_188));
        assert_eq!(seconds_of("0001-01-01T00:00:00Z"), None);
        assert_eq!(seconds_of("0001-01-01T00:00:00"), None);
        assert_eq!(seconds_of(""), None);
    }

    fn instance(manifest_name: &str, link: &str) -> String {
        format!(
            r#"{{"name": "{manifest_name}", "gameVersion": "1.21.1",
                "manifest": {{ "name": "{manifest_name}", "version": "1.6.0", "files": [] }}{link}}}"#
        )
    }

    #[tokio::test]
    async fn only_an_instance_linked_to_a_modpack_installs_one_whatever_the_pack_is_called() {
        let home = Scratch::new("installs");
        let instances = home.join("curseforge").join("minecraft").join("Instances");
        let file = curseforge::INSTANCE_FILE;
        let ours = r#", "projectID": 1660984, "fileID": 9343667"#;
        let other = r#", "projectID": 7, "fileID": 70"#;
        for (folder, contents) in [
            ("Linked", instance("Createrington Rails 'n Sails", ours)),
            ("Imported", instance("createrington-rails-n-sails", "")),
            ("Other", instance("createrington-rails-n-sails", other)),
            ("Custom", instance("my-pack", "")),
        ] {
            testing::write(&instances.join(folder).join(file), &contents);
        }
        let roots = Roots {
            home: home.to_path_buf(),
            data: home.to_path_buf(),
        };

        let scanned = scan(&roots, Launcher::Curseforge).await.unwrap();
        let found = |folder: &str| {
            let found = scanned.found.iter();
            let mut found = found.filter(|found| found.folder.ends_with(folder));
            found.next().unwrap()
        };

        assert!(found("Linked").installs && found("Other").installs);
        assert!(
            !found("Imported").installs,
            "a zip of our pack without a link is an instance without a pack, like any other"
        );
        assert!(!found("Custom").installs, "no pack, so only the game");
        let linked = find(&roots, Launcher::Curseforge, &found("Linked").folder).await;
        assert_eq!(linked.unwrap(), *found("Linked"));
    }

    #[test]
    fn only_folders_with_a_level_dat_are_worlds() {
        let dir = Scratch::new("worlds");
        testing::world(&dir, "world");
        testing::world(&dir, "Another");
        std::fs::create_dir_all(dir.join("saves").join("empty")).unwrap();
        assert_eq!(worlds_in(&dir), vec!["Another", "world"]);
        assert!(worlds_in(&dir.join("missing")).is_empty());
    }
}
