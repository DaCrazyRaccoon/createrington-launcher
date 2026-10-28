use std::{
    collections::HashSet,
    io,
    path::{Path, PathBuf},
};

use launcher_api::ProjectSource;
use serde::Deserialize;

use crate::{seconds_of, worlds_in, Found, Launcher, LinkedPack};

const DEFAULT_ROOT: [&str; 2] = ["curseforge", "minecraft"];
const INSTANCES: &str = "Instances";
const SETTINGS_FOLDER: &str = "CurseForge";
const STORAGE_FILE: &str = "storage.json";
pub(crate) const INSTANCE_FILE: &str = "minecraftinstance.json";
/// CurseForge's class of mods, as an installed addon names it.
const MODS_CLASS: u64 = 6;
const MODS: &str = "mods";
const DISABLED_SUFFIX: &str = ".disabled";

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Instance {
    name: String,
    game_version: String,
    base_mod_loader: Option<BaseLoader>,
    manifest: Option<Manifest>,
    #[serde(rename = "projectID")]
    project_id: Option<u64>,
    #[serde(rename = "fileID")]
    file_id: Option<u64>,
    installed_modpack: Option<Addon>,
    last_played: Option<String>,
    #[serde(default)]
    is_memory_override: bool,
    allocated_memory: Option<u64>,
    installed_addons: Option<Vec<Addon>>,
}

