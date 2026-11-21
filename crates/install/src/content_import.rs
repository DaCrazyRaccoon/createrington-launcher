use std::{
    collections::{HashMap, HashSet},
    fs::File,
    io,
    path::{Path, PathBuf},
};

use launcher_api::{ContentDependency, PackFolder, Project};
use launcher_content::ContentSource;
use serde::Serialize;
use tokio::fs;
use zip::ZipArchive;

use crate::{
    adding::ContentInstalled,
    content::{
        self, AddedFile, AddedSource, ContentEntry, ContentOrigin, EntryKind, Identified,
        CONTENT_STAGING_DIR,
    },
    error::{blocking, InstallError},
    hash::{self, Sha1},
    identify,
    inspect::{self, FileInfo},
    installer::{seconds_now, Installer},
    manage::entry_at,
    pack::{key, toggled},
    placing::{clear_content_staging, free_path, swap_in},
    project_key::ProjectKey,
};

const MODPACK_MANIFESTS: [&str; 2] = ["manifest.json", "modrinth.index.json"];
const SHADERS_DIR: &str = "shaders/";
const PACK_META: &str = "pack.mcmeta";

/// One file the player picked or dropped to add to an instance, with what adding it would do.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct ImportFile {
    /// Where the file is, as it was given.
    pub path: String,
    pub file_name: String,
    pub size: u64,
    /// The project's name, else what the file calls itself, else the file's name without its ending.
    pub title: String,
    pub version: Option<String>,
    /// The project a site matched the file to by its hash.
    pub project: Option<Project>,
    #[serde(flatten)]
    pub verdict: ImportVerdict,
}

/// What adding one picked file does.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(
    tag = "verdict",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum ImportVerdict {
    /// Copied into `folder`, in the place of the entry at `replaces`: the player's own file of the same mod or project, or a file of the same name.
    Add {
        folder: PackFolder,
        replaces: Option<String>,
    },
    /// The instance holds this very file, at the path `at`.
    Installed { at: String },
    /// The modpack ships this mod or project, at the path `at`.
    InModpack { at: String },
    /// Another picked file, named `of`, is the same file, mod or project.
    Twice { of: String },
    /// A modpack, which is added from the Library.
    Modpack,
    /// Not a mod, a resource pack or a shader.
    Unsupported,
    /// The file could not be read.
    Unreadable,
}

/// Mods, resource packs and shaders the player brings into one instance from files on the computer: matched to their projects by hash, then copied into place.
#[derive(Clone, Copy)]
pub struct ContentImport<'a> {
    installer: &'a Installer,
}

struct Planned {
    shown: ImportFile,
    source: PathBuf,
    sha1: Option<Sha1>,
    identified: Option<(Identified, Vec<ContentDependency>)>,
}

struct Read {
    path: String,
    source: PathBuf,
    file_name: String,
    size: u64,
    looked: Result<Looked, ImportVerdict>,
}

struct Looked {
    folder: PackFolder,
    sha1: Sha1,
    fingerprint: u32,
    info: FileInfo,
}

impl<'a> ContentImport<'a> {
    pub(crate) fn new(installer: &'a Installer) -> Self {
        Self { installer }
    }

    /// What adding each of these files would do, in the order given and each path once: a `.jar` is a mod, a `.zip` with a `shaders` folder at its root a shader, one with `pack.mcmeta` a resource pack, and a CurseForge or Modrinth modpack is refused. Each file is matched to its project by its hashes as the contents listing matches a file put there by hand. A file the instance holds byte for byte is not added again, nor one whose mod or project the modpack ships; one whose mod or project the player added, or whose name is taken, takes that entry's place. Of two picked files of the same mod or project only the first is added.
    pub async fn plan(
        self,
        paths: &[String],
        modrinth: &impl ContentSource,
        curseforge: &impl ContentSource,
    ) -> Result<Vec<ImportFile>, InstallError> {
        Ok(self
            .planned(paths, modrinth, curseforge)
            .await?
            .into_iter()
            .map(|planned| planned.shown)
            .collect())
    }

