use std::{fmt, path::Path};

use serde::{Deserialize, Serialize};

use crate::{
    download::Downloader,
    error::InstallError,
    fabric::{self, FabricPlan},
    forge::{self, Build, ForgePlan},
    marker::Recorded,
    mojang::{Arguments, Library, VersionMetadata},
    progress::Progress,
};

const NEOFORGE_PREFIX: &str = "neoforge-";
const FORGE_PREFIX: &str = "forge-";
const FABRIC_PREFIX: &str = "fabric-";
const QUILT_PREFIX: &str = "quilt-";

/// The mod loader a pack runs on, with its version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loader {
    NeoForge(String),
    /// Forge's own version, like `47.4.10`, without the Minecraft version its Maven names a build with.
    Forge(String),
    Fabric(String),
    Quilt(String),
}

impl Loader {
    /// Reads the name a CurseForge pack manifest gives its loader, like `neoforge-21.1.249`, `forge-47.4.10`, `fabric-0.16.5` or `quilt-0.29.2`. A loader this launcher does not install is an error, so it is never taken for a pack without a loader. A Forge name that carries the Minecraft version too, like Forge's Maven name `forge-1.20.1-47.4.10`, is refused rather than read as a version.
    pub fn parse(id: &str) -> Result<Self, InstallError> {
        let (prefix, loader): (&str, fn(String) -> Self) = match id {
            _ if id.starts_with(NEOFORGE_PREFIX) => (NEOFORGE_PREFIX, Self::NeoForge),
            _ if id.starts_with(FORGE_PREFIX) => (FORGE_PREFIX, Self::Forge),
            _ if id.starts_with(FABRIC_PREFIX) => (FABRIC_PREFIX, Self::Fabric),
            _ if id.starts_with(QUILT_PREFIX) => (QUILT_PREFIX, Self::Quilt),
            _ => return Err(InstallError::UnsupportedLoader(id.to_owned())),
        };
        id.strip_prefix(prefix)
            .filter(|version| is_version(version))
            .filter(|version| prefix != FORGE_PREFIX || !version.contains('-'))
            .map(|version| loader(version.to_owned()))
            .ok_or_else(|| InstallError::UnsupportedLoader(id.to_owned()))
    }

    pub fn kind(&self) -> LoaderKind {
        match self {
            Self::NeoForge(_) => LoaderKind::NeoForge,
            Self::Forge(_) => LoaderKind::Forge,
            Self::Fabric(_) => LoaderKind::Fabric,
            Self::Quilt(_) => LoaderKind::Quilt,
        }
    }

    /// The loader's own version, like `21.1.249`.
    pub fn version(&self) -> &str {
        match self {
            Self::NeoForge(version)
            | Self::Forge(version)
            | Self::Fabric(version)
            | Self::Quilt(version) => version,
        }
    }

    /// The name a CurseForge pack manifest gives the loader, which `parse` reads back.
    pub fn id(&self) -> String {
        match self {
            Self::NeoForge(version) => format!("{NEOFORGE_PREFIX}{version}"),
            Self::Forge(version) => format!("{FORGE_PREFIX}{version}"),
            Self::Fabric(version) => format!("{FABRIC_PREFIX}{version}"),
            Self::Quilt(version) => format!("{QUILT_PREFIX}{version}"),
        }
    }
}

enum Route<'a> {
    Installer(Build<'a>),
    Meta(fabric::Family, &'a str),
}

fn route<'a>(loader: &'a Loader, minecraft_version: &'a str) -> Route<'a> {
    let (family, version) = match loader {
        Loader::NeoForge(version) => (forge::Family::NeoForge, version),
        Loader::Forge(version) => (forge::Family::Forge, version),
        Loader::Fabric(version) => return Route::Meta(fabric::Family::Fabric, version),
        Loader::Quilt(version) => return Route::Meta(fabric::Family::Quilt, version),
    };
    Route::Installer(Build {
        family,
        version,
        minecraft_version,
    })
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
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LoaderKind {
    NeoForge,
    Forge,
    Fabric,
    Quilt,
}

/// One version of a loader an instance can be made with, as its publisher lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LoaderVersion {
    pub version: String,
    pub stable: bool,
}

impl fmt::Display for Loader {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NeoForge(version) => write!(formatter, "NeoForge {version}"),
            Self::Forge(version) => write!(formatter, "Forge {version}"),
            Self::Fabric(version) => write!(formatter, "Fabric {version}"),
            Self::Quilt(version) => write!(formatter, "Quilt {version}"),
        }
    }
}

