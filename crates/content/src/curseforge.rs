use std::{collections::HashMap, future::Future, sync::Arc};

use launcher_api::{
    ApiError, AppContent, ContentCategory, ContentFile, ContentFiles, ContentKind, ContentLoader,
    ContentPage, ContentQuery, ContentSearch, ContentTarget, ErrorCode, LatestFile, Project,
    ProjectSource, ReleaseLevel,
};

use crate::{
    api::CurseforgeApi,
    error::ContentError,
    key::CurseforgeKey,
    modrinth::pagination,
    source::{
        ContentSource, HashedFile, IdentifiedFile, InstalledContent, NewestFile, PackFit,
        ProjectDetails, ProjectLinks,
    },
};

/// CurseForge, asked through the main app as the signed-in player, because no CurseForge key ships in the launcher. With the player's own key set, CurseForge is asked directly first, and through the app while it does not answer with the key, and again for good once it refuses that key.
pub struct Curseforge<A> {
    app: A,
    key: Option<Arc<CurseforgeKey>>,
}

impl<A: AppContent> Curseforge<A> {
    pub fn new(app: A) -> Self {
        Self { app, key: None }
    }

    /// Asks CurseForge directly with the key while one is set and accepted, else through the app.
    pub fn with_key(app: A, key: Arc<CurseforgeKey>) -> Self {
        Self {
            app,
            key: Some(key),
        }
    }

    /// The direct answer when a key is set and CurseForge takes it; the app's answer otherwise. A refusal on one question is a verdict on the key only when the check question is refused too (a 403 can come from the edge in front of CurseForge, or concern one endpoint): then the key is noted as refused and every later question goes through the app at once. Otherwise only this question goes through the app, as it does when CurseForge is not answering (its rate limit holds the key off for as long as it asked, and the key is used again after) or cannot be reached. A player the app cannot answer for, not a member or not signed in there, keeps CurseForge's own error then: the key is their way to CurseForge, and that is what failed.
    async fn first<T, Fut>(
        &self,
        direct: impl FnOnce(Arc<CurseforgeApi>) -> Fut,
        through_app: impl Future<Output = Result<T, ContentError>>,
    ) -> Result<T, ContentError>
    where
        Fut: Future<Output = Result<T, ContentError>>,
    {
        let Some(key) = &self.key else {
            return through_app.await;
        };
        let Some(site) = key.site().await else {
            return through_app.await;
        };
        let unanswered = match direct(Arc::clone(&site)).await {
            Err(error @ ContentError::KeyRefused { .. }) => {
                if matches!(site.check().await, Err(ContentError::KeyRefused { .. })) {
                    log::warn!(
                        "CurseForge refused the player's key, asking through the app from now on"
                    );
                    key.note_refused(&site);
                    None
                } else {
                    log::warn!(
                        "CurseForge refused one question without refusing the key, asking the app this once"
                    );
                    Some(error)
                }
            }
            Err(
                error @ (ContentError::Unavailable { .. }
                | ContentError::Network { .. }
                | ContentError::Unreachable { .. }),
            ) => {
                log::warn!("{error}, asking the app this once");
                Some(error)
            }
            answer => return answer,
        };
        match (through_app.await, unanswered) {
            (Err(ContentError::NoAccess { .. } | ContentError::Session { .. }), Some(error)) => {
                Err(error)
            }
            (answer, _) => answer,
        }
    }

    async fn app_search(&self, query: &ContentQuery) -> Result<ContentSearch, ContentError> {
        let query = ContentQuery {
            page: query.page.clamped(),
            ..query.clone()
        };
        self.app.search_content(&query).await.map_err(app_error)
    }

    async fn app_categories(
        &self,
        kind: &ContentKind,
    ) -> Result<Vec<ContentCategory>, ContentError> {
        self.app.content_categories(kind).await.map_err(app_error)
    }

    async fn app_projects(&self, ids: &[&str]) -> Result<Vec<Project>, ContentError> {
        let mut asked: Vec<u64> = Vec::new();
        for id in ids.iter().filter_map(|id| id_of(id)) {
            if !asked.contains(&id) {
                asked.push(id);
            }
        }
        if asked.is_empty() {
            return Ok(Vec::new());
        }
        let found = self.app.content_projects(&asked).await.map_err(app_error)?;
        let mut by_id: HashMap<String, Project> = found
            .projects
            .into_iter()
            .map(|project| (project.id.clone(), project))
            .collect();
        Ok(asked
            .iter()
            .filter_map(|id| by_id.remove(&id.to_string()))
            .collect())
    }

    /// CurseForge names no followers, no license and no Discord: those stay empty.
    async fn app_project_details(&self, id: &str) -> Result<ProjectDetails, ContentError> {
        let id = id_of(id).ok_or_else(not_found)?;
        let found = self.app.content_project(id).await.map_err(app_error)?;
        Ok(ProjectDetails {
            project: found.project,
            description: found.description.filter(|text| !text.trim().is_empty()),
            downloads: found.downloads,
            followers: None,
            categories: found.categories,
            license: None,
            links: ProjectLinks {
                source: found.links.source,
                issues: found.links.issues,
                wiki: found.links.wiki,
                discord: None,
            },
            created_at: found.created_at,
            updated_at: found.updated_at,
            gallery: found.gallery,
        })
    }

    async fn app_files(
        &self,
        project_id: &str,
        target: &ContentTarget,
        page: ContentPage,
    ) -> Result<ContentFiles, ContentError> {
        let id = id_of(project_id).ok_or_else(not_found)?;
        self.app
            .content_files(id, target, page.clamped())
            .await
            .map_err(app_error)
    }

    async fn app_file(&self, id: &str) -> Result<ContentFile, ContentError> {
        let id = id_of(id).ok_or_else(not_found)?;
        self.app.content_file(id).await.map_err(app_error)
    }

    /// The app answers every file at once, in the order asked.
    async fn app_files_by_id(&self, ids: &[&str]) -> Result<Vec<ContentFile>, ContentError> {
        let mut asked: Vec<u64> = Vec::new();
        for id in ids.iter().filter_map(|id| id_of(id)) {
            if !asked.contains(&id) {
                asked.push(id);
            }
        }
        if asked.is_empty() {
            return Ok(Vec::new());
        }
        let found = self
            .app
            .content_files_by_id(&asked)
            .await
            .map_err(app_error)?;
        let mut by_id: HashMap<String, ContentFile> = found
            .files
            .into_iter()
            .map(|file| (file.id.clone(), file))
            .collect();
        Ok(asked
            .iter()
            .filter_map(|id| by_id.remove(&id.to_string()))
            .collect())
    }

