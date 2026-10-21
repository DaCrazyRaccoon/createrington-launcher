mod api;
mod categories;
mod changelogs;
mod curseforge;
mod error;
mod key;
mod modrinth;
mod source;
#[cfg(test)]
mod testing;

pub use api::{CurseforgeApi, CURSEFORGE_API};
pub use categories::Categories;
pub use changelogs::Changelogs;
pub use curseforge::Curseforge;
pub use error::ContentError;
pub use key::{
    CurseforgeAccess, CurseforgeKey, KeyError, KeyFailure, KeyStatus, KeyStore, KeyStoreError,
};
pub use modrinth::{Modrinth, MODRINTH_API};
pub use source::{
    ContentSource, HashedFile, IdentifiedFile, InstalledContent, ModrinthPack, NewestFile, PackFit,
    ProjectDetails, ProjectLinks,
};

#[cfg(test)]
mod tests {
    use launcher_api::{
        ApiClient, AppContent, Build, ContentCategory, ContentFile, ContentFileBatch, ContentFiles,
        ContentFilters, ContentFingerprints, ContentKind, ContentPage, ContentProjectDetails,
        ContentProjects, ContentQuery, ContentSearch, ContentTarget, PackFileSource, ProjectSource,
    };

    use super::*;
    use crate::testing::Site;

    const APP_TOKEN: &str = "app-token";

    /// The main app asked with one token, as the signed-in player would.
    struct SignedIn(ApiClient);

    impl AppContent for SignedIn {
        async fn search_content(
            &self,
            query: &ContentQuery,
        ) -> Result<ContentSearch, launcher_api::ApiError> {
            self.0.search_content(APP_TOKEN, query).await
        }

        async fn content_projects(
            &self,
            project_ids: &[u64],
        ) -> Result<ContentProjects, launcher_api::ApiError> {
            self.0.content_projects(APP_TOKEN, project_ids).await
        }

        async fn content_files(
            &self,
            project_id: u64,
            target: &ContentTarget,
            page: ContentPage,
        ) -> Result<ContentFiles, launcher_api::ApiError> {
            self.0
                .content_files(APP_TOKEN, project_id, target, page)
                .await
        }

        async fn content_file(&self, file_id: u64) -> Result<ContentFile, launcher_api::ApiError> {
            self.0.content_file(APP_TOKEN, file_id).await
        }

        async fn content_files_by_id(
            &self,
            file_ids: &[u64],
        ) -> Result<ContentFileBatch, launcher_api::ApiError> {
            self.0.content_files_by_id(APP_TOKEN, file_ids).await
        }

        async fn content_project(
            &self,
            project_id: u64,
        ) -> Result<ContentProjectDetails, launcher_api::ApiError> {
            self.0.content_project(APP_TOKEN, project_id).await
        }

        async fn content_changelog(
            &self,
            project_id: u64,
            file_id: u64,
        ) -> Result<Option<String>, launcher_api::ApiError> {
            self.0
                .content_changelog(APP_TOKEN, project_id, file_id)
                .await
        }

        async fn identify_fingerprints(
            &self,
            fingerprints: &[u32],
        ) -> Result<ContentFingerprints, launcher_api::ApiError> {
            self.0.identify_fingerprints(APP_TOKEN, fingerprints).await
        }

        async fn content_categories(
            &self,
            kind: &ContentKind,
        ) -> Result<Vec<ContentCategory>, launcher_api::ApiError> {
            self.0.content_categories(APP_TOKEN, kind).await
        }
    }

    fn app(site: &Site) -> Curseforge<SignedIn> {
        let build = Build {
            version: "0.2.0".into(),
            platform: "windows-x86_64".into(),
        };
        Curseforge::new(SignedIn(ApiClient::new(
            reqwest::Client::new(),
            &site.url(),
            &build,
        )))
    }

    const MODRINTH_SEARCH: &str = r#"{"hits":[{"project_id":"AANobbMI","project_type":"mod","slug":"sodium","author":"jellysquid3","title":"Sodium","description":"A high-performance rendering engine replacement for Minecraft.","categories":["neoforge","optimization"],"downloads":238232231,"icon_url":"https://cdn.modrinth.com/data/AANobbMI/icon_96.webp"}],"offset":0,"limit":20,"total_hits":1}"#;
    const MODRINTH_VERSION: &str = r#"{"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"uMOpc5uV","project_id":"AANobbMI","name":"Sodium 0.8.13 for NeoForge 1.21.1","version_number":"mc1.21.1-0.8.13-neoforge","changelog":"Fixes.","date_published":"2026-08-28T20:55:02.593669Z","downloads":984336,"version_type":"release","files":[{"hashes":{"sha512":"4f53","sha1":"1757289be21ed18db5b0d90703fa3db1b2de5693"},"url":"https://cdn.modrinth.com/data/AANobbMI/versions/uMOpc5uV/sodium-neoforge-0.8.13%2Bmc1.21.1.jar","filename":"sodium-neoforge-0.8.13+mc1.21.1.jar","primary":true,"size":1292934}],"dependencies":[]}"#;
    const APP_SEARCH: &str = r#"{"success":true,"data":{"projects":[{"source":"curseforge","id":"394468","slug":"sodium","kind":"mod","name":"Sodium","summary":"A high-performance rendering engine replacement for Minecraft.","author":"jellysquid3","iconUrl":"https://media.forgecdn.net/avatars/thumbnails/284/773/64/64/sodium.png","url":"https://www.curseforge.com/minecraft/mc-mods/sodium","downloads":14000000}],"pagination":{"page":0,"limit":20,"total":1,"totalPages":1}}}"#;
    const APP_FILE: &str = r#"{"success":true,"data":{"file":{"source":"curseforge","projectId":"394468","id":"7064120","fileName":"sodium-neoforge-0.8.13+mc1.21.1.jar","size":1292934,"sha1":"1757289be21ed18db5b0d90703fa3db1b2de5693","pageUrl":"https://www.curseforge.com/minecraft/mc-mods/sodium/files/7064120","download":{"servedBy":"curseforge","url":"https://edge.forgecdn.net/files/7064/120/sodium-neoforge-0.8.13+mc1.21.1.jar"},"displayName":"Sodium 0.8.13 for NeoForge 1.21.1","releaseType":"release","publishedAt":"2026-08-28T20:55:02.593Z","gameVersions":["1.21.1"],"loaders":["neoforge"],"dependencies":[]}}}"#;

    #[tokio::test]
    async fn the_same_mod_answers_in_the_same_shape_from_both_sites() {
        let modrinth_site = Site::open().await;
        modrinth_site.page("/search", MODRINTH_SEARCH);
        modrinth_site.page("/version/uMOpc5uV", MODRINTH_VERSION);
        let modrinth = Modrinth::at(&modrinth_site.url()).unwrap();
        let app_site = Site::open().await;
        app_site.page("/api/launcher/content/search", APP_SEARCH);
        app_site.page("/api/launcher/content/files/7064120", APP_FILE);
        let curseforge = app(&app_site);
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