    /// Adds these files as `plan` says, planning again first: copies each that is added into its folder and takes the entry it replaces out. A file matched to a project is recorded as added through the launcher, with its dependencies as its site names them. The record is written after the files, also when a later file fails. Refused while the instance is busy.
    pub async fn add(
        self,
        paths: &[String],
        modrinth: &impl ContentSource,
        curseforge: &impl ContentSource,
    ) -> Result<ContentInstalled, InstallError> {
        let installer = self.installer;
        let _running = installer.claim()?;
        let planned = self.planned(paths, modrinth, curseforge).await?;
        let manager = installer.manage();
        let (record, mut added) = manager.record_and_added().await?;
        let entries = manager.entries(record.as_ref(), &added).await?;
        let instance = installer.instance.folder();
        let staging = instance.join(CONTENT_STAGING_DIR);
        clear_content_staging(&staging).await?;

        let now = seconds_now();
        let mut done = ContentInstalled::default();
        let mut failed = None;
        for planned in planned {
            let ImportVerdict::Add { folder, replaces } = &planned.shown.verdict else {
                done.skipped.push(planned.shown.file_name);
                continue;
            };
            let replaced = replaces
                .as_deref()
                .and_then(|path| entry_at(&entries, path));
            match self
                .place(&staging, &planned, *folder, replaced, now, &mut added)
                .await
            {
                Ok(path) => {
                    log::info!("added {path} from {}", planned.source.display());
                    done.installed.push(path);
                }
                Err(error) => {
                    failed = Some(error);
                    break;
                }
            }
        }
        let written = content::write_added(instance, &added)
            .await
            .map_err(InstallError::Disk);
        let _ = fs::remove_dir_all(&staging).await;
        if let Some(error) = failed {
            return Err(error);
        }
        written?;
        Ok(done)
    }

    async fn place(
        self,
        staging: &Path,
        planned: &Planned,
        folder: PackFolder,
        replaced: Option<&ContentEntry>,
        now: u64,
        added: &mut content::Added,
    ) -> Result<String, InstallError> {
        let instance = self.installer.instance.folder();
        let file_name = &planned.shown.file_name;
        let path = free_path(instance, folder, file_name, replaced).await?;
        fs::create_dir_all(staging)
            .await
            .map_err(InstallError::Disk)?;
        let copy = staging.join(file_name);
        fs::copy(&planned.source, &copy)
            .await
            .map_err(InstallError::Disk)?;
        swap_in(instance, &copy, folder, &path, replaced).await?;
        if let Some(entry) = replaced {
            added.forget_at(&entry.path);
        }
        let (Some(sha1), Some((identified, dependencies))) = (planned.sha1, &planned.identified)
        else {
            return Ok(path);
        };
        let Some(source) = AddedSource::of(
            &identified.source,
            &identified.project_id,
            &identified.file_id,
        ) else {
            return Ok(path);
        };
        added.files.push(AddedFile {
            source,
            path: path.clone(),
            size: planned.shown.size,
            sha1,
            added_at: now,
            dependencies: dependencies.clone(),
        });
        Ok(path)
    }

    async fn planned(
        self,
        paths: &[String],
        modrinth: &impl ContentSource,
        curseforge: &impl ContentSource,
    ) -> Result<Vec<Planned>, InstallError> {
        let installer = self.installer;
        let manager = installer.manage();
        let (record, added) = manager.record_and_added().await?;
        let entries = manager.entries(record.as_ref(), &added).await?;
        let mut unique: Vec<String> = Vec::new();
        for path in paths {
            if !unique.contains(path) {
                unique.push(path.clone());
            }
        }
        let instance = installer.instance.folder().to_owned();
        let installed: Vec<(String, u64)> = entries
            .iter()
            .filter(|entry| entry.kind == EntryKind::File)
            .map(|entry| (entry.path.clone(), entry.size))
            .collect();
        let (reads, installed_sha1s) =
            blocking(move || Ok(read_all(&instance, unique, &installed))).await?;

        let matches = self.match_reads(&reads, modrinth, curseforge).await;
        let cache = &installer.shared.cache;
        let inspected =
            identify::inspect_entries(installer.instance.folder(), entries.clone(), cache).await;
        let by_mod_id = paths_by_mod_id(&inspected);

        let mut taken = Taken::default();
        let mut planned = Vec::with_capacity(reads.len());
        for read in reads {
            let held = Held {
                entries: &entries,
                sha1s: &installed_sha1s,
                by_mod_id: &by_mod_id,
            };
            planned.push(plan_read(read, &matches, &held, &mut taken));
        }
        Ok(planned)
    }

    async fn match_reads(
        self,
        reads: &[Read],
        modrinth: &impl ContentSource,
        curseforge: &impl ContentSource,
    ) -> Matches {
        let installer = self.installer;
        let mut sha1s: Vec<String> = Vec::new();
        let mut fingerprints: HashMap<String, u32> = HashMap::new();
        for looked in reads.iter().filter_map(|read| read.looked.as_ref().ok()) {
            let sha1 = looked.sha1.to_string();
            if !sha1s.contains(&sha1) {
                sha1s.push(sha1.clone());
            }
            fingerprints.insert(sha1, looked.fingerprint);
        }
        let sites = installer.sites(modrinth, curseforge);
        let matches = identify::match_hashes(&sha1s, &fingerprints, &sites).await;
        if matches.modrinth_failed {
            installer.modrinth_failed();
        }
        if matches.app_failed {
            installer.fingerprints_failed();
        }
        let mut projects: HashMap<ProjectKey, Project> = matches
            .projects
            .into_iter()
            .map(|project| (ProjectKey::of(&project), project))
            .collect();
        let missing: Vec<ProjectKey> = matches
            .found
            .values()
            .map(|(identified, _)| identified.project_key())
            .filter(|key| !projects.contains_key(key))
            .collect();
        if !missing.is_empty() {
            for cached in sites.cache.lookup(missing).await {
                projects.insert(ProjectKey::of(&cached.project), cached.project);
            }
        }
        Matches {
            found: matches.found,
            projects,
        }
    }
}

