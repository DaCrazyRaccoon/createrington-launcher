use std::{
    cmp::Reverse,
    io,
    path::{Path, PathBuf},
    time::Instant,
};

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tokio::fs;

use crate::{
    archive::{self, Extract},
    download::{write_in_place, Batch, Downloader},
    error::InstallError,
    files::Files,
    hash::Sha1,
    layout::safe_relative,
    loader::{LoaderFamily, LoaderInstall, LoaderMetadata, LoaderPlan, LoaderVersion},
    marker::{self, InstalledFile, Newer, Recorded, Shared, Versioned},
    metadata::{fetch_bytes, fetch_counted},
    minecraft::{self, CLIENT_FILE, LIBRARIES_DIR},
    mojang::{Argument, VersionMetadata},
    processors::{self, InstallProfile, Places, Run},
    progress::Progress,
    rules,
};

const NEOFORGE_MAVEN_URL: &str = "https://maven.neoforged.net/releases";
const FORGE_MAVEN_URL: &str = "https://maven.minecraftforge.net";
const METADATA_FILE: &str = "version.json";
const WORK_DIR: &str = "install";
const INSTALLER_FILE: &str = "installer.jar";
const INSTALLER_MAX_BYTES: usize = 64 * 1024 * 1024;
const PROFILE_ENTRY: &str = "install_profile.json";
const VERSION_ENTRY: &str = "version.json";
const IGNORE_LIST: &str = "-DignoreList=";

/// A loader that ships as an installer whose processors patch Minecraft: Forge, or NeoForge, which forked from it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Family {
    Forge,
    NeoForge,
}

/// Where a family's builds for a Minecraft version lie on its Maven, and how a build is named there.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Line {
    group: &'static str,
    artifact: &'static str,
    /// A build is named with the Minecraft version in front of the loader's own, like `1.20.1-47.1.106`, Forge's way. NeoForge names its own builds after the Minecraft version instead, like `21.1.249`.
    forge_named: bool,
}

const FORGE_LINE: Line = Line {
    group: "net/minecraftforge",
    artifact: "forge",
    forge_named: true,
};
const NEOFORGE_LINE: Line = Line {
    group: "net/neoforged",
    artifact: "neoforge",
    forge_named: false,
};
/// NeoForge's first line, for Minecraft 1.20.1: a fork of Forge 47 under its own `forge` artifact, named like Forge's builds.
const NEOFORGE_FORGE_LINE: Line = Line {
    group: "net/neoforged",
    artifact: "forge",
    forge_named: true,
};
const NEOFORGE_FORGE_MINECRAFT: &str = "1.20.1";

impl Family {
    fn line(self, minecraft_version: &str) -> Line {
        match self {
            Self::Forge => FORGE_LINE,
            Self::NeoForge if minecraft_version == NEOFORGE_FORGE_MINECRAFT => NEOFORGE_FORGE_LINE,
            Self::NeoForge => NEOFORGE_LINE,
        }
    }

    /// Whether the family ever published a build for `minecraft_version`: NeoForge began at Minecraft 1.20.1, Forge long before any version this launcher installs.
    fn made_for(self, minecraft_version: &str) -> bool {
        match self {
            Self::Forge => true,
            Self::NeoForge => !before_neoforge(minecraft_version),
        }
    }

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
            Self::Forge => "Forge",
            Self::NeoForge => "NeoForge",
        }
    }

    fn id(&self) -> &'static str {
        match self {
            Self::Forge => "forge",
            Self::NeoForge => "neoforge",
        }
    }

    fn source_url(&self) -> &'static str {
        match self {
            Self::Forge => FORGE_MAVEN_URL,
            Self::NeoForge => NEOFORGE_MAVEN_URL,
        }
    }

    fn is_own_version(&self, version: &str) -> bool {
        match self {
            Self::Forge => !version.contains('-'),
            Self::NeoForge => !version.starts_with("1."),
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

    async fn listed(&self, marker: &Path) -> Result<Option<Shared<Vec<InstalledFile>>>, Newer> {
        let found = marker::read_shared::<ForgeRecord>(marker).await?;
        Ok(found.map(|found| found.map(|record| record.files)))
    }

    async fn versions(
        &self,
        downloader: &Downloader,
        source_url: &str,
        minecraft_version: &str,
    ) -> Result<Vec<LoaderVersion>, InstallError> {
        versions(downloader, source_url, *self, minecraft_version).await
    }

    async fn plan(
        &self,
        shared: &Path,
        downloader: &Downloader,
        source_url: &str,
        version: &str,
        minecraft_version: &str,
        minecraft: &VersionMetadata,
        progress: &Progress,
    ) -> Result<Option<LoaderPlan>, InstallError> {
        let build = self.build(version, minecraft_version);
        let plan = plan(shared, downloader, source_url, &build, minecraft, progress).await?;
        Ok(plan.map(|plan| Box::new(plan) as LoaderPlan))
    }
}

/// One version of a loader of the family, installed for one Minecraft version.
#[derive(Debug, Clone, Copy)]
struct Build<'a> {
    family: Family,
    version: &'a str,
    minecraft_version: &'a str,
}

impl Build<'_> {
    fn name(&self) -> String {
        format!("{} {}", self.family.title(), self.version)
    }

    fn line(&self) -> Line {
        self.family.line(self.minecraft_version)
    }

    fn maven_version(&self) -> String {
        match self.line().forge_named {
            true => format!("{}-{}", self.minecraft_version, self.version),
            false => self.version.to_owned(),
        }
    }

    fn unknown(&self) -> InstallError {
        InstallError::UnknownLoader(match self.line().forge_named {
            true => format!("{} for Minecraft {}", self.name(), self.minecraft_version),
            false => self.name(),
        })
    }

    fn never_made(&self) -> InstallError {
        InstallError::LoaderNeverMade {
            loader: self.family.title().to_owned(),
            minecraft: self.minecraft_version.to_owned(),
        }
    }
}

/// Minecraft 1.20 and older: they came out before NeoForge's first release, for 1.20.1.
fn before_neoforge(minecraft_version: &str) -> bool {
    let mut parts = minecraft_version.split('.').map(str::parse::<u32>);
    match (parts.next(), parts.next(), parts.next()) {
        (Some(Ok(1)), Some(Ok(major)), minor) => {
            let minor = match minor {
                None => 0,
                Some(Ok(minor)) => minor,
                Some(Err(_)) => return false,
            };
            (major, minor) < (20, 1)
        }
        _ => false,
    }
}

#[derive(Serialize, Deserialize)]
struct ForgeRecord {
    files: Vec<InstalledFile>,
}

impl Versioned for ForgeRecord {
    const FORMAT: u32 = 1;
}

struct Place {
    name: String,
    metadata: PathBuf,
    marker: PathBuf,
    work: PathBuf,
}

