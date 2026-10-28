use std::{
    io,
    path::{Path, PathBuf},
};

use launcher_api::ProjectSource;
use rusqlite::{types::Value, Connection, OpenFlags};

use crate::{loader_named, seconds_of, worlds_in, Found, Launcher, LinkedPack};

/// The Modrinth App's folder, and the one of the app before it was renamed.
const APPS: [&str; 2] = ["ModrinthApp", "com.modrinth.theseus"];
const DATABASE: &str = "app.db";
const PROFILES: &str = "profiles";
/// The instances as the app keeps them since October 2026: the game in the applied content set, the modpack in the links, the memory in the launch overrides.
const INSTANCES_QUERY: &str = "SELECT i.path, i.name, s.game_version, s.loader, s.loader_version, l.modrinth_project_id, l.modrinth_version_id, i.last_played, json_extract(json(o.overrides), '$.memory.maximum'), l.imported_name, l.imported_version_number FROM instances i LEFT JOIN instance_content_sets s ON s.id = i.applied_content_set_id LEFT JOIN instance_links l ON l.instance_id = i.id LEFT JOIN instance_launch_overrides o ON o.instance_id = i.id";
/// The profiles as the app kept them before.
const PROFILES_QUERY: &str = "SELECT path, name, game_version, mod_loader, mod_loader_version, linked_project_id, linked_version_id, last_played, json_extract(json(override_mc_memory_max), '$'), NULL, NULL FROM profiles";
const HAS_INSTANCES: &str =
    "SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'instances'";
const BUSY_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(5);

/// Whether the Modrinth App's folder is under `data`, and its instances as its database lists them, in the layout the app has now or the one it had before. The database is opened read only, through its write-ahead log: the app may be running, and what it wrote last is in the log until the app moves it into the database. A profile whose folder is gone, or without a Minecraft version, is left out.
pub(crate) fn scan(data: &Path) -> io::Result<(bool, Vec<Found>)> {
    let Some(app) = APPS
        .iter()
        .map(|app| data.join(app))
        .find(|app| app.is_dir())
    else {
        return Ok((false, Vec::new()));
    };
    let database = app.join(DATABASE);
    if !database.is_file() {
        return Ok((true, Vec::new()));
    }
    let profiles = read(&database).map_err(io::Error::other)?;
    let found = profiles
        .into_iter()
        .filter_map(|profile| {
            let folder = app.join(PROFILES).join(&profile.path);
            folder
                .is_dir()
                .then(|| found_of(profile, &folder))
                .flatten()
        })
        .collect();
    Ok((true, found))
}

struct Profile {
    path: String,
    name: String,
    game_version: Option<String>,
    mod_loader: Option<String>,
    mod_loader_version: Option<String>,
    linked_project_id: Option<String>,
    linked_version_id: Option<String>,
    last_played: Value,
    memory_mb: Value,
    pack_name: Option<String>,
    pack_version: Option<String>,
}

fn read(database: &Path) -> rusqlite::Result<Vec<Profile>> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(uri_of(database), flags)?;
    connection.busy_timeout(BUSY_TIMEOUT)?;
    let has_instances = connection.prepare(HAS_INSTANCES)?.exists([])?;
    let query = match has_instances {
        true => INSTANCES_QUERY,
        false => PROFILES_QUERY,
    };
    let mut statement = connection.prepare(query)?;
    let profiles = statement.query_map([], |row| {
        Ok(Profile {
            path: row.get(0)?,
            name: row.get(1)?,
            game_version: row.get(2)?,
            mod_loader: row.get(3)?,
            mod_loader_version: row.get(4)?,
            linked_project_id: row.get(5)?,
            linked_version_id: row.get(6)?,
            last_played: row.get(7)?,
            memory_mb: row.get(8)?,
            pack_name: row.get(9)?,
            pack_version: row.get(10)?,
        })
    })?;
    profiles.collect()
}

/// An SQLite address that opens the file at `path` read only.
fn uri_of(path: &Path) -> String {
    let mut text = path.to_string_lossy().replace('\\', "/");
    if !text.starts_with('/') {
        text.insert(0, '/');
    }
    let mut encoded = String::with_capacity(text.len());
    for character in text.chars() {
        match character {
            '%' => encoded.push_str("%25"),
            '?' => encoded.push_str("%3F"),
            '#' => encoded.push_str("%23"),
            other => encoded.push(other),
        }
    }
    format!("file:{encoded}?mode=ro")
}