struct Matches {
    found: HashMap<String, (Identified, Vec<ContentDependency>)>,
    projects: HashMap<ProjectKey, Project>,
}

struct Held<'a> {
    entries: &'a [ContentEntry],
    sha1s: &'a HashMap<String, Sha1>,
    by_mod_id: &'a HashMap<String, String>,
}

fn plan_read(read: Read, matches: &Matches, held: &Held<'_>, taken: &mut Taken) -> Planned {
    let Read {
        path,
        source,
        file_name,
        size,
        looked,
    } = read;
    let looked = match looked {
        Ok(looked) => looked,
        Err(verdict) => {
            return Planned {
                shown: ImportFile {
                    path,
                    title: identify::without_ending(&file_name),
                    file_name,
                    size,
                    version: None,
                    project: None,
                    verdict,
                },
                source,
                sha1: None,
                identified: None,
            };
        }
    };
    let identified = matches.found.get(&looked.sha1.to_string()).cloned();
    let project_key = identified.as_ref().map(|(found, _)| found.project_key());
    let project = project_key
        .as_ref()
        .and_then(|key| matches.projects.get(key))
        .cloned();
    let mod_id = looked.info.mod_id.clone();
    let name = format!("{}/{file_name}", looked.folder.name());
    let clash = Clash {
        folder: looked.folder,
        sha1: looked.sha1,
        mod_id: mod_id.as_deref(),
        project: project_key.as_ref(),
        name: &name,
    };
    let verdict = match taken.by(&clash) {
        Some(first) => ImportVerdict::Twice {
            of: first.to_owned(),
        },
        None => verdict_of(&clash, held),
    };
    if matches!(verdict, ImportVerdict::Add { .. }) {
        taken.take(&clash, &file_name);
    }
    Planned {
        shown: ImportFile {
            path,
            title: project
                .as_ref()
                .map(|project| project.name.clone())
                .or_else(|| looked.info.name.clone())
                .unwrap_or_else(|| identify::without_ending(&file_name)),
            file_name,
            size,
            version: looked.info.version.clone(),
            project,
            verdict,
        },
        source,
        sha1: Some(looked.sha1),
        identified,
    }
}

fn paths_by_mod_id(inspected: &[(ContentEntry, FileInfo)]) -> HashMap<String, String> {
    let mut by_mod_id: HashMap<String, String> = HashMap::new();
    for (entry, info) in inspected {
        let Some(mod_id) = info
            .mod_id
            .clone()
            .filter(|_| entry.folder == PackFolder::Mods)
        else {
            continue;
        };
        let of_pack = matches!(entry.origin, ContentOrigin::Pack { .. });
        by_mod_id
            .entry(mod_id)
            .and_modify(|path| {
                if of_pack {
                    path.clone_from(&entry.path);
                }
            })
            .or_insert_with(|| entry.path.clone());
    }
    by_mod_id
}

struct Clash<'c> {
    folder: PackFolder,
    sha1: Sha1,
    mod_id: Option<&'c str>,
    project: Option<&'c ProjectKey>,
    name: &'c str,
}

#[derive(Default)]
struct Taken {
    sha1s: HashMap<Sha1, String>,
    mod_ids: HashMap<String, String>,
    projects: HashMap<ProjectKey, String>,
    names: HashMap<String, String>,
}

impl Taken {
    fn by(&self, clash: &Clash) -> Option<&str> {
        self.sha1s
            .get(&clash.sha1)
            .or_else(|| clash.mod_id.and_then(|id| self.mod_ids.get(id)))
            .or_else(|| clash.project.and_then(|project| self.projects.get(project)))
            .or_else(|| self.names.get(&key(clash.name)))
            .map(String::as_str)
    }

    fn take(&mut self, clash: &Clash, file_name: &str) {
        self.sha1s.insert(clash.sha1, file_name.to_owned());
        if let Some(id) = clash.mod_id {
            self.mod_ids.insert(id.to_owned(), file_name.to_owned());
        }
        if let Some(project) = clash.project {
            self.projects.insert(project.clone(), file_name.to_owned());
        }
        self.names.insert(key(clash.name), file_name.to_owned());
    }
}

