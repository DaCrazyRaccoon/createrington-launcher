use launcher_api::{Project, ProjectSource};

/// What the records and the cache know a project by: its site, and its ID there.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct ProjectKey {
    pub source: ProjectSource,
    pub id: String,
}

impl ProjectKey {
    pub(crate) fn of(project: &Project) -> Self {
        Self {
            source: project.source.clone(),
            id: project.id.clone(),
        }
    }

    /// The CurseForge project with this ID, as a pack's manifest numbers it.
    pub(crate) fn curseforge(id: u64) -> Self {
        Self {
            source: ProjectSource::Curseforge,
            id: id.to_string(),
        }
    }
}
