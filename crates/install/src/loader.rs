use std::{
    collections::HashMap,
    fmt,
    path::{Path, PathBuf},
};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

use crate::{
    download::Downloader,
    error::InstallError,
    fabric, forge,
    marker::{InstalledFile, Newer, Recorded, Shared},
    mojang::{Arguments, Library, VersionMetadata},
    progress::Progress,
};

/// A family of loaders that are named, listed and installed alike: each value of it is one loader, like NeoForge and Forge in `forge::Family`. A new loader is a value of a family that implements this and an entry in `LoaderKind`.
#[async_trait]
pub(crate) trait LoaderFamily: Sync {
    /// The loader's name, like `NeoForge`.
    fn title(&self) -> &'static str;

    /// What a pack manifest puts before the version, like `neoforge` in `neoforge-21.1.249`. Also the loader's folder under the shared one.
    fn id(&self) -> &'static str;

    /// Where the publisher lists the loader's versions and serves its files: the Maven of Forge and NeoForge, the meta server of Fabric and Quilt.
    fn source_url(&self) -> &'static str;

    /// Whether `version`, safe as a file name, is one of the loader's own versions: Forge's Maven names a build with the Minecraft version in front, like `1.20.1-47.4.10`, and that is not one.
    fn is_own_version(&self, _version: &str) -> bool {
        true
    }

    /// The metadata of the loader version, read from disk, when it is completely installed for `minecraft_version` and still has all its files.
    async fn installed(
        &self,
        shared: &Path,
        version: &str,
        minecraft_version: &str,
    ) -> Result<Option<LoaderMetadata>, InstallError>;

    /// The files an install of the loader version for `minecraft_version` recorded, when there was one.
    async fn recorded(
        &self,
        shared: &Path,
        version: &str,
        minecraft_version: &str,
    ) -> Result<Option<Recorded>, InstallError>;

    /// Where the marker of the loader version for `minecraft_version` is, installed or not.
    fn marker(
        &self,
        shared: &Path,
        version: &str,
        minecraft_version: &str,
    ) -> Result<PathBuf, InstallError>;

    /// The files the marker at `marker`, one of this family's, lists relative to the shared folder.
    async fn listed(&self, marker: &Path) -> Result<Option<Shared<Vec<InstalledFile>>>, Newer>;

    /// The versions `source_url` publishes for `minecraft_version`, the stable ones first and each group the newest first.
    async fn versions(
        &self,
        downloader: &Downloader,
        source_url: &str,
        minecraft_version: &str,
    ) -> Result<Vec<LoaderVersion>, InstallError>;

    /// Everything the loader version still needs for `minecraft_version`, worked out before the first file is downloaded. An installer this needs is downloaded here, counted into `progress`. `None` when the version is made for another Minecraft version.
    #[allow(clippy::too_many_arguments)]
    async fn plan(
        &self,
        shared: &Path,
        downloader: &Downloader,
        source_url: &str,
        version: &str,
        minecraft_version: &str,
        minecraft: &VersionMetadata,
        progress: &Progress,
    ) -> Result<Option<LoaderPlan>, InstallError>;
}

/// A planned install of one loader version.
#[async_trait]
pub(crate) trait LoaderInstall: Send {
    /// What the install downloads, in bytes.
    fn size(&self) -> u64;

    /// `java` is the program of the Java runtime the Minecraft version runs on, for a loader whose installer runs on it.
    async fn install(
        self: Box<Self>,
        downloader: &Downloader,
        java: &Path,
        progress: &Progress,
    ) -> Result<(), InstallError>;
}

/// Everything a loader still needs, worked out before the first file is downloaded.
pub(crate) type LoaderPlan = Box<dyn LoaderInstall>;

/// Every loader this launcher installs, each as the value of its family that stands for it. A new loader is one line here and one file with its family's `LoaderFamily` impl.
macro_rules! known_loaders {
    ($($kind:ident => $family:expr,)+) => {
        /// Which mod loader a release runs on, without its version.
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
        #[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
        #[serde(rename_all = "lowercase")]
        pub enum LoaderKind {
            $($kind,)+
        }

        impl LoaderKind {
            pub(crate) const ALL: &'static [Self] = &[$(Self::$kind,)+];

            /// The loader's family, as the value of it that stands for this loader.
            pub(crate) fn family(self) -> &'static dyn LoaderFamily {
                match self {
                    $(Self::$kind => $family,)+
                }
            }
        }
    };
}

known_loaders! {
    NeoForge => &forge::Family::NeoForge,
    Forge => &forge::Family::Forge,
    Fabric => &fabric::Family::Fabric,
    Quilt => &fabric::Family::Quilt,
}

/// The mod loader a pack runs on, with its version.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Loader {
    pub kind: LoaderKind,
    /// The loader's own version, like `21.1.249`: Forge's `47.4.10`, without the Minecraft version its Maven names a build with.
    pub version: String,
}

