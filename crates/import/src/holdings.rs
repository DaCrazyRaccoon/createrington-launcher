use std::{io, path::Path};

use launcher_core::files::size_of;
use serde::{Deserialize, Serialize};

use crate::{curseforge, reading, worlds_in, Found, ImportError, Launcher};

const MODS: &str = "mods";
const RESOURCE_PACKS: &str = "resourcepacks";
const SHADER_PACKS: &str = "shaderpacks";
const SCREENSHOTS: &str = "screenshots";
const SCHEMATICS: &str = "schematics";
const DISABLED_SUFFIX: &str = ".disabled";
const SHOWN_NAMES: usize = 4;
const PICTURES: [&str; 3] = [".png", ".jpg", ".jpeg"];
const LEFT_OUT: [&str; 27] = [
    "logs",
    "crash-reports",
    "debug",
    "downloads",
    "natives",
    "libraries",
    "assets",
    "versions",
    ".mixin.out",
    ".pg-native",
    ".curseclient",
    ".fabric",
    ".cache",
    ".index",
    "usercache.json",
    "usernamecache.json",
    "command_history.txt",
    "modlist.html",
    "manifest.json",
    "minecraftinstance.json",
    "servers.dat_old",
    "launcher_profiles.json",
    "profile.json",
    "instance.json",
    "pack.json",
    "added.json",
    "launcher.json",
];

/// What the player can bring over from an instance of another launcher, as the import lists it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[cfg_attr(
    feature = "bindings",
    derive(ts_rs::TS),
    ts(export, rename = "ImportKind")
)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Worlds,
    /// `options.txt` with the keybinds.
    Options,
    /// `servers.dat`.
    Servers,
    Screenshots,
    /// Resource packs and shader packs.
    Packs,
    /// What map mods keep: Xaero's maps and waypoints, JourneyMap and the like.
    Maps,
    /// `config` and `defaultconfigs`.
    Configs,
    Schematics,
    Kubejs,
    /// The mods the modpack does not ship.
    Mods,
    /// The memory setting of the instance.
    Memory,
    /// Every other file and folder of the game folder.
    Other,
}

impl Kind {
    /// Every kind, as the import lists them.
    pub(crate) const ALL: [Kind; 12] = [
        Kind::Worlds,
        Kind::Options,
        Kind::Servers,
        Kind::Screenshots,
        Kind::Packs,
        Kind::Maps,
        Kind::Configs,
        Kind::Schematics,
        Kind::Kubejs,
        Kind::Mods,
        Kind::Memory,
        Kind::Other,
    ];

    /// The kind an entry of a game folder belongs to, by its name. `None` for one the import leaves out.
    pub(crate) fn of_entry(name: &str) -> Option<Kind> {
        let lower = name.to_lowercase();
        let kind = match lower.as_str() {
            "saves" => Kind::Worlds,
            "options.txt" | "optionsof.txt" => Kind::Options,
            "servers.dat" => Kind::Servers,
            SCREENSHOTS => Kind::Screenshots,
            RESOURCE_PACKS | SHADER_PACKS | "optionsshaders.txt" => Kind::Packs,
            "config" | "defaultconfigs" => Kind::Configs,
            SCHEMATICS => Kind::Schematics,
            "kubejs" => Kind::Kubejs,
            MODS => Kind::Mods,
            _ if is_map(&lower) => Kind::Maps,
            _ if is_left_out(&lower) => return None,
            _ => Kind::Other,
        };
        Some(kind)
    }
}

fn is_map(lower: &str) -> bool {
    lower.contains("xaero") || ["journeymap", "voxelmap", "mapwriter"].contains(&lower)
}

fn is_left_out(lower: &str) -> bool {
    LEFT_OUT.contains(&lower)
        || lower.contains("cache")
        || lower.starts_with("hs_err_pid")
        || lower.starts_with("win_event")
        || lower.starts_with("pack.")
        || [".log", ".dmp", ".tmp", ".lock"]
            .iter()
            .any(|ending| lower.ends_with(ending))
}

