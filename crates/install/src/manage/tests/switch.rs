use super::*;

#[tokio::test]
async fn a_switched_pack_file_keeps_its_state_through_the_check_and_an_update_and_repair_resets_it()
{
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-switch").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");

    installer
        .manage()
        .content_switch("mods/create.jar", false)
        .await
        .unwrap();
    installer
        .manage()
        .content_switch("mods/optional.jar.disabled", true)
        .await
        .unwrap();

    assert_eq!(names(&mods), ["create.jar.disabled", "optional.jar"]);
    let added = added_record(&instance).await;
    assert_eq!(added.choices.len(), 2);
    let create = ProjectKey::curseforge(1011);
    assert_eq!(
        added.choice_for(Some(&create), 11).unwrap().enabled,
        Some(false)
    );
    let missing = installer
        .manage()
        .content_switch("mods/gone.jar", true)
        .await;
    assert!(matches!(missing, Err(InstallError::ContentMissing)));
    let outside = installer
        .manage()
        .content_switch("config/x.toml", false)
        .await;
    assert!(matches!(outside, Err(InstallError::ContentMissing)));
    installer
        .manage()
        .content_switch("mods/create.jar.disabled", false)
        .await
        .unwrap();
    assert_eq!(names(&mods), ["create.jar.disabled", "optional.jar"]);

    installer.modpack().install(&source).await.unwrap();
    assert_eq!(names(&mods), ["create.jar.disabled", "optional.jar"]);
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert!(record
        .files
        .iter()
        .any(|file| file.file_id == Some(11) && file.file.path == "mods/create.jar.disabled"));
    assert!(record
        .files
        .iter()
        .any(|file| file.file_id == Some(12) && file.file.path == "mods/optional.jar"));

    let newer = [
        Listed::new(21, "create-2.jar", b"create mod two"),
        MODS[1],
        MODS[2],
        MODS[3],
    ];
    let mut newer = pack_of(&site, &newer, "1.3.4");
    for file in &mut newer.files {
        if file.file_id == 21 {
            file.project_id = 1011;
            if let Some(project) = &mut file.project {
                project.id = "1011".into();
            }
        }
    }
    installer.modpack().install(&newer).await.unwrap();
    assert_eq!(names(&mods), ["create-2.jar.disabled", "optional.jar"]);
    assert_eq!(added_record(&instance).await.choices.len(), 2);

    installer.modpack().repair(&newer).await.unwrap();
    assert_eq!(names(&mods), ["create-2.jar", "optional.jar.disabled"]);
    assert_eq!(added_record(&instance).await, Added::default());
    assert!(!instance.join("added.json").exists());
}

#[tokio::test]
async fn a_deleted_pack_file_stays_deleted_through_the_check_and_an_update_and_repair_brings_it_back(
) {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-remove-pack").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1099", "addon", ContentKind::Mod)
        .file(&site, "1099", "9000", "addon.jar", Some(&jar("addon")), &[]);
    installer
        .adding()
        .content_install(&curseforge, "9000", None, &[])
        .await
        .unwrap();

    installer
        .manage()
        .content_remove(&[
            "mods/create.jar".to_owned(),
            "shaderpacks/shader.zip".to_owned(),
        ])
        .await
        .unwrap();
    assert_eq!(names(&mods), ["addon.jar", "optional.jar.disabled"]);
    assert!(!instance.join("shaderpacks/shader.zip").exists());
    let added = added_record(&instance).await;
    let create = ProjectKey::curseforge(1011);
    assert_eq!(added.choices.len(), 2);
    assert!(added.choice_for(Some(&create), 11).unwrap().removed);
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert!(record
        .files
        .iter()
        .all(|file| file.file_id != Some(11) && file.file_id != Some(14)));
    assert!(record.is_intact(&instance).await.unwrap());
    let listed = paths_and_origins(&installer).await;
    assert!(listed
        .iter()
        .all(|(path, _, _)| path != "mods/create.jar" && path != "shaderpacks/shader.zip"));

    std::fs::remove_file(instance.join("resourcepacks/faithful.zip")).unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert!(instance.join("resourcepacks/faithful.zip").exists());
    assert_eq!(names(&mods), ["addon.jar", "optional.jar.disabled"]);
    assert!(!instance.join("shaderpacks/shader.zip").exists());

    let newer = [
        Listed::new(21, "create-2.jar", b"create mod two"),
        MODS[1],
        MODS[2],
        MODS[3],
    ];
    let mut newer = pack_of(&site, &newer, "1.3.4");
    for file in &mut newer.files {
        if file.file_id == 21 {
            file.project_id = 1011;
            if let Some(project) = &mut file.project {
                project.id = "1011".into();
            }
        }
    }
    installer.modpack().install(&newer).await.unwrap();
    assert_eq!(names(&mods), ["addon.jar", "optional.jar.disabled"]);
    assert!(!instance.join("shaderpacks/shader.zip").exists());
    assert_eq!(added_record(&instance).await.choices.len(), 2);

    installer.modpack().repair(&newer).await.unwrap();
    assert_eq!(
        names(&mods),
        ["addon.jar", "create-2.jar", "optional.jar.disabled"]
    );
    assert!(instance.join("shaderpacks/shader.zip").exists());
    let added = added_record(&instance).await;
    assert!(added.choices.is_empty());
    assert_eq!(added.files.len(), 1);
}

