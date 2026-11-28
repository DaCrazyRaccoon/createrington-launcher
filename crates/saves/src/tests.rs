use std::{io::Write, time::UNIX_EPOCH};

use launcher_testing::{instance_in, remove, remove_nothing, Scratch};
use zip::{write::SimpleFileOptions, ZipWriter};

use super::*;

fn world(instance: &Instance, folder: &str, name: &str) -> PathBuf {
    let path = Saves::folder(instance).join(folder);
    fs::create_dir_all(path.join("region")).unwrap();
    fs::write(
        path.join(files::LEVEL_DAT),
        level::pack(&level::tests::level_dat(name)).unwrap(),
    )
    .unwrap();
    fs::write(path.join("region").join("r.0.0.mca"), vec![7u8; 4096]).unwrap();
    fs::write(path.join(files::SESSION_LOCK), "\u{2603}").unwrap();
    path
}

fn idle() -> bool {
    false
}

fn hidden_in(instance: &Instance) -> Vec<String> {
    let mut hidden: Vec<String> = fs::read_dir(Saves::folder(instance))
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with('.'))
        .collect();
    hidden.sort();
    hidden
}

fn region_of(instance: &Instance, folder: &str) -> Vec<u8> {
    let world = Saves::folder(instance).join(folder);
    fs::read(world.join("region").join("r.0.0.mca")).unwrap()
}

#[test]
fn a_name_with_a_suffix_stays_within_the_limit() {
    assert_eq!(suffixed("Base", " (copy)"), "Base (copy)");
    let long = suffixed(&"x".repeat(30), " (restored)");
    assert_eq!(long.chars().count(), level::MAX_NAME_CHARS);
    assert!(long.ends_with(" (restored)"));
    assert_eq!(
        suffixed("Twenty one characters ok", " (copy)"),
        "Twenty one characters ok (copy)"
    );
    assert_eq!(
        suffixed("Base world with a space at cut", " (copy)"),
        "Base world with a space a (copy)"
    );
}

#[tokio::test]
async fn lists_the_worlds_with_what_their_files_say() {
    let dir = Scratch::new("list");
    let instance = instance_in(&dir).await;
    let base = world(&instance, "New World", "Rails 'n Sails base");
    fs::write(base.join(ICON), b"\x89PNG icon").unwrap();
    fs::create_dir_all(base.join(STATS_DIR)).unwrap();
    fs::write(
        base.join(STATS_DIR).join("a.json"),
        r#"{"stats":{"minecraft:custom":{"minecraft:play_time":72000}}}"#,
    )
    .unwrap();
    fs::write(
        base.join(STATS_DIR).join("b.json"),
        r#"{"stats":{"minecraft:custom":{"minecraft:play_one_minute":200}}}"#,
    )
    .unwrap();
    let broken = Saves::folder(&instance).join("Broken");
    fs::create_dir_all(&broken).unwrap();
    fs::write(broken.join(files::LEVEL_DAT), b"not gzip").unwrap();
    fs::create_dir_all(Saves::folder(&instance).join("Not a world")).unwrap();
    fs::create_dir_all(Saves::folder(&instance).join(".New World.restoring")).unwrap();
    let saves = Saves::new(remove);

    let worlds = saves.list(&instance, false).await.unwrap();
    assert_eq!(worlds.len(), 2);
    let first = &worlds[0];
    assert_eq!(first.folder, "New World");
    assert_eq!(first.name, "Rails 'n Sails base");
    assert_eq!(first.last_played_ms, Some(1_761_400_000_000));
    assert_eq!(first.mode, Some(GameMode::Creative));
    assert!(first.cheats && !first.hardcore && !first.damaged && !first.in_game);
    assert_eq!(first.version.as_deref(), Some("1.21.1"));
    assert_eq!(first.played_seconds, Some(3600));
    assert_eq!(first.seed.as_deref(), Some("-4172144997902289642"));
    assert!(first.icon_at.is_some());
    assert_eq!(worlds[1].folder, "Broken");
    assert_eq!(worlds[1].name, "Broken");
    assert!(worlds[1].damaged);
    assert_eq!(worlds[1].icon_at, None);

    assert_eq!(
        saves.icon(&instance, "New World").await.unwrap(),
        b"\x89PNG icon"
    );
    assert!(saves.icon(&instance, "Broken").await.is_err());
    let sizes = saves.sizes(&instance).await.unwrap();
    assert!(sizes["New World"] > 4096);
    assert_eq!(sizes.len(), 2);
}