/// What an instance of another launcher holds of one kind.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(
    feature = "bindings",
    derive(ts_rs::TS),
    ts(export, rename = "ImportHolding")
)]
#[serde(rename_all = "camelCase")]
pub struct Holding {
    pub kind: Kind,
    /// The entries of the game folder that the kind copies, by name. Empty when the instance holds nothing of it.
    pub entries: Vec<String>,
    /// How many of the kind there are: worlds, pictures, resource packs, files, mods. `None` when only the install can tell, as for the mods a modpack does not ship when its launcher does not say which it ships.
    pub count: Option<u32>,
    /// The memory setting the kind brings over, in megabytes. `None` for every other kind, and when the instance has no setting of its own.
    pub memory_mb: Option<u64>,
    /// Shader packs, next to the resource packs of `count`.
    pub second: u32,
    /// The mods of `count` that are switched off.
    pub off: u32,
    /// A few names to show: the worlds, or the entries.
    pub names: Vec<String>,
}

/// What `found` holds of every kind, in the order of `Kind::ALL`, counted without reading any file's contents.
pub async fn holdings(found: &Found) -> Result<Vec<Holding>, ImportError> {
    let found = found.clone();
    reading(found.launcher, move || count_held(&found)).await
}

/// How many bytes the import copies of each kind `found` holds, every file under the kind's entries added up without following links. The mods are left out: which of them come along only the install decides. Seconds long for a world of many gigabytes.
pub async fn sizes(found: &Found) -> Result<Vec<KindSize>, ImportError> {
    let found = found.clone();
    reading(found.launcher, move || {
        Ok(measure(&found, &count_held(&found)?))
    })
    .await
}

fn count_held(found: &Found) -> io::Result<Vec<Holding>> {
    let folder = Path::new(&found.folder);
    let mut names: Vec<String> = std::fs::read_dir(folder)?
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort_by_key(|name| name.to_lowercase());
    Ok(Kind::ALL
        .iter()
        .map(|kind| {
            let entries: Vec<String> = names
                .iter()
                .filter(|name| Kind::of_entry(name) == Some(*kind))
                .filter(|name| holds_a_file(&folder.join(name)))
                .cloned()
                .collect();
            holding_of(*kind, entries, found, folder)
        })
        .collect())
}

fn holding_of(kind: Kind, entries: Vec<String>, found: &Found, folder: &Path) -> Holding {
    let mut holding = Holding {
        kind,
        count: Some(entries.len() as u32),
        memory_mb: None,
        second: 0,
        off: 0,
        names: entries.iter().take(SHOWN_NAMES).cloned().collect(),
        entries,
    };
    match kind {
        Kind::Worlds => {
            let worlds = worlds_in(folder);
            holding.count = Some(worlds.len() as u32);
            holding.names = worlds.into_iter().take(SHOWN_NAMES).collect();
        }
        Kind::Screenshots => {
            let pictures = files_in(&folder.join(SCREENSHOTS))
                .filter(|name| {
                    let lower = name.to_lowercase();
                    PICTURES.iter().any(|ending| lower.ends_with(ending))
                })
                .count();
            holding.count = Some(pictures as u32);
        }
        Kind::Packs => {
            holding.count = Some(entries_in(&folder.join(RESOURCE_PACKS)) as u32);
            holding.second = entries_in(&folder.join(SHADER_PACKS)) as u32;
        }
        Kind::Schematics => {
            holding.count = Some(files_in(&folder.join(SCHEMATICS)).count() as u32);
        }
        Kind::Mods => {
            if let Some(jars) = curseforge_added(found, folder) {
                holding.entries = jars.iter().map(|jar| format!("{MODS}/{jar}")).collect();
            }
            let (count, off) = added_mods(found, folder);
            holding.count = count;
            holding.off = off;
        }
        Kind::Memory => {
            holding.memory_mb = found.memory_mb;
        }
        _ => {}
    }
    let none_counted = match kind {
        Kind::Worlds | Kind::Screenshots | Kind::Schematics | Kind::Mods => {
            holding.count == Some(0)
        }
        Kind::Packs => holding.count == Some(0) && holding.second == 0,
        _ => false,
    };
    if none_counted {
        holding.entries.clear();
        holding.names.clear();
    }
    holding
}

