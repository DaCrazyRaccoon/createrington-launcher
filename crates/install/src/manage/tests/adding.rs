use super::*;

struct Search {
    installer: Installer,
    modrinth: FakeContent,
    _site: Site,
    _root: launcher_testing::Scratch,
}

async fn mods_to_search(test: &str) -> Search {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer(test).await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("sodium", "sodium", ContentKind::Mod)
        .project("create-m", "create", ContentKind::Mod)
        .project("lithium", "lithium", ContentKind::Mod)
        .project("nofile", "nofile", ContentKind::Mod)
        .project("textures", "textures", ContentKind::Resourcepack)
        .project("prickle", "prickle", ContentKind::Mod)
        .project("iris", "iris", ContentKind::Mod)
        .file(
            &site,
            "sodium",
            "sodium-v2",
            "sodium-2.jar",
            Some(&jar("sodium")),
            &[("lithium", true), ("prickle", true), ("iris", false)],
        )
        .file(
            &site,
            "prickle",
            "prickle-v1",
            "prickle.jar",
            Some(&jar("prickle")),
            &[],
        )
        .file(
            &site,
            "iris",
            "iris-v1",
            "iris.jar",
            Some(&jar("iris")),
            &[],
        )
        .file(
            &site,
            "sodium",
            "sodium-v1",
            "sodium-1.jar",
            Some(&jar("sodium")),
            &[],
        )
        .file(
            &site,
            "lithium",
            "lithium-v1",
            "lithium.jar",
            Some(&jar("lithium")),
            &[],
        )
        .beta("prickle-v1");
    installer
        .adding()
        .content_install(&modrinth, "lithium-v1", &[])
        .await
        .unwrap();
    Search {
        installer,
        modrinth,
        _site: site,
        _root: root,
    }
}

#[tokio::test]
async fn a_search_marks_what_the_instance_holds() {
    let Search {
        installer,
        modrinth,
        _site,
        _root,
    } = mods_to_search("manage-search").await;

    let page = ContentPage { page: 0, limit: 20 };
    let mods = installer
        .manage()
        .content_search(
            &modrinth,
            ContentKind::Mod,
            "",
            ContentFilters::default(),
            page,
        )
        .await
        .unwrap();

    let marks: Vec<(String, Option<(String, bool)>)> = mods
        .projects
        .iter()
        .map(|hit| {
            (
                hit.hit.project.id.clone(),
                hit.installed
                    .as_ref()
                    .map(|installed| (installed.path.clone(), installed.custom)),
            )
        })
        .collect();
    assert_eq!(
        marks,
        [
            ("sodium".to_owned(), None),
            (
                "create-m".to_owned(),
                Some(("mods/create.jar".to_owned(), false))
            ),
            (
                "lithium".to_owned(),
                Some(("mods/lithium.jar".to_owned(), true))
            ),
            ("nofile".to_owned(), None),
            ("prickle".to_owned(), None),
            ("iris".to_owned(), None),
        ]
    );
    assert_eq!(mods.pagination.total, 6);
    assert_eq!(
        installer
            .manage()
            .content_count(&modrinth, ContentKind::Mod, "", ContentFilters::default())
            .await
            .unwrap(),
        6
    );
    assert_eq!(mods.target.minecraft_version.as_deref(), Some("1.21.1"));
    assert_eq!(mods.target.loader, Some(ContentLoader::Neoforge));
}

#[tokio::test]
async fn a_search_asks_the_site_for_its_kind_words_and_filters_and_for_the_loader_of_mods_only() {
    let Search {
        installer,
        modrinth,
        _site,
        _root,
    } = mods_to_search("manage-search-filters").await;
    let page = ContentPage { page: 0, limit: 20 };

    let packs = installer
        .manage()
        .content_search(
            &modrinth,
            ContentKind::Resourcepack,
            "faith",
            ContentFilters {
                categories: vec!["vanilla-like".into()],
                ..ContentFilters::default()
            },
            page,
        )
        .await
        .unwrap();
    assert_eq!(packs.projects.len(), 1);
    assert_eq!(packs.target.loader, None, "only a mod needs the loader");
    assert_eq!(
        modrinth.asked().last().unwrap(),
        "search \"faith\" resourcepack for Some(\"1.21.1\") None page 0 in [\"vanilla-like\"]"
    );
}