    /// CurseForge narrows a search by one loader and one version, which the app takes as the target.
    async fn app_search_packs(
        &self,
        query: &ContentQuery,
        fit: &PackFit,
    ) -> Result<ContentSearch, ContentError> {
        match fit.narrowed(query) {
            Some(query) => self.app_search(&query).await,
            None => Ok(nothing_found(query.page)),
        }
    }

    async fn app_changelog(
        &self,
        project_id: &str,
        file_id: &str,
    ) -> Result<Option<String>, ContentError> {
        let project_id = id_of(project_id).ok_or_else(not_found)?;
        let file_id = id_of(file_id).ok_or_else(not_found)?;
        let changelog = self
            .app
            .content_changelog(project_id, file_id)
            .await
            .map_err(app_error)?;
        Ok(changelog.filter(|text| !text.trim().is_empty()))
    }

    /// From the newest files the app lists next to each project: no request per file.
    async fn app_newest(
        &self,
        installed: &[InstalledContent],
        target: &ContentTarget,
        level: ReleaseLevel,
    ) -> Result<Vec<NewestFile>, ContentError> {
        let ids: Vec<&str> = installed
            .iter()
            .map(|file| file.project_id.as_str())
            .collect();
        let projects = self.app_projects(&ids).await?;
        Ok(newest_of(&projects, installed, target, level))
    }

    /// The app answers every fingerprint at once, with the project and the file behind each.
    async fn app_identify(
        &self,
        files: &[HashedFile],
    ) -> Result<Vec<IdentifiedFile>, ContentError> {
        let mut fingerprints: Vec<u32> = Vec::new();
        for file in files {
            if !fingerprints.contains(&file.fingerprint) {
                fingerprints.push(file.fingerprint);
            }
        }
        if fingerprints.is_empty() {
            return Ok(Vec::new());
        }
        let found = self
            .app
            .identify_fingerprints(&fingerprints)
            .await
            .map_err(app_error)?;
        let matches: Vec<Matched> = found
            .matches
            .into_iter()
            .map(|found| Matched {
                fingerprint: found.fingerprint,
                project: found.project,
                file: found.file,
            })
            .collect();
        Ok(identified_of(files, &matches))
    }
}

/// A CurseForge ID is a positive number. Anything else names nothing there.
pub(crate) fn id_of(id: &str) -> Option<u64> {
    id.parse().ok().filter(|id| *id > 0)
}

/// An empty page of a search that asks the site nothing.
pub(crate) fn nothing_found(page: ContentPage) -> ContentSearch {
    let page = page.clamped();
    ContentSearch {
        projects: Vec::new(),
        pagination: pagination(page.page, page.limit, 0),
    }
}

fn not_found() -> ContentError {
    ContentError::NotFound {
        site: ProjectSource::Curseforge,
    }
}

/// The file CurseForge matched to a fingerprint, with its project.
pub(crate) struct Matched {
    pub(crate) fingerprint: u32,
    pub(crate) project: Project,
    pub(crate) file: ContentFile,
}

/// CurseForge narrows by one loader. A search for mods on Quilt asks for Fabric's: far more projects name Fabric, and Quilt loads them.
fn searched(query: &ContentQuery) -> ContentQuery {
    let mut query = query.clone();
    if query.kind == ContentKind::Mod && query.target.loader == Some(ContentLoader::Quilt) {
        query.target.loader = Some(ContentLoader::Fabric);
    }
    query
}

/// The target for the files of a project that has none for the target's loader: the next loader that one loads, Fabric's for Quilt. A project with its own Quilt files keeps them.
fn next_loaded(target: &ContentTarget) -> Option<ContentTarget> {
    let next = target.loader.as_ref()?.loads().into_iter().nth(1)?;
    Some(ContentTarget {
        loader: Some(next),
        ..target.clone()
    })
}

/// The newest file by ID among the project's `latest_files` that fits the target and is finished enough for `level`, for content of this kind. A mod fits by the target's own loader first, like `files` asks: a file for the next loader it loads is taken only when the project lists none for its own. `None` when the project lists nothing fitting, as a Modrinth project never lists anything.
pub fn latest_fitting<'a>(
    project: &'a Project,
    kind: &ContentKind,
    target: &ContentTarget,
    level: ReleaseLevel,
) -> Option<&'a LatestFile> {
    let loaders: Vec<Option<ContentLoader>> = match &target.loader {
        Some(loader) if *kind == ContentKind::Mod => loader.loads().into_iter().map(Some).collect(),
        _ => vec![None],
    };
    let newest_for = |loader: &Option<ContentLoader>| {
        project
            .latest_files
            .iter()
            .filter(|latest| {
                target
                    .minecraft_version
                    .as_ref()
                    .is_none_or(|version| latest.game_version == *version)
            })
            .filter(|latest| loader.is_none() || latest.loader == *loader)
            .filter(|latest| level.admits(&latest.release_type))
            .filter_map(|latest| Some((id_of(&latest.file_id)?, latest)))
            .max_by_key(|(id, _)| *id)
            .map(|(_, latest)| latest)
    };
    loaders.iter().find_map(newest_for)
}

/// For each installed file whose project lists a newer file that fits the target and the level, that file: the newest by ID among the project's `latest_files`, when it is newer than the installed one.
pub(crate) fn newest_of(
    projects: &[Project],
    installed: &[InstalledContent],
    target: &ContentTarget,
    level: ReleaseLevel,
) -> Vec<NewestFile> {
    let by_id: HashMap<&str, &Project> = projects
        .iter()
        .map(|project| (project.id.as_str(), project))
        .collect();
    let mut newest = Vec::new();
    for file in installed {
        let Some(project) = by_id.get(file.project_id.as_str()) else {
            continue;
        };
        let Some(latest) = latest_fitting(project, &file.kind, target, level) else {
            continue;
        };
        let Some(id) = id_of(&latest.file_id) else {
            continue;
        };
        if id_of(&file.file_id).is_some_and(|installed| installed >= id) {
            continue;
        }
        newest.push(NewestFile {
            project_id: file.project_id.clone(),
            installed_id: file.file_id.clone(),
            file_id: latest.file_id.clone(),
            file_name: latest.file_name.clone(),
            version: None,
        });
    }
    newest
}

