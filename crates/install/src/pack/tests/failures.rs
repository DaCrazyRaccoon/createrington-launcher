use launcher_testing::Scratch;

use super::*;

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
