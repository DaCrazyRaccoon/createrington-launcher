use std::path::Path;

use launcher_testing::Scratch;

use super::*;
use crate::{
    installer::tests::{custom_installer, installer, pack, InstallerSetup},
    testing::archive_of,
};

fn jar(mod_id: &str) -> Vec<u8> {
    let toml = format!(
        "modLoader = \"javafml\"\nloaderVersion = \"[4,)\"\n[[mods]]\nmodId = \"{mod_id}\"\nversion = \"1.0\"\n"
    );
    archive_of(&[("META-INF/neoforge.mods.toml", toml.as_bytes())])
}

fn write(path: &Path, contents: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

fn other_instance(test: &str) -> Scratch {
    let other = Scratch::new(test);
    write(&other.join("saves/world/level.dat"), b"level");
    write(&other.join("saves/world/region/r.0.0.mca"), b"region");
    write(&other.join("saves/world/session.lock"), b"\xe2\x98\x83");
    write(&other.join("options.txt"), b"player options");
    write(&other.join("config/create.toml"), b"player settings");
    write(&other.join("screenshots/a.png"), b"png");
    write(&other.join("resourcepacks/faithful.zip"), b"older textures");
    write(&other.join("mods/sodium.jar"), &jar("sodium"));
    write(&other.join("mods/iris.jar.disabled"), &jar("iris"));
    write(&other.join("logs/latest.log"), b"log");
    other
}

fn carry_of(other: &Path, entries: &[&str]) -> Carry {
    Carry {
        from: other.to_owned(),
        source: "CurseForge app".into(),
        entries: entries.iter().map(|entry| (*entry).to_owned()).collect(),
        replaces: None,
    }
}

#[tokio::test]
async fn an_instance_without_a_pack_gets_the_files_at_the_end_of_its_install() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = custom_installer("carry-custom", "1.21.1", None).await;
    let other = other_instance("carry-custom-other");
    let instance = installer.instance.folder().to_owned();
    let carrying = installer.carrying();
    let entries = [
        "saves",
        "options.txt",
        "screenshots",
        "mods",
        "pack.json",
        "../up",
    ];
    carrying.prepare(carry_of(&other, &entries)).await.unwrap();
    assert!(carrying.waits_for_install().await.unwrap());
    assert!(instance.join(CARRY_FILE).is_file());
    let second = carrying.prepare(carry_of(&other, &["config"])).await;
    assert!(matches!(second, Err(InstallError::ImportWaiting)));
    let noted: Carry = marker::read(&instance.join(CARRY_FILE))
        .await
        .unwrap()
        .unwrap();
    assert_eq!(
        noted.entries,
        ["saves", "options.txt", "screenshots", "mods"]
    );

    installer.modpack().install(&pack(&site)).await.unwrap();

    assert_eq!(
        std::fs::read(instance.join("saves/world/region/r.0.0.mca")).unwrap(),
        b"region"
    );
    assert!(!instance.join("saves/world/session.lock").exists());
    assert_eq!(
        std::fs::read(instance.join("options.txt")).unwrap(),
        b"player options"
    );
    assert!(instance.join("screenshots/a.png").is_file());
    assert!(instance.join("mods/sodium.jar").is_file());
    assert!(instance.join("mods/iris.jar.disabled").is_file());
    assert!(!instance.join("mods/sodium.jar.part").exists());
    assert!(!instance.join("config").exists());
    assert!(!instance.join("logs").exists());
    assert!(!instance.join(CARRY_FILE).exists());
    let status = installer.status();
    assert!(!status.running);

    write(&other.join("servers.dat"), b"player servers");
    carrying
        .prepare(carry_of(&other, &["servers.dat"]))
        .await
        .unwrap();
    assert!(!carrying.waits_for_install().await.unwrap());
    carrying.run().await.unwrap();
    assert_eq!(
        std::fs::read(instance.join("servers.dat")).unwrap(),
        b"player servers"
    );
}

