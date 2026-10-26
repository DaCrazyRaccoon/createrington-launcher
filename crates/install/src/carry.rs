use std::{
    collections::{BTreeMap, HashSet},
    io,
    path::{Component, Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use tokio::fs;

use crate::{
    download::{move_into_place, part_path},
    error::InstallError,
    history::{DownloadAction, DownloadItem, DownloadKind},
    installer::{Installer, Step, Stop},
    layout::safe_relative,
    marker::{self, Versioned},
    pack::{self, DISABLED_SUFFIX},
    progress::Progress,
    runtime::is_ready,
    world_lock::{world_open, SESSION_LOCK},
};

/// Notes, in the instance, the files of another launcher's instance that wait to be copied in.
pub(crate) const CARRY_FILE: &str = "import.json";
const SAVES: &str = "saves";
const MODS: &str = "mods";
/// The folders where what the instance holds already stays: the modpack's own content is not replaced by the other launcher's copy.
const CONTENT_FOLDERS: [&str; 3] = [MODS, "resourcepacks", "shaderpacks"];
const JAR: &str = ".jar";

/// The files of another launcher's instance that an instance takes over: noted by `Carrying::prepare`, copied by the next run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Carry {
    /// The game folder of the other launcher's instance.
    pub from: PathBuf,
    /// The launcher the files come from, as the player calls it, like `CurseForge app`.
    pub source: String,
    /// The entries of that game folder to copy, by name, like `saves` or `options.txt`.
    pub entries: Vec<String>,
    /// The worlds that come in under another folder name, because the instance had a world by their name when the import was prepared.
    #[serde(default)]
    pub renamed: BTreeMap<String, String>,
}

impl Versioned for Carry {
    const FORMAT: u32 = 1;
}

/// One file of a carry, with where it goes.
struct Copy {
    from: PathBuf,
    to: PathBuf,
    size: u64,
    /// A jar in `mods`, which stays out when the instance carries its mod already.
    jar: bool,
}

/// The files of another launcher's instance that one instance takes over: noted first, then copied by the end of the next install, or by a run of their own when the modpack is installed already.
#[derive(Clone, Copy)]
pub struct Carrying<'a> {
    installer: &'a Installer,
}

impl<'a> Carrying<'a> {
    pub(crate) fn new(installer: &'a Installer) -> Self {
        Self { installer }
    }

    /// Notes `carry` in the instance for its next run. An entry that is not one plain name, or that names one of the launcher's own files, is left out. A world whose folder name the instance has already comes in under the next free name, `world (1)`, decided now, so a run that is cancelled and started again brings each world to the same place. Refused while a run is on.
    pub async fn prepare(self, mut carry: Carry) -> Result<(), InstallError> {
        let _claimed = self.installer.claim()?;
        let instance = self.installer.instance.folder();
        carry.entries.retain(|entry| is_entry(entry));
        carry.renamed = match carry.entries.iter().any(|entry| entry == SAVES) {
            true => renamed_worlds(&carry.from.join(SAVES), &instance.join(SAVES))
                .await
                .map_err(InstallError::Disk)?,
            false => BTreeMap::new(),
        };
        marker::write(&instance.join(CARRY_FILE), &carry)
            .await
            .map_err(InstallError::Disk)?;
        log::info!(
            "the instance takes {} from {} once its modpack is installed",
            carry.entries.join(", "),
            carry.from.display()
        );
        Ok(())
    }

    /// Whether the files have to wait for an install: the instance's modpack is not installed yet, or the game it runs on is not in the shared folder, as for a new instance without a modpack whose Minecraft version or loader no other instance installed. Otherwise `run` copies them now: the window starts no install for an instance that is ready to play.
    pub async fn waits_for_install(self) -> Result<bool, InstallError> {
        let Some(game) = self.installer.game().await? else {
            return Ok(true);
        };
        let shared = self.installer.shared.layout.shared();
        Ok(!is_ready(&shared, &game).await?)
    }

    /// Copies what `prepare` noted, as a run of its own that shows its progress and can be cancelled. For an instance whose modpack is installed already: any other gets the files at the end of its install. Nothing noted ends at once.
    pub async fn run(self) -> Result<(), InstallError> {
        let (_running, progress) = self.installer.begin(Stop::Possible)?;
        let result = self
            .installer
            .unless_cancelled(self.carry_pending(&progress))
            .await;
        self.installer.finish(result).await
    }

