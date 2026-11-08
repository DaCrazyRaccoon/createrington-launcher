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
mod tests;
