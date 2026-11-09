use launcher_api::{
    ContentAge, ContentEnvironment, ContentFilters, ContentLoader, ContentSort, PackFileSource,
    ReleaseType,
};

use super::{raw::is_game_version, *};
use crate::testing::Site;

const KEY: &str = "$2a$10$abcdefghijklmnopqrstuv";
const CREATE: &str = r#"{"id":328085,"gameId":432,"name":"Create","slug":"create","links":{"websiteUrl":"https://www.curseforge.com/minecraft/mc-mods/create/","wikiUrl":"https://github.com/Creators-of-Create/Create/wiki","issuesUrl":"https://github.com/Creators-of-Create/Create/issues","sourceUrl":"https://github.com/Creators-of-Create/Create"},"summary":"Building Tools and Aesthetic Technology","downloadCount":123456789,"classId":6,"categories":[{"id":412,"name":"Technology","slug":"technology"},{"id":424,"name":"Decoration","slug":"cosmetic"}],"authors":[{"id":1,"name":"simibubi","url":"https://www.curseforge.com/members/simibubi"}],"logo":{"thumbnailUrl":"https://media.forgecdn.net/avatars/thumbnails/201/311/64/64/create.png"},"screenshots":[{"title":"Hi","thumbnailUrl":"https://media.forgecdn.net/attachments/thumbnails/1.png","url":"https://media.forgecdn.net/attachments/1.png"}],"latestFilesIndexes":[{"gameVersion":"1.21.1","fileId":6641610,"filename":"create-1.21.1-6.0.6.jar","releaseType":1,"modLoader":6},{"gameVersion":"1.20.1","fileId":6000000,"filename":"create-1.20.1-0.5.1.jar","releaseType":2,"modLoader":1},{"gameVersion":"1.21.1","fileId":6600000,"filename":"create-1.21.1-6.0.5.jar","releaseType":1,"modLoader":null}],"dateCreated":"2019-01-01T00:00:00.000Z","dateModified":"2026-09-01T10:00:00.000Z","dateReleased":"2026-09-01T10:00:00.000Z","isAvailable":true}"#;
const MODPACK: &str = r#"{"id":1,"gameId":432,"name":"A pack","slug":"a-pack","links":{"websiteUrl":"https://www.curseforge.com/minecraft/modpacks/a-pack"},"summary":"","downloadCount":5,"classId":4471,"categories":[],"authors":[],"logo":null,"latestFilesIndexes":[],"dateModified":"2026-09-01T10:00:00.000Z","dateReleased":"2026-09-01T10:00:00.000Z"}"#;
const CREATE_FILE: &str = r#"{"id":6641610,"gameId":432,"modId":328085,"isAvailable":true,"displayName":"Create 6.0.6 for NeoForge 1.21.1","fileName":"create-1.21.1-6.0.6.jar","releaseType":1,"fileStatus":4,"hashes":[{"value":"A9993E364706816ABA3E25717850C26C9CD0D89D","algo":1},{"value":"deadbeef","algo":2}],"fileDate":"2026-09-01T10:00:00.000Z","fileLength":17654321,"downloadCount":42,"downloadUrl":"https://edge.forgecdn.net/files/6641/610/create-1.21.1-6.0.6.jar","gameVersions":["1.21.1","NeoForge","Client","Forge"],"dependencies":[{"modId":238222,"relationType":3},{"modId":1,"relationType":2},{"modId":2,"relationType":1}],"fileFingerprint":77}"#;
const BLOCKED_FILE: &str = r#"{"id":5,"gameId":432,"modId":328085,"displayName":"","fileName":"create-old.jar","releaseType":3,"hashes":[{"value":"bbbb","algo":1}],"fileDate":null,"fileLength":10,"downloadUrl":null,"gameVersions":["1.20.1","Forge"],"dependencies":null,"fileFingerprint":78}"#;

fn api(site: &Site) -> CurseforgeApi {
    CurseforgeApi::at(&site.url(), KEY).unwrap()
}

fn target() -> ContentTarget {
    ContentTarget {
        minecraft_version: Some("1.21.1".into()),
        loader: Some(ContentLoader::Neoforge),
    }
}

fn key_header_of(request: &str) -> Option<String> {
    request.lines().find_map(|line| {
        line.to_ascii_lowercase()
            .strip_prefix("x-api-key: ")
            .map(str::to_owned)
    })
}