fn verdict_of(clash: &Clash, held: &Held<'_>) -> ImportVerdict {
    let Held {
        entries,
        sha1s,
        by_mod_id,
    } = *held;
    let same_bytes = entries
        .iter()
        .find(|entry| entry.folder == clash.folder && sha1s.get(&entry.path) == Some(&clash.sha1));
    if let Some(entry) = same_bytes {
        return ImportVerdict::Installed {
            at: entry.path.clone(),
        };
    }
    let same_mod = clash
        .mod_id
        .and_then(|id| by_mod_id.get(id))
        .and_then(|path| entry_at(entries, path));
    let same_project = clash.project.and_then(|project| {
        entries
            .iter()
            .find(|entry| entry.project_key().as_ref() == Some(project))
    });
    let same_name =
        entry_at(entries, clash.name).or_else(|| entry_at(entries, &toggled(clash.name)));
    let of_pack = [same_name, same_mod, same_project]
        .into_iter()
        .flatten()
        .find(|entry| matches!(entry.origin, ContentOrigin::Pack { .. }));
    if let Some(entry) = of_pack {
        return ImportVerdict::InModpack {
            at: entry.path.clone(),
        };
    }
    match same_name.or(same_mod).or(same_project) {
        Some(entry) => ImportVerdict::Add {
            folder: clash.folder,
            replaces: Some(entry.path.clone()),
        },
        None => ImportVerdict::Add {
            folder: clash.folder,
            replaces: None,
        },
    }
}

fn read_all(
    instance: &Path,
    paths: Vec<String>,
    installed: &[(String, u64)],
) -> (Vec<Read>, HashMap<String, Sha1>) {
    let reads: Vec<Read> = paths.into_iter().map(read_one).collect();
    let sizes: HashSet<u64> = reads
        .iter()
        .filter(|read| read.looked.is_ok())
        .map(|read| read.size)
        .collect();
    let installed_sha1s = installed
        .iter()
        .filter(|(_, size)| sizes.contains(size))
        .filter_map(|(path, _)| {
            let sha1 = Sha1::read(&instance.join(path)).ok()?;
            Some((path.clone(), sha1))
        })
        .collect();
    (reads, installed_sha1s)
}

fn read_one(path: String) -> Read {
    let source = PathBuf::from(&path);
    let file_name = source
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.clone());
    let (size, looked) = match std::fs::metadata(&source) {
        Ok(found) if found.is_file() => (found.len(), look(&source, &file_name)),
        Ok(_) => (0, Err(ImportVerdict::Unsupported)),
        Err(error) => {
            log::debug!("{path} could not be read: {error}");
            (0, Err(ImportVerdict::Unreadable))
        }
    };
    Read {
        path,
        source,
        file_name,
        size,
        looked,
    }
}

fn look(source: &Path, file_name: &str) -> Result<Looked, ImportVerdict> {
    let folder = folder_of(source, file_name)?;
    let (sha1, fingerprint) = hash::hashes_of(source).map_err(|error| {
        log::debug!("{} could not be hashed: {error}", source.display());
        ImportVerdict::Unreadable
    })?;
    let info = inspect::inspect(source, folder, EntryKind::File).unwrap_or_default();
    Ok(Looked {
        folder,
        sha1,
        fingerprint,
        info,
    })
}

fn folder_of(source: &Path, file_name: &str) -> Result<PackFolder, ImportVerdict> {
    let lower = file_name.to_lowercase();
    if lower.ends_with(".mrpack") {
        return Err(ImportVerdict::Modpack);
    }
    let jar = lower.ends_with(".jar");
    if !jar && !lower.ends_with(".zip") {
        return Err(ImportVerdict::Unsupported);
    }
    let opened = File::open(source)
        .map_err(io::Error::other)
        .and_then(|file| ZipArchive::new(file).map_err(io::Error::other));
    let archive = match opened {
        Ok(archive) => archive,
        Err(error) => {
            log::debug!("{} could not be opened: {error}", source.display());
            return Err(ImportVerdict::Unreadable);
        }
    };
    if jar {
        return Ok(PackFolder::Mods);
    }
    let names: Vec<String> = archive
        .file_names()
        .filter_map(|name| name.ok().map(|name| name.into_owned()))
        .collect();
    if names
        .iter()
        .any(|name| MODPACK_MANIFESTS.contains(&name.as_str()))
    {
        return Err(ImportVerdict::Modpack);
    }
    if names.iter().any(|name| name.starts_with(SHADERS_DIR)) {
        return Ok(PackFolder::Shaderpacks);
    }
    if names.iter().any(|name| name == PACK_META) {
        return Ok(PackFolder::Resourcepacks);
    }
    Err(ImportVerdict::Unsupported)
}

#[cfg(test)]
mod tests;
