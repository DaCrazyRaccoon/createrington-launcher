use std::{fmt, path::Path};

use serde::{Deserialize, Serialize};

use crate::{
    download::Downloader,
    error::InstallError,
    fabric::{self, FabricPlan},
    marker::Recorded,
    mojang::{Arguments, Library, VersionMetadata},
    neoforge::{self, NeoForgePlan},
    progress::Progress,
};

const NEOFORGE_PREFIX: &str = "neoforge-";
const FABRIC_PREFIX: &str = "fabric-";

/// The mod loader a pack runs on, with its version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loader {
    NeoForge(String),
    Fabric(String),
}

impl Loader {
    /// Reads the name a CurseForge pack manifest gives its loader, like `neoforge-21.1.249` or `fabric-0.16.5`. A loader this launcher does not install is an error, so it is never taken for a pack without a loader.
    pub fn parse(id: &str) -> Result<Self, InstallError> {
        let (prefix, loader): (&str, fn(String) -> Self) = match id {
            _ if id.starts_with(NEOFORGE_PREFIX) => (NEOFORGE_PREFIX, Self::NeoForge),
            _ if id.starts_with(FABRIC_PREFIX) => (FABRIC_PREFIX, Self::Fabric),
            _ => return Err(InstallError::UnsupportedLoader(id.to_owned())),
        };
        id.strip_prefix(prefix)
            .filter(|version| is_version(version))
            .map(|version| loader(version.to_owned()))
            .ok_or_else(|| InstallError::UnsupportedLoader(id.to_owned()))
    }

    pub fn kind(&self) -> LoaderKind {
        match self {
            Self::NeoForge(_) => LoaderKind::NeoForge,
            Self::Fabric(_) => LoaderKind::Fabric,
        }
    }

    /// The name a CurseForge pack manifest gives the loader, which `parse` reads back.
    pub fn id(&self) -> String {
        match self {
            Self::NeoForge(version) => format!("{NEOFORGE_PREFIX}{version}"),
            Self::Fabric(version) => format!("{FABRIC_PREFIX}{version}"),
        }
    }
}

fn is_version(version: &str) -> bool {
    version.starts_with(|first: char| first.is_ascii_digit())
        && version
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || b".-_+".contains(&byte))
}

/// What an instance runs: a Minecraft version, plain or with the loader that builds on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct GameVersion {
    pub minecraft: String,
    pub loader: Option<Loader>,
}

impl GameVersion {
    /// `loader` is the name a pack manifest gives the loader, `None` for plain Minecraft.
    pub(crate) fn parse(minecraft: &str, loader: Option<&str>) -> Result<Self, InstallError> {
        Ok(Self {
            minecraft: minecraft.to_owned(),
            loader: loader.map(Loader::parse).transpose()?,
        })
    }
}

impl fmt::Display for GameVersion {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.loader {
            Some(loader) => write!(formatter, "Minecraft {} with {loader}", self.minecraft),
            None => write!(formatter, "Minecraft {}", self.minecraft),
        }
    }
}

/// Which mod loader a release runs on, without its version.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum LoaderKind {
    NeoForge,
    Fabric,
}

impl fmt::Display for Loader {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NeoForge(version) => write!(formatter, "NeoForge {version}"),
            Self::Fabric(version) => write!(formatter, "Fabric {version}"),
        }
    }
}

pub(crate) struct LoaderSources {
    pub neoforge_maven_url: String,
    pub fabric_meta_url: String,
}

impl Default for LoaderSources {
    fn default() -> Self {
        Self {
            neoforge_maven_url: neoforge::MAVEN_URL.into(),
            fabric_meta_url: fabric::META_URL.into(),
        }
    }
}

/// What an installed loader changes about the launch of the Minecraft version it builds on.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct LoaderMetadata {
    pub id: String,
    pub inherits_from: String,
    pub main_class: String,
    #[serde(default)]
    pub arguments: Arguments,
    #[serde(default)]
    pub libraries: Vec<Library>,
}

fn mismatch(loader: &Loader, minecraft_version: &str) -> InstallError {
    InstallError::LoaderMismatch {
        loader: loader.to_string(),
        minecraft: minecraft_version.to_owned(),
    }
}

