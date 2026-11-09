use serde::{Deserialize, Serialize};

use super::{CONTENT_PROJECTS_MAX, CONTENT_TIMEOUT, PROJECTS_PATH};
use crate::{client::ApiClient, error::ApiError, pack::Project};

/// The projects the app found by ID. An ID it does not know, or that is not a mod, a resource pack, a shader or a modpack, comes back in `unknown_project_ids`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentProjects {
    pub projects: Vec<Project>,
    #[serde(default)]
    pub unknown_project_ids: Vec<String>,
}

/// Where a project links to beside its page, as CurseForge lists them. Each is `None` when the project names none.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct ContentLinks {
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub issues: Option<String>,
    #[serde(default)]
    pub wiki: Option<String>,
}

/// One project in full, as the app answers it from CurseForge. A key the app does not answer is its default.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentProjectDetails {
    #[serde(flatten)]
    pub project: Project,
    /// CurseForge's HTML as it comes.
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub downloads: Option<u64>,
    /// Names, in CurseForge's order.
    #[serde(default)]
    pub categories: Vec<String>,
    #[serde(default)]
    pub links: ContentLinks,
    /// As ISO 8601 times.
    #[serde(default)]
    pub created_at: Option<String>,
    #[serde(default)]
    pub updated_at: Option<String>,
    /// Full-size picture addresses, in order.
    #[serde(default)]
    pub gallery: Vec<String>,
}

#[derive(Deserialize)]
struct ProjectAnswer {
    project: ContentProjectDetails,
}

/// The app validates CurseForge IDs as strings of digits, so they go as strings.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ProjectsBody {
    project_ids: Vec<String>,
}

impl ApiClient {
    /// The projects with these IDs, asked for in groups the app accepts.
    pub async fn content_projects(
        &self,
        access_token: &str,
        project_ids: &[u64],
    ) -> Result<ContentProjects, ApiError> {
        let mut found = ContentProjects::default();
        for project_ids in project_ids.chunks(CONTENT_PROJECTS_MAX) {
            let body = ProjectsBody {
                project_ids: project_ids.iter().map(u64::to_string).collect(),
            };
            let part: ContentProjects = self
                .post_as(PROJECTS_PATH, access_token, &body, CONTENT_TIMEOUT)
                .await?;
            found.projects.extend(part.projects);
            found.unknown_project_ids.extend(part.unknown_project_ids);
        }
        Ok(found)
    }

    pub async fn content_project(
        &self,
        access_token: &str,
        project_id: u64,
    ) -> Result<ContentProjectDetails, ApiError> {
        let path = format!("{PROJECTS_PATH}/{project_id}");
        let answer: ProjectAnswer = self
            .get_as_within(&path, access_token, CONTENT_TIMEOUT)
            .await?;
        Ok(answer.project)
    }
}
