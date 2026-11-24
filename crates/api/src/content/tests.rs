use super::*;
use crate::{
    client::tests::{sent, serve, serve_all},
    error::ErrorCode,
    pack::{LatestFile, PackFileSource, ProjectSource},
};

pub(crate) const SEARCH: &str = r#"{"success":true,"data":{"projects":[
        {"source":"curseforge","id":"328085","slug":"create","kind":"mod","name":"Create","summary":"Building Tools and Aesthetic Technology","author":"simibubi","iconUrl":"https://media.forgecdn.net/avatars/thumbnails/201/311/64/64/create.png","url":"https://www.curseforge.com/minecraft/mc-mods/create","downloads":123456789},
        {"source":"curseforge","id":"1","slug":"new-kind","kind":"datapack","name":"New","summary":null,"author":null,"iconUrl":null,"url":"https://www.curseforge.com/minecraft/x/new-kind","downloads":0}
    ],"pagination":{"page":1,"limit":2,"total":40,"totalPages":20}}}"#;
pub(crate) const FILE: &str = r#"{"source":"curseforge","projectId":"328085","id":"6641610","fileName":"create-1.21.1-6.0.6.jar","size":17654321,"sha1":"a9993e364706816aba3e25717850c26c9cd0d89d","pageUrl":"https://www.curseforge.com/minecraft/mc-mods/create/files/6641610","download":{"servedBy":"curseforge","url":"https://edge.forgecdn.net/files/6641/610/create-1.21.1-6.0.6.jar"},"displayName":"Create 6.0.6 for NeoForge 1.21.1","releaseType":"release","publishedAt":"2026-09-01T10:00:00.000Z","gameVersions":["1.21.1"],"loaders":["neoforge"],"dependencies":[{"source":"curseforge","projectId":"238222","required":true},{"source":"curseforge","projectId":"1","required":false}]}"#;

fn query() -> ContentQuery {
    ContentQuery {
        text: "create & co".into(),
        kind: ContentKind::Mod,
        target: ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: Some(ContentLoader::Neoforge),
        },
        filters: ContentFilters::default(),
        page: ContentPage { page: 1, limit: 2 },
    }
}

#[tokio::test]
async fn search_sends_each_category_and_the_sort_but_nothing_only_modrinth_knows() {
    let (api, site) = serve(200, SEARCH).await;
    let query = ContentQuery {
        filters: ContentFilters {
            categories: (1..=12).map(|id| id.to_string()).collect(),
            sort: Some(ContentSort::Updated),
            environment: Some(ContentEnvironment::Client),
            updated_within: Some(ContentAge::Week),
            license: Some("MIT".into()),
            open_source: true,
            loader: Some(ContentLoader::Fabric),
            minecraft_version: Some("1.20.1".into()),
        },
        ..query()
    };

    api.search_content("app-token", &query).await.unwrap();

    let request = sent(&site).remove(0);
    assert!(
        request.starts_with("GET /api/launcher/content/search?query=create+%26+co&kind=mod&minecraftVersion=1.21.1&loader=neoforge&page=1&limit=2&categoryId=1&categoryId=2&categoryId=3&categoryId=4&categoryId=5&categoryId=6&categoryId=7&categoryId=8&categoryId=9&categoryId=10&sort=updated "),
        "{request}"
    );
}

#[tokio::test]
async fn categories_are_asked_for_by_kind_and_read() {
    let body = r#"{"success":true,"data":{"categories":[
            {"id":"412","name":"Technology","slug":"technology","iconUrl":"https://media.forgecdn.net/technology.png","parentId":null},
            {"id":"417","name":"Energy","slug":"technology-energy","iconUrl":null,"parentId":"412"}
        ]}}"#;
    let (api, site) = serve(200, body).await;

    let categories = api
        .content_categories("app-token", &ContentKind::Resourcepack)
        .await
        .unwrap();

    assert_eq!(
        categories,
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
    let request = sent(&site).remove(0);
    assert!(
        request.starts_with("GET /api/launcher/content/categories?kind=resourcepack "),
        "{request}"
    );
}

