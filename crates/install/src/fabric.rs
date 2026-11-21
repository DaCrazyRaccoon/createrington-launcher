use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde::Deserialize;
use serde_json::{json, Value};
use tokio::fs;

use crate::{
    download::{write_in_place, Batch, Downloader},
    error::InstallError,
    files::Files,
    hash::Sha1,
    layout::single_name,
    loader::{LoaderFamily, LoaderInstall, LoaderMetadata, LoaderPlan, LoaderVersion},
    marker::Recorded,
    maven,
    metadata::{fetch_bytes, fetch_bytes_within, fetch_json},
    minecraft::LIBRARIES_DIR,
    mojang::VersionMetadata,
    part::{self, FilesRecord, Place},
    progress::Progress,
};

const FABRIC_META_URL: &str = "https://meta.fabricmc.net/v2";
const QUILT_META_URL: &str = "https://meta.quiltmc.org/v3";
const MOJANG_LIBRARIES_URL: &str = "https://libraries.minecraft.net/";
const LIBRARY_MAX_BYTES: usize = 64 * 1024 * 1024;

/// Fabric, or Quilt, which forked from it: both publish a profile per loader version and Minecraft version on a meta server of the same shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Family {
    Fabric,
    Quilt,
}

impl Family {
    fn build<'a>(self, version: &'a str, minecraft_version: &'a str) -> Build<'a> {
        Build {
            family: self,
            version,
            minecraft_version,
        }
    }
}

#[async_trait]
impl LoaderFamily for Family {
    fn title(&self) -> &'static str {
        match self {
            Self::Fabric => "Fabric",
            Self::Quilt => "Quilt",
        }
    }

    fn id(&self) -> &'static str {
        match self {
            Self::Fabric => "fabric",
            Self::Quilt => "quilt",
        }
    }

    fn source_url(&self) -> &'static str {
        match self {
            Self::Fabric => FABRIC_META_URL,
            Self::Quilt => QUILT_META_URL,
        }
    }

    async fn installed(
        &self,
        shared: &Path,
        version: &str,
        minecraft_version: &str,
    ) -> Result<Option<LoaderMetadata>, InstallError> {
        installed(shared, &self.build(version, minecraft_version)).await
    }

    async fn recorded(
        &self,
        shared: &Path,
        version: &str,
        minecraft_version: &str,
    ) -> Result<Option<Recorded>, InstallError> {
        recorded(shared, &self.build(version, minecraft_version)).await
    }

    fn marker(
        &self,
        shared: &Path,
        version: &str,
        minecraft_version: &str,
    ) -> Result<PathBuf, InstallError> {
        Ok(place(shared, &self.build(version, minecraft_version))?.marker)
    }

    async fn versions(
        &self,
        downloader: &Downloader,
        source_url: &str,
        minecraft_version: &str,
    ) -> Result<Vec<LoaderVersion>, InstallError> {
        versions(downloader, source_url, minecraft_version).await
    }

    async fn plan(
        &self,
        shared: &Path,
        downloader: &Downloader,
        source_url: &str,
        version: &str,
        minecraft_version: &str,
        _minecraft: &VersionMetadata,
        _progress: &Progress,
    ) -> Result<Option<LoaderPlan>, InstallError> {
        let build = self.build(version, minecraft_version);
        let plan = plan(shared, downloader, source_url, &build).await?;
        Ok(plan.map(|plan| Box::new(plan) as LoaderPlan))
    }
}

#[derive(Deserialize)]
struct ListedVersion {
    version: String,
    #[serde(default)]
    stable: Option<bool>,
}

#[derive(Deserialize)]
struct Profile {
    #[serde(rename = "inheritsFrom")]
    inherits_from: String,
    libraries: Vec<ProfileLibrary>,
}

#[derive(Deserialize)]
struct ProfileLibrary {
    name: String,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    sha1: Option<Sha1>,
    #[serde(default)]
    size: Option<u64>,
}

#[derive(Debug, Clone, Copy)]
struct Build<'a> {
    family: Family,
    version: &'a str,
    minecraft_version: &'a str,
}

impl Build<'_> {
    fn name(&self) -> String {
        format!(
            "{} {} for Minecraft {}",
            self.family.title(),
            self.version,
            self.minecraft_version
        )
    }
}

fn place(shared: &Path, build: &Build) -> Result<Place, InstallError> {
    let Build {
        family,
        version,
        minecraft_version,
    } = build;
    single_name(version).ok_or(InstallError::UnsafePath)?;
    single_name(minecraft_version).ok_or(InstallError::UnsafePath)?;
    Place::of(
        shared,
        family.id(),
        &format!("{version}-{minecraft_version}"),
    )
}

async fn installed(
    shared: &Path,
    build: &Build<'_>,
) -> Result<Option<LoaderMetadata>, InstallError> {
    let place = place(shared, build)?;
    part::installed_metadata(&build.name(), shared, &place, |stored| {
        serde_json::from_slice(stored)
    })
    .await
}

async fn recorded(shared: &Path, build: &Build<'_>) -> Result<Option<Recorded>, InstallError> {
    part::recorded::<FilesRecord>(build.name(), shared, place(shared, build)?.marker).await
}