#[tokio::test]
async fn a_missing_saves_folder_holds_no_worlds_and_no_backups() {
    let dir = Scratch::new("missing");
    let instance = instance_in(&dir).await;
    let saves = Saves::new(remove);
    assert_eq!(saves.list(&instance, true).await.unwrap(), Vec::new());
    assert_eq!(saves.backups(&instance).await.unwrap(), Vec::new());
    assert!(Saves::folder_made(&instance, true).await.unwrap().is_dir());
}

#[tokio::test]
async fn names_from_the_window_never_leave_the_folders() {
    let dir = Scratch::new("names");
    let instance = instance_in(&dir).await;
    world(&instance, "New World", "World");
    fs::write(dir.join("outside.zip"), b"x").unwrap();
    let saves = Saves::new(remove);
    for bad in ["..", "../New World", "New World/..", "C:\\x", "", "missing"] {
        assert_eq!(
            saves.world(&instance, bad).await.unwrap_err().kind(),
            SavesFailureKind::UnknownWorld,
            "{bad}"
        );
    }
    for bad in [
        "../outside.zip",
        "..\\outside.zip",
        "missing.zip",
        "New World",
    ] {
        assert_eq!(
            saves.backup_file(&instance, bad).await.unwrap_err().kind(),
            SavesFailureKind::UnknownBackup,
            "{bad}"
        );
    }
}

#[tokio::test]
async fn a_deleted_world_goes_to_the_discarder_and_one_it_refuses_stays() {
    let dir = Scratch::new("delete");
    let instance = instance_in(&dir).await;
    let gone = world(&instance, "New World", "Base");
    let kept = world(&instance, "Other", "Other");
    let saves = Saves::new(remove);

    let running = saves.delete(&instance, "New World", || true).await;
    assert_eq!(running.unwrap_err().kind(), SavesFailureKind::GameRunning);
    assert!(gone.is_dir());
    saves.delete(&instance, "New World", idle).await.unwrap();
    assert!(!gone.exists());
    assert!(kept.is_dir());
    assert!(!saves.is_changing(&instance.id));

    let refusing = Saves::new(remove_nothing);
    let backup = refusing.back_up(&instance, "Other", idle).await.unwrap();
    let world = refusing.delete(&instance, "Other", idle).await;
    assert_eq!(world.unwrap_err().kind(), SavesFailureKind::Delete);
    let zip = refusing.delete_backup(&instance, &backup.file).await;
    assert_eq!(zip.unwrap_err().kind(), SavesFailureKind::Delete);
    assert!(kept.is_dir());
    assert_eq!(refusing.backups(&instance).await.unwrap().len(), 1);
    assert!(!refusing.is_changing(&instance.id));
}

#[tokio::test]
async fn a_backup_comes_back_as_a_copy_and_in_place() {
    let dir = Scratch::new("backup");
    let instance = instance_in(&dir).await;
    let base = world(&instance, "New World", "Base");
    let saves = Saves::new(remove);

    let backup = saves.back_up(&instance, "New World", idle).await.unwrap();
    assert!(backup.file.ends_with("_New World.zip"), "{}", backup.file);
    assert_eq!(backup.folder.as_deref(), Some("New World"));
    assert_eq!(backup.name.as_deref(), Some("Base"));
    assert_eq!(
        saves.backups(&instance).await.unwrap(),
        vec![backup.clone()]
    );

    let copy = saves
        .restore(&instance, &backup.file, Restore::Copy, idle)
        .await
        .unwrap();
    assert_eq!(copy.replaced_stays, None);
    let copy = copy.folder;
    assert_eq!(copy, "New World (1)");
    let copied = Saves::folder(&instance).join(&copy);
    assert_eq!(
        fs::read(copied.join("region").join("r.0.0.mca")).unwrap(),
        vec![7u8; 4096]
    );
    assert!(!copied.join(files::SESSION_LOCK).exists());
    let worlds = saves.list(&instance, false).await.unwrap();
    let restored = worlds.iter().find(|world| world.folder == copy).unwrap();
    assert_eq!(restored.name, "Base (restored)");

    fs::write(base.join("region").join("r.0.0.mca"), b"changed since").unwrap();
    let back = saves
        .restore(&instance, &backup.file, Restore::Replace, idle)
        .await
        .unwrap();
    assert_eq!(back.folder, "New World");
    assert_eq!(back.replaced_stays, None);
    assert_eq!(
        fs::read(base.join("region").join("r.0.0.mca")).unwrap(),
        vec![7u8; 4096]
    );
    assert_eq!(hidden_in(&instance), [""; 0]);
    let names: Vec<String> = saves
        .list(&instance, false)
        .await
        .unwrap()
        .into_iter()
        .map(|world| world.folder)
        .collect();
    assert_eq!(names.len(), 2, "{names:?}");
}