#[tokio::test]
async fn a_project_plans_its_newest_fitting_file() {
    let Search {
        installer,
        modrinth,
        _site,
        _root,
    } = mods_to_search("manage-plan-newest").await;

    let plan = installer
        .adding()
        .content_plan_newest(&modrinth, "sodium", ReleaseLevel::Release)
        .await
        .unwrap();
    assert_eq!(plan.file.id, "sodium-v2", "the newest file is planned");
    assert_eq!(plan.project.id, "sodium");
    let betas_only = installer
        .adding()
        .content_plan_newest(&modrinth, "prickle", ReleaseLevel::Release)
        .await
        .unwrap();
    assert_eq!(
        betas_only.file.id, "prickle-v1",
        "a project without a file at the level still installs its newest"
    );
    let unfit = installer
        .adding()
        .content_plan_newest(&modrinth, "nofile", ReleaseLevel::Release)
        .await;
    assert!(matches!(unfit, Err(InstallError::ContentUnfit(name)) if name == "Project nofile"));
    let missing = installer
        .adding()
        .content_plan_newest(&modrinth, "none", ReleaseLevel::Release)
        .await;
    assert!(matches!(
        missing,
        Err(InstallError::ContentNotFound(ProjectSource::Modrinth))
    ));
}

#[tokio::test]
async fn an_update_brings_the_required_dependency_that_is_missing() {
    let Search {
        installer,
        modrinth,
        _site,
        _root,
    } = mods_to_search("manage-update-dependency").await;

    let updated = installer
        .adding()
        .content_update(&modrinth, "sodium-v2")
        .await
        .unwrap();
    assert_eq!(
        updated.installed,
        ["mods/sodium-2.jar", "mods/prickle.jar"],
        "the required dependency that is missing comes along; the present one and the optional one do not"
    );
    assert!(updated.skipped.is_empty());
}

struct Adding {
    installer: Installer,
    modrinth: FakeContent,
    instance: PathBuf,
    _site: Site,
    _root: launcher_testing::Scratch,
}

async fn mods_to_add(test: &str) -> Adding {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer(test).await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("sodium", "sodium", ContentKind::Mod)
        .project("lithium", "lithium", ContentKind::Mod)
        .project("iris", "iris", ContentKind::Mod)
        .project("create-m", "create", ContentKind::Mod)
        .project("blocked", "blocked", ContentKind::Mod)
        .project("unfit", "unfit", ContentKind::Mod)
        .project("twin", "twin", ContentKind::Mod)
        .project(
            "pack-kind",
            "a-modpack",
            ContentKind::Other("modpack".into()),
        )
        .file(
            &site,
            "sodium",
            "sodium-v1",
            "sodium.jar",
            Some(&jar("sodium")),
            &[
                ("lithium", true),
                ("iris", false),
                ("create-m", true),
                ("blocked", true),
                ("unfit", true),
                ("nowhere", true),
            ],
        )
        .file(
            &site,
            "lithium",
            "lithium-v1",
            "lithium.jar",
            Some(&jar("lithium")),
            &[("iris", true)],
        )
        .file(
            &site,
            "iris",
            "iris-v1",
            "iris.jar",
            Some(&jar("iris")),
            &[],
        )
        .file(&site, "blocked", "blocked-v1", "blocked.jar", None, &[])
        .file(
            &site,
            "twin",
            "twin-v1",
            "twin.jar",
            Some(&jar("lithium")),
            &[],
        )
        .file(
            &site,
            "pack-kind",
            "pack-v1",
            "pack.mrpack",
            Some(b"zip"),
            &[],
        );
    Adding {
        installer,
        modrinth,
        instance,
        _site: site,
        _root: root,
    }
}

async fn sodium_with_lithium(
    installer: &Installer,
    modrinth: &FakeContent,
) -> crate::ContentInstalled {
    installer
        .adding()
        .content_install(modrinth, "sodium-v1", &["lithium".to_owned()])
        .await
        .unwrap()
}