fn holds_a_file(path: &Path) -> bool {
    let Ok(metadata) = std::fs::symlink_metadata(path) else {
        return false;
    };
    if !metadata.is_dir() {
        return metadata.is_file();
    }
    let mut folders = vec![path.to_owned()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(&folder) else {
            continue;
        };
        for entry in entries.flatten() {
            match entry.file_type() {
                Ok(kind) if kind.is_file() => return true,
                Ok(kind) if kind.is_dir() => folders.push(entry.path()),
                _ => {}
            }
        }
    }
    false
}

fn curseforge_added(found: &Found, folder: &Path) -> Option<Vec<String>> {
    match found.launcher == Launcher::Curseforge && found.has_pack() {
        true => curseforge::added_mods(folder),
        false => None,
    }
}

fn added_mods(found: &Found, folder: &Path) -> (Option<u32>, u32) {
    let jars: Vec<String> = match (curseforge_added(found, folder), found.has_pack()) {
        (Some(jars), _) => jars,
        (None, true) => return (None, 0),
        (None, false) => files_in(&folder.join(MODS)).collect(),
    };
    let jars: Vec<String> = jars
        .into_iter()
        .map(|name| name.to_lowercase())
        .filter(|name| name.ends_with(".jar") || name.ends_with(".jar.disabled"))
        .collect();
    let off = jars
        .iter()
        .filter(|name| name.ends_with(DISABLED_SUFFIX))
        .count();
    (Some(jars.len() as u32), off as u32)
}

fn files_in(folder: &Path) -> impl Iterator<Item = String> {
    std::fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
}

fn entries_in(folder: &Path) -> usize {
    std::fs::read_dir(folder)
        .map(|entries| entries.flatten().count())
        .unwrap_or(0)
}

/// How many bytes the import copies of one kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[cfg_attr(
    feature = "bindings",
    derive(ts_rs::TS),
    ts(export, rename = "ImportSize")
)]
#[serde(rename_all = "camelCase")]
pub struct KindSize {
    pub kind: Kind,
    pub bytes: u64,
}