#[tokio::test]
async fn a_replaced_world_the_recycle_bin_refuses_stays_a_world_of_its_own() {
    let dir = Scratch::new("replaced-stays");
    let instance = instance_in(&dir).await;
    let base = world(&instance, "New World", "Base");
    let saves = Saves::new(remove_nothing);
    let backup = saves.back_up(&instance, "New World", idle).await.unwrap();

    for (played, kept) in [
        (b"first since", "New World (1)"),
        (b"other since", "New World (2)"),
    ] {
        fs::write(base.join("region").join("r.0.0.mca"), played).unwrap();
        let restored = saves
            .restore(&instance, &backup.file, Restore::Replace, idle)
            .await
            .unwrap();
        assert_eq!(restored.folder, "New World");
        assert_eq!(
            restored.replaced_stays,
            Some(format!(
                "The world that was replaced could not be moved to the recycle bin. It is kept in the saves folder as {kept}."
            ))
        );
        assert_eq!(region_of(&instance, "New World"), vec![7u8; 4096]);
        assert_eq!(region_of(&instance, kept), played);
    }

    assert_eq!(region_of(&instance, "New World (1)"), b"first since");
    assert_eq!(hidden_in(&instance), [""; 0]);
    let mut worlds: Vec<(String, String)> = saves
        .list(&instance, false)
        .await
        .unwrap()
        .into_iter()
        .map(|world| (world.folder, world.name))
        .collect();
    worlds.sort();
    let named = |folder: &str, name: &str| (folder.to_owned(), name.to_owned());
    assert_eq!(
        worlds,
        [
            named("New World", "Base"),
            named("New World (1)", "Base (replaced)"),
            named("New World (2)", "Base (replaced)"),
        ]
    );
}

#[tokio::test]
async fn a_world_an_earlier_replacement_left_hidden_is_never_removed() {
    let dir = Scratch::new("replaced-left-hidden");
    let instance = instance_in(&dir).await;
    let base = world(&instance, "New World", "Base");
    let saves = Saves::new(remove);
    let backup = saves.back_up(&instance, "New World", idle).await.unwrap();
    let left = Saves::folder(&instance).join(".New World.replaced");
    files::copy_world(&base, &left).unwrap();
    fs::write(
        left.join("region").join("r.0.0.mca"),
        b"left by an earlier one",
    )
    .unwrap();

    for how in [Restore::Replace, Restore::Replace, Restore::Copy] {
        let restored = saves
            .restore(&instance, &backup.file, how, idle)
            .await
            .unwrap();
        assert_eq!(restored.replaced_stays, None);
    }

    assert_eq!(hidden_in(&instance), [".New World.replaced"]);
    assert_eq!(
        region_of(&instance, ".New World.replaced"),
        b"left by an earlier one"
    );
}

#[tokio::test]
async fn a_backup_that_does_not_fit_on_the_drive_is_not_restored_and_the_world_stays() {
    let dir = Scratch::new("restore-full");
    let instance = instance_in(&dir).await;
    let base = world(&instance, "New World", "Base");
    let mut saves = Saves::new(remove);
    let backup = saves.back_up(&instance, "New World", idle).await.unwrap();
    fs::write(base.join("region").join("r.0.0.mca"), b"played since").unwrap();
    saves.ask_free_space = |_| Ok(0);

    for how in [Restore::Copy, Restore::Replace] {
        let refused = saves
            .restore(&instance, &backup.file, how, idle)
            .await
            .unwrap_err();
        assert_eq!(refused.kind(), SavesFailureKind::Restore, "{how:?}");
        assert!(
            refused.to_string().contains("disk is not full"),
            "{refused}"
        );
    }

    assert_eq!(region_of(&instance, "New World"), b"played since");
    assert!(hidden_in(&instance).is_empty());
    let worlds = saves.list(&instance, false).await.unwrap();
    assert_eq!(worlds.len(), 1);
}

