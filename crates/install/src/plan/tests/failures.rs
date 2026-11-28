use launcher_testing::Scratch;

use super::*;
use crate::error::InstallFailureKind;

#[tokio::test]
async fn file_outside_the_instance_is_refused_before_a_mod_is_downloaded() {
    let root = Scratch::new("pack-escape");
    let instance = root.join("instance");
    std::fs::create_dir(&instance).unwrap();
    let site = Site::open().await;

    for name in [
        "../evil.jar",
        "nested/evil.jar",
        "..",
        "",
        r"nested\evil.jar",
        "create.jar:evil.jar",
    ] {
        let files = [
            Listed::new(11, "create.jar", b"create mod"),
            Listed::new(31, name, b"evil"),
        ];
        let source = publish_pack(&site, "1.21.1", LOADER, &files, OVERRIDES);
        let result = install(&instance, &source, &Progress::new()).await;
        assert!(matches!(result, Err(InstallError::UnsafePath)), "{name}");
    }
    for path in ["../evil.txt", "config/../../evil.txt"] {
        let overrides: Overrides = match path {
            "../evil.txt" => &[("../evil.txt", b"evil")],
            _ => &[("config/../../evil.txt", b"evil")],
        };
        let source = publish_pack(&site, "1.21.1", LOADER, &MODS, overrides);
        let result = install(&instance, &source, &Progress::new()).await;
        assert!(matches!(result, Err(InstallError::UnsafePath)), "{path}");
    }

    assert_eq!(site.asked_for("/files/11"), 0);
    assert!(!root.join("evil.jar").exists());
    assert!(!root.join("evil.txt").exists());
    assert_eq!(names(&instance), ["pack.zip"]);
}

#[tokio::test]
async fn override_with_a_backslash_in_its_path_is_refused_on_every_system() {
    let root = Scratch::new("pack-backslash");
    let instance = root.join("instance");
    std::fs::create_dir(&instance).unwrap();
    let site = Site::open().await;

    let shipped: [Overrides; 3] = [
        &[("pack.json\\x", b"evil")],
        &[("config\\create.toml", b"evil")],
        &[("config/sub\\..\\..\\evil.txt", b"evil")],
    ];
    for overrides in shipped {
        let source = publish_pack(&site, "1.21.1", LOADER, &MODS, overrides);
        let result = install(&instance, &source, &Progress::new()).await;
        assert!(
            matches!(result, Err(InstallError::UnsafePath)),
            "{}: {result:?}",
            overrides[0].0
        );
    }

    assert_eq!(site.asked_for("/files/11"), 0);
    assert_eq!(names(&instance), ["pack.zip"]);
}

#[tokio::test]
async fn record_that_names_a_file_outside_the_instance_removes_nothing_there() {
    let root = Scratch::new("pack-record-escape");
    let instance = root.join("instance");
    std::fs::create_dir(&instance).unwrap();
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(root.join("outside.jar"), b"not the launcher's").unwrap();
    std::fs::write(instance.join("launcher.json"), b"{}").unwrap();

    let path = instance.join(RECORD_FILE);
    let mut tampered: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    tampered["files"][0]["path"] = json!("../outside.jar");
    tampered["files"][1]["path"] = json!("launcher.json");
    tampered["overrides"][0]["path"] = json!("../outside.jar");
    tampered["overrides"][1]["path"] = json!("launcher.json");
    std::fs::write(&path, serde_json::to_vec(&tampered).unwrap()).unwrap();

    let source = next(&site, &MODS, &[]);
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert!(root.join("outside.jar").is_file());
    assert!(instance.join("launcher.json").is_file());
    assert!(instance.join("options.txt").is_file());
    assert!(instance.join("servers.dat").is_file());
}

#[tokio::test]
async fn record_that_names_a_launcher_file_as_windows_opens_it_removes_nothing() {
    let instance = Scratch::new("pack-record-folded");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(instance.join("launcher.json"), b"the player's").unwrap();

    let path = instance.join(RECORD_FILE);
    let mut tampered: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
    tampered["overrides"][0]["path"] = json!("launcher.json.");
    tampered["overrides"][1]["path"] = json!("launcher.json ");
    std::fs::write(&path, serde_json::to_vec(&tampered).unwrap()).unwrap();

    let source = next(&site, &MODS, &[]);
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(
        std::fs::read(instance.join("launcher.json")).unwrap(),
        b"the player's"
    );
}