#[derive(Deserialize)]
struct BaseLoader {
    name: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    name: Option<String>,
    version: Option<String>,
    minecraft: Option<ManifestGame>,
    files: Option<Vec<ManifestFile>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ManifestGame {
    mod_loaders: Option<Vec<ManifestLoader>>,
}

#[derive(Deserialize)]
struct ManifestLoader {
    id: String,
    #[serde(default)]
    primary: bool,
}

#[derive(Deserialize)]
struct ManifestFile {
    #[serde(rename = "projectID")]
    project_id: u64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Addon {
    #[serde(rename = "addonID")]
    addon_id: Option<u64>,
    #[serde(rename = "categoryClassID")]
    category_class_id: Option<u64>,
    file_name_on_disk: Option<String>,
    thumbnail_url: Option<String>,
    installed_file: Option<AddonFile>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct AddonFile {
    id: Option<u64>,
    file_name: Option<String>,
}

#[derive(Deserialize)]
struct Storage {
    #[serde(rename = "minecraft-settings")]
    minecraft: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MinecraftSettings {
    minecraft_root: Option<String>,
}

/// The folder the CurseForge app keeps Minecraft in, as its settings under `data` name it when the player moved it, `curseforge/minecraft` in `home` otherwise.
fn minecraft_root(home: &Path, data: &Path) -> PathBuf {
    let moved = std::fs::read(data.join(SETTINGS_FOLDER).join(STORAGE_FILE))
        .ok()
        .and_then(|text| serde_json::from_slice::<Storage>(&text).ok())
        .and_then(|storage| storage.minecraft)
        .and_then(|settings| serde_json::from_str::<MinecraftSettings>(&settings).ok())
        .and_then(|settings| settings.minecraft_root)
        .filter(|root| !root.trim().is_empty())
        .map(PathBuf::from);
    moved.unwrap_or_else(|| {
        DEFAULT_ROOT
            .iter()
            .fold(home.to_owned(), |path, part| path.join(part))
    })
}

/// Whether the CurseForge app's instances folder is there, in the Minecraft folder its settings under `data` name or the default one in `home`, and its instances. A folder without an instance file it can read is left out, which is logged.
pub(crate) fn scan(home: &Path, data: &Path) -> io::Result<(bool, Vec<Found>)> {
    let root = minecraft_root(home, data).join(INSTANCES);
    let entries = match std::fs::read_dir(&root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok((false, Vec::new())),
        Err(error) => return Err(error),
    };
    let mut found = Vec::new();
    for entry in entries {
        let folder = entry?.path();
        let file = folder.join(INSTANCE_FILE);
        if !file.is_file() {
            continue;
        }
        match read(&file) {
            Ok(instance) => found.push(found_of(instance, &folder)),
            Err(error) => log::warn!("{} could not be read: {error}", file.display()),
        }
    }
    Ok((true, found))
}

fn read(file: &Path) -> io::Result<Instance> {
    let text = std::fs::read(file)?;
    serde_json::from_slice(&text).map_err(io::Error::other)
}

fn found_of(instance: Instance, folder: &Path) -> Found {
    let modpack = instance.installed_modpack.as_ref();
    let project_id = instance
        .project_id
        .or_else(|| modpack.and_then(|addon| addon.addon_id))
        .filter(|id| *id > 0);
    let file_id = instance
        .file_id
        .or_else(|| {
            modpack
                .and_then(|addon| addon.installed_file.as_ref())
                .and_then(|file| file.id)
        })
        .filter(|id| *id > 0);
    let manifest = instance.manifest.as_ref();
    let pack = match (project_id, file_id) {
        (Some(project_id), Some(file_id)) => Some(LinkedPack {
            site: ProjectSource::Curseforge,
            project_id: project_id.to_string(),
            version_id: file_id.to_string(),
            name: manifest.and_then(|manifest| manifest.name.clone()),
            version: manifest.and_then(|manifest| manifest.version.clone()),
        }),
        _ => None,
    };
    let manifest_loader = manifest
        .and_then(|manifest| manifest.minecraft.as_ref())
        .and_then(|game| game.mod_loaders.as_ref())
        .and_then(|loaders| {
            loaders
                .iter()
                .find(|loader| loader.primary)
                .or_else(|| loaders.first())
        })
        .map(|loader| loader.id.clone());
    let loader = manifest_loader.or_else(|| {
        let name = instance.base_mod_loader.as_ref()?.name.as_deref()?;
        let suffix = format!("-{}", instance.game_version);
        Some(name.strip_suffix(&suffix).unwrap_or(name).to_owned())
    });
    let memory_mb = instance
        .allocated_memory
        .filter(|mb| instance.is_memory_override && *mb > 0);
    Found {
        launcher: Launcher::Curseforge,
        name: instance.name,
        folder: folder.to_string_lossy().into_owned(),
        minecraft_version: instance.game_version,
        loader: loader.filter(|loader| !loader.is_empty()),
        pack,
        createrington: None,
        last_played: instance.last_played.as_deref().and_then(seconds_of),
        worlds: worlds_in(folder).len() as u32,
        memory_mb,
        icon_url: modpack
            .and_then(|addon| addon.thumbnail_url.clone())
            .filter(|url| !url.is_empty()),
        manifest_name: manifest.and_then(|manifest| manifest.name.clone()),
    }
}

/// The jars in `mods` of the CurseForge app's instance in `folder` that its modpack does not ship, by their names there, a switched off one with its `.disabled` ending. `None` when the instance file does not say which files the modpack ships.
pub(crate) fn added_mods(folder: &Path) -> Option<Vec<String>> {
    let instance = read(&folder.join(INSTANCE_FILE)).ok()?;
    let shipped: HashSet<u64> = instance
        .manifest?
        .files?
        .into_iter()
        .map(|file| file.project_id)
        .collect();
    let mods = folder.join(MODS);
    let mut added: Vec<String> = instance
        .installed_addons
        .unwrap_or_default()
        .into_iter()
        .filter(|addon| addon.category_class_id == Some(MODS_CLASS))
        .filter(|addon| addon.addon_id.is_some_and(|id| !shipped.contains(&id)))
        .filter_map(|addon| on_disk(&addon, &mods))
        .collect();
    added.sort_by_key(|name| name.to_lowercase());
    added.dedup();
    Some(added)
}

/// The name the addon's file has in `mods`, as the app notes it or as the file is called switched on or off. `None` when no such file is there.
fn on_disk(addon: &Addon, mods: &Path) -> Option<String> {
    let noted = addon.file_name_on_disk.as_deref();
    let installed = addon
        .installed_file
        .as_ref()
        .and_then(|file| file.file_name.as_deref());
    noted
        .into_iter()
        .chain(installed)
        .flat_map(|name| {
            let other = match name.strip_suffix(DISABLED_SUFFIX) {
                Some(enabled) => enabled.to_owned(),
                None => format!("{name}{DISABLED_SUFFIX}"),
            };
            [name.to_owned(), other]
        })
        .find(|name| mods.join(name).is_file())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{scratch_dir, world, write};

    const RAILS: &str = r#"{
        "name": "Createrington Rails 'n Sails",
        "gameVersion": "1.21.1",
        "baseModLoader": { "name": "neoforge-21.1.249" },
        "manifest": {
            "name": "Createrington Rails 'n Sails",
            "version": "1.5.2",
            "minecraft": { "version": "1.21.1", "modLoaders": [{ "id": "neoforge-21.1.249", "primary": true }] },
            "files": [{ "projectID": 10, "fileID": 100 }, { "projectID": 11, "fileID": 110 }]
        },
        "projectID": 1660984,
        "fileID": 9298117,
        "installedModpack": { "addonID": 1660984, "thumbnailUrl": "https://media.forgecdn.net/rails.png", "installedFile": { "id": 9298117 } },
        "lastPlayed": "2026-10-23T14:15:22.203Z",
        "isMemoryOverride": false,
        "allocatedMemory": 0,
        "installedAddons": [
            { "addonID": 10, "categoryClassID": 6, "isEnabled": true, "fileNameOnDisk": "create.jar", "installedFile": { "id": 100, "fileName": "create.jar" } },
            { "addonID": 11, "categoryClassID": 6, "isEnabled": false, "fileNameOnDisk": "jei.jar.disabled", "installedFile": { "id": 110, "fileName": "jei.jar" } },
            { "addonID": 20, "categoryClassID": 6, "isEnabled": true, "fileNameOnDisk": "sodium.jar", "installedFile": { "id": 200, "fileName": "sodium.jar" } },
            { "addonID": 21, "categoryClassID": 6, "isEnabled": false, "installedFile": { "id": 210, "fileName": "iris.jar" } },
            { "addonID": 22, "categoryClassID": 6, "isEnabled": true, "fileNameOnDisk": "gone.jar", "installedFile": { "id": 220, "fileName": "gone.jar" } },
            { "addonID": 30, "categoryClassID": 12, "isEnabled": true, "fileNameOnDisk": "fresh.zip" }
        ]
    }"#;

    const CUSTOM: &str = r#"{
        "name": "My Fabric",
        "gameVersion": "1.21.1",
        "baseModLoader": { "name": "fabric-0.16.10-1.21.1" },
        "manifest": null,
        "installedModpack": null,
        "lastPlayed": "0001-01-01T00:00:00",
        "isMemoryOverride": true,
        "allocatedMemory": 6144,
        "installedAddons": []
    }"#;

    fn instances(home: &Path) -> std::path::PathBuf {
        home.join("curseforge").join("minecraft").join(INSTANCES)
    }

    #[test]
    fn a_home_without_the_app_has_nothing_and_says_so() {
        let home = scratch_dir("cf-none");
        assert_eq!(scan(&home, &home).unwrap(), (false, Vec::new()));
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn a_minecraft_folder_the_player_moved_is_read_from_the_apps_settings() {
        let home = scratch_dir("cf-moved");
        let data = home.join("AppData");
        let moved = home.join("D").join("Games").join("CurseForge Minecraft");
        let settings = serde_json::json!({
            "minecraft-settings": serde_json::json!({
                "minecraftRoot": moved.to_string_lossy(),
                "javaVersionsPaths": { "java8": "" }
            })
            .to_string()
        });
        write(
            &data.join(SETTINGS_FOLDER).join(STORAGE_FILE),
            &settings.to_string(),
        );
        write(
            &moved.join(INSTANCES).join("Rails").join(INSTANCE_FILE),
            RAILS,
        );
        write(&instances(&home).join("Old").join(INSTANCE_FILE), CUSTOM);

        let (installed, found) = scan(&home, &data).unwrap();

        assert!(installed);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "Createrington Rails 'n Sails");
        write(&data.join(SETTINGS_FOLDER).join(STORAGE_FILE), "{");
        let (_, found) = scan(&home, &data).unwrap();
        assert_eq!(found[0].name, "My Fabric");
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn instances_are_read_with_their_modpack_loader_and_worlds() {
        let home = scratch_dir("cf-scan");
        let rails = instances(&home).join("Createrington Rails 'n Sails");
        write(&rails.join(INSTANCE_FILE), RAILS);
        world(&rails, "New World");
        world(&rails, "test");
        let custom = instances(&home).join("My Fabric");
        write(&custom.join(INSTANCE_FILE), CUSTOM);
        std::fs::create_dir_all(instances(&home).join("No file")).unwrap();
        write(&instances(&home).join("Broken").join(INSTANCE_FILE), "{");

        let (installed, mut found) = scan(&home, &home).unwrap();
        assert!(installed);
        found.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(found.len(), 2);

        let rails_found = &found[0];
        assert_eq!(rails_found.name, "Createrington Rails 'n Sails");
        assert_eq!(rails_found.minecraft_version, "1.21.1");
        assert_eq!(rails_found.loader.as_deref(), Some("neoforge-21.1.249"));
        assert_eq!(rails_found.worlds, 2);
        assert_eq!(rails_found.memory_mb, None);
        assert_eq!(rails_found.last_played, Some(1_792_764_922));
        assert_eq!(
            rails_found.icon_url.as_deref(),
            Some("https://media.forgecdn.net/rails.png")
        );
        assert_eq!(
            rails_found.pack,
            Some(LinkedPack {
                site: ProjectSource::Curseforge,
                project_id: "1660984".into(),
                version_id: "9298117".into(),
                name: Some("Createrington Rails 'n Sails".into()),
                version: Some("1.5.2".into()),
            })
        );

        let custom_found = &found[1];
        assert_eq!(custom_found.pack, None);
        assert_eq!(custom_found.loader.as_deref(), Some("fabric-0.16.10"));
        assert_eq!(custom_found.last_played, None);
        assert_eq!(custom_found.memory_mb, Some(6144));
        assert_eq!(custom_found.worlds, 0);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn added_mods_are_the_mods_the_manifest_does_not_ship() {
        let home = scratch_dir("cf-added");
        let rails = home.join("Rails");
        write(&rails.join(INSTANCE_FILE), RAILS);
        for jar in [
            "create.jar",
            "jei.jar.disabled",
            "sodium.jar",
            "iris.jar.disabled",
        ] {
            write(&rails.join(MODS).join(jar), "jar");
        }
        assert_eq!(
            added_mods(&rails),
            Some(vec![
                "iris.jar.disabled".to_owned(),
                "sodium.jar".to_owned()
            ])
        );
        let custom = home.join("Custom");
        write(&custom.join(INSTANCE_FILE), CUSTOM);
        assert_eq!(added_mods(&custom), None);
        let _ = std::fs::remove_dir_all(&home);
    }
}
