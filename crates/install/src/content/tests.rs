use launcher_testing::Scratch;
use serde_json::json;

use super::*;
use crate::{
    cache::{CachedInspection, ProjectCache},
    download::Downloader,
    identify::inspect_entries,
    inspect::FileInfo,
    pack::{
        self,
        tests::{publish_pack, MODS, OVERRIDES},
    },
    plan,
    progress::Progress,
    testing::{archive_of, Site},
};

const LOADER: &str = "neoforge-21.1.249";

fn modrinth(path: &str, contents: &[u8]) -> AddedFile {
    AddedFile {
        source: AddedSource::Modrinth {
            project_id: "AANobbMI".into(),
            version_id: "mc1.21.1-0.6.0".into(),
        },
        path: path.to_owned(),
        size: contents.len() as u64,
        sha1: Sha1::of(contents),
        added_at: 1_790_000_000,
        dependencies: Vec::new(),
    }
}

fn only_files(files: Vec<AddedFile>) -> Added {
    Added {
        files,
        choices: Vec::new(),
    }
}

fn curseforge(path: &str, contents: &[u8]) -> AddedFile {
    AddedFile {
        source: AddedSource::Curseforge {
            project_id: 238222,
            file_id: 5_900_000,
        },
        path: path.to_owned(),
        size: contents.len() as u64,
        sha1: Sha1::of(contents),
        added_at: 1_790_000_001,
        dependencies: Vec::new(),
    }
}

fn write(instance: &Path, path: &str, contents: &[u8]) {
    let target = instance.join(path);
    std::fs::create_dir_all(target.parent().unwrap()).unwrap();
    std::fs::write(target, contents).unwrap();
}

async fn install_pack(instance: &Path, site: &Site) -> PackRecord {
    let source = publish_pack(site, "1.21.1", LOADER, &MODS, OVERRIDES);
    let downloader = Downloader::for_tests();
    let progress = Progress::new();
    let plan = plan::plan_release(
        plan::Planning {
            instance,
            downloader: &downloader,
            cache: &pack::tests::cache(),
            progress: &Progress::new(),
            repair: false,
        },
        &source,
        &source.pack(),
        false,
    )
    .await
    .unwrap();
    progress.expect(plan.size());
    plan.install(&downloader, &progress, || Ok(()))
        .await
        .unwrap();
    pack::record(instance).await.unwrap().unwrap()
}

fn summary(entry: &ContentEntry) -> (String, bool, &'static str) {
    let origin = match entry.origin {
        ContentOrigin::Pack { .. } => "pack",
        ContentOrigin::Added { .. } => "added",
        ContentOrigin::ByHand => "by hand",
    };
    (entry.path.clone(), entry.enabled, origin)
}

