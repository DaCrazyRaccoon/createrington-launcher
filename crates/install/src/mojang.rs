use std::collections::BTreeMap;

use serde::Deserialize;

use crate::{download::Downloader, error::InstallError, hash::Sha1, metadata::fetch_json};

const VERSION_MANIFEST_URL: &str =
    "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";
const JAVA_RUNTIMES_URL: &str = "https://launchermeta.mojang.com/v1/products/java-runtime/2ec0cc96c44e5a76b9c8b7c39df7210883d12871/all.json";

pub(crate) struct Mojang {
    pub version_manifest_url: String,
    pub java_runtimes_url: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VersionMetadata {
    pub java_version: JavaVersion,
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
        downloads: RuntimeDownloads,
    },
    #[serde(other)]
    Other,
}

#[derive(Debug, Deserialize)]
pub(crate) struct RuntimeDownloads {
    pub raw: Published,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Published {
    pub url: String,
    pub size: u64,
    pub sha1: Sha1,
}

#[derive(Deserialize)]
struct VersionManifest {
    versions: Vec<VersionEntry>,
}

#[derive(Deserialize)]
struct VersionEntry {
    id: String,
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
        }
    }
}

impl Mojang {
    pub(crate) async fn version(
        &self,
        downloader: &Downloader,
        id: &str,
    ) -> Result<VersionMetadata, InstallError> {
        let manifest: VersionManifest =
            fetch_json(downloader, &self.version_manifest_url, None).await?;
        let entry = manifest
            .versions
            .into_iter()
            .find(|version| version.id == id)
            .ok_or_else(|| InstallError::UnknownVersion(id.to_owned()))?;
        fetch_json(downloader, &entry.url, Some(entry.sha1)).await
    }

    pub(crate) async fn java_runtime(
        &self,
        downloader: &Downloader,
        component: &str,
    ) -> Result<(String, RuntimeManifest), InstallError> {
        let mut index: serde_json::Value =
            fetch_json(downloader, &self.java_runtimes_url, None).await?;
        let runtimes = platform()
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

pub(crate) fn platform() -> Option<&'static str> {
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
    use super::*;

    #[test]
    fn version_metadata_names_the_java_it_needs() {
        let json = r#"{"id":"1.21.1","javaVersion":{"component":"java-runtime-delta","majorVersion":21},"mainClass":"net.minecraft.client.main.Main"}"#;
        let metadata: VersionMetadata = serde_json::from_str(json).unwrap();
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
        let RuntimeEntry::File { downloads } = &manifest.files["bin/java.exe"] else {
            panic!("java.exe is a file");
        };
        assert_eq!(downloads.raw.url, "https://example.com/raw");
        assert_eq!(downloads.raw.size, 22);
    }
}
