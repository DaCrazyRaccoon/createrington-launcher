use std::time::{Instant, UNIX_EPOCH};

use launcher_api::{
    ContentAge, ContentEnvironment, ContentFilters, ContentSort, PackFileSource, Pagination,
    ReleaseType,
};

use super::{
    search::updated_facet,
    versions::{Hashes, VersionFile},
    *,
};
use crate::testing::{lines_of, Site};

const SEARCH: &str = r#"{"hits":[
        {"project_id":"AANobbMI","project_type":"mod","slug":"sodium","author":"jellysquid3","title":"Sodium","description":"A high-performance rendering engine.","categories":["neoforge","optimization"],"downloads":238232231,"icon_url":"https://cdn.modrinth.com/data/AANobbMI/icon_96.webp"},
        {"project_id":"1KVo5zza","project_type":"modpack","slug":"fabulously-optimized","author":"robotkoer","title":"Fabulously Optimized","description":"","downloads":1,"icon_url":null}
    ],"offset":40,"limit":20,"total_hits":21169}"#;
const PROJECT: &str = r#"{"id":"AANobbMI","slug":"sodium","project_type":"mod","team":"4reLOAKe","title":"Sodium","description":"A high-performance rendering engine.","body":"**Latest News**","published":"2021-01-03T00:53:34.185936Z","updated":"2026-09-20T21:27:09.277251Z","license":{"id":"LicenseRef-Polyform-Shield-1.0.0","name":"","url":"https://example.com/LICENSE.md"},"downloads":238575528,"followers":41513,"categories":["optimization"],"additional_categories":["utility"],"icon_url":"https://cdn.modrinth.com/data/AANobbMI/icon_96.webp","issues_url":"https://github.com/CaffeineMC/sodium/issues","source_url":"https://github.com/CaffeineMC/sodium","wiki_url":null,"discord_url":"https://caffeinemc.net/discord","gallery":[{"url":"https://cdn.modrinth.com/data/AANobbMI/images/one.webp","featured":true},{"url":"https://cdn.modrinth.com/data/AANobbMI/images/two.webp","featured":false}]}"#;
const PACK_PROJECT: &str = r#"{"id":"HVnmMxH1","slug":"faithful","project_type":"resourcepack","title":"Faithful 32x","description":"Double resolution","icon_url":null,"categories":[],"gallery":[]}"#;
const MODPACK_PROJECT: &str = r#"{"id":"1KVo5zza","slug":"fabulously-optimized","project_type":"modpack","title":"Fabulously Optimized","description":"","icon_url":null,"categories":[],"gallery":[]}"#;
const DEPENDENCY_VERSION: &str = r#"{"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"someVers","project_id":"ByVersio","name":"Needed 1.0","version_number":"1.0","changelog":null,"date_published":null,"downloads":1,"version_type":"release","files":[],"dependencies":[]}"#;
const VERSIONS: &str = r#"[
        {"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"uMOpc5uV","project_id":"AANobbMI","name":"Sodium 0.8.13 for NeoForge 1.21.1","version_number":"mc1.21.1-0.8.13-neoforge","changelog":"Fixes.","date_published":"2026-08-28T20:55:02.593669Z","downloads":984336,"version_type":"release","files":[
            {"hashes":{"sha512":"4f53","sha1":"1757289be21ed18db5b0d90703fa3db1b2de5693"},"url":"https://cdn.modrinth.com/data/AANobbMI/versions/uMOpc5uV/sodium-neoforge-0.8.13%2Bmc1.21.1.jar","filename":"sodium-neoforge-0.8.13+mc1.21.1.jar","primary":true,"size":1292934},
            {"hashes":{"sha512":"0000","sha1":"0000000000000000000000000000000000000000"},"url":"https://cdn.modrinth.com/sources.jar","filename":"sodium-sources.jar","primary":false,"size":1}
        ],"dependencies":[
            {"version_id":null,"project_id":"P7dR8mSH","file_name":null,"dependency_type":"required"},
            {"version_id":null,"project_id":"EE4vxUHj","file_name":null,"dependency_type":"optional"},
            {"version_id":null,"project_id":"Bh37bMuy","file_name":null,"dependency_type":"embedded"},
            {"version_id":"someVers","project_id":null,"file_name":null,"dependency_type":"required"}
        ]},
        {"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"jfHZ5pyN","project_id":"AANobbMI","name":"Sodium 0.8.13-beta.2","version_number":"beta","changelog":"","date_published":"2026-08-07T00:00:00Z","downloads":10,"version_type":"beta","files":[
            {"hashes":{"sha512":"4f53","sha1":"af462fb82fb1f565397aa2709076413382578bc7"},"url":"https://cdn.modrinth.com/beta.jar","filename":"sodium-beta.jar","primary":false,"size":7}
        ],"dependencies":[]},
        {"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"noFiles0","project_id":"AANobbMI","name":"Broken","version_number":"x","changelog":null,"date_published":null,"downloads":0,"version_type":"alpha","files":[],"dependencies":[]}
    ]"#;

fn modrinth(site: &Site) -> Modrinth {
    Modrinth::at(&site.url("")).unwrap()
}

fn query(text: &str, kind: ContentKind) -> ContentQuery {
    ContentQuery {
        text: text.into(),
        kind,
        target: ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: Some(ContentLoader::Neoforge),
        },
        filters: ContentFilters::default(),
        page: ContentPage { page: 2, limit: 20 },
    }
}

#[tokio::test]
async fn search_asks_with_facets_and_names_the_launcher() {
    let site = Site::open().await;
    site.page("/search", SEARCH);

    let found = modrinth(&site)
        .search(&query("sodium", ContentKind::Mod))
        .await
        .unwrap();

    assert_eq!(found.projects.len(), 1, "the modpack is not content");
    let sodium = &found.projects[0];
    assert_eq!(sodium.project.source, ProjectSource::Modrinth);
    assert_eq!(sodium.project.id, "AANobbMI");
    assert_eq!(sodium.project.slug, "sodium");
    assert_eq!(sodium.project.kind, ContentKind::Mod);
    assert_eq!(sodium.project.name, "Sodium");
    assert_eq!(
        sodium.project.summary.as_deref(),
        Some("A high-performance rendering engine.")
    );
    assert_eq!(sodium.project.author.as_deref(), Some("jellysquid3"));
    assert!(sodium
        .project
        .icon_url
        .as_deref()
        .unwrap()
        .ends_with(".webp"));
    assert_eq!(sodium.project.url, "https://modrinth.com/mod/sodium");
    assert_eq!(sodium.downloads, 238232231);
    assert_eq!(
        found.pagination,
        Pagination {
            page: 2,
            limit: 20,
            total: 21169,
            total_pages: 1059
        }
    );
    let targets = lines_of(&site);
    assert_eq!(
        targets,
        [
            r#"GET /search?query=sodium&facets=[["project_type:mod"],["versions:1.21.1"],["categories:neoforge"]]&index=relevance&offset=40&limit=20"#
        ]
    );
    let head = &site.requests()[0].head;
    let user_agent = head
        .lines()
        .find_map(|line| line.strip_prefix("user-agent: "))
        .expect("a User-Agent is sent");
    assert!(
        user_agent.starts_with("matejhozlar/createrington-launcher/0.")
            && user_agent.ends_with(" (createrington.com)"),
        "{user_agent}"
    );
}

