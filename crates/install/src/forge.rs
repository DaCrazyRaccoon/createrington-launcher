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
pub(crate) mod tests;