#[tokio::test]
async fn every_request_carries_the_key_and_asks_for_json() {
    let site = Site::open().await;
    site.page("/games/432", r#"{"data":{"id":432,"name":"Minecraft"}}"#);
    let api = api(&site);

    api.check().await.unwrap();

    let requests = site.requests();
    assert_eq!(requests.len(), 1);
    assert!(
        requests[0].starts_with("GET /games/432 "),
        "{}",
        requests[0]
    );
    assert_eq!(key_header_of(&requests[0]).as_deref(), Some(KEY));
    assert!(requests[0]
        .to_ascii_lowercase()
        .contains("accept: application/json"));
    assert!(requests[0].contains("createrington-launcher/"));
}

#[tokio::test]
async fn a_refused_key_is_told_apart_from_other_refusals() {
    let site = Site::open().await;
    site.answer("/games/432", 403, "", r#"{"error":"forbidden"}"#);
    let api = api(&site);
    let error = api.check().await.unwrap_err();
    assert!(
        matches!(error, ContentError::KeyRefused { .. }),
        "{error:?}"
    );
    assert_eq!(*error.site(), ProjectSource::Curseforge);

    site.answer("/games/432", 401, "", "");
    assert!(matches!(
        api.check().await.unwrap_err(),
        ContentError::KeyRefused { .. }
    ));
    site.answer("/games/432", 400, "", "bad");
    assert!(matches!(
        api.check().await.unwrap_err(),
        ContentError::Refused { status: 400, .. }
    ));
    site.answer("/games/432", 503, "", "");
    assert!(matches!(
        api.check().await.unwrap_err(),
        ContentError::Unavailable { status: 503, .. }
    ));
}

#[test]
fn a_key_with_characters_a_header_cannot_carry_is_refused_before_any_request() {
    for key in ["", "abc def", "key\n", "clé", "\u{7f}"] {
        assert!(
            matches!(CurseforgeApi::new(key), Err(KeyError::Malformed)),
            "{key:?}"
        );
    }
    assert!(CurseforgeApi::new(KEY).is_ok());
}

#[tokio::test]
async fn filters_are_sent_as_categories_and_a_sort_field_and_nothing_only_modrinth_knows() {
    let site = Site::open().await;
    site.page(
        "/mods/search",
        r#"{"data":[],"pagination":{"index":0,"pageSize":20,"resultCount":0,"totalCount":0}}"#,
    );
    let api = api(&site);
    let sorted = |sort| ContentQuery {
        text: String::new(),
        kind: ContentKind::Mod,
        target: ContentTarget::default(),
        filters: ContentFilters {
            categories: vec!["412".into(), "storage".into(), "420".into()],
            sort,
            environment: Some(ContentEnvironment::Client),
            updated_within: Some(ContentAge::Month),
            license: Some("MIT".into()),
            open_source: true,
            loader: Some(ContentLoader::Fabric),
            minecraft_version: Some("1.20.1".into()),
        },
        page: ContentPage::default(),
    };

    for sort in [
        None,
        Some(ContentSort::Relevance),
        Some(ContentSort::Downloads),
        Some(ContentSort::Newest),
        Some(ContentSort::Updated),
    ] {
        api.search(&sorted(sort)).await.unwrap();
    }

    let asked: Vec<String> = site.targets();
    let fields: Vec<&str> = asked
        .iter()
        .map(|target| {
            target
                .split('&')
                .find_map(|pair| pair.strip_prefix("sortField="))
                .unwrap()
        })
        .collect();
    assert_eq!(fields, ["2", "2", "6", "11", "3"]);
    assert!(
        asked
            .iter()
            .all(|target| target.ends_with("&categoryIds=[412,420]")),
        "{asked:?}"
    );
}

#[tokio::test]
async fn categories_of_a_class_name_their_parent_but_not_the_class() {
    let site = Site::open().await;
    site.page(
        "/categories",
        r#"{"data":[
                {"id":6,"gameId":432,"name":"Mods","slug":"mc-mods","classId":null,"parentCategoryId":null,"isClass":true},
                {"id":412,"gameId":432,"name":"Technology","slug":"technology","classId":6,"parentCategoryId":6},
                {"id":417,"gameId":432,"name":"Energy","slug":"technology-energy","classId":6,"parentCategoryId":412},
                {"id":393,"gameId":432,"name":"16x","slug":"16x","classId":12,"parentCategoryId":12}
            ]}"#,
    );
    let api = api(&site);

    let found = api.categories(&ContentKind::Mod).await.unwrap();
    let other = api
        .categories(&ContentKind::Other("datapack".into()))
        .await
        .unwrap();

    assert_eq!(
        found,
        [
            ContentCategory {
                id: "412".into(),
                name: "Technology".into(),
                parent_id: None,
            },
            ContentCategory {
                id: "417".into(),
                name: "Energy".into(),
                parent_id: Some("412".into()),
            },
        ]
    );
    assert!(other.is_empty());
    assert_eq!(
        site.targets(),
        ["GET /categories?gameId=432&classId=6"],
        "a kind without a class is not asked"
    );
}