/// A fingerprint is 32 bits, so a match is taken only when the file's SHA-1 is the one CurseForge publishes for the matched file.
pub(crate) fn identified_of(files: &[HashedFile], matches: &[Matched]) -> Vec<IdentifiedFile> {
    files
        .iter()
        .filter_map(|file| {
            let mut same_fingerprint = matches
                .iter()
                .filter(|found| found.fingerprint == file.fingerprint)
                .peekable();
            let other = same_fingerprint
                .peek()
                .map(|found| found.file.file_name.clone());
            let Some(found) =
                same_fingerprint.find(|found| found.file.sha1.eq_ignore_ascii_case(&file.sha1))
            else {
                if let Some(other) = other {
                    log::info!(
                        "a file with the fingerprint of {other} is not that file by its hash, left alone"
                    );
                }
                return None;
            };
            Some(IdentifiedFile {
                sha1: file.sha1.clone(),
                project: found.project.clone(),
                file: found.file.clone(),
                version: None,
            })
        })
        .collect()
}

fn app_error(error: ApiError) -> ContentError {
    let site = ProjectSource::Curseforge;
    match error {
        ApiError::Network(source) => ContentError::Network { site, source },
        ApiError::Response(source) => ContentError::Response { site, source },
        ApiError::Refused {
            status,
            code,
            message,
            ..
        } => match code {
            Some(ErrorCode::ProjectNotFound | ErrorCode::FileNotFound) => {
                ContentError::NotFound { site }
            }
            Some(ErrorCode::NotAMember | ErrorCode::Banned) => ContentError::NoAccess { site },
            Some(ErrorCode::ContentUnavailable) => ContentError::Unavailable { site, status },
            _ if status == 404 => ContentError::NotFound { site },
            _ if status == 429 || status >= 500 => ContentError::Unavailable { site, status },
            _ => ContentError::Refused {
                site,
                status,
                message,
            },
        },
        ApiError::UpdateRequired => ContentError::UpdateRequired { site },
        source @ (ApiError::NoSession | ApiError::SignedOut { .. }) => {
            ContentError::Session { site, source }
        }
    }
}

impl<A: AppContent> ContentSource for Curseforge<A> {
    fn site(&self) -> ProjectSource {
        ProjectSource::Curseforge
    }

    async fn search(&self, query: &ContentQuery) -> Result<ContentSearch, ContentError> {
        let query = &searched(query);
        self.first(
            |site| async move { site.search(query).await },
            self.app_search(query),
        )
        .await
    }

    async fn search_packs(
        &self,
        query: &ContentQuery,
        fit: &PackFit,
    ) -> Result<ContentSearch, ContentError> {
        self.first(
            |site| async move { site.search_packs(query, fit).await },
            self.app_search_packs(query, fit),
        )
        .await
    }

    async fn categories(&self, kind: &ContentKind) -> Result<Vec<ContentCategory>, ContentError> {
        self.first(
            |site| async move { site.categories(kind).await },
            self.app_categories(kind),
        )
        .await
    }

    async fn projects(&self, ids: &[&str]) -> Result<Vec<Project>, ContentError> {
        self.first(
            |site| async move { site.projects(ids).await },
            self.app_projects(ids),
        )
        .await
    }

    async fn project_details(&self, id: &str) -> Result<ProjectDetails, ContentError> {
        self.first(
            |site| async move { site.project_details(id).await },
            self.app_project_details(id),
        )
        .await
    }

    async fn files(
        &self,
        project_id: &str,
        target: &ContentTarget,
        page: ContentPage,
    ) -> Result<ContentFiles, ContentError> {
        let listed = self
            .first(
                |site| async move { site.files(project_id, target, page).await },
                self.app_files(project_id, target, page),
            )
            .await?;
        let Some(next) = next_loaded(target).filter(|_| listed.pagination.total == 0) else {
            return Ok(listed);
        };
        let next = &next;
        self.first(
            |site| async move { site.files(project_id, next, page).await },
            self.app_files(project_id, next, page),
        )
        .await
    }

    async fn file(&self, id: &str) -> Result<ContentFile, ContentError> {
        self.first(|site| async move { site.file(id).await }, self.app_file(id))
            .await
    }

    async fn files_by_id(&self, ids: &[&str]) -> Result<Vec<ContentFile>, ContentError> {
        self.first(
            |site| async move { site.files_by_id(ids).await },
            self.app_files_by_id(ids),
        )
        .await
    }

    async fn changelog(
        &self,
        project_id: &str,
        file_id: &str,
    ) -> Result<Option<String>, ContentError> {
        self.first(
            |site| async move { site.changelog(project_id, file_id).await },
            self.app_changelog(project_id, file_id),
        )
        .await
    }

    async fn newest(
        &self,
        installed: &[InstalledContent],
        target: &ContentTarget,
        level: ReleaseLevel,
    ) -> Result<Vec<NewestFile>, ContentError> {
        self.first(
            |site| async move { site.newest(installed, target, level).await },
            self.app_newest(installed, target, level),
        )
        .await
    }

