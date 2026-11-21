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
    assert!(!instance.join(CARRY_FILE).exists());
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
    assert!(is_mod_jar("mods/a.jar"));
    assert!(is_mod_jar("mods/a.JAR.disabled"));
    assert!(!is_mod_jar("mods/sub/a.jar"));
    assert!(!is_mod_jar("resourcepacks/a.jar"));
    assert!(is_mod_jar(&slashed(&Path::new("mods").join("a.jar"))));
    assert_eq!(
        slashed(&Path::new("resourcepacks").join("pack").join("pack.png")),
        "resourcepacks/pack/pack.png"
    );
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
