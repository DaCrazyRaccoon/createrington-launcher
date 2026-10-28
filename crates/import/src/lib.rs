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

use launcher_api::{PackOffer, Project, ProjectSource};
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
    pub fn label(self) -> &'static str {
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
    /// The slug of the pack the app offers when `pack` is that pack: the instance's files go into the launcher's instance of it.
    pub createrington: Option<String>,
    /// In seconds since 1970. `None` when it was never played.
    pub last_played: Option<u64>,
    pub worlds: u32,
    /// The memory the launcher gives the game, in megabytes, when the instance has a setting of its own.
    pub memory_mb: Option<u64>,
    /// The modpack's picture on its site.
    pub icon_url: Option<String>,
    /// The name in the manifest of the modpack zip the instance was made from. The CurseForge app keeps it also for a zip the player imported, which has no link to its project.
    #[serde(skip)]
    pub manifest_name: Option<String>,
}

impl Found {
    /// Whether the import installs a modpack for the instance: the pack the app offers, or a pack its site knows.
    pub fn has_pack(&self) -> bool {
        self.createrington.is_some() || self.pack.is_some()
    }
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

/// Every instance of `launcher` under `roots`, each marked with the pack among `offers` it is. An instance whose game folder is gone is left out. Blocking work runs off the runtime.
pub async fn scan(
    roots: &Roots,
    launcher: Launcher,
    offers: &[PackOffer],
) -> Result<Scan, ImportError> {
    let roots = roots.clone();
    let scanned = tokio::task::spawn_blocking(move || match launcher {
        Launcher::Curseforge => curseforge::scan(&roots.home, &roots.data),
        Launcher::Modrinth => modrinth::scan(&roots.data),
        Launcher::Prism => prism::scan(&roots.data),
    })
    .await
    .map_err(io::Error::other)
    .and_then(|scanned| scanned)
    .map_err(|source| ImportError::Unreadable { launcher, source })?;
    let (installed, mut found) = scanned;
    for instance in &mut found {
        instance.createrington = ours(instance, offers);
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
pub async fn find(
    roots: &Roots,
    launcher: Launcher,
    folder: &str,
    offers: &[PackOffer],
) -> Result<Found, ImportError> {
    scan(roots, launcher, offers)
        .await?
        .found
        .into_iter()
        .find(|found| found.folder == folder)
        .ok_or(ImportError::Gone)
}

/// The slug of the pack among `offers` that `found` is: the one whose project its linked pack is, or for an instance without a link, the one on CurseForge whose project slug or name its manifest names, as a pack zip exported for CurseForge names itself.
fn ours(found: &Found, offers: &[PackOffer]) -> Option<String> {
    let is_ours = |project: &Project| match (&found.pack, &found.manifest_name) {
        (Some(pack), _) => project.source == pack.site && project.id == pack.project_id,
        (None, Some(name)) => {
            let name = name.trim();
            project.source == ProjectSource::Curseforge
                && !name.is_empty()
                && (project.slug.eq_ignore_ascii_case(name)
                    || project.name.trim().eq_ignore_ascii_case(name))
        }
        (None, None) => false,
    };
    offers
        .iter()
        .find(|offer| {
            offer
                .latest
                .as_ref()
                .and_then(|latest| latest.project.as_ref())
                .is_some_and(is_ours)
        })
        .map(|offer| offer.slug.clone())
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
    let at = chrono::DateTime::parse_from_rfc3339(time).ok()?;
    u64::try_from(at.timestamp())
        .ok()
        .filter(|seconds| *seconds > 0)
}

#[cfg(test)]
pub(crate) mod testing {
    use std::path::{Path, PathBuf};

    pub(crate) fn scratch_dir(test: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("launcher-import-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub(crate) fn write(path: &Path, contents: &str) {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, contents).unwrap();
    }

    pub(crate) fn world(game: &Path, name: &str) {
        write(&game.join("saves").join(name).join("level.dat"), "level");
    }
}

#[cfg(test)]
mod tests {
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

    fn offer() -> PackOffer {
        let offer: PackOffer = serde_json::from_str(
            r#"{"slug":"createrington","source":"curseforge","name":"Createrington","latest":{
                "version":"1.6.0","minecraftVersion":"1.21.1","modLoader":{"id":"neoforge-21.1.249"},
                "project":{"source":"curseforge","id":"1660984","slug":"createrington-rails-n-sails","kind":"modpack","name":"Createrington Rails 'n Sails","url":"https://www.curseforge.com/minecraft/modpacks/createrington-rails-n-sails"},
                "javaMajorVersion":21,
                "zip":{"fileId":9343667,"fileName":"cr-rails-n-sails-1.6.0.zip","url":"https://edge.forgecdn.net/files/9343/667/cr-rails-n-sails-1.6.0.zip","size":1,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d","servedBy":"curseforge"}
            }}"#,
        )
        .unwrap();
        assert!(offer
            .latest
            .as_ref()
            .is_some_and(|latest| latest.project.is_some()));
        offer
    }

    fn instance(manifest_name: &str, link: &str) -> String {
        format!(
            r#"{{"name": "{manifest_name}", "gameVersion": "1.21.1",
                "manifest": {{ "name": "{manifest_name}", "version": "1.6.0", "files": [] }}{link}}}"#
        )
    }

    #[tokio::test]
    async fn our_pack_is_known_by_its_project_or_else_by_the_name_its_zip_gives_it() {
        let home = testing::scratch_dir("ours");
        let instances = home.join("curseforge").join("minecraft").join("Instances");
        let file = curseforge::INSTANCE_FILE;
        let linked = r#", "projectID": 1660984, "fileID": 9343667"#;
        let other = r#", "projectID": 7, "fileID": 70"#;
        for (folder, contents) in [
            ("Linked", instance("Createrington Rails 'n Sails", linked)),
            ("Imported", instance("createrington-rails-n-sails", "")),
            ("Renamed", instance(" Createrington Rails 'n Sails ", "")),
            ("Other", instance("createrington-rails-n-sails", other)),
            ("Custom", instance("my-pack", "")),
        ] {
            testing::write(&instances.join(folder).join(file), &contents);
        }
        let roots = Roots {
            home: home.clone(),
            data: home.clone(),
        };

        let scanned = scan(&roots, Launcher::Curseforge, &[offer()])
            .await
            .unwrap();
        let ours = |folder: &str| {
            let found = scanned
                .found
                .iter()
                .find(|found| found.folder.ends_with(folder))
                .unwrap();
            found.createrington.as_deref()
        };

        assert_eq!(ours("Linked"), Some("createrington"));
        assert_eq!(ours("Imported"), Some("createrington"));
        assert_eq!(ours("Renamed"), Some("createrington"));
        assert_eq!(ours("Other"), None);
        assert_eq!(ours("Custom"), None);
        let unoffered = scan(&roots, Launcher::Curseforge, &[]).await.unwrap();
        assert!(unoffered
            .found
            .iter()
            .all(|found| found.createrington.is_none()));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn only_folders_with_a_level_dat_are_worlds() {
        let dir = testing::scratch_dir("worlds");
        testing::world(&dir, "world");
        testing::world(&dir, "Another");
        std::fs::create_dir_all(dir.join("saves").join("empty")).unwrap();
        assert_eq!(worlds_in(&dir), vec!["Another", "world"]);
        assert!(worlds_in(&dir.join("missing")).is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