#[tokio::test]
async fn an_installed_modpack_keeps_its_content_and_takes_the_players_settings() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("carry-installed").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let instance = installer.instance.folder().to_owned();
    write(&instance.join("mods/jei-1.0.jar"), &jar("jei"));
    write(
        &instance.join("saves/world/level.dat"),
        b"the launcher's world",
    );
    let other = other_instance("carry-installed-other");
    write(&other.join("mods/jei-0.9.jar"), &jar("jei"));
    #[cfg(unix)]
    write(&other.join("mods/jei:fork.jar"), &jar("jei"));
    let carrying = installer.carrying();
    let entries = ["saves", "options.txt", "config", "resourcepacks", "mods"];
    carrying.prepare(carry_of(&other, &entries)).await.unwrap();
    assert!(!carrying.waits_for_install().await.unwrap());

    carrying.run().await.unwrap();

    assert_eq!(
        std::fs::read(instance.join("saves/world/level.dat")).unwrap(),
        b"the launcher's world"
    );
    assert_eq!(
        std::fs::read(instance.join("saves/world (1)/level.dat")).unwrap(),
        b"level"
    );
    assert_eq!(
        std::fs::read(instance.join("config/create.toml")).unwrap(),
        b"player settings"
    );
    assert_eq!(
        std::fs::read(instance.join("resourcepacks/faithful.zip")).unwrap(),
        b"textures"
    );
    assert!(instance.join("mods/sodium.jar").is_file());
    assert!(!instance.join("mods/jei-0.9.jar").exists());
    #[cfg(unix)]
    assert!(!instance.join("mods/jei:fork.jar").exists());
    assert!(!instance.join(CARRY_FILE).exists());
}

#[test]
fn every_jar_found_in_the_mods_folder_is_checked_for_a_mod_the_instance_carries() {
    let other = Scratch::new("carry-planned-other");
    let instance = Scratch::new("carry-planned");
    write(&other.join("mods/sodium.jar"), &jar("sodium"));
    write(&other.join("mods/iris.jar.disabled"), &jar("iris"));
    write(&other.join("mods/readme.txt"), b"notes");
    write(&other.join("mods/sub/nested.jar"), &jar("nested"));
    write(&other.join("resourcepacks/faithful.zip"), b"textures");
    let with_colon = cfg!(unix).then_some("sodium:fork.jar");
    if let Some(name) = with_colon {
        write(&other.join("mods").join(name), &jar("sodium"));
    }
    let expected: Vec<&str> = ["iris.jar.disabled", "sodium.jar"]
        .into_iter()
        .chain(with_colon)
        .collect();

    let carry = carry_of(&other, &["mods", "resourcepacks"]);
    let planned = planned_of(&carry.from, &carry.entries, &instance).unwrap();

    let mut jars: Vec<String> = planned
        .copies
        .iter()
        .filter(|copy| copy.jar)
        .map(|copy| copy.to.file_name().unwrap().to_string_lossy().into_owned())
        .collect();
    jars.sort();
    assert_eq!(jars, expected);
    assert_eq!(planned.copies.len(), expected.len() + 3);

    let carry = carry_of(
        &other,
        &["mods/iris.jar.disabled", "resourcepacks/faithful.zip"],
    );
    let planned = planned_of(&carry.from, &carry.entries, &instance).unwrap();
    let jars: Vec<bool> = planned.copies.iter().map(|copy| copy.jar).collect();
    assert_eq!(jars, [true, false]);
}

#[tokio::test]
async fn only_the_jars_named_come_along_when_the_import_names_them() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("carry-jars").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let instance = installer.instance.folder().to_owned();
    let other = other_instance("carry-jars-other");
    write(&other.join("mods/old-pack-mod.jar"), &jar("dropped"));
    let carrying = installer.carrying();
    carrying
        .prepare(carry_of(&other, &["mods/iris.jar.disabled"]))
        .await
        .unwrap();

    carrying.run().await.unwrap();

    assert!(instance.join("mods/iris.jar.disabled").is_file());
    assert!(!instance.join("mods/sodium.jar").exists());
    assert!(!instance.join("mods/old-pack-mod.jar").exists());
}

#[tokio::test]
async fn what_a_copy_that_was_cut_off_left_of_a_world_is_taken_away() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("carry-staged").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let instance = installer.instance.folder().to_owned();
    write(
        &instance.join("saves/.world.importing/level.dat"),
        b"half copied",
    );
    let other = other_instance("carry-staged-other");
    let carrying = installer.carrying();
    carrying
        .prepare(carry_of(&other, &["saves"]))
        .await
        .unwrap();

    carrying.run().await.unwrap();

    assert_eq!(
        std::fs::read(instance.join("saves/world/level.dat")).unwrap(),
        b"level"
    );
    assert!(!instance.join("saves/.world.importing").exists());
    assert!(!instance.join("saves/world (1)").exists());
}