#[tokio::test]
async fn a_file_is_read_once_and_then_believed_from_the_cache_until_it_changes() {
    let instance = Scratch::new("content-inspection-cache");
    let toml = |version: &str| {
        format!(
            "modLoader = \"javafml\"\nloaderVersion = \"[4,)\"\n[[mods]]\nmodId = \"create\"\ndisplayName = \"Create\"\nversion = \"{version}\"\n"
        )
    };
    let jar = archive_of(&[("META-INF/neoforge.mods.toml", toml("6.0.6").as_bytes())]);
    write(&instance, "mods/create.jar", &jar);
    write(&instance, "mods/broken.jar", b"not a zip");
    let cache = ProjectCache::in_memory().unwrap();
    let entries = || async { list(&instance, None, &Added::default()).await.unwrap() };
    let version_of = |read: &[(ContentEntry, FileInfo)], path: &str| {
        read.iter()
            .find(|(entry, _)| entry.path == path)
            .and_then(|(_, info)| info.version.clone())
    };
    let listed = || {
        ["mods/broken.jar", "mods/create.jar"]
            .map(String::from)
            .into()
    };

    let read = inspect_entries(&instance, entries().await, &cache).await;
    assert_eq!(read.len(), 2);
    assert_eq!(
        version_of(&read, "mods/create.jar").as_deref(),
        Some("6.0.6")
    );
    assert_eq!(version_of(&read, "mods/broken.jar"), None);

    let key = instance.to_string_lossy().into_owned();
    let on_disk = cache.lookup_inspections(&key).await;
    assert_eq!(on_disk.len(), 1, "what the file said is kept");
    assert_eq!(
        on_disk[0].path, "mods/create.jar",
        "a file that could not be read is not kept, so it is tried again"
    );
    let believed = CachedInspection {
        info: FileInfo {
            version: Some("from the cache".into()),
            ..on_disk[0].info.clone()
        },
        ..on_disk[0].clone()
    };
    cache
        .remember_inspections(&key, vec![believed.clone()], listed())
        .await;
    let again = inspect_entries(&instance, entries().await, &cache).await;
    assert_eq!(
        version_of(&again, "mods/create.jar").as_deref(),
        Some("from the cache"),
        "a file of the same size and time is not read again"
    );

    let changed = CachedInspection {
        size: believed.size + 1,
        ..believed
    };
    cache
        .remember_inspections(&key, vec![changed], listed())
        .await;
    let reread = inspect_entries(&instance, entries().await, &cache).await;
    assert_eq!(
        version_of(&reread, "mods/create.jar").as_deref(),
        Some("6.0.6"),
        "a file of another size is read again and replaces the row"
    );
    let kept = cache.lookup_inspections(&key).await;
    assert_eq!(kept.len(), 1);
    assert_eq!(kept[0].info.version.as_deref(), Some("6.0.6"));

    std::fs::remove_file(instance.join("mods/broken.jar")).unwrap();
    let ghost = CachedInspection {
        path: "mods/ghost.jar".into(),
        ..kept[0].clone()
    };
    cache
        .remember_inspections(&key, vec![ghost], listed())
        .await;
    let settled = inspect_entries(&instance, entries().await, &cache).await;
    assert_eq!(settled.len(), 1);
    assert_eq!(
        cache
            .lookup_inspections(&key)
            .await
            .iter()
            .map(|row| row.path.clone())
            .collect::<Vec<_>>(),
        ["mods/create.jar"],
        "a listing that read nothing still forgets a file that is gone"
    );
}

#[tokio::test]
async fn the_three_origins_are_told_apart_whatever_the_player_switched_since() {
    let instance = Scratch::new("content-origins");
    let site = Site::open().await;
    let record = install_pack(&instance, &site).await;
    let mods = instance.join("mods");
    std::fs::rename(
        mods.join("optional.jar.disabled"),
        mods.join("optional.jar"),
    )
    .unwrap();
    std::fs::rename(mods.join("create.jar"), mods.join("create.jar.disabled")).unwrap();
    write(&instance, "mods/sodium.jar", b"sodium");
    write(
        &instance,
        "resourcepacks/stay-true.zip.disabled",
        b"stay true",
    );
    let recorded = vec![
        modrinth("mods/sodium.jar", b"sodium"),
        curseforge("resourcepacks/stay-true.zip", b"stay true"),
    ];
    write_added(&instance, &only_files(recorded.clone()))
        .await
        .unwrap();
    write(&instance, "mods/Handmade.jar", b"by hand");
    write(&instance, "mods/old.jar.disabled", b"old");
    write(&instance, "mods/create.jar", b"create mod");
    write(
        &instance,
        "resourcepacks/faithful.zip.disabled",
        b"other textures",
    );
    write(&instance, "resourcepacks/unpacked/pack.mcmeta", b"{}");
    write(&instance, "resourcepacks/unpacked/assets/a.png", b"png");
    write(&instance, "mods/.connector/index", b"loader");
    write(&instance, "mods/readme.txt", b"not a mod");
    write(&instance, "shaderpacks/shader.zip.txt", b"shader settings");
    write(&instance, "shaderpacks/.hidden.zip", b"hidden");

    let added = added(&instance).await.unwrap();
    assert_eq!(added.files, recorded);
    let listed = list(&instance, Some(&record), &added).await.unwrap();

    let summaries: Vec<_> = listed.iter().map(summary).collect();
    let expected = [
        ("mods/create.jar", true, "pack"),
        ("mods/create.jar.disabled", false, "by hand"),
        ("mods/Handmade.jar", true, "by hand"),
        ("mods/old.jar.disabled", false, "by hand"),
        ("mods/optional.jar", true, "pack"),
        ("mods/sodium.jar", true, "added"),
        ("resourcepacks/faithful.zip", true, "pack"),
        ("resourcepacks/faithful.zip.disabled", false, "by hand"),
        ("resourcepacks/stay-true.zip.disabled", false, "added"),
        ("resourcepacks/unpacked", true, "by hand"),
        ("shaderpacks/shader.zip", true, "pack"),
    ];
    let expected: Vec<_> = expected
        .iter()
        .map(|(path, enabled, origin)| (path.to_string(), *enabled, *origin))
        .collect();
    assert_eq!(summaries, expected);

    let create = &listed[0];
    assert_eq!(create.folder, PackFolder::Mods);
    assert_eq!(create.kind, EntryKind::File);
    assert_eq!(create.name, "create.jar");
    assert_eq!(create.size, 10);
    assert_eq!(
        create.origin,
        ContentOrigin::Pack {
            file_id: Some(11),
            project_id: Some(1011),
            source: Some(PackFileSource::Curseforge),
            replaced_by: None,
            matched: None,
        }
    );
    assert_eq!(listed[1].name, "create.jar");
    assert_eq!(listed[4].name, "optional.jar");
    assert!(matches!(
        listed[4].origin,
        ContentOrigin::Pack {
            file_id: Some(12),
            ..
        }
    ));
    assert_eq!(
        listed[5].origin,
        ContentOrigin::Added {
            source: added.files[0].source.clone(),
            added_at: 1_790_000_000,
        }
    );
    assert_eq!(listed[7].size, 14);
    assert_eq!(listed[8].name, "stay-true.zip");
    assert_eq!(
        listed[8].origin,
        ContentOrigin::Added {
            source: added.files[1].source.clone(),
            added_at: 1_790_000_001,
        }
    );
    let unpacked = &listed[9];
    assert_eq!(unpacked.folder, PackFolder::Resourcepacks);
    assert_eq!(unpacked.kind, EntryKind::Folder);
    assert_eq!(unpacked.size, 2 + 3);
}

