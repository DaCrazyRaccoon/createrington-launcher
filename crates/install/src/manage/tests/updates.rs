use super::*;

#[tokio::test]
async fn a_site_that_does_not_answer_the_update_check_marks_the_answer_stale_instead_of_failing() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("manage-updates-site-down").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let down = FakeContent::new(ProjectSource::Curseforge).down();

    let updates = installer
        .manage()
        .content_updates(&down, false, ReleaseLevel::Release)
        .await
        .unwrap();
    assert!(updates.updates.is_empty());
    assert!(
        updates.stale,
        "the files were asked about and nobody answered"
    );
    assert_eq!(down.asked(), ["newest 4"]);

    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .file(
            &site,
            "1011",
            "7000",
            "create-7.jar",
            Some(b"create seven"),
            &[],
        );
    let updates = installer
        .manage()
        .content_updates(&curseforge, false, ReleaseLevel::Release)
        .await
        .unwrap();
    assert!(
        updates
            .updates
            .iter()
            .any(|update| update.path == "mods/create.jar" && update.newest.file_id == "7000"),
        "a failed answer is not cached, the next check asks again"
    );
    assert!(!updates.stale);
    assert_eq!(
        curseforge.asked(),
        ["newest 4"],
        "every file is asked about again, none was left in the cache"
    );
}

#[tokio::test]
async fn two_installed_files_of_one_project_each_get_their_own_answer() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("manage-updates-twice").await;
    let files = [
        MODS[0],
        Listed::new(61, "create-addon.jar", b"create addon"),
        MODS[1],
        MODS[2],
        MODS[3],
    ];
    let mut source = pack_of(&site, &files, "1.3.3");
    for file in &mut source.files {
        if file.file_id == 61 {
            file.project_id = 1011;
            if let Some(project) = &mut file.project {
                project.id = "1011".into();
            }
        }
    }
    installer.modpack().install(&source).await.unwrap();
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .file(
            &site,
            "1011",
            "7000",
            "create-7.jar",
            Some(b"create seven"),
            &[],
        );

    let updates = installer
        .manage()
        .content_updates(&curseforge, false, ReleaseLevel::Release)
        .await
        .unwrap();

    let mut offered: Vec<(String, String, String)> = updates
        .updates
        .iter()
        .map(|update| {
            (
                update.path.clone(),
                update.newest.installed_id.clone(),
                update.newest.file_id.clone(),
            )
        })
        .collect();
    offered.sort();
    assert_eq!(
        offered,
        [
            (
                "mods/create-addon.jar".to_owned(),
                "61".to_owned(),
                "7000".to_owned()
            ),
            (
                "mods/create.jar".to_owned(),
                "11".to_owned(),
                "7000".to_owned()
            ),
        ]
    );
    assert_eq!(
        curseforge.asked(),
        ["newest 5"],
        "every pack row is asked about once"
    );
    let again = installer
        .manage()
        .content_updates(&curseforge, false, ReleaseLevel::Release)
        .await
        .unwrap();
    assert_eq!(again.updates.len(), 2);
    assert_eq!(curseforge.asked().len(), 1);
}

#[tokio::test]
async fn the_updates_of_both_sites_come_together_each_with_its_site() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("manage-updates-both").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .file(
            &site,
            "1011",
            "7000",
            "create-7.jar",
            Some(b"create seven"),
            &[],
        );
    let modrinth = FakeContent::new(ProjectSource::Modrinth);

    let rows = installer
        .manage()
        .content_updates_of_both(&curseforge, &modrinth, false, ReleaseLevel::Release)
        .await
        .unwrap();
    let offered: Vec<(&ProjectSource, &str, &str)> = rows
        .updates
        .iter()
        .map(|row| {
            (
                &row.source,
                row.update.path.as_str(),
                row.update.newest.file_id.as_str(),
            )
        })
        .collect();
    assert_eq!(
        offered,
        [(&ProjectSource::Curseforge, "mods/create.jar", "7000")]
    );
    assert!(!rows.stale);
    let row = serde_json::to_value(&rows.updates[0]).unwrap();
    assert_eq!(row["source"], "curseforge");
    assert_eq!(row["path"], "mods/create.jar");
    assert_eq!(row["fileId"], "7000");

    let down = FakeContent::new(ProjectSource::Curseforge).down();
    let rows = installer
        .manage()
        .content_updates_of_both(&modrinth, &down, false, ReleaseLevel::Beta)
        .await
        .unwrap();
    assert!(
        rows.stale,
        "one site that does not answer makes the whole answer stale"
    );
    assert!(rows.updates.is_empty());
}