#[tokio::test]
async fn a_search_is_asked_as_the_app_asks_it_and_read_into_the_launcher_shape() {
    let site = Site::open().await;
    site.page(
        "/mods/search",
        &format!(
            r#"{{"data":[{CREATE},{MODPACK}],"pagination":{{"index":0,"pageSize":2,"resultCount":2,"totalCount":50000}}}}"#
        ),
    );
    let api = api(&site);
    let query = ContentQuery {
        text: "create & co".into(),
        kind: ContentKind::Mod,
        target: target(),
        filters: ContentFilters::default(),
        page: ContentPage { page: 1, limit: 2 },
    };

    let found = api.search(&query).await.unwrap();

    assert_eq!(found.projects.len(), 1, "a hit of another kind is left out");
    let create = &found.projects[0];
    assert_eq!(create.project.id, "328085");
    assert_eq!(create.project.slug, "create");
    assert_eq!(create.project.kind, ContentKind::Mod);
    assert_eq!(create.project.author.as_deref(), Some("simibubi"));
    assert_eq!(
        create.project.url,
        "https://www.curseforge.com/minecraft/mc-mods/create"
    );
    assert!(create
        .project
        .icon_url
        .as_deref()
        .unwrap()
        .ends_with("create.png"));
    assert_eq!(create.downloads, 123456789);
    assert_eq!(create.project.latest_files.len(), 3);
    assert_eq!(
        create.project.latest_files[0].loader,
        Some(ContentLoader::Neoforge)
    );
    assert_eq!(
        create.project.latest_files[1].release_type,
        ReleaseType::Beta
    );
    assert_eq!(create.project.latest_files[2].loader, None);
    assert_eq!(
        found.pagination.total, 10000,
        "capped at what CurseForge pages"
    );
    assert_eq!(found.pagination.total_pages, 5000);
    assert_eq!(
        site.targets(),
        ["GET /mods/search?gameId=432&classId=6&sortField=2&sortOrder=desc&index=2&pageSize=2&searchFilter=create & co&gameVersion=1.21.1&modLoaderType=6"]
    );

    let shaders = ContentQuery {
        text: String::new(),
        kind: ContentKind::Shader,
        target: target(),
        filters: ContentFilters::default(),
        page: ContentPage::default(),
    };
    api.search(&shaders).await.unwrap();
    assert_eq!(
        site.targets()[1],
        "GET /mods/search?gameId=432&classId=6552&sortField=2&sortOrder=desc&index=0&pageSize=20&gameVersion=1.21.1",
        "no loader for a shader, no text when empty"
    );

    let unknown = ContentQuery {
        kind: ContentKind::Other("datapack".into()),
        ..shaders
    };
    assert!(api.search(&unknown).await.unwrap().projects.is_empty());
    assert_eq!(
        site.requests().len(),
        2,
        "a kind without a class is not asked"
    );
}

