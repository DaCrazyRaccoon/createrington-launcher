use std::{
    collections::HashSet,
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
    manage::is_gone,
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
/// What a world being copied in is called next to the worlds until all of it is in: `.<world>.importing`.
const STAGING_PREFIX: &str = ".";
const STAGING_SUFFIX: &str = ".importing";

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

/// What a carry copies: the files, and the worlds that come in under a staging name and take their own once all of them are in.
#[derive(Default)]
struct Planned {
    copies: Vec<Copy>,
    worlds: Vec<String>,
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

    /// Notes `carry` in the instance for its next run. An entry that is not one plain name, or that names one of the launcher's own files, is left out. Refused while a run is on, and with `ImportWaiting` while the note of an earlier import waits for the instance's install, which a new one would drop unseen.
    pub async fn prepare(self, mut carry: Carry) -> Result<(), InstallError> {
        let _claimed = self.installer.claim()?;
        let instance = self.installer.instance.folder();
        let noted = instance.join(CARRY_FILE);
        if marker::read::<Carry>(&noted).await?.is_some() {
            return Err(InstallError::ImportWaiting);
        }
        carry.entries.retain(|entry| is_entry(entry));
        marker::write(&noted, &carry)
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

    /// Copies what `prepare` noted into the instance, as part of a run that has the instance claimed. The note is taken away as the copy starts: an import is tried once, and one that fails, is cancelled or is cut off is not tried again by a later run, which would copy stale files over what the player changed since; the player imports again instead. Files of the instance's own are replaced, except in `mods`, `resourcepacks` and `shaderpacks`, where what the modpack installed stays, and a jar whose mod a switched on jar of the instance carries is left out. Each file is copied next to its place and moved in when complete, and each world is copied under a staging name and takes its own name, or the next free one like `world (1)`, once all of it is in, so a copy that stops leaves no half file and no half world. A world the other launcher's game has open is refused before anything is copied.
    pub(crate) async fn carry_pending(self, progress: &Progress) -> Result<(), InstallError> {
        let installer = self.installer;
        let instance = installer.instance.folder();
        let noted = instance.join(CARRY_FILE);
        let Some(carry) = marker::read::<Carry>(&noted).await? else {
            return Ok(());
        };
        match fs::remove_file(&noted).await {
            Ok(()) => {}
            Err(error) if is_gone(&error) => {}
            Err(error) => return Err(InstallError::Disk(error)),
        }
        let saves = instance.join(SAVES);
        remove_staged_worlds(&saves).await;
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
            tokio::task::spawn_blocking(move || planned_of(&carry, &instance))
                .await
                .map_err(|error| InstallError::Disk(io::Error::other(error)))?
                .map_err(InstallError::Disk)?
        };
        let copies = self.without_carried_mods(planned.copies).await?;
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
            for world in &planned.worlds {
                let staged = saves.join(staging_name(world));
                if !fs::try_exists(&staged).await.unwrap_or(false) {
                    continue;
                }
                let name = free_world_name(&saves, world).await?;
                move_into_place(&staged, &saves.join(&name)).await?;
                if name != *world {
                    log::info!(
                        "the world {world} came in as {name}, the instance has one by its name"
                    );
                }
            }
            Ok(())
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

/// Whether `entry` is one plain name of a game folder that is not one of the launcher's own files, or one jar in `mods`, as an import of only the mods a modpack does not ship names them.
fn is_entry(entry: &str) -> bool {
    let Some(path) = safe_relative(entry) else {
        return false;
    };
    match path.components().count() {
        1 => !pack::is_launcher_file(entry),
        2 => is_mod_jar(&path),
        _ => false,
    }
}

fn staging_name(world: &str) -> String {
    format!("{STAGING_PREFIX}{world}{STAGING_SUFFIX}")
}

fn is_staging_name(name: &str) -> bool {
    name.starts_with(STAGING_PREFIX) && name.ends_with(STAGING_SUFFIX)
}

/// Takes away what a copy that was cut off left of its worlds under their staging names.
async fn remove_staged_worlds(saves: &Path) {
    let Ok(names) = folder_names(saves) else {
        return;
    };
    for name in names.iter().filter(|name| is_staging_name(name)) {
        if let Err(error) = fs::remove_dir_all(saves.join(name)).await {
            log::warn!("{name} of an earlier import stays in the saves folder: {error}");
        }
    }
}

/// `world` when `saves` has no folder of that name, else the first of `world (1)`, `world (2)` and so on it has free.
async fn free_world_name(saves: &Path, world: &str) -> io::Result<String> {
    let taken: HashSet<String> = folder_names(saves)?
        .into_iter()
        .map(|name| name.to_lowercase())
        .collect();
    if !taken.contains(&world.to_lowercase()) {
        return Ok(world.to_owned());
    }
    Ok((1..)
        .map(|number| format!("{world} ({number})"))
        .find(|candidate| !taken.contains(&candidate.to_lowercase()))
        .unwrap_or_else(|| world.to_owned()))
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

/// Every file `carry` brings into `instance`, with where it goes, and the worlds among them. Links are not followed and a world's session lock is left behind. A file in a content folder that the instance holds already, switched on or off, stays the instance's.
fn planned_of(carry: &Carry, instance: &Path) -> io::Result<Planned> {
    let mut planned = Planned::default();
    let mut worlds: HashSet<String> = HashSet::new();
    for entry in &carry.entries {
        let from = carry.from.join(entry);
        let metadata = match std::fs::symlink_metadata(&from) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if metadata.is_file() {
            let relative = Path::new(entry);
            let to = instance.join(entry);
            let content = in_content_folder(relative);
            if content && held_already(&to) {
                continue;
            }
            planned.copies.push(Copy {
                jar: content && is_mod_jar(relative),
                to,
                from,
                size: metadata.len(),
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
                        let (placed, world) = placed(&relative);
                        let to = instance.join(placed);
                        let content = in_content_folder(&relative);
                        if content && held_already(&to) {
                            continue;
                        }
                        if let Some(world) = world.filter(|world| worlds.insert(world.clone())) {
                            planned.worlds.push(world);
                        }
                        planned.copies.push(Copy {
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
    Ok(planned)
}

/// Where a file of the other instance goes, relative to the game folder, and the world it belongs to: the same path, a world's files under the world's staging name.
fn placed(relative: &Path) -> (PathBuf, Option<String>) {
    let mut parts = relative.components();
    let (Some(Component::Normal(first)), Some(Component::Normal(world))) =
        (parts.next(), parts.next())
    else {
        return (relative.to_owned(), None);
    };
    let rest = parts.as_path();
    if first != SAVES || rest.as_os_str().is_empty() {
        return (relative.to_owned(), None);
    }
    let world = world.to_string_lossy().into_owned();
    let placed = Path::new(SAVES).join(staging_name(&world)).join(rest);
    (placed, Some(world))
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