struct PackUpdate {
    installer: Installer,
    site: Site,
    source: crate::pack::tests::FakeSource,
    instance: PathBuf,
    mods: PathBuf,
    curseforge: FakeContent,
    _root: launcher_testing::Scratch,
}

async fn create_seven_for_a_pack(test: &str) -> PackUpdate {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer(test).await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .file(
            &site,
            "1011",
            "7000",
            "create-7.jar",
            Some(b"create seven"),
            &[],
        );
    PackUpdate {
        installer,
        site,
        source,
        instance,
        mods,
        curseforge,
        _root: root,
    }
}

async fn replace_create_while_it_is_switched_off(installer: &Installer, curseforge: &FakeContent) {
    installer
        .manage()
        .content_switch("mods/create.jar", false)
        .await
        .unwrap();
    installer
        .adding()
        .content_install(curseforge, "7000", None, &[])
        .await
        .unwrap();
}

async fn replace_create_and_switch_it_on(
    installer: &Installer,
    curseforge: &FakeContent,
    source: &crate::pack::tests::FakeSource,
) {
    replace_create_while_it_is_switched_off(installer, curseforge).await;
    installer
        .manage()
        .content_switch("mods/create-7.jar.disabled", true)
        .await
        .unwrap();
    installer.modpack().install(source).await.unwrap();
}

#[tokio::test]
async fn a_newer_file_of_a_pack_project_takes_the_place_of_the_packs_file_as_a_choice() {
    let PackUpdate {
        installer,
        site: _site,
        instance,
        mods,
        curseforge,
        _root,
        ..
    } = create_seven_for_a_pack("manage-pack-update").await;

    let plan = installer
        .adding()
        .content_plan(&curseforge, "7000", None)
        .await
        .unwrap();
    assert_eq!(plan.replaces.as_deref(), Some("mods/create.jar"));
    installer
        .manage()
        .content_switch("mods/create.jar", false)
        .await
        .unwrap();
    let plan = installer
        .adding()
        .content_plan(&curseforge, "7000", None)
        .await
        .unwrap();
    assert_eq!(plan.replaces.as_deref(), Some("mods/create.jar.disabled"));
    let installed = installer
        .adding()
        .content_install(&curseforge, "7000", None, &[])
        .await
        .unwrap();

    assert_eq!(installed.installed, ["mods/create-7.jar.disabled"]);
    assert_eq!(
        names(&mods),
        ["create-7.jar.disabled", "optional.jar.disabled"]
    );
    let record = pack::record(&instance).await.unwrap().unwrap();
    let create = record
        .files
        .iter()
        .find(|file| file.file_id == Some(11))
        .unwrap();
    assert_eq!(create.file.path, "mods/create-7.jar.disabled");
    assert_eq!(create.file.size, 12);
    let added = added_record(&instance).await;
    assert!(added.files.is_empty());
    let choice = added
        .choice_for(Some(&ProjectKey::curseforge(1011)), 11)
        .unwrap();
    assert_eq!(choice.enabled, Some(false));
    let replacement = choice.replaced_by.as_ref().unwrap();
    assert_eq!(replacement.file_id, "7000");
    assert_eq!(replacement.pack_file_id, 11);
    let listed = paths_and_origins(&installer).await;
    assert!(listed.contains(&(
        "mods/create-7.jar.disabled".into(),
        false,
        "pack replaced by 7000".into()
    )));
}

#[tokio::test]
async fn a_choice_and_its_switch_are_kept_by_the_installs_that_follow() {
    let PackUpdate {
        installer,
        site,
        source,
        instance,
        mods,
        curseforge,
        _root,
        ..
    } = create_seven_for_a_pack("manage-pack-update-kept").await;
    replace_create_while_it_is_switched_off(&installer, &curseforge).await;
    let record = pack::record(&instance).await.unwrap().unwrap();

    let before = site.targets().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(
        names(&mods),
        ["create-7.jar.disabled", "optional.jar.disabled"]
    );
    assert_eq!(pack::record(&instance).await.unwrap().unwrap(), record);
    let downloaded = site.targets()[before..]
        .iter()
        .filter(|path| path.starts_with("/files/"))
        .count();
    assert_eq!(downloaded, 0);

    installer
        .manage()
        .content_switch("mods/create-7.jar.disabled", true)
        .await
        .unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(names(&mods), ["create-7.jar", "optional.jar.disabled"]);
}

