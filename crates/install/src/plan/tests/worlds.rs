use launcher_testing::Scratch;

use super::{repair::repair, *};

const WITH_A_WORLD: Overrides = &[
    ("config/create.toml", b"pack settings"),
    ("saves/Starter/level.dat", b"pack level"),
    ("saves/Starter/region/r.0.0.mca", b"pack region"),
    ("saves/Starter/datapacks/starter.zip", b"pack datapack"),
    ("saves/readme.txt", b"pack readme"),
];

fn play(instance: &Path) {
    let write = |path: &str, contents: &[u8]| {
        std::fs::write(instance.join(path), contents).unwrap();
    };
    write("saves/Starter/level.dat", b"my level");
    write("saves/Starter/region/r.0.0.mca", b"my region");
    write("saves/Starter/region/r.0.1.mca", b"my new chunks");
    std::fs::remove_file(instance.join("saves/Starter/datapacks/starter.zip")).unwrap();
}

fn files_of(folder: &Path) -> Vec<(String, Vec<u8>)> {
    let mut files = Vec::new();
    let mut folders = vec![(folder.to_owned(), String::new())];
    while let Some((folder, prefix)) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap() {
            let entry = entry.unwrap();
            let path = format!("{prefix}{}", entry.file_name().to_string_lossy());
            if entry.file_type().unwrap().is_dir() {
                folders.push((entry.path(), format!("{path}/")));
            } else {
                files.push((path, std::fs::read(entry.path()).unwrap()));
            }
        }
    }
    files.sort();
    files
}

fn played() -> Vec<(String, Vec<u8>)> {
    vec![
        ("level.dat".into(), b"my level".to_vec()),
        ("region/r.0.0.mca".into(), b"my region".to_vec()),
        ("region/r.0.1.mca".into(), b"my new chunks".to_vec()),
    ]
}

#[tokio::test]
async fn repair_leaves_a_world_the_pack_shipped_as_the_player_has_it() {
    let instance = Scratch::new("pack-world-repair");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, WITH_A_WORLD);
    install(&instance, &source, &Progress::new()).await.unwrap();
    assert_eq!(
        std::fs::read(instance.join("saves/Starter/level.dat")).unwrap(),
        b"pack level"
    );
    play(&instance);
    std::fs::write(instance.join("config/create.toml"), b"my settings").unwrap();
    std::fs::write(instance.join("saves/readme.txt"), b"my readme").unwrap();

    repair(&instance, &source).await.unwrap();

    assert_eq!(files_of(&instance.join("saves/Starter")), played());
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("config/create.toml"), b"pack settings");
    assert_eq!(read("saves/readme.txt"), b"pack readme");
}

#[tokio::test]
async fn update_that_changes_a_shipped_world_leaves_the_players_as_it_is() {
    let instance = Scratch::new("pack-world-update");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, WITH_A_WORLD);
    install(&instance, &source, &Progress::new()).await.unwrap();
    play(&instance);

    let changed: Overrides = &[
        ("config/create.toml", b"new pack settings"),
        ("saves/Starter/level.dat", b"new pack level"),
        ("saves/Starter/region/r.0.0.mca", b"new pack region"),
        ("saves/Starter/region/r.1.0.mca", b"more pack region"),
        ("saves/Second/level.dat", b"second level"),
    ];
    let source = next(&site, &MODS, changed);
    let progress = Progress::new();
    install(&instance, &source, &progress).await.unwrap();

    assert_eq!(files_of(&instance.join("saves/Starter")), played());
    let read = |path: &str| std::fs::read(instance.join(path)).unwrap();
    assert_eq!(read("config/create.toml"), b"new pack settings");
    assert_eq!(read("saves/Second/level.dat"), b"second level");
    assert!(!instance.join("saves/readme.txt").exists());
    let snapshot = progress.snapshot();
    assert_eq!(snapshot.done, snapshot.total);
    assert!(is_nothing_under_way(&instance));
    let record = record(&instance).await.unwrap().unwrap();
    assert_eq!(
        record.shipped("saves/Starter/level.dat"),
        Some(Sha1::of(b"new pack level"))
    );
}

#[tokio::test]
async fn world_under_another_spelling_of_its_folder_is_left_as_the_player_has_it() {
    let instance = Scratch::new("pack-world-spelling");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, WITH_A_WORLD);
    install(&instance, &source, &Progress::new()).await.unwrap();
    play(&instance);

    let respelled: Overrides = &[
        ("SAVES/starter/level.dat", b"new pack level"),
        ("SAVES/starter/region/r.0.0.mca", b"new pack region"),
    ];
    let source = next(&site, &MODS, respelled);
    install(&instance, &source, &Progress::new()).await.unwrap();
    repair(&instance, &source).await.unwrap();

    assert_eq!(files_of(&instance.join("saves/Starter")), played());
}

