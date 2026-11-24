mod api;
mod categories;
mod changelogs;
mod curseforge;
mod error;
mod key;
mod modrinth;
mod offered;
mod requests;
mod searches;
mod shared;
mod site;
mod source;
#[cfg(test)]
mod testing;

pub use api::CurseforgeApi;
pub use categories::Categories;
pub use changelogs::Changelogs;
pub use curseforge::Curseforge;
pub use error::ContentError;
pub use key::{
    CurseforgeAccess, CurseforgeKey, KeyError, KeyFailure, KeyFailureKind, KeyStatus, KeyStore,
    KeyStoreError,
};
pub use modrinth::Modrinth;
pub use offered::FiltersOffered;
pub use searches::{Remembering, Searches};
pub use shared::curseforge::latest_fitting;
pub use site::Site;
pub use source::{
    ContentSource, HashedFile, IdentifiedFile, InstalledContent, ModrinthPack, NewestFile, PackFit,
    ProjectDetails, ProjectLinks,
};

#[cfg(test)]
mod tests {
    use launcher_api::{
        ContentFilters, ContentKind, ContentPage, ContentQuery, ContentTarget, PackFileSource,
        ProjectSource,
    };

    use super::*;
    use crate::testing::{
        through_the_app, Site, APP_FILE, APP_SEARCH, MODRINTH_SEARCH, MODRINTH_VERSION,
    };

    #[tokio::test]
    async fn the_same_mod_answers_in_the_same_shape_from_both_sites() {
        let modrinth_site = Site::open().await;
        modrinth_site.page("/search", MODRINTH_SEARCH);
        modrinth_site.page("/version/uMOpc5uV", MODRINTH_VERSION);
        let modrinth = Modrinth::at(&modrinth_site.url("")).unwrap();
        let app_site = Site::open().await;
        app_site.page("/api/launcher/content/search", APP_SEARCH);
        app_site.page("/api/launcher/content/files/7064120", APP_FILE);
        let curseforge = through_the_app(&app_site);
        let query = ContentQuery {
            text: "sodium".into(),
            kind: ContentKind::Mod,
            target: ContentTarget {
                minecraft_version: Some("1.21.1".into()),
                loader: Some(launcher_api::ContentLoader::Neoforge),
            },
            filters: ContentFilters::default(),
            page: ContentPage::default(),
        };

        let from_modrinth = modrinth.search(&query).await.unwrap();
        let from_curseforge = curseforge.search(&query).await.unwrap();

        assert_eq!(modrinth.site(), ProjectSource::Modrinth);
        assert_eq!(curseforge.site(), ProjectSource::Curseforge);
        let (sodium_m, sodium_c) = (
            &from_modrinth.projects[0].project,
            &from_curseforge.projects[0].project,
        );
        assert_eq!(sodium_m.source, ProjectSource::Modrinth);
        assert_eq!(sodium_c.source, ProjectSource::Curseforge);
        assert_eq!(sodium_m.slug, sodium_c.slug);
        assert_eq!(sodium_m.kind, sodium_c.kind);
        assert_eq!(sodium_m.name, sodium_c.name);
        assert_eq!(sodium_m.summary, sodium_c.summary);
        assert_eq!(sodium_m.author, sodium_c.author);
        assert!(sodium_m.icon_url.is_some() && sodium_c.icon_url.is_some());
        assert!(sodium_m.url.ends_with("/sodium") && sodium_c.url.ends_with("/sodium"));
        assert_eq!(
            from_modrinth.pagination.total,
            from_curseforge.pagination.total
        );

        let file_m = modrinth.file("uMOpc5uV").await.unwrap();
        let file_c = curseforge.file("7064120").await.unwrap();

        assert_eq!(file_m.file_name, file_c.file_name);
        assert_eq!(file_m.size, file_c.size);
        assert_eq!(file_m.sha1, file_c.sha1);
        assert_eq!(file_m.display_name, file_c.display_name);
        assert_eq!(file_m.release_type, file_c.release_type);
        assert_eq!(file_m.game_versions, file_c.game_versions);
        assert_eq!(file_m.loaders, file_c.loaders);
        assert_eq!(file_m.download.served_by, PackFileSource::Modrinth);
        assert_eq!(file_c.download.served_by, PackFileSource::Curseforge);
        assert!(file_m.download.url.is_some() && file_c.download.url.is_some());
        assert_eq!(file_m.changelog.as_deref(), Some("Fixes."));
        assert_eq!(file_c.changelog, None);
    }
}