#[tokio::test]
async fn the_check_for_updates_finds_a_file_newer_than_a_choice_and_keeps_its_answer() {
    let PackUpdate {
        installer,
        site,
        source,
        curseforge,
        _root,
        ..
    } = create_seven_for_a_pack("manage-pack-update-check").await;
    replace_create_and_switch_it_on(&installer, &curseforge, &source).await;

    let newer_still = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .project("1012", "optional", ContentKind::Mod)
        .file(
            &site,
            "1011",
            "7500",
            "create-7.5.jar",
            Some(b"create seven five"),
            &[],
        )
        .file(
            &site,
            "1012",
            "12",
            "optional.jar",
            Some(b"optional mod"),
            &[],
        );
    let updates = installer
        .manage()
        .content_updates(&newer_still, false, ReleaseLevel::Release)
        .await
        .unwrap();
    assert!(!updates.stale);
    assert_eq!(updates.updates.len(), 1);
    assert_eq!(updates.updates[0].path, "mods/create-7.jar");
    assert_eq!(updates.updates[0].newest.file_id, "7500");
    assert_eq!(newer_still.asked(), ["newest 4"]);
    let again = installer
        .manage()
        .content_updates(&newer_still, false, ReleaseLevel::Release)
        .await
        .unwrap();
    assert_eq!(again, updates);
    assert_eq!(newer_still.asked().len(), 1);
    installer
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let aged = installer
        .manage()
        .content_updates(&newer_still, false, ReleaseLevel::Release)
        .await
        .unwrap();
    assert!(aged.stale);
    assert_eq!(aged.updates, updates.updates);
    assert_eq!(newer_still.asked().len(), 1);
    let refreshed = installer
        .manage()
        .content_updates(&newer_still, true, ReleaseLevel::Release)
        .await
        .unwrap();
    assert!(!refreshed.stale);
    assert_eq!(newer_still.asked().len(), 2);
}

#[tokio::test]
async fn a_replacing_file_removed_by_hand_gives_way_to_the_packs_file_until_it_is_chosen_again() {
    let PackUpdate {
        installer,
        site: _site,
        source,
        instance,
        mods,
        curseforge,
        _root,
        ..
    } = create_seven_for_a_pack("manage-pack-update-removed").await;
    replace_create_and_switch_it_on(&installer, &curseforge, &source).await;

    std::fs::remove_file(mods.join("create-7.jar")).unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);
    let added = added_record(&instance).await;
    let choice = added
        .choice_for(Some(&ProjectKey::curseforge(1011)), 11)
        .unwrap();
    assert_eq!(choice.replaced_by, None);
    assert_eq!(choice.enabled, Some(true));

    installer
        .adding()
        .content_install(&curseforge, "7000", None, &[])
        .await
        .unwrap();
    assert_eq!(names(&mods), ["create-7.jar", "optional.jar.disabled"]);
}

#[tokio::test]
async fn a_downgrade_holds_until_a_release_ships_a_newer_file_which_replaces_it_and_says_so() {
    let PackUpdate {
        installer,
        site,
        source,
        instance,
        mods,
        curseforge,
        _root,
        ..
    } = create_seven_for_a_pack("manage-pack-update-downgrade").await;
    replace_create_and_switch_it_on(&installer, &curseforge, &source).await;

    let older = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .file(
            &site,
            "1011",
            "5",
            "create-5.jar",
            Some(b"create five"),
            &[],
        );
    installer
        .adding()
        .content_install(&older, "5", None, &[])
        .await
        .unwrap();
    assert_eq!(names(&mods), ["create-5.jar", "optional.jar.disabled"]);
    installer
        .manage()
        .content_switch("mods/optional.jar.disabled", true)
        .await
        .unwrap();
    let before = site.targets().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(
        names(&mods),
        ["create-5.jar", "optional.jar"],
        "a downgrade holds while the release still ships the file it replaced"
    );
    let downloaded = site.targets()[before..]
        .iter()
        .filter(|path| path.starts_with("/files/"))
        .count();
    assert_eq!(downloaded, 0);

    let release = [
        Listed::new(8000, "create-8.jar", b"create eight"),
        MODS[1],
        MODS[2],
        MODS[3],
    ];
    let mut release = pack_of(&site, &release, "1.3.4");
    for file in &mut release.files {
        if file.file_id == 8000 {
            file.project_id = 1011;
        }
    }
    let outcome = installer.modpack().install(&release).await.unwrap();
    assert_eq!(names(&mods), ["create-8.jar", "optional.jar"]);
    assert_eq!(
        outcome.replaced,
        [pack::Replaced {
            name: "Project create-8.jar".into(),
            path: "mods/create-5.jar".into(),
        }]
    );
    let added = added_record(&instance).await;
    let choice = added
        .choice_for(Some(&ProjectKey::curseforge(1011)), 8000)
        .unwrap();
    assert_eq!(choice.replaced_by, None);
}