impl Loader {
    /// Reads the name a CurseForge pack manifest gives its loader, like `neoforge-21.1.249`, `forge-47.4.10`, `fabric-0.16.5` or `quilt-0.29.2`. A loader this launcher does not install is an error, so it is never taken for a pack without a loader. A Forge name that carries the Minecraft version too, like Forge's Maven name `forge-1.20.1-47.4.10`, is refused rather than read as a version.
    pub fn parse(id: &str) -> Result<Self, InstallError> {
        LoaderKind::ALL
            .iter()
            .copied()
            .find_map(|kind| {
                let family = kind.family();
                id.strip_prefix(family.id())?
                    .strip_prefix('-')
                    .filter(|version| is_version(version) && family.is_own_version(version))
                    .map(|version| Self {
                        kind,
                        version: version.to_owned(),
                    })
            })
            .ok_or_else(|| InstallError::UnsupportedLoader(id.to_owned()))
    }

    /// The name a CurseForge pack manifest gives the loader, which `parse` reads back.
    pub fn id(&self) -> String {
        format!("{}-{}", self.kind.family().id(), self.version)
    }
}

impl fmt::Display for Loader {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "{} {}", self.kind.family().title(), self.version)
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

/// One version of a loader an instance can be made with, as its publisher lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct LoaderVersion {
    pub version: String,
    pub stable: bool,
}

/// Where each loader is asked for its versions and files when not at its publisher's own address: the mock sites of the tests.
#[derive(Default)]
pub(crate) struct LoaderSources {
    pub(crate) urls: HashMap<LoaderKind, String>,
}

impl LoaderSources {
    pub(crate) fn url(&self, kind: LoaderKind) -> &str {
        match self.urls.get(&kind) {
            Some(url) => url,
            None => kind.family().source_url(),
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
    let metadata = loader
        .kind
        .family()
        .installed(shared, &loader.version, minecraft_version)
        .await?;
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
    loader
        .kind
        .family()
        .recorded(shared, &loader.version, minecraft_version)
        .await
}

pub(crate) fn marker_of(
    shared: &Path,
    loader: &Loader,
    minecraft_version: &str,
) -> Result<PathBuf, InstallError> {
    loader
        .kind
        .family()
        .marker(shared, &loader.version, minecraft_version)
}

pub(crate) async fn plan(
    shared: &Path,
    downloader: &Downloader,
    sources: &LoaderSources,
    loader: &Loader,
    minecraft_version: &str,
    minecraft: &VersionMetadata,
    progress: &Progress,
) -> Result<LoaderPlan, InstallError> {
    loader
        .kind
        .family()
        .plan(
            shared,
            downloader,
            sources.url(loader.kind),
            &loader.version,
            minecraft_version,
            minecraft,
            progress,
        )
        .await?
        .ok_or_else(|| mismatch(loader, minecraft_version))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn loader(kind: LoaderKind, version: &str) -> Loader {
        Loader {
            kind,
            version: version.into(),
        }
    }

    #[test]
    fn loader_is_read_from_the_name_a_pack_gives_it() {
        assert_eq!(
            Loader::parse("neoforge-21.1.249").unwrap(),
            loader(LoaderKind::NeoForge, "21.1.249")
        );
        assert_eq!(
            Loader::parse("neoforge-26.3.0.45-beta").unwrap(),
            loader(LoaderKind::NeoForge, "26.3.0.45-beta")
        );
        assert_eq!(
            Loader::parse("fabric-0.16.5").unwrap(),
            loader(LoaderKind::Fabric, "0.16.5")
        );
        assert_eq!(
            loader(LoaderKind::NeoForge, "21.1.249").to_string(),
            "NeoForge 21.1.249"
        );
        assert_eq!(
            loader(LoaderKind::Fabric, "0.16.5").to_string(),
            "Fabric 0.16.5"
        );
        assert_eq!(
            Loader::parse("forge-47.4.10").unwrap(),
            loader(LoaderKind::Forge, "47.4.10")
        );
        assert_eq!(
            loader(LoaderKind::Forge, "47.4.10").to_string(),
            "Forge 47.4.10"
        );
        assert_eq!(
            Loader::parse("quilt-0.30.2-beta.1").unwrap(),
            loader(LoaderKind::Quilt, "0.30.2-beta.1")
        );
        assert_eq!(
            loader(LoaderKind::Quilt, "0.29.2").to_string(),
            "Quilt 0.29.2"
        );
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
            "neoforge-1.20.1-47.1.106",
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

    #[test]
    fn every_loader_is_asked_at_its_publisher_unless_told_otherwise() {
        let sources = LoaderSources {
            urls: HashMap::from([(LoaderKind::Fabric, "http://localhost/meta".to_owned())]),
        };
        assert_eq!(sources.url(LoaderKind::Fabric), "http://localhost/meta");
        assert_eq!(
            sources.url(LoaderKind::NeoForge),
            "https://maven.neoforged.net/releases"
        );
        assert_eq!(
            LoaderSources::default().url(LoaderKind::Quilt),
            "https://meta.quiltmc.org/v3"
        );
    }
}
