use std::{io, path::Path};

use launcher_api::{
    ContentFile, ContentFilters, ContentKind, ContentLoader, ContentPage, ContentQuery,
    ContentTarget, Pagination, Project, ProjectHit, ProjectSource, CONTENT_MAX_PAGE_SIZE,
};
use launcher_content::{ContentSource, HashedFile, Modrinth, PackFit, ProjectDetails};
use serde::Serialize;

use crate::{
    download::{ContentDownloadError, Hosts},
    error::{with_causes, InstallError},
    hash::{self, Sha1},
    installers::Installers,
    instance::{Instance, InstanceId, InstanceProject, Origin},
    kept::KeptPack,
    mojang::Releases,
    pack,
    versions::{PackVersion, PackVersions, ReleaseGame},
};

/// What a pack file whose index names no pack is called.
const UNNAMED_PACK: &str = "Modpack";

/// One page of the modpacks of a site this launcher can install, each marked with the instance that already holds its pack.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PackHits {
    pub projects: Vec<PackHit>,
    pub pagination: Pagination,
}

/// A modpack a search found, and the instance made from it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PackHit {
    #[serde(flatten)]
    pub hit: ProjectHit,
    /// The first instance made from this pack, when one exists.
    pub instance: Option<InstanceId>,
}

/// What a pack file says of itself, for the player to see before the file becomes an instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct PackFilePreview {
    /// Whose format the file is in: Modrinth's, or CurseForge's.
    pub site: ProjectSource,
    pub name: String,
    pub version: String,
    pub game: ReleaseGame,
    /// How many files the pack brings for the game on this computer.
    pub files: usize,
}

/// A search of a site's modpacks: no target of its own, the fit narrows it.
fn pack_query(text: &str, filters: ContentFilters, page: ContentPage) -> ContentQuery {
    ContentQuery {
        text: text.to_owned(),
        kind: ContentKind::Modpack,
        target: ContentTarget::default(),
        filters,
        page,
    }
}

/// The first instance made from the modpack with this project ID on `site`.
fn instance_of_pack<'a>(
    instances: &'a [Instance],
    site: &ProjectSource,
    project_id: &str,
) -> Option<&'a Instance> {
    instances.iter().find(|instance| {
        matches!(
            instance.origin.pack_site(),
            Some((of, Some(id))) if of == *site && id == project_id
        )
    })
}

/// The origin of an instance for the modpack `project_id` on `site`, as version `version_id` of it. `ContentNotFound` for a site this launcher takes no packs from.
fn pack_origin(
    site: ProjectSource,
    project_id: Option<String>,
    version_id: Option<String>,
) -> Result<Origin, InstallError> {
    match site {
        ProjectSource::Modrinth => Ok(Origin::Modrinth {
            project_id,
            version_id,
        }),
        ProjectSource::Curseforge => Ok(Origin::Curseforge {
            project_id,
            file_id: version_id,
        }),
        other @ ProjectSource::Other(_) => Err(InstallError::ContentNotFound(other)),
    }
}

/// What a modpack has to run on for this launcher to install it: NeoForge, Forge, Fabric or Quilt, on one of these releases.
pub(crate) fn pack_fit_of(releases: &Releases) -> PackFit {
    PackFit {
        loaders: vec![
            ContentLoader::Neoforge,
            ContentLoader::Forge,
            ContentLoader::Fabric,
            ContentLoader::Quilt,
        ],
        minecraft_versions: releases.offered().to_vec(),
    }
}

/// Whether `file` names the loader and the Minecraft version of `target`, each when the target has one.
pub(crate) fn fits_target(file: &ContentFile, target: &ContentTarget) -> bool {
    target
        .loader
        .as_ref()
        .is_none_or(|loader| file.loaders.contains(loader))
        && target
            .minecraft_version
            .as_ref()
            .is_none_or(|version| file.game_versions.contains(version))
}

