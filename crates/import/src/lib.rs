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

use launcher_api::{PackOffer, ProjectSource};
use launcher_core::files::blocking;
use launcher_install::{Instance, InstanceId, Instances, Origin};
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

/// An instance of the launcher that holds the modpack an instance of another launcher is linked to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(
    feature = "bindings",
    derive(ts_rs::TS),
    ts(export, rename = "ExistingInstance")
)]
#[serde(rename_all = "camelCase")]
pub struct Existing {
    pub id: InstanceId,
    pub name: String,
    /// The name of its game folder, which tells it from another instance of the same name.
    pub folder: String,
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
    /// The launcher's own instances of the modpack `pack` names, the oldest first, whatever version of it they hold: the import asks whether it is a second copy or takes the place of one of them. An instance of the pack the app offers counts when the app's list names that project for it. Empty without a link.
    pub existing: Vec<Existing>,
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

/// What a scan looks the launcher's own instances of a modpack up in: the instances, and the app's offers, which say which project the app's own packs are.
#[derive(Clone, Copy)]
pub struct Own<'a> {
    pub offers: &'a [PackOffer],
    pub instances: &'a Instances,
}

/// Every instance of `launcher` under `roots`, each marked with whether importing it installs a modpack and, when `own` is given, with the launcher's instances that hold the same modpack. Without `own` nothing is asked of the app or of the launcher's instances and `existing` stays empty: for a caller that only reads what an instance holds. An instance whose game folder is gone is left out. Instances that cannot be listed count as none, which is logged. Blocking work runs off the runtime.
pub async fn scan(
    roots: &Roots,
    launcher: Launcher,
    own: Option<Own<'_>>,
) -> Result<Scan, ImportError> {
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
    if let Some(own) = own.filter(|_| found.iter().any(|found| found.pack.is_some())) {
        let listed = own.instances.list().await.unwrap_or_else(|error| {
            log::warn!("the instances are not known, an import asks about none of them: {error}");
            Vec::new()
        });
        for instance in &mut found {
            instance.existing = existing_of(instance.pack.as_ref(), &listed, own.offers);
        }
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

/// The instance of `launcher` whose game folder is `folder`, as a scan with `own` finds it now. `Gone` when there is none.
pub async fn find(
    roots: &Roots,
    launcher: Launcher,
    folder: &str,
    own: Option<Own<'_>>,
) -> Result<Found, ImportError> {
    scan(roots, launcher, own)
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

fn existing_of(pack: Option<&LinkedPack>, own: &[Instance], offers: &[PackOffer]) -> Vec<Existing> {
    let Some(pack) = pack else {
        return Vec::new();
    };
    let is_this = |site: ProjectSource, project_id: Option<&str>| {
        site == pack.site && project_id == Some(pack.project_id.as_str())
    };
    let holds = |instance: &Instance| match &instance.origin {
        Origin::Curseforge { project_id, .. } => {
            is_this(ProjectSource::Curseforge, project_id.as_deref())
        }
        Origin::Modrinth { project_id, .. } => {
            is_this(ProjectSource::Modrinth, project_id.as_deref())
        }
        Origin::Createrington { slug } => offers
            .iter()
            .filter(|offer| offer.slug == *slug)
            .filter_map(|offer| offer.latest.as_ref()?.project.as_ref())
            .any(|project| is_this(project.source.clone(), Some(project.id.as_str()))),
        Origin::Custom { .. } => false,
    };
    own.iter()
        .filter(|instance| holds(instance))
        .map(|instance| Existing {
            id: instance.id.clone(),
            name: instance.name.clone(),
            folder: instance.folder_name(),
        })
        .collect()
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

    use launcher_api::{AppSession, Build, PackOffer};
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

    /// The pack `slug` as the app offers it, with CurseForge's project 1660984.
    pub(crate) fn offer_of(slug: &str) -> PackOffer {
        let offer: PackOffer = serde_json::from_str(&format!(
            r#"{{"slug":"{slug}","source":"curseforge","name":"Createrington","latest":{{
                "version":"1.6.0","minecraftVersion":"1.21.1","modLoader":{{"id":"neoforge-21.1.249"}},
                "project":{{"source":"curseforge","id":"1660984","slug":"createrington-rails-n-sails","kind":"modpack","name":"Createrington Rails 'n Sails","url":"https://www.curseforge.com/minecraft/modpacks/createrington-rails-n-sails"}},
                "javaMajorVersion":21,
                "zip":{{"fileId":9343667,"fileName":"cr-rails-n-sails-1.6.0.zip","url":"https://edge.forgecdn.net/files/9343/667/cr-rails-n-sails-1.6.0.zip","size":1,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d","servedBy":"curseforge"}}
            }}}}"#
        ))
        .unwrap();
        assert!(offer
            .latest
            .as_ref()
            .is_some_and(|latest| latest.project.is_some()));
        offer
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

        let launcher = Launcher::Curseforge;

        let scanned = scan(&roots, launcher, None).await.unwrap();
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
        let linked = find(&roots, launcher, &found("Linked").folder, None).await;
        assert_eq!(linked.unwrap(), *found("Linked"));
    }

    fn own_instance(launcher: &Path, folder: &str, id: &str, origin: &str) {
        let file = launcher
            .join("instances")
            .join(folder)
            .join("instance.json");
        let stored = format!(
            r#"{{"format":1,"id":"{id}","name":"Rails","channel":"dev","origin":{origin},"createdAt":{}}}"#,
            4_000_000_000 + id.len() as u64
        );
        testing::write(&file, &stored);
    }

    #[tokio::test]
    async fn the_launchers_instances_of_the_same_modpack_are_named_and_no_other() {
        let home = Scratch::new("existing");
        let instances = home.join("curseforge").join("minecraft").join("Instances");
        let file = curseforge::INSTANCE_FILE;
        let ours = r#", "projectID": 1660984, "fileID": 9343667"#;
        let other = r#", "projectID": 7, "fileID": 70"#;
        for (folder, contents) in [
            ("Linked", instance("Createrington Rails 'n Sails", ours)),
            ("Imported", instance("createrington-rails-n-sails", "")),
            ("Other", instance("createrington-rails-n-sails", other)),
        ] {
            testing::write(&instances.join(folder).join(file), &contents);
        }
        let roots = Roots {
            home: home.to_path_buf(),
            data: home.to_path_buf(),
        };
        let launcher = home.join("launcher");
        let (_, own) = testing::launcher_in(&launcher);
        let app_pack = own.list().await.unwrap().remove(0);
        assert_eq!(app_pack.pack_slug(), Some("createrington"));
        let copy = r#"{"source":"curseforge","projectId":"1660984","fileId":"9000001"}"#;
        own_instance(&launcher, "Rails (2)", "copy-on-an-older-version", copy);
        let elsewhere = r#"{"source":"modrinth","projectId":"1660984","versionId":"v"}"#;
        own_instance(&launcher, "Rails (3)", "same-id-on-another-site", elsewhere);
        let unknown = r#"{"source":"curseforge"}"#;
        own_instance(
            &launcher,
            "Rails (4)",
            "a-zip-curseforge-does-not-know",
            unknown,
        );
        let offers = [testing::offer_of("createrington")];
        let of = Launcher::Curseforge;

        let with = |offers| {
            Some(Own {
                offers,
                instances: &own,
            })
        };

        let scanned = scan(&roots, of, with(&offers)).await.unwrap();
        let existing = |scanned: &Scan, folder: &str| -> Vec<String> {
            let found = scanned.found.iter();
            let mut found = found.filter(|found| found.folder.ends_with(folder));
            let existing = found.next().unwrap().existing.iter();
            existing.map(|existing| existing.folder.clone()).collect()
        };

        assert_eq!(
            existing(&scanned, "Linked"),
            [app_pack.folder_name(), "Rails (2)".to_owned()],
            "the app's pack of that project and the copy, whatever its version"
        );
        let named = &scanned.found.iter().find(|found| found.pack.is_some());
        let first = &named.unwrap().existing[0];
        assert_eq!((&first.id, &first.name), (&app_pack.id, &app_pack.name));
        assert!(existing(&scanned, "Other").is_empty());
        assert!(existing(&scanned, "Imported").is_empty(), "no link, no ask");
        let unoffered = scan(&roots, of, with(&[])).await.unwrap();
        assert_eq!(
            existing(&unoffered, "Linked"),
            ["Rails (2)"],
            "without the app's list its pack is not known to be this project"
        );
        let unasked = scan(&roots, of, None).await.unwrap();
        assert!(
            existing(&unasked, "Linked").is_empty(),
            "a scan that was not given the instances names none and lists none"
        );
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