#[test]
fn a_hidden_folder_takes_a_name_nothing_has_yet() {
    let dir = Scratch::new("free-hidden");
    let target = dir.join("New World");
    let hidden = |purpose: &str| name_of(&files::free_hidden_next_to(&target, purpose));

    assert_eq!(hidden("replaced"), ".New World.replaced");
    fs::create_dir(dir.join(".New World.replaced")).unwrap();
    assert_eq!(hidden("replaced"), ".New World.replaced (1)");
    fs::write(dir.join(".New World.replaced (1)"), b"a file").unwrap();
    assert_eq!(hidden("replaced"), ".New World.replaced (2)");
    assert_eq!(hidden("other"), ".New World.other");
}

#[tokio::test]
async fn the_games_own_backup_is_listed_and_a_zip_without_a_world_is_not_restored() {
    let dir = Scratch::new("games-backup");
    let instance = instance_in(&dir).await;
    let backups = Saves::backups_folder(&instance);
    fs::create_dir_all(&backups).unwrap();
    let options = SimpleFileOptions::default();
    let mut zip =
        ZipWriter::new(fs::File::create(backups.join("2026-10-12_19-02-50_Hardcore.zip")).unwrap());
    zip.start_file("Hardcore/level.dat", options).unwrap();
    zip.write_all(&level::pack(&level::tests::level_dat("One life")).unwrap())
        .unwrap();
    zip.start_file("Hardcore/data/raids.dat", options).unwrap();
    zip.write_all(b"raids").unwrap();
    zip.finish().unwrap();
    let mut escaping = ZipWriter::new(fs::File::create(backups.join("escaping.zip")).unwrap());
    escaping.start_file("level.dat", options).unwrap();
    escaping
        .write_all(&level::pack(&level::tests::level_dat("Bad")).unwrap())
        .unwrap();
    escaping.start_file("../outside.txt", options).unwrap();
    escaping.write_all(b"x").unwrap();
    escaping.finish().unwrap();
    fs::write(backups.join("notes.zip"), b"not a zip").unwrap();
    let saves = Saves::new(remove);

    let listed = saves.backups(&instance).await.unwrap();
    assert_eq!(listed.len(), 3);
    let games = listed
        .iter()
        .find(|backup| backup.file.ends_with("_Hardcore.zip"))
        .unwrap();
    assert_eq!(games.folder.as_deref(), Some("Hardcore"));
    assert_eq!(games.name.as_deref(), Some("One life"));
    let notes = listed
        .iter()
        .find(|backup| backup.file == "notes.zip")
        .unwrap();
    assert_eq!(
        (notes.folder.as_deref(), notes.name.as_deref()),
        (None, None)
    );

    let restored = saves
        .restore(&instance, &games.file, Restore::Copy, idle)
        .await
        .unwrap();
    assert_eq!(restored.folder, "Hardcore");
    assert_eq!(
        fs::read(Saves::folder(&instance).join("Hardcore/data/raids.dat")).unwrap(),
        b"raids"
    );

    let refused = saves
        .restore(&instance, "escaping.zip", Restore::Copy, idle)
        .await
        .unwrap_err();
    assert_eq!(refused.kind(), SavesFailureKind::BadBackup);
    assert!(!instance.folder().join("outside.txt").exists());
    assert!(!dir.join("outside.txt").exists());
    let unreadable = saves
        .restore(&instance, "notes.zip", Restore::Copy, idle)
        .await
        .unwrap_err();
    assert_eq!(unreadable.kind(), SavesFailureKind::BadBackup);
    let left: Vec<String> = fs::read_dir(Saves::folder(&instance))
        .unwrap()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(left, ["Hardcore"]);
}