/// The newest version of the modpack with this ID on `site` that fits `target` and `within`, read page by page as the site lists them, the newest first. `None` when the pack has none.
pub(crate) async fn newest_fitting(
    site: &impl ContentSource,
    project_id: &str,
    target: &ContentTarget,
    within: impl Fn(&ContentFile) -> bool,
) -> Result<Option<ContentFile>, InstallError> {
    let mut page = ContentPage {
        page: 0,
        limit: CONTENT_MAX_PAGE_SIZE,
    };
    loop {
        let listed = site.files(project_id, target, page).await?;
        let found = listed
            .files
            .into_iter()
            .find(|file| fits_target(file, target) && within(file));
        if found.is_some() {
            return Ok(found);
        }
        page.page += 1;
        if page.page >= listed.pagination.total_pages {
            return Ok(None);
        }
    }
}

/// `name` without the space around it, when anything is left.
fn named(name: &str) -> Option<String> {
    match name.trim() {
        "" => None,
        name => Some(name.to_owned()),
    }
}

/// The modpacks of the sites this launcher installs from: searched and listed, and made into instances from a version a site serves or a pack file the player has.
#[derive(Clone, Copy)]
pub struct PackCatalog<'a> {
    installers: &'a Installers,
}

impl<'a> PackCatalog<'a> {
    pub(crate) fn new(installers: &'a Installers) -> Self {
        Self { installers }
    }

    /// One page of the modpacks on `site` this launcher can install that match `text`, narrowed by `filters`; without a sort, the most downloaded first when `text` is empty. Each is marked with the instance that already holds its pack.
    pub async fn search_packs(
        self,
        site: &impl ContentSource,
        text: &str,
        filters: ContentFilters,
        page: ContentPage,
    ) -> Result<PackHits, InstallError> {
        let fit = self.installers.pack_fit().await?;
        let found = site
            .search_packs(&pack_query(text, filters, page), &fit)
            .await?;
        let instances = self.installers.shared.instances.list().await?;
        let of = site.site();
        let projects = found
            .projects
            .into_iter()
            .map(|hit| {
                let instance = instance_of_pack(&instances, &of, &hit.project.id)
                    .map(|instance| instance.id.clone());
                PackHit { hit, instance }
            })
            .collect();
        Ok(PackHits {
            projects,
            pagination: found.pagination,
        })
    }

    /// How many modpacks `search_packs` would find, as the site counts them.
    pub async fn count_packs(
        self,
        site: &impl ContentSource,
        text: &str,
        filters: ContentFilters,
    ) -> Result<u32, InstallError> {
        let fit = self.installers.pack_fit().await?;
        let query = pack_query(text, filters, ContentPage::default());
        Ok(site.count_packs(&query, &fit).await?)
    }

    /// Everything `site` tells about the modpack with this ID. `ContentNotFound` for a project that is not a modpack.
    pub async fn pack_details(
        self,
        site: &impl ContentSource,
        project_id: &str,
    ) -> Result<ProjectDetails, InstallError> {
        let details = site.project_details(project_id).await?;
        if details.project.kind != ContentKind::Modpack {
            return Err(InstallError::ContentNotFound(site.site()));
        }
        Ok(details)
    }

    /// One page of the versions of the modpack with this ID on `site`, newest first, each marked whether this launcher installs it, naming the version an instance of the pack holds.
    pub async fn pack_versions(
        self,
        site: &impl ContentSource,
        project_id: &str,
        page: ContentPage,
    ) -> Result<PackVersions, InstallError> {
        let fit = self.installers.pack_fit().await?;
        let listed = site
            .files(project_id, &ContentTarget::default(), page)
            .await?;
        let instances = self.installers.shared.instances.list().await?;
        let held = instance_of_pack(&instances, &site.site(), project_id)
            .and_then(|instance| instance.origin.pack_version_id().map(str::to_owned));
        let files = listed
            .files
            .into_iter()
            .map(|file| PackVersion {
                fits: fit.fits(&file),
                file,
            })
            .collect();
        Ok(PackVersions {
            files,
            pagination: listed.pagination,
            held,
            newest: None,
        })
    }

