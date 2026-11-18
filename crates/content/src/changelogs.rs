use std::{
    collections::HashMap,
    sync::{Mutex, MutexGuard, PoisonError},
};

use launcher_api::ProjectSource;

use crate::{ContentError, ContentSource};

type Key = (ProjectSource, String, String);

/// The changelogs read this run. A published file's changelog does not change, so each is asked for once and kept until the launcher closes.
#[derive(Default)]
pub struct Changelogs {
    known: Mutex<HashMap<Key, Option<String>>>,
}

impl Changelogs {
    pub fn new() -> Self {
        Self::default()
    }

    /// The changelog of `file_id`, asked of `site` only when it was not read before. A failure is not kept.
    pub async fn get(
        &self,
        site: &impl ContentSource,
        project_id: &str,
        file_id: &str,
    ) -> Result<Option<String>, ContentError> {
        let key = (site.site(), project_id.to_owned(), file_id.to_owned());
        if let Some(known) = self.known().get(&key) {
            return Ok(known.clone());
        }
        let changelog = site.changelog(project_id, file_id).await?;
        self.known().insert(key, changelog.clone());
        Ok(changelog)
    }

    fn known(&self) -> MutexGuard<'_, HashMap<Key, Option<String>>> {
        self.known.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{testing::Site, Modrinth};

    const VERSION: &str = r#"{"game_versions":["1.21.1"],"loaders":["neoforge"],"id":"uMOpc5uV","project_id":"AANobbMI","name":"Sodium 0.8.13","version_number":"0.8.13","changelog":"Fixes.","date_published":"2026-08-28T20:55:02.593669Z","downloads":1,"version_type":"release","files":[],"dependencies":[]}"#;

    #[tokio::test]
    async fn a_changelog_is_asked_for_once() {
        let site = Site::open().await;
        site.page("/version/uMOpc5uV", VERSION);
        let modrinth = Modrinth::at(&site.url("")).unwrap();
        let changelogs = Changelogs::new();

        let first = changelogs.get(&modrinth, "AANobbMI", "uMOpc5uV").await;
        let again = changelogs.get(&modrinth, "AANobbMI", "uMOpc5uV").await;

        assert_eq!(first.unwrap().as_deref(), Some("Fixes."));
        assert_eq!(again.unwrap().as_deref(), Some("Fixes."));
        assert_eq!(site.requests().len(), 1);
    }

    #[tokio::test]
    async fn a_failure_is_asked_again() {
        let site = Site::open().await;
        site.once("/version/uMOpc5uV", 404, "", "");
        site.page("/version/uMOpc5uV", VERSION);
        let modrinth = Modrinth::at(&site.url("")).unwrap();
        let changelogs = Changelogs::new();

        let failed = changelogs.get(&modrinth, "AANobbMI", "uMOpc5uV").await;
        let again = changelogs.get(&modrinth, "AANobbMI", "uMOpc5uV").await;

        assert!(failed.is_err());
        assert_eq!(again.unwrap().as_deref(), Some("Fixes."));
        assert_eq!(site.requests().len(), 2);
    }
}
