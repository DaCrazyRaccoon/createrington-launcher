use std::{
    sync::{Mutex, MutexGuard, PoisonError},
    time::{Duration, Instant},
};

use launcher_api::{
    ContentCategory, ContentFile, ContentFiles, ContentKind, ContentPage, ContentQuery,
    ContentSearch, ContentTarget, Project, ProjectSource, ReleaseLevel,
};

use crate::{
    error::ContentError,
    source::{
        counting, ContentSource, HashedFile, IdentifiedFile, InstalledContent, NewestFile, PackFit,
        ProjectDetails,
    },
};

const KEEP_FOR: Duration = Duration::from_secs(5 * 60);
const MOST_KEPT: usize = 64;

struct Remembered {
    site: ProjectSource,
    query: ContentQuery,
    fit: Option<PackFit>,
    answer: ContentSearch,
    at: Instant,
}

impl Remembered {
    fn is_fresh(&self, keep_for: Duration) -> bool {
        self.at.elapsed() < keep_for
    }

    fn answers(&self, site: &ProjectSource, query: &ContentQuery, fit: Option<&PackFit>) -> bool {
        self.query.page == query.page && self.is_a_page_of(site, query, fit)
    }

    fn is_a_page_of(
        &self,
        site: &ProjectSource,
        query: &ContentQuery,
        fit: Option<&PackFit>,
    ) -> bool {
        self.site == *site
            && self.fit.as_ref() == fit
            && self.query.text == query.text
            && self.query.kind == query.kind
            && self.query.target == query.target
            && self.query.filters == query.filters
    }
}

/// The searches sites answered lately. An answer is kept for a few minutes, so the same question asked again (a page revisited, a filter toggled back, a count of what is already shown) costs no request. A failure is not kept. An answer is what the site tells everyone, nothing of the player: the memo is not cleared when the sign-in or the CurseForge access changes, so nothing per player may be added to `ContentSearch` and expected fresh.
pub struct Searches {
    remembered: Mutex<Vec<Remembered>>,
    keep_for: Duration,
}

impl Default for Searches {
    fn default() -> Self {
        Self::kept_for(KEEP_FOR)
    }
}

impl Searches {
    pub fn new() -> Self {
        Self::default()
    }

    /// A memo that keeps each answer for `keep_for`.
    pub(crate) fn kept_for(keep_for: Duration) -> Self {
        Self {
            remembered: Mutex::new(Vec::new()),
            keep_for,
        }
    }

    /// `site` with its searches remembered here.
    pub fn remembering<S: ContentSource>(&self, site: S) -> Remembering<'_, S> {
        Remembering {
            site,
            searches: self,
        }
    }

    fn recall(
        &self,
        site: &ProjectSource,
        query: &ContentQuery,
        fit: Option<&PackFit>,
    ) -> Option<ContentSearch> {
        self.remembered()
            .iter()
            .find(|kept| kept.is_fresh(self.keep_for) && kept.answers(site, query, fit))
            .map(|kept| kept.answer.clone())
    }

    fn total_of(
        &self,
        site: &ProjectSource,
        query: &ContentQuery,
        fit: Option<&PackFit>,
    ) -> Option<u32> {
        self.remembered()
            .iter()
            .find(|kept| kept.is_fresh(self.keep_for) && kept.is_a_page_of(site, query, fit))
            .map(|kept| kept.answer.pagination.total)
    }

    fn remember(
        &self,
        site: ProjectSource,
        query: ContentQuery,
        fit: Option<PackFit>,
        answer: &ContentSearch,
    ) {
        let mut remembered = self.remembered();
        remembered.retain(|kept| kept.is_fresh(self.keep_for));
        if remembered.len() >= MOST_KEPT {
            remembered.remove(0);
        }
        remembered.push(Remembered {
            site,
            query,
            fit,
            answer: answer.clone(),
            at: Instant::now(),
        });
    }

    fn remembered(&self) -> MutexGuard<'_, Vec<Remembered>> {
        self.remembered
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

/// A site asked through `Searches`: a search it answered lately is not asked again, and a count takes the total of any remembered page of the same search. Everything else reaches the site as is.
pub struct Remembering<'a, S> {
    site: S,
    searches: &'a Searches,
}