#[tokio::test]
async fn the_jars_that_cannot_run_without_a_jar_are_named_before_it_is_deleted() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-remove-needed").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let mods = root.join("instances/dev/mods");
    let requiring_create = |mod_id: &str| {
        let toml = format!(
            "modLoader = \"javafml\"\nloaderVersion = \"[4,)\"\n[[mods]]\nmodId = \"{mod_id}\"\n[[dependencies.{mod_id}]]\nmodId = \"create\"\ntype = \"required\"\n"
        );
        archive_of(&[("META-INF/neoforge.mods.toml", toml.as_bytes())])
    };
    std::fs::write(mods.join("create.jar"), jar("create")).unwrap();
    std::fs::write(mods.join("gears.jar"), requiring_create("gears")).unwrap();
    std::fs::write(mods.join("spare.jar.disabled"), requiring_create("spare")).unwrap();
    std::fs::write(mods.join("alone.jar"), jar("alone")).unwrap();

    let of_pack = installer
        .manage()
        .content_remove_plan("mods/create.jar")
        .await
        .unwrap();
    assert_eq!(
        of_pack.needed_by,
        ["mods/gears.jar"],
        "a jar that is switched off needs nothing"
    );
    assert!(of_pack.only_needed.is_empty());
    for path in ["mods/gears.jar", "mods/alone.jar", "shaderpacks/shader.zip"] {
        assert_eq!(
            installer.manage().content_remove_plan(path).await.unwrap(),
            RemovePlan::default()
        );
    }

    installer
        .manage()
        .content_switch("mods/create.jar", false)
        .await
        .unwrap();
    assert_eq!(
        installer
            .manage()
            .content_remove_plan("mods/create.jar.disabled")
            .await
            .unwrap(),
        RemovePlan::default(),
        "nothing runs with a jar that is switched off, so deleting it takes nothing away"
    );
}

#[tokio::test]
async fn deleting_one_of_two_pack_files_of_a_project_leaves_the_other() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-remove-twin").await;
    let listed = [
        MODS[0],
        Listed::new(15, "create-extras.jar", b"create extras"),
        MODS[2],
        MODS[3],
    ];
    let mut source = pack_of(&site, &listed, "1.3.3");
    for file in &mut source.files {
        if file.file_id == 15 {
            file.project_id = 1011;
            if let Some(project) = &mut file.project {
                project.id = "1011".into();
            }
        }
    }
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    assert_eq!(names(&mods), ["create-extras.jar", "create.jar"]);

    installer
        .manage()
        .content_remove(&["mods/create.jar".to_owned()])
        .await
        .unwrap();
    let added = added_record(&instance).await;
    assert_eq!(added.choices.len(), 1);
    assert_eq!(added.choices[0].of, content::ChoiceOf::File { file_id: 11 });
    assert!(added.choices[0].removed);

    std::fs::remove_file(instance.join("resourcepacks/faithful.zip")).unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert!(instance.join("resourcepacks/faithful.zip").exists());
    assert_eq!(names(&mods), ["create-extras.jar"]);
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert!(record.files.iter().any(|file| file.file_id == Some(15)));
    assert!(record.files.iter().all(|file| file.file_id != Some(11)));
}

#[tokio::test]
async fn a_switch_finds_its_file_by_the_name_from_before_an_earlier_switch() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-switch-twice").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let mods = root.join("instances/dev/mods");

    installer
        .manage()
        .content_switch("mods/create.jar", false)
        .await
        .unwrap();
    assert_eq!(
        names(&mods),
        ["create.jar.disabled", "optional.jar.disabled"]
    );
    installer
        .manage()
        .content_switch("mods/create.jar", true)
        .await
        .unwrap();
    assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);
    installer
        .manage()
        .content_switch("mods/optional.jar", true)
        .await
        .unwrap();
    assert_eq!(names(&mods), ["create.jar", "optional.jar"]);
    installer
        .manage()
        .content_switch("mods/optional.jar.disabled", false)
        .await
        .unwrap();
    assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);

    let missing = installer
        .manage()
        .content_switch("mods/gone.jar", true)
        .await;
    assert!(matches!(missing, Err(InstallError::ContentMissing)));
}

#[tokio::test]
async fn a_jar_is_not_switched_on_while_a_switched_on_jar_carries_its_mod() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-switch-twin").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    std::fs::write(mods.join("lithium.jar"), jar("lithium")).unwrap();
    std::fs::write(mods.join("lithium-twin.jar.disabled"), jar("lithium")).unwrap();

    let refused = installer
        .manage()
        .content_switch("mods/lithium-twin.jar.disabled", true)
        .await;
    assert!(matches!(
        refused,
        Err(InstallError::ContentDuplicateMod { mod_id, path })
            if mod_id == "lithium" && path == "mods/lithium.jar"
    ));
    assert!(mods.join("lithium-twin.jar.disabled").exists());
    assert!(!mods.join("lithium-twin.jar").exists());
    assert!(mods.join("lithium.jar").exists());

    installer
        .manage()
        .content_switch("mods/lithium.jar", false)
        .await
        .unwrap();
    installer
        .manage()
        .content_switch("mods/lithium-twin.jar.disabled", true)
        .await
        .unwrap();
    assert!(mods.join("lithium-twin.jar").exists());
    assert!(mods.join("lithium.jar.disabled").exists());
    installer
        .manage()
        .content_switch("mods/lithium-twin.jar", false)
        .await
        .unwrap();
}
