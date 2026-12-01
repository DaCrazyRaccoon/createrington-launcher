use std::{
    cmp::Reverse,
    io,
    path::{Path, PathBuf},
    time::Instant,
};

use async_trait::async_trait;
use launcher_core::files::missing_is_fine;
use tokio::fs;

use crate::{
    archive::{self, Extract},
    download::{write_in_place, Batch, Downloader},
    error::InstallError,
    files::Files,
    hash::Sha1,
    loader::{LoaderFamily, LoaderInstall, LoaderMetadata, LoaderPlan, LoaderVersion},
    marker::{InstalledFile, Recorded},
    metadata::{fetch_bytes, fetch_counted, published_sha1},
    minecraft::{self, CLIENT_FILE, LIBRARIES_DIR},
    mojang::{Argument, VersionMetadata},
    part::{self, FilesRecord, Place},
    processors::{self, InstallProfile, Places, Run},
    progress::Progress,
    rules,
};

const NEOFORGE_MAVEN_URL: &str = "https://maven.neoforged.net/releases";
const FORGE_MAVEN_URL: &str = "https://maven.minecraftforge.net";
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Line {
    group: &'static str,
    artifact: &'static str,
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

    fn is_made_for(self, minecraft_version: &str) -> bool {
        match self {
            Self::Forge => true,
            Self::NeoForge => !is_before_neoforge(minecraft_version),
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

fn is_before_neoforge(minecraft_version: &str) -> bool {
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

fn place(shared: &Path, build: &Build) -> Result<Place, InstallError> {
    Place::of(shared, build.family.id(), &build.maven_version())
}

fn metadata(bytes: &[u8]) -> Result<LoaderMetadata, serde_json::Error> {
    let mut metadata: LoaderMetadata = serde_json::from_slice(bytes)?;
    ignore_client_jar(&mut metadata.arguments.jvm);
    Ok(metadata)
}

fn ignore_client_jar(jvm_arguments: &mut [Argument]) {
    for argument in jvm_arguments {
        if let Argument::Plain(value) = argument {
            // NeoForge up to 21.8 skips the vanilla client on the class path only under a name on this list and expects `<version_name>.jar`, and from 21.9 on it detects the client by that jar, so taking it off the class path instead breaks the game.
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
    part::installed_metadata(&build.name(), shared, &place, metadata).await
}

async fn recorded(shared: &Path, build: &Build<'_>) -> Result<Option<Recorded>, InstallError> {
    part::recorded::<FilesRecord>(build.name(), shared, place(shared, build)?.marker).await
}

struct ForgePlan {
    name: String,
    shared: PathBuf,
    batch: Batch,
    processing: Processing,
    place: Place,
    metadata: Vec<u8>,
    record: FilesRecord,
}

struct Processing {
    installer: PathBuf,
    work: PathBuf,
    extracts: Vec<Extract>,
    runs: Vec<Run>,
    outputs: Vec<String>,
}

async fn versions(
    downloader: &Downloader,
    maven_url: &str,
    family: Family,
    minecraft_version: &str,
) -> Result<Vec<LoaderVersion>, InstallError> {
    if !family.is_made_for(minecraft_version) {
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
    let installer = format!("the {} installer", build.name());
    let sha1 = published_sha1(downloader, &url, &installer)
        .await
        .map_err(|error| match error {
            InstallError::Service { status: 404 } => build.unknown(),
            other => other,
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

async fn plan(
    shared: &Path,
    downloader: &Downloader,
    maven_url: &str,
    build: &Build<'_>,
    minecraft: &VersionMetadata,
    progress: &Progress,
) -> Result<Option<ForgePlan>, InstallError> {
    if !build.family.is_made_for(build.minecraft_version) {
        return Err(build.never_made());
    }
    let place = place(shared, build)?;
    let work = place.folder.join(WORK_DIR);
    let installer = work.join(INSTALLER_FILE);
    fetch_installer(downloader, maven_url, build, &installer, progress).await?;

    let planned = plan_from(shared, build, minecraft, place, &work, installer).await;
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
    work: &Path,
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
        if !rules::is_allowed(library.rules.as_deref()) {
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
        work,
    };
    let mappings = minecraft.downloads.client_mappings.as_ref();
    let prepared = processors::prepare(&profile, &places, mappings, |path| files.lists(path))?;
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
    let outputs = prepared.outputs;

    files.installed.push(place.metadata_file(&stored));
    Ok(Some(ForgePlan {
        name: build.name(),
        shared: shared.to_owned(),
        batch: Batch::new(files.downloads),
        processing: Processing {
            installer,
            work: work.to_owned(),
            extracts: prepared.extracts,
            runs: prepared.runs,
            outputs,
        },
        place,
        metadata: stored,
        record: FilesRecord {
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
        let made = processors::made_dir(&work);
        missing_is_fine(fs::remove_dir_all(&made).await).map_err(InstallError::Disk)?;
        for path in &outputs {
            if let Some(folder) = made.join(path).parent() {
                fs::create_dir_all(folder)
                    .await
                    .map_err(InstallError::Disk)?;
            }
        }
        progress.restart_files();
        progress.expect_files(runs.len());
        for run in &runs {
            processors::run(java, &work, run).await?;
            progress.advance_file();
        }

        let mut written = Vec::new();
        for path in outputs {
            let file = made.join(&path);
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
            written.push(InstalledFile { path, size, sha1 });
        }
        let mut record = self.record;
        for output in written {
            let file = self.shared.join(&output.path);
            if !is_in_place(&file, &output).await {
                move_in(&made.join(&output.path), &file).await?;
            }
            record.files.push(output);
        }

        part::finish(&self.name, &self.place, &self.metadata, &record).await?;
        remove_work(&work, &self.name).await;
        Ok(())
    }
}

async fn is_in_place(file: &Path, made: &InstalledFile) -> bool {
    let sized = fs::metadata(file)
        .await
        .is_ok_and(|found| found.is_file() && found.len() == made.size);
    sized && matches!(Sha1::of_file(file).await, Ok(found) if found == made.sha1)
}

async fn move_in(made: &Path, file: &Path) -> Result<(), InstallError> {
    if let Some(folder) = file.parent() {
        fs::create_dir_all(folder)
            .await
            .map_err(InstallError::Disk)?;
    }
    // Opened for writing only to be synced: Windows refuses to sync a file through a handle that may only read.
    let written = fs::OpenOptions::new().write(true).open(made).await;
    let written = written.map_err(InstallError::Disk)?;
    written.sync_all().await.map_err(InstallError::Disk)?;
    drop(written);
    fs::rename(made, file).await.map_err(InstallError::Disk)
}

#[cfg(test)]
pub(crate) mod tests;