impl<S: ContentSource> ContentSource for Remembering<'_, S> {
    fn site(&self) -> ProjectSource {
        self.site.site()
    }

    async fn search(&self, query: &ContentQuery) -> Result<ContentSearch, ContentError> {
        let site = self.site.site();
        if let Some(answer) = self.searches.recall(&site, query, None) {
            return Ok(answer);
        }
        let answer = self.site.search(query).await?;
        self.searches.remember(site, query.clone(), None, &answer);
        Ok(answer)
    }

    async fn search_packs(
        &self,
        query: &ContentQuery,
        fit: &PackFit,
    ) -> Result<ContentSearch, ContentError> {
        let site = self.site.site();
        if let Some(answer) = self.searches.recall(&site, query, Some(fit)) {
            return Ok(answer);
        }
        let answer = self.site.search_packs(query, fit).await?;
        self.searches
            .remember(site, query.clone(), Some(fit.clone()), &answer);
        Ok(answer)
    }

    async fn count(&self, query: &ContentQuery) -> Result<u32, ContentError> {
        let site = self.site.site();
        if let Some(total) = self.searches.total_of(&site, query, None) {
            return Ok(total);
        }
        let query = counting(query);
        let answer = self.site.search(&query).await?;
        self.searches.remember(site, query, None, &answer);
        Ok(answer.pagination.total)
    }

    async fn count_packs(&self, query: &ContentQuery, fit: &PackFit) -> Result<u32, ContentError> {
        let site = self.site.site();
        if let Some(total) = self.searches.total_of(&site, query, Some(fit)) {
            return Ok(total);
        }
        let query = counting(query);
        let answer = self.site.search_packs(&query, fit).await?;
        self.searches
            .remember(site, query, Some(fit.clone()), &answer);
        Ok(answer.pagination.total)
    }

    async fn categories(&self, kind: &ContentKind) -> Result<Vec<ContentCategory>, ContentError> {
        self.site.categories(kind).await
    }

    async fn projects(&self, ids: &[&str]) -> Result<Vec<Project>, ContentError> {
        self.site.projects(ids).await
    }

    async fn project_details(&self, id: &str) -> Result<ProjectDetails, ContentError> {
        self.site.project_details(id).await
    }

    async fn files(
        &self,
        project_id: &str,
        target: &ContentTarget,
        page: ContentPage,
    ) -> Result<ContentFiles, ContentError> {
        self.site.files(project_id, target, page).await
    }

    async fn file(&self, id: &str) -> Result<ContentFile, ContentError> {
        self.site.file(id).await
    }

    async fn file_carrying(
        &self,
        id: &str,
        sha1: &str,
    ) -> Result<Option<ContentFile>, ContentError> {
        self.site.file_carrying(id, sha1).await
    }

    async fn files_by_id(&self, ids: &[&str]) -> Result<Vec<ContentFile>, ContentError> {
        self.site.files_by_id(ids).await
    }

    async fn few_files_by_id(&self, ids: &[&str]) -> Result<Vec<ContentFile>, ContentError> {
        self.site.few_files_by_id(ids).await
    }

    async fn changelog(
        &self,
        project_id: &str,
        file_id: &str,
    ) -> Result<Option<String>, ContentError> {
        self.site.changelog(project_id, file_id).await
    }

    async fn newest(
        &self,
        installed: &[InstalledContent],
        target: &ContentTarget,
        level: ReleaseLevel,
    ) -> Result<Vec<NewestFile>, ContentError> {
        self.site.newest(installed, target, level).await
    }

    async fn identify(&self, files: &[HashedFile]) -> Result<Vec<IdentifiedFile>, ContentError> {
        self.site.identify(files).await
    }
}

#[cfg(test)]
mod tests {
    use launcher_api::{ContentFilters, ContentLoader, ContentSort};

    use super::*;
    use crate::{
        site::Site,
        testing::{
            self, SignedIn, Site as FakeSite, APP_SEARCH, MODRINTH_SEARCH, MODRINTH_VERSION,
        },
        Modrinth,
    };

    fn query(page: u32) -> ContentQuery {
        ContentQuery {
            text: "sodium".into(),
            kind: ContentKind::Mod,
            target: ContentTarget {
                minecraft_version: Some("1.21.1".into()),
                loader: Some(ContentLoader::Neoforge),
            },
            filters: ContentFilters::default(),
            page: ContentPage {
                page,
                ..ContentPage::default()
            },
        }
    }

    fn fit(loader: ContentLoader) -> PackFit {
        PackFit {
            loaders: vec![loader],
            minecraft_versions: vec!["1.21.1".into()],
        }
    }

    async fn modrinth() -> (FakeSite, Modrinth) {
        let site = FakeSite::open().await;
        site.page("/search", MODRINTH_SEARCH);
        let modrinth = Modrinth::at(&site.url("")).unwrap();
        (site, modrinth)
    }

