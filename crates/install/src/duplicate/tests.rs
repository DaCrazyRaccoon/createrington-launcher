use std::collections::BTreeMap;

use launcher_core::config::Channel;
use launcher_testing::Scratch;

use super::*;
use crate::{
    installer::tests::*,
    instance::{tests::first_instance, Instances},
    versions::PackAction,
};

fn write(path: &Path, contents: &[u8]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, contents).unwrap();
}

fn files_in(folder: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(next) = folders.pop() {
        for entry in std::fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                folders.push(path);
            } else {
                let relative = path.strip_prefix(folder).unwrap();
                let name = relative.to_string_lossy().replace('\\', "/");
                files.insert(name, std::fs::read(&path).unwrap());
            }
        }
    }
    files
}

fn player_files(folder: &Path) {
    write(&folder.join("saves/world/level.dat"), b"level");
    write(&folder.join("saves/world/region/r.0.0.mca"), b"region");
    write(&folder.join("saves/world/session.lock"), b"\xe2\x98\x83");
    write(&folder.join("backups/world.zip"), b"backup");
    write(&folder.join("options.txt"), b"player options");
    write(&folder.join("launcher.json"), b"the instance's own options");
    write(&folder.join("config/create.toml"), b"player settings");
    write(&folder.join("mods/extra.jar.disabled"), b"switched off");
}

#[tokio::test]
async fn a_copy_holds_what_the_original_holds_and_counts_as_installed() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("duplicate-whole").await;
    let first = first_instance(&root).await;
    let source = pack(&site);
    let installed = installers.of(&first).modpack().install(&source).await;
    installed.unwrap();
    let instances = &installers.shared.instances;
    let original = instances.find(&first.id).await.unwrap();
    let folder = original.folder().to_owned();
    player_files(&folder);
    write(&folder.join(CARRY_FILE), b"the note of an import");

    let offer = installers.duplicate_offer(&original).await.unwrap();
    assert_eq!(
        offer,
        DuplicateOffer {
            name: "Createrington Pack (2)".into(),
            worlds_size: 20,
        }
    );
    let copy = installers.duplicate(&original, "", true).await.unwrap();

    assert_ne!(copy.id, original.id);
    assert_eq!(copy.name, "Createrington Pack (2)");
    assert_eq!(copy.folder_name(), "Createrington Pack (2)");
    assert_eq!(copy.origin, original.origin);
    assert_eq!(copy.project, original.project);
    let mut held = files_in(&folder);
    for left_out in [INSTANCE_FILE, CARRY_FILE, "saves/world/session.lock"] {
        assert!(held.remove(left_out).is_some(), "{left_out}");
    }
    let mut copied = files_in(copy.folder());
    assert!(copied.remove(INSTANCE_FILE).is_some());
    assert_eq!(copied, held);
    assert!(copied.contains_key("pack.json"));
    assert!(!installers.status(&original.id).running);
    assert!(!installers.status(&copy.id).running);
    assert!(installers.shared.history.entries().await.unwrap().len() == 1);

    let copy_installer = installers.of(&copy);
    let state = copy_installer.versions().installed_state().await.unwrap();
    assert_eq!(state.action, PackAction::Play);
    copy_installer.versions().pack_state(&source).await.unwrap();
    let mut names: Vec<String> = instances
        .list()
        .await
        .unwrap()
        .into_iter()
        .map(|instance| instance.name)
        .collect();
    names.sort();
    assert_eq!(names, ["Createrington Pack", "Createrington Pack (2)"]);
}

#[tokio::test]
async fn a_copy_takes_the_name_it_is_given_and_leaves_the_worlds_behind_when_asked() {
    let InstallersSetup {
        installers,
        root: _root,
        ..
    } = installers("duplicate-without-worlds").await;
    let instances = &installers.shared.instances;
    let original = instances
        .create_custom("Trains", "1.21.1", None)
        .await
        .unwrap();
    player_files(original.folder());

    let copy = installers
        .duplicate(&original, "  Testing  ", false)
        .await
        .unwrap();

    assert_eq!(copy.name, "Testing");
    assert_eq!(copy.folder_name(), "Testing");
    assert_eq!(copy.origin, original.origin);
    let copied = files_in(copy.folder());
    assert_eq!(
        copied.keys().collect::<Vec<_>>(),
        [
            "config/create.toml",
            INSTANCE_FILE,
            "launcher.json",
            "mods/extra.jar.disabled",
            "options.txt",
        ]
    );
    assert!(original.folder().join("saves/world/level.dat").is_file());
    assert!(original.folder().join("backups/world.zip").is_file());
}

#[tokio::test]
async fn an_instance_with_a_run_on_is_not_copied() {
    let InstallersSetup {
        installers,
        root: _root,
        ..
    } = installers("duplicate-busy").await;
    let instances = &installers.shared.instances;
    let original = instances
        .create_custom("Trains", "1.21.1", None)
        .await
        .unwrap();
    let busy = installers.of(&original);
    let _claimed = busy.claim().unwrap();

    let refused = installers.duplicate(&original, "", true).await;

    assert!(matches!(refused, Err(InstallError::InProgress)));
    assert_eq!(instances.list().await.unwrap().len(), 1);
}

#[tokio::test]
async fn a_copy_stopped_from_the_original_takes_the_new_instance_away() {
    let InstallersSetup {
        installers, root, ..
    } = installers("duplicate-cancelled").await;
    let instances = &installers.shared.instances;
    let original = instances
        .create_custom("Trains", "1.21.1", None)
        .await
        .unwrap();
    player_files(original.folder());

    let stopped = async {
        while !installers.cancel(&original.id) {
            tokio::task::yield_now().await;
        }
        installers.status(&original.id)
    };
    let (copied, shown) = tokio::join!(installers.duplicate(&original, "", true), stopped);

    assert!(matches!(copied, Err(InstallError::Cancelled)));
    assert!(shown.running);
    assert_eq!(shown.step, Some(Step::Import));
    let listed = instances.list().await.unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, original.id);
    assert!(!root.join("instances/Trains (2)").exists());
    assert_eq!(installers.installers().len(), 1);
    assert!(!installers.status(&original.id).running);
    assert!(original.folder().join("saves/world/level.dat").is_file());
}

#[tokio::test]
async fn the_free_name_counts_up_from_the_name_without_its_number() {
    let root = Scratch::new("duplicate-names");
    let instances = Instances::new(&root, Channel::Dev);
    for name in ["Trains", "(2)"] {
        instances.create_custom(name, "1.21.1", None).await.unwrap();
    }
    assert_eq!(instances.free_name("Trains").await.unwrap(), "Trains (2)");

    instances
        .create_custom("trains (2)", "1.21.1", None)
        .await
        .unwrap();

    assert_eq!(instances.free_name("Trains").await.unwrap(), "Trains (3)");
    assert_eq!(
        instances.free_name("Trains (2)").await.unwrap(),
        "Trains (3)"
    );
    assert_eq!(instances.free_name("(2)").await.unwrap(), "(2) (2)");
    assert_eq!(
        instances.free_name("Trains (two)").await.unwrap(),
        "Trains (two) (2)"
    );
}