#[tokio::test]
async fn of_two_twins_the_one_that_matches_the_record_is_the_recorded_file() {
    let instance = Scratch::new("content-twins");
    let site = Site::open().await;
    let record = install_pack(&instance, &site).await;
    let mods = instance.join("mods");
    std::fs::rename(mods.join("create.jar"), mods.join("create.jar.disabled")).unwrap();
    write(
        &instance,
        "mods/create.jar",
        b"the player's build of create",
    );
    write(&instance, "shaderpacks/shader.zip.disabled", b"shadeX");
    write(
        &instance,
        "resourcepacks/faithful.zip.disabled",
        b"textures",
    );

    let listed = list(&instance, Some(&record), &Added::default())
        .await
        .unwrap();

    let summaries: Vec<_> = listed.iter().map(summary).collect();
    let expected = [
        ("mods/create.jar", true, "by hand"),
        ("mods/create.jar.disabled", false, "pack"),
        ("mods/optional.jar.disabled", false, "pack"),
        ("resourcepacks/faithful.zip", true, "pack"),
        ("resourcepacks/faithful.zip.disabled", false, "by hand"),
        ("shaderpacks/shader.zip", true, "pack"),
        ("shaderpacks/shader.zip.disabled", false, "by hand"),
    ];
    let expected: Vec<_> = expected
        .iter()
        .map(|(path, enabled, origin)| (path.to_string(), *enabled, *origin))
        .collect();
    assert_eq!(summaries, expected);
}

