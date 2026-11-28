use launcher_api::{
    AppContent, ContentCategory, ContentFile, ContentFiles, ContentKind, ContentPage, ContentQuery,
    ContentSearch, ContentTarget, Project, ProjectSource, ReleaseLevel,
};

use crate::{
    curseforge::Curseforge,
    error::ContentError,
    modrinth::Modrinth,
    source::{
        ContentSource, HashedFile, IdentifiedFile, InstalledContent, NewestFile, PackFit,
        ProjectDetails,
    },
};

/// One of the two sites, picked when a window names a `ProjectSource`: CurseForge asked through the app `A`, or Modrinth. Answers as the site it holds.
pub enum Site<'a, A> {
    Curseforge(Curseforge<A>),
    Modrinth(&'a Modrinth),
}

impl<A: AppContent> ContentSource for Site<'_, A> {
    fn site(&self) -> ProjectSource {
        match self {
            Self::Curseforge(site) => site.site(),
            Self::Modrinth(site) => site.site(),
        }
    }

    async fn search(&self, query: &ContentQuery) -> Result<ContentSearch, ContentError> {
        match self {
            Self::Curseforge(site) => site.search(query).await,
            Self::Modrinth(site) => site.search(query).await,
        }
    }

    async fn search_packs(
        &self,
        query: &ContentQuery,
        fit: &PackFit,
    ) -> Result<ContentSearch, ContentError> {
        match self {
            Self::Curseforge(site) => site.search_packs(query, fit).await,
            Self::Modrinth(site) => site.search_packs(query, fit).await,
        }
    }

    async fn categories(&self, kind: &ContentKind) -> Result<Vec<ContentCategory>, ContentError> {
        match self {
            Self::Curseforge(site) => site.categories(kind).await,
            Self::Modrinth(site) => site.categories(kind).await,
        }
    }

    async fn projects(&self, ids: &[&str]) -> Result<Vec<Project>, ContentError> {
        match self {
            Self::Curseforge(site) => site.projects(ids).await,
            Self::Modrinth(site) => site.projects(ids).await,
        }
    }

    async fn project_details(&self, id: &str) -> Result<ProjectDetails, ContentError> {
        match self {
            Self::Curseforge(site) => site.project_details(id).await,
            Self::Modrinth(site) => site.project_details(id).await,
        }
    }

    async fn files(
        &self,
        project_id: &str,
        target: &ContentTarget,
        page: ContentPage,
    ) -> Result<ContentFiles, ContentError> {
        match self {
            Self::Curseforge(site) => site.files(project_id, target, page).await,
            Self::Modrinth(site) => site.files(project_id, target, page).await,
        }
    }

    async fn file(&self, id: &str) -> Result<ContentFile, ContentError> {
        match self {
            Self::Curseforge(site) => site.file(id).await,
            Self::Modrinth(site) => site.file(id).await,
        }
    }

    async fn file_carrying(
        &self,
        id: &str,
        sha1: &str,
    ) -> Result<Option<ContentFile>, ContentError> {
        match self {
            Self::Curseforge(site) => site.file_carrying(id, sha1).await,
            Self::Modrinth(site) => site.file_carrying(id, sha1).await,
        }
    }

    async fn files_by_id(&self, ids: &[&str]) -> Result<Vec<ContentFile>, ContentError> {
        match self {
            Self::Curseforge(site) => site.files_by_id(ids).await,
            Self::Modrinth(site) => site.files_by_id(ids).await,
        }
    }

    async fn few_files_by_id(&self, ids: &[&str]) -> Result<Vec<ContentFile>, ContentError> {
        match self {
            Self::Curseforge(site) => site.few_files_by_id(ids).await,
            Self::Modrinth(site) => site.few_files_by_id(ids).await,
        }
    }

    async fn changelog(
        &self,
        project_id: &str,
        file_id: &str,
    ) -> Result<Option<String>, ContentError> {
        match self {
            Self::Curseforge(site) => site.changelog(project_id, file_id).await,
            Self::Modrinth(site) => site.changelog(project_id, file_id).await,
        }
    }

    async fn newest(
        &self,
        installed: &[InstalledContent],
        target: &ContentTarget,
        level: ReleaseLevel,
    ) -> Result<Vec<NewestFile>, ContentError> {
        match self {
            Self::Curseforge(site) => site.newest(installed, target, level).await,
            Self::Modrinth(site) => site.newest(installed, target, level).await,
        }
    }

    async fn identify(&self, files: &[HashedFile]) -> Result<Vec<IdentifiedFile>, ContentError> {
        match self {
            Self::Curseforge(site) => site.identify(files).await,
            Self::Modrinth(site) => site.identify(files).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use launcher_api::{ContentFilters, ContentLoader};

    use super::*;
    use crate::testing::{self, Site as FakeSite, APP_FILE, APP_SEARCH, MODRINTH_SEARCH};

    #[tokio::test]
    async fn each_site_answers_as_the_site_it_holds() {
        let modrinth_site = FakeSite::open().await;
        modrinth_site.page("/search", MODRINTH_SEARCH);
        let modrinth = Modrinth::at(&modrinth_site.url("")).unwrap();
        let app_site = FakeSite::open().await;
        app_site.page("/api/launcher/content/search", APP_SEARCH);
        app_site.page("/api/launcher/content/files/7064120", APP_FILE);
        let sites = [
            Site::Modrinth(&modrinth),
            Site::Curseforge(testing::through_the_app(&app_site)),
        ];
        let query = ContentQuery {
            text: "sodium".into(),
            kind: ContentKind::Mod,
            target: ContentTarget {
                minecraft_version: Some("1.21.1".into()),
                loader: Some(ContentLoader::Neoforge),
            },
            filters: ContentFilters::default(),
            page: ContentPage::default(),
        };

        for site in &sites {
            let found = site.search(&query).await.unwrap();
            assert_eq!(found.projects[0].project.source, site.site());
        }
        let file = sites[1].file("7064120").await.unwrap();
        let same = sites[1]
            .file_carrying("7064120", &file.sha1.to_ascii_uppercase())
            .await
            .unwrap();
        let another = sites[1]
            .file_carrying("7064120", "0000000000000000000000000000000000000000")
            .await
            .unwrap();

        assert_eq!(sites[0].site(), ProjectSource::Modrinth);
        assert_eq!(sites[1].site(), ProjectSource::Curseforge);
        assert_eq!(file.source, ProjectSource::Curseforge);
        assert_eq!(same.as_ref(), Some(&file));
        assert_eq!(
            another, None,
            "an ID that is one file is that file held to the hash"
        );
        assert_eq!(modrinth_site.requests().len(), 1);
        assert_eq!(app_site.requests().len(), 4);

        let few = sites[1].few_files_by_id(&["7064120"]).await.unwrap();

        assert_eq!(few, [file]);
        assert_eq!(
            testing::lines_of(&app_site).last().map(String::as_str),
            Some("GET /api/launcher/content/files/7064120"),
            "the few files of a plan never spend a batch of the app"
        );
    }
}