    /// Copies what `prepare` noted into the instance, as part of a run that has the instance claimed, and takes the note away once every file is in. Files of the instance's own are replaced, except in `mods`, `resourcepacks` and `shaderpacks`, where what the modpack installed stays, and a jar whose mod a switched on jar of the instance carries is left out. A world the other launcher's game has open is refused before anything is copied. A run that stops halfway keeps the note, and the next one copies everything again.
    pub(crate) async fn carry_pending(self, progress: &Progress) -> Result<(), InstallError> {
        let installer = self.installer;
        let instance = installer.instance.folder();
        let noted = instance.join(CARRY_FILE);
        let Some(carry) = marker::read::<Carry>(&noted).await? else {
            return Ok(());
        };
        if !fs::try_exists(&carry.from).await.unwrap_or(false) {
            return Err(InstallError::ImportSourceGone);
        }
        if !installer.has_declared() {
            let (name, icon_url) = installer.instance.shown_now().await;
            let item = DownloadItem {
                kind: DownloadKind::Other,
                action: DownloadAction::Install,
                name,
                file: format!("Files from the {}", carry.source),
                icon_url,
            };
            installer.declare_shown(vec![item], false).await;
        }
        installer.update_step(Some(Step::Import));
        if carry.entries.iter().any(|entry| entry == SAVES) && any_world_open(&carry.from).await {
            return Err(InstallError::WorldOpen(carry.source.clone()));
        }

        let planned = {
            let carry = carry.clone();
            let instance = instance.to_owned();
            tokio::task::spawn_blocking(move || copies_of(&carry, &instance))
                .await
                .map_err(|error| InstallError::Disk(io::Error::other(error)))?
                .map_err(InstallError::Disk)?
        };
        let copies = self.without_carried_mods(planned).await?;
        let total: u64 = copies.iter().map(|copy| copy.size).sum();
        installer.fits(total).await?;
        progress.expect(total);
        progress.expect_files(copies.len());
        let copied = async {
            for copy in &copies {
                if let Some(parent) = copy.to.parent() {
                    fs::create_dir_all(parent).await?;
                }
                let part = part_path(&copy.to);
                fs::copy(&copy.from, &part).await?;
                move_into_place(&part, &copy.to).await?;
                progress.advance(copy.size);
                progress.advance_file();
            }
            fs::remove_file(&noted).await
        };
        let copied = copied.await.map_err(InstallError::Disk);
        installer.told_when_full(copied, progress).await?;
        log::info!(
            "copied {} files ({total} bytes) from {}",
            copies.len(),
            carry.from.display()
        );
        Ok(())
    }

    /// `copies` without the jars whose mod a switched on jar of the instance carries already, read off the jars themselves.
    async fn without_carried_mods(self, copies: Vec<Copy>) -> Result<Vec<Copy>, InstallError> {
        if !copies.iter().any(|copy| copy.jar) {
            return Ok(copies);
        }
        let manager = self.installer.manage();
        let (record, added) = manager.record_and_added().await?;
        let entries = manager.entries(record.as_ref(), &added).await?;
        let carried: HashSet<String> = manager
            .enabled_jars_by_mod_id(&entries)
            .await
            .into_keys()
            .collect();
        let mut kept = Vec::with_capacity(copies.len());
        for copy in copies {
            if copy.jar {
                if let Some(mod_id) = pack::mod_id_of(copy.from.clone()).await {
                    if carried.contains(&mod_id) {
                        log::info!(
                            "{} stays out, the instance carries its mod {mod_id} already",
                            copy.from.display()
                        );
                        continue;
                    }
                }
            }
            kept.push(copy);
        }
        Ok(kept)
    }
}

/// Whether `entry` is one plain name of a game folder that is not one of the launcher's own files.
fn is_entry(entry: &str) -> bool {
    safe_relative(entry).is_some_and(|path| path.components().count() == 1)
        && !pack::is_launcher_file(entry)
}

/// The worlds of `from` whose folder name `to` has already, each with the next name `to` has free.
async fn renamed_worlds(from: &Path, to: &Path) -> io::Result<BTreeMap<String, String>> {
    let from = from.to_owned();
    let to = to.to_owned();
    tokio::task::spawn_blocking(move || {
        let mut renamed = BTreeMap::new();
        let mut taken: HashSet<String> = HashSet::new();
        for name in folder_names(&to)? {
            taken.insert(name.to_lowercase());
        }
        for name in folder_names(&from)? {
            if !taken.contains(&name.to_lowercase()) {
                continue;
            }
            let free = (1..)
                .map(|number| format!("{name} ({number})"))
                .find(|candidate| !taken.contains(&candidate.to_lowercase()))
                .unwrap_or_else(|| name.clone());
            taken.insert(free.to_lowercase());
            renamed.insert(name, free);
        }
        Ok(renamed)
    })
    .await
    .map_err(io::Error::other)?
}