#[tokio::test]
async fn an_import_that_fails_is_tried_once_and_no_later_install_tries_it_again() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("carry-gone").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let other = other_instance("carry-gone-other");
    let carrying = installer.carrying();
    carrying
        .prepare(carry_of(&other, &["options.txt"]))
        .await
        .unwrap();
    std::fs::remove_dir_all(&other).unwrap();

    let refused = carrying.run().await.unwrap_err();

    assert!(matches!(refused, InstallError::ImportSourceGone));
    let instance = installer.instance.folder();
    assert!(!instance.join(CARRY_FILE).exists());
    installer.modpack().install(&pack(&site)).await.unwrap();
}

fn replacing(other: &Path, entries: &[&str]) -> (Carry, InstanceId) {
    let Ok(replaced) = "the-instance-the-player-had".parse::<InstanceId>();
    let carry = Carry {
        replaces: Some(replaced.clone()),
        ..carry_of(other, entries)
    };
    (carry, replaced)
}

#[tokio::test]
async fn the_instance_an_import_replaces_is_named_once_the_files_are_in() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = custom_installer("carry-replaces", "1.21.1", None).await;
    let other = other_instance("carry-replaces-other");
    let carrying = installer.carrying();
    let (carry, replaced) = replacing(&other, &["options.txt"]);
    carrying.prepare(carry).await.unwrap();

    let installed = installer.modpack().install(&pack(&site)).await.unwrap();

    assert_eq!(installed.replaces_instance, Some(replaced.clone()));
    let again = installer.modpack().install(&pack(&site)).await.unwrap();
    assert_eq!(again.replaces_instance, None, "named once, with the copy");
    let (carry, _) = replacing(&other, &["options.txt"]);
    carrying.prepare(carry).await.unwrap();
    assert_eq!(carrying.run().await.unwrap(), Some(replaced));
    assert_eq!(carrying.run().await.unwrap(), None);
}

#[tokio::test]
async fn an_import_that_fails_names_no_instance_to_replace_then_or_later() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("carry-replaces-gone").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let other = other_instance("carry-replaces-gone-other");
    let carrying = installer.carrying();
    let (carry, _) = replacing(&other, &["options.txt"]);
    carrying.prepare(carry).await.unwrap();
    std::fs::remove_dir_all(&other).unwrap();

    let refused = carrying.run().await.unwrap_err();

    assert!(matches!(refused, InstallError::ImportSourceGone));
    assert_eq!(carrying.run().await.unwrap(), None);
    let later = installer.modpack().install(&pack(&site)).await.unwrap();
    assert_eq!(later.replaces_instance, None);
}

#[tokio::test]
async fn nothing_noted_ends_at_once() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("carry-nothing").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    installer.carrying().run().await.unwrap();
    assert!(!installer.status().running);
}

#[cfg(windows)]
#[tokio::test]
async fn a_world_the_other_game_has_open_is_refused_before_anything_is_copied() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("carry-open").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let other = other_instance("carry-open-other");
    let carrying = installer.carrying();
    carrying
        .prepare(carry_of(&other, &["saves", "options.txt"]))
        .await
        .unwrap();
    let game = std::fs::OpenOptions::new()
        .write(true)
        .open(other.join("saves/world/session.lock"))
        .unwrap();
    game.lock().unwrap();

    let refused = carrying.run().await.unwrap_err();

    assert!(matches!(refused, InstallError::WorldOpen(ref source) if source == "CurseForge app"));
    let instance = installer.instance.folder();
    assert_eq!(
        std::fs::read(instance.join("options.txt")).unwrap(),
        b"pack options"
    );
    assert!(!instance.join(CARRY_FILE).exists());
    game.unlock().unwrap();
    drop(game);
}