fn measure(found: &Found, holdings: &[Holding]) -> Vec<KindSize> {
    let folder = Path::new(&found.folder);
    holdings
        .iter()
        .filter(|holding| !matches!(holding.kind, Kind::Mods | Kind::Memory))
        .map(|holding| KindSize {
            kind: holding.kind,
            bytes: holding
                .entries
                .iter()
                .map(|entry| size_of(&folder.join(entry)))
                .sum(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use launcher_testing::Scratch;

    use super::*;
    use crate::testing::{world, write};

    fn found(folder: &Path, launcher: Launcher, linked: bool) -> Found {
        Found {
            launcher,
            name: "Test".into(),
            folder: folder.to_string_lossy().into_owned(),
            minecraft_version: "1.21.1".into(),
            loader: Some("neoforge-21.1.222".into()),
            pack: linked.then(|| crate::LinkedPack {
                site: launcher_api::ProjectSource::Modrinth,
                project_id: "p".into(),
                version_id: "v".into(),
                name: None,
                version: None,
            }),
            createrington: None,
            installs: false,
            last_played: None,
            worlds: 0,
            memory_mb: Some(8192),
            icon_url: None,
            manifest_name: None,
        }
    }

    #[test]
    fn entries_are_sorted_into_kinds_and_what_the_game_makes_again_stays_out() {
        for (name, kind) in [
            ("saves", Some(Kind::Worlds)),
            ("options.txt", Some(Kind::Options)),
            ("servers.dat", Some(Kind::Servers)),
            ("ShaderPacks", Some(Kind::Packs)),
            ("xaero", Some(Kind::Maps)),
            ("XaeroWaypoints_BACKUP240807", Some(Kind::Maps)),
            ("journeymap", Some(Kind::Maps)),
            ("defaultconfigs", Some(Kind::Configs)),
            ("kubejs", Some(Kind::Kubejs)),
            ("mods", Some(Kind::Mods)),
            ("emi.json", Some(Kind::Other)),
            ("sablexaeromaps", Some(Kind::Maps)),
            ("logs", None),
            ("dynamic-data-pack-cache", None),
            ("minecraftinstance.json", None),
            ("hs_err_pid1234.log", None),
            ("win_event1789037236366.txt", None),
            ("servers.dat_old", None),
            ("pack.zip", None),
        ] {
            assert_eq!(Kind::of_entry(name), kind, "{name}");
        }
    }

    #[test]
    fn a_curseforge_pack_brings_only_the_jars_the_player_added() {
        let game = Scratch::new("holdings-cf-mods");
        write(
            &game.join(curseforge::INSTANCE_FILE),
            r#"{
                "name": "Pack", "gameVersion": "1.21.1",
                "manifest": { "files": [{ "projectID": 10, "fileID": 100 }] },
                "installedAddons": [
                    { "addonID": 10, "categoryClassID": 6, "fileNameOnDisk": "create.jar" },
                    { "addonID": 20, "categoryClassID": 6, "fileNameOnDisk": "sodium.jar" },
                    { "addonID": 21, "categoryClassID": 6, "fileNameOnDisk": "iris.jar.disabled" }
                ]
            }"#,
        );
        for jar in [
            "create.jar",
            "sodium.jar",
            "iris.jar.disabled",
            "old-pack-mod.jar",
        ] {
            write(&game.join("mods").join(jar), "jar");
        }

        let held = count_held(&found(&game, Launcher::Curseforge, true)).unwrap();
        let mods = held
            .iter()
            .find(|holding| holding.kind == Kind::Mods)
            .unwrap();
        assert_eq!(mods.entries, ["mods/iris.jar.disabled", "mods/sodium.jar"]);
        assert_eq!(mods.count, Some(2));
        assert_eq!(mods.off, 1);

        let mut ours = found(&game, Launcher::Curseforge, false);
        ours.createrington = Some("createrington".into());
        let held = count_held(&ours).unwrap();
        let mods = held
            .iter()
            .find(|holding| holding.kind == Kind::Mods)
            .unwrap();
        assert_eq!(mods.entries, ["mods/iris.jar.disabled", "mods/sodium.jar"]);

        let held = count_held(&found(&game, Launcher::Curseforge, false)).unwrap();
        let mods = held
            .iter()
            .find(|holding| holding.kind == Kind::Mods)
            .unwrap();
        assert_eq!(mods.count, Some(4));
    }

    #[test]
    fn empty_folders_and_nothing_counted_hold_nothing() {
        let game = Scratch::new("holdings-empty");
        std::fs::create_dir_all(game.join("schematics")).unwrap();
        std::fs::create_dir_all(game.join("kubejs").join("server_scripts")).unwrap();
        write(&game.join("saves").join("readme.txt"), "not a world");
        write(&game.join("screenshots").join("notes.txt"), "not a picture");
        std::fs::create_dir_all(game.join("resourcepacks")).unwrap();
        write(&game.join("config").join("deep").join("a.toml"), "a = 1");

        let held = count_held(&found(&game, Launcher::Curseforge, false)).unwrap();
        let of = |kind: Kind| held.iter().find(|holding| holding.kind == kind).unwrap();
        for kind in [
            Kind::Schematics,
            Kind::Kubejs,
            Kind::Worlds,
            Kind::Screenshots,
            Kind::Packs,
            Kind::Mods,
        ] {
            assert!(of(kind).entries.is_empty(), "{kind:?}");
        }
        assert_eq!(of(Kind::Configs).entries, vec!["config"]);
    }

    #[test]
    fn holdings_count_what_each_kind_holds() {
        let game = Scratch::new("holdings");
        world(&game, "world");
        world(&game, "test");
        write(&game.join("options.txt"), "key_key.jump:key.keyboard.space");
        write(
            &game.join("screenshots").join("2026-10-14_15.44.27.png"),
            "png",
        );
        write(&game.join("screenshots").join("notes.txt"), "not a picture");
        write(
            &game.join("resourcepacks").join("FreshAnimations.zip"),
            "zip",
        );
        write(&game.join("shaderpacks").join("Complementary.zip"), "zip");
        write(
            &game.join("shaderpacks").join("Euphoria").join("a.txt"),
            "a",
        );
        write(&game.join("mods").join("sodium.jar"), "jar");
        write(&game.join("mods").join("iris.jar.disabled"), "jar");
        write(&game.join("mods").join("readme.txt"), "text");
        write(&game.join("emi.json"), "{}");
        write(&game.join("logs").join("latest.log"), "log");

        let custom = found(&game, Launcher::Modrinth, false);
        let held = count_held(&custom).unwrap();
        let of = |kind: Kind| held.iter().find(|holding| holding.kind == kind).unwrap();
        assert_eq!(held.len(), Kind::ALL.len());
        assert_eq!(of(Kind::Worlds).count, Some(2));
        assert_eq!(of(Kind::Worlds).names, vec!["test", "world"]);
        assert_eq!(of(Kind::Worlds).entries, vec!["saves"]);
        assert_eq!(of(Kind::Options).entries, vec!["options.txt"]);
        assert!(of(Kind::Servers).entries.is_empty());
        assert_eq!(of(Kind::Screenshots).count, Some(1));
        assert_eq!(of(Kind::Packs).count, Some(1));
        assert_eq!(of(Kind::Packs).second, 2);
        assert_eq!(of(Kind::Mods).count, Some(2));
        assert_eq!(of(Kind::Mods).off, 1);
        assert_eq!(of(Kind::Memory).memory_mb, Some(8192));
        assert_eq!(of(Kind::Memory).count, Some(0));
        assert!(held
            .iter()
            .all(|holding| holding.kind == Kind::Memory || holding.memory_mb.is_none()));
        assert_eq!(of(Kind::Other).entries, vec!["emi.json"]);

        let linked = found(&game, Launcher::Modrinth, true);
        let held = count_held(&linked).unwrap();
        let mods = held
            .iter()
            .find(|holding| holding.kind == Kind::Mods)
            .unwrap();
        assert_eq!(mods.count, None);
        assert_eq!(mods.entries, vec!["mods"]);

        let sized = measure(&custom, &count_held(&custom).unwrap());
        let size = |kind: Kind| sized.iter().find(|size| size.kind == kind).unwrap().bytes;
        assert_eq!(size(Kind::Worlds), 10);
        assert_eq!(size(Kind::Packs), 7);
        assert!(sized.iter().all(|size| size.kind != Kind::Mods));
    }

    #[tokio::test]
    async fn holdings_and_sizes_are_read_off_the_runtime_and_a_folder_that_is_gone_is_unreadable() {
        let game = Scratch::new("holdings-async");
        world(&game, "world");
        let here = found(&game, Launcher::Prism, false);

        let held = holdings(&here).await.unwrap();
        assert_eq!(held, count_held(&here).unwrap());
        let sized = sizes(&here).await.unwrap();
        assert_eq!(sized, measure(&here, &held));

        let gone = found(&game.join("gone"), Launcher::Prism, false);
        for refused in [
            holdings(&gone).await.map(drop),
            sizes(&gone).await.map(drop),
        ] {
            assert!(matches!(
                refused,
                Err(ImportError::Unreadable {
                    launcher: Launcher::Prism,
                    ..
                })
            ));
        }
    }
}
