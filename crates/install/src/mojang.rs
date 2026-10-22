use std::collections::BTreeMap;

use serde::Deserialize;

use crate::{
    download::Downloader,
    error::InstallError,
    hash::Sha1,
    metadata::{fetch_bytes, fetch_json},
    rules::Rule,
};

const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const JAVA_RUNTIMES_URL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";
const RESOURCES_URL: &str = "https://resources.download.minecraft.net";
const RELEASE: &str = "release";
/// The oldest Minecraft version this launcher installs. From 1.19 on Mojang ships native code inside the libraries, before it as separate files the install would have to unpack.
pub(crate) const OLDEST_VERSION: &str = "1.19";

pub(crate) struct Mojang {
    pub version_manifest_url: String,
    pub java_runtimes_url: String,
    /// An asset object with hash `h` is at `<resources_url>/<first two characters of h>/<h>`.
    pub resources_url: String,
    /// What Mojang calls this machine in its list of Java runtimes. `None` when it ships no Java for it.
    pub platform: Option<&'static str>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VersionMetadata {
    pub main_class: String,
    /// Mojang's kind of version, `release` or `snapshot`. The game shows it.
    #[serde(rename = "type", default)]
    pub kind: String,
    #[serde(default)]
    pub arguments: Arguments,
    pub java_version: JavaVersion,
    pub downloads: VersionDownloads,
    pub libraries: Vec<Library>,
    pub asset_index: AssetIndexLink,
    #[serde(default)]
    pub logging: Option<Logging>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub(crate) struct Arguments {
    #[serde(default)]
    pub game: Vec<Argument>,
    #[serde(default)]
    pub jvm: Vec<Argument>,
}

/// One entry of the argument lists: always used, or only where its rules allow it.
#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub(crate) enum Argument {
    Plain(String),
    Conditional { rules: Vec<Rule>, value: Values },
}

#[derive(Debug, Clone, Deserialize)]
#[serde(untagged)]
pub(crate) enum Values {
    One(String),
    Many(Vec<String>),
}

