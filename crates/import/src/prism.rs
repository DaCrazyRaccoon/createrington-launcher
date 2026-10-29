use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
};

use launcher_api::ProjectSource;
use serde::Deserialize;

use crate::{loader_named, worlds_in, Found, Launcher, LinkedPack};

const APP: &str = "PrismLauncher";
const SETTINGS: &str = "prismlauncher.cfg";
const DEFAULT_INSTANCES: &str = "instances";
const INSTANCE_FILE: &str = "instance.cfg";
const COMPONENTS_FILE: &str = "mmc-pack.json";
/// Where an instance keeps its game folder, the newer name first.
const GAME_FOLDERS: [&str; 2] = [".minecraft", "minecraft"];
const MINECRAFT: &str = "net.minecraft";
/// The loaders by the IDs Prism gives their components.
const LOADERS: [(&str, &str); 4] = [
    ("net.neoforged", "neoforge"),
    ("net.minecraftforge", "forge"),
    ("net.fabricmc.fabric-loader", "fabric"),
    ("org.quiltmc.quilt-loader", "quilt"),
];

#[derive(Deserialize)]
struct Components {
    #[serde(default)]
    components: Vec<Component>,
}

#[derive(Deserialize)]
struct Component {
    uid: String,
    version: Option<String>,
}

/// Whether Prism's folder is under `data`, and its instances: in the folder its settings name, `instances` unless they name another. An instance without a game folder, or whose components do not name a Minecraft version, is left out.
pub(crate) fn scan(data: &Path) -> io::Result<(bool, Vec<Found>)> {
    let app = data.join(APP);
    if !app.is_dir() {
        return Ok((false, Vec::new()));
    }
    let settings = std::fs::read_to_string(app.join(SETTINGS))
        .map(|text| settings_of(&text))
        .unwrap_or_default();
    let named = settings
        .get("InstanceDir")
        .filter(|dir| !dir.is_empty())
        .map_or(DEFAULT_INSTANCES, String::as_str);
    let root = match PathBuf::from(named) {
        absolute if absolute.is_absolute() => absolute,
        relative => app.join(relative),
    };
    let entries = match std::fs::read_dir(&root) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok((true, Vec::new())),
        Err(error) => return Err(error),
    };
    let mut found = Vec::new();
    for entry in entries {
        let instance = entry?.path();
        let Ok(text) = std::fs::read_to_string(instance.join(INSTANCE_FILE)) else {
            continue;
        };
        if let Some(one) = found_of(&settings_of(&text), &instance) {
            found.push(one);
        }
    }
    Ok((true, found))
}

fn found_of(settings: &HashMap<String, String>, instance: &Path) -> Option<Found> {
    let game = GAME_FOLDERS
        .iter()
        .map(|folder| instance.join(folder))
        .find(|folder| folder.is_dir())?;
    let components: Components =
        serde_json::from_slice(&std::fs::read(instance.join(COMPONENTS_FILE)).ok()?).ok()?;
    let version_of = |uid: &str| {
        components
            .components
            .iter()
            .find(|component| component.uid == uid)
            .and_then(|component| component.version.clone())
    };
    let minecraft_version = version_of(MINECRAFT)?;
    let loader = LOADERS.iter().find_map(|(uid, name)| {
        let version = version_of(uid)?;
        loader_named(name, Some(&version))
    });
    let value = |key: &str| settings.get(key).filter(|value| !value.is_empty()).cloned();
    let site = match value("ManagedPackType").as_deref() {
        Some("modrinth") => Some(ProjectSource::Modrinth),
        Some("flame") => Some(ProjectSource::Curseforge),
        _ => None,
    };
    let managed = value("ManagedPack").as_deref() == Some("true");
    let pack = match (
        managed,
        site,
        value("ManagedPackID"),
        value("ManagedPackVersionID"),
    ) {
        (true, Some(site), Some(project_id), Some(version_id)) => Some(LinkedPack {
            site,
            project_id,
            version_id,
            name: value("ManagedPackName"),
            version: value("ManagedPackVersionName"),
        }),
        _ => None,
    };
    let memory_mb = match value("OverrideMemory").as_deref() {
        Some("true") => value("MaxMemAlloc").and_then(|mb| mb.parse().ok()),
        _ => None,
    };
    let fallback = instance
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned();
    Some(Found {
        launcher: Launcher::Prism,
        name: value("name").unwrap_or(fallback),
        folder: game.to_string_lossy().into_owned(),
        minecraft_version,
        loader,
        pack,
        createrington: None,
        last_played: value("lastLaunchTime")
            .and_then(|ms| ms.parse::<u64>().ok())
            .map(|ms| ms / 1000)
            .filter(|seconds| *seconds > 0),
        worlds: worlds_in(&game).len() as u32,
        memory_mb: memory_mb.filter(|mb| *mb > 0),
        icon_url: None,
        manifest_name: None,
    })
}

