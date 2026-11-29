use super::*;

#[test]
fn launcher_file_is_known_under_every_name_windows_opens_it_by() {
    for path in [
        "launcher.json",
        "LAUNCHER.JSON",
        "launcher.json.",
        "launcher.json ",
        "launcher.json. .",
        "launcher.json::$DATA",
        "launcher.json:notes",
        "Import.json",
        "added.json..",
        "instance.json ",
        "pack.json.",
        "manifest.json.",
        "pack.new/mods/a.jar",
        "pack.new./mods/a.jar",
    ] {
        assert!(is_launcher_file(path), "{path:?}");
        assert!(!is_pack_override(path), "{path:?}");
    }
    for path in [
        "config/launcher.json",
        "launcher.json5",
        "my-launcher.json",
        " launcher.json",
        "launcher.toml",
        "options.txt",
    ] {
        assert!(!is_launcher_file(path), "{path:?}");
    }
}

#[test]
fn players_file_is_known_in_every_case_on_every_system() {
    for path in ["options.txt", "servers.dat", "Options.txt", "SERVERS.DAT"] {
        assert!(is_player_file(path), "{path}");
        assert!(!is_pack_override(path), "{path}");
    }
    for path in ["config/options.txt", "options.txt.bak", "servers.dat_old"] {
        assert!(!is_player_file(path), "{path}");
        assert!(is_pack_override(path), "{path}");
    }
    for path in ["options.txt.", "servers.dat ", "options.txt::$DATA"] {
        assert!(!is_pack_override(path), "{path:?}");
    }
}

#[test]
fn world_is_the_folder_below_the_saves_that_a_file_lies_in() {
    for (path, world) in [
        ("saves/Starter/level.dat", "saves/Starter"),
        ("saves/Starter/region/r.0.0.mca", "saves/Starter"),
        ("SAVES/My World/level.dat", "SAVES/My World"),
        ("Saves/a/b", "Saves/a"),
    ] {
        assert_eq!(world_of(path), Some(world), "{path}");
        assert!(!is_pack_override(path), "{path}");
    }
    for path in [
        "saves/readme.txt",
        "saves/Starter",
        "saves/Starter/",
        "saves//level.dat",
        "saves",
        "config/saves/Starter/level.dat",
        "saves.bak/Starter/level.dat",
        "backups/Starter/level.dat",
    ] {
        assert_eq!(world_of(path), None, "{path}");
    }
    assert!(is_pack_override("saves/readme.txt"));
    assert!(is_pack_override("config/saves/Starter/level.dat"));
}

#[cfg(windows)]
fn short_names_of(name: &str) -> Vec<String> {
    let (base, ending) = name.rsplit_once('.').unwrap_or((name, ""));
    let base: String = base
        .replace('.', "")
        .to_uppercase()
        .chars()
        .take(6)
        .collect();
    let ending: String = ending.to_uppercase().chars().take(3).collect();
    (1..=4)
        .flat_map(|number| {
            let short = format!("{base}~{number}.{ending}");
            [short.to_lowercase(), short]
        })
        .collect()
}

#[cfg(windows)]
#[tokio::test]
async fn every_name_the_disk_opens_a_file_of_the_launcher_or_the_player_by_is_refused() {
    let instance = launcher_testing::Scratch::new("pack-names-on-disk");
    let kept: Vec<&str> = LAUNCHER_FILES
        .iter()
        .chain(&PLAYER_FILES)
        .copied()
        .collect();
    for name in &kept {
        std::fs::write(instance.join(name), name).unwrap();
    }

    let mut opened = 0;
    for name in &kept {
        let mut names = vec![
            format!("{name}."),
            format!("{name} "),
            format!("{name}.."),
            format!("{name} ."),
            format!("{name}::$DATA"),
            name.to_uppercase(),
        ];
        names.extend(short_names_of(name));
        for other in names {
            if std::fs::read(instance.join(&other)).is_err() {
                continue;
            }
            opened += 1;
            let refused =
                !is_pack_override(&other) || is_launcher_file_on_disk(&instance, &other).await;
            assert!(refused, "{other:?} opens a kept file");
        }
    }

    assert!(opened >= kept.len() * 6, "{opened}");
    assert!(!is_launcher_file_on_disk(&instance, "config/create.toml").await);
    assert!(!is_launcher_file_on_disk(&instance, "LAUNCH~9.JSO").await);
}