fn place(shared: &Path, build: &Build) -> Result<Place, InstallError> {
    let version = build.maven_version();
    safe_relative(&version)
        .filter(|name| name.components().count() == 1)
        .ok_or(InstallError::UnsafePath)?;
    let dir = build.family.id();
    let family = shared.join(dir);
    let folder = family.join(&version);
    Ok(Place {
        name: format!("{dir}/{version}"),
        metadata: folder.join(METADATA_FILE),
        marker: family.join(format!("{version}.json")),
        work: folder.join(WORK_DIR),
    })
}

fn metadata(bytes: &[u8]) -> Result<LoaderMetadata, serde_json::Error> {
    let mut metadata: LoaderMetadata = serde_json::from_slice(bytes)?;
    ignore_client_jar(&mut metadata.arguments.jvm);
    Ok(metadata)
}

fn ignore_client_jar(jvm_arguments: &mut [Argument]) {
    for argument in jvm_arguments {
        if let Argument::Plain(value) = argument {
            if value.starts_with(IGNORE_LIST) {
                value.push(',');
                value.push_str(CLIENT_FILE);
            }
        }
    }
}

async fn installed(
    shared: &Path,
    build: &Build<'_>,
) -> Result<Option<LoaderMetadata>, InstallError> {
    let place = place(shared, build)?;
    let Some(found) = marker::read_shared::<ForgeRecord>(&place.marker).await? else {
        return Ok(None);
    };
    if !marker::files_in_place(shared, found.record.files).await {
        log::warn!("{} has lost files", build.name());
        marker::discard(&place.marker, found.newer).await?;
        return Ok(None);
    }
    let Ok(stored) = fs::read(&place.metadata).await else {
        return marker::unusable(found.newer);
    };
    match metadata(&stored) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) => {
            log::warn!(
                "the stored metadata of {} is unreadable: {error}",
                build.name()
            );
            marker::unusable(found.newer)
        }
    }
}

async fn recorded(shared: &Path, build: &Build<'_>) -> Result<Option<Recorded>, InstallError> {
    let place = place(shared, build)?;
    let found = marker::read_shared::<ForgeRecord>(&place.marker).await?;
    Ok(found.map(|found| Recorded {
        name: build.name(),
        base: shared.to_owned(),
        marker: place.marker,
        files: found.record.files,
        newer: found.newer,
    }))
}

/// Everything a Forge or NeoForge version still needs, worked out before the first library is downloaded.
struct ForgePlan {
    name: String,
    shared: PathBuf,
    batch: Batch,
    processing: Processing,
    metadata_path: PathBuf,
    metadata: Vec<u8>,
    marker: PathBuf,
    record: ForgeRecord,
}

/// What the version's installer does once the libraries are in place: what is taken out of it, the processors it runs in its working folder, and the files they write.
struct Processing {
    installer: PathBuf,
    work: PathBuf,
    extracts: Vec<Extract>,
    runs: Vec<Run>,
    outputs: Vec<String>,
}

/// The versions of the loader its Maven publishes for `minecraft_version`, the stable ones first and each group the newest first, none for a Minecraft version the loader was never made for. NeoForge names a version after the Minecraft version it builds on (`21.1.264` for 1.21.1, `26.3.0.94` for 26.3), Forge puts the Minecraft version in front of its own (`1.21.1-52.1.20`), which is left out here, as it is for NeoForge's builds for 1.20.1 (`1.20.1-47.1.106`).
async fn versions(
    downloader: &Downloader,
    maven_url: &str,
    family: Family,
    minecraft_version: &str,
) -> Result<Vec<LoaderVersion>, InstallError> {
    if !family.made_for(minecraft_version) {
        return Ok(Vec::new());
    }
    let line = family.line(minecraft_version);
    let url = format!(
        "{maven_url}/{}/{}/maven-metadata.xml",
        line.group, line.artifact
    );
    let listed = fetch_bytes(downloader, &url, None).await?;
    Ok(versions_for(
        &String::from_utf8_lossy(&listed),
        line,
        minecraft_version,
    ))
}

fn versions_for(metadata: &str, line: Line, minecraft_version: &str) -> Vec<LoaderVersion> {
    let prefix = match line.forge_named {
        true => Some(format!("{minecraft_version}-")),
        false => neoforge_prefix(minecraft_version),
    };
    let Some(prefix) = prefix else {
        return Vec::new();
    };
    let mut found: Vec<LoaderVersion> = metadata
        .split("<version>")
        .skip(1)
        .filter_map(|rest| rest.split_once("</version>"))
        .map(|(version, _)| version.trim())
        .filter_map(|version| {
            let own = version.strip_prefix(&prefix)?;
            let listed = match line.forge_named {
                true => own,
                false => version,
            };
            Some(LoaderVersion {
                version: listed.to_owned(),
                stable: !own.contains('-'),
            })
        })
        .collect();
    found.sort_by_cached_key(|loader| (!loader.stable, Reverse(order(&loader.version))));
    found
}

