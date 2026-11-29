use super::*;

/// Stands in for a content site: answers the projects and files it was given, newest file first per project and page by page, matches a hashed file by the SHA-1 of a file it was given, and notes what it was asked.
pub(crate) struct FakeContent {
    site: ProjectSource,
    pub(crate) projects: Vec<Project>,
    files: Vec<ContentFile>,
    down: bool,
    asked: Mutex<Vec<String>>,
}

impl FakeContent {
    pub(crate) fn new(site: ProjectSource) -> Self {
        Self {
            site,
            projects: Vec::new(),
            files: Vec::new(),
            down: false,
            asked: Mutex::default(),
        }
    }

    /// A site that answers nothing but a server error.
    pub(crate) fn down(mut self) -> Self {
        self.down = true;
        self
    }

    pub(crate) fn project(mut self, id: &str, slug: &str, kind: ContentKind) -> Self {
        self.projects.push(Project {
            name: format!("Project {slug}"),
            author: Some("author".into()),
            url: format!("https://site.example/{slug}"),
            ..project(self.site.clone(), id, slug, kind)
        });
        self
    }

    /// Lists the file with `file_id` next to its project for 1.21.1 and `loader`, as a CurseForge project lists its latest files.
    pub(crate) fn latest(
        mut self,
        project_id: &str,
        file_id: &str,
        loader: Option<ContentLoader>,
    ) -> Self {
        let project = self
            .projects
            .iter_mut()
            .find(|project| project.id == project_id)
            .expect("a listed project");
        project.latest_files.push(LatestFile {
            file_id: file_id.into(),
            file_name: format!("{file_id}.jar"),
            game_version: "1.21.1".into(),
            loader,
            release_type: ReleaseType::Release,
        });
        self
    }

    /// Marks the file with `file_id` as a beta.
    pub(crate) fn beta(mut self, file_id: &str) -> Self {
        let file = self
            .files
            .iter_mut()
            .find(|file| file.id == file_id)
            .expect("a listed file");
        file.release_type = ReleaseType::Beta;
        self
    }

    /// A file served by `site` at `/content/<name>`, or by nobody when `contents` is `None`.
    pub(crate) fn file(
        mut self,
        site: &Site,
        project_id: &str,
        id: &str,
        name: &str,
        contents: Option<&[u8]>,
        dependencies: &[(&str, bool)],
    ) -> Self {
        let page = format!("/content/{name}");
        if let Some(contents) = contents {
            site.page(&page, contents);
        }
        let bytes = contents.unwrap_or(b"unserved");
        self.files.push(ContentFile {
            size: bytes.len() as u64,
            sha1: Sha1::of(bytes).to_string(),
            page_url: format!("https://site.example/files/{id}"),
            download: ContentDownload {
                served_by: match contents {
                    Some(_) => PackFileSource::Curseforge,
                    None => PackFileSource::Manual,
                },
                url: contents.map(|_| site.url(&page)),
            },
            game_versions: vec!["1.21.1".into()],
            loaders: vec![ContentLoader::Neoforge],
            dependencies: dependencies_on(&self.site, dependencies),
            ..content_file(self.site.clone(), project_id, id, name)
        });
        self
    }

    pub(crate) fn asked(&self) -> Vec<String> {
        self.asked.lock().unwrap().clone()
    }

    fn note(&self, what: String) {
        self.asked.lock().unwrap().push(what);
    }
}

pub(crate) fn not_found(site: &ProjectSource) -> ContentError {
    ContentError::NotFound { site: site.clone() }
}

impl ContentSource for FakeContent {
    fn site(&self) -> ProjectSource {
        self.site.clone()
    }

    async fn search(&self, query: &ContentQuery) -> Result<ContentSearch, ContentError> {
        let categories = if query.filters.categories.is_empty() {
            String::new()
        } else {
            format!(" in {:?}", query.filters.categories)
        };
        self.note(format!(
            "search {:?} {} for {:?} {:?} page {}{categories}",
            query.text,
            query.kind.name(),
            query.target.minecraft_version,
            query.target.loader,
            query.page.page
        ));
        let projects: Vec<ProjectHit> = self
            .projects
            .iter()
            .filter(|project| project.kind == query.kind)
            .map(|project| ProjectHit {
                project: project.clone(),
                downloads: 1000,
            })
            .collect();
        let total = projects.len() as u32;
        Ok(ContentSearch {
            projects,
            pagination: Pagination {
                page: query.page.page,
                limit: query.page.limit,
                total,
                total_pages: 1,
            },
        })
    }

    async fn search_packs(
        &self,
        query: &ContentQuery,
        fit: &PackFit,
    ) -> Result<ContentSearch, ContentError> {
        self.note(format!("search packs on {} loaders", fit.loaders.len()));
        let query = ContentQuery {
            kind: ContentKind::Modpack,
            ..query.clone()
        };
        self.search(&query).await
    }