    /// The newest version of the modpack with this ID on `site` that this launcher installs, on `loader` and `minecraft_version` when they are given. `PackUnfit` when the pack has none.
    pub async fn pack_newest(
        self,
        site: &impl ContentSource,
        project_id: &str,
        loader: Option<ContentLoader>,
        minecraft_version: Option<String>,
    ) -> Result<ContentFile, InstallError> {
        let fit = self.installers.pack_fit().await?;
        let target = ContentTarget {
            minecraft_version,
            loader,
        };
        newest_fitting(site, project_id, &target, |file| fit.fits(file))
            .await?
            .ok_or(InstallError::PackUnfit)
    }

    /// A new instance for the modpack version with this ID on `site`, named and described after its project as `import_pack_file` names one the site knows. The instance is made first and the version's pack file is downloaded straight into it as the instance's run: listed among the downloads with its size and progress and cancellable. The file is checked against the hash the site publishes and read as a pack; a download that fails, is cancelled or brings no pack takes the instance away again, and one the launcher does not see the end of is removed at the next start. `PackUnfit` for a version this launcher does not install, `ContentNotFound` for a file of something other than a modpack, and `ContentManual` for a pack zip its author does not let a launcher download: the player downloads it from its page and imports it.
    pub async fn add_pack_version(
        self,
        site: &impl ContentSource,
        version_id: &str,
    ) -> Result<Instance, InstallError> {
        let file = site.file(version_id).await?;
        if !self.installers.pack_fit().await?.fits(&file) {
            return Err(InstallError::PackUnfit);
        }
        let hosts = Hosts::of(Some(&file.download.served_by));
        if file.download.url.is_none() || hosts == Hosts::Unknown {
            return Err(InstallError::content_download(
                &file,
                ContentDownloadError::Manual,
            ));
        }
        let project = site
            .projects(&[&file.project_id])
            .await?
            .into_iter()
            .next()
            .filter(|project| project.kind == ContentKind::Modpack)
            .ok_or(InstallError::ContentNotFound(site.site()))?;
        let name = named(&project.name).unwrap_or_else(|| UNNAMED_PACK.to_owned());
        let described = InstanceProject {
            name: name.clone(),
            summary: project.summary,
            icon_url: project.icon_url,
            url: project.url,
        };
        let origin = pack_origin(site.site(), Some(project.id), Some(file.id.clone()))?;
        let instance = self
            .installers
            .shared
            .instances
            .create_pack(&name, origin, Some(described))
            .await?;
        let adding = instance.folder().join(pack::ADDING_FILE);
        let fetched = match tokio::fs::write(&adding, b"").await {
            Ok(()) => {
                self.installers
                    .of(&instance)
                    .versions()
                    .fetch_pack_file(&file)
                    .await
            }
            Err(error) => Err(InstallError::Disk(error)),
        };
        let fetched = fetched.and(
            tokio::fs::remove_file(&adding)
                .await
                .map_err(InstallError::Disk),
        );
        if let Err(error) = fetched {
            if let Err(removal) = self.installers.remove(&instance).await {
                log::warn!(
                    "the instance {} that got no pack file stays: {}",
                    instance.id,
                    with_causes(&removal)
                );
            }
            return Err(error);
        }
        log::info!(
            "the instance {} holds version {} of {} from {}",
            instance.id,
            file.id,
            name,
            site.site().name()
        );
        Ok(instance)
    }

    /// What the pack file at `path` holds, read the way `import_pack_file` reads it, with the same refusals.
    pub async fn peek_pack_file(self, path: &Path) -> Result<PackFilePreview, InstallError> {
        let kept = KeptPack::read(path).await?;
        Ok(PackFilePreview {
            site: kept.site(),
            game: ReleaseGame::of_game(kept.game()),
            files: kept.file_count(),
            name: kept.name().to_owned(),
            version: kept.version().to_owned(),
        })
    }