#[tokio::test]
async fn logo_is_served_only_from_a_content_folder_of_the_instance() {
    let instance = Scratch::new("content-logo");
    let png = b"\x89PNG\r\n\x1a\nfake";
    write(
        &instance,
        "mods/handmade.jar",
        &crate::testing::archive_of(&[("logo.png", png), ("readme.txt", b"text")]),
    );
    write(&instance, "resourcepacks/unpacked/pack.png", png);
    write(
        &instance,
        "config/secret.jar",
        &crate::testing::archive_of(&[("logo.png", png)]),
    );

    let served = logo(&instance, "mods/handmade.jar", "logo.png")
        .await
        .unwrap();
    assert_eq!(served, Some((png.to_vec(), "image/png")));
    let served = logo(&instance, "resourcepacks/unpacked", "pack.png")
        .await
        .unwrap();
    assert_eq!(served, Some((png.to_vec(), "image/png")));
    assert_eq!(
        logo(&instance, "mods/handmade.jar", "readme.txt")
            .await
            .unwrap(),
        None
    );
    assert_eq!(
        logo(&instance, "mods/handmade.jar", "missing.png")
            .await
            .unwrap(),
        None
    );
    for (path, entry) in [
        ("config/secret.jar", "logo.png"),
        ("mods/../config/secret.jar", "logo.png"),
        ("mods/handmade.jar", "../pack.json"),
        ("mods", "logo.png"),
        ("mods/", "logo.png"),
        ("handmade.jar", "logo.png"),
        ("mods/sub/handmade.jar", "logo.png"),
        ("mods/handmade.jar:stream", "logo.png"),
        (r"mods\handmade.jar", "logo.png"),
        ("mods/handmade.jar", r"assets\logo.png"),
    ] {
        assert!(
            logo(&instance, path, entry).await.is_err(),
            "{path} {entry}"
        );
    }
    assert!(logo(&instance, "mods/gone.jar", "logo.png").await.is_err());
}

#[tokio::test]
async fn without_a_pack_and_a_record_everything_was_put_there_by_hand() {
    let instance = Scratch::new("content-by-hand");
    write(&instance, "mods/handmade.jar", b"by hand");

    let added = added(&instance).await.unwrap();
    let listed = list(&instance, None, &added).await.unwrap();

    assert_eq!(added, Added::default());
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].path, "mods/handmade.jar");
    assert_eq!(listed[0].origin, ContentOrigin::ByHand);
    assert!(list(&instance.join("missing"), None, &Added::default())
        .await
        .unwrap()
        .is_empty());
}

#[tokio::test]
async fn added_record_is_written_as_the_other_records_and_read_back() {
    let instance = Scratch::new("content-added-record");
    let files = vec![
        modrinth("mods/sodium.jar", b"sodium"),
        curseforge("shaderpacks/bsl.zip", b"bsl"),
    ];

    write_added(&instance, &only_files(files.clone()))
        .await
        .unwrap();

    let written: serde_json::Value =
        serde_json::from_slice(&std::fs::read(instance.join(ADDED_FILE)).unwrap()).unwrap();
    assert_eq!(
        written,
        json!({
            "format": 1,
            "files": [
                {"source": "modrinth", "projectId": "AANobbMI", "versionId": "mc1.21.1-0.6.0", "path": "mods/sodium.jar", "size": 6, "sha1": Sha1::of(b"sodium").to_string(), "addedAt": 1_790_000_000},
                {"source": "curseforge", "projectId": 238222, "fileId": 5_900_000, "path": "shaderpacks/bsl.zip", "size": 3, "sha1": Sha1::of(b"bsl").to_string(), "addedAt": 1_790_000_001}
            ]
        })
    );
    assert_eq!(added(&instance).await.unwrap().files, files);

    write_added(&instance, &Added::default()).await.unwrap();
    assert!(!instance.join(ADDED_FILE).exists());
}

#[tokio::test]
async fn added_file_that_is_not_one_name_in_a_content_folder_is_left_out_when_the_record_is_read() {
    let instance = Scratch::new("content-added-paths");
    let kept = vec![
        modrinth("mods/sodium.jar", b"sodium"),
        modrinth("mods/iris.jar.disabled", b"iris"),
        curseforge("resourcepacks/faithful.zip", b"faithful"),
        curseforge("shaderpacks/bsl.zip", b"bsl"),
    ];
    let mut written = kept.clone();
    for path in [
        "../outside.jar",
        "mods/../../outside.jar",
        "mods/../launcher.json",
        "mods/deeper/a.jar",
        "/outside.jar",
        "C:/outside.jar",
        "config/create.toml",
        "launcher.json",
        "mods",
        "mods/",
        "mods/a.jar.",
        "mods/a.jar::$DATA",
        "",
    ] {
        written.push(curseforge(path, b"forged"));
    }
    let choices = {
        let mut added = Added::default();
        added.choose(None, 11, |choice| choice.removed = true);
        added.choices
    };
    let record = Added {
        files: written,
        choices: choices.clone(),
    };
    write_added(&instance, &record).await.unwrap();

    let read = added(&instance).await.unwrap();

    assert_eq!(read.files, kept);
    assert_eq!(read.choices, choices);
}