#[tokio::test]
async fn a_duplicate_and_a_rename_keep_the_world_and_change_its_name() {
    let dir = Scratch::new("duplicate");
    let instance = instance_in(&dir).await;
    let base = world(&instance, "New World", "Base");
    let saves = Saves::new(remove);

    let copy = saves.duplicate(&instance, "New World", idle).await.unwrap();
    assert_eq!(copy, "New World (1)");
    let copied = Saves::folder(&instance).join(&copy);
    assert!(copied.join("region").join("r.0.0.mca").is_file());
    assert!(!copied.join(files::SESSION_LOCK).exists());

    saves
        .rename(&instance, "New World", "  Main base ", idle)
        .await
        .unwrap();
    assert!(base.join("level.dat_old").is_file());
    let names: BTreeMap<String, String> = saves
        .list(&instance, false)
        .await
        .unwrap()
        .into_iter()
        .map(|world| (world.folder, world.name))
        .collect();
    assert_eq!(names["New World"], "Main base");
    assert_eq!(names["New World (1)"], "Base (copy)");

    for bad in ["", "   ", "a\nb", &"x".repeat(33)] {
        let error = saves
            .rename(&instance, "New World", bad, idle)
            .await
            .unwrap_err();
        assert_eq!(error.kind(), SavesFailureKind::Name, "{bad:?}");
    }
}

#[tokio::test]
async fn nothing_changes_while_the_game_runs_or_another_change_does() {
    let dir = Scratch::new("guard");
    let instance = instance_in(&dir).await;
    world(&instance, "New World", "Base");
    let saves = Saves::new(remove);

    let running = saves
        .back_up(&instance, "New World", || true)
        .await
        .unwrap_err();
    assert_eq!(running.kind(), SavesFailureKind::GameRunning);
    assert!(!saves.is_changing(&instance.id));
    let renamed = saves
        .rename(&instance, "New World", "X", || true)
        .await
        .unwrap_err();
    assert_eq!(renamed.kind(), SavesFailureKind::GameRunning);

    let backup = saves.back_up(&instance, "New World", idle).await.unwrap();
    assert!(!saves.is_any_changing());
    let held = saves.change(&instance, idle).unwrap();
    assert!(saves.is_changing(&instance.id));
    assert!(saves.is_any_changing());
    let busy = saves
        .duplicate(&instance, "New World", idle)
        .await
        .unwrap_err();
    assert_eq!(busy.kind(), SavesFailureKind::Busy);
    let restoring = saves
        .delete_backup(&instance, &backup.file)
        .await
        .unwrap_err();
    assert_eq!(restoring.kind(), SavesFailureKind::Busy);
    drop(held);
    saves.delete_backup(&instance, &backup.file).await.unwrap();
    assert!(!saves.is_changing(&instance.id));
    assert!(!saves.is_any_changing());
    assert!(saves.backups(&instance).await.unwrap().is_empty());
}

#[tokio::test]
async fn the_players_own_backup_of_a_world_whose_folder_ends_in_auto_is_not_pruned() {
    let dir = Scratch::new("auto-folder");
    let instance = instance_in(&dir).await;
    let played = world(&instance, "Base.auto", "Base");
    let saves = Saves::new(remove);
    let level = played.join(files::LEVEL_DAT);
    let saved_at = |seconds: u64| {
        fs::File::options()
            .write(true)
            .open(&level)
            .unwrap()
            .set_modified(UNIX_EPOCH + std::time::Duration::from_secs(seconds))
            .unwrap();
    };
    saved_at(1_000);
    let manual = saves.back_up(&instance, "Base.auto", idle).await.unwrap();
    assert!(manual.file.ends_with("_Base.auto.zip"), "{}", manual.file);
    assert!(!manual.automatic);

    let before = saves.worlds_before(&instance).await;
    for round in 1..=3u64 {
        saved_at(1_000 + round);
        let made = saves
            .back_up_played(&instance, before.clone(), Some(1), |_| {})
            .await
            .unwrap();
        let backup = &made.backups[0];
        assert!(backup.automatic, "{}", backup.file);
        assert!(
            backup.file.contains("_Base.auto") && backup.file.ends_with(".auto.zip"),
            "{}",
            backup.file
        );
        assert_ne!(backup.file, manual.file);
        assert_eq!(made.removed.len(), usize::from(round > 1));
        assert!(!made.removed.contains(&manual.file), "round {round}");
    }

    let listed = saves.backups(&instance).await.unwrap();
    let own: Vec<&Backup> = listed.iter().filter(|backup| !backup.automatic).collect();
    assert_eq!(own.len(), 1, "{listed:?}");
    assert_eq!(own[0].file, manual.file);
    assert_eq!(listed.len(), 2);
}