#[tokio::test]
async fn release_that_is_not_what_the_app_announced_is_refused() {
    let instance = Scratch::new("pack-mismatch");
    let site = Site::open().await;

    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    site.page("/pack/pack.zip", archive_of(&[(MANIFEST_ENTRY, b"{}")]));
    let tampered = install(&instance, &source, &Progress::new()).await;
    assert!(matches!(tampered, Err(InstallError::Downloads(names)) if names == [ZIP_FILE]));

    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    for (minecraft, loader) in [("1.21.4", LOADER), ("1.21.1", "neoforge-21.1.200")] {
        let zip = zip_of(&manifest_of(minecraft, loader, &MODS), OVERRIDES);
        publish_zip(&site, &source, &zip);
        let result = install(&instance, &source, &Progress::new()).await;
        assert!(
            matches!(result, Err(InstallError::Pack)),
            "{minecraft} {loader}"
        );
    }

    let mut source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    source.files.remove(0);
    let unplaced = install(&instance, &source, &Progress::new()).await;
    assert!(matches!(unplaced, Err(InstallError::Pack)));

    let mut source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    source.files[0].sha1 = "not a hash".into();
    let unhashed = install(&instance, &source, &Progress::new()).await;
    assert!(matches!(unhashed, Err(InstallError::Pack)));

    let mut source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    source.files.remove(1);
    install(&instance, &source, &Progress::new()).await.unwrap();
    assert!(!instance.join("mods/optional.jar.disabled").exists());
    assert_eq!(site.asked_for("/files/11"), 1);
}

#[tokio::test]
async fn override_under_a_name_windows_opens_another_file_for_is_refused_on_every_system() {
    let instance = Scratch::new("pack-folded-names");
    let site = Site::open().await;
    std::fs::write(instance.join("launcher.json"), b"the player's").unwrap();
    std::fs::write(instance.join("options.txt"), b"the player's").unwrap();

    let shipped: [Overrides; 9] = [
        &[("launcher.json.", b"planted")],
        &[("launcher.json ", b"planted")],
        &[("launcher.json. .", b"planted")],
        &[("launcher.json::$DATA", b"planted")],
        &[("import.json:notes", b"planted")],
        &[("options.txt.", b"planted")],
        &[("pack.new./mods/sneaked.jar", b"planted")],
        &[("config./create.toml", b"planted")],
        &[("config/create.toml ", b"planted")],
    ];
    for overrides in shipped {
        let source = publish_pack(&site, "1.21.1", LOADER, &MODS, overrides);
        let result = install(&instance, &source, &Progress::new()).await;
        assert!(
            matches!(result, Err(InstallError::UnsafePath)),
            "{:?}: {result:?}",
            overrides[0].0
        );
    }

    assert_eq!(site.asked_for("/files/11"), 0);
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("launcher.json"), b"the player's");
    assert_eq!(read("options.txt"), b"the player's");
    assert_eq!(
        names(&instance),
        ["launcher.json", "options.txt", "pack.zip"]
    );
}

#[tokio::test]
async fn players_file_the_pack_names_in_another_case_stays_the_players() {
    let instance = Scratch::new("pack-player-file-case");
    let site = Site::open().await;
    std::fs::write(instance.join("options.txt"), b"the player's").unwrap();
    let overrides: Overrides = &[
        ("config/create.toml", b"pack settings"),
        ("Options.txt", b"pack options"),
    ];

    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, overrides);
    install(&instance, &source, &Progress::new()).await.unwrap();
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("options.txt"), b"the player's");

    let source = next(&site, &MODS, &[("config/create.toml", b"pack settings")]);
    install(&instance, &source, &Progress::new()).await.unwrap();
    assert_eq!(read("options.txt"), b"the player's");
}

#[cfg(windows)]
#[tokio::test]
async fn override_under_a_short_name_of_a_launcher_file_is_refused_and_the_release_stays() {
    let instance = Scratch::new("pack-short-name");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(instance.join("launcher.json"), b"the player's").unwrap();
    if !instance.join("LAUNCH~1.JSO").exists() {
        eprintln!("this volume makes no short names, nothing to refuse");
        return;
    }

    let source = next(&site, &MODS, &[("LAUNCH~1.JSO", b"planted")]);
    let result = install(&instance, &source, &Progress::new()).await;

    assert!(
        matches!(result, Err(InstallError::UnsafePath)),
        "{result:?}"
    );
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("launcher.json"), b"the player's");
    let installed = record(&instance).await.unwrap().unwrap();
    assert_eq!(installed.version, "1.3.3");
    assert!(installed.is_intact(&instance).await.unwrap());

    let source = next(&site, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    assert_eq!(read("launcher.json"), b"the player's");
    assert_eq!(record(&instance).await.unwrap().unwrap().version, "1.3.4");
    assert!(is_nothing_under_way(&instance));
}

