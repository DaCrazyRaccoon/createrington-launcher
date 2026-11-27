use super::*;

#[tokio::test]
async fn an_install_that_cannot_place_every_file_places_none_and_records_nothing() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-install-conflict").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    std::fs::write(instance.join("mods/lithium.jar"), b"dropped in by hand").unwrap();
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("sodium", "sodium", ContentKind::Mod)
        .project("lithium", "lithium", ContentKind::Mod)
        .file(
            &site,
            "sodium",
            "sodium-v1",
            "sodium.jar",
            Some(&jar("sodium")),
            &[("lithium", true)],
        )
        .file(
            &site,
            "lithium",
            "lithium-v1",
            "lithium.jar",
            Some(&jar("lithium")),
            &[],
        );

    let refused = installer
        .adding()
        .content_install(&modrinth, "sodium-v1", None, &["lithium".to_owned()])
        .await;

    assert!(matches!(refused, Err(InstallError::ContentConflict)));
    assert!(!instance.join("mods/sodium.jar").exists());
    assert!(!instance.join(CONTENT_STAGING_DIR).exists());
    assert!(!instance.join("added.json").exists());
    assert_eq!(
        std::fs::read(instance.join("mods/lithium.jar")).unwrap(),
        b"dropped in by hand"
    );
}

#[tokio::test]
async fn a_file_the_record_cannot_name_is_refused_before_it_is_downloaded() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-install-unnamed").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("2022", "jade", ContentKind::Mod)
        .file(&site, "2022", "newest", "jade.jar", Some(&jar("jade")), &[]);

    let refused = installer
        .adding()
        .content_install(&curseforge, "newest", None, &[])
        .await;

    assert!(matches!(
        refused,
        Err(InstallError::ContentNotFound(ProjectSource::Curseforge))
    ));
    assert_eq!(site.asked_for("/content/jade.jar"), 0);
    assert!(!instance.join("mods/jade.jar").exists());
    assert!(!instance.join(CONTENT_STAGING_DIR).exists());
    assert!(!instance.join("added.json").exists());
}

async fn placing_create_7(
    installer: &Installer,
    site: &Site,
    instance: &Path,
    staged: bool,
) -> (Placement, Added, PathBuf) {
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .file(
            site,
            "1011",
            "7000",
            "create-7.jar",
            Some(b"create seven"),
            &[],
        );
    let plan = installer
        .adding()
        .content_plan(&curseforge, "7000", None)
        .await
        .unwrap();
    let (record, added) = installer.manage().record_and_added().await.unwrap();
    let entries = installer
        .manage()
        .entries(record.as_ref(), &added)
        .await
        .unwrap();
    let replaced = entry_at(&entries, "mods/create.jar").cloned().unwrap();
    let sha1 = plan.file.sha1.parse().unwrap();
    let staging = instance.join(CONTENT_STAGING_DIR);
    std::fs::create_dir_all(&staging).unwrap();
    if staged {
        std::fs::write(staging.join("create-7.jar"), b"create seven").unwrap();
    }
    let placement = Placement {
        file: plan.file,
        folder: PackFolder::Mods,
        replaced: Some(replaced),
        path: "mods/create-7.jar".to_owned(),
        sha1,
        source: AddedSource::Curseforge {
            project_id: 1011,
            file_id: 7000,
        },
    };
    (placement, added, staging)
}

async fn create_in_record(instance: &Path) -> String {
    let record = pack::record(instance).await.unwrap().unwrap();
    record
        .files
        .iter()
        .find(|file| file.file_id == Some(11))
        .unwrap()
        .file
        .path
        .clone()
}

#[tokio::test]
async fn a_file_that_cannot_be_moved_in_leaves_the_one_it_replaces_and_its_record() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-place-fails").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    let before = std::fs::read(mods.join("create.jar")).unwrap();
    let (placement, mut added, staging) =
        placing_create_7(&installer, &site, &instance, false).await;

    let failed = installer
        .adding()
        .place(&staging, placement, 1, &mut added)
        .await;

    assert!(matches!(failed, Err(InstallError::Disk(_))));
    assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);
    assert_eq!(std::fs::read(mods.join("create.jar")).unwrap(), before);
    assert_eq!(added, Added::default());
    assert_eq!(create_in_record(&instance).await, "mods/create.jar");
}

#[tokio::test]
async fn a_file_whose_predecessor_cannot_be_removed_is_taken_back_out() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-place-remove-fails").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    std::fs::create_dir_all(mods.join("held.jar")).unwrap();
    std::fs::write(mods.join("held.jar/inside"), b"held").unwrap();
    let (mut placement, mut added, staging) =
        placing_create_7(&installer, &site, &instance, true).await;
    placement.replaced.as_mut().unwrap().path = "mods/held.jar".to_owned();

    let failed = installer
        .adding()
        .place(&staging, placement, 1, &mut added)
        .await;

    assert!(matches!(failed, Err(InstallError::Disk(_))));
    assert_eq!(
        names(&mods),
        ["create.jar", "held.jar", "optional.jar.disabled"]
    );
    assert_eq!(
        std::fs::read(mods.join("held.jar/inside")).unwrap(),
        b"held"
    );
    assert_eq!(added, Added::default());
    assert_eq!(create_in_record(&instance).await, "mods/create.jar");
}

#[tokio::test]
async fn a_pack_file_without_an_id_is_refused_before_the_disk_is_touched() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-place-pack-file").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    let (mut placement, mut added, staging) =
        placing_create_7(&installer, &site, &instance, true).await;
    placement.replaced.as_mut().unwrap().origin = ContentOrigin::Pack {
        file_id: None,
        project_id: None,
        source: None,
        replaced_by: None,
        matched: None,
    };

    let refused = installer
        .adding()
        .place(&staging, placement, 1, &mut added)
        .await;

    assert!(matches!(refused, Err(InstallError::PackFile(name)) if name == "create-7.jar"));
    assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);
    assert!(staging.join("create-7.jar").exists());
    assert_eq!(added, Added::default());
    assert_eq!(create_in_record(&instance).await, "mods/create.jar");
}