    /// A new instance for the modpack in the pack file at `path`, with a copy of the file. The file is read first, so one that is not a pack, or a pack this launcher cannot install, makes no instance. The site whose format the file is in is asked which modpack the file is, by its hash: Modrinth for a Modrinth pack, `curseforge` for a CurseForge zip. A known one names the instance after its project and keeps the project's summary, icon and page; one the site does not know is named as the file names itself and has no IDs. The site not answering at all is an error, and the player can try again.
    pub async fn import_pack_file(
        self,
        path: &Path,
        modrinth: &Modrinth,
        curseforge: &impl ContentSource,
    ) -> Result<Instance, InstallError> {
        let kept = KeptPack::read(path).await?;
        let known = match &kept {
            KeptPack::Modrinth(_) => {
                let sha1 = Sha1::of_file(path).await.map_err(InstallError::Disk)?;
                modrinth.pack_of(&sha1.to_string()).await?.map(|pack| {
                    let project = Project {
                        source: ProjectSource::Modrinth,
                        id: pack.project_id,
                        slug: String::new(),
                        kind: ContentKind::Modpack,
                        name: pack.name,
                        summary: pack.summary,
                        author: None,
                        icon_url: pack.icon_url,
                        url: pack.url,
                        latest_files: Vec::new(),
                    };
                    (project, pack.version_id)
                })
            }
            KeptPack::Curseforge(_) => {
                let hashed = path.to_owned();
                let (sha1, fingerprint) =
                    tokio::task::spawn_blocking(move || hash::hashes_of(&hashed))
                        .await
                        .map_err(|error| InstallError::Disk(io::Error::other(error)))?
                        .map_err(InstallError::Disk)?;
                let hashed = HashedFile {
                    sha1: sha1.to_string(),
                    fingerprint,
                };
                curseforge
                    .identify(&[hashed])
                    .await?
                    .into_iter()
                    .find(|found| found.project.kind == ContentKind::Modpack)
                    .map(|found| (found.project, found.file.id))
            }
        };
        self.import_pack(path, kept, known).await
    }

    /// The instance for the pack file at `path`, read as `kept`: named and described after `known`, the project and version ID its site answered, when the site knows the file, after the file otherwise.
    async fn import_pack(
        self,
        path: &Path,
        kept: KeptPack,
        known: Option<(Project, String)>,
    ) -> Result<Instance, InstallError> {
        let site = kept.site();
        let (name, origin, project) = match known {
            Some((pack, version_id)) => {
                let name = named(&pack.name)
                    .or_else(|| named(kept.name()))
                    .unwrap_or_else(|| UNNAMED_PACK.to_owned());
                let project = InstanceProject {
                    name: name.clone(),
                    summary: pack.summary,
                    icon_url: pack.icon_url,
                    url: pack.url,
                };
                let origin = pack_origin(site, Some(pack.id), Some(version_id))?;
                (name, origin, Some(project))
            }
            None => {
                log::info!(
                    "{} does not know the pack file, the instance is named as the file names itself",
                    site.name()
                );
                let name = named(kept.name()).unwrap_or_else(|| UNNAMED_PACK.to_owned());
                (name, pack_origin(site, None, None)?, None)
            }
        };
        let instance = self
            .installers
            .shared
            .instances
            .create_pack(&name, origin, project)
            .await?;
        let kept = instance.folder().join(kept.file_name());
        if let Err(error) = tokio::fs::copy(path, &kept).await {
            log::error!(
                "could not copy the pack file to {}: {error}",
                kept.display()
            );
            if let Err(removal) = tokio::fs::remove_dir_all(instance.folder()).await {
                log::warn!(
                    "the folder {} of the instance that got no pack file stays: {removal}",
                    instance.folder().display()
                );
            }
            return Err(InstallError::Disk(error));
        }
        log::info!(
            "the instance {} holds the pack file {} as {}",
            instance.id,
            path.display(),
            name
        );
        Ok(instance)
    }
}