#[tokio::test]
async fn search_without_text_lists_the_most_downloaded_and_a_pack_has_no_loader() {
    let site = Site::open().await;
    site.page("/search", SEARCH);

    modrinth(&site)
        .search(&query("", ContentKind::Resourcepack))
        .await
        .unwrap();

    assert_eq!(
        lines_of(&site),
        [
            r#"GET /search?query=&facets=[["project_type:resourcepack"],["versions:1.21.1"]]&index=downloads&offset=40&limit=20"#
        ]
    );
}

fn fit() -> PackFit {
    PackFit {
        loaders: vec![ContentLoader::Neoforge, ContentLoader::Fabric],
        minecraft_versions: vec!["1.21.1".into(), "1.20.1".into()],
    }
}

#[tokio::test]
async fn pack_search_names_every_loader_of_the_fit_in_one_group_and_no_version() {
    let site = Site::open().await;
    site.page("/search", SEARCH);
    let modrinth = modrinth(&site);
    let query = ContentQuery {
        text: "optimized".into(),
        kind: ContentKind::Mod,
        target: ContentTarget::default(),
        filters: ContentFilters {
            categories: vec!["optimization".into()],
            ..ContentFilters::default()
        },
        page: ContentPage::default(),
    };

    let found = modrinth.search_packs(&query, &fit()).await.unwrap();

    assert_eq!(found.projects.len(), 1, "the mod is not a pack");
    assert_eq!(found.projects[0].project.kind, ContentKind::Modpack);
    assert_eq!(
        found.projects[0].project.url,
        "https://modrinth.com/modpack/fabulously-optimized"
    );
    assert_eq!(
        lines_of(&site),
        [
            r#"GET /search?query=optimized&facets=[["project_type:modpack"],["categories:neoforge","categories:fabric"],["categories:optimization"]]&index=relevance&offset=0&limit=20"#
        ]
    );
}

#[tokio::test]
async fn pack_search_narrows_to_the_picked_loader_and_version_within_the_fit() {
    let site = Site::open().await;
    site.page("/search", SEARCH);
    let modrinth = modrinth(&site);
    let query = ContentQuery {
        text: String::new(),
        kind: ContentKind::Modpack,
        target: ContentTarget::default(),
        filters: ContentFilters {
            loader: Some(ContentLoader::Fabric),
            minecraft_version: Some("1.20.1".into()),
            ..ContentFilters::default()
        },
        page: ContentPage::default(),
    };

    modrinth.search_packs(&query, &fit()).await.unwrap();

    assert_eq!(
        lines_of(&site),
        [
            r#"GET /search?query=&facets=[["project_type:modpack"],["categories:fabric"],["versions:1.20.1"]]&index=downloads&offset=0&limit=20"#
        ]
    );

    for filters in [
        ContentFilters {
            loader: Some(ContentLoader::Forge),
            ..ContentFilters::default()
        },
        ContentFilters {
            minecraft_version: Some("1.18.2".into()),
            ..ContentFilters::default()
        },
    ] {
        let outside = ContentQuery {
            filters,
            ..query.clone()
        };
        let found = modrinth.search_packs(&outside, &fit()).await.unwrap();
        assert!(found.projects.is_empty());
        assert_eq!(found.pagination.total, 0);
    }
    assert_eq!(
        lines_of(&site).len(),
        1,
        "a loader or version outside the fit asks nothing"
    );
}

#[test]
fn a_pack_version_fits_by_one_of_its_loaders_and_one_of_its_versions() {
    let version: Version = serde_json::from_str(DEPENDENCY_VERSION).unwrap();
    let mut file = file_of(Version {
        files: vec![VersionFile {
            hashes: Hashes {
                sha1: Some("1757289be21ed18db5b0d90703fa3db1b2de5693".into()),
            },
            url: "https://cdn.modrinth.com/pack.mrpack".into(),
            filename: "pack.mrpack".into(),
            primary: true,
            size: 1,
        }],
        ..version
    })
    .unwrap()
    .file;
    assert!(fit().fits(&file));
    file.loaders = vec![ContentLoader::Forge, ContentLoader::Fabric];
    assert!(fit().fits(&file));
    file.loaders = vec![ContentLoader::Quilt];
    assert!(!fit().fits(&file));
    file.loaders = vec![ContentLoader::Fabric];
    file.game_versions = vec!["1.18.2".into()];
    assert!(!fit().fits(&file));
    file.game_versions = vec!["1.18.2".into(), "1.20.1".into()];
    assert!(fit().fits(&file));
}

#[tokio::test]
async fn filters_become_facets_and_the_sort_its_index() {
    let site = Site::open().await;
    site.page("/search", SEARCH);
    let filtered = |kind, environment| ContentQuery {
        filters: ContentFilters {
            categories: vec!["storage".into(), "utility".into()],
            sort: Some(ContentSort::Newest),
            environment: Some(environment),
            ..ContentFilters::default()
        },
        ..query("chest", kind)
    };

    modrinth(&site)
        .search(&filtered(ContentKind::Mod, ContentEnvironment::Client))
        .await
        .unwrap();
    modrinth(&site)
        .search(&filtered(ContentKind::Mod, ContentEnvironment::Server))
        .await
        .unwrap();
    modrinth(&site)
        .search(&filtered(ContentKind::Shader, ContentEnvironment::Client))
        .await
        .unwrap();

    assert_eq!(
        lines_of(&site),
        [
            r#"GET /search?query=chest&facets=[["project_type:mod"],["versions:1.21.1"],["categories:neoforge"],["categories:storage"],["categories:utility"],["client_side:required","client_side:optional"],["server_side:optional","server_side:unsupported"]]&index=newest&offset=40&limit=20"#,
            r#"GET /search?query=chest&facets=[["project_type:mod"],["versions:1.21.1"],["categories:neoforge"],["categories:storage"],["categories:utility"],["server_side:required","server_side:optional"],["client_side:optional","client_side:unsupported"]]&index=newest&offset=40&limit=20"#,
            r#"GET /search?query=chest&facets=[["project_type:shader"],["versions:1.21.1"],["categories:storage"],["categories:utility"]]&index=newest&offset=40&limit=20"#,
        ]
    );
}