#[tokio::test]
async fn choices_are_kept_per_project_or_per_file_and_an_empty_one_is_dropped() {
    let instance = Scratch::new("content-choices");
    let create = ProjectKey::curseforge(1011);
    let mut added = Added::default();
    added.choose(Some(create.clone()), 11, |choice| {
        choice.enabled = Some(false);
    });
    added.choose(None, 99, |choice| {
        choice.enabled = Some(true);
    });
    added.choose(Some(create.clone()), 11, |choice| {
        choice.replaced_by = Some(Replacement {
            file_id: "7000".into(),
            pack_file_id: 11,
            file_name: "create-7.jar".into(),
            size: 3,
            sha1: Sha1::of(b"new"),
            dependencies: Vec::new(),
            replaced_at: 5,
        });
    });
    added.choose(None, 77, |choice| choice.removed = true);
    write_added(&instance, &added).await.unwrap();

    let written: serde_json::Value =
        serde_json::from_slice(&std::fs::read(instance.join(ADDED_FILE)).unwrap()).unwrap();
    assert_eq!(
        written["choices"],
        json!([
            {"source": "curseforge", "projectId": "1011", "enabled": false, "replacedBy": {"fileId": "7000", "packFileId": 11, "fileName": "create-7.jar", "size": 3, "sha1": Sha1::of(b"new").to_string(), "replacedAt": 5}},
            {"fileId": 99, "enabled": true},
            {"fileId": 77, "removed": true}
        ])
    );
    let read = super::added(&instance).await.unwrap();
    assert_eq!(read, added);
    assert_eq!(
        read.choice_for(Some(&create), 5).unwrap().enabled,
        Some(false)
    );
    assert!(read.choice_for(None, 11).is_none());
    assert_eq!(read.choice_for(None, 99).unwrap().enabled, Some(true));

    added.choose(None, 99, |choice| choice.enabled = None);
    added.choose(None, 77, |choice| choice.removed = false);
    added.choose(Some(create), 11, |choice| {
        choice.enabled = None;
        choice.replaced_by = None;
    });
    assert!(added.choices.is_empty());
}

#[tokio::test]
async fn added_record_of_a_newer_launcher_is_refused() {
    let instance = Scratch::new("content-added-newer");
    std::fs::write(
        instance.join(ADDED_FILE),
        br#"{"format":2,"files":[],"groups":[]}"#,
    )
    .unwrap();

    let result = added(&instance).await;

    assert!(matches!(result, Err(InstallError::NewerLauncher)));
}

#[test]
fn an_entry_is_told_to_the_ui_with_its_origin_flat() {
    let entry = ContentEntry {
        folder: PackFolder::Mods,
        kind: EntryKind::File,
        name: "sodium.jar".into(),
        path: "mods/sodium.jar.disabled".into(),
        size: 6,
        enabled: false,
        origin: ContentOrigin::Added {
            source: AddedSource::Modrinth {
                project_id: "AANobbMI".into(),
                version_id: "mc1.21.1-0.6.0".into(),
            },
            added_at: 1_790_000_000,
        },
    };
    assert_eq!(
        serde_json::to_value(&entry).unwrap(),
        json!({
            "folder": "mods",
            "kind": "file",
            "name": "sodium.jar",
            "path": "mods/sodium.jar.disabled",
            "size": 6,
            "enabled": false,
            "origin": {"origin": "added", "source": "modrinth", "projectId": "AANobbMI", "versionId": "mc1.21.1-0.6.0", "addedAt": 1_790_000_000}
        })
    );

    let pack = ContentOrigin::Pack {
        file_id: Some(11),
        project_id: None,
        source: None,
        replaced_by: None,
        matched: None,
    };
    assert_eq!(
        serde_json::to_value(&pack).unwrap(),
        json!({"origin": "pack", "fileId": 11, "projectId": null, "source": null})
    );
    let listed = ContentOrigin::Pack {
        file_id: None,
        project_id: None,
        source: None,
        replaced_by: None,
        matched: None,
    };
    assert_eq!(
        serde_json::to_value(&listed).unwrap(),
        json!({"origin": "pack", "fileId": null, "projectId": null, "source": null})
    );
    let matched = ContentOrigin::Pack {
        file_id: None,
        project_id: None,
        source: None,
        replaced_by: None,
        matched: Some(Identified {
            source: ProjectSource::Modrinth,
            project_id: "AANobbMI".into(),
            file_id: "mc1.21.1-0.6.0".into(),
        }),
    };
    assert_eq!(
        serde_json::to_value(&matched).unwrap(),
        json!({
            "origin": "pack",
            "fileId": null,
            "projectId": null,
            "source": null,
            "matched": {"source": "modrinth", "projectId": "AANobbMI", "fileId": "mc1.21.1-0.6.0"}
        })
    );
    assert_eq!(
        serde_json::to_value(ContentOrigin::ByHand).unwrap(),
        json!({"origin": "by-hand"})
    );
}

