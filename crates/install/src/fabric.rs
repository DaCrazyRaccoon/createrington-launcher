use std::path::{Path, PathBuf};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use tokio::fs;

use crate::{
    download::{write_in_place, Batch, Downloader},
    error::InstallError,
    files::Files,
    hash::Sha1,
    layout::safe_relative,
    loader::{LoaderFamily, LoaderInstall, LoaderMetadata, LoaderPlan, LoaderVersion},
    marker::{self, InstalledFile, Newer, Recorded, Shared, Versioned},
    maven,
    metadata::{fetch_bytes, fetch_bytes_within, fetch_json},
    minecraft::LIBRARIES_DIR,
    mojang::VersionMetadata,
    progress::Progress,
};

const FABRIC_META_URL: &str = "https://meta.fabricmc.net/v2";
const QUILT_META_URL: &str = "https://meta.quiltmc.org/v3";
const METADATA_FILE: &str = "version.json";
/// Where a library lies when its profile entry names no maven.
const MOJANG_LIBRARIES_URL: &str = "https://libraries.minecraft.net/";
const LIBRARY_MAX_BYTES: usize = 64 * 1024 * 1024;

#[derive(Serialize, Deserialize)]
struct FabricRecord {
    files: Vec<InstalledFile>,
}

impl Versioned for FabricRecord {
    const FORMAT: u32 = 1;
}

/// Fabric, or Quilt, which forked from it: both publish a profile per loader version and Minecraft version on a meta server of the same shape.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Family {
    Fabric,
    Quilt,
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
        installed(shared, *self, version, minecraft_version).await
    }

    async fn recorded(
        &self,
        shared: &Path,
        version: &str,
        minecraft_version: &str,
    ) -> Result<Option<Recorded>, InstallError> {
        recorded(shared, *self, version, minecraft_version).await
    }

    fn marker(
        &self,
        shared: &Path,
        version: &str,
        minecraft_version: &str,
    ) -> Result<PathBuf, InstallError> {
        Ok(place(shared, *self, version, minecraft_version)?.marker)
    }

    async fn listed(&self, marker: &Path) -> Result<Option<Shared<Vec<InstalledFile>>>, Newer> {
        let found = marker::read_shared::<FabricRecord>(marker).await?;
        Ok(found.map(|found| found.map(|record| record.files)))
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
        let plan = plan(
            shared,
            downloader,
            source_url,
            *self,
            version,
            minecraft_version,
        )
        .await?;
        Ok(plan.map(|plan| Box::new(plan) as LoaderPlan))
    }
}

/// Quilt's meta server marks no version stable: a version without a pre-release part, like `0.29.2` and unlike `0.30.2-beta.1`, is.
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

/// A library as the profile names it: a maven name and the maven it lies on. Loaders from 0.15 on publish the file's hash and size too.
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

struct Place {
    name: String,
    metadata: PathBuf,
    marker: PathBuf,
}

fn one_name(part: &str) -> Result<(), InstallError> {
    safe_relative(part)
        .filter(|name| name.components().count() == 1)
        .map(|_| ())
        .ok_or(InstallError::UnsafePath)
}

/// A loader version is installed once per Minecraft version: its profile carries the mappings of that version.
fn place(
    shared: &Path,
    family: Family,
    version: &str,
    minecraft_version: &str,
) -> Result<Place, InstallError> {
    one_name(version)?;
    one_name(minecraft_version)?;
    let id = format!("{version}-{minecraft_version}");
    let dir = shared.join(family.id());
    Ok(Place {
        name: format!("{}/{id}", family.id()),
        metadata: dir.join(&id).join(METADATA_FILE),
        marker: dir.join(format!("{id}.json")),
    })
}

fn name(family: Family, version: &str, minecraft_version: &str) -> String {
    format!(
        "{} {version} for Minecraft {minecraft_version}",
        family.title()
    )
}

async fn installed(
    shared: &Path,
    family: Family,
    version: &str,
    minecraft_version: &str,
) -> Result<Option<LoaderMetadata>, InstallError> {
    let place = place(shared, family, version, minecraft_version)?;
    let Some(found) = marker::read_shared::<FabricRecord>(&place.marker).await? else {
        return Ok(None);
    };
    if !marker::files_in_place(shared, found.record.files).await {
        log::warn!(
            "{} has lost files",
            name(family, version, minecraft_version)
        );
        marker::discard(&place.marker, found.newer).await?;
        return Ok(None);
    }
    let Ok(stored) = fs::read(&place.metadata).await else {
        return marker::unusable(found.newer);
    };
    match serde_json::from_slice(&stored) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) => {
            log::warn!(
                "the stored metadata of {} is unreadable: {error}",
                name(family, version, minecraft_version)
            );
            marker::unusable(found.newer)
        }
    }
}

async fn recorded(
    shared: &Path,
    family: Family,
    version: &str,
    minecraft_version: &str,
) -> Result<Option<Recorded>, InstallError> {
    let place = place(shared, family, version, minecraft_version)?;
    let found = marker::read_shared::<FabricRecord>(&place.marker).await?;
    Ok(found.map(|found| Recorded {
        name: name(family, version, minecraft_version),
        base: shared.to_owned(),
        marker: place.marker,
        files: found.record.files,
        newer: found.newer,
    }))
}

/// The loader versions the meta server publishes for Minecraft `minecraft_version`, the stable ones first and each group the newest first: every version it lists, since a loader version runs on any Minecraft version the server has mappings for, and none when it has no mappings for this one.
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

/// Whether the meta server has mappings for this Minecraft version: without them no loader version runs on it. Fabric answers an empty list for a version it does not know, Quilt that it has no such page.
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

/// Everything a Fabric or Quilt version still needs, worked out before the first library is downloaded.
struct FabricPlan {
    name: String,
    batch: Batch,
    metadata_path: PathBuf,
    metadata: Vec<u8>,
    marker: PathBuf,
    record: FabricRecord,
}

/// `None` when the meta server has no mappings for this Minecraft version. The profile it builds is stored in the form Minecraft's own metadata has, so the launch reads both alike. Quilt's profile publishes no hashes: each library is hashed by the one next to it on its maven.
async fn plan(
    shared: &Path,
    downloader: &Downloader,
    meta_url: &str,
    family: Family,
    version: &str,
    minecraft_version: &str,
) -> Result<Option<FabricPlan>, InstallError> {
    let place = place(shared, family, version, minecraft_version)?;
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

    files.installed.push(InstalledFile {
        path: format!("{}/{METADATA_FILE}", place.name),
        size: stored.len() as u64,
        sha1: Sha1::of(&stored),
    });
    Ok(Some(FabricPlan {
        name: name(family, version, minecraft_version),
        batch: Batch::new(files.downloads),
        metadata_path: place.metadata,
        metadata: stored,
        marker: place.marker,
        record: FabricRecord {
            files: files.installed,
        },
    }))
}

/// The size and hash of a library whose profile entry publishes no size: the hash is `published` when the entry has one, else the one that lies next to the file on its maven, and the file is brought into place right away, which tells its size.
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

/// The hash a maven publishes next to a file. A maven that answers with something else leaves the file without a hash to match.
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
    /// Fabric and Quilt need no program: their libraries are downloaded into place.
    async fn install(
        self,
        downloader: &Downloader,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        downloader.run(self.batch, progress).await?;
        write_in_place(&self.metadata_path, &self.metadata)
            .await
            .map_err(InstallError::Disk)?;
        marker::write(&self.marker, &self.record)
            .await
            .map_err(InstallError::Disk)?;
        log::info!("installed {}", self.name);
        Ok(())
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