#[tokio::test]
async fn projects_are_asked_for_in_one_batch_and_remembered() {
    let site = Site::open().await;
    site.page("/mods", &format!(r#"{{"data":[{MODPACK},{CREATE}]}}"#));
    let api = api(&site);

    let found = api.projects(&["1", "328085", "x", "1", "9"]).await.unwrap();

    assert_eq!(found.len(), 2, "in the order asked, a modpack among them");
    assert_eq!(found[0].name, "A pack");
    assert_eq!(found[1].name, "Create");
    let requests = site.requests();
    assert_eq!(requests.len(), 1);
    assert!(requests[0].starts_with("POST /mods "));
    assert!(
        requests[0].ends_with(r#"{"modIds":[1,328085,9]}"#),
        "{}",
        requests[0]
    );

    let again = api.projects(&["328085", "1", "9"]).await.unwrap();
    assert_eq!(again.len(), 2);
    assert_eq!(
        site.requests().len(),
        1,
        "every answer is remembered, the missing ones too"
    );
}

#[tokio::test]
async fn a_logo_without_a_thumbnail_shows_its_full_picture() {
    let site = Site::open().await;
    let full = "https://media.forgecdn.net/avatars/1969/863/639217114177376898.webp";
    let pack = MODPACK.replace(
        r#""logo":null"#,
        &format!(r#""logo":{{"thumbnailUrl":"","url":"{full}"}}"#),
    );
    site.page("/mods", &format!(r#"{{"data":[{pack},{CREATE}]}}"#));
    let api = api(&site);

    let found = api.projects(&["1", "328085"]).await.unwrap();

    assert_eq!(found[0].icon_url.as_deref(), Some(full));
    assert!(
        found[1]
            .icon_url
            .as_deref()
            .unwrap()
            .ends_with("create.png"),
        "a thumbnail is preferred"
    );
}

#[tokio::test]
async fn a_batch_nobody_knows_is_a_404_and_answers_nothing() {
    let site = Site::open().await;
    let api = api(&site);
    assert!(api.projects(&["7"]).await.unwrap().is_empty());
    assert_eq!(site.requests().len(), 1);
}

#[tokio::test]
async fn details_take_the_project_and_its_description_in_two_questions() {
    let site = Site::open().await;
    site.page("/mods/328085", &format!(r#"{{"data":{CREATE}}}"#));
    site.page("/mods/328085/description", r#"{"data":"<p>Hi</p>"}"#);
    site.page("/mods/1", &format!(r#"{{"data":{MODPACK}}}"#));
    let api = api(&site);

    let details = api.project_details("328085").await.unwrap();

    assert_eq!(details.project.name, "Create");
    assert_eq!(details.description.as_deref(), Some("<p>Hi</p>"));
    assert_eq!(details.downloads, Some(123456789));
    assert_eq!(details.followers, None);
    assert_eq!(details.categories, ["Technology", "Decoration"]);
    assert_eq!(details.license, None);
    assert!(details
        .links
        .source
        .as_deref()
        .unwrap()
        .ends_with("/Create"));
    assert!(details.links.wiki.as_deref().unwrap().ends_with("/wiki"));
    assert_eq!(details.links.discord, None);
    assert_eq!(
        details.created_at.as_deref(),
        Some("2019-01-01T00:00:00.000Z")
    );
    assert_eq!(
        details.updated_at.as_deref(),
        Some("2026-09-01T10:00:00.000Z")
    );
    assert_eq!(
        details.gallery,
        ["https://media.forgecdn.net/attachments/1.png"]
    );
    assert_eq!(
        site.targets(),
        ["GET /mods/328085", "GET /mods/328085/description"]
    );

    let modpack = api.project_details("1").await.unwrap();
    assert_eq!(modpack.project.kind, ContentKind::Modpack);
    assert_eq!(modpack.description, None, "a pack without a description");
    let missing = api.project_details("2").await.unwrap_err();
    assert!(matches!(missing, ContentError::NotFound { .. }));
    let odd = api.project_details("AANobbMI").await.unwrap_err();
    assert!(matches!(odd, ContentError::NotFound { .. }));
    assert_eq!(site.requests().len(), 5);

    site.page("/mods/328085/description", r#"{"data":"  "}"#);
    let blank = api.project_details("328085").await.unwrap();
    assert_eq!(blank.description, None);
}

#[tokio::test]
async fn files_are_listed_for_the_target_with_the_page_of_each_and_the_loader_only_for_a_mod() {
    let site = Site::open().await;
    site.page("/mods", &format!(r#"{{"data":[{CREATE}]}}"#));
    site.page(
        "/mods/328085/files",
        &format!(
            r#"{{"data":[{CREATE_FILE},{BLOCKED_FILE},{{"id":6,"modId":328085,"fileName":"no-hash.jar","fileLength":1,"hashes":[]}}],"pagination":{{"index":0,"pageSize":20,"resultCount":3,"totalCount":3}}}}"#
        ),
    );
    let api = api(&site);

    let listed = api
        .files("328085", &target(), ContentPage::default())
        .await
        .unwrap();

    assert_eq!(listed.files.len(), 2, "a file without a SHA-1 is left out");
    let file = &listed.files[0];
    assert_eq!(file.id, "6641610");
    assert_eq!(file.project_id, "328085");
    assert_eq!(file.file_name, "create-1.21.1-6.0.6.jar");
    assert_eq!(file.display_name, "Create 6.0.6 for NeoForge 1.21.1");
    assert_eq!(file.size, 17654321);
    assert_eq!(file.sha1, "a9993e364706816aba3e25717850c26c9cd0d89d");
    assert_eq!(
        file.page_url,
        "https://www.curseforge.com/minecraft/mc-mods/create/files/6641610"
    );
    assert_eq!(file.download.served_by, PackFileSource::Curseforge);
    assert!(file.download.url.as_deref().unwrap().ends_with("6.0.6.jar"));
    assert_eq!(file.release_type, ReleaseType::Release);
    assert_eq!(
        file.published_at.as_deref(),
        Some("2026-09-01T10:00:00.000Z")
    );
    assert_eq!(file.game_versions, ["1.21.1"]);
    assert_eq!(
        file.loaders,
        [ContentLoader::Neoforge, ContentLoader::Forge]
    );
    assert_eq!(
        file.dependencies.len(),
        2,
        "only required and optional relations"
    );
    assert!(file.dependencies[0].required);
    assert_eq!(file.dependencies[0].project_id, "238222");
    assert!(!file.dependencies[1].required);
    assert_eq!(file.downloads, Some(42));
    assert_eq!(file.changelog, None);
    let blocked = &listed.files[1];
    assert_eq!(
        blocked.display_name, "create-old.jar",
        "a blank display name is the file name"
    );
    assert_eq!(blocked.download.served_by, PackFileSource::Manual);
    assert_eq!(blocked.download.url, None);
    assert_eq!(blocked.release_type, ReleaseType::Alpha);
    assert_eq!(blocked.published_at, None);
    assert!(blocked.dependencies.is_empty());
    assert_eq!(listed.pagination.total, 3);
    assert_eq!(
        site.targets(),
        [
            "POST /mods",
            "GET /mods/328085/files?index=0&pageSize=20&gameVersion=1.21.1&modLoaderType=6"
        ]
    );

    let missing = api
        .files("2", &target(), ContentPage::default())
        .await
        .unwrap_err();
    assert!(matches!(missing, ContentError::NotFound { .. }));
}

#[tokio::test]
async fn a_resource_pack_is_not_filtered_by_loader() {
    let site = Site::open().await;
    let faithful = CREATE.replace(r#""classId":6"#, r#""classId":12"#).replace(
        r#""websiteUrl":"https://www.curseforge.com/minecraft/mc-mods/create/""#,
        r#""websiteUrl":"""#,
    );
    site.page("/mods", &format!(r#"{{"data":[{faithful}]}}"#));
    site.page(
        "/mods/328085/files",
        r#"{"data":[],"pagination":{"index":0,"pageSize":20,"resultCount":0,"totalCount":0}}"#,
    );
    let api = api(&site);

    let listed = api
        .files(
            "328085",
            &target(),
            ContentPage {
                page: 3,
                limit: 500,
            },
        )
        .await
        .unwrap();

    assert!(listed.files.is_empty());
    assert_eq!(listed.pagination.limit, 50);
    assert_eq!(
        site.targets()[1],
        "GET /mods/328085/files?index=150&pageSize=50&gameVersion=1.21.1"
    );
    let project = api.projects(&["328085"]).await.unwrap().remove(0);
    assert_eq!(project.kind, ContentKind::Resourcepack);
    assert_eq!(
        project.url, "https://www.curseforge.com/minecraft/texture-packs/create",
        "a project without a page address gets one from its class and slug"
    );
}

#[tokio::test]
async fn one_file_is_asked_for_by_its_number_and_needs_its_project() {
    let site = Site::open().await;
    site.page("/mods/files", &format!(r#"{{"data":[{CREATE_FILE}]}}"#));
    site.page("/mods", &format!(r#"{{"data":[{CREATE}]}}"#));
    let api = api(&site);

    let file = api.file("6641610").await.unwrap();

    assert_eq!(file.file_name, "create-1.21.1-6.0.6.jar");
    assert!(file.page_url.ends_with("/create/files/6641610"));
    let requests = site.requests();
    assert!(requests[0].starts_with("POST /mods/files "));
    assert!(requests[0].ends_with(r#"{"fileIds":[6641610]}"#));
    assert!(requests[1].ends_with(r#"{"modIds":[328085]}"#));

    let other = api.file("7").await.unwrap_err();
    assert!(
        matches!(other, ContentError::NotFound { .. }),
        "an answer for another file is no answer"
    );

    site.page(
        "/mods/files",
        &format!(
            r#"{{"data":[{}]}}"#,
            CREATE_FILE.replace(r#""gameId":432"#, r#""gameId":1"#)
        ),
    );
    let wrong_game = api.file("6641610").await.unwrap_err();
    assert!(matches!(wrong_game, ContentError::NotFound { .. }));
}

#[tokio::test]
async fn files_are_asked_for_by_their_numbers_in_one_batch_with_their_projects_in_another() {
    let site = Site::open().await;
    site.page(
        "/mods/files",
        &format!(r#"{{"data":[{BLOCKED_FILE},{CREATE_FILE}]}}"#),
    );
    site.page("/mods", &format!(r#"{{"data":[{CREATE}]}}"#));
    let api = api(&site);

    let files = api
        .files_by_id(&["6641610", "x", "5", "6641610", "7"])
        .await
        .unwrap();

    assert_eq!(files.len(), 2, "answered in the order asked");
    assert_eq!(files[0].id, "6641610");
    assert_eq!(files[1].id, "5");
    assert_eq!(files[1].download.served_by, PackFileSource::Manual);
    let requests = site.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests[0].ends_with(r#"{"fileIds":[6641610,5,7]}"#));
    assert!(requests[1].ends_with(r#"{"modIds":[328085]}"#));

    let projects = api.projects(&["328085"]).await.unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(
        site.requests().len(),
        2,
        "the projects of the files are remembered: asking for them again costs nothing"
    );
}

#[tokio::test]
async fn a_modpack_is_content_of_its_own_kind_and_searched_with_a_loader() {
    let site = Site::open().await;
    site.page(
        "/mods/search",
        &format!(
            r#"{{"data":[{MODPACK}],"pagination":{{"index":0,"pageSize":20,"resultCount":1,"totalCount":1}}}}"#
        ),
    );
    let api = api(&site);
    let fit = PackFit {
        loaders: vec![ContentLoader::Neoforge, ContentLoader::Fabric],
        minecraft_versions: vec!["1.21.1".into()],
    };
    let query = ContentQuery {
        text: String::new(),
        kind: ContentKind::Modpack,
        target: ContentTarget::default(),
        filters: ContentFilters {
            loader: Some(ContentLoader::Fabric),
            minecraft_version: Some("1.21.1".into()),
            ..ContentFilters::default()
        },
        page: ContentPage::default(),
    };

    let found = api.search_packs(&query, &fit).await.unwrap();

    assert_eq!(found.projects.len(), 1);
    assert_eq!(found.projects[0].project.kind, ContentKind::Modpack);
    assert_eq!(
        found.projects[0].project.url,
        "https://www.curseforge.com/minecraft/modpacks/a-pack"
    );
    assert_eq!(
        site.targets(),
        ["GET /mods/search?gameId=432&classId=4471&sortField=2&sortOrder=desc&index=0&pageSize=20&gameVersion=1.21.1&modLoaderType=4"]
    );
    let outside = ContentQuery {
        filters: ContentFilters {
            loader: Some(ContentLoader::Forge),
            ..ContentFilters::default()
        },
        ..query
    };
    assert!(api
        .search_packs(&outside, &fit)
        .await
        .unwrap()
        .projects
        .is_empty());
    assert_eq!(
        site.requests().len(),
        1,
        "a loader outside the fit asks nothing"
    );
}

#[tokio::test]
async fn a_changelog_is_asked_for_a_file_of_a_known_project_only() {
    let site = Site::open().await;
    site.page("/mods", &format!(r#"{{"data":[{CREATE}]}}"#));
    site.page(
        "/mods/328085/files/6641610/changelog",
        r#"{"data":"<p>Fixed</p>"}"#,
    );
    site.page("/mods/328085/files/1/changelog", r#"{"data":""}"#);
    let api = api(&site);

    let changelog = api.changelog("328085", "6641610").await.unwrap();
    assert_eq!(changelog.as_deref(), Some("<p>Fixed</p>"));
    let none = api.changelog("328085", "1").await.unwrap();
    assert_eq!(none, None);
    let gone = api.changelog("328085", "2").await.unwrap_err();
    assert!(matches!(gone, ContentError::NotFound { .. }));
    let unknown_project = api.changelog("3", "2").await.unwrap_err();
    assert!(matches!(unknown_project, ContentError::NotFound { .. }));
    assert_eq!(
        site.targets(),
        [
            "POST /mods",
            "GET /mods/328085/files/6641610/changelog",
            "GET /mods/328085/files/1/changelog",
            "GET /mods/328085/files/2/changelog",
            "POST /mods"
        ]
    );
}

#[tokio::test]
async fn the_newest_file_comes_from_what_curseforge_lists_next_to_the_project() {
    let site = Site::open().await;
    site.page("/mods", &format!(r#"{{"data":[{CREATE}]}}"#));
    let api = api(&site);
    let installed = |file_id: &str| InstalledContent {
        project_id: "328085".into(),
        file_id: file_id.into(),
        sha1: String::new(),
        kind: ContentKind::Mod,
    };

    let newest = api
        .newest(
            &[installed("6600000"), installed("6641610")],
            &target(),
            ReleaseLevel::Release,
        )
        .await
        .unwrap();

    assert_eq!(newest.len(), 1);
    assert_eq!(newest[0].installed_id, "6600000");
    assert_eq!(newest[0].file_id, "6641610");
    assert_eq!(newest[0].file_name, "create-1.21.1-6.0.6.jar");
    assert_eq!(site.requests().len(), 1);
}

#[tokio::test]
async fn files_are_identified_by_their_fingerprints_and_confirmed_by_hash() {
    let site = Site::open().await;
    site.page(
        "/fingerprints/432",
        &format!(
            r#"{{"data":{{"isCacheBuilt":true,"exactMatches":[{{"id":328085,"file":{CREATE_FILE},"latestFiles":[]}},{{"id":328085,"file":{BLOCKED_FILE},"latestFiles":[]}}],"exactFingerprints":[77,78],"partialMatches":[],"partialMatchFingerprints":{{}},"unmatchedFingerprints":[5]}}}}"#
        ),
    );
    site.page("/mods", &format!(r#"{{"data":[{CREATE}]}}"#));
    let api = api(&site);
    let hashed = |sha1: &str, fingerprint: u32| HashedFile {
        sha1: sha1.into(),
        fingerprint,
    };
    const SHA1: &str = "a9993e364706816aba3e25717850c26c9cd0d89d";

    let identified = api
        .identify(&[
            hashed(SHA1, 77),
            hashed("cccc", 5),
            hashed("dddd", 78),
            hashed(SHA1, 77),
        ])
        .await
        .unwrap();

    assert_eq!(identified.len(), 2, "a fingerprint alone is no match");
    assert_eq!(identified[0].sha1, SHA1);
    assert_eq!(identified[0].project.name, "Create");
    assert_eq!(identified[0].file.id, "6641610");
    assert_eq!(identified[1].sha1, SHA1);
    let requests = site.requests();
    assert_eq!(requests.len(), 2);
    assert!(requests[0].starts_with("POST /fingerprints/432 "));
    assert!(
        requests[0].ends_with(r#"{"fingerprints":[77,5,78]}"#),
        "{}",
        requests[0]
    );
    assert!(requests[1].ends_with(r#"{"modIds":[328085]}"#));
    assert!(api.identify(&[]).await.unwrap().is_empty());
    assert_eq!(site.requests().len(), 2);
}

#[tokio::test]
async fn after_curseforge_could_not_be_reached_it_is_left_alone_for_a_while() {
    let unreachable = {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        format!("http://{}", listener.local_addr().unwrap())
    };
    let api = CurseforgeApi::at(&unreachable, KEY).unwrap();

    let error = api.check().await.unwrap_err();
    assert!(matches!(error, ContentError::Network { .. }), "{error:?}");

    let error = api.check().await.unwrap_err();
    assert!(
        matches!(error, ContentError::Unreachable { .. }),
        "the next question is refused without a request: {error:?}"
    );
}

#[tokio::test]
async fn a_rate_limit_is_waited_out_once() {
    let site = Site::open().await;
    site.once("/games/432", 429, "Retry-After: 0\r\n", "");
    site.page("/games/432", r#"{"data":{"id":432}}"#);
    let api = api(&site);

    api.check().await.unwrap();

    assert_eq!(site.requests().len(), 2);
    site.answer("/games/432", 429, "", "");
    let error = api.check().await.unwrap_err();
    assert!(matches!(
        error,
        ContentError::Unavailable { status: 429, .. }
    ));
}

#[tokio::test]
async fn an_absurd_retry_after_is_refused_instead_of_overflowing_the_clock() {
    let site = Site::open().await;
    site.answer(
        "/games/432",
        429,
        "Retry-After: 18446744073709551615\r\n",
        "",
    );
    let api = api(&site);

    let error = api.check().await.unwrap_err();

    assert!(matches!(
        error,
        ContentError::Unavailable { status: 429, .. }
    ));
    assert_eq!(site.requests().len(), 1);
    let error = api.check().await.unwrap_err();
    assert!(matches!(
        error,
        ContentError::Unavailable { status: 429, .. }
    ));
    assert_eq!(site.requests().len(), 1);
}

#[tokio::test]
async fn the_last_page_curseforge_serves_is_cut_short_instead_of_refused() {
    let site = Site::open().await;
    site.page(
        "/mods/search",
        r#"{"data":[],"pagination":{"index":9990,"pageSize":10,"resultCount":0,"totalCount":50000}}"#,
    );
    site.page("/mods", &format!(r#"{{"data":[{CREATE}]}}"#));
    site.page(
        "/mods/328085/files",
        r#"{"data":[],"pagination":{"index":9990,"pageSize":10,"resultCount":0,"totalCount":20000}}"#,
    );
    let api = api(&site);
    let page = ContentPage {
        page: 333,
        limit: 30,
    };
    let query = ContentQuery {
        text: String::new(),
        kind: ContentKind::Mod,
        target: ContentTarget::default(),
        filters: ContentFilters::default(),
        page,
    };

    let found = api.search(&query).await.unwrap();
    assert_eq!(
        found.pagination.limit, 30,
        "the page keeps the size asked for"
    );
    let listed = api
        .files("328085", &ContentTarget::default(), page)
        .await
        .unwrap();
    assert_eq!(listed.pagination.total, 10000);
    let past = api
        .files(
            "328085",
            &ContentTarget::default(),
            ContentPage {
                page: 334,
                limit: 30,
            },
        )
        .await
        .unwrap();
    assert!(past.files.is_empty());

    assert_eq!(
        site.targets(),
        [
            "GET /mods/search?gameId=432&classId=6&sortField=2&sortOrder=desc&index=9990&pageSize=10",
            "POST /mods",
            "GET /mods/328085/files?index=9990&pageSize=10"
        ],
        "a page past the end is not asked for"
    );
}

#[tokio::test]
async fn the_key_does_not_follow_a_redirect() {
    let site = Site::open().await;
    site.answer(
        "/games/432",
        302,
        "Location: http://127.0.0.1:1/elsewhere\r\n",
        "",
    );
    let api = api(&site);

    let error = api.check().await.unwrap_err();

    assert!(
        matches!(error, ContentError::Refused { status: 302, .. }),
        "{error:?}"
    );
    assert_eq!(site.requests().len(), 1);
}

#[test]
fn a_game_version_starts_with_two_numbers() {
    assert!(is_game_version("1.21.1"));
    assert!(is_game_version("1.20"));
    assert!(!is_game_version("NeoForge"));
    assert!(!is_game_version("1.x"));
    assert!(!is_game_version("Client"));
    assert!(!is_game_version(".1"));
}

/// Needs `CURSEFORGE_API_KEY` in the environment; run with `cargo test -p launcher-content -- --ignored`.
#[tokio::test]
#[ignore]
async fn the_real_curseforge_answers_create_in_the_shape() {
    let key = std::env::var("CURSEFORGE_API_KEY").expect("CURSEFORGE_API_KEY");
    let api = CurseforgeApi::new(&key).unwrap();
    api.check().await.unwrap();

    let query = ContentQuery {
        text: "create".into(),
        kind: ContentKind::Mod,
        target: target(),
        filters: ContentFilters::default(),
        page: ContentPage::default(),
    };
    let found = api.search(&query).await.unwrap();
    assert!(found
        .projects
        .iter()
        .any(|hit| hit.project.slug == "create"));

    let details = api.project_details("328085").await.unwrap();
    assert_eq!(details.project.slug, "create");
    assert!(details.description.is_some());
    assert!(!details.categories.is_empty());

    let listed = api
        .files("328085", &target(), ContentPage::default())
        .await
        .unwrap();
    assert!(!listed.files.is_empty());
    let file = &listed.files[0];
    assert_eq!(file.sha1.len(), 40);
    let same = api.file(&file.id).await.unwrap();
    assert_eq!(same.sha1, file.sha1);
    let changelog = api.changelog("328085", &file.id).await.unwrap();
    assert!(changelog.is_some());
}
