use std::{collections::HashMap, time::SystemTime};

use launcher_api::{
    ContentAge, ContentEnvironment, ContentKind, ContentQuery, ContentSearch, Project, ProjectHit,
    CONTENT_CATEGORIES_MAX,
};
use launcher_core::time::seconds_at;
use serde::Deserialize;

use super::{json_list, project_of, Modrinth, ProjectParts};
use crate::{error::ContentError, shared::pagination};

#[derive(Deserialize)]
struct SearchAnswer {
    hits: Vec<Hit>,
    total_hits: u64,
}

#[derive(Deserialize)]
struct Hit {
    project_id: String,
    project_type: String,
    slug: String,
    author: Option<String>,
    title: String,
    description: Option<String>,
    icon_url: Option<String>,
    #[serde(default)]
    downloads: u64,
}

fn hit_project(hit: Hit) -> Option<ProjectHit> {
    let project = project_of(ProjectParts {
        project_type: hit.project_type,
        id: hit.project_id,
        slug: hit.slug,
        title: hit.title,
        description: hit.description,
        author: hit.author,
        icon_url: hit.icon_url,
    })?;
    Some(ProjectHit {
        project,
        downloads: hit.downloads,
    })
}

fn environment_facets(environment: ContentEnvironment) -> [Vec<String>; 2] {
    let (needed, other) = match environment {
        ContentEnvironment::Client => ("client_side", "server_side"),
        ContentEnvironment::Server => ("server_side", "client_side"),
    };
    [
        vec![format!("{needed}:required"), format!("{needed}:optional")],
        vec![format!("{other}:optional"), format!("{other}:unsupported")],
    ]
}

pub(super) fn updated_facet(age: ContentAge, now: SystemTime) -> String {
    let now = seconds_at(now);
    format!("modified_timestamp>={}", now.saturating_sub(age.seconds()))
}

impl Modrinth {
    /// A search of the query's kind, with `facets` in front of the ones the query's filters make. A hit of another kind than asked is left out.
    pub(super) async fn search_within(
        &self,
        query: &ContentQuery,
        facets: Vec<Vec<String>>,
    ) -> Result<ContentSearch, ContentError> {
        let page = query.page.clamped();
        let mut facets = facets;
        facets.insert(0, vec![format!("project_type:{}", query.kind.name())]);
        for category in query.filters.categories.iter().take(CONTENT_CATEGORIES_MAX) {
            facets.push(vec![format!("categories:{category}")]);
        }
        if query.kind == ContentKind::Mod {
            if let Some(environment) = query.filters.environment {
                facets.extend(environment_facets(environment));
            }
        }
        if let Some(license) = &query.filters.license {
            facets.push(vec![format!("license:{license}")]);
        }
        if query.filters.open_source {
            facets.push(vec!["open_source:true".to_owned()]);
        }
        if let Some(age) = query.filters.updated_within {
            facets.push(vec![updated_facet(age, SystemTime::now())]);
        }
        let index = match query.filters.sort {
            Some(sort) => sort.name(),
            None if query.text.trim().is_empty() => "downloads",
            None => "relevance",
        };
        let parameters = [
            ("query", query.text.clone()),
            ("facets", serde_json::to_string(&facets).unwrap_or_default()),
            ("index", index.to_owned()),
            ("offset", page.offset().to_string()),
            ("limit", page.limit.to_string()),
        ];
        let answer: SearchAnswer = self.requests.get("/search", &parameters).await?;
        Ok(ContentSearch {
            projects: answer
                .hits
                .into_iter()
                .filter_map(hit_project)
                .filter(|hit| hit.project.kind == query.kind)
                .collect(),
            pagination: pagination(page.page, page.limit, answer.total_hits),
        })
    }

    /// The projects a search finds by ID, those Modrinth lists. An unlisted project is not among them.
    pub(super) async fn listed(
        &self,
        ids: &[&str],
    ) -> Result<HashMap<String, Project>, ContentError> {
        let facet: Vec<String> = ids.iter().map(|id| format!("project_id:{id}")).collect();
        let query = [
            ("facets", format!("[{}]", json_list(&facet))),
            ("limit", ids.len().to_string()),
        ];
        let answer: SearchAnswer = self.requests.get("/search", &query).await?;
        Ok(answer
            .hits
            .into_iter()
            .filter_map(hit_project)
            .map(|hit| (hit.project.id.clone(), hit.project))
            .collect())
    }
}