pub(crate) struct LoaderSources {
    pub neoforge_maven_url: String,
    pub forge_maven_url: String,
    pub fabric_meta_url: String,
    pub quilt_meta_url: String,
}

impl LoaderSources {
    pub(crate) fn maven_url(&self, family: forge::Family) -> &str {
        match family {
            forge::Family::NeoForge => &self.neoforge_maven_url,
            forge::Family::Forge => &self.forge_maven_url,
        }
    }

    pub(crate) fn meta_url(&self, family: fabric::Family) -> &str {
        match family {
            fabric::Family::Fabric => &self.fabric_meta_url,
            fabric::Family::Quilt => &self.quilt_meta_url,
        }
    }
}

impl Default for LoaderSources {
    fn default() -> Self {
        Self {
            neoforge_maven_url: forge::NEOFORGE_MAVEN_URL.into(),
            forge_maven_url: forge::FORGE_MAVEN_URL.into(),
            fabric_meta_url: fabric::FABRIC_META_URL.into(),
            quilt_meta_url: fabric::QUILT_META_URL.into(),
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
    let metadata = match route(loader, minecraft_version) {
        Route::Installer(build) => forge::installed(shared, &build).await?,
        Route::Meta(family, version) => {
            fabric::installed(shared, family, version, minecraft_version).await?
        }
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
    match route(loader, minecraft_version) {
        Route::Installer(build) => forge::recorded(shared, &build).await,
        Route::Meta(family, version) => {
            fabric::recorded(shared, family, version, minecraft_version).await
        }
    }
}

/// Everything a loader still needs, worked out before the first file is downloaded.
pub(crate) enum LoaderPlan {
    Installer(ForgePlan),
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
    match route(loader, minecraft_version) {
        Route::Installer(build) => {
            let maven_url = sources.maven_url(build.family);
            let plan = forge::plan(shared, downloader, maven_url, &build, minecraft).await?;
            Ok(LoaderPlan::Installer(
                plan.ok_or_else(|| mismatch(loader, minecraft_version))?,
            ))
        }
        Route::Meta(family, version) => {
            let plan = fabric::plan(
                shared,
                downloader,
                sources.meta_url(family),
                family,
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
            Self::Installer(plan) => plan.size(),
            Self::Fabric(plan) => plan.size(),
        }
    }

    /// `java` is the program of the Java runtime the Minecraft version runs on. The installers of Forge and NeoForge run on it, Fabric and Quilt need no program.
    pub(crate) async fn install(
        self,
        downloader: &Downloader,
        java: &Path,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        match self {
            Self::Installer(plan) => plan.install(downloader, java, progress).await,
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
        assert_eq!(
            Loader::parse("forge-47.4.10").unwrap(),
            Loader::Forge("47.4.10".into())
        );
        assert_eq!(Loader::Forge("47.4.10".into()).to_string(), "Forge 47.4.10");
        assert_eq!(Loader::Forge("47.4.10".into()).kind(), LoaderKind::Forge);
        assert_eq!(
            Loader::parse("quilt-0.30.2-beta.1").unwrap(),
            Loader::Quilt("0.30.2-beta.1".into())
        );
        assert_eq!(Loader::Quilt("0.29.2".into()).to_string(), "Quilt 0.29.2");
        assert_eq!(Loader::Quilt("0.29.2".into()).kind(), LoaderKind::Quilt);
        for id in [
            "neoforge-21.1.249",
            "forge-47.4.10",
            "fabric-0.16.5",
            "quilt-0.29.2",
        ] {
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
            "forge-",
            "quilt-",
            "liteloader-1.12.2",
            "quilt-loader-0.29.2",
            "quilt-../0.29.2",
            "forge-1.20.1-47.4.10",
            "forge-47.4.10-beta",
            "forge-../47.4.10",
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