impl Values {
    pub(crate) fn into_vec(self) -> Vec<String> {
        match self {
            Self::One(value) => vec![value],
            Self::Many(values) => values,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct VersionDownloads {
    pub client: Published,
    /// The names Mojang gave the classes of the client. Versions that ship readable names have none.
    #[serde(default)]
    pub client_mappings: Option<Published>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Library {
    pub name: String,
    #[serde(default)]
    pub downloads: Option<LibraryDownloads>,
    #[serde(default)]
    pub rules: Option<Vec<Rule>>,
    /// Set by versions before 1.19, which ship native code as separate files of the library.
    #[serde(default)]
    pub natives: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct LibraryDownloads {
    #[serde(default)]
    pub artifact: Option<Artifact>,
    #[serde(default)]
    pub classifiers: Option<serde_json::Value>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Artifact {
    /// Where the file belongs below the libraries folder.
    pub path: String,
    pub url: String,
    pub size: u64,
    pub sha1: Sha1,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct AssetIndexLink {
    pub id: String,
    pub url: String,
    pub size: u64,
    pub sha1: Sha1,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Logging {
    #[serde(default)]
    pub client: Option<LoggingClient>,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct LoggingClient {
    pub file: LogFile,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct LogFile {
    pub id: String,
    pub url: String,
    pub size: u64,
    pub sha1: Sha1,
}

#[derive(Debug, Deserialize)]
pub(crate) struct AssetIndex {
    pub objects: BTreeMap<String, AssetObject>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct AssetObject {
    pub hash: Sha1,
    pub size: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct JavaVersion {
    pub component: String,
    pub major_version: u32,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RuntimeManifest {
    pub files: BTreeMap<String, RuntimeEntry>,
}

#[derive(Debug, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub(crate) enum RuntimeEntry {
    Directory,
    File {
        /// The file is a program, so on Unix it needs the executable bit.
        #[serde(default)]
        executable: bool,
        downloads: RuntimeDownloads,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RuntimeDownloads {
    pub raw: Published,
}

#[derive(Debug, Clone, Deserialize)]
pub(crate) struct Published {
    pub url: String,
    pub size: u64,
    pub sha1: Sha1,
}

/// Mojang's full releases, the newest first. The first `offered` of them are from `OLDEST_VERSION` on: the versions an instance can be made for. None of them when Mojang's list does not name `OLDEST_VERSION`, so nothing older is ever offered.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Releases {
    ids: Vec<String>,
    offered: usize,
}

impl Releases {
    /// The versions an instance can be made for, the newest first.
    pub(crate) fn offered(&self) -> &[String] {
        &self.ids[..self.offered]
    }

    /// Whether an instance can be made for Minecraft `id`: a release before `OLDEST_VERSION` is too old, a version Mojang does not list as a release does not exist.
    pub(crate) fn check(&self, id: &str) -> Result<(), InstallError> {
        match self.ids.iter().position(|known| known == id) {
            Some(at) if at < self.offered => Ok(()),
            Some(_) => Err(InstallError::UnsupportedVersion(id.to_owned())),
            None => Err(InstallError::UnknownVersion(id.to_owned())),
        }
    }
}

#[derive(Deserialize)]
struct VersionManifest {
    versions: Vec<VersionEntry>,
}

#[derive(Deserialize)]
struct VersionEntry {
    id: String,
    /// `release` or `snapshot`.
    #[serde(rename = "type", default)]
    kind: String,
    url: String,
    sha1: Sha1,
}

#[derive(Deserialize)]
struct Runtime {
    manifest: RuntimeLink,
    version: RuntimeVersion,
}

#[derive(Deserialize)]
struct RuntimeLink {
    url: String,
    sha1: Sha1,
}

#[derive(Deserialize)]
struct RuntimeVersion {
    name: String,
}

impl Default for Mojang {
    fn default() -> Self {
        Self {
            version_manifest_url: VERSION_MANIFEST_URL.into(),
            java_runtimes_url: JAVA_RUNTIMES_URL.into(),
            resources_url: RESOURCES_URL.into(),
            platform: platform(),
        }
    }
}

impl Mojang {
    /// The metadata of a Minecraft version, and the bytes it was read from.
    pub(crate) async fn version(
        &self,
        downloader: &Downloader,
        id: &str,
    ) -> Result<(VersionMetadata, Vec<u8>), InstallError> {
        let manifest: VersionManifest =
            fetch_json(downloader, &self.version_manifest_url, None).await?;
        let entry = manifest
            .versions
            .into_iter()
            .find(|version| version.id == id)
            .ok_or_else(|| InstallError::UnknownVersion(id.to_owned()))?;
        let bytes = fetch_bytes(downloader, &entry.url, Some(entry.sha1)).await?;
        let metadata = serde_json::from_slice(&bytes).map_err(InstallError::Response)?;
        Ok((metadata, bytes))
    }

    /// Mojang's full releases of Minecraft, no snapshots, the newest first, and which of them this launcher installs.
    pub(crate) async fn releases(&self, downloader: &Downloader) -> Result<Releases, InstallError> {
        let manifest: VersionManifest =
            fetch_json(downloader, &self.version_manifest_url, None).await?;
        let ids: Vec<String> = manifest
            .versions
            .into_iter()
            .filter(|version| version.kind == RELEASE)
            .map(|version| version.id)
            .collect();
        let offered = match ids.iter().position(|id| id == OLDEST_VERSION) {
            Some(oldest) => oldest + 1,
            None => {
                log::warn!("Mojang's list of versions does not name Minecraft {OLDEST_VERSION}");
                0
            }
        };
        Ok(Releases { ids, offered })
    }

    pub(crate) async fn java_runtime(
        &self,
        downloader: &Downloader,
        component: &str,
    ) -> Result<(String, RuntimeManifest), InstallError> {
        let mut index: serde_json::Value =
            fetch_json(downloader, &self.java_runtimes_url, None).await?;
        let runtimes = self
            .platform
            .and_then(|platform| index.get_mut(platform)?.get_mut(component))
            .map(serde_json::Value::take)
            .ok_or(InstallError::NoRuntime)?;
        let runtimes: Vec<Runtime> =
            serde_json::from_value(runtimes).map_err(InstallError::Response)?;
        let runtime = runtimes.into_iter().next().ok_or(InstallError::NoRuntime)?;

        let manifest = fetch_json(
            downloader,
            &runtime.manifest.url,
            Some(runtime.manifest.sha1),
        )
        .await?;
        Ok((runtime.version.name, manifest))
    }
}

fn platform() -> Option<&'static str> {
    match (std::env::consts::OS, std::env::consts::ARCH) {
        ("windows", "x86_64") => Some("windows-x64"),
        ("windows", "x86") => Some("windows-x86"),
        ("windows", "aarch64") => Some("windows-arm64"),
        ("linux", "x86_64") => Some("linux"),
        ("linux", "x86") => Some("linux-i386"),
        ("macos", "x86_64") => Some("mac-os"),
        ("macos", "aarch64") => Some("mac-os-arm64"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::{
        java::tests::publish_runtime,
        minecraft::tests::{publish_versions, version},
        testing::Site,
    };

    #[tokio::test]
    async fn releases_are_the_full_releases_from_the_oldest_supported_version_on() {
        let site = Site::open().await;
        let mojang = publish_runtime(&site, &[]);
        let mut snapshot = version(&site, "26.4-snapshot-4", &[]);
        snapshot["type"] = json!("snapshot");
        publish_versions(
            &site,
            &[
                snapshot,
                version(&site, "26.3", &[]),
                version(&site, "1.21.1", &[]),
                version(&site, "1.19.4", &[]),
                version(&site, "1.19", &[]),
                version(&site, "1.18.2", &[]),
                version(&site, "1.12.2", &[]),
            ],
        );

        let releases = mojang.releases(&Downloader::for_tests()).await.unwrap();

        assert_eq!(releases.offered(), ["26.3", "1.21.1", "1.19.4", "1.19"]);
        assert!(releases.check("26.3").is_ok());
        assert!(releases.check("1.19").is_ok());
        assert!(matches!(
            releases.check("1.18.2"),
            Err(InstallError::UnsupportedVersion(id)) if id == "1.18.2"
        ));
        assert!(matches!(
            releases.check("26.4-snapshot-4"),
            Err(InstallError::UnknownVersion(id)) if id == "26.4-snapshot-4"
        ));
        assert!(matches!(
            releases.check("1.99"),
            Err(InstallError::UnknownVersion(_))
        ));
    }

    #[tokio::test]
    async fn a_list_without_the_oldest_supported_version_offers_nothing() {
        let site = Site::open().await;
        let mojang = publish_runtime(&site, &[]);
        publish_versions(
            &site,
            &[version(&site, "1.21.1", &[]), version(&site, "1.18.2", &[])],
        );

        let releases = mojang.releases(&Downloader::for_tests()).await.unwrap();

        assert!(releases.offered().is_empty());
        assert!(matches!(
            releases.check("1.21.1"),
            Err(InstallError::UnsupportedVersion(_))
        ));
    }

    #[test]
    fn version_metadata_names_the_java_it_needs() {
        let json = r#"{"id":"1.21.1","javaVersion":{"component":"java-runtime-delta","majorVersion":21},"mainClass":"net.minecraft.client.main.Main",
            "downloads":{"client":{"sha1":"30c73b1c5da787909b2f73340419fdf13b9def88","size":26836906,"url":"https://example.com/client.jar"},"server":{}},
            "libraries":[
                {"name":"ca.weblite:java-objc-bridge:1.1","downloads":{"artifact":{"path":"ca/weblite/java-objc-bridge/1.1/java-objc-bridge-1.1.jar","sha1":"1227f9e0666314f9de41477e3ec277e542ed7f7b","size":1330045,"url":"https://example.com/bridge.jar"}},"rules":[{"action":"allow","os":{"name":"osx"}}]},
                {"name":"com.mojang:logging:1.2.7","downloads":{"artifact":{"path":"com/mojang/logging/1.2.7/logging-1.2.7.jar","sha1":"24cb95ffb0e3433fd6e844c04e68009e504ca1c0","size":15343,"url":"https://example.com/logging.jar"}}}],
            "assetIndex":{"id":"17","sha1":"9b16298b1dc0697878cec88bb2d96168f5239e4f","size":449557,"totalSize":825003775,"url":"https://example.com/17.json"},
            "logging":{"client":{"argument":"-Dlog4j.configurationFile=${path}","file":{"id":"client-1.12.xml","sha1":"bd65e7d2e3c237be76cfbef4c2405033d7f91521","size":888,"url":"https://example.com/client-1.12.xml"},"type":"log4j2-xml"}}}"#;
        let metadata: VersionMetadata = serde_json::from_str(json).unwrap();
        assert_eq!(metadata.downloads.client.size, 26836906);
        assert_eq!(metadata.libraries.len(), 2);
        assert!(metadata.libraries[0].rules.is_some());
        assert_eq!(metadata.asset_index.id, "17");
        assert_eq!(
            metadata.logging.unwrap().client.unwrap().file.id,
            "client-1.12.xml"
        );
        assert_eq!(
            metadata.java_version,
            JavaVersion {
                component: "java-runtime-delta".into(),
                major_version: 21
            }
        );
    }

    #[test]
    fn runtime_manifest_tells_files_from_directories_and_the_rest() {
        let json = r#"{"files":{
            "bin":{"type":"directory"},
            "bin/java.exe":{"type":"file","executable":true,"downloads":{
                "lzma":{"sha1":"d2383b0da07ec21c15834b00a13d7b4925868acd","size":7,"url":"https://example.com/lzma"},
                "raw":{"sha1":"b4e55947787eb9cdb5998ee1b77c3bd14a35accf","size":22,"url":"https://example.com/raw"}}},
            "legal":{"type":"link","target":"../legal"},
            "new":{"type":"something-new"}}}"#;
        let manifest: RuntimeManifest = serde_json::from_str(json).unwrap();

        assert!(matches!(manifest.files["bin"], RuntimeEntry::Directory));
        assert!(matches!(manifest.files["legal"], RuntimeEntry::Other));
        assert!(matches!(manifest.files["new"], RuntimeEntry::Other));
        let RuntimeEntry::File {
            executable,
            downloads,
        } = &manifest.files["bin/java.exe"]
        else {
            panic!("java.exe is a file");
        };
        assert!(executable);
        assert_eq!(downloads.raw.url, "https://example.com/raw");
        assert_eq!(downloads.raw.size, 22);
    }
}