/// NeoForge versions are named after the Minecraft version: `21.1.` for 1.21.1, `21.0.` for 1.21, `26.3.0.` for 26.3 and `26.1.2.` for 26.1.2.
fn neoforge_prefix(minecraft_version: &str) -> Option<String> {
    let parts: Vec<&str> = minecraft_version.split('.').collect();
    let named: Vec<&str> = match parts.as_slice() {
        ["1", major] => vec![major, "0"],
        ["1", major, minor] => vec![major, minor],
        [year, release] => vec![year, release, "0"],
        [year, release, patch] => vec![year, release, patch],
        _ => return None,
    };
    Some(format!("{}.", named.join(".")))
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Part {
    Number(u64),
    Text(String),
}

fn order(version: &str) -> Vec<Part> {
    version
        .split(['.', '-', '+'])
        .map(|part| match part.parse() {
            Ok(number) => Part::Number(number),
            Err(_) => Part::Text(part.to_owned()),
        })
        .collect()
}

async fn fetch_installer(
    downloader: &Downloader,
    maven_url: &str,
    build: &Build<'_>,
    path: &Path,
    progress: &Progress,
) -> Result<(), InstallError> {
    let Line {
        group, artifact, ..
    } = build.line();
    let version = build.maven_version();
    let url =
        format!("{maven_url}/{group}/{artifact}/{version}/{artifact}-{version}-installer.jar");
    let published = fetch_bytes(downloader, &format!("{url}.sha1"), None)
        .await
        .map_err(|error| match error {
            InstallError::Service { status: 404 } => build.unknown(),
            other => other,
        })?;
    let sha1: Sha1 = String::from_utf8_lossy(&published)
        .trim()
        .parse()
        .map_err(|_| {
            log::error!(
                "the published hash of the {} installer is not a hash",
                build.name()
            );
            InstallError::Profile
        })?;
    if matches!(Sha1::of_file(path).await, Ok(found) if found == sha1) {
        return Ok(());
    }
    log::info!("downloading the installer of {}", build.name());
    let started = Instant::now();
    let installer =
        fetch_counted(downloader, &url, Some(sha1), INSTALLER_MAX_BYTES, progress).await?;
    log::info!(
        "the installer of {} arrived, {} KB in {:.1} s",
        build.name(),
        installer.len() / 1_000,
        started.elapsed().as_secs_f64()
    );
    write_in_place(path, &installer)
        .await
        .map_err(InstallError::Disk)
}

/// `None` when this version is made for another Minecraft version.
async fn plan(
    shared: &Path,
    downloader: &Downloader,
    maven_url: &str,
    build: &Build<'_>,
    minecraft: &VersionMetadata,
    progress: &Progress,
) -> Result<Option<ForgePlan>, InstallError> {
    if !build.family.made_for(build.minecraft_version) {
        return Err(build.never_made());
    }
    let place = place(shared, build)?;
    let installer = place.work.join(INSTALLER_FILE);
    fetch_installer(downloader, maven_url, build, &installer, progress).await?;

    let work = place.work.clone();
    let planned = plan_from(shared, build, minecraft, place, installer).await;
    if !matches!(planned, Ok(Some(_))) {
        remove_work(&work, &build.name()).await;
    }
    planned
}

async fn remove_work(work: &Path, name: &str) {
    if let Err(error) = fs::remove_dir_all(work).await {
        log::warn!("could not remove the installer of {name}: {error}");
    }
}

async fn plan_from(
    shared: &Path,
    build: &Build<'_>,
    minecraft: &VersionMetadata,
    place: Place,
    installer: PathBuf,
) -> Result<Option<ForgePlan>, InstallError> {
    let minecraft_version = build.minecraft_version;
    let mut entries = archive::read(&installer, &[PROFILE_ENTRY, VERSION_ENTRY]).await?;
    let (stored, profile) = (entries.remove(1), entries.remove(0));
    let profile: InstallProfile =
        serde_json::from_slice(&profile).map_err(InstallError::Response)?;
    let loader = metadata(&stored).map_err(InstallError::Response)?;
    if profile.minecraft != minecraft_version || loader.inherits_from != minecraft_version {
        return Ok(None);
    }

    let mut files = Files::new(shared);
    let mut produced = Vec::new();
    for library in profile.libraries.iter().chain(&loader.libraries) {
        if !rules::allowed(library.rules.as_deref()) {
            continue;
        }
        let artifact = library
            .downloads
            .as_ref()
            .and_then(|found| found.artifact.as_ref());
        let Some(artifact) = artifact else {
            log::error!("library {} of {} names no file", library.name, build.name());
            return Err(InstallError::Profile);
        };
        let path = format!("{LIBRARIES_DIR}/{}", artifact.path);
        if artifact.url.is_empty() {
            produced.push((&library.name, path));
        } else if !files.lists(&path) {
            files.add(path, artifact.url.clone(), artifact.size, artifact.sha1)?;
        }
    }

    let client_jar = minecraft::client_jar(shared, minecraft_version);
    let places = Places {
        shared,
        minecraft_version,
        client_jar: &client_jar,
        installer: &installer,
        work: &place.work,
    };
    let mappings = minecraft.downloads.client_mappings.as_ref();
    let prepared = processors::prepare(&profile, &places, mappings)?;
    for download in prepared.downloads {
        let source = download.source;
        files.add(download.path, source.url, source.size, source.sha1)?;
    }
    if let Some((library, _)) = produced
        .iter()
        .find(|(_, path)| !prepared.outputs.contains(path))
    {
        log::error!(
            "library {library} of {} names no download and no processor writes it",
            build.name()
        );
        return Err(InstallError::Profile);
    }
    let mut outputs = prepared.outputs;
    outputs.retain(|path| !files.lists(path));

    files.installed.push(InstalledFile {
        path: format!("{}/{METADATA_FILE}", place.name),
        size: stored.len() as u64,
        sha1: Sha1::of(&stored),
    });
    Ok(Some(ForgePlan {
        name: build.name(),
        shared: shared.to_owned(),
        batch: Batch::new(files.downloads),
        processing: Processing {
            installer,
            work: place.work,
            extracts: prepared.extracts,
            runs: prepared.runs,
            outputs,
        },
        metadata_path: place.metadata,
        metadata: stored,
        marker: place.marker,
        record: ForgeRecord {
            files: files.installed,
        },
    }))
}

#[async_trait]
impl LoaderInstall for ForgePlan {
    fn size(&self) -> u64 {
        self.batch.size()
    }

    async fn install(
        self: Box<Self>,
        downloader: &Downloader,
        java: &Path,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        (*self).install(downloader, java, progress).await
    }
}

impl ForgePlan {
    /// `java` is the program the version's installer runs on.
    async fn install(
        self,
        downloader: &Downloader,
        java: &Path,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        let Processing {
            installer,
            work,
            extracts,
            runs,
            outputs,
        } = self.processing;
        downloader.run(self.batch, progress).await?;
        archive::extract(&installer, extracts, |_| {}).await?;
        for path in &outputs {
            match fs::remove_file(self.shared.join(path)).await {
                Err(error) if error.kind() != io::ErrorKind::NotFound => {
                    return Err(InstallError::Disk(error));
                }
                _ => {}
            }
        }
        progress.restart_files();
        progress.expect_files(runs.len());
        for run in &runs {
            processors::run(java, &work, run).await?;
            progress.advance_file();
        }

        let mut record = self.record;
        for path in outputs {
            let file = self.shared.join(&path);
            let size = fs::metadata(&file)
                .await
                .ok()
                .filter(|found| found.is_file() && found.len() > 0)
                .map(|found| found.len());
            let Some(size) = size else {
                log::error!("the processors of {} did not write {path}", self.name);
                return Err(InstallError::Processor(io::Error::other(
                    "a processor left no output",
                )));
            };
            let sha1 = Sha1::of_file(&file).await.map_err(InstallError::Disk)?;
            record.files.push(InstalledFile { path, size, sha1 });
        }

        write_in_place(&self.metadata_path, &self.metadata)
            .await
            .map_err(InstallError::Disk)?;
        marker::write(&self.marker, &record)
            .await
            .map_err(InstallError::Disk)?;
        remove_work(&work, &self.name).await;
        log::info!("installed {}", self.name);
        Ok(())
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use std::time::Duration;

    use serde_json::{json, Value};

    use super::*;
    use crate::{
        maven,
        processors::tests::{tool_jar, TOOL, TOOL_CLASS, TOOL_PATH},
        testing::{archive_of, calls, fake_java, scratch_dir, Site},
    };

    pub(crate) const VERSION: &str = "21.1.249";
    pub(crate) const FORGE_VERSION: &str = "52.1.0";
    const PROCESSOR_STARTS_WITHIN: Duration = Duration::from_secs(30);
    const NEOFORGE_METADATA: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<metadata>\n  <groupId>net.neoforged</groupId>\n  <artifactId>neoforge</artifactId>\n  <versioning>\n    <latest>26.3.0.94</latest>\n    <versions>\n      <version>21.0.167</version>\n      <version>21.1.0-beta</version>\n      <version>21.1.9</version>\n      <version>21.1.100</version>\n      <version>21.10.64</version>\n      <version>26.1.0.0-alpha.1+snapshot-1</version>\n      <version>26.1.2.122</version>\n      <version>26.3.0.0-beta</version>\n      <version>26.3.0.94</version>\n      <version>21.1.99</version>\n    </versions>\n  </versioning>\n</metadata>\n";
    const FORGE_METADATA: &str = "<metadata><versioning><versions><version>1.21-51.0.33</version><version>1.21.1-52.1.2</version><version>1.21.10-60.1.18</version><version>1.21.1-52.1.20</version><version>26.3-66.0.13</version></versions></versioning></metadata>";
    const NEOFORGE_FORGE_METADATA: &str = "<metadata><groupId>net.neoforged</groupId><artifactId>forge</artifactId><versioning><versions><version>1.20.1-47.1.5</version><version>1.20.1-47.1.106</version><version>1.20.1-47.1.99</version></versions></versioning></metadata>";

    fn listed(found: &[LoaderVersion]) -> Vec<(&str, bool)> {
        found
            .iter()
            .map(|loader| (loader.version.as_str(), loader.stable))
            .collect()
    }

    #[test]
    fn neoforge_versions_of_a_minecraft_version_are_told_apart_by_name_and_ordered_newest_first() {
        let of = |minecraft| versions_for(NEOFORGE_METADATA, NEOFORGE_LINE, minecraft);

        assert_eq!(
            listed(&of("1.21.1")),
            [
                ("21.1.100", true),
                ("21.1.99", true),
                ("21.1.9", true),
                ("21.1.0-beta", false),
            ]
        );
        assert_eq!(listed(&of("1.21")), [("21.0.167", true)]);
        assert_eq!(listed(&of("1.21.10")), [("21.10.64", true)]);
        assert_eq!(
            listed(&of("26.3")),
            [("26.3.0.94", true), ("26.3.0.0-beta", false)]
        );
        assert_eq!(listed(&of("26.1.2")), [("26.1.2.122", true)]);
        assert_eq!(
            listed(&of("26.1")),
            [("26.1.0.0-alpha.1+snapshot-1", false)]
        );
        assert!(of("1").is_empty());
        assert!(of("1.21.1.1").is_empty());
    }

    #[test]
    fn forge_versions_of_a_minecraft_version_lose_its_name_and_are_ordered_newest_first() {
        let of = |minecraft| versions_for(FORGE_METADATA, FORGE_LINE, minecraft);

        assert_eq!(listed(&of("1.21.1")), [("52.1.20", true), ("52.1.2", true)]);
        assert_eq!(listed(&of("1.21")), [("51.0.33", true)]);
        assert_eq!(listed(&of("26.3")), [("66.0.13", true)]);
        assert!(of("1.20.1").is_empty());
    }

    #[test]
    fn neoforge_for_minecraft_1_20_1_lies_under_the_forge_artifact_named_like_forge() {
        assert_eq!(Family::NeoForge.line("1.20.1"), NEOFORGE_FORGE_LINE);
        assert_eq!(Family::NeoForge.line("1.20.2"), NEOFORGE_LINE);
        assert_eq!(Family::NeoForge.line("1.21.1"), NEOFORGE_LINE);
        assert_eq!(Family::Forge.line("1.20.1"), FORGE_LINE);

        let of = |minecraft| versions_for(NEOFORGE_FORGE_METADATA, NEOFORGE_FORGE_LINE, minecraft);
        assert_eq!(
            listed(&of("1.20.1")),
            [("47.1.106", true), ("47.1.99", true), ("47.1.5", true)]
        );
        assert!(of("1.20.2").is_empty());

        let build = Build {
            family: Family::NeoForge,
            version: "47.1.106",
            minecraft_version: "1.20.1",
        };
        assert_eq!(build.maven_version(), "1.20.1-47.1.106");
        assert_eq!(neoforge("21.1.249").maven_version(), "21.1.249");
    }

    #[test]
    fn neoforge_was_never_made_before_minecraft_1_20_1() {
        for minecraft in ["1.20", "1.19.4", "1.19", "1.16.5", "1.12.2", "1.7.10"] {
            assert!(!Family::NeoForge.made_for(minecraft), "{minecraft}");
            assert!(Family::Forge.made_for(minecraft), "{minecraft}");
        }
        for minecraft in [
            "1.20.1",
            "1.20.2",
            "1.20.2-rc1",
            "1.21",
            "1.21.1",
            "26.1",
            "26.3.1",
        ] {
            assert!(Family::NeoForge.made_for(minecraft), "{minecraft}");
        }
    }
    const UNIVERSAL: &str = "net.neoforged:neoforge:21.1.249:universal";
    const LOADER: &str = "net.neoforged.fancymodloader:loader:4.0.44";
    const PATCHED: &str = "libraries/net/neoforged/neoforge/21.1.249/neoforge-21.1.249-client.jar";
    const MAPPINGS: &str = "libraries/net/minecraft/client/1.21.1-1/client-1.21.1-1-mappings.txt";
    const MAPPINGS_PAGE: &str = "/objects/client.txt";

    pub(crate) struct Maven {
        pub url: String,
        /// The bytes of every library the published installer lists.
        pub size: u64,
        /// The bytes of the installer itself.
        pub installer: u64,
    }

    fn library(site: &Site, name: &str, contents: &[u8]) -> Value {
        let path = maven::artifact_path(name).unwrap();
        let page = format!("/maven/{path}");
        site.page(&page, contents);
        json!({"name": name, "downloads": {"artifact": {
            "path": path,
            "url": site.url(&page),
            "size": contents.len(),
            "sha1": Sha1::of(contents).to_string(),
        }}})
    }

    fn parts(site: &Site, minecraft_version: &str, processors: Value) -> (Value, Value, u64) {
        let tool = tool_jar();
        let loader = library(site, LOADER, b"loader");
        let profile = json!({
            "minecraft": minecraft_version,
            "data": {
                "MOJMAPS": {"client": "[net.minecraft:client:1.21.1-1:mappings@txt]"},
                "PATCHED": {"client": format!("[net.neoforged:neoforge:{VERSION}:client]")},
                "BINPATCH": {"client": "/data/client.lzma", "server": "/data/server.lzma"},
            },
            "processors": processors,
            "libraries": [
                library(site, TOOL, &tool),
                library(site, UNIVERSAL, b"universal"),
                loader.clone(),
            ],
        });
        let version = json!({
            "id": format!("neoforge-{VERSION}"),
            "inheritsFrom": minecraft_version,
            "mainClass": "cpw.mods.bootstraplauncher.BootstrapLauncher",
            "arguments": {
                "jvm": ["-DignoreList=client-extra,${version_name}.jar", "-DlibraryDirectory=${library_directory}"],
                "game": ["--launchTarget", "forgeclient"],
            },
            "libraries": [loader],
        });
        let size = (tool.len() + b"universal".len() + b"loader".len()) as u64;
        (profile, version, size)
    }

    fn publish_installer(
        site: &Site,
        version: &str,
        profile: &Value,
        metadata: &Value,
    ) -> (String, u64) {
        let installer = archive_of(&[
            (PROFILE_ENTRY, &serde_json::to_vec(profile).unwrap()),
            (VERSION_ENTRY, &serde_json::to_vec(metadata).unwrap()),
            ("data/client.lzma", b"patches"),
        ]);
        let page =
            format!("/maven/net/neoforged/neoforge/{version}/neoforge-{version}-installer.jar");
        site.page(&page, &installer);
        let sha1 = Sha1::of(&installer).to_string();
        site.page(&format!("{page}.sha1"), sha1.as_bytes());
        (page, installer.len() as u64)
    }

    fn publish_installer_at(site: &Site, page: &str, profile: &Value, metadata: &Value) {
        let installer = archive_of(&[
            (PROFILE_ENTRY, &serde_json::to_vec(profile).unwrap()),
            (VERSION_ENTRY, &serde_json::to_vec(metadata).unwrap()),
            ("data/client.lzma", b"patches"),
        ]);
        site.page(page, &installer);
        let sha1 = Sha1::of(&installer).to_string();
        site.page(&format!("{page}.sha1"), sha1.as_bytes());
    }

    pub(crate) fn publish(
        site: &Site,
        version: &str,
        minecraft_version: &str,
        processors: Value,
    ) -> Maven {
        let (profile, metadata, size) = parts(site, minecraft_version, processors);
        let (_, installer) = publish_installer(site, version, &profile, &metadata);
        Maven {
            url: site.url("/maven"),
            size,
            installer,
        }
    }

    fn neoforge(version: &str) -> Build<'_> {
        Build {
            family: Family::NeoForge,
            version,
            minecraft_version: "1.21.1",
        }
    }

    fn forge(version: &str) -> Build<'_> {
        Build {
            family: Family::Forge,
            version,
            minecraft_version: "1.21.1",
        }
    }

    fn forge_patched(minecraft_version: &str) -> String {
        let build = format!("{minecraft_version}-{FORGE_VERSION}");
        format!("net/minecraftforge/forge/{build}/forge-{build}-client.jar")
    }

    /// A Forge installer shaped like the ones from Minecraft 1.21.1 on: its version lists the patched client as a library without a download, which a processor writes, and its mappings are sanitised by a processor.
    pub(crate) fn publish_forge(site: &Site, minecraft_version: &str) -> Maven {
        let (profile, version, size) = forge_parts(site, minecraft_version);
        let installer = publish_forge_installer(site, minecraft_version, &profile, &version);
        Maven {
            url: site.url("/maven"),
            size,
            installer,
        }
    }

    pub(crate) fn forge_parts(site: &Site, minecraft_version: &str) -> (Value, Value, u64) {
        let tool = tool_jar();
        let build = format!("{minecraft_version}-{FORGE_VERSION}");
        let universal = library(
            site,
            &format!("net.minecraftforge:forge:{build}:universal"),
            b"forge universal",
        );
        let profile = json!({
            "minecraft": minecraft_version,
            "data": {
                "MOJMAPS": {"client": format!("[net.minecraft:client:{minecraft_version}:mappings@tsrg]")},
                "MOJMAPS_SHA": {"client": "'2a8064cf9359dd03125bc6f4aa99715dbbf50492'"},
                "PATCHED": {"client": format!("[net.minecraftforge:forge:{build}:client]")},
                "BINPATCH": {"client": "/data/client.lzma"},
            },
            "processors": [
                {"jar": TOOL, "classpath": [TOOL], "args": [
                    "--task", "DOWNLOAD_MOJMAPS", "--sanitize", "--version", minecraft_version, "--side", "{SIDE}", "--output", "{MOJMAPS}",
                ]},
                {"sides": ["client"], "jar": TOOL, "classpath": [TOOL], "args": [
                    "--clean", "{MINECRAFT_JAR}", "--names", "{MOJMAPS}", "--apply", "{BINPATCH}", "--output", "{PATCHED}",
                ]},
            ],
            "libraries": [library(site, TOOL, &tool)],
        });
        let patched = forge_patched(minecraft_version);
        let version = json!({
            "id": format!("{minecraft_version}-forge-{FORGE_VERSION}"),
            "inheritsFrom": minecraft_version,
            "mainClass": "net.minecraftforge.bootstrap.ForgeBootstrap",
            "arguments": {"game": ["--launchTarget", "forge_client"]},
            "libraries": [
                universal,
                {"name": format!("net.minecraftforge:forge:{build}:client"), "downloads": {"artifact": {
                    "path": patched,
                    "url": "",
                    "size": 28054104,
                    "sha1": Sha1::of(b"made elsewhere").to_string(),
                }}},
            ],
        });
        let size = (tool.len() + b"forge universal".len()) as u64;
        (profile, version, size)
    }

    pub(crate) fn publish_forge_installer(
        site: &Site,
        minecraft_version: &str,
        profile: &Value,
        metadata: &Value,
    ) -> u64 {
        let installer = archive_of(&[
            (PROFILE_ENTRY, &serde_json::to_vec(profile).unwrap()),
            (VERSION_ENTRY, &serde_json::to_vec(metadata).unwrap()),
            ("data/client.lzma", b"patches"),
        ]);
        let build = format!("{minecraft_version}-{FORGE_VERSION}");
        let page = format!("/maven/net/minecraftforge/forge/{build}/forge-{build}-installer.jar");
        site.page(&page, &installer);
        site.page(
            &format!("{page}.sha1"),
            Sha1::of(&installer).to_string().as_bytes(),
        );
        installer.len() as u64
    }

    fn processors() -> Value {
        json!([
            {"jar": TOOL, "classpath": [TOOL], "args": [
                "--task", "DOWNLOAD_MOJMAPS", "--version", "1.21.1", "--side", "{SIDE}", "--output", "{MOJMAPS}",
            ]},
            {"sides": ["server"], "jar": TOOL, "args": ["--output", "{ROOT}/server.txt"]},
            {"sides": ["client"], "jar": TOOL, "classpath": [TOOL], "args": [
                "--fail-if-exists", "{ROOT}/stop", "--clean", "{MOJMAPS}", "--apply", "{BINPATCH}", "--output", "{PATCHED}",
            ]},
        ])
    }

    fn minecraft(site: &Site) -> VersionMetadata {
        site.page(MAPPINGS_PAGE, b"mappings");
        let published = json!({"url": "https://example.com/file", "size": 1, "sha1": Sha1::of(b"x").to_string()});
        let mut asset_index = published.clone();
        asset_index["id"] = json!("17");
        serde_json::from_value(json!({
            "mainClass": "net.minecraft.client.main.Main",
            "javaVersion": {"component": "java-runtime-delta", "majorVersion": 21},
            "downloads": {"client": published, "client_mappings": {
                "url": site.url(MAPPINGS_PAGE),
                "size": b"mappings".len(),
                "sha1": Sha1::of(b"mappings").to_string(),
            }},
            "assetIndex": asset_index,
            "libraries": [],
        }))
        .unwrap()
    }

    struct Setup {
        site: Site,
        shared: PathBuf,
        java: PathBuf,
        maven: Maven,
        minecraft: VersionMetadata,
        downloader: Downloader,
    }

    impl Setup {
        async fn new(test: &str, processors: Value) -> Self {
            let shared = scratch_dir(test);
            let site = Site::open().await;
            let maven = publish(&site, VERSION, "1.21.1", processors);
            let minecraft = minecraft(&site);
            Self {
                java: fake_java(),
                site,
                shared,
                maven,
                minecraft,
                downloader: Downloader::for_tests(),
            }
        }

        async fn plan(&self, version: &str) -> Result<Option<ForgePlan>, InstallError> {
            self.plan_of(&neoforge(version)).await
        }

        async fn plan_of(&self, build: &Build<'_>) -> Result<Option<ForgePlan>, InstallError> {
            self.plan_counted(build, &Progress::new()).await
        }

        async fn plan_counted(
            &self,
            build: &Build<'_>,
            progress: &Progress,
        ) -> Result<Option<ForgePlan>, InstallError> {
            plan(
                &self.shared,
                &self.downloader,
                &self.maven.url,
                build,
                &self.minecraft,
                progress,
            )
            .await
        }

        async fn install(&self, progress: &Progress) -> Result<(), InstallError> {
            let plan = self.plan(VERSION).await?.unwrap();
            progress.expect(plan.size());
            plan.install(&self.downloader, &self.java, progress).await
        }

        fn calls(&self) -> Vec<String> {
            calls(&self.shared.join("neoforge").join(VERSION))
        }

        fn asked_for(&self, page: &str) -> usize {
            let requests = self.site.requests();
            requests.iter().filter(|request| *request == page).count()
        }

        fn marker(&self) -> PathBuf {
            self.shared.join("neoforge").join(format!("{VERSION}.json"))
        }

        fn clean(self) {
            let _ = std::fs::remove_dir_all(&self.shared);
        }
    }

    #[tokio::test]
    async fn record_written_before_formats_were_numbered_is_still_read() {
        let dir = scratch_dir("neoforge-format-1");
        let path = dir.join("21.1.249.json");
        std::fs::write(&path, include_str!("fixtures/format-1/neoforge.json")).unwrap();

        let record = marker::read::<ForgeRecord>(&path).await.unwrap().unwrap();

        assert_eq!(record.files.len(), 2);
        assert_eq!(record.files[1].size, 505708);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn neoforge_is_installed_with_libraries_processor_outputs_and_a_record() {
        let setup = Setup::new("neoforge-install", processors()).await;
        let progress = Progress::new();

        assert!(installed(&setup.shared, &neoforge(VERSION))
            .await
            .unwrap()
            .is_none());
        setup.install(&progress).await.unwrap();

        let read = |path: &str| std::fs::read(setup.shared.join(path)).unwrap();
        assert_eq!(read(&format!("libraries/{TOOL_PATH}")), tool_jar());
        assert_eq!(read(MAPPINGS), b"mappings");
        assert_eq!(setup.asked_for(MAPPINGS_PAGE), 1);
        assert!(read(PATCHED).starts_with(b"made"));
        assert!(!setup.shared.join("server.txt").exists());

        let calls = setup.calls();
        assert_eq!(calls.len(), 1, "{calls:?}");
        let text = |path: &str| setup.shared.join(path).to_string_lossy().into_owned();
        assert!(calls[0].contains(TOOL_CLASS));
        assert!(calls[0].contains(&format!("--clean {}", text(MAPPINGS))));
        assert!(calls[0].contains(&format!("--output {}", text(PATCHED))));
        assert!(calls[0].contains("client.lzma"));

        let snapshot = progress.snapshot();
        assert_eq!(snapshot.done, snapshot.total);
        assert_eq!(snapshot.total, setup.maven.size + b"mappings".len() as u64);
        assert_eq!(
            (snapshot.files_done, snapshot.files_total),
            (1, 1),
            "after the downloads the files of the step are the processors"
        );

        let record: ForgeRecord = serde_json::from_slice(&read("neoforge/21.1.249.json")).unwrap();
        let recorded: Vec<_> = record.files.iter().map(|file| file.path.as_str()).collect();
        assert_eq!(recorded.len(), 6, "{recorded:?}");
        for path in [PATCHED, MAPPINGS, "neoforge/21.1.249/version.json"] {
            assert!(recorded.contains(&path), "{path}");
        }
        for file in &record.files {
            let on_disk = read(&file.path);
            assert_eq!(on_disk.len() as u64, file.size, "{}", file.path);
            assert_eq!(Sha1::of(&on_disk), file.sha1, "{}", file.path);
        }
        assert!(!setup.shared.join("neoforge/21.1.249/install").exists());

        let loader = installed(&setup.shared, &neoforge(VERSION))
            .await
            .unwrap()
            .unwrap();
        assert_eq!(loader.id, "neoforge-21.1.249");
        assert_eq!(loader.inherits_from, "1.21.1");
        assert_eq!(loader.libraries.len(), 1);
        assert!(matches!(
            &loader.arguments.jvm[0],
            Argument::Plain(value) if value == "-DignoreList=client-extra,${version_name}.jar,client.jar"
        ));
        setup.clean();
    }

    #[tokio::test]
    async fn install_interrupted_during_the_processors_is_repeated_and_ends_with_the_marker() {
        let setup = Setup::new("neoforge-resume", processors()).await;
        std::fs::write(setup.shared.join("stop"), b"").unwrap();

        let failed = setup.install(&Progress::new()).await;
        assert!(matches!(failed, Err(InstallError::Processor(_))));
        assert!(!setup.marker().exists());
        assert!(installed(&setup.shared, &neoforge(VERSION))
            .await
            .unwrap()
            .is_none());

        std::fs::remove_file(setup.shared.join("stop")).unwrap();
        let progress = Progress::new();
        setup.install(&progress).await.unwrap();

        assert!(setup.marker().is_file());
        assert!(installed(&setup.shared, &neoforge(VERSION))
            .await
            .unwrap()
            .is_some());
        assert_eq!(setup.calls().len(), 2);
        assert_eq!(progress.snapshot().done, progress.snapshot().total);
        assert_eq!(setup.asked_for(&format!("/maven/{TOOL_PATH}")), 1);
        assert_eq!(setup.asked_for(MAPPINGS_PAGE), 1);
        let installer =
            format!("/maven/net/neoforged/neoforge/{VERSION}/neoforge-{VERSION}-installer.jar");
        assert_eq!(setup.asked_for(&installer), 1);
        setup.clean();
    }

    #[tokio::test]
    async fn processors_count_as_files_while_they_run() {
        let two = json!([
            {"jar": TOOL, "classpath": [TOOL], "args": ["--output", "{ROOT}/first.txt"]},
            {"jar": TOOL, "classpath": [TOOL], "args": [
                "--wait-for", "{ROOT}/go", "--output", "{PATCHED}",
            ]},
        ]);
        let setup = Setup::new("neoforge-counted-runs", two).await;
        let progress = Progress::new();
        let files = || {
            let snapshot = progress.snapshot();
            (snapshot.files_done, snapshot.files_total)
        };

        let mut install = Box::pin(setup.install(&progress));
        let started = tokio::time::timeout(PROCESSOR_STARTS_WITHIN, async {
            while setup.calls().len() < 2 {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        });

        tokio::select! {
            result = &mut install => panic!("the second processor must wait: {result:?}"),
            started = started => started.expect("the second processor must start"),
        }
        assert_eq!(files(), (1, 2), "the first processor has run");
        std::fs::write(setup.shared.join("go"), b"").unwrap();

        install.await.unwrap();
        assert_eq!(files(), (2, 2));
        setup.clean();
    }

    #[tokio::test]
    async fn processor_is_ended_when_the_install_is_dropped() {
        let waits = json!([{"jar": TOOL, "classpath": [TOOL], "args": [
            "--wait-for", "{ROOT}/go", "--output", "{PATCHED}",
        ]}]);
        let setup = Setup::new("neoforge-dropped", waits).await;
        let progress = Progress::new();
        let started = tokio::time::timeout(PROCESSOR_STARTS_WITHIN, async {
            while setup.calls().is_empty() {
                tokio::time::sleep(Duration::from_millis(5)).await;
            }
        });

        tokio::select! {
            result = setup.install(&progress) => panic!("the processor must wait: {result:?}"),
            started = started => started.expect("the processor must start"),
        }
        std::fs::write(setup.shared.join("go"), b"").unwrap();
        tokio::time::sleep(Duration::from_millis(500)).await;

        assert!(!setup.shared.join(PATCHED).exists());
        assert!(!setup.marker().exists());

        setup.install(&Progress::new()).await.unwrap();
        assert!(setup.shared.join(PATCHED).is_file());
        assert_eq!(setup.calls().len(), 2);
        setup.clean();
    }

    #[tokio::test]
    async fn processor_that_leaves_its_output_unwritten_fails_the_install() {
        let silent = json!([{"jar": TOOL, "args": ["--clean", "{PATCHED}"]}]);
        let setup = Setup::new("neoforge-no-output", silent).await;

        let result = setup.install(&Progress::new()).await;

        assert!(matches!(result, Err(InstallError::Processor(_))));
        assert_eq!(setup.calls().len(), 1);
        assert!(!setup.marker().exists());
        setup.clean();
    }

    #[tokio::test]
    async fn output_left_by_an_earlier_run_does_not_count_for_this_one() {
        let silent = json!([{"jar": TOOL, "args": ["--clean", "{PATCHED}"]}]);
        let setup = Setup::new("neoforge-stale-output", silent).await;
        let stale = setup.shared.join(PATCHED);
        std::fs::create_dir_all(stale.parent().unwrap()).unwrap();
        std::fs::write(&stale, b"half written by a run that was stopped").unwrap();

        let result = setup.install(&Progress::new()).await;

        assert!(matches!(result, Err(InstallError::Processor(_))));
        assert!(!stale.exists());
        assert!(!setup.marker().exists());
        setup.clean();
    }

    #[tokio::test]
    async fn neoforge_that_lost_a_file_is_installed_again() {
        let setup = Setup::new("neoforge-damaged", processors()).await;
        setup.install(&Progress::new()).await.unwrap();

        std::fs::remove_file(setup.shared.join(PATCHED)).unwrap();
        assert!(installed(&setup.shared, &neoforge(VERSION))
            .await
            .unwrap()
            .is_none());
        assert!(!setup.marker().exists());

        setup.install(&Progress::new()).await.unwrap();
        assert!(setup.shared.join(PATCHED).is_file());
        assert!(installed(&setup.shared, &neoforge(VERSION))
            .await
            .unwrap()
            .is_some());
        assert_eq!(setup.asked_for(&format!("/maven/{TOOL_PATH}")), 1);
        setup.clean();
    }

    #[tokio::test]
    async fn file_outside_the_shared_folder_is_refused_before_a_library_is_downloaded() {
        let setup = Setup::new("neoforge-escape", processors()).await;
        let changes: [fn(&mut Value, &mut Value); 5] = [
            |profile, _| {
                profile["libraries"][0]["downloads"]["artifact"]["path"] = json!("../../evil.jar")
            },
            |_, version| {
                version["libraries"][0]["downloads"]["artifact"]["path"] =
                    json!("../../../evil.jar")
            },
            |profile, _| profile["data"]["BINPATCH"]["client"] = json!("/../../../evil.lzma"),
            |profile, _| {
                profile["data"]["PATCHED"]["client"] = json!("[net.neoforged:../../../../evil:1.0]")
            },
            |profile, _| profile["processors"][2]["jar"] = json!("..:evil:1.0"),
        ];

        for (index, change) in changes.iter().enumerate() {
            let (mut profile, mut version, _) = parts(&setup.site, "1.21.1", processors());
            change(&mut profile, &mut version);
            publish_installer(&setup.site, VERSION, &profile, &version);
            let result = setup.plan(VERSION).await.map(|plan| plan.is_some());
            assert!(matches!(result, Err(InstallError::UnsafePath)), "{index}");
        }
        assert_eq!(setup.asked_for(&format!("/maven/{TOOL_PATH}")), 0);
        assert!(setup.calls().is_empty());
        assert!(!setup.shared.join("neoforge/21.1.249/install").exists());
        let left: Vec<_> = std::fs::read_dir(&setup.shared)
            .unwrap()
            .map(|entry| entry.unwrap().file_name())
            .collect();
        assert_eq!(left, ["neoforge"]);

        for version in ["../21.1.249", "a/b", ""] {
            assert!(matches!(
                installed(&setup.shared, &neoforge(version)).await,
                Err(InstallError::UnsafePath)
            ));
            let result = setup.plan(version).await.map(|plan| plan.is_some());
            assert!(matches!(result, Err(InstallError::UnsafePath)), "{version}");
        }
        setup.clean();
    }

    #[tokio::test]
    async fn the_installer_counts_into_the_progress_once() {
        let setup = Setup::new("neoforge-counted", processors()).await;
        let progress = Progress::new();

        setup
            .plan_counted(&neoforge(VERSION), &progress)
            .await
            .unwrap()
            .unwrap();
        let installer = std::fs::metadata(
            setup
                .shared
                .join("neoforge/21.1.249/install")
                .join(INSTALLER_FILE),
        )
        .unwrap()
        .len();
        let counted = progress.snapshot();
        assert_eq!((counted.done, counted.total), (installer, installer));

        setup
            .plan_counted(&neoforge(VERSION), &progress)
            .await
            .unwrap()
            .unwrap();
        assert_eq!(progress.snapshot(), counted);
        setup.clean();
    }

    #[tokio::test]
    async fn version_that_was_never_published_is_reported() {
        let setup = Setup::new("neoforge-unknown", processors()).await;

        let result = setup.plan("21.1.999").await.map(|plan| plan.is_some());

        assert!(
            matches!(result, Err(InstallError::UnknownLoader(name)) if name == "NeoForge 21.1.999")
        );
        setup.clean();
    }

    #[tokio::test]
    async fn installer_that_does_not_match_its_published_hash_is_refused() {
        let setup = Setup::new("neoforge-tampered", processors()).await;
        let (profile, version, _) = parts(&setup.site, "1.21.1", json!([]));
        let (page, _) = publish_installer(&setup.site, VERSION, &profile, &version);
        setup
            .site
            .page(&page, &archive_of(&[(PROFILE_ENTRY, b"{}")]));

        let result = setup.plan(VERSION).await.map(|plan| plan.is_some());
        assert!(matches!(result, Err(InstallError::Mismatch)));

        setup.site.page(&format!("{page}.sha1"), b"<html>");
        let result = setup.plan(VERSION).await.map(|plan| plan.is_some());
        assert!(matches!(result, Err(InstallError::Profile)));
        assert!(!setup
            .shared
            .join("neoforge/21.1.249/install/installer.jar")
            .exists());
        setup.clean();
    }

    #[tokio::test]
    async fn neoforge_for_another_minecraft_version_and_a_library_without_a_download_are_refused() {
        let setup = Setup::new("neoforge-mismatch", processors()).await;
        let (profile, version, _) = parts(&setup.site, "1.21.4", processors());
        publish_installer(&setup.site, VERSION, &profile, &version);
        assert!(setup.plan(VERSION).await.unwrap().is_none());
        assert!(!setup.shared.join("neoforge/21.1.249/install").exists());

        let (mut profile, version, _) = parts(&setup.site, "1.21.1", processors());
        profile["libraries"][1]["downloads"]["artifact"]["url"] = json!("");
        publish_installer(&setup.site, VERSION, &profile, &version);
        let result = setup.plan(VERSION).await.map(|plan| plan.is_some());
        assert!(matches!(result, Err(InstallError::Profile)));
        setup.clean();
    }

    #[tokio::test]
    async fn forge_is_installed_from_its_maven_with_the_client_its_processors_write() {
        let setup = Setup::new("forge-install", processors()).await;
        let maven = publish_forge(&setup.site, "1.21.1");
        let build = forge(FORGE_VERSION);
        let progress = Progress::new();

        let plan = setup.plan_of(&build).await.unwrap().unwrap();
        progress.expect(plan.size());
        plan.install(&setup.downloader, &setup.java, &progress)
            .await
            .unwrap();

        let snapshot = progress.snapshot();
        assert_eq!(snapshot.done, snapshot.total);
        assert_eq!(snapshot.total, maven.size);
        assert_eq!(setup.asked_for(MAPPINGS_PAGE), 0);
        let calls = calls(&setup.shared.join("forge/1.21.1-52.1.0"));
        assert_eq!(calls.len(), 2, "{calls:?}");
        assert!(calls[0].contains("--sanitize"), "{}", calls[0]);
        let patched = format!("libraries/{}", forge_patched("1.21.1"));
        assert!(std::fs::read(setup.shared.join(&patched))
            .unwrap()
            .starts_with(b"made"));
        assert!(setup.shared.join("forge/1.21.1-52.1.0.json").is_file());
        assert!(!setup.shared.join("forge/1.21.1-52.1.0/install").exists());

        let loader = installed(&setup.shared, &build).await.unwrap().unwrap();
        assert_eq!(loader.id, "1.21.1-forge-52.1.0");
        assert_eq!(loader.inherits_from, "1.21.1");
        assert_eq!(
            loader.main_class,
            "net.minecraftforge.bootstrap.ForgeBootstrap"
        );
        let recorded = recorded(&setup.shared, &build).await.unwrap().unwrap();
        assert_eq!(recorded.name, "Forge 52.1.0");
        assert!(recorded.files.iter().any(|file| file.path == patched));
        assert!(installed(&setup.shared, &neoforge(VERSION))
            .await
            .unwrap()
            .is_none());
        setup.clean();
    }

    #[tokio::test]
    async fn forge_build_that_was_never_published_for_the_minecraft_version_is_reported() {
        let setup = Setup::new("forge-unknown", processors()).await;
        publish_forge(&setup.site, "1.21.1");
        let elsewhere = Build {
            minecraft_version: "1.21.4",
            ..forge(FORGE_VERSION)
        };

        let result = setup.plan_of(&elsewhere).await.map(|plan| plan.is_some());

        assert!(matches!(
            result,
            Err(InstallError::UnknownLoader(name)) if name == "Forge 52.1.0 for Minecraft 1.21.4"
        ));
        let escape = Build {
            minecraft_version: "../1.21.1",
            ..forge(FORGE_VERSION)
        };
        assert!(matches!(
            setup.plan_of(&escape).await,
            Err(InstallError::UnsafePath)
        ));
        setup.clean();
    }

    #[tokio::test]
    async fn neoforge_for_minecraft_1_20_1_is_planned_from_its_forge_named_installer() {
        let setup = Setup::new("neoforge-1-20-1", json!([])).await;
        let (profile, version, _) = parts(&setup.site, "1.20.1", json!([]));
        let page = "/maven/net/neoforged/forge/1.20.1-47.1.106/forge-1.20.1-47.1.106-installer.jar";
        publish_installer_at(&setup.site, page, &profile, &version);
        let build = Build {
            family: Family::NeoForge,
            version: "47.1.106",
            minecraft_version: "1.20.1",
        };

        let plan = setup.plan_of(&build).await.unwrap().unwrap();

        assert_eq!(plan.name, "NeoForge 47.1.106");
        assert_eq!(
            plan.metadata_path,
            setup
                .shared
                .join("neoforge")
                .join("1.20.1-47.1.106")
                .join(METADATA_FILE)
        );
        assert_eq!(setup.asked_for(page), 1);
        let unpublished = Build {
            version: "47.1.999",
            ..build
        };
        assert!(matches!(
            setup.plan_of(&unpublished).await,
            Err(InstallError::UnknownLoader(name)) if name == "NeoForge 47.1.999 for Minecraft 1.20.1"
        ));
        setup.clean();
    }

    #[tokio::test]
    async fn neoforge_for_a_minecraft_version_before_its_first_is_reported_as_never_made() {
        let setup = Setup::new("neoforge-never-made", json!([])).await;
        let before = Build {
            family: Family::NeoForge,
            version: "47.1.106",
            minecraft_version: "1.19.4",
        };

        let result = setup.plan_of(&before).await.map(|plan| plan.is_some());

        assert!(matches!(
            result,
            Err(InstallError::LoaderNeverMade { loader, minecraft })
                if loader == "NeoForge" && minecraft == "1.19.4"
        ));
        assert!(setup.site.requests().is_empty());
        setup.clean();
    }
}