/// The keys and values of a settings file as Prism writes it: `key=value` lines, groups in brackets, a value in quotes when it holds special characters.
fn settings_of(text: &str) -> HashMap<String, String> {
    let mut settings = HashMap::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with(['[', ';', '#']) {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        settings.insert(key.trim().to_owned(), unquoted(value.trim()));
    }
    settings
}

fn unquoted(value: &str) -> String {
    let Some(inner) = value
        .strip_prefix('"')
        .and_then(|value| value.strip_suffix('"'))
    else {
        return value.to_owned();
    };
    let mut text = String::with_capacity(inner.len());
    let mut characters = inner.chars();
    while let Some(character) = characters.next() {
        match character {
            '\\' => text.extend(characters.next()),
            other => text.push(other),
        }
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{scratch_dir, world, write};

    const MANAGED: &str = "[General]\nConfigVersion=1.2\nManagedPack=true\nManagedPackID=1KVo5zza\nManagedPackName=Fabulously Optimized\nManagedPackType=modrinth\nManagedPackVersionID=aBcD1234\nManagedPackVersionName=6.4.0\nname=\"Fabulously \\\"Optimized\\\"\"\nlastLaunchTime=1761400000000\nOverrideMemory=true\nMaxMemAlloc=6144\n";
    const COMPONENTS: &str = r#"{"components":[{"uid":"net.minecraft","version":"1.21.4"},{"uid":"net.fabricmc.fabric-loader","version":"0.16.10"}],"formatVersion":1}"#;

    #[test]
    fn data_without_prism_has_nothing_and_says_so() {
        let data = scratch_dir("prism-none");
        assert_eq!(scan(&data).unwrap(), (false, Vec::new()));
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn instances_are_read_from_their_settings_and_components() {
        let data = scratch_dir("prism-scan");
        let instance = data.join(APP).join("instances").join("FO");
        write(&instance.join(INSTANCE_FILE), MANAGED);
        write(&instance.join(COMPONENTS_FILE), COMPONENTS);
        world(&instance.join(".minecraft"), "world");
        let unplayed = data.join(APP).join("instances").join("Never launched");
        write(&unplayed.join(INSTANCE_FILE), "name=Never launched\n");
        write(&unplayed.join(COMPONENTS_FILE), COMPONENTS);

        let (installed, found) = scan(&data).unwrap();
        assert!(installed);
        assert_eq!(found.len(), 1);
        let fo = &found[0];
        assert_eq!(fo.name, "Fabulously \"Optimized\"");
        assert_eq!(fo.minecraft_version, "1.21.4");
        assert_eq!(fo.loader.as_deref(), Some("fabric-0.16.10"));
        assert_eq!(fo.memory_mb, Some(6144));
        assert_eq!(fo.last_played, Some(1_761_400_000));
        assert_eq!(fo.worlds, 1);
        assert_eq!(fo.folder, instance.join(".minecraft").to_string_lossy());
        assert_eq!(
            fo.pack,
            Some(LinkedPack {
                site: ProjectSource::Modrinth,
                project_id: "1KVo5zza".into(),
                version_id: "aBcD1234".into(),
                name: Some("Fabulously Optimized".into()),
                version: Some("6.4.0".into()),
            })
        );
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn the_instances_folder_its_settings_name_is_used() {
        let data = scratch_dir("prism-elsewhere");
        let elsewhere = data.join("Games");
        write(
            &data.join(APP).join(SETTINGS),
            &format!(
                "[General]\nInstanceDir={}\n",
                elsewhere.to_string_lossy().replace('\\', "/")
            ),
        );
        let instance = elsewhere.join("Plain");
        write(&instance.join(INSTANCE_FILE), "name=Plain\n");
        write(
            &instance.join(COMPONENTS_FILE),
            r#"{"components":[{"uid":"net.minecraft","version":"1.21.1"}]}"#,
        );
        std::fs::create_dir_all(instance.join("minecraft")).unwrap();
        let (_, found) = scan(&data).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].loader, None);
        assert_eq!(found[0].pack, None);
        assert_eq!(found[0].last_played, None);
        let _ = std::fs::remove_dir_all(&data);
    }
}