/// The metadata of a loader that is completely installed and still has all its files, read from disk.
pub(crate) async fn installed(
    shared: &Path,
    loader: &Loader,
    minecraft_version: &str,
) -> Result<Option<LoaderMetadata>, InstallError> {
    let metadata = match loader {
        Loader::NeoForge(version) => neoforge::installed(shared, version).await?,
        Loader::Fabric(version) => fabric::installed(shared, version, minecraft_version).await?,
    };
    match metadata {
        Some(metadata) if metadata.inherits_from != minecraft_version => {
            Err(mismatch(loader, minecraft_version))
        }
        metadata => Ok(metadata),
    }
}

pub(crate) async fn recorded(
    shared: &Path,
    loader: &Loader,
    minecraft_version: &str,
) -> Result<Option<Recorded>, InstallError> {
    match loader {
        Loader::NeoForge(version) => neoforge::recorded(shared, version).await,
        Loader::Fabric(version) => fabric::recorded(shared, version, minecraft_version).await,
    }
}

/// Everything a loader still needs, worked out before the first file is downloaded.
pub(crate) enum LoaderPlan {
    NeoForge(NeoForgePlan),
    Fabric(FabricPlan),
}

pub(crate) async fn plan(
    shared: &Path,
    downloader: &Downloader,
    sources: &LoaderSources,
    loader: &Loader,
    minecraft_version: &str,
    minecraft: &VersionMetadata,
) -> Result<LoaderPlan, InstallError> {
    match loader {
        Loader::NeoForge(version) => {
            let plan = neoforge::plan(
                shared,
                downloader,
                &sources.neoforge_maven_url,
                version,
                minecraft_version,
                minecraft,
            )
            .await?;
            Ok(LoaderPlan::NeoForge(
                plan.ok_or_else(|| mismatch(loader, minecraft_version))?,
            ))
        }
        Loader::Fabric(version) => {
            let plan = fabric::plan(
                shared,
                downloader,
                &sources.fabric_meta_url,
                version,
                minecraft_version,
            )
            .await?;
            Ok(LoaderPlan::Fabric(
                plan.ok_or_else(|| mismatch(loader, minecraft_version))?,
            ))
        }
    }
}

impl LoaderPlan {
    pub(crate) fn size(&self) -> u64 {
        match self {
            Self::NeoForge(plan) => plan.size(),
            Self::Fabric(plan) => plan.size(),
        }
    }

    /// `java` is the program of the Java runtime the Minecraft version runs on. NeoForge's installer runs on it, Fabric needs no program.
    pub(crate) async fn install(
        self,
        downloader: &Downloader,
        java: &Path,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        match self {
            Self::NeoForge(plan) => plan.install(downloader, java, progress).await,
            Self::Fabric(plan) => plan.install(downloader, progress).await,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn loader_is_read_from_the_name_a_pack_gives_it() {
        assert_eq!(
            Loader::parse("neoforge-21.1.249").unwrap(),
            Loader::NeoForge("21.1.249".into())
        );
        assert_eq!(
            Loader::parse("neoforge-26.3.0.45-beta").unwrap(),
            Loader::NeoForge("26.3.0.45-beta".into())
        );
        assert_eq!(
            Loader::parse("fabric-0.16.5").unwrap(),
            Loader::Fabric("0.16.5".into())
        );
        assert_eq!(
            Loader::NeoForge("21.1.249".into()).to_string(),
            "NeoForge 21.1.249"
        );
        assert_eq!(Loader::Fabric("0.16.5".into()).to_string(), "Fabric 0.16.5");
        assert_eq!(Loader::Fabric("0.16.5".into()).kind(), LoaderKind::Fabric);
        for id in ["neoforge-21.1.249", "fabric-0.16.5"] {
            assert_eq!(Loader::parse(id).unwrap().id(), id);
        }
        assert_eq!(
            serde_json::to_string(&LoaderKind::Fabric).unwrap(),
            r#""fabric""#
        );
    }

    #[test]
    fn other_loaders_and_unsafe_versions_are_refused_by_name() {
        for id in [
            "",
            "neoforge-",
            "fabric-",
            "forge-52.0.1",
            "quilt-0.26.0",
            "fabric-loader-0.16.5",
            "neoforge-..",
            "neoforge-.",
            "neoforge-../21.1.249",
            r"neoforge-21.1.249\..",
            "neoforge-21.1.249/x",
            "neoforge-21.1.249?x=1",
            "neoforge-21.1 249",
            "neoforge-latest",
            "fabric-../0.16.5",
        ] {
            assert!(
                matches!(Loader::parse(id), Err(InstallError::UnsupportedLoader(name)) if name == id),
                "{id}"
            );
        }
    }
}
