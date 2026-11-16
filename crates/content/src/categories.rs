use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use launcher_api::{ContentCategory, ContentKind, ProjectSource};

use crate::{ContentError, ContentSource};

type Key = (ProjectSource, ContentKind);

/// The category lists read this run. A site changes its categories rarely, so each list is asked for once and kept until the launcher closes.
#[derive(Default)]
pub struct Categories {
    known: Mutex<HashMap<Key, Vec<ContentCategory>>>,
}

impl Categories {
    pub fn new() -> Self {
        Self::default()
    }

    /// The categories of `kind` on `site`, asked of the site only when they were not read before. Each one right under its kind comes by name, followed by the ones under it by name; one whose parent is not listed counts as right under its kind. A failure is not kept.
    pub async fn get(
        &self,
        site: &impl ContentSource,
        kind: &ContentKind,
    ) -> Result<Vec<ContentCategory>, ContentError> {
        let key = (site.site(), kind.clone());
        if let Some(known) = self.known().get(&key) {
            return Ok(known.clone());
        }
        let categories = in_tree_order(site.categories(kind).await?);
        self.known().insert(key, categories.clone());
        Ok(categories)
    }

    fn known(&self) -> MutexGuard<'_, HashMap<Key, Vec<ContentCategory>>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn in_tree_order(categories: Vec<ContentCategory>) -> Vec<ContentCategory> {
    let ids: Vec<String> = categories
        .iter()
        .map(|category| category.id.clone())
        .collect();
    let (mut top, mut nested): (Vec<_>, Vec<_>) = categories.into_iter().partition(|category| {
        category
            .parent_id
            .as_ref()
            .is_none_or(|parent| !ids.contains(parent))
    });
    for category in &mut top {
        category.parent_id = None;
    }
    top.sort_by_cached_key(|category| category.name.to_lowercase());
    nested.sort_by_cached_key(|category| category.name.to_lowercase());
    let mut ordered = Vec::with_capacity(top.len() + nested.len());
    for parent in top {
        let id = parent.id.clone();
        ordered.push(parent);
        place_children(&id, &nested, &mut ordered);
    }
    ordered
}

fn place_children(parent: &str, nested: &[ContentCategory], ordered: &mut Vec<ContentCategory>) {
    for child in nested
        .iter()
        .filter(|child| child.parent_id.as_deref() == Some(parent))
    {
        if ordered.iter().any(|placed| placed.id == child.id) {
            continue;
        }
        ordered.push(child.clone());
        place_children(&child.id, nested, ordered);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{testing::Site, Modrinth};

    fn category(id: &str, name: &str, parent: Option<&str>) -> ContentCategory {
        ContentCategory {
            id: id.into(),
            name: name.into(),
            parent_id: parent.map(Into::into),
        }
    }

    #[test]
    fn parents_come_by_name_each_followed_by_its_children() {
        let ordered = in_tree_order(vec![
            category("3", "World Gen", None),
            category("31", "Structures", Some("3")),
            category("1", "technology", None),
            category("12", "Energy", Some("1")),
            category("11", "Automation", Some("1")),
            category("30", "Biomes", Some("3")),
            category("301", "Oceans", Some("30")),
            category("9", "Orphan", Some("404")),
            category("2", "Adventure", None),
        ]);

        let names: Vec<(&str, bool)> = ordered
            .iter()
            .map(|found| (found.name.as_str(), found.parent_id.is_some()))
            .collect();
        assert_eq!(
            names,
            [
                ("Adventure", false),
                ("Orphan", false),
                ("technology", false),
                ("Automation", true),
                ("Energy", true),
                ("World Gen", false),
                ("Biomes", true),
                ("Oceans", true),
                ("Structures", true),
            ]
        );
    }

    const TAGS: &str = r#"[{"icon":"<svg></svg>","name":"worldgen","project_type":"mod","header":"categories"},{"icon":"","name":"adventure","project_type":"mod","header":"categories"}]"#;

    #[tokio::test]
    async fn a_list_is_asked_for_once_per_kind() {
        let site = Site::open().await;
        site.page("/tag/category", TAGS);
        let modrinth = Modrinth::at(&site.url("")).unwrap();
        let categories = Categories::new();

        let first = categories.get(&modrinth, &ContentKind::Mod).await.unwrap();
        let again = categories.get(&modrinth, &ContentKind::Mod).await.unwrap();
        categories
            .get(&modrinth, &ContentKind::Shader)
            .await
            .unwrap();

        assert_eq!(first, again);
        assert_eq!(first[0].name, "Adventure");
        assert_eq!(site.requests().len(), 2);
    }

    #[tokio::test]
    async fn a_failure_is_asked_again() {
        let site = Site::open().await;
        site.once("/tag/category", 404, "", "");
        site.page("/tag/category", TAGS);
        let modrinth = Modrinth::at(&site.url("")).unwrap();
        let categories = Categories::new();

        assert!(categories.get(&modrinth, &ContentKind::Mod).await.is_err());
        assert_eq!(
            categories
                .get(&modrinth, &ContentKind::Mod)
                .await
                .unwrap()
                .len(),
            2
        );
    }
}