#[tokio::test]
async fn world_the_player_deleted_comes_back_whole() {
    let instance = Scratch::new("pack-world-deleted");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, WITH_A_WORLD);
    install(&instance, &source, &Progress::new()).await.unwrap();
    let shipped = files_of(&instance.join("saves/Starter"));
    assert_eq!(shipped.len(), 3);
    play(&instance);
    std::fs::remove_dir_all(instance.join("saves/Starter")).unwrap();

    repair(&instance, &source).await.unwrap();

    assert_eq!(files_of(&instance.join("saves/Starter")), shipped);
    assert!(is_nothing_under_way(&instance));

    std::fs::remove_dir_all(instance.join("saves/Starter")).unwrap();
    let source = next(&site, &MODS, WITH_A_WORLD);
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(files_of(&instance.join("saves/Starter")), shipped);
}

#[tokio::test]
async fn interrupted_install_leaves_a_shipped_world_out_or_whole_and_the_next_one_finishes() {
    let instance = Scratch::new("pack-world-interrupted");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, WITH_A_WORLD);
    std::fs::create_dir_all(instance.join("mods/create.jar/in-the-way")).unwrap();

    let failed = install(&instance, &source, &Progress::new()).await;

    assert!(matches!(failed, Err(InstallError::Disk(_))), "{failed:?}");
    assert!(!instance.join("saves/Starter").exists());
    assert!(instance.join("pack.new/saves/Starter/level.dat").is_file());

    std::fs::remove_dir_all(instance.join("mods/create.jar")).unwrap();
    std::fs::create_dir_all(instance.join("config/create.toml/in-the-way")).unwrap();
    let failed = install(&instance, &source, &Progress::new()).await;

    assert!(matches!(failed, Err(InstallError::Disk(_))), "{failed:?}");
    assert_eq!(record(&instance).await.unwrap(), None);
    let whole = vec![
        (
            "datapacks/starter.zip".to_owned(),
            b"pack datapack".to_vec(),
        ),
        ("level.dat".to_owned(), b"pack level".to_vec()),
        ("region/r.0.0.mca".to_owned(), b"pack region".to_vec()),
    ];
    assert_eq!(files_of(&instance.join("saves/Starter")), whole);

    std::fs::remove_dir_all(instance.join("config/create.toml")).unwrap();
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(files_of(&instance.join("saves/Starter")), whole);
    assert_eq!(
        std::fs::read(instance.join("config/create.toml")).unwrap(),
        b"pack settings"
    );
    assert!(is_nothing_under_way(&instance));
}

#[tokio::test]
async fn world_that_comes_to_be_while_a_release_is_installed_stays_the_players() {
    let instance = Scratch::new("pack-world-meanwhile");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, WITH_A_WORLD);
    let downloader = Downloader::for_tests();
    let plan = plan_release(
        Planning {
            instance: &instance,
            downloader: &downloader,
            cache: &cache(),
            progress: &Progress::new(),
            repair: false,
        },
        &source,
        &source.pack(),
        false,
    )
    .await
    .unwrap();
    let before_swap = || {
        std::fs::create_dir_all(instance.join("saves/Starter")).unwrap();
        std::fs::write(instance.join("saves/Starter/level.dat"), b"my level").unwrap();
        Ok(())
    };

    plan.install(&downloader, &Progress::new(), before_swap)
        .await
        .unwrap();

    assert_eq!(
        files_of(&instance.join("saves/Starter")),
        [("level.dat".to_owned(), b"my level".to_vec())]
    );
    assert_eq!(
        std::fs::read(instance.join("saves/readme.txt")).unwrap(),
        b"pack readme"
    );
    assert!(is_nothing_under_way(&instance));
}

#[tokio::test]
async fn update_that_ships_a_world_no_longer_leaves_it_in_the_saves() {
    let instance = Scratch::new("pack-world-dropped");
    let site = Site::open().await;
    let source = publish_pack(&site, "1.21.1", LOADER, &MODS, WITH_A_WORLD);
    install(&instance, &source, &Progress::new()).await.unwrap();
    let shipped = files_of(&instance.join("saves/Starter"));

    let source = next(&site, &MODS, OVERRIDES);
    install(&instance, &source, &Progress::new()).await.unwrap();

    assert_eq!(files_of(&instance.join("saves/Starter")), shipped);
    assert!(!instance.join("saves/readme.txt").exists());
    let record = record(&instance).await.unwrap().unwrap();
    assert_eq!(record.shipped("saves/Starter/level.dat"), None);
}
