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

struct Named {
    installers: Installers,
    root: Scratch,
    source: FakeSource,
    instance: Instance,
    sodium: Project,
    asked_before: usize,
}

async fn listed(installers: &Installers, named: &Named, refresh: bool) -> crate::Contents {
    installers
        .of(&named.instance)
        .listing()
        .contents(&named.source, &no_site(), &no_site(), refresh)
        .await
        .unwrap()
}

async fn pack_with_a_handmade_mod_and_an_added_one(test: &str) -> Named {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers(test).await;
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
        name: "Sodium".into(),
        summary: Some("Fast".into()),
        author: Some("jellysquid3".into()),
        icon_url: Some("https://cdn.modrinth.com/sodium.png".into()),
        url: "https://modrinth.com/mod/sodium".into(),
        ..project(
            ProjectSource::Modrinth,
            "AANobbMI",
            "sodium",
            ContentKind::Mod,
        )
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
    installers.shared.cache.remember(vec![sodium.clone()]).await;
    let asked_before = asked(&source);
    Named {
        installers,
        root,
        source,
        instance,
        sodium,
        asked_before,
    }
}

#[tokio::test]
async fn contents_are_named_by_the_cache_the_app_and_the_files_themselves() {
    let named = pack_with_a_handmade_mod_and_an_added_one("installer-contents-named").await;

    let contents = listed(&named.installers, &named, false).await.items;

    assert_eq!(asked(&named.source), named.asked_before);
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
    assert_eq!(sodium_item.icon_url, named.sodium.icon_url);
    assert!(matches!(
        sodium_item.entry.origin,
        ContentOrigin::Added { .. }
    ));
}

#[tokio::test]
async fn contents_an_empty_cache_cannot_name_are_asked_for_once() {
    let named = pack_with_a_handmade_mod_and_an_added_one("installer-contents-empty-cache").await;
    let fresh = Installers::with(fresh_shared(
        &named.root,
        Instances::new(&named.root, Channel::Dev),
        ProjectCache::in_memory().unwrap(),
    ));

    let contents = listed(&fresh, &named, false).await;

    assert_eq!(asked(&named.source), named.asked_before + 1);
    assert!(!contents.stale);
    assert_eq!(contents.items[0].title, "Project create.jar");
    assert_eq!(contents.items[3].title, "sodium");
    listed(&fresh, &named, false).await;
    assert_eq!(asked(&named.source), named.asked_before + 1);
}

#[tokio::test]
async fn contents_named_too_long_ago_say_so_until_a_refresh_asks_the_app() {
    let named = pack_with_a_handmade_mod_and_an_added_one("installer-contents-stale").await;
    let installers = &named.installers;
    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;

    let contents = listed(installers, &named, false).await;
    assert_eq!(asked(&named.source), named.asked_before);
    assert!(contents.stale);
    assert_eq!(contents.items[0].title, "Project create.jar");

    let contents = listed(installers, &named, true).await;
    assert_eq!(asked(&named.source), named.asked_before + 1);
    assert!(!contents.stale);

    let contents = listed(installers, &named, false).await;
    assert_eq!(asked(&named.source), named.asked_before + 1);
    assert!(!contents.stale);
}

#[tokio::test]
async fn a_refresh_the_app_does_not_answer_keeps_the_names_and_is_not_tried_again_at_once() {
    let named = pack_with_a_handmade_mod_and_an_added_one("installer-contents-unanswered").await;
    unreachable(&named.source, true);
    named
        .installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let next_run = another_run(&named.installers, &named.root);

    let contents = listed(&next_run, &named, true).await;

    assert_eq!(asked(&named.source), named.asked_before + 1);
    assert!(!contents.stale);
    assert_eq!(contents.items[0].title, "Project create.jar");
    listed(&next_run, &named, true).await;
    assert_eq!(asked(&named.source), named.asked_before + 1);
}