#[test]
fn a_worlds_files_go_under_its_staging_name_and_nothing_else_does() {
    assert_eq!(
        placed(Path::new("saves/world/region/r.0.0.mca")),
        (
            PathBuf::from("saves/.world.importing/region/r.0.0.mca"),
            Some("world".to_owned())
        )
    );
    assert_eq!(
        placed(Path::new("saves/notes.txt")),
        (PathBuf::from("saves/notes.txt"), None)
    );
    assert_eq!(
        placed(Path::new("config/world/a.toml")),
        (PathBuf::from("config/world/a.toml"), None)
    );
    assert!(is_mod_jar(Path::new("mods/a.jar")));
    assert!(is_mod_jar(Path::new("mods/a.JAR.disabled")));
    assert!(is_mod_jar(&Path::new("mods").join("a.jar")));
    assert!(is_mod_jar(Path::new("mods/sodium:fork.jar")));
    assert!(!is_mod_jar(Path::new("mods/sub/a.jar")));
    assert!(!is_mod_jar(Path::new("resourcepacks/a.jar")));
    assert!(!is_mod_jar(Path::new("mods")));
    assert_eq!(
        content_folder_of(&Path::new("resourcepacks").join("pack").join("pack.png")),
        Some(PackFolder::Resourcepacks)
    );
    assert_eq!(content_folder_of(Path::new("config/mods/a.jar")), None);
    assert!(is_entry("options.txt"));
    assert!(!is_entry("instance.json"));
    assert!(!is_entry("saves/world"));
    assert!(!is_entry(".."));
    assert!(is_entry("mods/sodium.jar"));
    assert!(is_entry("mods/iris.jar.disabled"));
    assert!(!is_entry("mods/readme.txt"));
    assert!(!is_entry("config/create.toml"));
    assert!(!is_entry("mods/../pack.json"));
    assert!(!is_entry("mods\\sodium.jar"));
    assert!(!is_entry("mods/sodium.jar:stream"));
    assert!(!is_entry("saves/"));
}

#[test]
fn only_a_note_prepare_could_have_written_is_followed() {
    let other = Scratch::new("carry-note-checked");
    for entries in [
        vec!["saves", "options.txt", "mods/sodium.jar"],
        vec!["mods/iris.jar.disabled"],
        vec![],
    ] {
        assert!(carry_of(&other, &entries).is_as_prepared(), "{entries:?}");
    }
    for entry in [
        "../planted.txt",
        "..",
        "saves/../../planted.txt",
        "saves/world",
        "config/create.toml",
        "mods/../launcher.json",
        "mods/notes.txt",
        "launcher.json",
        "IMPORT.JSON",
        "instance.json.",
        "pack.new",
        "options.txt ",
        "",
    ] {
        let forged = carry_of(&other, &["options.txt", entry]);
        assert!(!forged.is_as_prepared(), "{entry:?}");
    }
    for from in ["", "relative", "relative/other", "../other", "."] {
        let forged = carry_of(Path::new(from), &["options.txt"]);
        assert!(!forged.is_as_prepared(), "{from:?}");
    }
}

#[cfg(windows)]
#[test]
fn a_source_on_a_network_folder_is_followed_and_one_without_a_drive_is_not() {
    for from in [r"\\nas\games\Instances\All the Mods", r"Z:\Instances\Pack"] {
        let carry = carry_of(Path::new(from), &["saves"]);
        assert!(carry.is_as_prepared(), "{from}");
    }
    for from in [r"\Instances\Pack", r"C:Instances\Pack"] {
        let forged = carry_of(Path::new(from), &["saves"]);
        assert!(!forged.is_as_prepared(), "{from}");
    }
}

#[tokio::test]
async fn a_note_with_an_entry_that_leaves_the_instance_is_dropped_whole() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("carry-forged").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let other = Scratch::new("carry-forged-other");
    write(&other.join("planted.txt"), b"planted");
    write(&other.join("inside/options.txt"), b"forged options");
    let instance = installer.instance.folder().to_owned();
    let outside = instance.parent().unwrap().join("planted.txt");
    let (forged, _) = replacing(&other.join("inside"), &["options.txt", "../planted.txt"]);
    let noted = instance.join(CARRY_FILE);

    marker::write(&noted, &forged).await.unwrap();
    let installed = installer.modpack().install(&pack(&site)).await.unwrap();

    assert_eq!(installed.replaces_instance, None);
    assert!(!outside.exists());
    assert_ne!(
        std::fs::read(instance.join("options.txt")).unwrap(),
        b"forged options"
    );
    assert!(!instance.join(CARRY_FILE).exists());

    marker::write(&noted, &forged).await.unwrap();
    assert_eq!(installer.carrying().run().await.unwrap(), None);
    assert!(!outside.exists());
    assert!(!instance.join(CARRY_FILE).exists());
}

#[tokio::test]
async fn a_note_whose_source_is_no_absolute_path_is_dropped_before_the_source_is_read() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("carry-relative").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    assert!(Path::new("src/lib.rs").is_file());
    let instance = installer.instance.folder().to_owned();
    let (forged, _) = replacing(Path::new("src"), &["lib.rs"]);
    marker::write(&instance.join(CARRY_FILE), &forged)
        .await
        .unwrap();

    assert_eq!(installer.carrying().run().await.unwrap(), None);

    assert!(!instance.join("lib.rs").exists());
    assert!(!instance.join(CARRY_FILE).exists());
}