/// The names of the folders in `folder`, none when it is missing.
fn folder_names(folder: &Path) -> io::Result<Vec<String>> {
    let entries = match std::fs::read_dir(folder) {
        Ok(entries) => entries,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(error) => return Err(error),
    };
    let mut names = Vec::new();
    for entry in entries {
        let entry = entry?;
        if entry.file_type()?.is_dir() {
            names.push(entry.file_name().to_string_lossy().into_owned());
        }
    }
    Ok(names)
}

async fn any_world_open(from: &Path) -> bool {
    let saves = from.join(SAVES);
    tokio::task::spawn_blocking(move || {
        folder_names(&saves)
            .unwrap_or_default()
            .iter()
            .any(|world| world_open(&saves.join(world)))
    })
    .await
    .unwrap_or(false)
}

/// Every file `carry` brings into `instance`, with where it goes. Links are not followed and a world's session lock is left behind. A file in a content folder that the instance holds already, switched on or off, stays the instance's.
fn copies_of(carry: &Carry, instance: &Path) -> io::Result<Vec<Copy>> {
    let mut copies = Vec::new();
    for entry in &carry.entries {
        let from = carry.from.join(entry);
        let metadata = match std::fs::symlink_metadata(&from) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if metadata.is_file() {
            copies.push(Copy {
                to: instance.join(entry),
                from,
                size: metadata.len(),
                jar: false,
            });
        } else if metadata.is_dir() {
            let mut folders = vec![(from, PathBuf::from(entry))];
            while let Some((folder, relative)) = folders.pop() {
                for child in std::fs::read_dir(&folder)? {
                    let child = child?;
                    let kind = child.file_type()?;
                    let name = child.file_name();
                    let relative = relative.join(&name);
                    if kind.is_dir() {
                        folders.push((child.path(), relative));
                    } else if kind.is_file() && name != SESSION_LOCK {
                        let to = instance.join(placed(&relative, &carry.renamed));
                        let content = in_content_folder(&relative);
                        if content && held_already(&to) {
                            continue;
                        }
                        copies.push(Copy {
                            jar: content && is_mod_jar(&relative),
                            from: child.path(),
                            to,
                            size: child.metadata()?.len(),
                        });
                    }
                }
            }
        }
    }
    Ok(copies)
}

/// Where a file of the other instance goes, relative to the game folder: the same path, under a world's new name when it was renamed.
fn placed(relative: &Path, renamed: &BTreeMap<String, String>) -> PathBuf {
    let mut parts = relative.components();
    let (Some(Component::Normal(first)), Some(Component::Normal(world))) =
        (parts.next(), parts.next())
    else {
        return relative.to_owned();
    };
    if first != SAVES {
        return relative.to_owned();
    }
    match renamed.get(&*world.to_string_lossy()) {
        Some(name) => Path::new(SAVES).join(name).join(parts.as_path()),
        None => relative.to_owned(),
    }
}

fn in_content_folder(relative: &Path) -> bool {
    let first = relative.components().next();
    matches!(first, Some(Component::Normal(name)) if CONTENT_FOLDERS.iter().any(|folder| name == *folder))
}

fn is_mod_jar(relative: &Path) -> bool {
    let mut parts = relative.components();
    let in_mods = matches!(parts.next(), Some(Component::Normal(name)) if name == MODS);
    let name = relative.to_string_lossy().to_lowercase();
    let name = name.strip_suffix(DISABLED_SUFFIX).unwrap_or(&name);
    in_mods && parts.count() == 1 && name.ends_with(JAR)
}

/// Whether the instance holds the file at `to`, switched on or off.
fn held_already(to: &Path) -> bool {
    let name = to.to_string_lossy();
    let toggled = match name.strip_suffix(DISABLED_SUFFIX) {
        Some(enabled) => PathBuf::from(enabled),
        None => PathBuf::from(format!("{name}{DISABLED_SUFFIX}")),
    };
    to.exists() || toggled.exists()
}

#[cfg(test)]
mod tests;