#[tokio::test]
async fn added_file_recorded_outside_the_instance_is_not_removed_when_the_pack_ships_its_project() {
    let root = Scratch::new("pack-added-escape");
    let instance = root.join("instance");
    std::fs::create_dir(&instance).unwrap();
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(root.join("outside.jar"), b"not the launcher's").unwrap();
    std::fs::write(root.join("outside.jar.disabled"), b"not the launcher's").unwrap();
    let forged = AddedFile {
        source: AddedSource::Curseforge {
            project_id: 1011,
            file_id: 999,
        },
        path: "../outside.jar".into(),
        size: 18,
        sha1: Sha1::of(b"not the launcher's"),
        added_at: 0,
        dependencies: Vec::new(),
    };
    let record = Added {
        files: vec![forged],
        choices: Vec::new(),
    };
    content::write_added(&instance, &record).await.unwrap();

    let source = next(&site, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert!(root.join("outside.jar").is_file());
    assert!(root.join("outside.jar.disabled").is_file());
    assert!(is_nothing_under_way(&instance));
}

#[tokio::test]
async fn override_that_cannot_be_a_file_of_its_own_is_refused_and_the_release_stays() {
    let instance = Scratch::new("pack-unplaceable");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();

    let shipped: [Overrides; 7] = [
        &[("nul", b"stray")],
        &[("config/nul", b"stray")],
        &[("config/create.toml::$DATA", b"stray")],
        &[("config/a.txt", b"one"), ("config/a.txt.", b"two")],
        &[("config/a.txt", b"one"), ("config//a.txt", b"two")],
        &[("config//a.txt", b"one"), ("config/a.txt", b"two")],
        &[("config//a.txt", b"one")],
    ];
    for overrides in shipped {
        let source = next(&site, &MODS, overrides);
        let result = install(&instance, &source, &Progress::new()).await;
        let last = overrides[overrides.len() - 1].0;
        assert!(
            matches!(result, Err(InstallError::UnsafePath)),
            "{last:?}: {result:?}"
        );
        let installed = record(&instance).await.unwrap();
        let installed = installed.unwrap_or_else(|| panic!("{last:?} took the record away"));
        assert_eq!(installed.version, "1.3.3");
        assert!(installed.is_intact(&instance).await.unwrap(), "{last:?}");
    }
    assert_eq!(site.asked_for("/files/11"), 1);
}

#[tokio::test]
async fn override_where_a_folder_keeps_the_players_files_is_refused_and_the_release_stays() {
    let instance = Scratch::new("pack-folder-in-the-way");
    let site = Site::open().await;
    let first: Overrides = &[("config/a/b.txt", b"in a folder")];
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, first);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::create_dir(instance.join("config/a/mine")).unwrap();
    std::fs::write(instance.join("config/a/mine/notes.txt"), b"the player's").unwrap();

    let source = next(&site, &MODS, &[("config/a", b"a file now")]);
    let result = install(&instance, &source, &Progress::new()).await;

    assert!(
        matches!(&result, Err(InstallError::FolderInTheWay(path)) if path == "config/a"),
        "{result:?}"
    );
    let error = result.unwrap_err();
    assert_eq!(error.kind(), InstallFailureKind::InTheWay);
    assert_eq!(
        error.to_string(),
        "The modpack puts a file at config/a, where this instance has a folder that still holds files. Move them out of that folder, then install again."
    );
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("config/a/mine/notes.txt"), b"the player's");
    assert_eq!(read("config/a/b.txt"), b"in a folder");
    let installed = record(&instance).await.unwrap().unwrap();
    assert_eq!(installed.version, "1.3.3");
    assert!(installed.is_intact(&instance).await.unwrap());

    std::fs::remove_dir_all(instance.join("config/a/mine")).unwrap();
    install(&instance, &source, &Progress::new()).await.unwrap();
    assert_eq!(read("config/a"), b"a file now");
    assert_eq!(record(&instance).await.unwrap().unwrap().version, "1.3.4");
    assert!(is_nothing_under_way(&instance));
}

#[tokio::test]
async fn override_below_a_file_of_the_player_is_refused_and_the_release_stays() {
    let instance = Scratch::new("pack-file-in-the-way");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();
    std::fs::write(instance.join("config/a"), b"the player's").unwrap();

    let source = next(&site, &MODS, &[("config/a/b/c.txt", b"deep")]);
    let result = install(&instance, &source, &Progress::new()).await;

    assert!(
        matches!(&result, Err(InstallError::FileInTheWay(path)) if path == "config/a"),
        "{result:?}"
    );
    assert_eq!(result.unwrap_err().kind(), InstallFailureKind::InTheWay);
    assert_eq!(
        std::fs::read(instance.join("config/a")).unwrap(),
        b"the player's"
    );
    let installed = record(&instance).await.unwrap().unwrap();
    assert_eq!(installed.version, "1.3.3");
    assert!(installed.is_intact(&instance).await.unwrap());
}