#[tokio::test]
async fn a_plan_tells_what_is_present_what_installs_and_what_cannot() {
    let Adding {
        installer,
        modrinth,
        _site,
        _root,
        ..
    } = mods_to_add("manage-add-plan").await;

    let plan = installer
        .adding()
        .content_plan(&modrinth, "sodium-v1")
        .await
        .unwrap();

    assert_eq!(plan.folder, PackFolder::Mods);
    assert_eq!(plan.replaces, None);
    let states: Vec<(String, bool, String)> = plan
        .dependencies
        .iter()
        .map(|dependency| {
            let state = match &dependency.state {
                DependencyState::Install { file } => format!("install {}", file.id),
                DependencyState::Present { path } => format!("present {path}"),
                DependencyState::Manual { file_name, .. } => format!("manual {file_name}"),
                DependencyState::Unfit => "unfit".to_owned(),
            };
            (dependency.project_id.clone(), dependency.required, state)
        })
        .collect();
    let expected = [
        ("lithium", true, "install lithium-v1"),
        ("iris", false, "install iris-v1"),
        ("create-m", true, "present mods/create.jar"),
        ("blocked", true, "manual blocked.jar"),
        ("unfit", true, "unfit"),
        ("nowhere", true, "unfit"),
    ];
    let expected: Vec<(String, bool, String)> = expected
        .iter()
        .map(|(id, required, state)| (id.to_string(), *required, state.to_string()))
        .collect();
    assert_eq!(states, expected);
    assert!(plan.dependencies[2].project.is_some());
    assert!(plan.dependencies[5].project.is_none());
    let iris = &plan.dependencies[1];
    assert!(
        !iris.required,
        "iris is wanted by lithium, which brings it as optional for sodium"
    );
    let unfit = installer.adding().content_plan(&modrinth, "pack-v1").await;
    assert!(matches!(unfit, Err(InstallError::ContentUnfit(name)) if name == "Project a-modpack"));
    let missing = installer.adding().content_plan(&modrinth, "none").await;
    assert!(matches!(
        missing,
        Err(InstallError::ContentNotFound(ProjectSource::Modrinth))
    ));
}

#[tokio::test]
async fn an_install_brings_the_chosen_dependencies_and_their_records() {
    let Adding {
        installer,
        modrinth,
        instance,
        _site,
        _root,
    } = mods_to_add("manage-add").await;

    let installed = sodium_with_lithium(&installer, &modrinth).await;

    assert_eq!(installed.installed, ["mods/sodium.jar", "mods/lithium.jar"]);
    assert!(installed.skipped.is_empty());
    assert!(!instance.join(CONTENT_STAGING_DIR).exists());
    let downloaded: Vec<_> = installer
        .shared
        .history
        .entries()
        .await
        .unwrap()
        .into_iter()
        .filter(|entry| entry.item.kind == crate::history::DownloadKind::Mod)
        .map(|entry| (entry.item.name, entry.item.file, entry.item.action))
        .collect();
    assert_eq!(
        downloaded,
        [
            (
                "Project sodium".to_owned(),
                "sodium.jar".to_owned(),
                DownloadAction::Install
            ),
            (
                "Project lithium".to_owned(),
                "lithium.jar".to_owned(),
                DownloadAction::Install
            ),
        ]
    );
    let added = added_record(&instance).await;
    assert_eq!(added.files.len(), 2);
    assert_eq!(added.files[0].path, "mods/sodium.jar");
    assert_eq!(added.files[0].dependencies.len(), 6);
    assert_eq!(added.files[1].path, "mods/lithium.jar");
    assert_eq!(
        added.files[1].source,
        AddedSource::Modrinth {
            project_id: "lithium".into(),
            version_id: "lithium-v1".into()
        }
    );
    let listed = paths_and_origins(&installer).await;
    assert!(listed.contains(&("mods/sodium.jar".into(), true, "added".into())));
    assert!(listed.contains(&("mods/lithium.jar".into(), true, "added".into())));
    assert!(!listed.iter().any(|(path, _, _)| path == "mods/iris.jar"));
    let edges = installer
        .shared
        .cache
        .lookup_dependencies(ProjectSource::Modrinth, "sodium-v1")
        .await;
    assert_eq!(edges.len(), 6);
    let cached = installer
        .shared
        .cache
        .lookup(vec![ProjectKey {
            source: ProjectSource::Modrinth,
            id: "lithium".into(),
        }])
        .await;
    assert_eq!(cached.len(), 1);
}