    async fn categories(&self, kind: &ContentKind) -> Result<Vec<ContentCategory>, ContentError> {
        self.note(format!("categories {}", kind.name()));
        Ok(Vec::new())
    }

    async fn projects(&self, ids: &[&str]) -> Result<Vec<Project>, ContentError> {
        self.note(format!("projects {ids:?}"));
        Ok(ids
            .iter()
            .filter_map(|id| self.projects.iter().find(|project| project.id == *id))
            .cloned()
            .collect())
    }

    async fn project_details(&self, id: &str) -> Result<ProjectDetails, ContentError> {
        let project = self.projects(&[id]).await?.pop();
        project
            .map(ProjectDetails::only)
            .ok_or_else(|| not_found(&self.site))
    }

    async fn files(
        &self,
        project_id: &str,
        _target: &ContentTarget,
        page: ContentPage,
    ) -> Result<ContentFiles, ContentError> {
        self.note(format!("files {project_id}"));
        if !self.projects.iter().any(|project| project.id == project_id) {
            return Err(not_found(&self.site));
        }
        let of_project = || {
            self.files
                .iter()
                .filter(|file| file.project_id == project_id)
        };
        let total = of_project().count() as u32;
        let files: Vec<ContentFile> = of_project()
            .skip(page.offset() as usize)
            .take(page.limit as usize)
            .cloned()
            .collect();
        Ok(ContentFiles {
            files,
            pagination: Pagination {
                page: page.page,
                limit: page.limit,
                total,
                total_pages: total.div_ceil(page.limit).max(1),
            },
        })
    }

    async fn file(&self, id: &str) -> Result<ContentFile, ContentError> {
        self.note(format!("file {id}"));
        self.files
            .iter()
            .find(|file| file.id == id)
            .cloned()
            .ok_or_else(|| not_found(&self.site))
    }

    async fn file_carrying(
        &self,
        id: &str,
        sha1: &str,
    ) -> Result<Option<ContentFile>, ContentError> {
        self.note(format!("file {id} carrying {sha1}"));
        let listed = || self.files.iter().filter(|file| file.id == id);
        if listed().next().is_none() {
            return Err(not_found(&self.site));
        }
        Ok(listed().find(|file| file.sha1 == sha1).cloned())
    }

    async fn files_by_id(&self, ids: &[&str]) -> Result<Vec<ContentFile>, ContentError> {
        self.note(format!("files by id {ids:?}"));
        if self.down {
            return Err(ContentError::Unavailable {
                site: self.site.clone(),
                status: 503,
            });
        }
        Ok(ids
            .iter()
            .filter_map(|id| self.files.iter().find(|file| file.id == *id))
            .cloned()
            .collect())
    }

    async fn changelog(
        &self,
        project_id: &str,
        file_id: &str,
    ) -> Result<Option<String>, ContentError> {
        self.note(format!("changelog {project_id} {file_id}"));
        self.files
            .iter()
            .find(|file| file.id == file_id && file.project_id == project_id)
            .map(|file| file.changelog.clone())
            .ok_or_else(|| not_found(&self.site))
    }

    async fn newest(
        &self,
        installed: &[InstalledContent],
        _target: &ContentTarget,
        _level: ReleaseLevel,
    ) -> Result<Vec<NewestFile>, ContentError> {
        self.note(format!("newest {}", installed.len()));
        if self.down {
            return Err(ContentError::Unavailable {
                site: self.site.clone(),
                status: 503,
            });
        }
        Ok(installed
            .iter()
            .filter_map(|file| {
                let newest = self
                    .files
                    .iter()
                    .find(|candidate| candidate.project_id == file.project_id)?;
                (newest.id != file.file_id).then(|| NewestFile {
                    project_id: file.project_id.clone(),
                    installed_id: file.file_id.clone(),
                    file_id: newest.id.clone(),
                    file_name: newest.file_name.clone(),
                    version: None,
                })
            })
            .collect())
    }

    async fn identify(&self, files: &[HashedFile]) -> Result<Vec<IdentifiedFile>, ContentError> {
        self.note(format!("identify {}", files.len()));
        if self.down {
            return Err(ContentError::Unavailable {
                site: self.site.clone(),
                status: 503,
            });
        }
        Ok(files
            .iter()
            .filter_map(|hashed| {
                let file = self.files.iter().find(|file| file.sha1 == hashed.sha1)?;
                let project = self
                    .projects
                    .iter()
                    .find(|project| project.id == file.project_id)?;
                Some(IdentifiedFile {
                    sha1: hashed.sha1.clone(),
                    project: project.clone(),
                    file: file.clone(),
                    version: Some(format!("v-{}", file.id)),
                })
            })
            .collect())
    }
}

pub(crate) fn jar(mod_id: &str) -> Vec<u8> {
    let toml = format!(
        "modLoader = \"javafml\"\nloaderVersion = \"[4,)\"\n[[mods]]\nmodId = \"{mod_id}\"\nversion = \"1.0\"\n"
    );
    archive_of(&[("META-INF/neoforge.mods.toml", toml.as_bytes())])
}