#[test]
fn content_path_is_a_content_folder_and_one_plain_name_in_it() {
    let jar = ContentPath::parse("mods/create.jar").unwrap();
    assert_eq!((jar.folder, jar.name), (PackFolder::Mods, "create.jar"));
    assert!(jar.is_mod_jar());
    assert!(ContentPath::parse("mods/create.JAR.disabled")
        .unwrap()
        .is_mod_jar());
    let pack = ContentPath::parse("resourcepacks/faithful.zip").unwrap();
    assert_eq!(pack.folder, PackFolder::Resourcepacks);
    assert!(!pack.is_mod_jar());
    assert!(!ContentPath::parse("resourcepacks/a.jar")
        .unwrap()
        .is_mod_jar());
    assert!(!ContentPath::parse("mods/readme.txt").unwrap().is_mod_jar());
    assert_eq!(
        ContentPath::parse("shaderpacks/unpacked").map(|path| path.folder),
        Some(PackFolder::Shaderpacks)
    );

    for path in [
        "",
        "mods",
        "mods/",
        "create.jar",
        "config/create.toml",
        "Mods/create.jar",
        "mods/sub/create.jar",
        "mods/.",
        "mods/..",
        "mods/../pack.json",
        "mods//create.jar",
        "/mods/create.jar",
        r"mods\create.jar",
        r"mods/sub\create.jar",
        r"mods/..\pack.json",
        "mods/create.jar:stream",
        "mods/C:create.jar",
    ] {
        assert_eq!(ContentPath::parse(path), None, "{path}");
    }
    assert_eq!(ContentPath::named(PackFolder::Mods, "a/b.jar"), None);
    assert_eq!(ContentPath::named(PackFolder::Mods, "a:b.jar"), None);

    assert_eq!(folder_of("mods/create.jar"), Some(PackFolder::Mods));
    assert_eq!(
        folder_of("resourcepacks/unpacked/assets/a.png"),
        Some(PackFolder::Resourcepacks)
    );
    assert_eq!(folder_of("mods"), Some(PackFolder::Mods));
    assert_eq!(folder_of("config/mods/a.jar"), None);
    assert_eq!(folder_of("modsx/a.jar"), None);
    assert_eq!(folder_of(""), None);
}

#[test]
fn a_record_names_a_file_only_by_ids_its_site_can_have() {
    let curseforge = ProjectSource::Curseforge;
    assert_eq!(
        AddedSource::of(&curseforge, "1011", "7000"),
        Some(AddedSource::Curseforge {
            project_id: 1011,
            file_id: 7000,
        })
    );
    assert_eq!(AddedSource::of(&curseforge, "create", "7000"), None);
    assert_eq!(AddedSource::of(&curseforge, "1011", ""), None);
    assert_eq!(
        AddedSource::of(&ProjectSource::Modrinth, "AANobbMI", "mc1.21.1-0.6.0"),
        Some(AddedSource::Modrinth {
            project_id: "AANobbMI".into(),
            version_id: "mc1.21.1-0.6.0".into(),
        })
    );
    let other = ProjectSource::Other("gitea".into());
    assert_eq!(AddedSource::of(&other, "1", "2"), None);
}