    fn through<'a>(
        searches: &'a Searches,
        modrinth: &'a Modrinth,
    ) -> Remembering<'a, Site<'a, SignedIn>> {
        searches.remembering(Site::Modrinth(modrinth))
    }

    #[tokio::test]
    async fn a_page_is_asked_once_and_another_page_again() {
        let (site, modrinth) = modrinth().await;
        let searches = Searches::new();
        let remembering = through(&searches, &modrinth);

        let first = remembering.search(&query(0)).await.unwrap();
        let again = remembering.search(&query(0)).await.unwrap();
        remembering.search(&query(1)).await.unwrap();

        assert_eq!(first, again);
        assert_eq!(first.projects[0].project.slug, "sodium");
        assert_eq!(site.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_file_asked_for_by_its_hash_reaches_the_site_that_knows_its_versions() {
        const SECOND: &str = "0000000000000000000000000000000000000000";
        let (site, modrinth) = modrinth().await;
        let mut version: serde_json::Value = serde_json::from_str(MODRINTH_VERSION).unwrap();
        let mut second = version["files"][0].clone();
        second["hashes"]["sha1"] = SECOND.into();
        second["filename"] = "second.jar".into();
        second["primary"] = false.into();
        version["files"].as_array_mut().unwrap().push(second);
        site.page("/version/uMOpc5uV", version.to_string());
        let searches = Searches::new();
        let remembering = through(&searches, &modrinth);

        let found = remembering.file_carrying("uMOpc5uV", SECOND).await.unwrap();

        assert_eq!(
            found.map(|file| file.file_name).as_deref(),
            Some("second.jar"),
            "not the primary file held to the hash, which would be none"
        );
    }

    #[tokio::test]
    async fn a_count_takes_the_total_of_any_remembered_page() {
        let (site, modrinth) = modrinth().await;
        let searches = Searches::new();
        let remembering = through(&searches, &modrinth);
        let mut sorted = query(0);
        sorted.filters.sort = Some(ContentSort::Updated);

        remembering.search(&query(3)).await.unwrap();
        assert_eq!(remembering.count(&query(0)).await.unwrap(), 1);
        assert_eq!(site.requests().len(), 1);

        assert_eq!(remembering.count(&sorted).await.unwrap(), 1);
        assert_eq!(remembering.count(&sorted).await.unwrap(), 1);
        assert_eq!(site.requests().len(), 2);
        assert!(testing::lines_of(&site)[1].contains("limit=1"));
    }

    #[tokio::test]
    async fn an_answer_is_forgotten_after_its_time() {
        let (site, modrinth) = modrinth().await;
        let searches = Searches::kept_for(Duration::ZERO);
        let remembering = through(&searches, &modrinth);

        remembering.search(&query(0)).await.unwrap();
        remembering.search(&query(0)).await.unwrap();
        remembering.count(&query(0)).await.unwrap();

        assert_eq!(site.requests().len(), 3);
    }

    #[tokio::test]
    async fn the_oldest_answer_gives_way_to_a_new_one() {
        let (site, modrinth) = modrinth().await;
        let searches = Searches::new();
        let remembering = through(&searches, &modrinth);

        for page in 0..=MOST_KEPT as u32 {
            remembering.search(&query(page)).await.unwrap();
        }
        remembering.search(&query(1)).await.unwrap();
        remembering.search(&query(0)).await.unwrap();

        assert_eq!(site.requests().len(), MOST_KEPT + 2);
    }

    #[tokio::test]
    async fn a_failure_is_asked_again() {
        let site = FakeSite::open().await;
        let modrinth = Modrinth::at(&site.url("")).unwrap();
        let searches = Searches::new();
        let remembering = through(&searches, &modrinth);

        assert!(remembering.search(&query(0)).await.is_err());
        site.page("/search", MODRINTH_SEARCH);
        assert_eq!(
            remembering.search(&query(0)).await.unwrap().projects.len(),
            1
        );
        assert_eq!(site.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_pack_search_is_remembered_within_its_fit() {
        let (site, modrinth) = modrinth().await;
        let searches = Searches::new();
        let remembering = through(&searches, &modrinth);
        let packs = ContentQuery {
            kind: ContentKind::Modpack,
            ..query(0)
        };

        remembering
            .search_packs(&packs, &fit(ContentLoader::Neoforge))
            .await
            .unwrap();
        remembering
            .search_packs(&packs, &fit(ContentLoader::Neoforge))
            .await
            .unwrap();
        assert_eq!(
            remembering
                .count_packs(&packs, &fit(ContentLoader::Neoforge))
                .await
                .unwrap(),
            1
        );
        assert_eq!(site.requests().len(), 1);

        remembering
            .search_packs(&packs, &fit(ContentLoader::Fabric))
            .await
            .unwrap();
        assert_eq!(site.requests().len(), 2);
    }

    #[tokio::test]
    async fn each_site_is_remembered_apart() {
        let (modrinth_site, modrinth) = modrinth().await;
        let app_site = FakeSite::open().await;
        app_site.page("/api/launcher/content/search", APP_SEARCH);
        let searches = Searches::new();
        let sites = [
            searches.remembering(Site::Modrinth(&modrinth)),
            searches.remembering(Site::Curseforge(testing::through_the_app(&app_site))),
        ];

        for site in &sites {
            let found = site.search(&query(0)).await.unwrap();
            site.search(&query(0)).await.unwrap();
            assert_eq!(found.projects[0].project.source, site.site());
        }

        assert_eq!(modrinth_site.requests().len(), 1);
        assert_eq!(app_site.requests().len(), 1);
    }
}