#[tokio::test]
async fn a_plan_for_a_file_that_is_installed_says_what_it_replaces() {
    let Adding {
        installer,
        modrinth,
        _site,
        _root,
        ..
    } = mods_to_add("manage-add-again").await;
    sodium_with_lithium(&installer, &modrinth).await;

    let again = installer
        .adding()
        .content_plan(&modrinth, "sodium-v1")
        .await
        .unwrap();
    assert_eq!(again.replaces.as_deref(), Some("mods/sodium.jar"));
    assert!(matches!(
        &again.dependencies[0].state,
        DependencyState::Present { path } if path == "mods/lithium.jar"
    ));
}

#[tokio::test]
async fn a_file_the_instance_holds_under_another_name_is_left_out_and_is_no_download() {
    let Adding {
        installer,
        modrinth,
        instance,
        _site,
        _root,
    } = mods_to_add("manage-add-twin").await;
    sodium_with_lithium(&installer, &modrinth).await;

    let installed = installer
        .adding()
        .content_install(&modrinth, "twin-v1", &[])
        .await
        .unwrap();
    assert!(installed.installed.is_empty());
    assert_eq!(installed.skipped, ["twin.jar"]);
    assert!(!instance.join("mods/twin.jar").exists());
    assert_eq!(added_record(&instance).await.files.len(), 2);
    let downloaded = installer.shared.history.entries().await.unwrap();
    assert!(
        !downloaded.iter().any(|entry| entry.item.file == "twin.jar"),
        "a file that was left out is no download"
    );
}

#[tokio::test]
async fn a_file_nobody_serves_is_refused_with_its_name_and_page() {
    let Adding {
        installer,
        modrinth,
        _site,
        _root,
        ..
    } = mods_to_add("manage-add-blocked").await;

    let refused = installer
        .adding()
        .content_install(&modrinth, "blocked-v1", &[])
        .await;
    assert!(matches!(
        refused,
        Err(InstallError::ContentManual { name, page_url }) if name == "blocked.jar" && page_url.ends_with("/blocked-v1")
    ));
}

#[tokio::test]
async fn a_remove_plan_tells_what_needs_the_file_and_what_only_the_file_needed() {
    let Adding {
        installer,
        modrinth,
        instance,
        _site,
        _root,
    } = mods_to_add("manage-remove-plan").await;
    sodium_with_lithium(&installer, &modrinth).await;
    installer
        .adding()
        .content_install(&modrinth, "iris-v1", &[])
        .await
        .unwrap();
    let remove = installer
        .manage()
        .content_remove_plan("mods/lithium.jar")
        .await
        .unwrap();
    assert_eq!(remove.needed_by, ["mods/sodium.jar"]);
    assert_eq!(remove.only_needed, ["mods/iris.jar"]);
    let remove = installer
        .manage()
        .content_remove_plan("mods/sodium.jar")
        .await
        .unwrap();
    assert!(remove.needed_by.is_empty());
    assert_eq!(remove.only_needed, ["mods/lithium.jar"]);
    let remove = installer
        .manage()
        .content_remove_plan("mods/iris.jar")
        .await
        .unwrap();
    assert_eq!(
        remove.needed_by,
        ["mods/lithium.jar"],
        "sodium only works with iris, it does not need it"
    );
    assert!(remove.only_needed.is_empty());
    assert_eq!(
        installer
            .manage()
            .content_remove_plan("mods/create.jar")
            .await
            .unwrap(),
        RemovePlan::default()
    );
    let missing = installer
        .manage()
        .content_remove(&["mods/sodium.jar".to_owned(), "mods/gone.jar".to_owned()])
        .await;
    assert!(matches!(missing, Err(InstallError::ContentMissing)));
    assert!(instance.join("mods/sodium.jar").exists());
}

#[tokio::test]
async fn removing_the_last_added_file_removes_the_record_of_what_was_added() {
    let Adding {
        installer,
        modrinth,
        instance,
        _site,
        _root,
    } = mods_to_add("manage-remove-all").await;
    sodium_with_lithium(&installer, &modrinth).await;
    installer
        .adding()
        .content_install(&modrinth, "iris-v1", &[])
        .await
        .unwrap();

    installer
        .manage()
        .content_switch("mods/lithium.jar", false)
        .await
        .unwrap();
    installer
        .manage()
        .content_remove(&[
            "mods/sodium.jar".to_owned(),
            "mods/lithium.jar.disabled".to_owned(),
            "mods/iris.jar".to_owned(),
        ])
        .await
        .unwrap();
    assert!(!instance.join("mods/sodium.jar").exists());
    assert!(!instance.join("mods/lithium.jar.disabled").exists());
    assert!(!instance.join("added.json").exists());
}