pub(crate) fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

pub(crate) async fn added_record(instance: &Path) -> Added {
    content::added(instance).await.unwrap()
}

pub(crate) async fn paths_and_origins(installer: &Installer) -> Vec<(String, bool, String)> {
    let (record, added) = installer.manage().record_and_added().await.unwrap();
    let entries = installer
        .manage()
        .entries(record.as_ref(), &added)
        .await
        .unwrap();
    entries
        .iter()
        .map(|entry| {
            let origin = match &entry.origin {
                ContentOrigin::Pack { replaced_by, .. } => match replaced_by {
                    Some(id) => format!("pack replaced by {id}"),
                    None => "pack".to_owned(),
                },
                ContentOrigin::Added { .. } => "added".to_owned(),
                ContentOrigin::ByHand => "by hand".to_owned(),
            };
            (entry.path.clone(), entry.enabled, origin)
        })
        .collect()
}

pub(crate) struct Search {
    pub(crate) installer: Installer,
    pub(crate) modrinth: FakeContent,
    pub(crate) _site: Site,
    pub(crate) _root: launcher_testing::Scratch,
}

pub(crate) async fn mods_to_search(test: &str) -> Search {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer(test).await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("sodium", "sodium", ContentKind::Mod)
        .project("create-m", "create", ContentKind::Mod)
        .project("lithium", "lithium", ContentKind::Mod)
        .project("nofile", "nofile", ContentKind::Mod)
        .project("textures", "textures", ContentKind::Resourcepack)
        .project("prickle", "prickle", ContentKind::Mod)
        .project("iris", "iris", ContentKind::Mod)
        .file(
            &site,
            "sodium",
            "sodium-v2",
            "sodium-2.jar",
            Some(&jar("sodium")),
            &[("lithium", true), ("prickle", true), ("iris", false)],
        )
        .file(
            &site,
            "prickle",
            "prickle-v1",
            "prickle.jar",
            Some(&jar("prickle")),
            &[],
        )
        .file(
            &site,
            "iris",
            "iris-v1",
            "iris.jar",
            Some(&jar("iris")),
            &[],
        )
        .file(
            &site,
            "sodium",
            "sodium-v1",
            "sodium-1.jar",
            Some(&jar("sodium")),
            &[],
        )
        .file(
            &site,
            "lithium",
            "lithium-v1",
            "lithium.jar",
            Some(&jar("lithium")),
            &[],
        )
        .beta("prickle-v1");
    installer
        .adding()
        .content_install(&modrinth, "lithium-v1", None, &[])
        .await
        .unwrap();
    Search {
        installer,
        modrinth,
        _site: site,
        _root: root,
    }
}

pub(crate) struct Adding {
    pub(crate) installer: Installer,
    pub(crate) modrinth: FakeContent,
    pub(crate) instance: PathBuf,
    pub(crate) _site: Site,
    pub(crate) _root: launcher_testing::Scratch,
}

pub(crate) async fn mods_to_add(test: &str) -> Adding {
    let InstallerSetup {
        installer,
        site,
        root,
        ..
    } = installer(test).await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("sodium", "sodium", ContentKind::Mod)
        .project("lithium", "lithium", ContentKind::Mod)
        .project("iris", "iris", ContentKind::Mod)
        .project("create-m", "create", ContentKind::Mod)
        .project("blocked", "blocked", ContentKind::Mod)
        .project("unfit", "unfit", ContentKind::Mod)
        .project("twin", "twin", ContentKind::Mod)
        .project(
            "pack-kind",
            "a-modpack",
            ContentKind::Other("modpack".into()),
        )
        .file(
            &site,
            "sodium",
            "sodium-v1",
            "sodium.jar",
            Some(&jar("sodium")),
            &[
                ("lithium", true),
                ("iris", false),
                ("create-m", true),
                ("blocked", true),
                ("unfit", true),
                ("nowhere", true),
            ],
        )
        .file(
            &site,
            "lithium",
            "lithium-v1",
            "lithium.jar",
            Some(&jar("lithium")),
            &[("iris", true)],
        )
        .file(
            &site,
            "iris",
            "iris-v1",
            "iris.jar",
            Some(&jar("iris")),
            &[],
        )
        .file(&site, "blocked", "blocked-v1", "blocked.jar", None, &[])
        .file(
            &site,
            "twin",
            "twin-v1",
            "twin.jar",
            Some(&jar("lithium")),
            &[],
        )
        .file(
            &site,
            "pack-kind",
            "pack-v1",
            "pack.mrpack",
            Some(b"zip"),
            &[],
        );
    Adding {
        installer,
        modrinth,
        instance,
        _site: site,
        _root: root,
    }
}

pub(crate) async fn sodium_with_lithium(
    installer: &Installer,
    modrinth: &FakeContent,
) -> crate::ContentInstalled {
    installer
        .adding()
        .content_install(modrinth, "sodium-v1", None, &["lithium".to_owned()])
        .await
        .unwrap()
}
