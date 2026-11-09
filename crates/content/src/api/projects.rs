use std::{
    collections::HashMap,
    sync::PoisonError,
    time::{Duration, Instant},
};

use launcher_api::Project;

use super::{
    raw::{project_of, Data, ModIds, RawProject},
    CurseforgeApi, BATCH,
};
use crate::error::ContentError;

/// A project is kept this long, so the files, the changelog and the identity of its files do not ask for it again.
const PROJECT_FRESH_FOR: Duration = Duration::from_secs(60 * 60);
/// A project CurseForge does not know, or that is no content, is kept this long.
const UNKNOWN_FRESH_FOR: Duration = Duration::from_secs(5 * 60);
/// Past this many remembered projects, the stale ones are let go.
const REMEMBERED_AT_MOST: usize = 2000;

pub(super) struct Remembered {
    project: Option<Project>,
    at: Instant,
}

impl Remembered {
    fn fresh(&self) -> bool {
        let keep = if self.project.is_some() {
            PROJECT_FRESH_FOR
        } else {
            UNKNOWN_FRESH_FOR
        };
        self.at.elapsed() < keep
    }
}

impl CurseforgeApi {
    pub(super) fn remember(&self, id: u64, project: Option<Project>) {
        let mut projects = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
        if projects.len() >= REMEMBERED_AT_MOST {
            projects.retain(|_, remembered| remembered.fresh());
        }
        projects.insert(
            id,
            Remembered {
                project,
                at: Instant::now(),
            },
        );
    }

    /// The projects with these IDs that are content, from memory while fresh, else asked for in batches. Every answer is remembered, a missing one as unknown.
    pub(super) async fn projects_by_id(
        &self,
        ids: &[u64],
    ) -> Result<HashMap<u64, Project>, ContentError> {
        let mut found = HashMap::new();
        let mut missing = Vec::new();
        {
            let projects = self.projects.lock().unwrap_or_else(PoisonError::into_inner);
            for id in ids {
                match projects.get(id) {
                    Some(remembered) if remembered.fresh() => {
                        if let Some(project) = &remembered.project {
                            found.insert(*id, project.clone());
                        }
                    }
                    _ => {
                        if !missing.contains(id) {
                            missing.push(*id);
                        }
                    }
                }
            }
        }
        for batch in missing.chunks(BATCH) {
            let answer: Option<Data<Vec<RawProject>>> =
                self.post("/mods", &ModIds { mod_ids: batch }).await?;
            let mut answered: HashMap<u64, Project> = answer
                .map(|answer| answer.data)
                .unwrap_or_default()
                .iter()
                .filter_map(|raw| Some((raw.id, project_of(raw, None)?)))
                .collect();
            for id in batch {
                let project = answered.remove(id);
                self.remember(*id, project.clone());
                if let Some(project) = project {
                    found.insert(*id, project);
                }
            }
        }
        Ok(found)
    }

    pub(super) async fn project(&self, id: u64) -> Result<Option<Project>, ContentError> {
        Ok(self.projects_by_id(&[id]).await?.remove(&id))
    }
}