#[test]
fn filters_come_from_the_window_with_every_key_optional() {
    let filters: ContentFilters =
        serde_json::from_str(r#"{"categories":["412"],"sort":"newest"}"#).unwrap();
    assert_eq!(
        filters,
        ContentFilters {
            categories: vec!["412".into()],
            sort: Some(ContentSort::Newest),
            ..ContentFilters::default()
        }
    );
    assert_eq!(
        serde_json::from_str::<ContentFilters>(
            r#"{"environment":"server","updatedWithin":"quarter","license":"MPL-2.0","openSource":true,"loader":"fabric","minecraftVersion":"1.21.1"}"#
        )
        .unwrap(),
        ContentFilters {
            environment: Some(ContentEnvironment::Server),
            updated_within: Some(ContentAge::Quarter),
            license: Some("MPL-2.0".into()),
            open_source: true,
            loader: Some(ContentLoader::Fabric),
            minecraft_version: Some("1.21.1".into()),
            ..ContentFilters::default()
        }
    );
    assert_eq!(ContentAge::Week.seconds(), 604_800);
    assert_eq!(
        serde_json::from_str::<ContentFilters>("{}").unwrap(),
        ContentFilters::default()
    );
}

#[tokio::test]
async fn search_is_sent_as_the_player_with_every_filter_and_read() {
    let (api, site) = serve(200, SEARCH).await;

    let found = api.search_content("app-token", &query()).await.unwrap();

    assert_eq!(found.projects.len(), 2);
    let create = &found.projects[0];
    assert_eq!(create.project.id, "328085");
    assert_eq!(create.project.kind, ContentKind::Mod);
    assert_eq!(create.project.author.as_deref(), Some("simibubi"));
    assert_eq!(create.downloads, 123456789);
    assert_eq!(
        found.projects[1].project.kind,
        ContentKind::Other("datapack".into())
    );
    assert_eq!(found.pagination.total, 40);
    assert_eq!(found.pagination.total_pages, 20);
    let request = sent(&site).remove(0);
    assert!(
        request.starts_with("GET /api/launcher/content/search?query=create+%26+co&kind=mod&minecraftVersion=1.21.1&loader=neoforge&page=1&limit=2&sort=relevance "),
        "{request}"
    );
    assert!(request
        .to_ascii_lowercase()
        .contains("authorization: bearer app-token"));
}

#[tokio::test]
async fn search_without_a_target_sends_no_filter_for_it() {
    let (api, site) = serve(200, SEARCH).await;
    let query = ContentQuery {
        text: String::new(),
        kind: ContentKind::Shader,
        target: ContentTarget::default(),
        filters: ContentFilters::default(),
        page: ContentPage::default(),
    };

    api.search_content("app-token", &query).await.unwrap();

    let request = sent(&site).remove(0);
    assert!(
        request.starts_with(
            "GET /api/launcher/content/search?query=&kind=shader&page=0&limit=20&sort=relevance "
        ),
        "the order is named although none was picked: {request}"
    );
}

#[test]
fn a_search_without_a_picked_sort_comes_most_downloaded_on_modrinth_until_there_is_a_text() {
    let asked = |text: &str, sort| ContentQuery {
        text: text.into(),
        filters: ContentFilters {
            sort,
            ..ContentFilters::default()
        },
        ..query()
    };
    let (modrinth, curseforge) = (ProjectSource::Modrinth, ProjectSource::Curseforge);

    assert_eq!(asked("", None).sort_on(&modrinth), ContentSort::Downloads);
    assert_eq!(asked("  ", None).sort_on(&modrinth), ContentSort::Downloads);
    assert_eq!(
        asked("sodium", None).sort_on(&modrinth),
        ContentSort::Relevance
    );
    assert_eq!(asked("", None).sort_on(&curseforge), ContentSort::Relevance);
    assert_eq!(
        asked("create", None).sort_on(&curseforge),
        ContentSort::Relevance
    );
    for site in [&modrinth, &curseforge] {
        assert_eq!(
            asked("", Some(ContentSort::Newest)).sort_on(site),
            ContentSort::Newest,
            "a picked sort is the sort"
        );
    }
}

#[tokio::test]
async fn projects_are_asked_for_in_groups_of_a_hundred() {
    let first = r#"{"success":true,"data":{"projects":[{"source":"curseforge","id":"1","slug":"one","kind":"mod","name":"One","summary":null,"author":null,"iconUrl":null,"url":"https://www.curseforge.com/minecraft/mc-mods/one","latestFiles":[{"fileId":"77","fileName":"one-1.21.1-2.0.jar","gameVersion":"1.21.1","loader":"neoforge","releaseType":"beta"},{"fileId":"70","fileName":"one-1.20.1-1.9.jar","gameVersion":"1.20.1","loader":null}]}],"unknownProjectIds":["2"]}}"#;
    let second = r#"{"success":true,"data":{"projects":[],"unknownProjectIds":["101"]}}"#;
    let (api, site) = serve_all(vec![&first, second]).await;
    let ids: Vec<u64> = (1..=101).collect();

    let found = api.content_projects("app-token", &ids).await.unwrap();

    assert_eq!(found.projects.len(), 1);
    assert_eq!(found.projects[0].name, "One");
    assert_eq!(
        found.projects[0].latest_files,
        [
            LatestFile {
                file_id: "77".into(),
                file_name: "one-1.21.1-2.0.jar".into(),
                game_version: "1.21.1".into(),
                loader: Some(ContentLoader::Neoforge),
                release_type: ReleaseType::Beta,
            },
            LatestFile {
                file_id: "70".into(),
                file_name: "one-1.20.1-1.9.jar".into(),
                game_version: "1.20.1".into(),
                loader: None,
                release_type: ReleaseType::Release,
            },
        ]
    );
    let requests = sent(&site);
    assert_eq!(requests.len(), 2);
    assert!(requests[0].starts_with("POST /api/launcher/content/projects "));
    assert!(requests[0].ends_with(r#""100"]}"#));
    assert!(requests[1].ends_with(r#"{"projectIds":["101"]}"#));
}

#[tokio::test]
async fn files_are_asked_for_by_their_ids_in_groups_of_a_thousand_and_read() {
    let first = format!(r#"{{"success":true,"data":{{"files":[{FILE}],"unknownFileIds":["2"]}}}}"#);
    let second = r#"{"success":true,"data":{"files":[],"unknownFileIds":["1001"]}}"#;
    let (api, site) = serve_all(vec![&first, second]).await;
    let ids: Vec<u64> = (1..=1001).collect();

    let found = api.content_files_by_id("app-token", &ids).await.unwrap();

    assert_eq!(found.files.len(), 1);
    assert_eq!(found.files[0].id, "6641610");
    assert_eq!(found.files[0].file_name, "create-1.21.1-6.0.6.jar");
    let requests = sent(&site);
    assert_eq!(requests.len(), 2);
    assert!(requests[0].starts_with("POST /api/launcher/content/files "));
    assert!(requests[0].contains(r#"{"fileIds":["1","#));
    assert!(requests[0].ends_with(r#""1000"]}"#));
    assert!(requests[1].ends_with(r#"{"fileIds":["1001"]}"#));
}

#[tokio::test]
async fn fingerprints_are_asked_about_in_groups_of_a_thousand_and_matched_to_a_project_and_a_file()
{
    let first = format!(
        r#"{{"success":true,"data":{{"matches":[{{"fingerprint":4294967295,"project":{{"source":"curseforge","id":"328085","slug":"create","kind":"mod","name":"Create","summary":null,"author":"simibubi","iconUrl":null,"url":"https://www.curseforge.com/minecraft/mc-mods/create"}},"file":{FILE}}}],"unmatchedFingerprints":[7]}}}}"#
    );
    let second = r#"{"success":true,"data":{"matches":[],"unmatchedFingerprints":[1001]}}"#;
    let (api, site) = serve_all(vec![&first, second]).await;
    let fingerprints: Vec<u32> = (1..=1001).collect();

    let found = api
        .identify_fingerprints("app-token", &fingerprints)
        .await
        .unwrap();

    assert_eq!(found.matches.len(), 1);
    assert_eq!(found.matches[0].fingerprint, 4_294_967_295);
    assert_eq!(found.matches[0].project.name, "Create");
    assert_eq!(found.matches[0].file.id, "6641610");
    let requests = sent(&site);
    assert_eq!(requests.len(), 2);
    assert!(requests[0].starts_with("POST /api/launcher/content/fingerprints "));
    assert!(requests[0].ends_with(",1000]}"));
    assert!(requests[1].ends_with(r#"{"fingerprints":[1001]}"#));
}

#[tokio::test]
async fn files_of_a_project_are_asked_for_with_the_target_and_read() {
    let body = format!(
        r#"{{"success":true,"data":{{"files":[{FILE}],"pagination":{{"page":0,"limit":20,"total":1,"totalPages":1}}}}}}"#
    );
    let (api, site) = serve(200, &body).await;
    let target = ContentTarget {
        minecraft_version: Some("1.21.1".into()),
        loader: Some(ContentLoader::Neoforge),
    };

    let listed = api
        .content_files("app-token", 328085, &target, ContentPage::default())
        .await
        .unwrap();

    assert_eq!(listed.files.len(), 1);
    let file = &listed.files[0];
    assert_eq!(file.id, "6641610");
    assert_eq!(file.project_id, "328085");
    assert_eq!(file.download.served_by, PackFileSource::Curseforge);
    assert!(file.download.url.as_deref().unwrap().ends_with("6.0.6.jar"));
    assert_eq!(file.release_type, ReleaseType::Release);
    assert_eq!(file.loaders, [ContentLoader::Neoforge]);
    assert_eq!(file.game_versions, ["1.21.1"]);
    assert_eq!(file.dependencies.len(), 2);
    assert!(file.dependencies[0].required);
    assert_eq!(file.dependencies[0].project_id, "238222");
    assert_eq!(file.downloads, None);
    assert_eq!(file.changelog, None);
    assert_eq!(listed.pagination.total, 1);
    let request = sent(&site).remove(0);
    assert!(
        request.starts_with("GET /api/launcher/content/projects/328085/files?minecraftVersion=1.21.1&loader=neoforge&page=0&limit=20 "),
        "{request}"
    );
}

#[tokio::test]
async fn one_file_is_read_with_what_a_newer_app_adds() {
    let body = format!(
        r#"{{"success":true,"data":{{"file":{}}}}}"#,
        FILE.replace(r#""releaseType":"release""#, r#""releaseType":"preview""#)
            .replace(
                r#""dependencies":[{"source":"curseforge","projectId":"238222","required":true},{"source":"curseforge","projectId":"1","required":false}]"#,
                r#""dependencies":[],"downloads":5,"changelog":"<p>Fixed</p>""#
            )
    );
    let (api, site) = serve(200, &body).await;

    let file = api.content_file("app-token", 6641610).await.unwrap();

    assert_eq!(file.file_name, "create-1.21.1-6.0.6.jar");
    assert_eq!(file.downloads, Some(5));
    assert_eq!(file.changelog.as_deref(), Some("<p>Fixed</p>"));
    assert_eq!(file.release_type, ReleaseType::Other("preview".into()));
    let request = sent(&site).remove(0);
    assert!(request.starts_with("GET /api/launcher/content/files/6641610 "));
}

#[tokio::test]
async fn one_project_is_read_in_full_with_defaults_for_what_the_app_leaves_out() {
    let body = r#"{"success":true,"data":{"project":{"source":"curseforge","id":"328085","slug":"create","kind":"mod","name":"Create","summary":"Building Tools","author":"simibubi","iconUrl":null,"url":"https://www.curseforge.com/minecraft/mc-mods/create","description":"<p>Hi</p>","downloads":123,"categories":["Technology","Decoration"],"links":{"source":"https://github.com/Creators-of-Create/Create","issues":null,"wiki":null},"createdAt":"2019-01-01T00:00:00.000Z","updatedAt":"2026-09-01T10:00:00.000Z","gallery":["https://media.forgecdn.net/attachments/1.png"]}}}"#;
    let (api, site) = serve(200, body).await;

    let project = api.content_project("app-token", 328085).await.unwrap();

    assert_eq!(project.project.name, "Create");
    assert!(project.project.latest_files.is_empty());
    assert_eq!(project.description.as_deref(), Some("<p>Hi</p>"));
    assert_eq!(project.downloads, Some(123));
    assert_eq!(project.categories, ["Technology", "Decoration"]);
    assert!(project
        .links
        .source
        .as_deref()
        .unwrap()
        .ends_with("/Create"));
    assert_eq!(project.links.issues, None);
    assert_eq!(
        project.created_at.as_deref(),
        Some("2019-01-01T00:00:00.000Z")
    );
    assert_eq!(project.gallery.len(), 1);
    let request = sent(&site).remove(0);
    assert!(request.starts_with("GET /api/launcher/content/projects/328085 "));

    let bare = r#"{"success":true,"data":{"project":{"source":"curseforge","id":"1","slug":"one","kind":"mod","name":"One","summary":null,"author":null,"iconUrl":null,"url":"https://www.curseforge.com/minecraft/mc-mods/one","description":null,"updatedAt":"2026-09-01T10:00:00.000Z"}}}"#;
    let (api, _request) = serve(200, bare).await;

    let project = api.content_project("app-token", 1).await.unwrap();

    assert_eq!(project.description, None);
    assert_eq!(project.downloads, None);
    assert!(project.categories.is_empty());
    assert_eq!(project.links, ContentLinks::default());
    assert_eq!(project.created_at, None);
    assert!(project.gallery.is_empty());
}

#[tokio::test]
async fn a_changelog_is_asked_for_with_its_project_and_may_be_none() {
    let body = r#"{"success":true,"data":{"changelog":"<p>Fixed</p>"}}"#;
    let (api, site) = serve(200, body).await;

    let changelog = api
        .content_changelog("app-token", 328085, 6641610)
        .await
        .unwrap();

    assert_eq!(changelog.as_deref(), Some("<p>Fixed</p>"));
    let request = sent(&site).remove(0);
    assert!(
        request.starts_with("GET /api/launcher/content/files/6641610/changelog?projectId=328085 "),
        "{request}"
    );

    let none = r#"{"success":true,"data":{"changelog":null}}"#;
    let (api, _request) = serve(200, none).await;
    let changelog = api.content_changelog("app-token", 1, 2).await.unwrap();
    assert_eq!(changelog, None);
}

#[tokio::test]
async fn missing_file_keeps_the_code_of_the_app() {
    let body = r#"{"success":false,"message":"CurseForge has no such file of a mod, resource pack or shader","error":{"message":"x","statusCode":404,"code":"FILE_NOT_FOUND"}}"#;
    let (api, _request) = serve(404, body).await;

    let error = api.content_file("app-token", 1).await.unwrap_err();

    assert_eq!(error.code(), Some(ErrorCode::FileNotFound));
}

#[test]
fn kinds_loaders_and_release_types_round_trip_by_name() {
    for (kind, name) in [
        (ContentKind::Mod, "mod"),
        (ContentKind::Resourcepack, "resourcepack"),
        (ContentKind::Shader, "shader"),
        (ContentKind::Modpack, "modpack"),
        (ContentKind::Other("datapack".into()), "datapack"),
    ] {
        assert_eq!(ContentKind::named(name), kind);
        assert_eq!(kind.name(), name);
        assert_eq!(
            kind.has_loader(),
            matches!(kind, ContentKind::Mod | ContentKind::Modpack)
        );
        assert_eq!(
            kind.folder().is_some(),
            !matches!(kind, ContentKind::Modpack | ContentKind::Other(_))
        );
        assert_eq!(serde_json::to_string(&kind).unwrap(), format!("\"{name}\""));
        assert_eq!(
            serde_json::from_str::<ContentKind>(&format!("\"{name}\"")).unwrap(),
            kind
        );
    }
    for (loader, name) in [
        (ContentLoader::Neoforge, "neoforge"),
        (ContentLoader::Forge, "forge"),
        (ContentLoader::Fabric, "fabric"),
        (ContentLoader::Quilt, "quilt"),
        (ContentLoader::Other("liteloader".into()), "liteloader"),
    ] {
        assert_eq!(ContentLoader::named(name), loader);
        assert_eq!(loader.name(), name);
        assert_eq!(
            serde_json::from_str::<ContentLoader>(&format!("\"{name}\"")).unwrap(),
            loader
        );
    }
    assert_eq!(
        ContentLoader::Quilt.loads(),
        [ContentLoader::Quilt, ContentLoader::Fabric]
    );
    assert_eq!(ContentLoader::Fabric.loads(), [ContentLoader::Fabric]);
    for (release_type, name) in [
        (ReleaseType::Release, "release"),
        (ReleaseType::Beta, "beta"),
        (ReleaseType::Alpha, "alpha"),
        (ReleaseType::Other("preview".into()), "preview"),
    ] {
        assert_eq!(ReleaseType::named(name), release_type);
        assert_eq!(
            serde_json::from_str::<ReleaseType>(&format!("\"{name}\"")).unwrap(),
            release_type
        );
    }
}

#[test]
fn page_is_clamped_to_what_a_site_accepts_and_knows_its_offset() {
    let page = ContentPage {
        page: 3,
        limit: 500,
    }
    .clamped();
    assert_eq!(page, ContentPage { page: 3, limit: 50 });
    assert_eq!(page.offset(), 150);
    assert_eq!(ContentPage { page: 0, limit: 0 }.clamped().limit, 1);
    assert_eq!(
        ContentPage {
            page: u32::MAX,
            limit: 50
        }
        .offset(),
        u64::from(u32::MAX) * 50
    );
}

#[test]
fn query_values_are_encoded_for_the_address() {
    let path = with_query("/p", &[("query", "a b&c=d"), ("kind", "mod")]);
    assert_eq!(path, "/p?query=a+b%26c%3Dd&kind=mod");
    assert_eq!(with_query("/p", &[]), "/p");
}
