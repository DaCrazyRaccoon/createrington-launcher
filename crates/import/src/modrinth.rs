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
const QUERY: &str = "SELECT path, name, game_version, mod_loader, mod_loader_version, linked_project_id, linked_version_id, last_played, json(override_mc_memory_max) FROM profiles";

/// Whether the Modrinth App's folder is under `data`, and its profiles as its database lists them. The database is opened read only and as immutable, since the app may be running and holding it. A profile whose folder is gone is left out.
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
            folder.is_dir().then(|| found_of(profile, &folder))
        })
        .collect();
    Ok((true, found))
}

struct Profile {
    path: String,
    name: String,
    game_version: String,
    mod_loader: String,
    mod_loader_version: Option<String>,
    linked_project_id: Option<String>,
    linked_version_id: Option<String>,
    last_played: Value,
    memory_mb: Option<String>,
}

fn read(database: &Path) -> rusqlite::Result<Vec<Profile>> {
    let flags = OpenFlags::SQLITE_OPEN_READ_ONLY
        | OpenFlags::SQLITE_OPEN_URI
        | OpenFlags::SQLITE_OPEN_NO_MUTEX;
    let connection = Connection::open_with_flags(uri_of(database), flags)?;
    let mut statement = connection.prepare(QUERY)?;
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
        })
    })?;
    profiles.collect()
}

/// An SQLite address that opens the file at `path` read only and as immutable, so a database another program holds open is read as it is on disk.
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
    format!("file:{encoded}?mode=ro&immutable=1")
}

fn found_of(profile: Profile, folder: &Path) -> Found {
    let pack = match (profile.linked_project_id, profile.linked_version_id) {
        (Some(project_id), Some(version_id))
            if !project_id.is_empty() && !version_id.is_empty() =>
        {
            Some(LinkedPack {
                site: ProjectSource::Modrinth,
                project_id,
                version_id,
                name: None,
                version: None,
            })
        }
        _ => None,
    };
    let last_played = match profile.last_played {
        Value::Integer(seconds) => u64::try_from(seconds).ok().filter(|seconds| *seconds > 0),
        Value::Text(time) => seconds_of(&time),
        _ => None,
    };
    Found {
        launcher: Launcher::Modrinth,
        name: profile.name,
        folder: PathBuf::from(folder).to_string_lossy().into_owned(),
        loader: loader_named(&profile.mod_loader, profile.mod_loader_version.as_deref()),
        minecraft_version: profile.game_version,
        pack,
        createrington: None,
        last_played,
        worlds: worlds_in(folder).len() as u32,
        memory_mb: profile
            .memory_mb
            .and_then(|mb| mb.trim().parse().ok())
            .filter(|mb| *mb > 0),
        icon_url: None,
    }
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

    #[test]
    fn a_database_a_connection_holds_open_is_still_read() {
        let data = scratch_dir("mr-open");
        let app = data.join("ModrinthApp");
        database(&app);
        std::fs::create_dir_all(app.join(PROFILES).join("Fabulously Optimized")).unwrap();
        let holding = Connection::open(app.join(DATABASE)).unwrap();
        holding.execute_batch("BEGIN EXCLUSIVE;").unwrap();
        let (_, found) = scan(&data).unwrap();
        assert_eq!(found.len(), 1);
        holding.execute_batch("ROLLBACK;").unwrap();
        drop(holding);
        let _ = std::fs::remove_dir_all(&data);
    }

    #[test]
    fn the_address_keeps_odd_characters_of_the_path() {
        assert_eq!(
            uri_of(Path::new("C:\\Users\\a%b#c?\\app.db")),
            "file:/C:/Users/a%25b%23c%3F/app.db?mode=ro&immutable=1"
        );
        assert_eq!(
            uri_of(Path::new("/home/me/app.db")),
            "file:/home/me/app.db?mode=ro&immutable=1"
        );
    }
}