#[tokio::test]
async fn a_license_open_source_and_an_age_become_facets_for_every_kind() {
    let site = Site::open().await;
    site.page("/search", SEARCH);
    let query = ContentQuery {
        filters: ContentFilters {
            license: Some("MIT".into()),
            open_source: true,
            updated_within: Some(ContentAge::Week),
            ..ContentFilters::default()
        },
        ..query("", ContentKind::Resourcepack)
    };

    modrinth(&site).search(&query).await.unwrap();

    let target = &lines_of(&site)[0];
    assert!(
        target.starts_with(r#"GET /search?query=&facets=[["project_type:resourcepack"],["versions:1.21.1"],["license:MIT"],["open_source:true"],["modified_timestamp>="#),
        "{target}"
    );
}

#[tokio::test]
async fn no_more_categories_are_sent_than_curseforge_takes() {
    let site = Site::open().await;
    site.page("/search", SEARCH);
    let query = ContentQuery {
        filters: ContentFilters {
            categories: (1..=12).map(|id| format!("c{id}")).collect(),
            ..ContentFilters::default()
        },
        ..query("", ContentKind::Shader)
    };

    modrinth(&site).search(&query).await.unwrap();

    let target = &lines_of(&site)[0];
    assert!(target.contains(r#"["categories:c10"]"#), "{target}");
    assert!(!target.contains(r#"["categories:c11"]"#), "{target}");
}

#[test]
fn an_age_counts_back_from_now() {
    let now = UNIX_EPOCH + Duration::from_secs(1_800_000_000);
    assert_eq!(
        updated_facet(ContentAge::Week, now),
        "modified_timestamp>=1799395200"
    );
    assert_eq!(
        updated_facet(ContentAge::Year, UNIX_EPOCH),
        "modified_timestamp>=0"
    );
}

#[tokio::test]
async fn categories_are_the_tags_headed_categories_of_the_kind_with_readable_names() {
    let site = Site::open().await;
    site.page(
        "/tag/category",
        r#"[
                {"icon":"<svg></svg>","name":"game-mechanics","project_type":"mod","header":"categories"},
                {"icon":"<svg></svg>","name":"worldgen","project_type":"mod","header":"categories"},
                {"icon":"<svg></svg>","name":"vanilla-like","project_type":"resourcepack","header":"categories"},
                {"icon":"<svg></svg>","name":"128x","project_type":"resourcepack","header":"resolutions"},
                {"icon":"<svg></svg>","name":"bloom","project_type":"shader","header":"features"}
            ]"#,
    );
    let modrinth = modrinth(&site);

    let mods = modrinth.categories(&ContentKind::Mod).await.unwrap();
    let packs = modrinth
        .categories(&ContentKind::Resourcepack)
        .await
        .unwrap();
    let shaders = modrinth.categories(&ContentKind::Shader).await.unwrap();

    let named = |found: &[ContentCategory]| -> Vec<(String, String)> {
        found
            .iter()
            .map(|category| (category.id.clone(), category.name.clone()))
            .collect()
    };
    assert_eq!(
        named(&mods),
        [
            ("game-mechanics".into(), "Game Mechanics".into()),
            ("worldgen".into(), "World Generation".into()),
        ]
    );
    assert_eq!(
        named(&packs),
        [("vanilla-like".into(), "Vanilla-like".into())]
    );
    assert!(shaders.is_empty());
    assert!(mods.iter().all(|category| category.parent_id.is_none()));
}

#[tokio::test]
async fn projects_are_found_by_id_in_one_search_and_unlisted_ones_looked_up() {
    let site = Site::open().await;
    site.page("/search", SEARCH);
    site.page("/projects", format!("[{PACK_PROJECT}]"));

    let found = modrinth(&site)
        .projects(&["HVnmMxH1", "AANobbMI", "1KVo5zza", "AANobbMI", "gone0000"])
        .await
        .unwrap();

    assert_eq!(found.len(), 3);
    assert_eq!(found[0].id, "HVnmMxH1");
    assert_eq!(found[0].kind, ContentKind::Resourcepack);
    assert_eq!(found[0].author, None);
    assert_eq!(found[0].url, "https://modrinth.com/resourcepack/faithful");
    assert_eq!(found[1].id, "AANobbMI");
    assert_eq!(found[1].author.as_deref(), Some("jellysquid3"));
    assert_eq!(found[2].id, "1KVo5zza");
    assert_eq!(found[2].kind, ContentKind::Modpack);
    assert_eq!(
        found[2].url,
        "https://modrinth.com/modpack/fabulously-optimized"
    );
    assert_eq!(
        lines_of(&site),
        [
            r#"GET /search?facets=[["project_id:HVnmMxH1","project_id:AANobbMI","project_id:1KVo5zza","project_id:gone0000"]]&limit=4"#,
            r#"GET /projects?ids=["HVnmMxH1","gone0000"]"#
        ]
    );
}

#[tokio::test]
async fn no_project_is_asked_for_with_no_ids() {
    let site = Site::open().await;

    let found = modrinth(&site).projects(&["", " "]).await.unwrap();

    assert!(found.is_empty());
    assert!(site.requests().is_empty());
}

#[tokio::test]
async fn details_hold_everything_the_site_tells_and_the_author_from_the_listing() {
    let site = Site::open().await;
    site.page("/project/sodium", PROJECT);
    site.page("/search", SEARCH);

    let details = modrinth(&site).project_details("sodium").await.unwrap();

    assert_eq!(details.project.id, "AANobbMI");
    assert_eq!(details.project.author.as_deref(), Some("jellysquid3"));
    assert_eq!(details.description.as_deref(), Some("**Latest News**"));
    assert_eq!(details.downloads, Some(238575528));
    assert_eq!(details.followers, Some(41513));
    assert_eq!(details.categories, ["optimization", "utility"]);
    assert_eq!(
        details.license.as_deref(),
        Some("LicenseRef-Polyform-Shield-1.0.0")
    );
    assert_eq!(
        details.links.source.as_deref(),
        Some("https://github.com/CaffeineMC/sodium")
    );
    assert_eq!(details.links.wiki, None);
    assert!(details.links.discord.is_some() && details.links.issues.is_some());
    assert_eq!(
        details.created_at.as_deref(),
        Some("2021-01-03T00:53:34.185936Z")
    );
    assert!(details.updated_at.is_some());
    assert_eq!(details.gallery.len(), 2);
    assert_eq!(
        lines_of(&site),
        [
            "GET /project/sodium",
            r#"GET /search?facets=[["project_id:AANobbMI"]]&limit=1"#
        ]
    );
}

#[tokio::test]
async fn missing_project_is_not_found() {
    let site = Site::open().await;

    let error = modrinth(&site).project_details("nope").await.unwrap_err();

    assert!(matches!(error, ContentError::NotFound { .. }));
    assert_eq!(*error.site(), ProjectSource::Modrinth);
}

#[tokio::test]
async fn files_are_filtered_by_the_target_paged_and_read_with_their_dependencies() {
    let site = Site::open().await;
    site.page("/project/AANobbMI", PROJECT);
    site.page("/project/AANobbMI/version", VERSIONS);
    site.page("/versions", format!("[{DEPENDENCY_VERSION}]"));
    let target = ContentTarget {
        minecraft_version: Some("1.21.1".into()),
        loader: Some(ContentLoader::Neoforge),
    };
    let modrinth = modrinth(&site);

    let listed = modrinth
        .files("AANobbMI", &target, ContentPage { page: 0, limit: 1 })
        .await
        .unwrap();

    assert_eq!(listed.files.len(), 1);
    assert_eq!(
        listed.pagination,
        Pagination {
            page: 0,
            limit: 1,
            total: 2,
            total_pages: 2
        }
    );
    let file = &listed.files[0];
    assert_eq!(file.source, ProjectSource::Modrinth);
    assert_eq!(file.id, "uMOpc5uV");
    assert_eq!(file.project_id, "AANobbMI");
    assert_eq!(file.file_name, "sodium-neoforge-0.8.13+mc1.21.1.jar");
    assert_eq!(file.size, 1292934);
    assert_eq!(file.sha1, "1757289be21ed18db5b0d90703fa3db1b2de5693");
    assert_eq!(
        file.page_url,
        "https://modrinth.com/project/AANobbMI/version/uMOpc5uV"
    );
    assert_eq!(file.download.served_by, PackFileSource::Modrinth);
    assert!(file
        .download
        .url
        .as_deref()
        .unwrap()
        .ends_with("sodium-neoforge-0.8.13%2Bmc1.21.1.jar"));
    assert_eq!(file.display_name, "Sodium 0.8.13 for NeoForge 1.21.1");
    assert_eq!(file.release_type, ReleaseType::Release);
    assert_eq!(
        file.published_at.as_deref(),
        Some("2026-08-28T20:55:02.593669Z")
    );
    assert_eq!(file.game_versions, ["1.21.1"]);
    assert_eq!(file.loaders, [ContentLoader::Neoforge]);
    assert_eq!(file.downloads, Some(984336));
    assert_eq!(file.changelog.as_deref(), Some("Fixes."));
    assert_eq!(file.dependencies.len(), 3);
    assert_eq!(file.dependencies[0].project_id, "P7dR8mSH");
    assert!(file.dependencies[0].required);
    assert_eq!(file.dependencies[1].project_id, "EE4vxUHj");
    assert!(!file.dependencies[1].required);
    assert_eq!(
        file.dependencies[2].project_id, "ByVersio",
        "a dependency named by a version is looked up"
    );
    assert!(file.dependencies[2].required);
    assert_eq!(
        lines_of(&site),
        [
            "GET /project/AANobbMI",
            r#"GET /project/AANobbMI/version?game_versions=["1.21.1"]&loaders=["neoforge"]"#,
            r#"GET /versions?ids=["someVers"]"#
        ]
    );

    let second = modrinth
        .files("AANobbMI", &target, ContentPage { page: 1, limit: 1 })
        .await
        .unwrap();

    let beta = &second.files[0];
    assert_eq!(beta.id, "jfHZ5pyN");
    assert_eq!(beta.release_type, ReleaseType::Beta);
    assert_eq!(beta.file_name, "sodium-beta.jar", "the only file is taken");
    assert_eq!(beta.changelog, None);
    assert_eq!(
        site.requests().len(),
        3,
        "the next page comes from the last listing"
    );

    let other_target = ContentTarget::default();
    modrinth
        .files("AANobbMI", &other_target, ContentPage::default())
        .await
        .unwrap();
    assert_eq!(
        lines_of(&site)[3..],
        [
            "GET /project/AANobbMI".to_owned(),
            "GET /project/AANobbMI/version".to_owned(),
            r#"GET /versions?ids=["someVers"]"#.to_owned(),
        ],
        "another target is listed anew"
    );
}

#[tokio::test]
async fn a_dependency_whose_version_is_gone_is_left_out() {
    let site = Site::open().await;
    let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
    site.page("/version/uMOpc5uV", versions[0].to_string());
    site.page("/versions", "[]");

    let file = modrinth(&site).file("uMOpc5uV").await.unwrap();

    assert_eq!(file.dependencies.len(), 2);
    assert_eq!(
        lines_of(&site),
        ["GET /version/uMOpc5uV", r#"GET /versions?ids=["someVers"]"#]
    );
}

#[tokio::test]
async fn files_of_a_project_of_an_unknown_kind_are_not_listed_but_a_modpacks_are() {
    let site = Site::open().await;
    site.page(
        "/project/plugin00",
        MODPACK_PROJECT
            .replace("1KVo5zza", "plugin00")
            .replace("\"modpack\"", "\"plugin\""),
    );
    site.page("/project/1KVo5zza", MODPACK_PROJECT);
    site.page("/project/1KVo5zza/version", "[]");

    let error = modrinth(&site)
        .files(
            "plugin00",
            &ContentTarget::default(),
            ContentPage::default(),
        )
        .await
        .unwrap_err();

    assert!(matches!(error, ContentError::NotFound { .. }));
    assert_eq!(site.requests().len(), 1);

    let listed = modrinth(&site)
        .files(
            "1KVo5zza",
            &ContentTarget::default(),
            ContentPage::default(),
        )
        .await
        .unwrap();

    assert!(listed.files.is_empty());
    assert_eq!(lines_of(&site)[2], "GET /project/1KVo5zza/version");
}

#[tokio::test]
async fn an_id_that_is_not_modrinths_names_nothing_without_a_request() {
    let site = Site::open().await;
    site.page("/search", SEARCH);
    let modrinth = modrinth(&site);

    for id in ["x/version", "a?b=c", "", ".", "..", "a#b", "%2F", "a b"] {
        let details = modrinth.project_details(id).await.unwrap_err();
        assert!(matches!(details, ContentError::NotFound { .. }), "{id:?}");
        let files = modrinth
            .files(id, &ContentTarget::default(), ContentPage::default())
            .await
            .unwrap_err();
        assert!(matches!(files, ContentError::NotFound { .. }), "{id:?}");
        let file = modrinth.file(id).await.unwrap_err();
        assert!(matches!(file, ContentError::NotFound { .. }), "{id:?}");
    }
    assert!(site.requests().is_empty());

    let found = modrinth.projects(&["a/b", "AANobbMI"]).await.unwrap();
    assert_eq!(found.len(), 1);
    assert_eq!(
        lines_of(&site),
        [r#"GET /search?facets=[["project_id:AANobbMI"]]&limit=1"#]
    );
}

#[tokio::test]
async fn pages_are_asked_for_within_what_a_site_accepts() {
    let site = Site::open().await;
    site.page("/search", SEARCH);
    let mut query = query("sodium", ContentKind::Mod);
    query.page = ContentPage {
        page: 1,
        limit: 500,
    };

    let found = modrinth(&site).search(&query).await.unwrap();

    assert_eq!(found.pagination.limit, 50);
    assert!(lines_of(&site)[0].ends_with("&offset=50&limit=50"));
}

#[tokio::test]
async fn a_page_far_beyond_the_end_is_empty_instead_of_a_panic() {
    let site = Site::open().await;
    site.page("/project/AANobbMI", PROJECT);
    site.page("/project/AANobbMI/version", "[]");

    let listed = modrinth(&site)
        .files(
            "AANobbMI",
            &ContentTarget::default(),
            ContentPage {
                page: u32::MAX,
                limit: 50,
            },
        )
        .await
        .unwrap();

    assert!(listed.files.is_empty());
    assert_eq!(listed.pagination.page, u32::MAX);
}

#[tokio::test]
async fn files_of_a_resource_pack_are_not_filtered_by_a_loader() {
    let site = Site::open().await;
    site.page("/project/faithful", PACK_PROJECT);
    site.page("/project/HVnmMxH1/version", "[]");
    let target = ContentTarget {
        minecraft_version: Some("1.21.1".into()),
        loader: Some(ContentLoader::Neoforge),
    };

    let listed = modrinth(&site)
        .files("faithful", &target, ContentPage::default())
        .await
        .unwrap();

    assert!(listed.files.is_empty());
    assert_eq!(listed.pagination.total_pages, 0);
    assert_eq!(
        lines_of(&site)[1],
        r#"GET /project/HVnmMxH1/version?game_versions=["1.21.1"]"#
    );
}

#[tokio::test]
async fn mods_for_quilt_are_asked_for_quilt_or_fabric_and_a_quilt_modpack_for_quilt_alone() {
    let site = Site::open().await;
    site.page("/search", SEARCH);
    site.page("/project/AANobbMI", PROJECT);
    site.page("/project/AANobbMI/version", "[]");
    site.page("/project/1KVo5zza", MODPACK_PROJECT);
    site.page("/project/1KVo5zza/version", "[]");
    let target = ContentTarget {
        minecraft_version: Some("1.21.1".into()),
        loader: Some(ContentLoader::Quilt),
    };
    let mut search = query("sodium", ContentKind::Mod);
    search.target = target.clone();
    let modrinth = modrinth(&site);

    modrinth.search(&search).await.unwrap();
    modrinth
        .files("AANobbMI", &target, ContentPage::default())
        .await
        .unwrap();
    modrinth
        .files("1KVo5zza", &target, ContentPage::default())
        .await
        .unwrap();

    let targets = lines_of(&site);
    assert_eq!(
        targets[0],
        r#"GET /search?query=sodium&facets=[["project_type:mod"],["versions:1.21.1"],["categories:quilt","categories:fabric"]]&index=relevance&offset=40&limit=20"#
    );
    assert_eq!(
        targets[2],
        r#"GET /project/AANobbMI/version?game_versions=["1.21.1"]&loaders=["quilt","fabric"]"#
    );
    assert_eq!(
        targets[4],
        r#"GET /project/1KVo5zza/version?game_versions=["1.21.1"]&loaders=["quilt"]"#
    );
}

#[tokio::test]
async fn files_of_a_missing_project_are_not_found() {
    let site = Site::open().await;

    let error = modrinth(&site)
        .files("nope", &ContentTarget::default(), ContentPage::default())
        .await
        .unwrap_err();

    assert!(matches!(error, ContentError::NotFound { .. }));
    assert_eq!(site.requests().len(), 1);
}

#[tokio::test]
async fn one_file_is_read_by_its_version_id() {
    let site = Site::open().await;
    let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
    site.page("/version/uMOpc5uV", versions[0].to_string());
    site.page("/version/noFiles0", versions[2].to_string());

    let file = modrinth(&site).file("uMOpc5uV").await.unwrap();
    assert_eq!(file.id, "uMOpc5uV");
    assert_eq!(file.sha1, "1757289be21ed18db5b0d90703fa3db1b2de5693");

    let without_files = modrinth(&site).file("noFiles0").await.unwrap_err();
    assert!(matches!(without_files, ContentError::NotFound { .. }));
    let missing = modrinth(&site).file("zzzzzzzz").await.unwrap_err();
    assert!(matches!(missing, ContentError::NotFound { .. }));
}

#[tokio::test]
async fn a_file_asked_for_by_its_hash_is_the_one_of_the_version_that_carries_it() {
    let site = Site::open().await;
    let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
    site.page("/version/uMOpc5uV", versions[0].to_string());
    const PRIMARY: &str = "1757289be21ed18db5b0d90703fa3db1b2de5693";
    const SOURCES: &str = "0000000000000000000000000000000000000000";
    let modrinth = modrinth(&site);

    let second = modrinth.file_carrying("uMOpc5uV", SOURCES).await.unwrap();
    let second = second.expect("the file with the hash");
    assert_eq!(second.id, "uMOpc5uV");
    assert_eq!(second.file_name, "sodium-sources.jar");
    assert_eq!(second.sha1, SOURCES);
    assert_eq!(
        second.download.url.as_deref(),
        Some("https://cdn.modrinth.com/sources.jar")
    );
    assert_eq!(
        second.dependencies,
        modrinth.file("uMOpc5uV").await.unwrap().dependencies,
        "the dependencies are the version's, whichever file is asked for"
    );

    let primary = modrinth
        .file_carrying("uMOpc5uV", &PRIMARY.to_ascii_uppercase())
        .await
        .unwrap();
    assert_eq!(primary.map(|file| file.sha1).as_deref(), Some(PRIMARY));
    let no_such_file = modrinth
        .file_carrying("uMOpc5uV", "af462fb82fb1f565397aa2709076413382578bc7")
        .await
        .unwrap();
    assert_eq!(no_such_file, None);
    let missing = modrinth.file_carrying("zzzzzzzz", SOURCES).await;
    assert!(matches!(missing, Err(ContentError::NotFound { .. })));
    let malformed = modrinth.file_carrying("../x", SOURCES).await;
    assert!(matches!(malformed, Err(ContentError::NotFound { .. })));
}

#[tokio::test]
async fn files_are_read_by_their_version_ids_at_once_and_answered_in_the_order_asked() {
    let site = Site::open().await;
    let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
    site.page(
        "/versions",
        serde_json::Value::Array(vec![versions[2].clone(), versions[0].clone()]).to_string(),
    );

    let files = modrinth(&site)
        .files_by_id(&["uMOpc5uV", "noFiles0", "uMOpc5uV", "bad id!", "zzzzzzzz"])
        .await
        .unwrap();

    assert_eq!(files.len(), 1, "a version without a file is left out");
    assert_eq!(files[0].id, "uMOpc5uV");
    assert_eq!(files[0].dependencies.len(), 2);
    let requests = lines_of(&site);
    assert_eq!(requests.len(), 2);
    assert_eq!(
        requests[0], r#"GET /versions?ids=["uMOpc5uV","noFiles0","zzzzzzzz"]"#,
        "each ID once, a malformed one never"
    );
    assert_eq!(requests[1], r#"GET /versions?ids=["someVers"]"#);
    assert!(modrinth(&site).files_by_id(&[]).await.unwrap().is_empty());
    assert_eq!(site.requests().len(), 2, "nothing is asked for no IDs");
}

#[tokio::test]
async fn dependencies_named_by_version_are_looked_up_in_one_batch() {
    let site = Site::open().await;
    let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
    let naming = |id: &str, needed: &[&str]| {
        let mut version = versions[0].clone();
        version["id"] = id.into();
        version["dependencies"] = needed
            .iter()
            .map(|needed| {
                serde_json::json!({
                    "version_id": needed,
                    "project_id": null,
                    "file_name": null,
                    "dependency_type": "required"
                })
            })
            .collect();
        version
    };
    let listed = serde_json::Value::Array(vec![
        naming("aaaaaaaa", &["someVers", "gone0000"]),
        naming("bbbbbbbb", &["someVers", "otherVer"]),
        naming("cccccccc", &["otherVer", "bad id!"]),
    ]);
    let mut other: serde_json::Value = serde_json::from_str(DEPENDENCY_VERSION).unwrap();
    other["id"] = "otherVer".into();
    other["project_id"] = "OtherPrj".into();
    let needed: serde_json::Value = serde_json::from_str(DEPENDENCY_VERSION).unwrap();
    site.page(
        "/versions?ids=%5B%22aaaaaaaa%22%2C%22bbbbbbbb%22%2C%22cccccccc%22%5D",
        listed.to_string(),
    );
    site.page(
        "/versions",
        serde_json::Value::Array(vec![needed, other]).to_string(),
    );

    let files = modrinth(&site)
        .files_by_id(&["aaaaaaaa", "bbbbbbbb", "cccccccc"])
        .await
        .unwrap();

    let projects = |file: &ContentFile| {
        file.dependencies
            .iter()
            .map(|dependency| dependency.project_id.clone())
            .collect::<Vec<_>>()
    };
    assert_eq!(files.len(), 3);
    assert_eq!(
        projects(&files[0]),
        ["ByVersio"],
        "a gone version is left out"
    );
    assert_eq!(projects(&files[1]), ["ByVersio", "OtherPrj"]);
    assert_eq!(projects(&files[2]), ["OtherPrj"]);
    let requests = lines_of(&site);
    assert_eq!(
        requests.len(),
        2,
        "the dependencies of every file are asked for at once"
    );
    assert_eq!(
        requests[1], r#"GET /versions?ids=["someVers","gone0000","otherVer"]"#,
        "each version once, a malformed one never"
    );
}

#[tokio::test]
async fn a_page_of_files_looks_up_the_dependencies_of_its_own_files_alone() {
    let site = Site::open().await;
    let mut versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
    versions[1]["dependencies"] = serde_json::json!([
        {"version_id": "otherVer", "project_id": null, "file_name": null, "dependency_type": "required"}
    ]);
    site.page("/project/AANobbMI", PROJECT);
    site.page(
        "/project/AANobbMI/version",
        serde_json::Value::Array(versions).to_string(),
    );
    site.page("/versions", format!("[{DEPENDENCY_VERSION}]"));
    let modrinth = modrinth(&site);
    let target = ContentTarget::default();

    for page in [0, 1] {
        modrinth
            .files("AANobbMI", &target, ContentPage { page, limit: 1 })
            .await
            .unwrap();
    }

    assert_eq!(
        lines_of(&site),
        [
            "GET /project/AANobbMI",
            "GET /project/AANobbMI/version",
            r#"GET /versions?ids=["someVers"]"#,
            r#"GET /versions?ids=["otherVer"]"#,
        ],
        "each page asks for the versions its own files name, the listing is asked once"
    );
}

fn naming_by_version(id: &str, first: usize, count: usize) -> serde_json::Value {
    let mut version = serde_json::from_str::<Vec<serde_json::Value>>(VERSIONS).unwrap()[0].clone();
    version["id"] = id.into();
    version["dependencies"] = (first..first + count)
        .map(|at| {
            serde_json::json!({
                "version_id": format!("v{at:07}"),
                "project_id": null,
                "file_name": null,
                "dependency_type": "required"
            })
        })
        .collect();
    version
}

#[tokio::test]
async fn a_version_has_no_more_than_a_hundred_dependencies_named_by_version_looked_up() {
    let site = Site::open().await;
    site.page(
        "/version/uMOpc5uV",
        naming_by_version("uMOpc5uV", 0, 1000).to_string(),
    );
    site.page("/versions", "[]");

    modrinth(&site).file("uMOpc5uV").await.unwrap();

    let requests = lines_of(&site);
    assert_eq!(
        requests.len(),
        2,
        "one request for the version, one for its dependencies"
    );
    assert!(
        requests[1].ends_with(r#","v0000099"]"#),
        "the last one asked is the hundredth: {}",
        requests[1]
    );
}

#[tokio::test]
async fn a_page_of_files_has_no_more_than_three_hundred_dependencies_named_by_version_looked_up() {
    let site = Site::open().await;
    let listed: Vec<serde_json::Value> = ["aaaaaaaa", "bbbbbbbb", "cccccccc", "dddddddd"]
        .iter()
        .enumerate()
        .map(|(at, id)| naming_by_version(id, at * 100, 100))
        .collect();
    site.page("/project/AANobbMI", PROJECT);
    site.page(
        "/project/AANobbMI/version",
        serde_json::Value::Array(listed).to_string(),
    );
    site.page("/versions", "[]");

    modrinth(&site)
        .files(
            "AANobbMI",
            &ContentTarget::default(),
            ContentPage { page: 0, limit: 4 },
        )
        .await
        .unwrap();

    let requests = lines_of(&site);
    assert_eq!(
        requests.len(),
        5,
        "the listing, then three batches: {requests:?}"
    );
    assert!(requests[4].ends_with(r#","v0000299"]"#), "{}", requests[4]);
}

#[tokio::test]
async fn files_asked_for_by_id_keep_every_dependency_they_name_by_version() {
    let site = Site::open().await;
    let ids = ["aaaaaaaa", "bbbbbbbb", "cccccccc", "dddddddd"];
    let listed: Vec<serde_json::Value> = ids
        .iter()
        .enumerate()
        .map(|(at, id)| naming_by_version(id, at * 100, 100))
        .collect();
    site.page(
        "/versions?ids=%5B%22aaaaaaaa%22%2C%22bbbbbbbb%22%2C%22cccccccc%22%2C%22dddddddd%22%5D",
        serde_json::Value::Array(listed).to_string(),
    );
    site.page("/versions", "[]");

    let files = modrinth(&site).files_by_id(&ids).await.unwrap();

    assert_eq!(files.len(), 4);
    let requests = lines_of(&site);
    assert_eq!(
        requests.len(),
        5,
        "the files, then four batches: {requests:?}"
    );
    assert!(requests[4].ends_with(r#","v0000399"]"#), "{}", requests[4]);
}

#[tokio::test]
async fn a_changelog_is_read_from_the_version_of_its_project_alone() {
    let site = Site::open().await;
    let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
    site.page("/version/uMOpc5uV", versions[0].to_string());
    site.page("/version/jfHZ5pyN", versions[1].to_string());
    let modrinth = modrinth(&site);

    let changelog = modrinth.changelog("AANobbMI", "uMOpc5uV").await.unwrap();
    assert_eq!(changelog.as_deref(), Some("Fixes."));
    let empty = modrinth.changelog("AANobbMI", "jfHZ5pyN").await.unwrap();
    assert_eq!(empty, None);

    let of_another = modrinth
        .changelog("HVnmMxH1", "uMOpc5uV")
        .await
        .unwrap_err();
    assert!(matches!(of_another, ContentError::NotFound { .. }));
    let odd = modrinth.changelog("AANobbMI", "../x").await.unwrap_err();
    assert!(matches!(odd, ContentError::NotFound { .. }));
    let requests = site.requests();
    assert_eq!(
        requests
            .iter()
            .filter(|request| request.target.contains("/version/"))
            .count(),
        3,
        "no dependency is asked for, and an odd ID goes nowhere"
    );
}

#[tokio::test]
async fn newest_versions_are_asked_by_hash_at_once_and_only_a_newer_one_is_named() {
    let site = Site::open().await;
    let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
    let answer = serde_json::json!({
        "aaaa": versions[0],
        "bbbb": versions[1],
        "cccc": versions[2],
    });
    site.page("/version_files/update", answer.to_string());
    let installed = |file_id: &str, sha1: &str, kind: ContentKind| InstalledContent {
        project_id: "AANobbMI".into(),
        file_id: file_id.into(),
        sha1: sha1.into(),
        kind,
    };
    let target = ContentTarget {
        minecraft_version: Some("1.21.1".into()),
        loader: Some(ContentLoader::Neoforge),
    };

    let newest = modrinth(&site)
        .newest(
            &[
                installed("oldVersi", "aaaa", ContentKind::Mod),
                installed("jfHZ5pyN", "bbbb", ContentKind::Mod),
                installed("older000", "cccc", ContentKind::Mod),
                installed("unknown0", "dddd", ContentKind::Mod),
                installed("packVers", "aaaa", ContentKind::Resourcepack),
            ],
            &target,
            ReleaseLevel::Alpha,
        )
        .await
        .unwrap();

    assert_eq!(
        newest,
        [
            NewestFile {
                project_id: "AANobbMI".into(),
                installed_id: "oldVersi".into(),
                file_id: "uMOpc5uV".into(),
                file_name: "sodium-neoforge-0.8.13+mc1.21.1.jar".into(),
                version: Some("mc1.21.1-0.8.13-neoforge".into()),
            },
            NewestFile {
                project_id: "AANobbMI".into(),
                installed_id: "packVers".into(),
                file_id: "uMOpc5uV".into(),
                file_name: "sodium-neoforge-0.8.13+mc1.21.1.jar".into(),
                version: Some("mc1.21.1-0.8.13-neoforge".into()),
            },
        ]
    );
    assert_eq!(
        lines_of(&site),
        ["POST /version_files/update", "POST /version_files/update"]
    );
    assert!(modrinth(&site)
        .newest(&[], &target, ReleaseLevel::Release)
        .await
        .unwrap()
        .is_empty());
    assert_eq!(lines_of(&site).len(), 2);
}

#[tokio::test]
async fn a_file_above_the_level_is_not_offered_an_older_one_that_meets_it() {
    let site = Site::open().await;
    let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
    let mut newer_beta = versions[1].clone();
    newer_beta["id"] = serde_json::json!("newBeta0");
    newer_beta["date_published"] = serde_json::json!("2026-09-01T00:00:00Z");
    site.page(
        "/version_files/update",
        serde_json::json!({ "aaaa": versions[0], "bbbb": versions[0] }).to_string(),
    );
    site.page(
        "/version_files",
        serde_json::json!({ "aaaa": newer_beta, "bbbb": versions[1] }).to_string(),
    );
    let installed = |file_id: &str, sha1: &str| InstalledContent {
        project_id: "AANobbMI".into(),
        file_id: file_id.into(),
        sha1: sha1.into(),
        kind: ContentKind::Mod,
    };
    let target = ContentTarget {
        minecraft_version: Some("1.21.1".into()),
        loader: Some(ContentLoader::Neoforge),
    };

    let newest = modrinth(&site)
        .newest(
            &[installed("newBeta0", "aaaa"), installed("jfHZ5pyN", "bbbb")],
            &target,
            ReleaseLevel::Release,
        )
        .await
        .unwrap();

    let offered: Vec<(&str, &str)> = newest
        .iter()
        .map(|file| (file.installed_id.as_str(), file.file_id.as_str()))
        .collect();
    assert_eq!(offered, [("jfHZ5pyN", "uMOpc5uV")]);
    assert_eq!(
        lines_of(&site),
        ["POST /version_files/update", "POST /version_files"]
    );
}

#[tokio::test]
async fn files_are_identified_by_hash_at_once_as_the_file_that_carries_the_hash() {
    let site = Site::open().await;
    let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
    const PRIMARY: &str = "1757289be21ed18db5b0d90703fa3db1b2de5693";
    const SOURCES: &str = "0000000000000000000000000000000000000000";
    const BETA: &str = "af462fb82fb1f565397aa2709076413382578bc7";
    const STRAY: &str = "aaaa";
    let answer = serde_json::json!({
        PRIMARY: versions[0],
        SOURCES: versions[0],
        BETA: versions[1],
        STRAY: versions[2],
    });
    site.page("/version_files", answer.to_string());
    site.page("/versions", format!("[{DEPENDENCY_VERSION}]"));
    site.page("/search", SEARCH);
    let hashed = |sha1: &str| HashedFile {
        sha1: sha1.into(),
        fingerprint: 1,
    };

    let identified = modrinth(&site)
        .identify(&[
            hashed(PRIMARY),
            hashed("dddd"),
            hashed(SOURCES),
            hashed(BETA),
            hashed(STRAY),
            hashed(""),
        ])
        .await
        .unwrap();

    assert_eq!(identified.len(), 3);
    assert_eq!(identified[0].sha1, PRIMARY);
    assert_eq!(identified[0].project.name, "Sodium");
    assert_eq!(identified[0].file.id, "uMOpc5uV");
    assert_eq!(identified[0].file.sha1, PRIMARY);
    assert_eq!(
        identified[0].version.as_deref(),
        Some("mc1.21.1-0.8.13-neoforge")
    );
    assert_eq!(
        identified[0].file.dependencies.len(),
        3,
        "the dependency named by a version is resolved like for a listed file"
    );
    assert_eq!(identified[1].sha1, SOURCES);
    assert_eq!(identified[1].file.id, "uMOpc5uV");
    assert_eq!(
        identified[1].file.file_name, "sodium-sources.jar",
        "the file that carries the hash, not the primary one"
    );
    assert_eq!(identified[1].file.sha1, SOURCES);
    assert_eq!(identified[2].sha1, BETA);
    assert_eq!(identified[2].file.id, "jfHZ5pyN");
    assert_eq!(identified[2].version.as_deref(), Some("beta"));
    let requests = site.requests();
    assert!(requests[0].head.starts_with("POST /version_files "));
    assert_eq!(
        requests[0].body_text(),
        format!(
            r#"{{"hashes":["{PRIMARY}","dddd","{SOURCES}","{BETA}","{STRAY}"],"algorithm":"sha1"}}"#
        )
    );
    assert!(requests
        .iter()
        .any(|request| request.head.starts_with("GET /search?")));
    let before = site.requests().len();
    assert!(modrinth(&site)
        .identify(&[hashed("")])
        .await
        .unwrap()
        .is_empty());
    assert_eq!(
        site.requests().len(),
        before,
        "nothing is asked for no hashes"
    );
}

#[tokio::test]
async fn server_errors_and_odd_answers_are_told_apart() {
    let site = Site::open().await;
    site.answer("/version/down", 503, "", "");
    site.answer("/version/odd", 200, "", "{\"id\":5}");
    site.answer("/version/no", 400, "", "{\"error\":\"invalid_input\"}");
    let modrinth = modrinth(&site);

    let down = modrinth.file("down").await.unwrap_err();
    assert!(matches!(
        down,
        ContentError::Unavailable { status: 503, .. }
    ));
    let odd = modrinth.file("odd").await.unwrap_err();
    assert!(matches!(odd, ContentError::Response { .. }));
    let no = modrinth.file("no").await.unwrap_err();
    assert!(matches!(
        no,
        ContentError::Refused { status: 400, ref message, .. } if message.contains("invalid_input")
    ));
}

#[tokio::test]
async fn an_exhausted_window_is_waited_out_before_the_next_request() {
    let site = Site::open().await;
    let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
    site.answer(
        "/version/jfHZ5pyN",
        200,
        "X-Ratelimit-Limit: 300\r\nX-Ratelimit-Remaining: 0\r\nX-Ratelimit-Reset: 1\r\n",
        versions[1].to_string(),
    );
    let modrinth = modrinth(&site);

    let started = Instant::now();
    modrinth.file("jfHZ5pyN").await.unwrap();
    assert!(started.elapsed() < Duration::from_millis(900));
    modrinth.file("jfHZ5pyN").await.unwrap();

    assert!(started.elapsed() >= Duration::from_secs(1));
    assert_eq!(site.requests().len(), 2);
}

#[tokio::test]
async fn a_refusal_for_the_rate_limit_is_asked_again_once() {
    let site = Site::open().await;
    let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
    site.once("/version/jfHZ5pyN", 429, "X-Ratelimit-Reset: 1\r\n", "");
    site.page("/version/jfHZ5pyN", versions[1].to_string());
    let modrinth = modrinth(&site);

    let started = Instant::now();
    let file = modrinth.file("jfHZ5pyN").await.unwrap();

    assert_eq!(file.id, "jfHZ5pyN");
    assert!(started.elapsed() >= Duration::from_secs(1));
    assert_eq!(site.requests().len(), 2);

    site.once("/version/jfHZ5pyN", 429, "", "");
    site.once("/version/jfHZ5pyN", 429, "", "");
    let error = modrinth.file("jfHZ5pyN").await.unwrap_err();
    assert!(matches!(
        error,
        ContentError::Unavailable { status: 429, .. }
    ));
    assert_eq!(site.requests().len(), 4);
}

#[tokio::test]
async fn a_window_that_is_too_long_to_wait_for_is_refused_at_once() {
    let site = Site::open().await;
    let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
    site.answer(
        "/version/jfHZ5pyN",
        200,
        "X-Ratelimit-Remaining: 0\r\nX-Ratelimit-Reset: 3600\r\n",
        versions[1].to_string(),
    );
    let modrinth = modrinth(&site);

    modrinth.file("jfHZ5pyN").await.unwrap();
    let error = modrinth.file("jfHZ5pyN").await.unwrap_err();

    assert!(matches!(
        error,
        ContentError::Unavailable { status: 429, .. }
    ));
    assert_eq!(site.requests().len(), 1);
}

#[tokio::test]
async fn an_absurd_reset_is_refused_instead_of_overflowing_the_clock() {
    let site = Site::open().await;
    let versions: Vec<serde_json::Value> = serde_json::from_str(VERSIONS).unwrap();
    site.once(
        "/version/jfHZ5pyN",
        429,
        "X-Ratelimit-Reset: 18446744073709551615\r\n",
        "",
    );
    site.answer(
        "/version/jfHZ5pyN",
        200,
        "X-Ratelimit-Remaining: 0\r\nX-Ratelimit-Reset: 18446744073709551615\r\n",
        versions[1].to_string(),
    );
    let refused = modrinth(&site);

    let error = refused.file("jfHZ5pyN").await.unwrap_err();

    assert!(matches!(
        error,
        ContentError::Unavailable { status: 429, .. }
    ));
    assert_eq!(site.requests().len(), 1);

    let fresh = modrinth(&site);
    fresh.file("jfHZ5pyN").await.unwrap();
    let error = fresh.file("jfHZ5pyN").await.unwrap_err();
    assert!(matches!(
        error,
        ContentError::Unavailable { status: 429, .. }
    ));
    assert_eq!(site.requests().len(), 2);
}

#[tokio::test]
async fn an_unreachable_site_is_a_network_error() {
    let modrinth = Modrinth::at("http://127.0.0.1:1").unwrap();

    let error = modrinth.file("x").await.unwrap_err();

    assert!(matches!(error, ContentError::Network { .. }));
}

const PACK_VERSION: &str = r#"{"game_versions":["1.21.1"],"loaders":["fabric"],"id":"packVers","project_id":"1KVo5zza","name":"Fabulously Optimized 6.0","version_number":"6.0.0","changelog":null,"date_published":null,"downloads":1,"version_type":"release","files":[{"hashes":{"sha512":"4f53","sha1":"af462fb82fb1f565397aa2709076413382578bc7"},"url":"https://cdn.modrinth.com/data/1KVo5zza/versions/packVers/fo.mrpack","filename":"fo.mrpack","primary":true,"size":7}],"dependencies":[]}"#;
const MOD_VERSION_OF_PACK_HASH: &str = r#"{"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"uMOpc5uV","project_id":"AANobbMI","name":"Sodium","version_number":"1","changelog":null,"date_published":null,"downloads":1,"version_type":"release","files":[],"dependencies":[]}"#;

#[tokio::test]
async fn a_pack_file_is_known_by_its_hash_with_the_project_it_belongs_to() {
    let site = Site::open().await;
    const PACK: &str = "af462fb82fb1f565397aa2709076413382578bc7";
    const MOD: &str = "1757289be21ed18db5b0d90703fa3db1b2de5693";
    site.page(&format!("/version_file/{PACK}"), PACK_VERSION);
    site.page(&format!("/version_file/{MOD}"), MOD_VERSION_OF_PACK_HASH);
    site.page("/project/1KVo5zza", MODPACK_PROJECT);
    site.page("/project/AANobbMI", PROJECT);
    let modrinth = modrinth(&site);

    let pack = modrinth.pack_of(PACK).await.unwrap().unwrap();

    assert_eq!(
        pack,
        ModrinthPack {
            project_id: "1KVo5zza".into(),
            version_id: "packVers".into(),
            name: "Fabulously Optimized".into(),
            summary: None,
            icon_url: None,
            url: "https://modrinth.com/modpack/fabulously-optimized".into(),
        }
    );
    assert_eq!(
        lines_of(&site)[0],
        format!("GET /version_file/{PACK}?algorithm=sha1")
    );

    assert_eq!(modrinth.pack_of(MOD).await.unwrap(), None, "a mod's file");
    const GONE: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
    site.page(
        &format!("/version_file/{GONE}"),
        PACK_VERSION.replace("1KVo5zza", "goneProj"),
    );
    assert_eq!(
        modrinth.pack_of(GONE).await.unwrap(),
        None,
        "a version whose project is gone"
    );
    assert_eq!(
        modrinth
            .pack_of("0000000000000000000000000000000000000000")
            .await
            .unwrap(),
        None,
        "a hash Modrinth does not know"
    );
    let requests = site.requests().len();
    assert_eq!(modrinth.pack_of("../project/x").await.unwrap(), None);
    assert_eq!(modrinth.pack_of("").await.unwrap(), None);
    assert_eq!(
        site.requests().len(),
        requests,
        "a hash that is not one is not asked about"
    );
}

#[tokio::test]
#[ignore = "asks the real Modrinth"]
async fn the_real_modrinth_answers_sodium_in_the_shape() {
    let modrinth = Modrinth::new().unwrap();
    let target = ContentTarget {
        minecraft_version: Some("1.21.1".into()),
        loader: Some(ContentLoader::Neoforge),
    };

    let found = modrinth
        .search(&ContentQuery {
            text: "sodium".into(),
            kind: ContentKind::Mod,
            target: target.clone(),
            filters: ContentFilters::default(),
            page: ContentPage { page: 0, limit: 5 },
        })
        .await
        .unwrap();
    let sodium = found
        .projects
        .iter()
        .find(|hit| hit.project.slug == "sodium")
        .expect("Sodium is among the first hits");
    assert_eq!(sodium.project.id, "AANobbMI");
    assert_eq!(sodium.project.url, "https://modrinth.com/mod/sodium");
    assert!(sodium.project.author.is_some());

    let projects = modrinth.projects(&["AANobbMI", "nope0000"]).await.unwrap();
    assert_eq!(projects.len(), 1);
    assert_eq!(projects[0].name, "Sodium");

    let details = modrinth.project_details("sodium").await.unwrap();
    assert!(details.description.is_some());
    assert!(details.downloads.is_some());
    assert!(details.links.source.is_some());

    let files = modrinth
        .files("AANobbMI", &target, ContentPage { page: 0, limit: 3 })
        .await
        .unwrap();
    assert_eq!(files.files.len(), 3);
    assert!(files.pagination.total > 3);
    let newest = &files.files[0];
    assert_eq!(newest.loaders, [ContentLoader::Neoforge]);
    assert_eq!(newest.sha1.len(), 40);

    let file = modrinth.file(&newest.id).await.unwrap();
    assert_eq!(file.sha1, newest.sha1);
    assert!(file.download.url.is_some());
}