    async fn identify(&self, files: &[HashedFile]) -> Result<Vec<IdentifiedFile>, ContentError> {
        self.first(
            |site| async move { site.identify(files).await },
            self.app_identify(files),
        )
        .await
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Mutex;

    use launcher_api::{
        ContentDownload, ContentFileBatch, ContentFilters, ContentFingerprints, ContentKind,
        ContentLinks, ContentLoader, ContentProjectDetails, ContentProjects, FingerprintMatch,
        LatestFile, PackFileSource, Pagination, ReleaseType,
    };

    use super::*;
    use crate::Changelogs;

    /// Stands in for the app: answers what it was given, refuses with what it was given, and notes what it was asked.
    #[derive(Default)]
    struct FakeApp {
        projects: Vec<Project>,
        files: Vec<ContentFile>,
        refusal: Option<(u16, Option<ErrorCode>)>,
        no_session: bool,
        asked: Mutex<Vec<String>>,
    }

    impl FakeApp {
        fn refuse(&self) -> Result<(), ApiError> {
            if self.no_session {
                return Err(ApiError::NoSession);
            }
            match self.refusal {
                Some((status, code)) => Err(ApiError::Refused {
                    status,
                    code,
                    message: "no".into(),
                    retry_after: None,
                }),
                None => Ok(()),
            }
        }
    }

    impl AppContent for FakeApp {
        async fn search_content(&self, query: &ContentQuery) -> Result<ContentSearch, ApiError> {
            self.refuse()?;
            let target = match (&query.target.minecraft_version, &query.target.loader) {
                (None, None) => String::new(),
                (version, loader) => format!(
                    " for {} on {}",
                    version.as_deref().unwrap_or("any version"),
                    loader.as_ref().map_or("any loader", ContentLoader::name)
                ),
            };
            self.asked.lock().unwrap().push(format!(
                "search {} {} limit {}{target}",
                query.text,
                query.kind.name(),
                query.page.limit
            ));
            Ok(ContentSearch {
                projects: Vec::new(),
                pagination: Pagination {
                    page: 0,
                    limit: 20,
                    total: 0,
                    total_pages: 0,
                },
            })
        }

        async fn content_projects(&self, project_ids: &[u64]) -> Result<ContentProjects, ApiError> {
            self.refuse()?;
            self.asked
                .lock()
                .unwrap()
                .push(format!("projects {project_ids:?}"));
            let projects = project_ids
                .iter()
                .filter_map(|id| {
                    self.projects
                        .iter()
                        .find(|project| project.id == id.to_string())
                        .cloned()
                })
                .collect();
            Ok(ContentProjects {
                projects,
                unknown_project_ids: Vec::new(),
            })
        }

        async fn content_files(
            &self,
            project_id: u64,
            target: &ContentTarget,
            page: ContentPage,
        ) -> Result<ContentFiles, ApiError> {
            self.refuse()?;
            let loader = target
                .loader
                .as_ref()
                .map(|loader| format!(" on {}", loader.name()))
                .unwrap_or_default();
            self.asked.lock().unwrap().push(format!(
                "files {project_id} page {} limit {}{loader}",
                page.page, page.limit
            ));
            let files: Vec<ContentFile> = self
                .files
                .iter()
                .filter(|file| file.project_id == project_id.to_string())
                .filter(|file| {
                    target
                        .loader
                        .as_ref()
                        .is_none_or(|loader| file.loaders.contains(loader))
                })
                .cloned()
                .collect();
            let total = files.len() as u32;
            Ok(ContentFiles {
                files,
                pagination: Pagination {
                    page: page.page,
                    limit: page.limit,
                    total,
                    total_pages: total.min(1),
                },
            })
        }

        async fn content_file(&self, file_id: u64) -> Result<ContentFile, ApiError> {
            self.refuse()?;
            self.asked.lock().unwrap().push(format!("file {file_id}"));
            Err(ApiError::Refused {
                status: 404,
                code: Some(ErrorCode::FileNotFound),
                message: "no such file".into(),
                retry_after: None,
            })
        }

        async fn content_files_by_id(
            &self,
            file_ids: &[u64],
        ) -> Result<ContentFileBatch, ApiError> {
            self.refuse()?;
            self.asked
                .lock()
                .unwrap()
                .push(format!("files by id {file_ids:?}"));
            let mut batch = ContentFileBatch::default();
            for id in file_ids {
                match self.files.iter().find(|file| file.id == id.to_string()) {
                    Some(file) => batch.files.push(file.clone()),
                    None => batch.unknown_file_ids.push(id.to_string()),
                }
            }
            Ok(batch)
        }

        async fn content_project(
            &self,
            project_id: u64,
        ) -> Result<ContentProjectDetails, ApiError> {
            self.refuse()?;
            self.asked
                .lock()
                .unwrap()
                .push(format!("project {project_id}"));
            let project = self
                .projects
                .iter()
                .find(|project| project.id == project_id.to_string())
                .cloned()
                .ok_or(ApiError::Refused {
                    status: 404,
                    code: Some(ErrorCode::ProjectNotFound),
                    message: "no such project".into(),
                    retry_after: None,
                })?;
            Ok(ContentProjectDetails {
                project,
                description: Some(" ".into()),
                downloads: Some(42),
                categories: vec!["Technology".into()],
                links: ContentLinks {
                    source: Some("https://github.com/x/y".into()),
                    issues: None,
                    wiki: None,
                },
                created_at: Some("2019-01-01T00:00:00.000Z".into()),
                updated_at: Some("2026-09-01T10:00:00.000Z".into()),
                gallery: vec!["https://media.forgecdn.net/attachments/1.png".into()],
            })
        }

        async fn content_changelog(
            &self,
            project_id: u64,
            file_id: u64,
        ) -> Result<Option<String>, ApiError> {
            self.refuse()?;
            self.asked
                .lock()
                .unwrap()
                .push(format!("changelog {project_id} {file_id}"));
            Ok((file_id == 6641610).then(|| "<p>Fixed</p>".to_owned()))
        }

        async fn identify_fingerprints(
            &self,
            fingerprints: &[u32],
        ) -> Result<ContentFingerprints, ApiError> {
            self.refuse()?;
            self.asked
                .lock()
                .unwrap()
                .push(format!("fingerprints {fingerprints:?}"));
            let matches = fingerprints
                .iter()
                .filter(|fingerprint| matches!(**fingerprint, 77 | 78))
                .flat_map(|fingerprint| {
                    [
                        ("other", "0000"),
                        ("6641610", "A9993E364706816ABA3E25717850C26C9CD0D89D"),
                    ]
                    .map(|(id, sha1)| (*fingerprint, id, sha1))
                })
                .map(|(fingerprint, id, sha1)| FingerprintMatch {
                    fingerprint,
                    project: project("328085"),
                    file: ContentFile {
                        source: ProjectSource::Curseforge,
                        project_id: "328085".into(),
                        id: id.into(),
                        file_name: format!("create-{id}.jar"),
                        size: 1,
                        sha1: sha1.into(),
                        page_url:
                            "https://www.curseforge.com/minecraft/mc-mods/create/files/6641610"
                                .into(),
                        download: ContentDownload {
                            served_by: PackFileSource::Curseforge,
                            url: None,
                        },
                        display_name: "Create 6.0.6".into(),
                        version: None,
                        release_type: ReleaseType::Release,
                        published_at: None,
                        game_versions: Vec::new(),
                        loaders: Vec::new(),
                        dependencies: Vec::new(),
                        downloads: None,
                        changelog: None,
                    },
                })
                .collect();
            Ok(ContentFingerprints {
                matches,
                unmatched_fingerprints: Vec::new(),
            })
        }

        async fn content_categories(
            &self,
            kind: &ContentKind,
        ) -> Result<Vec<ContentCategory>, ApiError> {
            self.refuse()?;
            self.asked
                .lock()
                .unwrap()
                .push(format!("categories {}", kind.name()));
            Ok(vec![ContentCategory {
                id: "412".into(),
                name: "Technology".into(),
                parent_id: None,
            }])
        }
    }

    fn project(id: &str) -> Project {
        Project {
            source: ProjectSource::Curseforge,
            id: id.into(),
            slug: format!("p{id}"),
            kind: ContentKind::Mod,
            name: format!("Project {id}"),
            summary: None,
            author: None,
            icon_url: None,
            url: format!("https://www.curseforge.com/minecraft/mc-mods/p{id}"),
            latest_files: Vec::new(),
        }
    }

    fn file(id: &str, project_id: &str) -> ContentFile {
        ContentFile {
            source: ProjectSource::Curseforge,
            project_id: project_id.into(),
            id: id.into(),
            file_name: format!("file-{id}.jar"),
            size: 1,
            sha1: "a9993e364706816aba3e25717850c26c9cd0d89d".into(),
            page_url: format!(
                "https://www.curseforge.com/minecraft/mc-mods/p{project_id}/files/{id}"
            ),
            download: ContentDownload {
                served_by: PackFileSource::Curseforge,
                url: Some(format!(
                    "https://edge.forgecdn.net/files/{id}/file-{id}.jar"
                )),
            },
            display_name: format!("File {id}"),
            version: None,
            release_type: ReleaseType::Release,
            published_at: None,
            game_versions: vec!["1.21.1".into()],
            loaders: vec![ContentLoader::Neoforge],
            dependencies: Vec::new(),
            downloads: None,
            changelog: None,
        }
    }

    fn latest(file_id: &str, game_version: &str, loader: Option<ContentLoader>) -> LatestFile {
        LatestFile {
            file_id: file_id.into(),
            file_name: format!("file-{file_id}.jar"),
            game_version: game_version.into(),
            loader,
            release_type: ReleaseType::Release,
        }
    }

    #[tokio::test]
    async fn files_are_identified_by_their_fingerprints_through_the_app_and_confirmed_by_hash() {
        let app = FakeApp::default();
        let curseforge = Curseforge::new(&app);
        let hashed = |sha1: &str, fingerprint: u32| HashedFile {
            sha1: sha1.into(),
            fingerprint,
        };
        const CREATE: &str = "a9993e364706816aba3e25717850c26c9cd0d89d";

        let identified = curseforge
            .identify(&[
                hashed(CREATE, 77),
                hashed("bbbb", 5),
                hashed("cccc", 78),
                hashed(CREATE, 77),
            ])
            .await
            .unwrap();

        assert_eq!(
            identified.len(),
            2,
            "a fingerprint alone is no match: the file with the other hash is left out"
        );
        assert_eq!(identified[0].sha1, CREATE);
        assert_eq!(identified[0].project.id, "328085");
        assert_eq!(
            identified[0].file.id, "6641610",
            "of the files with the fingerprint, the one with the hash is taken, not the first"
        );
        assert_eq!(identified[0].version, None);
        assert_eq!(identified[1].sha1, CREATE);
        assert_eq!(*app.asked.lock().unwrap(), ["fingerprints [77, 5, 78]"]);
        assert!(curseforge.identify(&[]).await.unwrap().is_empty());
        assert_eq!(app.asked.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn the_newest_file_comes_from_what_the_app_lists_next_to_the_project() {
        let mut create = project("328085");
        let mut beta = latest("99", "1.21.1", Some(ContentLoader::Neoforge));
        beta.release_type = ReleaseType::Beta;
        create.latest_files = vec![
            latest("90", "1.21.1", Some(ContentLoader::Forge)),
            latest("88", "1.21.1", Some(ContentLoader::Neoforge)),
            latest("95", "1.20.1", Some(ContentLoader::Neoforge)),
            latest("100", "1.21.1", None),
            beta,
        ];
        let mut faithful = project("1");
        faithful.kind = ContentKind::Resourcepack;
        faithful.latest_files = vec![latest("40", "1.21.1", None), latest("41", "1.20.1", None)];
        let same = project("2");
        let app = FakeApp {
            projects: vec![create, faithful, same],
            ..FakeApp::default()
        };
        let curseforge = Curseforge::new(&app);
        let target = ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: Some(ContentLoader::Neoforge),
        };
        let installed = |project_id: &str, file_id: &str, kind: ContentKind| InstalledContent {
            project_id: project_id.into(),
            file_id: file_id.into(),
            sha1: String::new(),
            kind,
        };

        let newest = curseforge
            .newest(
                &[
                    installed("328085", "80", ContentKind::Mod),
                    installed("1", "30", ContentKind::Resourcepack),
                    installed("2", "5", ContentKind::Mod),
                    installed("328085", "88", ContentKind::Mod),
                    installed("9", "1", ContentKind::Mod),
                ],
                &target,
                ReleaseLevel::Release,
            )
            .await
            .unwrap();
        let with_betas = curseforge
            .newest(
                &[installed("328085", "88", ContentKind::Mod)],
                &target,
                ReleaseLevel::Beta,
            )
            .await
            .unwrap();

        assert_eq!(
            newest,
            [
                NewestFile {
                    project_id: "328085".into(),
                    installed_id: "80".into(),
                    file_id: "88".into(),
                    file_name: "file-88.jar".into(),
                    version: None,
                },
                NewestFile {
                    project_id: "1".into(),
                    installed_id: "30".into(),
                    file_id: "40".into(),
                    file_name: "file-40.jar".into(),
                    version: None,
                },
            ]
        );
        assert_eq!(with_betas.len(), 1);
        assert_eq!(with_betas[0].file_id, "99");
        assert_eq!(
            *app.asked.lock().unwrap(),
            ["projects [328085, 1, 2, 9]", "projects [328085]"]
        );
    }

    #[tokio::test]
    async fn projects_are_asked_for_by_their_numbers_and_answered_in_the_order_asked() {
        let app = FakeApp {
            projects: vec![project("2"), project("1")],
            ..FakeApp::default()
        };
        let curseforge = Curseforge::new(&app);

        let found = curseforge
            .projects(&["1", "not-a-number", "2", "1", "0"])
            .await
            .unwrap();

        assert_eq!(found.len(), 2);
        assert_eq!(found[0].id, "1");
        assert_eq!(found[1].id, "2");
        assert_eq!(*app.asked.lock().unwrap(), ["projects [1, 2]"]);
    }

    #[tokio::test]
    async fn an_id_that_is_not_a_number_is_not_found_without_asking() {
        let app = FakeApp::default();
        let curseforge = Curseforge::new(&app);

        assert!(curseforge.projects(&["AANobbMI"]).await.unwrap().is_empty());
        let details = curseforge.project_details("AANobbMI").await;
        assert!(matches!(details, Err(ContentError::NotFound { .. })));
        let files = curseforge
            .files(
                "AANobbMI",
                &ContentTarget::default(),
                ContentPage::default(),
            )
            .await;
        assert!(matches!(files, Err(ContentError::NotFound { .. })));
        let file = curseforge.file("uMOpc5uV").await;
        assert!(matches!(file, Err(ContentError::NotFound { .. })));
        assert!(app.asked.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn details_hold_what_the_app_answers_and_nothing_curseforge_does_not_name() {
        let app = FakeApp {
            projects: vec![project("7")],
            ..FakeApp::default()
        };
        let curseforge = Curseforge::new(&app);

        let details = curseforge.project_details("7").await.unwrap();

        assert_eq!(details.project.name, "Project 7");
        assert_eq!(details.description, None, "a blank description is none");
        assert_eq!(details.downloads, Some(42));
        assert_eq!(details.followers, None);
        assert_eq!(details.categories, ["Technology"]);
        assert_eq!(details.license, None);
        assert_eq!(
            details.links.source.as_deref(),
            Some("https://github.com/x/y")
        );
        assert_eq!(details.links.discord, None);
        assert_eq!(
            details.created_at.as_deref(),
            Some("2019-01-01T00:00:00.000Z")
        );
        assert_eq!(details.gallery.len(), 1);
        let missing = curseforge.project_details("8").await.unwrap_err();
        assert!(matches!(missing, ContentError::NotFound { .. }));
        assert_eq!(*app.asked.lock().unwrap(), ["project 7", "project 8"]);
    }

    #[tokio::test]
    async fn a_changelog_is_asked_for_by_the_numbers_of_its_project_and_file() {
        let app = FakeApp::default();
        let curseforge = Curseforge::new(&app);

        let changelog = curseforge.changelog("328085", "6641610").await.unwrap();
        assert_eq!(changelog.as_deref(), Some("<p>Fixed</p>"));
        let none = curseforge.changelog("328085", "1").await.unwrap();
        assert_eq!(none, None);
        let odd = curseforge
            .changelog("AANobbMI", "6641610")
            .await
            .unwrap_err();
        assert!(matches!(odd, ContentError::NotFound { .. }));
        assert_eq!(
            *app.asked.lock().unwrap(),
            ["changelog 328085 6641610", "changelog 328085 1"]
        );
    }

    #[tokio::test]
    async fn a_changelog_read_once_is_not_asked_for_again() {
        let app = FakeApp::default();
        let curseforge = Curseforge::new(&app);
        let changelogs = Changelogs::new();

        for _ in 0..2 {
            let changelog = changelogs
                .get(&curseforge, "328085", "6641610")
                .await
                .unwrap();
            assert_eq!(changelog.as_deref(), Some("<p>Fixed</p>"));
            let none = changelogs.get(&curseforge, "328085", "1").await.unwrap();
            assert_eq!(none, None);
        }
        assert_eq!(
            *app.asked.lock().unwrap(),
            ["changelog 328085 6641610", "changelog 328085 1"]
        );
    }

    #[tokio::test]
    async fn the_codes_of_the_app_become_the_errors_of_a_site() {
        let app = FakeApp::default();
        let error = Curseforge::new(&app).file("5").await.unwrap_err();
        assert!(matches!(error, ContentError::NotFound { .. }));
        assert_eq!(*error.site(), ProjectSource::Curseforge);

        for (status, code, expected) in [
            (503, Some(ErrorCode::ContentUnavailable), "unavailable"),
            (502, None, "unavailable"),
            (429, None, "unavailable"),
            (404, Some(ErrorCode::ProjectNotFound), "not found"),
            (404, None, "not found"),
            (403, Some(ErrorCode::Unknown), "refused"),
            (403, Some(ErrorCode::NotAMember), "no access"),
            (403, Some(ErrorCode::Banned), "no access"),
        ] {
            let app = FakeApp {
                refusal: Some((status, code)),
                ..FakeApp::default()
            };
            let error = Curseforge::new(&app)
                .files("1", &ContentTarget::default(), ContentPage::default())
                .await
                .unwrap_err();
            let got = match error {
                ContentError::Unavailable { status: got, .. } => {
                    assert_eq!(got, status);
                    "unavailable"
                }
                ContentError::NotFound { .. } => "not found",
                ContentError::Refused { message, .. } => {
                    assert_eq!(message, "no");
                    "refused"
                }
                ContentError::NoAccess { .. } => "no access",
                other => panic!("unexpected {other:?}"),
            };
            assert_eq!(got, expected, "{status} {code:?}");
        }
    }

    #[test]
    fn session_errors_of_the_app_are_kept_apart_from_a_needed_update() {
        let error = app_error(ApiError::NoSession);
        assert!(matches!(
            error,
            ContentError::Session {
                source: ApiError::NoSession,
                ..
            }
        ));
        let error = app_error(ApiError::SignedOut { code: None });
        assert!(matches!(error, ContentError::Session { .. }));
        let error = app_error(ApiError::UpdateRequired);
        assert!(matches!(error, ContentError::UpdateRequired { .. }));
        assert_eq!(*error.site(), ProjectSource::Curseforge);
    }

    #[tokio::test]
    async fn pages_are_asked_for_within_what_the_app_accepts() {
        let app = FakeApp::default();
        let curseforge = Curseforge::new(&app);
        let query = ContentQuery {
            text: "x".into(),
            kind: ContentKind::Mod,
            target: ContentTarget::default(),
            filters: ContentFilters::default(),
            page: ContentPage {
                page: 0,
                limit: 500,
            },
        };

        curseforge.search(&query).await.unwrap();
        curseforge
            .files(
                "1",
                &ContentTarget::default(),
                ContentPage { page: 2, limit: 0 },
            )
            .await
            .unwrap();

        assert_eq!(
            *app.asked.lock().unwrap(),
            ["search x mod limit 50", "files 1 page 2 limit 1"]
        );
    }

    #[tokio::test]
    async fn a_pack_search_takes_the_picked_loader_and_version_as_its_target_within_the_fit() {
        let app = FakeApp::default();
        let curseforge = Curseforge::new(&app);
        let fit = PackFit {
            loaders: vec![ContentLoader::Neoforge, ContentLoader::Fabric],
            minecraft_versions: vec!["1.21.1".into(), "1.20.1".into()],
        };
        let query = ContentQuery {
            text: "sky".into(),
            kind: ContentKind::Modpack,
            target: ContentTarget::default(),
            filters: ContentFilters::default(),
            page: ContentPage::default(),
        };
        let picked = ContentQuery {
            filters: ContentFilters {
                loader: Some(ContentLoader::Fabric),
                minecraft_version: Some("1.20.1".into()),
                ..ContentFilters::default()
            },
            ..query.clone()
        };

        curseforge.search_packs(&query, &fit).await.unwrap();
        curseforge.search_packs(&picked, &fit).await.unwrap();

        assert_eq!(
            *app.asked.lock().unwrap(),
            [
                "search sky modpack limit 20",
                "search sky modpack limit 20 for 1.20.1 on fabric"
            ],
            "without a pick the search is not narrowed: CurseForge cannot be asked for two loaders at once"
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
            let found = curseforge.search_packs(&outside, &fit).await.unwrap();
            assert!(found.projects.is_empty());
            assert_eq!(found.pagination.total, 0);
        }
        assert_eq!(
            app.asked.lock().unwrap().len(),
            2,
            "a pick outside the fit asks nothing"
        );
    }

    #[tokio::test]
    async fn a_quilt_instance_finds_fabric_mods_and_keeps_a_projects_own_quilt_files() {
        let fabric_only = ContentFile {
            loaders: vec![ContentLoader::Fabric],
            ..file("70", "7")
        };
        let quilt = ContentFile {
            loaders: vec![ContentLoader::Quilt],
            ..file("81", "8")
        };
        let both = ContentFile {
            loaders: vec![ContentLoader::Fabric],
            ..file("80", "8")
        };
        let mut seven = project("7");
        seven.latest_files = vec![
            latest("70", "1.21.1", Some(ContentLoader::Fabric)),
            latest("75", "1.21.1", Some(ContentLoader::Neoforge)),
        ];
        let mut eight = project("8");
        eight.latest_files = vec![
            latest("81", "1.21.1", Some(ContentLoader::Quilt)),
            latest("90", "1.21.1", Some(ContentLoader::Fabric)),
        ];
        let app = FakeApp {
            projects: vec![seven, eight],
            files: vec![fabric_only, quilt, both],
            ..FakeApp::default()
        };
        let curseforge = Curseforge::new(&app);
        let target = ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: Some(ContentLoader::Quilt),
        };
        let search = |kind: ContentKind| ContentQuery {
            text: "x".into(),
            kind,
            target: target.clone(),
            filters: ContentFilters::default(),
            page: ContentPage::default(),
        };

        curseforge.search(&search(ContentKind::Mod)).await.unwrap();
        curseforge
            .search(&search(ContentKind::Modpack))
            .await
            .unwrap();
        let of_seven = curseforge
            .files("7", &target, ContentPage::default())
            .await
            .unwrap();
        let of_eight = curseforge
            .files("8", &target, ContentPage::default())
            .await
            .unwrap();
        let installed = |project_id: &str| InstalledContent {
            project_id: project_id.into(),
            file_id: "60".into(),
            sha1: String::new(),
            kind: ContentKind::Mod,
        };
        let newest = curseforge
            .newest(
                &[installed("7"), installed("8")],
                &target,
                ReleaseLevel::Release,
            )
            .await
            .unwrap();

        assert_eq!(of_seven.files[0].id, "70");
        assert_eq!(of_eight.files.len(), 1);
        assert_eq!(of_eight.files[0].id, "81");
        let offered: Vec<_> = newest.iter().map(|file| file.file_id.as_str()).collect();
        assert_eq!(
            offered,
            ["70", "81"],
            "a project's own Quilt build wins over its newer Fabric one"
        );
        assert_eq!(
            *app.asked.lock().unwrap(),
            [
                "search x mod limit 20 for 1.21.1 on fabric",
                "search x modpack limit 20 for 1.21.1 on quilt",
                "files 7 page 0 limit 20 on quilt",
                "files 7 page 0 limit 20 on fabric",
                "files 8 page 0 limit 20 on quilt",
                "projects [7, 8]",
            ]
        );
    }

    #[tokio::test]
    async fn files_are_asked_for_by_their_ids_at_once_and_answered_in_the_order_asked() {
        let app = FakeApp {
            files: vec![file("5", "328085"), file("9", "7")],
            ..FakeApp::default()
        };
        let curseforge = Curseforge::new(&app);

        let found = curseforge
            .files_by_id(&["9", "x", "5", "9", "0", "2"])
            .await
            .unwrap();

        assert_eq!(found.len(), 2);
        assert_eq!(found[0].id, "9");
        assert_eq!(found[1].id, "5");
        assert_eq!(
            *app.asked.lock().unwrap(),
            ["files by id [9, 5, 2]"],
            "each number once, what is no number never"
        );
        assert!(curseforge.files_by_id(&["x"]).await.unwrap().is_empty());
        assert_eq!(app.asked.lock().unwrap().len(), 1);
    }

    #[tokio::test]
    async fn categories_are_asked_of_the_app_by_kind() {
        let app = FakeApp::default();

        let found = Curseforge::new(&app)
            .categories(&ContentKind::Shader)
            .await
            .unwrap();

        assert_eq!(found[0].name, "Technology");
        assert_eq!(*app.asked.lock().unwrap(), ["categories shader"]);
    }

    #[tokio::test]
    async fn with_a_key_curseforge_is_asked_first_and_the_app_once_the_key_is_refused() {
        use crate::{key::tests::MemoryStore, key::KeyStatus, testing::Site};

        let site = Site::open().await;
        site.page(
            "/mods",
            r#"{"data":[{"id":7,"classId":6,"slug":"seven","name":"Seven","links":{"websiteUrl":"https://www.curseforge.com/minecraft/mc-mods/seven"}}]}"#,
        );
        let store = Arc::new(MemoryStore::holding("$2a$10$stored"));
        let key = Arc::new(CurseforgeKey::at(store, &site.url()));
        let app = FakeApp {
            projects: vec![project("7")],
            ..FakeApp::default()
        };
        let curseforge = Curseforge::with_key(&app, key.clone());

        let found = curseforge.projects(&["7"]).await.unwrap();
        assert_eq!(found[0].name, "Seven", "CurseForge itself answered");
        let missing = curseforge.file("9").await.unwrap_err();
        assert!(
            matches!(missing, ContentError::NotFound { .. }),
            "what CurseForge does not know, the app is not asked about"
        );
        assert!(app.asked.lock().unwrap().is_empty());
        assert_eq!(key.status().await, KeyStatus::Set);

        site.answer("/mods/7/files", 403, "", "");
        site.page("/games/432", r#"{"data":{"id":432}}"#);
        let listed = curseforge
            .files("7", &ContentTarget::default(), ContentPage::default())
            .await
            .unwrap();
        assert!(listed.files.is_empty());
        assert_eq!(
            *app.asked.lock().unwrap(),
            ["files 7 page 0 limit 20"],
            "the app answered the one question CurseForge refused"
        );
        assert_eq!(
            key.status().await,
            KeyStatus::Set,
            "a refusal of one question is no verdict while the check passes"
        );
        assert_eq!(
            site.targets()[2..],
            ["GET /mods/7/files?index=0&pageSize=20", "GET /games/432"]
        );
        curseforge
            .files("7", &ContentTarget::default(), ContentPage::default())
            .await
            .unwrap();
        assert_eq!(
            site.requests().len(),
            6,
            "the next question is asked directly again"
        );

        site.answer("/games/432", 403, "", "");
        curseforge
            .files("7", &ContentTarget::default(), ContentPage::default())
            .await
            .unwrap();
        assert_eq!(key.status().await, KeyStatus::Refused);
        assert_eq!(app.asked.lock().unwrap().len(), 3);

        let again = curseforge.projects(&["7"]).await.unwrap();
        assert_eq!(again[0].name, "Project 7", "the app's answer from now on");
        assert_eq!(site.requests().len(), 8, "CurseForge is not asked again");
        assert!(Curseforge::new(&app).projects(&["7"]).await.is_ok());
        assert_eq!(site.requests().len(), 8);
    }

    #[tokio::test]
    async fn with_a_key_the_app_answers_while_curseforge_holds_the_key_off() {
        use crate::{key::tests::MemoryStore, key::KeyStatus, testing::Site};

        let site = Site::open().await;
        site.answer("/mods", 429, "Retry-After: 3600\r\n", "");
        let store = Arc::new(MemoryStore::holding("$2a$10$stored"));
        let key = Arc::new(CurseforgeKey::at(store, &site.url()));
        let app = FakeApp {
            projects: vec![project("7")],
            ..FakeApp::default()
        };
        let curseforge = Curseforge::with_key(&app, key.clone());

        let found = curseforge.projects(&["7"]).await.unwrap();

        assert_eq!(
            found[0].name, "Project 7",
            "the app answered the question CurseForge did not"
        );
        assert_eq!(site.requests().len(), 1);
        assert_eq!(
            key.status().await,
            KeyStatus::Set,
            "a rate limit is no verdict on the key"
        );

        curseforge.projects(&["7"]).await.unwrap();
        assert_eq!(
            site.requests().len(),
            1,
            "CurseForge is not asked again while it holds the key off"
        );
        assert_eq!(*app.asked.lock().unwrap(), ["projects [7]", "projects [7]"]);

        let not_a_member = FakeApp {
            refusal: Some((403, Some(ErrorCode::NotAMember))),
            ..FakeApp::default()
        };
        let error = Curseforge::with_key(&not_a_member, key.clone())
            .projects(&["7"])
            .await
            .unwrap_err();
        assert!(
            matches!(error, ContentError::Unavailable { status: 429, .. }),
            "a player the app does not answer for keeps CurseForge's own error: {error:?}"
        );
        assert_eq!(site.requests().len(), 1);
    }

    #[tokio::test]
    async fn with_a_key_the_app_answers_when_curseforge_cannot_be_reached() {
        use crate::{key::tests::MemoryStore, key::KeyStatus};

        let unreachable = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
            format!("http://{}", listener.local_addr().unwrap())
        };
        let store = Arc::new(MemoryStore::holding("$2a$10$stored"));
        let key = Arc::new(CurseforgeKey::at(store, &unreachable));
        let app = FakeApp {
            projects: vec![project("7")],
            ..FakeApp::default()
        };
        let curseforge = Curseforge::with_key(&app, key.clone());

        let found = curseforge.projects(&["7"]).await.unwrap();

        assert_eq!(found[0].name, "Project 7");
        assert_eq!(*app.asked.lock().unwrap(), ["projects [7]"]);
        assert_eq!(key.status().await, KeyStatus::Set);

        curseforge.projects(&["7"]).await.unwrap();
        assert_eq!(
            app.asked.lock().unwrap().len(),
            2,
            "the app answers the next question too, while CurseForge is left alone"
        );

        let signed_out = FakeApp {
            no_session: true,
            ..FakeApp::default()
        };
        let error = Curseforge::with_key(&signed_out, key.clone())
            .projects(&["7"])
            .await
            .unwrap_err();
        assert!(
            matches!(error, ContentError::Unreachable { .. }),
            "a player the app has no session for keeps CurseForge's own error: {error:?}"
        );
    }
}
