use super::*;

#[tokio::test]
async fn fabric_and_quilt_instances_ask_for_mods_of_their_loader() {
    for (test, loader, asked) in [
        (
            "manage-custom-fabric",
            "fabric-0.16.5",
            ContentLoader::Fabric,
        ),
        ("manage-custom-quilt", "quilt-0.29.2", ContentLoader::Quilt),
    ] {
        let InstallerSetup {
            installer,
            site,
            root: _root,
            ..
        } = custom_installer(test, "1.21.1", Some(loader)).await;
        let modrinth = FakeContent::new(ProjectSource::Modrinth)
            .project("sodium", "sodium", ContentKind::Mod)
            .file(
                &site,
                "sodium",
                "sodium-v1",
                "sodium.jar",
                Some(b"sodium"),
                &[],
            );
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

        assert_eq!(
            mods.target,
            ContentTarget {
                minecraft_version: Some("1.21.1".into()),
                loader: Some(asked),
            }
        );
    }
}

#[tokio::test]
async fn a_custom_instance_takes_content_for_its_minecraft_version_without_a_pack() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = custom_installer("manage-custom", "1.21.1", None).await;
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("sodium", "sodium", ContentKind::Mod)
        .project("faithful", "faithful", ContentKind::Resourcepack)
        .file(
            &site,
            "sodium",
            "sodium-v1",
            "sodium.jar",
            Some(b"sodium"),
            &[],
        )
        .file(
            &site,
            "faithful",
            "faithful-v1",
            "faithful.zip",
            Some(b"faithful"),
            &[],
        );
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
        .await;
    assert!(
        matches!(mods, Err(InstallError::NoLoader)),
        "plain Minecraft loads no mods"
    );
    assert!(matches!(
        installer
            .adding()
            .content_plan_newest(&modrinth, "sodium", ReleaseLevel::Release)
            .await,
        Err(InstallError::NoLoader)
    ));
    assert!(matches!(
        installer
            .adding()
            .content_plan(&modrinth, "sodium-v1", None)
            .await,
        Err(InstallError::NoLoader)
    ));
    assert!(modrinth
        .asked()
        .iter()
        .all(|asked| !asked.starts_with("search")));

    let packs = installer
        .manage()
        .content_search(
            &modrinth,
            ContentKind::Resourcepack,
            "",
            ContentFilters::default(),
            page,
        )
        .await
        .unwrap();
    assert_eq!(packs.projects.len(), 1);
    assert_eq!(
        packs.target,
        ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: None,
        }
    );
    assert_eq!(packs.projects[0].installed, None);

    installer
        .adding()
        .content_install(&modrinth, "faithful-v1", None, &[])
        .await
        .unwrap();
    let versions = installer
        .manage()
        .content_versions(&modrinth, "faithful", page, ReleaseLevel::Alpha)
        .await
        .unwrap();
    assert_eq!(versions.installed.as_deref(), Some("faithful-v1"));
    assert_eq!(versions.target.minecraft_version.as_deref(), Some("1.21.1"));
    let updates = installer
        .manage()
        .content_updates(&modrinth, false, ReleaseLevel::Release)
        .await
        .unwrap();
    assert!(updates.updates.is_empty());
    assert!(installer.record().await.unwrap().is_none());
}

#[tokio::test]
async fn the_versions_of_a_project_fit_the_modpack_and_name_the_file_the_instance_holds() {
    let InstallerSetup {
        installer,
        site,
        root: _root,
        ..
    } = installer("manage-versions").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .project("2020", "textures", ContentKind::Resourcepack)
        .file(
            &site,
            "1011",
            "7000",
            "create-7.jar",
            Some(b"create seven"),
            &[],
        )
        .file(&site, "1011", "11", "create.jar", Some(b"create mod"), &[])
        .file(&site, "2020", "500", "textures.zip", Some(b"zip"), &[]);
    let page = ContentPage { page: 0, limit: 20 };

    let versions = installer
        .manage()
        .content_versions(&curseforge, "1011", page, ReleaseLevel::Alpha)
        .await
        .unwrap();

    let ids: Vec<&str> = versions.files.iter().map(|file| file.id.as_str()).collect();
    assert_eq!(ids, ["7000", "11"]);
    assert_eq!(versions.installed.as_deref(), Some("11"));
    assert_eq!(
        versions.target,
        ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: Some(ContentLoader::Neoforge),
        }
    );
    assert_eq!(versions.pagination.total, 2);

    let textures = installer
        .manage()
        .content_versions(&curseforge, "2020", page, ReleaseLevel::Alpha)
        .await
        .unwrap();
    assert_eq!(textures.installed, None);
    assert_eq!(
        textures.target.loader, None,
        "a resource pack has no loader"
    );

    let missing = installer
        .manage()
        .content_versions(&curseforge, "9", page, ReleaseLevel::Alpha)
        .await
        .unwrap_err();
    assert!(matches!(missing, InstallError::ContentNotFound(_)));

    installer
        .adding()
        .content_install(&curseforge, "7000", None, &[])
        .await
        .unwrap();
    let versions = installer
        .manage()
        .content_versions(&curseforge, "1011", page, ReleaseLevel::Alpha)
        .await
        .unwrap();
    assert_eq!(
        versions.installed.as_deref(),
        Some("7000"),
        "the file in the pack's place counts as the installed one"
    );

    let details = installer
        .manage()
        .content_details(&curseforge, "1011")
        .await
        .unwrap();
    assert_eq!(details.project.name, "Project create");
    let cached = installer
        .shared
        .cache
        .lookup(vec![ProjectKey::curseforge(1011)])
        .await;
    assert_eq!(cached[0].project.name, "Project create");
}
