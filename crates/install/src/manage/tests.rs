use std::{path::Path, sync::Mutex};

use launcher_api::{
    ContentCategory, ContentDependency, ContentDownload, ContentFiles, ContentQuery, ContentSearch,
    LatestFile, PackFileSource, Pagination, ReleaseType,
};
use launcher_content::{ContentError, HashedFile, IdentifiedFile, PackFit, ProjectDetails};

use super::*;
use crate::{
    adding::{DependencyState, Placement},
    content::{AddedSource, ContentItem, Identified, CONTENT_STAGING_DIR},
    hash::Sha1,
    history::DownloadAction,
    identify::UNKNOWN_FOR_SECS,
    installer::tests::{custom_installer, installer, pack, pack_file_installer, pack_of},
    pack::tests::{Listed, MODS},
    testing::{archive_of, Site},
};

/// Stands in for a content site: answers the projects and files it was given, newest file first per project, matches a hashed file by the SHA-1 of a file it was given, and notes what it was asked.
pub(crate) struct FakeContent {
    site: ProjectSource,
    projects: Vec<Project>,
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
            source: self.site.clone(),
            id: id.into(),
            slug: slug.into(),
            kind,
            name: format!("Project {slug}"),
            summary: None,
            author: Some("author".into()),
            icon_url: None,
            url: format!("https://site.example/{slug}"),
            latest_files: Vec::new(),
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
            source: self.site.clone(),
            project_id: project_id.into(),
            id: id.into(),
            file_name: name.into(),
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
            display_name: name.into(),
            version: None,
            release_type: ReleaseType::Release,
            published_at: None,
            game_versions: vec!["1.21.1".into()],
            loaders: vec![ContentLoader::Neoforge],
            dependencies: dependencies
                .iter()
                .map(|(project_id, required)| ContentDependency {
                    source: self.site.clone(),
                    project_id: (*project_id).into(),
                    required: *required,
                })
                .collect(),
            downloads: None,
            changelog: None,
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

fn not_found(site: &ProjectSource) -> ContentError {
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
        let files: Vec<ContentFile> = self
            .files
            .iter()
            .filter(|file| file.project_id == project_id)
            .take(page.limit as usize)
            .cloned()
            .collect();
        let total = files.len() as u32;
        Ok(ContentFiles {
            files,
            pagination: Pagination {
                page: 0,
                limit: page.limit,
                total,
                total_pages: 1,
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

#[tokio::test]
async fn fabric_and_quilt_instances_ask_for_mods_of_their_loader() {
    for (test, loader, asked) in [
        (
            "manage-custom-fabric",
            "fabric-0.16.5",
            ContentLoader::Fabric,
        ),
        ("manage-custom-quilt", "quilt-0.29.2", ContentLoader::Quilt),
    ] {
        let (installer, site, _root, _) = custom_installer(test, "1.21.1", Some(loader)).await;
        let modrinth = FakeContent::new(ProjectSource::Modrinth)
            .project("sodium", "sodium", ContentKind::Mod)
            .file(
                &site,
                "sodium",
                "sodium-v1",
                "sodium.jar",
                Some(b"sodium"),
                &[],
            );
        let page = ContentPage { page: 0, limit: 20 };

        let mods = installer
            .manage()
            .content_search(
                &modrinth,
                ContentKind::Mod,
                "",
                ContentFilters::default(),
                page,
            )
            .await
            .unwrap();

        assert_eq!(
            mods.target,
            ContentTarget {
                minecraft_version: Some("1.21.1".into()),
                loader: Some(asked),
            }
        );
    }
}

#[tokio::test]
async fn a_custom_instance_takes_content_for_its_minecraft_version_without_a_pack() {
    let (installer, site, _root, _) = custom_installer("manage-custom", "1.21.1", None).await;
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("sodium", "sodium", ContentKind::Mod)
        .project("faithful", "faithful", ContentKind::Resourcepack)
        .file(
            &site,
            "sodium",
            "sodium-v1",
            "sodium.jar",
            Some(b"sodium"),
            &[],
        )
        .file(
            &site,
            "faithful",
            "faithful-v1",
            "faithful.zip",
            Some(b"faithful"),
            &[],
        );
    let page = ContentPage { page: 0, limit: 20 };

    let mods = installer
        .manage()
        .content_search(
            &modrinth,
            ContentKind::Mod,
            "",
            ContentFilters::default(),
            page,
        )
        .await;
    assert!(
        matches!(mods, Err(InstallError::NoLoader)),
        "plain Minecraft loads no mods"
    );
    assert!(matches!(
        installer
            .adding()
            .content_plan_newest(&modrinth, "sodium", ReleaseLevel::Release)
            .await,
        Err(InstallError::NoLoader)
    ));
    assert!(matches!(
        installer
            .adding()
            .content_plan(&modrinth, "sodium-v1")
            .await,
        Err(InstallError::NoLoader)
    ));
    assert!(modrinth
        .asked()
        .iter()
        .all(|asked| !asked.starts_with("search")));

    let packs = installer
        .manage()
        .content_search(
            &modrinth,
            ContentKind::Resourcepack,
            "",
            ContentFilters::default(),
            page,
        )
        .await
        .unwrap();
    assert_eq!(packs.projects.len(), 1);
    assert_eq!(
        packs.target,
        ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: None,
        }
    );
    assert_eq!(packs.projects[0].installed, None);

    installer
        .adding()
        .content_install(&modrinth, "faithful-v1", &[])
        .await
        .unwrap();
    let versions = installer
        .manage()
        .content_versions(&modrinth, "faithful", page)
        .await
        .unwrap();
    assert_eq!(versions.installed.as_deref(), Some("faithful-v1"));
    assert_eq!(versions.target.minecraft_version.as_deref(), Some("1.21.1"));
    let updates = installer
        .manage()
        .content_updates(&modrinth, false, ReleaseLevel::Release)
        .await
        .unwrap();
    assert!(updates.updates.is_empty());
    assert!(installer.record().await.unwrap().is_none());
}

#[tokio::test]
async fn the_versions_of_a_project_fit_the_modpack_and_name_the_file_the_instance_holds() {
    let (installer, site, _root, _) = installer("manage-versions").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .project("2020", "textures", ContentKind::Resourcepack)
        .file(
            &site,
            "1011",
            "7000",
            "create-7.jar",
            Some(b"create seven"),
            &[],
        )
        .file(&site, "1011", "11", "create.jar", Some(b"create mod"), &[])
        .file(&site, "2020", "500", "textures.zip", Some(b"zip"), &[]);
    let page = ContentPage { page: 0, limit: 20 };

    let versions = installer
        .manage()
        .content_versions(&curseforge, "1011", page)
        .await
        .unwrap();

    let ids: Vec<&str> = versions.files.iter().map(|file| file.id.as_str()).collect();
    assert_eq!(ids, ["7000", "11"]);
    assert_eq!(versions.installed.as_deref(), Some("11"));
    assert_eq!(
        versions.target,
        ContentTarget {
            minecraft_version: Some("1.21.1".into()),
            loader: Some(ContentLoader::Neoforge),
        }
    );
    assert_eq!(versions.pagination.total, 2);

    let textures = installer
        .manage()
        .content_versions(&curseforge, "2020", page)
        .await
        .unwrap();
    assert_eq!(textures.installed, None);
    assert_eq!(
        textures.target.loader, None,
        "a resource pack has no loader"
    );

    let missing = installer
        .manage()
        .content_versions(&curseforge, "9", page)
        .await
        .unwrap_err();
    assert!(matches!(missing, InstallError::ContentNotFound(_)));

    installer
        .adding()
        .content_install(&curseforge, "7000", &[])
        .await
        .unwrap();
    let versions = installer
        .manage()
        .content_versions(&curseforge, "1011", page)
        .await
        .unwrap();
    assert_eq!(
        versions.installed.as_deref(),
        Some("7000"),
        "the file in the pack's place counts as the installed one"
    );

    let details = installer
        .manage()
        .content_details(&curseforge, "1011")
        .await
        .unwrap();
    assert_eq!(details.project.name, "Project create");
    let cached = installer
        .shared
        .cache
        .lookup(vec![(ProjectSource::Curseforge, "1011".into())])
        .await
        .unwrap();
    assert_eq!(cached[0].project.name, "Project create");
}

fn jar(mod_id: &str) -> Vec<u8> {
    let toml = format!(
        "modLoader = \"javafml\"\nloaderVersion = \"[4,)\"\n[[mods]]\nmodId = \"{mod_id}\"\nversion = \"1.0\"\n"
    );
    archive_of(&[("META-INF/neoforge.mods.toml", toml.as_bytes())])
}

fn names(folder: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(folder)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

async fn added_record(instance: &Path) -> Added {
    content::added(instance).await.unwrap()
}

async fn paths_and_origins(installer: &Installer) -> Vec<(String, bool, String)> {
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

#[tokio::test]
async fn a_switched_pack_file_keeps_its_state_through_the_check_and_an_update_and_repair_resets_it()
{
    let (installer, site, root, _) = installer("manage-switch").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");

    installer
        .manage()
        .content_switch("mods/create.jar", false)
        .await
        .unwrap();
    installer
        .manage()
        .content_switch("mods/optional.jar.disabled", true)
        .await
        .unwrap();

    assert_eq!(names(&mods), ["create.jar.disabled", "optional.jar"]);
    let added = added_record(&instance).await;
    assert_eq!(added.choices.len(), 2);
    let create = (ProjectSource::Curseforge, "1011".to_owned());
    assert_eq!(
        added.choice_for(Some(&create), 11).unwrap().enabled,
        Some(false)
    );
    let missing = installer
        .manage()
        .content_switch("mods/gone.jar", true)
        .await;
    assert!(matches!(missing, Err(InstallError::ContentMissing)));
    let outside = installer
        .manage()
        .content_switch("config/x.toml", false)
        .await;
    assert!(matches!(outside, Err(InstallError::ContentMissing)));
    installer
        .manage()
        .content_switch("mods/create.jar.disabled", false)
        .await
        .unwrap();
    assert_eq!(names(&mods), ["create.jar.disabled", "optional.jar"]);

    installer.modpack().install(&source).await.unwrap();
    assert_eq!(names(&mods), ["create.jar.disabled", "optional.jar"]);
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert!(record
        .files
        .iter()
        .any(|file| file.file_id == Some(11) && file.file.path == "mods/create.jar.disabled"));
    assert!(record
        .files
        .iter()
        .any(|file| file.file_id == Some(12) && file.file.path == "mods/optional.jar"));

    let newer = [
        Listed::new(21, "create-2.jar", b"create mod two"),
        MODS[1],
        MODS[2],
        MODS[3],
    ];
    let mut newer = pack_of(&site, &newer, "1.3.4");
    for file in &mut newer.files {
        if file.file_id == 21 {
            file.project_id = 1011;
            if let Some(project) = &mut file.project {
                project.id = "1011".into();
            }
        }
    }
    installer.modpack().install(&newer).await.unwrap();
    assert_eq!(names(&mods), ["create-2.jar.disabled", "optional.jar"]);
    assert_eq!(added_record(&instance).await.choices.len(), 2);

    installer.modpack().repair(&newer).await.unwrap();
    assert_eq!(names(&mods), ["create-2.jar", "optional.jar.disabled"]);
    assert_eq!(added_record(&instance).await, Added::default());
    assert!(!instance.join("added.json").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_deleted_pack_file_stays_deleted_through_the_check_and_an_update_and_repair_brings_it_back(
) {
    let (installer, site, root, _) = installer("manage-remove-pack").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1099", "addon", ContentKind::Mod)
        .file(&site, "1099", "9000", "addon.jar", Some(&jar("addon")), &[]);
    installer
        .adding()
        .content_install(&curseforge, "9000", &[])
        .await
        .unwrap();

    installer
        .manage()
        .content_remove(&[
            "mods/create.jar".to_owned(),
            "shaderpacks/shader.zip".to_owned(),
        ])
        .await
        .unwrap();
    assert_eq!(names(&mods), ["addon.jar", "optional.jar.disabled"]);
    assert!(!instance.join("shaderpacks/shader.zip").exists());
    let added = added_record(&instance).await;
    let create = (ProjectSource::Curseforge, "1011".to_owned());
    assert_eq!(added.choices.len(), 2);
    assert!(added.choice_for(Some(&create), 11).unwrap().removed);
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert!(record
        .files
        .iter()
        .all(|file| file.file_id != Some(11) && file.file_id != Some(14)));
    assert!(record.intact(&instance).await);
    let listed = paths_and_origins(&installer).await;
    assert!(listed
        .iter()
        .all(|(path, _, _)| path != "mods/create.jar" && path != "shaderpacks/shader.zip"));

    std::fs::remove_file(instance.join("resourcepacks/faithful.zip")).unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert!(instance.join("resourcepacks/faithful.zip").exists());
    assert_eq!(names(&mods), ["addon.jar", "optional.jar.disabled"]);
    assert!(!instance.join("shaderpacks/shader.zip").exists());

    let newer = [
        Listed::new(21, "create-2.jar", b"create mod two"),
        MODS[1],
        MODS[2],
        MODS[3],
    ];
    let mut newer = pack_of(&site, &newer, "1.3.4");
    for file in &mut newer.files {
        if file.file_id == 21 {
            file.project_id = 1011;
            if let Some(project) = &mut file.project {
                project.id = "1011".into();
            }
        }
    }
    installer.modpack().install(&newer).await.unwrap();
    assert_eq!(names(&mods), ["addon.jar", "optional.jar.disabled"]);
    assert!(!instance.join("shaderpacks/shader.zip").exists());
    assert_eq!(added_record(&instance).await.choices.len(), 2);

    installer.modpack().repair(&newer).await.unwrap();
    assert_eq!(
        names(&mods),
        ["addon.jar", "create-2.jar", "optional.jar.disabled"]
    );
    assert!(instance.join("shaderpacks/shader.zip").exists());
    let added = added_record(&instance).await;
    assert!(added.choices.is_empty());
    assert_eq!(added.files.len(), 1);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn the_jars_that_cannot_run_without_a_jar_are_named_before_it_is_deleted() {
    let (installer, site, root, _) = installer("manage-remove-needed").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let mods = root.join("instances/dev/mods");
    let requiring_create = |mod_id: &str| {
        let toml = format!(
            "modLoader = \"javafml\"\nloaderVersion = \"[4,)\"\n[[mods]]\nmodId = \"{mod_id}\"\n[[dependencies.{mod_id}]]\nmodId = \"create\"\ntype = \"required\"\n"
        );
        archive_of(&[("META-INF/neoforge.mods.toml", toml.as_bytes())])
    };
    std::fs::write(mods.join("create.jar"), jar("create")).unwrap();
    std::fs::write(mods.join("gears.jar"), requiring_create("gears")).unwrap();
    std::fs::write(mods.join("spare.jar.disabled"), requiring_create("spare")).unwrap();
    std::fs::write(mods.join("alone.jar"), jar("alone")).unwrap();

    let of_pack = installer
        .manage()
        .content_remove_plan("mods/create.jar")
        .await
        .unwrap();
    assert_eq!(
        of_pack.needed_by,
        ["mods/gears.jar"],
        "a jar that is switched off needs nothing"
    );
    assert!(of_pack.only_needed.is_empty());
    for path in ["mods/gears.jar", "mods/alone.jar", "shaderpacks/shader.zip"] {
        assert_eq!(
            installer.manage().content_remove_plan(path).await.unwrap(),
            RemovePlan::default()
        );
    }

    installer
        .manage()
        .content_switch("mods/create.jar", false)
        .await
        .unwrap();
    assert_eq!(
        installer
            .manage()
            .content_remove_plan("mods/create.jar.disabled")
            .await
            .unwrap(),
        RemovePlan::default(),
        "nothing runs with a jar that is switched off, so deleting it takes nothing away"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn deleting_one_of_two_pack_files_of_a_project_leaves_the_other() {
    let (installer, site, root, _) = installer("manage-remove-twin").await;
    let listed = [
        MODS[0],
        Listed::new(15, "create-extras.jar", b"create extras"),
        MODS[2],
        MODS[3],
    ];
    let mut source = pack_of(&site, &listed, "1.3.3");
    for file in &mut source.files {
        if file.file_id == 15 {
            file.project_id = 1011;
            if let Some(project) = &mut file.project {
                project.id = "1011".into();
            }
        }
    }
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    assert_eq!(names(&mods), ["create-extras.jar", "create.jar"]);

    installer
        .manage()
        .content_remove(&["mods/create.jar".to_owned()])
        .await
        .unwrap();
    let added = added_record(&instance).await;
    assert_eq!(added.choices.len(), 1);
    assert_eq!(added.choices[0].of, content::ChoiceOf::File { file_id: 11 });
    assert!(added.choices[0].removed);

    std::fs::remove_file(instance.join("resourcepacks/faithful.zip")).unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert!(instance.join("resourcepacks/faithful.zip").exists());
    assert_eq!(names(&mods), ["create-extras.jar"]);
    let record = pack::record(&instance).await.unwrap().unwrap();
    assert!(record.files.iter().any(|file| file.file_id == Some(15)));
    assert!(record.files.iter().all(|file| file.file_id != Some(11)));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_switch_finds_its_file_by_the_name_from_before_an_earlier_switch() {
    let (installer, site, root, _) = installer("manage-switch-twice").await;
    installer.modpack().install(&pack(&site)).await.unwrap();
    let mods = root.join("instances/dev/mods");

    installer
        .manage()
        .content_switch("mods/create.jar", false)
        .await
        .unwrap();
    assert_eq!(
        names(&mods),
        ["create.jar.disabled", "optional.jar.disabled"]
    );
    installer
        .manage()
        .content_switch("mods/create.jar", true)
        .await
        .unwrap();
    assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);
    installer
        .manage()
        .content_switch("mods/optional.jar", true)
        .await
        .unwrap();
    assert_eq!(names(&mods), ["create.jar", "optional.jar"]);
    installer
        .manage()
        .content_switch("mods/optional.jar.disabled", false)
        .await
        .unwrap();
    assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);

    let missing = installer
        .manage()
        .content_switch("mods/gone.jar", true)
        .await;
    assert!(matches!(missing, Err(InstallError::ContentMissing)));
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_search_marks_what_the_instance_holds_and_a_project_plans_its_newest_fitting_file() {
    let (installer, site, _root, _) = installer("manage-search").await;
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
        .content_install(&modrinth, "lithium-v1", &[])
        .await
        .unwrap();

    let page = ContentPage { page: 0, limit: 20 };
    let mods = installer
        .manage()
        .content_search(
            &modrinth,
            ContentKind::Mod,
            "",
            ContentFilters::default(),
            page,
        )
        .await
        .unwrap();

    let marks: Vec<(String, Option<(String, bool)>)> = mods
        .projects
        .iter()
        .map(|hit| {
            (
                hit.hit.project.id.clone(),
                hit.installed
                    .as_ref()
                    .map(|installed| (installed.path.clone(), installed.custom)),
            )
        })
        .collect();
    assert_eq!(
        marks,
        [
            ("sodium".to_owned(), None),
            (
                "create-m".to_owned(),
                Some(("mods/create.jar".to_owned(), false))
            ),
            (
                "lithium".to_owned(),
                Some(("mods/lithium.jar".to_owned(), true))
            ),
            ("nofile".to_owned(), None),
            ("prickle".to_owned(), None),
            ("iris".to_owned(), None),
        ]
    );
    assert_eq!(mods.pagination.total, 6);
    assert_eq!(
        installer
            .manage()
            .content_count(&modrinth, ContentKind::Mod, "", ContentFilters::default())
            .await
            .unwrap(),
        6
    );
    assert_eq!(mods.target.minecraft_version.as_deref(), Some("1.21.1"));
    assert_eq!(mods.target.loader, Some(ContentLoader::Neoforge));

    let packs = installer
        .manage()
        .content_search(
            &modrinth,
            ContentKind::Resourcepack,
            "faith",
            ContentFilters {
                categories: vec!["vanilla-like".into()],
                ..ContentFilters::default()
            },
            page,
        )
        .await
        .unwrap();
    assert_eq!(packs.projects.len(), 1);
    assert_eq!(packs.target.loader, None, "only a mod needs the loader");
    assert_eq!(
        modrinth.asked().last().unwrap(),
        "search \"faith\" resourcepack for Some(\"1.21.1\") None page 0 in [\"vanilla-like\"]"
    );

    let plan = installer
        .adding()
        .content_plan_newest(&modrinth, "sodium", ReleaseLevel::Release)
        .await
        .unwrap();
    assert_eq!(plan.file.id, "sodium-v2", "the newest file is planned");
    assert_eq!(plan.project.id, "sodium");
    let betas_only = installer
        .adding()
        .content_plan_newest(&modrinth, "prickle", ReleaseLevel::Release)
        .await
        .unwrap();
    assert_eq!(
        betas_only.file.id, "prickle-v1",
        "a project without a file at the level still installs its newest"
    );
    let unfit = installer
        .adding()
        .content_plan_newest(&modrinth, "nofile", ReleaseLevel::Release)
        .await;
    assert!(matches!(unfit, Err(InstallError::ContentUnfit(name)) if name == "Project nofile"));
    let missing = installer
        .adding()
        .content_plan_newest(&modrinth, "none", ReleaseLevel::Release)
        .await;
    assert!(matches!(
        missing,
        Err(InstallError::ContentNotFound(ProjectSource::Modrinth))
    ));

    let updated = installer
        .adding()
        .content_update(&modrinth, "sodium-v2")
        .await
        .unwrap();
    assert_eq!(
        updated.installed,
        ["mods/sodium-2.jar", "mods/prickle.jar"],
        "the required dependency that is missing comes along; the present one and the optional one do not"
    );
    assert!(updated.skipped.is_empty());
}

#[tokio::test]
async fn a_plan_tells_what_is_present_and_the_install_brings_the_chosen_dependencies_and_their_records(
) {
    let (installer, site, root, _) = installer("manage-add").await;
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

    let plan = installer
        .adding()
        .content_plan(&modrinth, "sodium-v1")
        .await
        .unwrap();

    assert_eq!(plan.folder, PackFolder::Mods);
    assert_eq!(plan.replaces, None);
    let states: Vec<(String, bool, String)> = plan
        .dependencies
        .iter()
        .map(|dependency| {
            let state = match &dependency.state {
                DependencyState::Install { file } => format!("install {}", file.id),
                DependencyState::Present { path } => format!("present {path}"),
                DependencyState::Manual { file_name, .. } => format!("manual {file_name}"),
                DependencyState::Unfit => "unfit".to_owned(),
            };
            (dependency.project_id.clone(), dependency.required, state)
        })
        .collect();
    let expected = [
        ("lithium", true, "install lithium-v1"),
        ("iris", false, "install iris-v1"),
        ("create-m", true, "present mods/create.jar"),
        ("blocked", true, "manual blocked.jar"),
        ("unfit", true, "unfit"),
        ("nowhere", true, "unfit"),
    ];
    let expected: Vec<(String, bool, String)> = expected
        .iter()
        .map(|(id, required, state)| (id.to_string(), *required, state.to_string()))
        .collect();
    assert_eq!(states, expected);
    assert!(plan.dependencies[2].project.is_some());
    assert!(plan.dependencies[5].project.is_none());
    let iris = &plan.dependencies[1];
    assert!(
        !iris.required,
        "iris is wanted by lithium, which brings it as optional for sodium"
    );
    let unfit = installer.adding().content_plan(&modrinth, "pack-v1").await;
    assert!(matches!(unfit, Err(InstallError::ContentUnfit(name)) if name == "Project a-modpack"));
    let missing = installer.adding().content_plan(&modrinth, "none").await;
    assert!(matches!(
        missing,
        Err(InstallError::ContentNotFound(ProjectSource::Modrinth))
    ));

    let installed = installer
        .adding()
        .content_install(&modrinth, "sodium-v1", &["lithium".to_owned()])
        .await
        .unwrap();

    assert_eq!(installed.installed, ["mods/sodium.jar", "mods/lithium.jar"]);
    assert!(installed.skipped.is_empty());
    assert!(!instance.join(CONTENT_STAGING_DIR).exists());
    let downloaded: Vec<_> = installer
        .shared
        .history
        .entries()
        .await
        .unwrap()
        .into_iter()
        .filter(|entry| entry.item.kind == crate::history::DownloadKind::Mod)
        .map(|entry| (entry.item.name, entry.item.file, entry.item.action))
        .collect();
    assert_eq!(
        downloaded,
        [
            (
                "Project sodium".to_owned(),
                "sodium.jar".to_owned(),
                DownloadAction::Install
            ),
            (
                "Project lithium".to_owned(),
                "lithium.jar".to_owned(),
                DownloadAction::Install
            ),
        ]
    );
    let added = added_record(&instance).await;
    assert_eq!(added.files.len(), 2);
    assert_eq!(added.files[0].path, "mods/sodium.jar");
    assert_eq!(added.files[0].dependencies.len(), 6);
    assert_eq!(added.files[1].path, "mods/lithium.jar");
    assert_eq!(
        added.files[1].source,
        AddedSource::Modrinth {
            project_id: "lithium".into(),
            version_id: "lithium-v1".into()
        }
    );
    let listed = paths_and_origins(&installer).await;
    assert!(listed.contains(&("mods/sodium.jar".into(), true, "added".into())));
    assert!(listed.contains(&("mods/lithium.jar".into(), true, "added".into())));
    assert!(!listed.iter().any(|(path, _, _)| path == "mods/iris.jar"));
    let edges = installer
        .shared
        .cache
        .lookup_dependencies(ProjectSource::Modrinth, "sodium-v1")
        .await
        .unwrap();
    assert_eq!(edges.len(), 6);
    let cached = installer
        .shared
        .cache
        .lookup(vec![(ProjectSource::Modrinth, "lithium".into())])
        .await
        .unwrap();
    assert_eq!(cached.len(), 1);

    let again = installer
        .adding()
        .content_plan(&modrinth, "sodium-v1")
        .await
        .unwrap();
    assert_eq!(again.replaces.as_deref(), Some("mods/sodium.jar"));
    assert!(matches!(
        &again.dependencies[0].state,
        DependencyState::Present { path } if path == "mods/lithium.jar"
    ));

    let installed = installer
        .adding()
        .content_install(&modrinth, "twin-v1", &[])
        .await
        .unwrap();
    assert!(installed.installed.is_empty());
    assert_eq!(installed.skipped, ["twin.jar"]);
    assert!(!instance.join("mods/twin.jar").exists());
    assert_eq!(added_record(&instance).await.files.len(), 2);
    let downloaded = installer.shared.history.entries().await.unwrap();
    assert!(
        !downloaded.iter().any(|entry| entry.item.file == "twin.jar"),
        "a file that was left out is no download"
    );

    let refused = installer
        .adding()
        .content_install(&modrinth, "blocked-v1", &[])
        .await;
    assert!(matches!(
        refused,
        Err(InstallError::ContentManual { name, page_url }) if name == "blocked.jar" && page_url.ends_with("/blocked-v1")
    ));

    installer
        .adding()
        .content_install(&modrinth, "iris-v1", &[])
        .await
        .unwrap();
    let remove = installer
        .manage()
        .content_remove_plan("mods/lithium.jar")
        .await
        .unwrap();
    assert_eq!(remove.needed_by, ["mods/sodium.jar"]);
    assert_eq!(remove.only_needed, ["mods/iris.jar"]);
    let remove = installer
        .manage()
        .content_remove_plan("mods/sodium.jar")
        .await
        .unwrap();
    assert!(remove.needed_by.is_empty());
    assert_eq!(remove.only_needed, ["mods/lithium.jar"]);
    let remove = installer
        .manage()
        .content_remove_plan("mods/iris.jar")
        .await
        .unwrap();
    assert_eq!(
        remove.needed_by,
        ["mods/lithium.jar"],
        "sodium only works with iris, it does not need it"
    );
    assert!(remove.only_needed.is_empty());
    assert_eq!(
        installer
            .manage()
            .content_remove_plan("mods/create.jar")
            .await
            .unwrap(),
        RemovePlan::default()
    );
    let missing = installer
        .manage()
        .content_remove(&["mods/sodium.jar".to_owned(), "mods/gone.jar".to_owned()])
        .await;
    assert!(matches!(missing, Err(InstallError::ContentMissing)));
    assert!(instance.join("mods/sodium.jar").exists());

    installer
        .manage()
        .content_switch("mods/lithium.jar", false)
        .await
        .unwrap();
    installer
        .manage()
        .content_remove(&[
            "mods/sodium.jar".to_owned(),
            "mods/lithium.jar.disabled".to_owned(),
            "mods/iris.jar".to_owned(),
        ])
        .await
        .unwrap();
    assert!(!instance.join("mods/sodium.jar").exists());
    assert!(!instance.join("mods/lithium.jar.disabled").exists());
    assert!(!instance.join("added.json").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn dependencies_a_project_lists_next_to_itself_are_read_in_one_request() {
    let (installer, site, _, _) = installer("manage-add-listed").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1", "sodium", ContentKind::Mod)
        .project("2", "lithium", ContentKind::Mod)
        .project("3", "iris", ContentKind::Mod)
        .project("4", "architectury", ContentKind::Mod)
        .project("5", "unlisted", ContentKind::Mod)
        .project("6", "flywheel", ContentKind::Mod)
        .project("7", "jade", ContentKind::Mod)
        .project("1011", "create", ContentKind::Mod)
        .latest("2", "19", Some(ContentLoader::Neoforge))
        .latest("2", "20", Some(ContentLoader::Neoforge))
        .latest("3", "30", Some(ContentLoader::Neoforge))
        .latest("4", "40", Some(ContentLoader::Fabric))
        .latest("6", "60", Some(ContentLoader::Neoforge))
        .latest("7", "70", Some(ContentLoader::Neoforge))
        .latest("1011", "99", Some(ContentLoader::Neoforge))
        .file(
            &site,
            "1",
            "10",
            "sodium.jar",
            Some(&jar("sodium")),
            &[
                ("2", true),
                ("3", false),
                ("4", true),
                ("5", true),
                ("7", true),
                ("1011", true),
            ],
        )
        .file(
            &site,
            "2",
            "20",
            "lithium.jar",
            Some(&jar("lithium")),
            &[("3", true)],
        )
        .file(
            &site,
            "2",
            "19",
            "lithium-old.jar",
            Some(&jar("lithium-old")),
            &[],
        )
        .file(&site, "3", "30", "iris.jar", Some(&jar("iris")), &[])
        .file(
            &site,
            "4",
            "41",
            "architectury.jar",
            Some(&jar("architectury")),
            &[("6", true)],
        )
        .file(
            &site,
            "5",
            "50",
            "unlisted.jar",
            Some(&jar("unlisted")),
            &[],
        )
        .file(
            &site,
            "6",
            "60",
            "flywheel.jar",
            Some(&jar("flywheel")),
            &[],
        )
        .file(&site, "7", "71", "jade.jar", Some(&jar("jade")), &[]);

    let plan = installer
        .adding()
        .content_plan(&curseforge, "10")
        .await
        .unwrap();

    let planned = |project_id: &str| {
        plan.dependencies
            .iter()
            .find(|dependency| dependency.project_id == project_id)
            .and_then(|dependency| match &dependency.state {
                DependencyState::Install { file } => Some(file.id.clone()),
                _ => None,
            })
    };
    assert_eq!(
        planned("2").as_deref(),
        Some("20"),
        "the newest listed file is taken"
    );
    assert_eq!(planned("3").as_deref(), Some("30"));
    assert_eq!(
        planned("4").as_deref(),
        Some("41"),
        "a project listing nothing for the loader is asked for its files"
    );
    assert_eq!(planned("5").as_deref(), Some("50"));
    assert_eq!(planned("6").as_deref(), Some("60"));
    assert_eq!(
        planned("7").as_deref(),
        Some("71"),
        "a project whose listed file the batch does not return is asked for its files"
    );
    let present = plan
        .dependencies
        .iter()
        .find(|dependency| dependency.project_id == "1011")
        .map(|dependency| matches!(dependency.state, DependencyState::Present { .. }));
    assert_eq!(present, Some(true));
    assert_eq!(
        curseforge.asked(),
        [
            "file 10",
            r#"projects ["1"]"#,
            r#"projects ["2", "3", "4", "5", "7", "1011"]"#,
            r#"files by id ["20", "30", "70"]"#,
            "files 4",
            "files 5",
            "files 7",
            r#"projects ["6"]"#,
            r#"files by id ["60"]"#,
        ],
        "the listed files of a level are read at once, a present one never, the rest one project at a time"
    );
}

#[tokio::test]
async fn a_switched_off_jar_does_not_hide_a_chosen_dependency() {
    let (installer, site, root, _) = installer("manage-add-off").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    std::fs::write(
        instance.join("mods/lithium-by-hand.jar.disabled"),
        jar("lithium"),
    )
    .unwrap();
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("sodium", "sodium", ContentKind::Mod)
        .project("lithium", "lithium", ContentKind::Mod)
        .file(
            &site,
            "sodium",
            "sodium-v1",
            "sodium.jar",
            Some(&jar("sodium")),
            &[("lithium", true)],
        )
        .file(
            &site,
            "lithium",
            "lithium-v1",
            "lithium.jar",
            Some(&jar("lithium")),
            &[],
        );

    let plan = installer
        .adding()
        .content_plan(&modrinth, "sodium-v1")
        .await
        .unwrap();
    assert!(matches!(
        &plan.dependencies[0].state,
        DependencyState::Install { file } if file.id == "lithium-v1"
    ));

    let installed = installer
        .adding()
        .content_install(&modrinth, "sodium-v1", &["lithium".to_owned()])
        .await
        .unwrap();
    assert_eq!(installed.installed, ["mods/sodium.jar", "mods/lithium.jar"]);
    assert!(installed.skipped.is_empty());
    assert!(instance.join("mods/lithium.jar").exists());
    assert!(instance.join("mods/lithium-by-hand.jar.disabled").exists());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_jar_is_not_switched_on_while_a_switched_on_jar_carries_its_mod() {
    let (installer, site, root, _) = installer("manage-switch-twin").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    std::fs::write(mods.join("lithium.jar"), jar("lithium")).unwrap();
    std::fs::write(mods.join("lithium-twin.jar.disabled"), jar("lithium")).unwrap();

    let refused = installer
        .manage()
        .content_switch("mods/lithium-twin.jar.disabled", true)
        .await;
    assert!(matches!(
        refused,
        Err(InstallError::ContentDuplicateMod { mod_id, path })
            if mod_id == "lithium" && path == "mods/lithium.jar"
    ));
    assert!(mods.join("lithium-twin.jar.disabled").exists());
    assert!(!mods.join("lithium-twin.jar").exists());
    assert!(mods.join("lithium.jar").exists());

    installer
        .manage()
        .content_switch("mods/lithium.jar", false)
        .await
        .unwrap();
    installer
        .manage()
        .content_switch("mods/lithium-twin.jar.disabled", true)
        .await
        .unwrap();
    assert!(mods.join("lithium-twin.jar").exists());
    assert!(mods.join("lithium.jar.disabled").exists());
    installer
        .manage()
        .content_switch("mods/lithium-twin.jar", false)
        .await
        .unwrap();
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_file_no_source_serves_is_looked_for_on_the_other_site_by_its_hash() {
    let (installer, site, root, _) = installer("manage-elsewhere").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("11", "culling", ContentKind::Mod)
        .project("12", "served", ContentKind::Mod)
        .file(&site, "11", "1101", "culling.jar", None, &[])
        .file(&site, "12", "1202", "served-2.jar", None, &[])
        .file(
            &site,
            "12",
            "1201",
            "served-1.jar",
            Some(&jar("served")),
            &[],
        );
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("culling-m", "culling", ContentKind::Mod)
        .file(
            &site,
            "culling-m",
            "culling-m-v1",
            "culling-m.jar",
            Some(b"unserved"),
            &[],
        );

    let mut blocked = installer
        .adding()
        .content_plan(&curseforge, "1101")
        .await
        .unwrap();
    assert_eq!(blocked.file.download.url, None);
    assert_eq!(blocked.elsewhere, None);

    let mut same_site = blocked.clone();
    same_site.look_elsewhere(&curseforge).await;
    assert_eq!(same_site.elsewhere, None);
    assert!(
        !curseforge
            .asked()
            .iter()
            .any(|asked| asked.starts_with("identify")),
        "a site is not asked about its own file"
    );

    let mut unanswered = blocked.clone();
    unanswered
        .look_elsewhere(&FakeContent::new(ProjectSource::Modrinth).down())
        .await;
    assert_eq!(unanswered.elsewhere, None);

    let mut unknown = blocked.clone();
    unknown
        .look_elsewhere(&FakeContent::new(ProjectSource::Modrinth))
        .await;
    assert_eq!(unknown.elsewhere, None);

    blocked.look_elsewhere(&modrinth).await;
    let twin = blocked.elsewhere.expect("the same file on Modrinth");
    assert_eq!(twin.id, "culling-m-v1");
    assert_eq!(twin.source, ProjectSource::Modrinth);
    assert_eq!(twin.sha1, blocked.file.sha1);
    assert_eq!(modrinth.asked(), ["identify 1"]);

    let mut served = installer
        .adding()
        .content_plan(&curseforge, "1201")
        .await
        .unwrap();
    served.look_elsewhere(&modrinth).await;
    assert_eq!(served.elsewhere, None);

    installer
        .adding()
        .content_install(&curseforge, "1201", &[])
        .await
        .unwrap();
    let mut update = installer
        .adding()
        .content_plan(&curseforge, "1202")
        .await
        .unwrap();
    assert_eq!(update.replaces.as_deref(), Some("mods/served-1.jar"));
    update.look_elsewhere(&modrinth).await;
    assert_eq!(update.elsewhere, None);
    assert_eq!(
        modrinth.asked(),
        ["identify 1"],
        "only a file nothing serves and nothing is replaced by is asked about"
    );

    let installed = installer
        .adding()
        .content_install(&modrinth, &twin.id, &[])
        .await
        .unwrap();
    assert_eq!(installed.installed, ["mods/culling-m.jar"]);
    assert_eq!(
        std::fs::read(instance.join("mods/culling-m.jar")).unwrap(),
        b"unserved"
    );

    let folder = installer
        .manage()
        .content_folder(PackFolder::Shaderpacks)
        .await
        .unwrap();
    assert_eq!(folder, instance.join("shaderpacks"));
    assert!(folder.is_dir());
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn an_install_that_cannot_place_every_file_places_none_and_records_nothing() {
    let (installer, site, root, _) = installer("manage-install-conflict").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    std::fs::write(instance.join("mods/lithium.jar"), b"dropped in by hand").unwrap();
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("sodium", "sodium", ContentKind::Mod)
        .project("lithium", "lithium", ContentKind::Mod)
        .file(
            &site,
            "sodium",
            "sodium-v1",
            "sodium.jar",
            Some(&jar("sodium")),
            &[("lithium", true)],
        )
        .file(
            &site,
            "lithium",
            "lithium-v1",
            "lithium.jar",
            Some(&jar("lithium")),
            &[],
        );

    let refused = installer
        .adding()
        .content_install(&modrinth, "sodium-v1", &["lithium".to_owned()])
        .await;

    assert!(matches!(refused, Err(InstallError::ContentConflict)));
    assert!(!instance.join("mods/sodium.jar").exists());
    assert!(!instance.join(CONTENT_STAGING_DIR).exists());
    assert!(!instance.join("added.json").exists());
    assert_eq!(
        std::fs::read(instance.join("mods/lithium.jar")).unwrap(),
        b"dropped in by hand"
    );
    let _ = std::fs::remove_dir_all(&root);
}

async fn placing_create_7(
    installer: &Installer,
    site: &Site,
    instance: &Path,
    staged: bool,
) -> (Placement, Added, PathBuf) {
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .file(
            site,
            "1011",
            "7000",
            "create-7.jar",
            Some(b"create seven"),
            &[],
        );
    let plan = installer
        .adding()
        .content_plan(&curseforge, "7000")
        .await
        .unwrap();
    let (record, added) = installer.manage().record_and_added().await.unwrap();
    let entries = installer
        .manage()
        .entries(record.as_ref(), &added)
        .await
        .unwrap();
    let replaced = entry_at(&entries, "mods/create.jar").cloned().unwrap();
    let sha1 = plan.file.sha1.parse().unwrap();
    let staging = instance.join(CONTENT_STAGING_DIR);
    std::fs::create_dir_all(&staging).unwrap();
    if staged {
        std::fs::write(staging.join("create-7.jar"), b"create seven").unwrap();
    }
    let placement = Placement {
        file: plan.file,
        folder: PackFolder::Mods,
        replaced: Some(replaced),
        path: "mods/create-7.jar".to_owned(),
        sha1,
    };
    (placement, added, staging)
}

async fn create_in_record(instance: &Path) -> String {
    let record = pack::record(instance).await.unwrap().unwrap();
    record
        .files
        .iter()
        .find(|file| file.file_id == Some(11))
        .unwrap()
        .file
        .path
        .clone()
}

#[tokio::test]
async fn a_file_that_cannot_be_moved_in_leaves_the_one_it_replaces_and_its_record() {
    let (installer, site, root, _) = installer("manage-place-fails").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    let before = std::fs::read(mods.join("create.jar")).unwrap();
    let (placement, mut added, staging) =
        placing_create_7(&installer, &site, &instance, false).await;

    let failed = installer
        .adding()
        .place(&staging, placement, 1, &mut added)
        .await;

    assert!(matches!(failed, Err(InstallError::Disk(_))));
    assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);
    assert_eq!(std::fs::read(mods.join("create.jar")).unwrap(), before);
    assert_eq!(added, Added::default());
    assert_eq!(create_in_record(&instance).await, "mods/create.jar");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_file_whose_predecessor_cannot_be_removed_is_taken_back_out() {
    let (installer, site, root, _) = installer("manage-place-remove-fails").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    std::fs::create_dir_all(mods.join("held.jar")).unwrap();
    std::fs::write(mods.join("held.jar/inside"), b"held").unwrap();
    let (mut placement, mut added, staging) =
        placing_create_7(&installer, &site, &instance, true).await;
    placement.replaced.as_mut().unwrap().path = "mods/held.jar".to_owned();

    let failed = installer
        .adding()
        .place(&staging, placement, 1, &mut added)
        .await;

    assert!(matches!(failed, Err(InstallError::Disk(_))));
    assert_eq!(
        names(&mods),
        ["create.jar", "held.jar", "optional.jar.disabled"]
    );
    assert_eq!(
        std::fs::read(mods.join("held.jar/inside")).unwrap(),
        b"held"
    );
    assert_eq!(added, Added::default());
    assert_eq!(create_in_record(&instance).await, "mods/create.jar");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_pack_file_without_an_id_is_refused_before_the_disk_is_touched() {
    let (installer, site, root, _) = installer("manage-place-pack-file").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    let (mut placement, mut added, staging) =
        placing_create_7(&installer, &site, &instance, true).await;
    placement.replaced.as_mut().unwrap().origin = ContentOrigin::Pack {
        file_id: None,
        project_id: None,
        source: None,
        replaced_by: None,
        matched: None,
    };

    let refused = installer
        .adding()
        .place(&staging, placement, 1, &mut added)
        .await;

    assert!(matches!(refused, Err(InstallError::PackFile(name)) if name == "create-7.jar"));
    assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);
    assert!(staging.join("create-7.jar").exists());
    assert_eq!(added, Added::default());
    assert_eq!(create_in_record(&instance).await, "mods/create.jar");
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_site_that_does_not_answer_the_update_check_marks_the_answer_stale_instead_of_failing() {
    let (installer, site, root, _) = installer("manage-updates-site-down").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let down = FakeContent::new(ProjectSource::Curseforge).down();

    let updates = installer
        .manage()
        .content_updates(&down, false, ReleaseLevel::Release)
        .await
        .unwrap();
    assert!(updates.updates.is_empty());
    assert!(
        updates.stale,
        "the files were asked about and nobody answered"
    );
    assert_eq!(down.asked(), ["newest 4"]);

    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .file(
            &site,
            "1011",
            "7000",
            "create-7.jar",
            Some(b"create seven"),
            &[],
        );
    let updates = installer
        .manage()
        .content_updates(&curseforge, false, ReleaseLevel::Release)
        .await
        .unwrap();
    assert!(
        updates
            .updates
            .iter()
            .any(|update| update.path == "mods/create.jar" && update.newest.file_id == "7000"),
        "a failed answer is not cached, the next check asks again"
    );
    assert!(!updates.stale);
    assert_eq!(
        curseforge.asked(),
        ["newest 4"],
        "every file is asked about again, none was left in the cache"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn two_installed_files_of_one_project_each_get_their_own_answer() {
    let (installer, site, root, _) = installer("manage-updates-twice").await;
    let files = [
        MODS[0],
        Listed::new(61, "create-addon.jar", b"create addon"),
        MODS[1],
        MODS[2],
        MODS[3],
    ];
    let mut source = pack_of(&site, &files, "1.3.3");
    for file in &mut source.files {
        if file.file_id == 61 {
            file.project_id = 1011;
            if let Some(project) = &mut file.project {
                project.id = "1011".into();
            }
        }
    }
    installer.modpack().install(&source).await.unwrap();
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .file(
            &site,
            "1011",
            "7000",
            "create-7.jar",
            Some(b"create seven"),
            &[],
        );

    let updates = installer
        .manage()
        .content_updates(&curseforge, false, ReleaseLevel::Release)
        .await
        .unwrap();

    let mut offered: Vec<(String, String, String)> = updates
        .updates
        .iter()
        .map(|update| {
            (
                update.path.clone(),
                update.newest.installed_id.clone(),
                update.newest.file_id.clone(),
            )
        })
        .collect();
    offered.sort();
    assert_eq!(
        offered,
        [
            (
                "mods/create-addon.jar".to_owned(),
                "61".to_owned(),
                "7000".to_owned()
            ),
            (
                "mods/create.jar".to_owned(),
                "11".to_owned(),
                "7000".to_owned()
            ),
        ]
    );
    assert_eq!(
        curseforge.asked(),
        ["newest 5"],
        "every pack row is asked about once"
    );
    let again = installer
        .manage()
        .content_updates(&curseforge, false, ReleaseLevel::Release)
        .await
        .unwrap();
    assert_eq!(again.updates.len(), 2);
    assert_eq!(curseforge.asked().len(), 1);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_newer_file_of_a_pack_project_is_a_choice_the_check_keeps_until_a_release_ships_one_as_new(
) {
    let (installer, site, root, _) = installer("manage-pack-update").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .file(
            &site,
            "1011",
            "7000",
            "create-7.jar",
            Some(b"create seven"),
            &[],
        );

    let plan = installer
        .adding()
        .content_plan(&curseforge, "7000")
        .await
        .unwrap();
    assert_eq!(plan.replaces.as_deref(), Some("mods/create.jar"));
    installer
        .manage()
        .content_switch("mods/create.jar", false)
        .await
        .unwrap();
    let plan = installer
        .adding()
        .content_plan(&curseforge, "7000")
        .await
        .unwrap();
    assert_eq!(plan.replaces.as_deref(), Some("mods/create.jar.disabled"));
    let installed = installer
        .adding()
        .content_install(&curseforge, "7000", &[])
        .await
        .unwrap();

    assert_eq!(installed.installed, ["mods/create-7.jar.disabled"]);
    assert_eq!(
        names(&mods),
        ["create-7.jar.disabled", "optional.jar.disabled"]
    );
    let record = pack::record(&instance).await.unwrap().unwrap();
    let create = record
        .files
        .iter()
        .find(|file| file.file_id == Some(11))
        .unwrap();
    assert_eq!(create.file.path, "mods/create-7.jar.disabled");
    assert_eq!(create.file.size, 12);
    let added = added_record(&instance).await;
    assert!(added.files.is_empty());
    let choice = added
        .choice_for(Some(&(ProjectSource::Curseforge, "1011".into())), 11)
        .unwrap();
    assert_eq!(choice.enabled, Some(false));
    let replacement = choice.replaced_by.as_ref().unwrap();
    assert_eq!(replacement.file_id, "7000");
    assert_eq!(replacement.pack_file_id, 11);
    let listed = paths_and_origins(&installer).await;
    assert!(listed.contains(&(
        "mods/create-7.jar.disabled".into(),
        false,
        "pack replaced by 7000".into()
    )));

    let before = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(
        names(&mods),
        ["create-7.jar.disabled", "optional.jar.disabled"]
    );
    assert_eq!(pack::record(&instance).await.unwrap().unwrap(), record);
    let downloaded = site.requests()[before..]
        .iter()
        .filter(|path| path.starts_with("/files/"))
        .count();
    assert_eq!(downloaded, 0);

    installer
        .manage()
        .content_switch("mods/create-7.jar.disabled", true)
        .await
        .unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(names(&mods), ["create-7.jar", "optional.jar.disabled"]);

    let newer_still = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .project("1012", "optional", ContentKind::Mod)
        .file(
            &site,
            "1011",
            "7500",
            "create-7.5.jar",
            Some(b"create seven five"),
            &[],
        )
        .file(
            &site,
            "1012",
            "12",
            "optional.jar",
            Some(b"optional mod"),
            &[],
        );
    let updates = installer
        .manage()
        .content_updates(&newer_still, false, ReleaseLevel::Release)
        .await
        .unwrap();
    assert!(!updates.stale);
    assert_eq!(updates.updates.len(), 1);
    assert_eq!(updates.updates[0].path, "mods/create-7.jar");
    assert_eq!(updates.updates[0].newest.file_id, "7500");
    assert_eq!(newer_still.asked(), ["newest 4"]);
    let again = installer
        .manage()
        .content_updates(&newer_still, false, ReleaseLevel::Release)
        .await
        .unwrap();
    assert_eq!(again, updates);
    assert_eq!(newer_still.asked().len(), 1);
    installer
        .shared
        .cache
        .backdate(PROJECTS_FRESH_FOR_SECS + 1)
        .await;
    let aged = installer
        .manage()
        .content_updates(&newer_still, false, ReleaseLevel::Release)
        .await
        .unwrap();
    assert!(aged.stale);
    assert_eq!(aged.updates, updates.updates);
    assert_eq!(newer_still.asked().len(), 1);
    let refreshed = installer
        .manage()
        .content_updates(&newer_still, true, ReleaseLevel::Release)
        .await
        .unwrap();
    assert!(!refreshed.stale);
    assert_eq!(newer_still.asked().len(), 2);

    std::fs::remove_file(mods.join("create-7.jar")).unwrap();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(names(&mods), ["create.jar", "optional.jar.disabled"]);
    let added = added_record(&instance).await;
    let choice = added
        .choice_for(Some(&(ProjectSource::Curseforge, "1011".into())), 11)
        .unwrap();
    assert_eq!(choice.replaced_by, None);
    assert_eq!(choice.enabled, Some(true));

    installer
        .adding()
        .content_install(&curseforge, "7000", &[])
        .await
        .unwrap();
    assert_eq!(names(&mods), ["create-7.jar", "optional.jar.disabled"]);

    let older = FakeContent::new(ProjectSource::Curseforge)
        .project("1011", "create", ContentKind::Mod)
        .file(
            &site,
            "1011",
            "5",
            "create-5.jar",
            Some(b"create five"),
            &[],
        );
    installer
        .adding()
        .content_install(&older, "5", &[])
        .await
        .unwrap();
    assert_eq!(names(&mods), ["create-5.jar", "optional.jar.disabled"]);
    installer
        .manage()
        .content_switch("mods/optional.jar.disabled", true)
        .await
        .unwrap();
    let before = site.requests().len();
    installer.modpack().install(&source).await.unwrap();
    assert_eq!(
        names(&mods),
        ["create-5.jar", "optional.jar"],
        "a downgrade holds while the release still ships the file it replaced"
    );
    let downloaded = site.requests()[before..]
        .iter()
        .filter(|path| path.starts_with("/files/"))
        .count();
    assert_eq!(downloaded, 0);

    let release = [
        Listed::new(8000, "create-8.jar", b"create eight"),
        MODS[1],
        MODS[2],
        MODS[3],
    ];
    let mut release = pack_of(&site, &release, "1.3.4");
    for file in &mut release.files {
        if file.file_id == 8000 {
            file.project_id = 1011;
        }
    }
    let outcome = installer.modpack().install(&release).await.unwrap();
    assert_eq!(names(&mods), ["create-8.jar", "optional.jar"]);
    assert_eq!(
        outcome.replaced,
        [pack::Replaced {
            name: "Project create-8.jar".into(),
            path: "mods/create-5.jar".into(),
        }]
    );
    let added = added_record(&instance).await;
    let choice = added
        .choice_for(Some(&(ProjectSource::Curseforge, "1011".into())), 8000)
        .unwrap();
    assert_eq!(choice.replaced_by, None);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn files_put_there_by_hand_are_matched_by_hash_on_modrinth_first_and_curseforge_for_the_rest()
{
    let (installer, site, root, _) = installer("manage-identify").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let alpha = jar("alpha");
    let beta = jar("beta");
    let shader = b"a shader somebody downloaded".to_vec();
    std::fs::write(instance.join("mods/alpha.jar"), &alpha).unwrap();
    std::fs::write(instance.join("mods/beta.jar"), &beta).unwrap();
    std::fs::write(instance.join("mods/gamma.jar"), jar("gamma")).unwrap();
    std::fs::write(instance.join("shaderpacks/Dropped.zip"), &shader).unwrap();
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("AANobbMI", "alpha", ContentKind::Mod)
        .project("both-m", "beta", ContentKind::Mod)
        .file(
            &site,
            "AANobbMI",
            "alpha-v1",
            "alpha.jar",
            Some(&alpha),
            &[("libm", true)],
        );
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("2000", "beta", ContentKind::Mod)
        .project("3000", "shader", ContentKind::Shader)
        .file(&site, "2000", "8001", "beta-newer.jar", Some(b"newer"), &[])
        .file(&site, "2000", "8000", "beta-cf.jar", Some(&beta), &[])
        .file(&site, "3000", "9000", "Shader.zip", Some(&shader), &[]);
    let by_hand = [
        "mods/alpha.jar",
        "mods/beta.jar",
        "mods/gamma.jar",
        "shaderpacks/Dropped.zip",
    ];

    let held = {
        let _running = installer.claim().unwrap();
        installer
            .listing()
            .contents(&source, &modrinth, &curseforge, false)
            .await
            .unwrap()
            .items
    };
    assert!(
        held.iter()
            .filter(|item| by_hand.contains(&item.entry.path.as_str()))
            .all(|item| item.entry.origin == ContentOrigin::ByHand),
        "while the instance is busy nothing is recorded"
    );
    assert_eq!(modrinth.asked(), ["identify 4"]);
    assert_eq!(curseforge.asked(), ["identify 3"]);
    assert!(added_record(&instance).await.files.is_empty());

    let listed = installer
        .listing()
        .contents(&source, &modrinth, &curseforge, false)
        .await
        .unwrap()
        .items;

    assert_eq!(modrinth.asked().len(), 1, "every answer was remembered");
    assert_eq!(curseforge.asked().len(), 1);
    let item = |path: &str| {
        listed
            .iter()
            .find(|item| item.entry.path == path)
            .unwrap_or_else(|| panic!("{path} is listed"))
    };
    let source_of = |path: &str| match &item(path).entry.origin {
        ContentOrigin::Added { source, .. } => Some(source.clone()),
        _ => None,
    };
    assert_eq!(
        source_of("mods/alpha.jar"),
        Some(AddedSource::Modrinth {
            project_id: "AANobbMI".into(),
            version_id: "alpha-v1".into(),
        }),
        "a matched file is recorded as added from the site that matched it"
    );
    assert_eq!(item("mods/alpha.jar").title, "Project alpha");
    assert_eq!(item("mods/alpha.jar").author.as_deref(), Some("author"));
    assert_eq!(item("mods/alpha.jar").version.as_deref(), Some("1.0"));
    assert_eq!(
        source_of("mods/beta.jar"),
        Some(AddedSource::Curseforge {
            project_id: 2000,
            file_id: 8000,
        }),
        "CurseForge answers for what Modrinth does not know"
    );
    assert_eq!(
        source_of("shaderpacks/Dropped.zip"),
        Some(AddedSource::Curseforge {
            project_id: 3000,
            file_id: 9000,
        })
    );
    assert_eq!(item("shaderpacks/Dropped.zip").title, "Project shader");
    assert_eq!(item("mods/gamma.jar").entry.origin, ContentOrigin::ByHand);
    assert_eq!(item("mods/gamma.jar").title, "gamma");
    let record = added_record(&instance).await;
    type Recorded = (String, u64, Sha1, Vec<(String, bool)>);
    let recorded: Vec<Recorded> = record
        .files
        .iter()
        .map(|file| {
            (
                file.path.clone(),
                file.size,
                file.sha1,
                file.dependencies
                    .iter()
                    .map(|dependency| (dependency.project_id.clone(), dependency.required))
                    .collect(),
            )
        })
        .collect();
    assert_eq!(
        recorded,
        [
            (
                "mods/alpha.jar".to_owned(),
                alpha.len() as u64,
                Sha1::of(&alpha),
                vec![("libm".to_owned(), true)]
            ),
            (
                "mods/beta.jar".to_owned(),
                beta.len() as u64,
                Sha1::of(&beta),
                Vec::new()
            ),
            (
                "shaderpacks/Dropped.zip".to_owned(),
                shader.len() as u64,
                Sha1::of(&shader),
                Vec::new()
            ),
        ],
        "the record holds the file as the site described it"
    );

    let plan = installer
        .adding()
        .content_plan(&modrinth, "alpha-v1")
        .await
        .unwrap();
    assert_eq!(
        plan.replaces.as_deref(),
        Some("mods/alpha.jar"),
        "the recorded file is replaced by an install of its project like any added file"
    );
    let updates = installer
        .manage()
        .content_updates(&curseforge, false, ReleaseLevel::Release)
        .await
        .unwrap();
    let newer: Vec<(String, String)> = updates
        .updates
        .iter()
        .map(|update| (update.path.clone(), update.newest.file_id.clone()))
        .collect();
    assert_eq!(
        newer,
        [("mods/beta.jar".to_owned(), "8001".to_owned())],
        "the recorded file is offered the newer file of its project"
    );

    installer.shared.cache.backdate(UNKNOWN_FOR_SECS + 1).await;
    installer
        .listing()
        .contents(&source, &modrinth, &curseforge, false)
        .await
        .unwrap();
    let identifications = |asked: Vec<String>| -> Vec<String> {
        asked
            .into_iter()
            .filter(|asked| asked.starts_with("identify"))
            .collect()
    };
    assert_eq!(
        identifications(modrinth.asked()),
        ["identify 4", "identify 1"],
        "a hash no site knew is asked about again after a day, the recorded ones never"
    );
    assert_eq!(
        identifications(curseforge.asked()),
        ["identify 3", "identify 1"]
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn files_of_a_pack_listed_by_hash_are_matched_on_modrinth_by_the_hash_of_the_record() {
    let (installer, site, root, _) =
        pack_file_installer("manage-identify-pack-file", "1.0.0").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = installer.instance.folder().to_owned();
    std::fs::rename(
        instance.join("mods/sodium.jar"),
        instance.join("mods/sodium.jar.disabled"),
    )
    .unwrap();
    let newer = jar("sodium");
    std::fs::write(instance.join("mods/sodium-newer.jar"), &newer).unwrap();
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("AANobbMI", "sodium", ContentKind::Mod)
        .file(
            &site,
            "AANobbMI",
            "sodium-v1",
            "sodium.jar",
            Some(b"sodium mod"),
            &[],
        )
        .file(
            &site,
            "AANobbMI",
            "sodium-v2",
            "sodium-newer.jar",
            Some(&newer),
            &[],
        );
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("4000", "faithful", ContentKind::Resourcepack)
        .file(
            &site,
            "4000",
            "9100",
            "faithful.zip",
            Some(b"textures"),
            &[],
        );

    let listed = installer
        .listing()
        .contents(&source, &modrinth, &curseforge, false)
        .await
        .unwrap()
        .items;

    assert_eq!(
        modrinth.asked(),
        ["identify 4"],
        "the pack's files are asked about together with the file put there by hand"
    );
    assert!(
        curseforge.asked().is_empty(),
        "a pack's file is asked about on Modrinth only"
    );
    let item = |items: &[ContentItem], path: &str| {
        items
            .iter()
            .find(|item| item.entry.path == path)
            .cloned()
            .unwrap_or_else(|| panic!("{path} is listed"))
    };
    let of_pack = |matched| ContentOrigin::Pack {
        file_id: None,
        project_id: None,
        source: None,
        replaced_by: None,
        matched,
    };
    let sodium = item(&listed, "mods/sodium.jar.disabled");
    assert_eq!(
        sodium.entry.origin,
        of_pack(Some(Identified {
            source: ProjectSource::Modrinth,
            project_id: "AANobbMI".into(),
            file_id: "sodium-v1".into(),
        })),
        "a file switched off is matched by the hash the record has for it"
    );
    assert_eq!(sodium.title, "Project sodium");
    assert_eq!(sodium.author.as_deref(), Some("author"));
    assert_eq!(
        item(&listed, "mods/lithium.jar").entry.origin,
        of_pack(None)
    );
    assert_eq!(item(&listed, "mods/lithium.jar").title, "lithium");
    assert_eq!(
        item(&listed, "resourcepacks/faithful.zip").entry.origin,
        of_pack(None)
    );
    assert_eq!(
        item(&listed, "mods/sodium-newer.jar").entry.origin,
        ContentOrigin::ByHand,
        "a file put there by hand of a project the pack holds is left as it is"
    );
    assert!(added_record(&instance).await.files.is_empty());

    let again = installer
        .listing()
        .contents(&source, &modrinth, &curseforge, false)
        .await
        .unwrap()
        .items;

    assert_eq!(
        modrinth.asked().len(),
        1,
        "the matches and Modrinth's word on the rest are remembered"
    );
    assert!(curseforge.asked().is_empty());
    assert_eq!(
        item(&again, "mods/sodium.jar.disabled").title,
        "Project sodium"
    );
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_site_that_does_not_answer_leaves_the_files_unmatched_until_it_does() {
    let (installer, site, root, _) = installer("manage-identify-failing").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let alpha = jar("alpha");
    std::fs::write(instance.join("mods/alpha.jar"), &alpha).unwrap();
    std::fs::write(instance.join("mods/gamma.jar"), jar("gamma")).unwrap();
    let silent = FakeContent::new(ProjectSource::Modrinth).down();
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("2000", "alpha", ContentKind::Mod)
        .file(&site, "2000", "8000", "alpha-cf.jar", Some(&alpha), &[]);
    let origin_of = |items: &[crate::content::ContentItem], path: &str| {
        items
            .iter()
            .find(|item| item.entry.path == path)
            .unwrap()
            .entry
            .origin
            .clone()
    };

    let listed = installer
        .listing()
        .contents(&source, &silent, &curseforge, false)
        .await
        .unwrap()
        .items;

    assert_eq!(
        origin_of(&listed, "mods/alpha.jar"),
        ContentOrigin::ByHand,
        "while Modrinth does not answer, CurseForge is not asked, so nothing is decided"
    );
    assert_eq!(silent.asked(), ["identify 2"]);
    assert!(curseforge.asked().is_empty());

    installer
        .listing()
        .contents(&source, &silent, &curseforge, false)
        .await
        .unwrap();
    assert_eq!(
        silent.asked(),
        ["identify 2"],
        "a site that failed is left alone for a while"
    );
    assert!(curseforge.asked().is_empty());

    installer.backoffs().modrinth_failed_at = None;
    let blank = FakeContent::new(ProjectSource::Modrinth);
    let listed = installer
        .listing()
        .contents(&source, &blank, &curseforge, false)
        .await
        .unwrap()
        .items;
    assert!(
        matches!(
            origin_of(&listed, "mods/alpha.jar"),
            ContentOrigin::Added {
                source: AddedSource::Curseforge { file_id: 8000, .. },
                ..
            }
        ),
        "once Modrinth has answered, CurseForge answers for what Modrinth does not know"
    );
    assert_eq!(blank.asked(), ["identify 2"]);
    assert_eq!(curseforge.asked(), ["identify 2"]);
    installer
        .listing()
        .contents(&source, &blank, &curseforge, false)
        .await
        .unwrap();
    assert_eq!(blank.asked(), ["identify 2"], "the unknown one waits a day");
    assert_eq!(curseforge.asked(), ["identify 2"]);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_match_of_a_project_the_modpack_holds_already_is_left_as_it_is() {
    let (installer, site, root, _) = installer("manage-identify-held").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let twin_a = jar("twin-a");
    let twin_b = jar("twin-b");
    std::fs::write(instance.join("mods/twin-a.jar"), &twin_a).unwrap();
    std::fs::write(instance.join("mods/twin-b.jar"), &twin_b).unwrap();
    std::fs::write(instance.join("mods/create-copy.jar"), b"create mod").unwrap();
    let modrinth = FakeContent::new(ProjectSource::Modrinth);
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("2000", "twin", ContentKind::Mod)
        .project("1011", "create", ContentKind::Mod)
        .file(&site, "2000", "8000", "twin-a.jar", Some(&twin_a), &[])
        .file(&site, "2000", "8001", "twin-b.jar", Some(&twin_b), &[])
        .file(
            &site,
            "1011",
            "6000",
            "create.jar",
            Some(b"create mod"),
            &[],
        );

    let listed = installer
        .listing()
        .contents(&source, &modrinth, &curseforge, false)
        .await
        .unwrap()
        .items;

    let origin_of = |path: &str| {
        listed
            .iter()
            .find(|item| item.entry.path == path)
            .unwrap()
            .entry
            .origin
            .clone()
    };
    assert!(
        matches!(
            origin_of("mods/twin-a.jar"),
            ContentOrigin::Added {
                source: AddedSource::Curseforge { file_id: 8000, .. },
                ..
            }
        ),
        "the first file of a project is recorded"
    );
    assert_eq!(
        origin_of("mods/twin-b.jar"),
        ContentOrigin::ByHand,
        "a second file of the same project is not: one entry per project"
    );
    assert_eq!(
        origin_of("mods/create-copy.jar"),
        ContentOrigin::ByHand,
        "a copy of a file the pack ships is not recorded: the pack's copy would take its place"
    );
    assert!(matches!(
        origin_of("mods/create.jar"),
        ContentOrigin::Pack { .. }
    ));
    let paths: Vec<String> = added_record(&instance)
        .await
        .files
        .iter()
        .map(|file| file.path.clone())
        .collect();
    assert_eq!(paths, ["mods/twin-a.jar"]);
    let _ = std::fs::remove_dir_all(&root);
}

#[tokio::test]
async fn a_release_that_ships_a_project_the_player_added_takes_its_place_and_says_so() {
    let (installer, site, root, _) = installer("manage-custom-replaced").await;
    let source = pack(&site);
    installer.modpack().install(&source).await.unwrap();
    let instance = root.join("instances/dev");
    let mods = instance.join("mods");
    let curseforge = FakeContent::new(ProjectSource::Curseforge)
        .project("1099", "extra", ContentKind::Mod)
        .project("394468", "sodium", ContentKind::Mod)
        .file(&site, "1099", "9000", "extra.jar", Some(b"extra"), &[])
        .file(
            &site,
            "394468",
            "6000",
            "sodium-cf.jar",
            Some(&jar("sodium")),
            &[],
        );
    let modrinth = FakeContent::new(ProjectSource::Modrinth)
        .project("AANobbMI", "sodium", ContentKind::Mod)
        .project("shader-m", "shader", ContentKind::Shader)
        .file(
            &site,
            "AANobbMI",
            "sodium-v1",
            "sodium-modrinth.jar",
            Some(&jar("sodium")),
            &[],
        )
        .file(
            &site,
            "shader-m",
            "shader-m-v1",
            "shader-m.zip",
            Some(b"another shader with the same slug"),
            &[],
        );
    for (fake, id) in [(&curseforge, "9000"), (&modrinth, "sodium-v1")] {
        installer
            .adding()
            .content_install(fake, id, &[])
            .await
            .unwrap();
    }
    let shader_refused = installer
        .adding()
        .content_install(&modrinth, "shader-m-v1", &[])
        .await;
    assert!(matches!(
        shader_refused,
        Err(InstallError::ContentInPack(name)) if name == "Project shader"
    ));
    let shader_bytes = b"another shader with the same slug";
    std::fs::write(instance.join("shaderpacks/shader-m.zip"), shader_bytes).unwrap();
    let mut added = added_record(&instance).await;
    added.files.push(AddedFile {
        source: AddedSource::Modrinth {
            project_id: "shader-m".into(),
            version_id: "shader-m-v1".into(),
        },
        path: "shaderpacks/shader-m.zip".into(),
        size: shader_bytes.len() as u64,
        sha1: Sha1::of(shader_bytes),
        added_at: 1,
        dependencies: Vec::new(),
    });
    content::write_added(&instance, &added).await.unwrap();
    installer
        .shared
        .cache
        .remember(modrinth.projects.clone())
        .await
        .unwrap();
    assert_eq!(
        names(&mods),
        [
            "create.jar",
            "extra.jar",
            "optional.jar.disabled",
            "sodium-modrinth.jar"
        ]
    );
    assert_eq!(added_record(&instance).await.files.len(), 3);
    let in_pack = installer
        .adding()
        .content_plan(&curseforge, "9000")
        .await
        .unwrap();
    assert_eq!(in_pack.replaces.as_deref(), Some("mods/extra.jar"));
    let elsewhere = installer.adding().content_plan(&curseforge, "6000").await;
    assert!(matches!(
        elsewhere,
        Err(InstallError::ContentAddedFrom { name, site: ProjectSource::Modrinth }) if name == "Project sodium"
    ));

    let sodium_jar: &'static [u8] = Box::leak(jar("sodium").into_boxed_slice());
    let release = [
        MODS[0],
        MODS[1],
        MODS[2],
        MODS[3],
        Listed::new(99, "extra-1.1.jar", b"extra one one"),
        Listed::new(50, "sodium.jar", sodium_jar),
    ];
    let release = pack_of(&site, &release, "1.3.4");
    let outcome = installer.modpack().install(&release).await.unwrap();

    assert_eq!(
        names(&mods),
        [
            "create.jar",
            "extra-1.1.jar",
            "optional.jar.disabled",
            "sodium.jar"
        ]
    );
    assert_eq!(
        names(&instance.join("shaderpacks")),
        ["shader-m.zip", "shader.zip"],
        "a shader that only shares its slug stays"
    );
    let mut replaced = outcome.replaced.clone();
    replaced.sort_by(|one, other| one.path.cmp(&other.path));
    assert_eq!(
        replaced,
        [
            pack::Replaced {
                name: "Project extra-1.1.jar".into(),
                path: "mods/extra.jar".into(),
            },
            pack::Replaced {
                name: "Project sodium.jar".into(),
                path: "mods/sodium-modrinth.jar".into(),
            },
        ]
    );
    let added = added_record(&instance).await;
    assert_eq!(added.files.len(), 1);
    assert_eq!(added.files[0].path, "shaderpacks/shader-m.zip");
    let listed = paths_and_origins(&installer).await;
    assert!(listed.contains(&("mods/sodium.jar".into(), true, "pack".into())));
    assert!(listed.contains(&("shaderpacks/shader-m.zip".into(), true, "added".into())));
    let refused = installer
        .adding()
        .content_plan(&modrinth, "sodium-v1")
        .await;
    assert!(matches!(refused, Err(InstallError::ContentInPack(name)) if name == "Project sodium"));
    let _ = std::fs::remove_dir_all(&root);
}

/// The oldest instance of the real dev channel under `LAUNCHER_LIVE_ROOT`, with the channel's own cache.
async fn live_installer() -> (crate::Installers, crate::Instance) {
    let root = std::path::PathBuf::from(
        std::env::var("LAUNCHER_LIVE_ROOT").expect("LAUNCHER_LIVE_ROOT is the data root"),
    );
    let instances = crate::Instances::new(&root, launcher_core::config::Channel::Dev);
    let installers = crate::Installers::new(
        &root,
        instances.clone(),
        crate::testing::no_app(),
        crate::installer::tests::test_sites(),
    )
    .unwrap();
    let instance = instances.list().await.unwrap().remove(0);
    (installers, instance)
}

/// Against the real dev instance and the real Modrinth: switches the pack file `LAUNCHER_LIVE_SWITCH` off and installs the Modrinth version `LAUNCHER_LIVE_VERSION` with its required dependencies. Run the launcher's check before Play after it, then `live_switch_on_and_remove`.
#[tokio::test]
#[ignore = "touches the dev instance: LAUNCHER_LIVE_ROOT, LAUNCHER_LIVE_SWITCH and LAUNCHER_LIVE_VERSION set, --nocapture"]
async fn live_switch_off_and_add() {
    let (installers, instance) = live_installer().await;
    let installer = installers.of(&instance);
    let switch = std::env::var("LAUNCHER_LIVE_SWITCH").unwrap();
    installer
        .manage()
        .content_switch(&switch, false)
        .await
        .unwrap();
    println!("switched off {switch}");

    let modrinth = launcher_content::Modrinth::new().unwrap();
    let version = std::env::var("LAUNCHER_LIVE_VERSION").unwrap();
    let plan = installer
        .adding()
        .content_plan(&modrinth, &version)
        .await
        .unwrap();
    println!("plan: {}", serde_json::to_string_pretty(&plan).unwrap());
    let chosen: Vec<String> = plan
        .dependencies
        .iter()
        .filter(|dependency| {
            dependency.required && matches!(dependency.state, DependencyState::Install { .. })
        })
        .map(|dependency| dependency.project_id.clone())
        .collect();
    let installed = installer
        .adding()
        .content_install(&modrinth, &version, &chosen)
        .await
        .unwrap();
    println!("installed: {installed:?}");
    let updates = installer
        .manage()
        .content_updates(&modrinth, true, ReleaseLevel::Release)
        .await
        .unwrap();
    println!("updates: {updates:?}");
    let record = std::fs::read_to_string(instance.folder().join("added.json")).unwrap();
    println!("added.json: {record}");
}

/// The second half: switches `LAUNCHER_LIVE_SWITCH` back on and removes what `live_switch_off_and_add` installed (`LAUNCHER_LIVE_REMOVE`, paths separated by `;`).
#[tokio::test]
#[ignore = "touches the dev instance: LAUNCHER_LIVE_ROOT, LAUNCHER_LIVE_SWITCH and LAUNCHER_LIVE_REMOVE set, --nocapture"]
async fn live_switch_on_and_remove() {
    let (installers, instance) = live_installer().await;
    let installer = installers.of(&instance);
    let switch = std::env::var("LAUNCHER_LIVE_SWITCH").unwrap();
    installer
        .manage()
        .content_switch(&switch, true)
        .await
        .unwrap();
    println!("switched on {switch}");
    let remove: Vec<String> = std::env::var("LAUNCHER_LIVE_REMOVE")
        .unwrap()
        .split(';')
        .map(str::to_owned)
        .collect();
    for path in &remove {
        let plan = installer.manage().content_remove_plan(path).await.unwrap();
        println!("removing {path}: {plan:?}");
    }
    installer.manage().content_remove(&remove).await.unwrap();
    let record = std::fs::read_to_string(instance.folder().join("added.json"));
    println!("added.json afterwards: {record:?}");
}
