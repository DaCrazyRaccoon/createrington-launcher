use super::*;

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
    assert_eq!(
        mods.sort,
        launcher_api::ContentSort::Downloads,
        "what Modrinth lists without a text and without a pick"
    );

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
    assert_eq!(packs.sort, launcher_api::ContentSort::Relevance);
    assert_eq!(packs.target.loader, None, "only a mod needs the loader");
    assert_eq!(
        modrinth.asked().last().unwrap(),
        "search \"faith\" resourcepack for Some(\"1.21.1\") None page 0 in [\"vanilla-like\"]"
    );
}