#[test]
fn the_worlds_before_come_back_from_a_note_to_the_nanosecond() {
    let saved_at = UNIX_EPOCH + std::time::Duration::new(1_764_000_000, 123_456_700);
    let before = WorldsBefore {
        saved: HashMap::from([
            ("Home".to_owned(), Some(saved_at)),
            ("Never saved".to_owned(), None),
        ]),
    };

    let noted = serde_json::to_string(&before).unwrap();

    assert_eq!(
        serde_json::from_str::<WorldsBefore>(&noted).unwrap(),
        before
    );
}

#[test]
fn a_world_saved_before_1970_does_not_keep_the_others_from_being_noted() {
    let long_ago = UNIX_EPOCH - std::time::Duration::from_secs(60);
    let home = ("Home".to_owned(), Some(UNIX_EPOCH));
    let before = WorldsBefore {
        saved: HashMap::from([home.clone(), ("Odd".to_owned(), Some(long_ago))]),
    };

    let noted = serde_json::to_string(&before).unwrap();

    let back: WorldsBefore = serde_json::from_str(&noted).unwrap();
    assert_eq!(back.saved, HashMap::from([home]));
    assert!(back.was_played("Odd", Some(long_ago)));
}

#[tokio::test]
async fn the_worlds_the_game_saved_are_backed_up_and_only_the_last_few_automatic_ones_stay() {
    let dir = Scratch::new("auto-backups");
    let instance = instance_in(&dir).await;
    let played = world(&instance, "New World", "Base");
    let untouched = world(&instance, "Other", "Other world");
    let saves = Saves::new(remove);
    let level = played.join(files::LEVEL_DAT);
    let saved_at = |seconds: u64| {
        fs::File::options()
            .write(true)
            .open(&level)
            .unwrap()
            .set_modified(UNIX_EPOCH + std::time::Duration::from_secs(seconds))
            .unwrap();
    };
    saved_at(1_000);
    let manual = saves.back_up(&instance, "New World", idle).await.unwrap();
    assert!(!manual.automatic);

    let before = saves.worlds_before(&instance).await;
    let nothing = saves
        .back_up_played(&instance, before.clone(), Some(2), |_| {
            panic!("nothing to back up")
        })
        .await
        .unwrap();
    assert!(nothing.backups.is_empty() && nothing.removed.is_empty());
    assert!(nothing.failed.is_empty() && nothing.problem.is_none());

    let mut told = Vec::new();
    for round in 1..=3u64 {
        saved_at(1_000 + round);
        let (sender, receiver) = std::sync::mpsc::channel();
        let made = saves
            .back_up_played(&instance, before.clone(), Some(2), move |count| {
                sender.send(count).unwrap()
            })
            .await
            .unwrap();
        told.push(receiver.recv().unwrap());
        assert_eq!(made.backups.len(), 1, "round {round}");
        let backup = &made.backups[0];
        assert!(backup.automatic);
        assert!(
            backup.file.contains("_New World") && backup.file.ends_with(".auto.zip"),
            "{}",
            backup.file
        );
        assert_eq!(backup.folder.as_deref(), Some("New World"));
        assert_eq!(made.removed.len(), usize::from(round == 3));
        assert!(made.problem.is_none());
        assert!(!saves.is_changing(&instance.id));
    }
    assert_eq!(told, [1, 1, 1]);

    let listed = saves.backups(&instance).await.unwrap();
    let automatic: Vec<&Backup> = listed.iter().filter(|backup| backup.automatic).collect();
    assert_eq!(automatic.len(), 2, "{listed:?}");
    assert!(listed.iter().any(|backup| backup.file == manual.file));
    assert!(listed
        .iter()
        .all(|backup| backup.folder.as_deref() == Some("New World")));
    assert_eq!(listed.len(), 3);

    saved_at(1_010);
    let unpruned = saves
        .back_up_played(&instance, before.clone(), None, |_| {})
        .await
        .unwrap();
    assert_eq!(unpruned.backups.len(), 1);
    assert!(unpruned.removed.is_empty());
    assert_eq!(saves.backups(&instance).await.unwrap().len(), 4);

    fs::write(untouched.join("region").join("r.0.0.mca"), b"new chunk").unwrap();
    fs::remove_dir_all(&played).unwrap();
    let new = world(&instance, "Fresh", "Fresh world");
    let _ = new;
    let made = saves
        .back_up_played(&instance, before, Some(2), |_| {})
        .await
        .unwrap();
    let folders: Vec<Option<&str>> = made
        .backups
        .iter()
        .map(|backup| backup.folder.as_deref())
        .collect();
    assert_eq!(folders, [Some("Fresh")], "{made:?}");

    let held = saves.change(&instance, idle).unwrap();
    let busy = saves
        .back_up_played(&instance, WorldsBefore::default(), Some(2), |_| {})
        .await
        .unwrap_err();
    assert_eq!(busy.kind(), SavesFailureKind::Busy);
    drop(held);
}

