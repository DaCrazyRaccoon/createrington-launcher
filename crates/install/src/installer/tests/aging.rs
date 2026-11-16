use super::*;

#[tokio::test]
async fn aged_projects_are_asked_about_once_a_day_per_instance_and_run() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-contents-refresh-daily").await;
    let source = pack(&site);
    let instance = first_instance(&root).await;
    installers
        .of(&instance)
        .modpack()
        .install(&source)
        .await
        .unwrap();
    let before = asked(&source);

    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let listed = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert!(listed.stale);
    assert_eq!(asked(&source), before);
    let refreshed = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert!(!refreshed.stale);
    assert_eq!(asked(&source), before + 1);

    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let listed = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert!(!listed.stale, "the day's refresh is spent");
    installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 1);

    let next_run = another_run(&installers, &root);
    let listed = next_run
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert!(listed.stale);
    next_run
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 2);
}

#[tokio::test]
async fn a_placed_pack_file_does_not_age_while_its_project_is_fresh() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-contents-file-rows-keep").await;
    let source = pack(&site);
    let instance = first_instance(&root).await;
    installers
        .of(&instance)
        .modpack()
        .install(&source)
        .await
        .unwrap();
    let before = asked(&source);

    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let projects: Vec<Project> = source
        .files
        .iter()
        .filter_map(|file| file.project.clone())
        .collect();
    installers.shared.cache.remember(projects).await.unwrap();

    let listed = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert!(!listed.stale);
    installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before);
    assert_eq!(listed.items[0].title, "Project create.jar");
}

#[tokio::test]
async fn aged_files_ride_along_with_files_the_cache_never_saw() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-contents-ride-along").await;
    let source = pack(&site);
    let instance = first_instance(&root).await;
    installers
        .of(&instance)
        .modpack()
        .install(&source)
        .await
        .unwrap();
    let before = asked(&source);

    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    installers
        .shared
        .cache
        .forget_file(source.files[0].file_id)
        .await;
    let listed = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 1, "one batch for all of them");
    assert!(!listed.stale);
    assert_eq!(listed.items[0].title, "Project create.jar");

    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let listed = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert!(!listed.stale, "the day's refresh went with the batch");
    installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 1);
}

#[tokio::test]
async fn file_the_app_knows_no_project_for_is_asked_about_once_a_day() {
    let InstallersSetup {
        installers,
        site,
        root,
        ..
    } = installers("installer-contents-no-project").await;
    let mut source = pack(&site);
    source.files[2].project = None;
    source.files[3].project = Some(Project {
        source: ProjectSource::Modrinth,
        id: "shader-on-modrinth".into(),
        slug: "shader".into(),
        kind: ContentKind::Shader,
        name: "Shader from Modrinth".into(),
        summary: None,
        author: None,
        icon_url: None,
        url: "https://modrinth.com/shader/shader".into(),
        latest_files: Vec::new(),
    });
    let instance = first_instance(&root).await;
    installers
        .of(&instance)
        .modpack()
        .install(&source)
        .await
        .unwrap();
    let before = asked(&source);

    let contents = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();

    assert_eq!(asked(&source), before);
    assert!(!contents.stale);
    let titles: Vec<_> = contents
        .items
        .iter()
        .map(|item| item.title.as_str())
        .collect();
    assert_eq!(
        titles,
        [
            "Project create.jar",
            "Project optional.jar",
            "faithful",
            "Shader from Modrinth",
        ]
    );
    installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), false)
        .await
        .unwrap();
    assert_eq!(asked(&source), before);

    installers
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let contents = installers
        .of(&instance)
        .listing()
        .contents(&source, &no_site(), &no_site(), true)
        .await
        .unwrap();
    assert_eq!(asked(&source), before + 1);
    assert_eq!(contents.items[2].title, "faithful");
    assert_eq!(contents.items[3].title, "Shader from Modrinth");
}