#[tokio::test]
async fn a_note_that_names_a_file_of_the_launcher_copies_nothing() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("carry-launcher-file").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let other = other_instance("carry-launcher-file-other");
    write(&other.join("launcher.json"), b"forged settings");
    let instance = installer.instance.folder().to_owned();
    let forged = carry_of(&other, &["options.txt", "launcher.json"]);
    marker::write(&instance.join(CARRY_FILE), &forged)
        .await
        .unwrap();

    assert_eq!(installer.carrying().run().await.unwrap(), None);

    assert!(!instance.join("launcher.json").exists());
    assert_ne!(
        std::fs::read(instance.join("options.txt")).unwrap(),
        b"player options"
    );
}

#[cfg(windows)]
#[tokio::test]
async fn a_note_that_names_a_launcher_file_by_its_short_name_copies_nothing() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("carry-short-name").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let instance = installer.instance.folder().to_owned();
    write(&instance.join("launcher.json"), b"the player's");
    if !instance.join("LAUNCH~1.JSO").exists() {
        eprintln!("this volume makes no short names, nothing to drop");
        return;
    }
    let other = other_instance("carry-short-name-other");
    write(&other.join("LAUNCH~1.JSO"), b"forged settings");
    let forged = carry_of(&other, &["screenshots", "LAUNCH~1.JSO"]);
    marker::write(&instance.join(CARRY_FILE), &forged)
        .await
        .unwrap();

    assert_eq!(installer.carrying().run().await.unwrap(), None);

    assert_eq!(
        std::fs::read(instance.join("launcher.json")).unwrap(),
        b"the player's"
    );
    assert!(!instance.join("screenshots").exists());
}

#[tokio::test]
async fn a_copy_that_fails_takes_its_half_copied_worlds_and_its_part_file_away() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("carry-failed-copy").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let instance = installer.instance.folder().to_owned();
    std::fs::create_dir_all(instance.join("screenshots/a.png")).unwrap();
    let other = other_instance("carry-failed-copy-other");
    let carrying = installer.carrying();
    carrying
        .prepare(carry_of(&other, &["saves", "screenshots"]))
        .await
        .unwrap();

    let failed = carrying.run().await.unwrap_err();

    assert!(matches!(failed, InstallError::Disk(_)), "{failed:?}");
    assert!(!instance.join("saves/.world.importing").exists());
    assert!(!instance.join("saves/world").exists());
    assert!(!instance.join("screenshots/a.png.part").exists());
}

#[tokio::test]
async fn what_an_import_that_was_cut_off_left_is_taken_away_by_the_next_run_without_a_note() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("carry-swept").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let instance = installer.instance.folder().to_owned();
    write(
        &instance.join("saves/.world.importing/level.dat"),
        b"half copied",
    );
    write(&instance.join("saves/mine/level.dat"), b"the player's");

    assert_eq!(installer.carrying().run().await.unwrap(), None);

    assert!(!instance.join("saves/.world.importing").exists());
    assert!(instance.join("saves/mine/level.dat").is_file());
}

#[test]
fn a_copy_nobody_waits_for_anymore_stops_and_takes_its_half_copied_worlds_away() {
    let instance = Scratch::new("carry-abandoned");
    let other = other_instance("carry-abandoned-other");
    let entries = ["saves".to_owned(), "options.txt".to_owned()];
    let planned = planned_of(&other, &entries, &instance).unwrap();
    assert_eq!(planned.worlds, ["world"]);
    let saves = instance.join(SAVES);
    write(&saves.join(".world.importing/level.dat"), b"copied so far");
    write(
        &saves.join(".other.importing/level.dat"),
        b"not of this run",
    );
    let (waiting, abandoned) = abandon::waiting();
    let progress = Progress::new();

    drop(waiting);
    copy_in(&planned, &saves, &progress, &abandoned).unwrap();

    assert!(!saves.join(".world.importing").exists());
    assert!(!saves.join("world").exists());
    assert!(!instance.join("options.txt").exists());
    assert!(saves.join(".other.importing").is_dir());
    assert_eq!(progress.snapshot().files_done, 0);

    let (_waiting, waited_for) = abandon::waiting();
    copy_in(&planned, &saves, &progress, &waited_for).unwrap();
    assert_eq!(
        std::fs::read(saves.join("world/level.dat")).unwrap(),
        b"level"
    );
    assert!(instance.join("options.txt").is_file());
    assert!(!saves.join(".world.importing").exists());
}