#[tokio::test]
async fn dependencies_a_project_lists_next_to_itself_are_read_in_one_request() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("manage-add-listed").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1", "sodium", ContentKind::Mod)
        .project("2", "lithium", ContentKind::Mod)
        .project("3", "iris", ContentKind::Mod)
        .project("4", "architectury", ContentKind::Mod)
        .project("5", "unlisted", ContentKind::Mod)
        .project("6", "flywheel", ContentKind::Mod)
        .project("7", "jade", ContentKind::Mod)
        .project("1011", "create", ContentKind::Mod)
        .latest("2", "19", Some(ContentLoader::Neoforge))
        .latest("2", "20", Some(ContentLoader::Neoforge))
        .latest("3", "30", Some(ContentLoader::Neoforge))
        .latest("4", "40", Some(ContentLoader::Fabric))
        .latest("6", "60", Some(ContentLoader::Neoforge))
        .latest("7", "70", Some(ContentLoader::Neoforge))
        .latest("1011", "99", Some(ContentLoader::Neoforge))
        .file(
            &site,
            "1",
            "10",
            "sodium.jar",
            Some(&jar("sodium")),
            &[
                ("2", true),
                ("3", false),
                ("4", true),
                ("5", true),
                ("7", true),
                ("1011", true),
            ],
        )
        .file(
            &site,
            "2",
            "20",
            "lithium.jar",
            Some(&jar("lithium")),
            &[("3", true)],
        )
        .file(
            &site,
            "2",
            "19",
            "lithium-old.jar",
            Some(&jar("lithium-old")),
            &[],
        )
        .file(&site, "3", "30", "iris.jar", Some(&jar("iris")), &[])
        .file(
            &site,
            "4",
            "41",
            "architectury.jar",
            Some(&jar("architectury")),
            &[("6", true)],
        )
        .file(
            &site,
            "5",
            "50",
            "unlisted.jar",
            Some(&jar("unlisted")),
            &[],
        )
        .file(
            &site,
            "6",
            "60",
            "flywheel.jar",
            Some(&jar("flywheel")),
            &[],
        )
        .file(&site, "7", "71", "jade.jar", Some(&jar("jade")), &[]);

    let plan = installer
        .adding()
        .content_plan(&curseforge, "10")
        .await
        .unwrap();

    let planned = |project_id: &str| {
        plan.dependencies
            .iter()
            .find(|dependency| dependency.project_id == project_id)
            .and_then(|dependency| match &dependency.state {
                DependencyState::Install { file } => Some(file.id.clone()),
                _ => None,
            })
    };
    assert_eq!(
        planned("2").as_deref(),
        Some("20"),
        "the newest listed file is taken"
    );
    assert_eq!(planned("3").as_deref(), Some("30"));
    assert_eq!(
        planned("4").as_deref(),
        Some("41"),
        "a project listing nothing for the loader is asked for its files"
    );
    assert_eq!(planned("5").as_deref(), Some("50"));
    assert_eq!(planned("6").as_deref(), Some("60"));
    assert_eq!(
        planned("7").as_deref(),
        Some("71"),
        "a project whose listed file the batch does not return is asked for its files"
    );
    let present = plan
        .dependencies
        .iter()
        .find(|dependency| dependency.project_id == "1011")
        .map(|dependency| matches!(dependency.state, DependencyState::Present { .. }));
    assert_eq!(present, Some(true));
    assert_eq!(
        curseforge.asked(),
        [
            "file 10",
            r#"projects ["1"]"#,
            r#"projects ["2", "3", "4", "5", "7", "1011"]"#,
            r#"files by id ["20", "30", "70"]"#,
            "files 4",
            "files 5",
            "files 7",
            r#"projects ["6"]"#,
            r#"files by id ["60"]"#,
        ],
        "the listed files of a level are read at once, a present one never, the rest one project at a time"
    );
}

