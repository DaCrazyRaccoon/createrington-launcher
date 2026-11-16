use super::*;

#[tokio::test]
async fn contents_of_an_empty_instance_are_what_the_player_put_there() {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer("installer-contents-empty").await;
    let source = pack(&site);
    let mods = root.join("instances/dev/mods");
    std::fs::create_dir_all(&mods).unwrap();
    std::fs::write(mods.join("own.jar"), b"own").unwrap();
    let before = asked(&source);

    let contents = installer
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();

    assert!(!contents.stale);
    let contents = contents.items;
    assert_eq!(contents.len(), 1);
    assert_eq!(contents[0].entry.path, "mods/own.jar");
    assert_eq!(contents[0].entry.origin, ContentOrigin::ByHand);
    assert_eq!(contents[0].title, "own");
    assert_eq!(contents[0].version, None);
    assert_eq!(asked(&source), before);
}

const HANDMADE_TOML: &[u8] = br#"
modLoader = "javafml"
loaderVersion = "[4,)"
[[mods]]
modId = "handmade"
version = "2.0.0"
displayName = "Handmade Mod"
authors = "The Player"
logoFile = "logo.png"
displayURL = "https://example.com/handmade"
"#;

#[tokio::test]
async fn contents_are_named_by_the_cache_the_app_and_the_files_themselves() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-contents-named").await;
    let source = pack(&site);
    let instance = first_instance(&root).await;
    installers
        .of(&instance)
        .modpack()
        .install(&source)
        .await
        .unwrap();
    let folder = instance.folder();
    std::fs::write(
        folder.join("mods/handmade.jar"),
        archive_of(&[
            ("META-INF/neoforge.mods.toml", HANDMADE_TOML),
            ("logo.png", b"\x89PNG\r\n\x1a\nfake"),
        ]),
    )
    .unwrap();
    std::fs::write(folder.join("mods/sodium.jar"), b"sodium").unwrap();
    let sodium = Project {
        source: ProjectSource::Modrinth,
        id: "AANobbMI".into(),
        slug: "sodium".into(),
        kind: ContentKind::Mod,
        name: "Sodium".into(),
        summary: Some("Fast".into()),
        author: Some("jellysquid3".into()),
        icon_url: Some("https://cdn.modrinth.com/sodium.png".into()),
        url: "https://modrinth.com/mod/sodium".into(),
        latest_files: Vec::new(),
    };
    content::write_added(
        folder,
        &content::Added {
            files: vec![AddedFile {
                source: AddedSource::Modrinth {
                    project_id: "AANobbMI".into(),
                    version_id: "v1".into(),
                },
                path: "mods/sodium.jar".into(),
                size: 6,
                sha1: crate::hash::Sha1::of(b"sodium"),
                added_at: 1,
                dependencies: Vec::new(),
            }],
            choices: Vec::new(),
        },
    )
    .await
    .unwrap();
    installers
        .shared
        .cache
        .remember(vec![sodium.clone()])
        .await
        .unwrap();
    let before = asked(&source);

    let contents = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap()
        .items;

    assert_eq!(asked(&source), before);
    let titles: Vec<_> = contents
        .iter()
        .map(|item| (item.entry.path.as_str(), item.title.as_str()))
        .collect();
    assert_eq!(
        titles,
        [
            ("mods/create.jar", "Project create.jar"),
            ("mods/handmade.jar", "Handmade Mod"),
            ("mods/optional.jar.disabled", "Project optional.jar"),
            ("mods/sodium.jar", "Sodium"),
            ("resourcepacks/faithful.zip", "Project faithful.zip"),
            ("shaderpacks/shader.zip", "Project shader.zip"),
        ]
    );
    let create = &contents[0];
    assert_eq!(create.author.as_deref(), Some("author"));
    assert_eq!(
        create.icon_url.as_deref(),
        Some("https://media.example/11.png")
    );
    assert_eq!(
        create.page_url.as_deref(),
        Some("https://www.curseforge.com/minecraft/mc-mods/11")
    );
    assert_eq!(create.logo, None);
    let handmade = &contents[1];
    assert_eq!(handmade.version.as_deref(), Some("2.0.0"));
    assert_eq!(handmade.author.as_deref(), Some("The Player"));
    assert_eq!(handmade.logo.as_deref(), Some("logo.png"));
    assert_eq!(handmade.icon_url, None);
    assert_eq!(
        handmade.page_url.as_deref(),
        Some("https://example.com/handmade")
    );
    assert_eq!(handmade.entry.origin, ContentOrigin::ByHand);
    let sodium_item = &contents[3];
    assert_eq!(sodium_item.author.as_deref(), Some("jellysquid3"));
    assert_eq!(sodium_item.summary.as_deref(), Some("Fast"));
    assert_eq!(sodium_item.icon_url, sodium.icon_url);
    assert!(matches!(
        sodium_item.entry.origin,
        ContentOrigin::Added { .. }
    ));

    let fresh = Installers::with(fresh_shared(
        &root,
        Instances::new(&root, Channel::Dev),
        ProjectCache::in_memory().unwrap(),
    ));
    let contents = fresh
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 1);
    assert!(!contents.stale);
    assert_eq!(contents.items[0].title, "Project create.jar");
    assert_eq!(contents.items[3].title, "sodium");
    fresh
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 1);

    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let contents = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 1);
    assert!(contents.stale);
    assert_eq!(contents.items[0].title, "Project create.jar");
    let contents = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 2);
    assert!(!contents.stale);
    let contents = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 2);
    assert!(!contents.stale);

    unreachable(&source, true);
    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let next_run = another_run(&installers, &root);
    let contents = next_run
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 3);
    assert!(!contents.stale);
    assert_eq!(contents.items[0].title, "Project create.jar");
    next_run
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 3);
}
