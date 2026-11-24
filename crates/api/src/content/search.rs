use serde::{Deserialize, Serialize};

use super::{
    borrowed, target_pairs, with_query, ContentKind, ContentLoader, ContentPage, ContentTarget,
    CATEGORIES_PATH, CONTENT_CATEGORIES_MAX, CONTENT_TIMEOUT, SEARCH_PATH,
};
use crate::{
    client::ApiClient,
    error::ApiError,
    pack::{Pagination, Project, ProjectSource},
};

/// A project as a search lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS))]
pub struct ProjectHit {
    #[serde(flatten)]
    pub project: Project,
    pub downloads: u64,
}

/// One page of a search, most relevant first.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ContentSearch {
    pub projects: Vec<ProjectHit>,
    pub pagination: Pagination,
}

/// The order of a search, always the most first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum ContentSort {
    /// CurseForge has no relevance order and answers its popularity order.
    Relevance,
    Downloads,
    Newest,
    Updated,
}

impl ContentSort {
    /// The order a search on `site` comes in when the player picked none: the most downloaded first on Modrinth while there is no text, the most relevant first everywhere else.
    pub fn unpicked(site: &ProjectSource, has_text: bool) -> Self {
        match (site, has_text) {
            (ProjectSource::Modrinth, false) => Self::Downloads,
            _ => Self::Relevance,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Relevance => "relevance",
            Self::Downloads => "downloads",
            Self::Newest => "newest",
            Self::Updated => "updated",
        }
    }
}

/// The side a mod is for. Only Modrinth knows it: CurseForge ignores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum ContentEnvironment {
    /// Mods that work in the game without the server having them.
    Client,
    /// Mods that work on a server without the players having them.
    Server,
}

/// How recently a project was last changed. Only Modrinth knows it: CurseForge ignores it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "lowercase")]
pub enum ContentAge {
    Week,
    Month,
    Quarter,
    Year,
}

impl ContentAge {
    /// How far back the age reaches, in seconds.
    pub fn seconds(self) -> u64 {
        const DAY: u64 = 24 * 60 * 60;
        match self {
            Self::Week => 7 * DAY,
            Self::Month => 30 * DAY,
            Self::Quarter => 91 * DAY,
            Self::Year => 365 * DAY,
        }
    }
}

/// What narrows a search beyond its text, kind and target. The default narrows nothing.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase", default)]
pub struct ContentFilters {
    /// IDs as the asked site's `ContentCategory::id`, at most `CONTENT_CATEGORIES_MAX`.
    pub categories: Vec<String>,
    /// `None` leaves the order to the site, as `ContentQuery::sort_on` names it.
    pub sort: Option<ContentSort>,
    pub environment: Option<ContentEnvironment>,
    pub updated_within: Option<ContentAge>,
    /// An SPDX ID, as Modrinth names licenses. Only Modrinth knows it: CurseForge ignores it.
    pub license: Option<String>,
    /// Only Modrinth knows it: CurseForge ignores it.
    pub open_source: bool,
    /// Only a modpack search uses it: the loader the packs run on, within those this launcher installs.
    pub loader: Option<ContentLoader>,
    /// Only a modpack search uses it: the Minecraft version the packs run on, within those this launcher installs.
    pub minecraft_version: Option<String>,
}

/// A category a site sorts projects of a kind into.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ContentCategory {
    /// What a search takes: CurseForge's number, Modrinth's name.
    pub id: String,
    pub name: String,
    /// The category this one sits under, `None` for one right under its kind.
    #[serde(default)]
    pub parent_id: Option<String>,
}

/// What to search for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContentQuery {
    /// Empty lists the most popular projects of the kind.
    pub text: String,
    pub kind: ContentKind,
    pub target: ContentTarget,
    pub filters: ContentFilters,
    pub page: ContentPage,
}

impl ContentQuery {
    /// The order the search comes in on `site`: the picked one, or `ContentSort::unpicked`. Every search is asked with it, so no site is left to pick an order of its own.
    pub fn sort_on(&self, site: &ProjectSource) -> ContentSort {
        let has_text = !self.text.trim().is_empty();
        let unpicked = || ContentSort::unpicked(site, has_text);
        self.filters.sort.unwrap_or_else(unpicked)
    }
}

#[derive(Deserialize)]
struct CategoriesAnswer {
    categories: Vec<ContentCategory>,
}

impl ApiClient {
    pub async fn search_content(
        &self,
        access_token: &str,
        query: &ContentQuery,
    ) -> Result<ContentSearch, ApiError> {
        let mut pairs = vec![
            ("query", query.text.clone()),
            ("kind", query.kind.name().to_owned()),
        ];
        pairs.extend(target_pairs(&query.target, &query.page));
        for category in query.filters.categories.iter().take(CONTENT_CATEGORIES_MAX) {
            pairs.push(("categoryId", category.clone()));
        }
        let sort = query.sort_on(&ProjectSource::Curseforge);
        pairs.push(("sort", sort.name().to_owned()));
        let path = with_query(SEARCH_PATH, &borrowed(&pairs));
        self.get_as_within(&path, access_token, CONTENT_TIMEOUT)
            .await
    }

    pub async fn content_categories(
        &self,
        access_token: &str,
        kind: &ContentKind,
    ) -> Result<Vec<ContentCategory>, ApiError> {
        let path = with_query(CATEGORIES_PATH, &[("kind", kind.name())]);
        let answer: CategoriesAnswer = self
            .get_as_within(&path, access_token, CONTENT_TIMEOUT)
            .await?;
        Ok(answer.categories)
    }
}