#[tokio::test]
async fn a_switched_off_jar_does_not_hide_a_chosen_dependency() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-add-off").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    std::fs::write(
        instance.join("mods/lithium-by-hand.jar.disabled"),
        jar("lithium"),
    )
    .unwrap();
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

    let plan = installer
        .adding()
        .content_plan(&modrinth, "sodium-v1")
        .await
        .unwrap();
    assert!(matches!(
        &plan.dependencies[0].state,
        DependencyState::Install { file } if file.id == "lithium-v1"
    ));

    let installed = installer
        .adding()
        .content_install(&modrinth, "sodium-v1", &["lithium".to_owned()])
        .await
        .unwrap();
    assert_eq!(installed.installed, ["mods/sodium.jar", "mods/lithium.jar"]);
    assert!(installed.skipped.is_empty());
    assert!(instance.join("mods/lithium.jar").exists());
    assert!(instance.join("mods/lithium-by-hand.jar.disabled").exists());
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

#[tokio::test]
async fn a_file_no_source_serves_is_looked_for_on_the_other_site_by_its_hash() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("manage-elsewhere").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("11", "culling", ContentKind::Mod)
        .project("12", "served", ContentKind::Mod)
        .file(&site, "11", "1101", "culling.jar", None, &[])
        .file(&site, "12", "1202", "served-2.jar", None, &[])
        .file(
            &site,
            "12",
            "1201",
            "served-1.jar",
            Some(&jar("served")),
            &[],
        );
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("culling-m", "culling", ContentKind::Mod)
        .file(
            &site,
            "culling-m",
            "culling-m-v1",
            "culling-m.jar",
            Some(b"unserved"),
            &[],
        );

    let mut blocked = installer
        .adding()
        .content_plan(&curseforge, "1101")
        .await
        .unwrap();
    assert_eq!(blocked.file.download.url, None);
    assert_eq!(blocked.elsewhere, None);

    let mut same_site = blocked.clone();
    same_site.look_elsewhere(&curseforge).await;
    assert_eq!(same_site.elsewhere, None);
    assert!(
        !curseforge
            .asked()
            .iter()
            .any(|asked| asked.starts_with("identify")),
        "a site is not asked about its own file"
    );

    let mut unanswered = blocked.clone();
    unanswered
        .look_elsewhere(&FakeContent::new(ProjectSource::Modrinth).down())
        .await;
    assert_eq!(unanswered.elsewhere, None);

    let mut unknown = blocked.clone();
    unknown
        .look_elsewhere(&FakeContent::new(ProjectSource::Modrinth))
        .await;
    assert_eq!(unknown.elsewhere, None);

    blocked.look_elsewhere(&modrinth).await;
    let twin = blocked.elsewhere.expect("the same file on Modrinth");
    assert_eq!(twin.id, "culling-m-v1");
    assert_eq!(twin.source, ProjectSource::Modrinth);
    assert_eq!(twin.sha1, blocked.file.sha1);
    assert_eq!(modrinth.asked(), ["identify 1"]);

    let mut served = installer
        .adding()
        .content_plan(&curseforge, "1201")
        .await
        .unwrap();
    served.look_elsewhere(&modrinth).await;
    assert_eq!(served.elsewhere, None);

    installer
        .adding()
        .content_install(&curseforge, "1201", &[])
        .await
        .unwrap();
    let mut update = installer
        .adding()
        .content_plan(&curseforge, "1202")
        .await
        .unwrap();
    assert_eq!(update.replaces.as_deref(), Some("mods/served-1.jar"));
    update.look_elsewhere(&modrinth).await;
    assert_eq!(update.elsewhere, None);
    assert_eq!(
        modrinth.asked(),
        ["identify 1"],
        "only a file nothing serves and nothing is replaced by is asked about"
    );

    let installed = installer
        .adding()
        .content_install(&modrinth, &twin.id, &[])
        .await
        .unwrap();
    assert_eq!(installed.installed, ["mods/culling-m.jar"]);
    assert_eq!(
        std::fs::read(instance.join("mods/culling-m.jar")).unwrap(),
        b"unserved"
    );

    let folder = installer
        .manage()
        .content_folder(PackFolder::Shaderpacks)
        .await
        .unwrap();
    assert_eq!(folder, instance.join("shaderpacks"));
    assert!(folder.is_dir());
}