fn number_of(value: Value) -> Option<u64> {
    match value {
        Value::Integer(number) => u64::try_from(number).ok(),
        Value::Real(number) if number >= 0.0 => Some(number as u64),
        Value::Text(text) => text.trim().parse().ok(),
        _ => None,
    }
}

fn found_of(profile: Profile, folder: &Path) -> Option<Found> {
    let pack = match (profile.linked_project_id, profile.linked_version_id) {
        (Some(project_id), Some(version_id))
            if !project_id.is_empty() && !version_id.is_empty() =>
        {
            Some(LinkedPack {
                site: ProjectSource::Modrinth,
                project_id,
                version_id,
                name: profile.pack_name,
                version: profile.pack_version,
            })
        }
        _ => None,
    };
    let last_played = match profile.last_played {
        Value::Text(time) => seconds_of(&time),
        number => number_of(number).filter(|seconds| *seconds > 0),
    };
    let loader = profile.mod_loader.unwrap_or_default();
    Some(Found {
        launcher: Launcher::Modrinth,
        name: profile.name,
        folder: PathBuf::from(folder).to_string_lossy().into_owned(),
        loader: loader_named(&loader, profile.mod_loader_version.as_deref()),
        minecraft_version: profile.game_version.filter(|version| !version.is_empty())?,
        pack,
        createrington: None,
        last_played,
        worlds: worlds_in(folder).len() as u32,
        memory_mb: number_of(profile.memory_mb).filter(|mb| *mb > 0),
        icon_url: None,
        manifest_name: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{scratch_dir, world};

    fn database(app: &Path) {
        std::fs::create_dir_all(app).unwrap();
        let connection = Connection::open(app.join(DATABASE)).unwrap();
        connection
            .execute_batch(
                "CREATE TABLE profiles (path TEXT, name TEXT, game_version TEXT, mod_loader TEXT, mod_loader_version TEXT, linked_project_id TEXT, linked_version_id TEXT, last_played INTEGER, override_mc_memory_max BLOB);
                 INSERT INTO profiles VALUES ('Createrington_ Cogs & Steam', 'Createrington Cogs & Steam', '1.21.1', 'neoforge', '21.1.222', NULL, NULL, 1777049143, jsonb('8192'));
                 INSERT INTO profiles VALUES ('Fabulously Optimized', 'Fabulously Optimized', '1.21.4', 'fabric', '0.16.10', '1KVo5zza', 'aBcD1234', NULL, NULL);
                 INSERT INTO profiles VALUES ('Fabric 26.1.2', 'Fabric 26.1.2', '26.1.2', 'fabric', NULL, NULL, NULL, NULL, NULL);",
            )
            .unwrap();
    }

    #[test]
    fn data_without_the_app_has_nothing_and_says_so() {
        let data = scratch_dir("mr-none");
        assert_eq!(scan(&data).unwrap(), (false, Vec::new()));
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn profiles_are_read_from_the_database_and_one_without_a_folder_is_left_out() {
        let data = scratch_dir("mr-scan");
        let app = data.join("ModrinthApp");
        database(&app);
        let cogs = app.join(PROFILES).join("Createrington_ Cogs & Steam");
        std::fs::create_dir_all(&cogs).unwrap();
        world(&cogs, "world");
        std::fs::create_dir_all(app.join(PROFILES).join("Fabulously Optimized")).unwrap();

        let (installed, mut found) = scan(&data).unwrap();
        assert!(installed);
        found.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(found.len(), 2);

        let cogs_found = &found[0];
        assert_eq!(cogs_found.name, "Createrington Cogs & Steam");
        assert_eq!(cogs_found.loader.as_deref(), Some("neoforge-21.1.222"));
        assert_eq!(cogs_found.pack, None);
        assert_eq!(cogs_found.memory_mb, Some(8192));
        assert_eq!(cogs_found.last_played, Some(1_777_049_143));
        assert_eq!(cogs_found.worlds, 1);
        assert_eq!(cogs_found.folder, cogs.to_string_lossy());

        let linked = &found[1];
        assert_eq!(linked.minecraft_version, "1.21.4");
        assert_eq!(
            linked.pack,
            Some(LinkedPack {
                site: ProjectSource::Modrinth,
                project_id: "1KVo5zza".into(),
                version_id: "aBcD1234".into(),
                name: None,
                version: None,
            })
        );
        assert_eq!(linked.last_played, None);
        let _ = std::fs::remove_dir_all(&data);
    }

    /// The layout the app keeps its instances in since October 2026, with the app's own connection left open: what it wrote stays in the write-ahead log, as while the app runs.
    fn instances_database(app: &Path) -> Connection {
        std::fs::create_dir_all(app).unwrap();
        let connection = Connection::open(app.join(DATABASE)).unwrap();
        connection
            .execute_batch(
                "PRAGMA journal_mode = WAL;
                 PRAGMA wal_autocheckpoint = 0;
                 CREATE TABLE instances (id TEXT NOT NULL PRIMARY KEY, path TEXT NOT NULL, applied_content_set_id TEXT NULL, name TEXT NOT NULL, last_played INTEGER NULL);
                 CREATE TABLE instance_content_sets (id TEXT NOT NULL PRIMARY KEY, instance_id TEXT NOT NULL, game_version TEXT NOT NULL, loader TEXT NOT NULL, loader_version TEXT NULL);
                 CREATE TABLE instance_links (instance_id TEXT NOT NULL PRIMARY KEY, link_kind TEXT NOT NULL, modrinth_project_id TEXT NULL, modrinth_version_id TEXT NULL, imported_name TEXT NULL, imported_version_number TEXT NULL);
                 CREATE TABLE instance_launch_overrides (instance_id TEXT NOT NULL PRIMARY KEY, overrides BLOB NOT NULL);
                 INSERT INTO instances VALUES ('legacy:Cogs', 'Createrington_ Cogs & Steam', 'legacy:Cogs:default', 'Createrington Cogs & Steam', 1777049143);
                 INSERT INTO instance_content_sets VALUES ('legacy:Cogs:default', 'legacy:Cogs', '1.21.1', 'neoforge', '21.1.222');
                 INSERT INTO instance_links VALUES ('legacy:Cogs', 'unmanaged', NULL, NULL, NULL, NULL);
                 INSERT INTO instance_launch_overrides VALUES ('legacy:Cogs', jsonb('{\"java_path\":null,\"memory\":{\"maximum\":8192}}'));
                 INSERT INTO instances VALUES ('fo', 'Fabulously Optimized', 'fo:default', 'Fabulously Optimized', NULL);
                 INSERT INTO instance_content_sets VALUES ('fo:default', 'fo', '1.21.4', 'fabric', '0.16.10');
                 INSERT INTO instance_links VALUES ('fo', 'modrinth', '1KVo5zza', 'aBcD1234', 'Fabulously Optimized', '6.4.0');
                 INSERT INTO instances VALUES ('broken', 'Broken', 'missing', 'Broken', NULL);",
            )
            .unwrap();
        connection
    }

    #[test]
    fn instances_are_read_in_the_layout_the_app_has_now_while_it_holds_them_in_its_log() {
        let data = scratch_dir("mr-instances");
        let app = data.join("ModrinthApp");
        let running = instances_database(&app);
        assert!(app.join("app.db-wal").is_file());
        for name in [
            "Createrington_ Cogs & Steam",
            "Fabulously Optimized",
            "Broken",
        ] {
            std::fs::create_dir_all(app.join(PROFILES).join(name)).unwrap();
        }
        running.execute_batch("BEGIN IMMEDIATE; INSERT INTO instances VALUES ('later', 'Later', NULL, 'Later', NULL);").unwrap();

        let (installed, mut found) = scan(&data).unwrap();
        assert!(installed);
        found.sort_by(|a, b| a.name.cmp(&b.name));
        assert_eq!(found.len(), 2);
        let cogs = &found[0];
        assert_eq!(cogs.name, "Createrington Cogs & Steam");
        assert_eq!(cogs.minecraft_version, "1.21.1");
        assert_eq!(cogs.loader.as_deref(), Some("neoforge-21.1.222"));
        assert_eq!(cogs.pack, None);
        assert_eq!(cogs.memory_mb, Some(8192));
        assert_eq!(cogs.last_played, Some(1_777_049_143));
        let linked = &found[1];
        assert_eq!(
            linked.pack,
            Some(LinkedPack {
                site: ProjectSource::Modrinth,
                project_id: "1KVo5zza".into(),
                version_id: "aBcD1234".into(),
                name: Some("Fabulously Optimized".into()),
                version: Some("6.4.0".into()),
            })
        );
        assert_eq!(linked.memory_mb, None);
        running.execute_batch("ROLLBACK;").unwrap();
        drop(running);
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn the_address_keeps_odd_characters_of_the_path() {
        assert_eq!(
            uri_of(Path::new("C:\\Users\\a%b#c?\\app.db")),
            "file:/C:/Users/a%25b%23c%3F/app.db?mode=ro"
        );
        assert_eq!(
            uri_of(Path::new("/home/me/app.db")),
            "file:/home/me/app.db?mode=ro"
        );
    }
}