#[tokio::test]
async fn a_size_is_measured_again_once_the_game_saved_the_world() {
    let dir = Scratch::new("sizes");
    let instance = instance_in(&dir).await;
    let base = world(&instance, "New World", "Base");
    let saves = Saves::new(remove);
    let level = base.join(files::LEVEL_DAT);
    let saved_at = |seconds: u64| {
        fs::File::options()
            .write(true)
            .open(&level)
            .unwrap()
            .set_modified(UNIX_EPOCH + std::time::Duration::from_secs(seconds))
            .unwrap();
    };
    saved_at(1_000);

    let first = saves.sizes(&instance).await.unwrap()["New World"];
    fs::write(base.join("region").join("r.1.0.mca"), vec![1u8; 8192]).unwrap();
    saved_at(1_000);
    assert_eq!(saves.sizes(&instance).await.unwrap()["New World"], first);
    saved_at(2_000);
    assert_eq!(
        saves.sizes(&instance).await.unwrap()["New World"],
        first + 8192
    );
}

#[tokio::test]
async fn a_backup_is_read_again_once_its_zip_changed() {
    let dir = Scratch::new("known-backups");
    let instance = instance_in(&dir).await;
    world(&instance, "New World", "Base");
    world(&instance, "Other", "Other world");
    let saves = Saves::new(remove);
    let backup = saves.back_up(&instance, "New World", idle).await.unwrap();
    assert_eq!(
        saves.backups(&instance).await.unwrap()[0].name.as_deref(),
        Some("Base")
    );

    let path = Saves::backups_folder(&instance).join(&backup.file);
    files::zip_world(&Saves::folder(&instance).join("Other"), "Other", &path).unwrap();
    let listed = saves.backups(&instance).await.unwrap();
    assert_eq!(listed[0].name.as_deref(), Some("Other world"));
    assert_eq!(listed[0].folder.as_deref(), Some("Other"));
}

#[test]
fn a_world_serialises_for_the_window() {
    let world = World {
        folder: "New World".to_owned(),
        name: "Base".to_owned(),
        last_played_ms: Some(5),
        mode: Some(GameMode::Survival),
        hardcore: true,
        cheats: false,
        version: Some("1.21.1".to_owned()),
        played_seconds: None,
        seed: Some("-4172144997902289642".to_owned()),
        icon_at: Some(9),
        in_game: false,
        damaged: false,
    };
    assert_eq!(
        serde_json::to_value(world).unwrap(),
        serde_json::json!({
            "folder": "New World",
            "name": "Base",
            "lastPlayedMs": 5,
            "mode": "survival",
            "hardcore": true,
            "cheats": false,
            "version": "1.21.1",
            "playedSeconds": null,
            "seed": "-4172144997902289642",
            "iconAt": 9,
            "inGame": false,
            "damaged": false
        })
    );
    let how: Restore = serde_json::from_value(serde_json::json!("replace")).unwrap();
    assert_eq!(how, Restore::Replace);
}