async fn versions(
    downloader: &Downloader,
    meta_url: &str,
    minecraft_version: &str,
) -> Result<Vec<LoaderVersion>, InstallError> {
    if !has_mappings(downloader, meta_url, minecraft_version).await? {
        return Ok(Vec::new());
    }
    let listed: Vec<ListedVersion> =
        fetch_json(downloader, &format!("{meta_url}/versions/loader"), None).await?;
    let mut listed: Vec<LoaderVersion> = listed
        .into_iter()
        .map(|listed| LoaderVersion {
            stable: listed
                .stable
                .unwrap_or_else(|| !listed.version.contains('-')),
            version: listed.version,
        })
        .collect();
    listed.sort_by_key(|loader| !loader.stable);
    Ok(listed)
}

async fn has_mappings(
    downloader: &Downloader,
    meta_url: &str,
    minecraft_version: &str,
) -> Result<bool, InstallError> {
    let url = format!("{meta_url}/versions/intermediary/{minecraft_version}");
    match fetch_json::<Vec<Value>>(downloader, &url, None).await {
        Ok(mappings) => Ok(!mappings.is_empty()),
        Err(InstallError::Service { status: 404 }) => Ok(false),
        Err(error) => Err(error),
    }
}

struct FabricPlan {
    name: String,
    batch: Batch,
    place: Place,
    metadata: Vec<u8>,
    record: FilesRecord,
}

async fn plan(
    shared: &Path,
    downloader: &Downloader,
    meta_url: &str,
    build: &Build<'_>,
) -> Result<Option<FabricPlan>, InstallError> {
    let place = place(shared, build)?;
    let Build {
        family,
        version,
        minecraft_version,
    } = *build;
    let url = format!("{meta_url}/versions/loader/{minecraft_version}/{version}/profile/json");
    let bytes = match fetch_bytes(downloader, &url, None).await {
        Ok(bytes) => bytes,
        Err(InstallError::Service { status: 400 | 404 }) => {
            return match has_mappings(downloader, meta_url, minecraft_version).await? {
                true => Err(InstallError::UnknownLoader(format!(
                    "{} {version}",
                    family.title()
                ))),
                false => Ok(None),
            };
        }
        Err(error) => return Err(error),
    };
    let mut json: Value = serde_json::from_slice(&bytes).map_err(InstallError::Response)?;
    let profile: Profile = serde_json::from_value(json.clone()).map_err(InstallError::Response)?;
    if profile.inherits_from != minecraft_version {
        return Ok(None);
    }

    let mut files = Files::new(shared);
    let mut libraries = Vec::with_capacity(profile.libraries.len());
    for library in profile.libraries {
        let below = maven::artifact_path(&library.name).ok_or(InstallError::UnsafePath)?;
        let base = library.url.as_deref().unwrap_or(MOJANG_LIBRARIES_URL);
        let url = format!("{}/{below}", base.trim_end_matches('/'));
        let path = format!("{LIBRARIES_DIR}/{below}");
        if files.lists(&path) {
            log::warn!(
                "{} is listed more than once, the first one is used",
                library.name
            );
            continue;
        }
        let (size, sha1) = match (library.size, library.sha1) {
            (Some(size), Some(sha1)) => (size, sha1),
            (_, published) => {
                let target = shared.join(&path);
                fetch_library(downloader, &url, &target, &library.name, published).await?
            }
        };
        libraries.push(json!({
            "name": library.name,
            "downloads": {"artifact": {"path": below, "url": url, "size": size, "sha1": sha1}},
        }));
        files.add(path, url, size, sha1)?;
    }
    json["libraries"] = Value::Array(libraries);
    let stored = serde_json::to_vec(&json).map_err(InstallError::Response)?;
    serde_json::from_slice::<LoaderMetadata>(&stored).map_err(InstallError::Response)?;

    files.installed.push(place.metadata_file(&stored));
    Ok(Some(FabricPlan {
        name: build.name(),
        batch: Batch::new(files.downloads),
        place,
        metadata: stored,
        record: FilesRecord {
            files: files.installed,
        },
    }))
}

async fn fetch_library(
    downloader: &Downloader,
    url: &str,
    target: &Path,
    name: &str,
    published: Option<Sha1>,
) -> Result<(u64, Sha1), InstallError> {
    let sha1 = match published {
        Some(sha1) => sha1,
        None => hash_next_to(downloader, url, name).await?,
    };
    if matches!(Sha1::of_file(target).await, Ok(found) if found == sha1) {
        let found = fs::metadata(target).await.map_err(InstallError::Disk)?;
        return Ok((found.len(), sha1));
    }
    let bytes = fetch_bytes_within(downloader, url, Some(sha1), LIBRARY_MAX_BYTES).await?;
    write_in_place(target, &bytes)
        .await
        .map_err(InstallError::Disk)?;
    Ok((bytes.len() as u64, sha1))
}

async fn hash_next_to(
    downloader: &Downloader,
    url: &str,
    name: &str,
) -> Result<Sha1, InstallError> {
    let published = fetch_bytes(downloader, &format!("{url}.sha1"), None).await?;
    String::from_utf8_lossy(&published)
        .trim()
        .parse()
        .map_err(|_| {
            log::error!("the published hash of {name} is not a hash");
            InstallError::Mismatch
        })
}

impl FabricPlan {
    async fn install(
        self,
        downloader: &Downloader,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        downloader.run(self.batch, progress).await?;
        part::finish(&self.name, &self.place, &self.metadata, &self.record).await
    }
}

#[async_trait]
impl LoaderInstall for FabricPlan {
    fn size(&self) -> u64 {
        self.batch.size()
    }

    async fn install(
        self: Box<Self>,
        downloader: &Downloader,
        _java: &Path,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        (*self).install(downloader, progress).await
    }
}

#[cfg(test)]
pub(crate) mod tests;
