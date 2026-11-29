use std::{
    collections::HashSet,
    io,
    path::{Component, Path, PathBuf},
};

use launcher_api::PackFolder;
use launcher_core::files::{self, blocking_or_none};
use serde::{Deserialize, Serialize};
use tokio::fs;

use crate::{
    abandon::{self, Abandoned},
    content::{folder_of, is_jar_name, ContentPath},
    download::part_path,
    error::{blocking, InstallError},
    history::{DownloadAction, DownloadItem, DownloadKind},
    installer::{Installer, Step},
    instance::InstanceId,
    layout::single_name,
    manage::is_gone,
    marker::{self, Versioned},
    pack::{self, DISABLED_SUFFIX},
    progress::Progress,
    runtime::is_ready,
    world_lock::{is_world_open, SESSION_LOCK},
};

/// Notes, in the instance, the files of another launcher's instance that wait to be copied in.
pub(crate) const CARRY_FILE: &str = "import.json";
pub(crate) const SAVES: &str = "saves";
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
    /// The instance of the launcher this one takes the place of, when the import was to replace one. It is not touched here: `Carrying::run` and an install answer it once the files are in, and the caller removes it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub replaces: Option<InstanceId>,
}

impl Versioned for Carry {
    const FORMAT: u32 = 1;
}

impl Carry {
    fn is_as_prepared(&self) -> bool {
        self.from.is_absolute() && self.entries.iter().all(|entry| is_entry(entry))
    }
}

struct Copy {
    from: PathBuf,
    to: PathBuf,
    size: u64,
    jar: bool,
}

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

    /// Copies what `prepare` noted, as a run of its own that shows its progress and can be cancelled. For an instance whose modpack is installed already: any other gets the files at the end of its install. Nothing noted ends at once. Answers the instance the note names to replace, as `carry_pending` does.
    pub async fn run(self) -> Result<Option<InstanceId>, InstallError> {
        let carry = |progress| async move { self.carry_pending(&progress).await };
        self.installer.run(carry).await
    }

    /// Copies what `prepare` noted into the instance, as part of a run that has the instance claimed. The note lies in the game folder, where a pack and the game write, so it is checked again as it is read: one with an entry `prepare` leaves out, with an entry that is on the disk a file the launcher keeps for itself under another name, or with a source that is no absolute path, is dropped whole before its source is touched, and nothing is copied and no instance named. The note is taken away as the copy starts: an import is tried once, and one that fails, is cancelled or is cut off is not tried again by a later run, which would copy stale files over what the player changed since; the player imports again instead. Files of the instance's own are replaced, except in `mods`, `resourcepacks` and `shaderpacks`, where what the modpack installed stays, and a jar whose mod a switched on jar of the instance carries is left out. Each file is copied next to its place and moved in when complete, and each world is copied under a staging name and takes its own name, or the next free one like `world (1)`, once all of it is in, so a copy that stops leaves no half file and no half world: one that fails or is cancelled takes its staging folders away as it ends, and what a copy that was cut off left under such a name goes the next time this step of the instance runs, at the end of an install or in a run of its own, noted or not, since an import is never run twice in one instance. A repair, and an install that fails before this step, leave it. A world the other launcher's game has open is refused before anything is copied. Answers the instance the note names to replace, only once everything is copied: a copy that fails or is cancelled names none, so the instance the player had stays.
    pub(crate) async fn carry_pending(
        self,
        progress: &Progress,
    ) -> Result<Option<InstanceId>, InstallError> {
        let installer = self.installer;
        let instance = installer.instance.folder();
        let noted = instance.join(CARRY_FILE);
        let carry = marker::read::<Carry>(&noted).await?;
        remove_staged_worlds(&instance.join(SAVES)).await;
        let Some(carry) = carry else {
            return Ok(None);
        };
        match fs::remove_file(&noted).await {
            Ok(()) => {}
            Err(error) if is_gone(&error) => {}
            Err(error) => return Err(InstallError::Disk(error)),
        }
        if !is_followed(&carry, instance).await {
            log::error!(
                "the import note of the instance is not one the launcher wrote, nothing is imported: it copies {} from {}",
                carry.entries.join(", "),
                carry.from.display()
            );
            return Ok(None);
        }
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
        if carry.entries.iter().any(|entry| entry == SAVES) && is_any_world_open(&carry.from).await
        {
            return Err(InstallError::WorldOpen(carry.source.clone()));
        }

        let planned = self.planned(&carry.from, &carry.entries).await?;
        let planned = Planned {
            copies: self.without_carried_mods(planned.copies).await?,
            worlds: planned.worlds,
        };
        self.place(&carry.from, planned, progress).await?;
        Ok(carry.replaces)
    }

    /// Copies `entries` of the game folder `from` into the instance as they are, the launcher's own files among them, for an instance that is made as a copy of another. Each file and each world lands as `carry_pending` lands them. Part of a run that has the instance claimed.
    pub(crate) async fn copy_all(
        self,
        from: &Path,
        entries: &[String],
        progress: &Progress,
    ) -> Result<(), InstallError> {
        let planned = self.planned(from, entries).await?;
        self.place(from, planned, progress).await
    }

    async fn planned(self, from: &Path, entries: &[String]) -> Result<Planned, InstallError> {
        let from = from.to_owned();
        let entries = entries.to_vec();
        let instance = self.installer.instance.folder().to_owned();
        blocking(move || planned_of(&from, &entries, &instance).map_err(InstallError::Disk)).await
    }

    async fn place(
        self,
        from: &Path,
        planned: Planned,
        progress: &Progress,
    ) -> Result<(), InstallError> {
        let installer = self.installer;
        let saves = installer.instance.folder().join(SAVES);
        let count = planned.copies.len();
        let total: u64 = planned.copies.iter().map(|copy| copy.size).sum();
        installer.fits(total).await?;
        progress.expect(total);
        progress.expect_files(count);
        let (_waiting, abandoned) = abandon::waiting();
        let counted = progress.clone();
        let copied = blocking(move || {
            copy_in(&planned, &saves, &counted, &abandoned).map_err(InstallError::Disk)
        })
        .await;
        installer.told_when_full(copied, progress).await?;
        log::info!(
            "copied {count} files ({total} bytes) from {}",
            from.display()
        );
        Ok(())
    }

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

async fn is_followed(carry: &Carry, instance: &Path) -> bool {
    if !carry.is_as_prepared() {
        return false;
    }
    for entry in &carry.entries {
        if pack::is_launcher_file_on_disk(instance, entry).await {
            return false;
        }
    }
    true
}

fn is_entry(entry: &str) -> bool {
    match single_name(entry) {
        Some(name) => !pack::is_launcher_file(name),
        None => ContentPath::parse(entry).is_some_and(ContentPath::is_mod_jar),
    }
}

fn staging_name(world: &str) -> String {
    format!("{STAGING_PREFIX}{world}{STAGING_SUFFIX}")
}

fn is_staging_name(name: &str) -> bool {
    name.starts_with(STAGING_PREFIX) && name.ends_with(STAGING_SUFFIX)
}

async fn remove_staged_worlds(saves: &Path) {
    let Ok(names) = folders_in(saves).await else {
        return;
    };
    for name in names.iter().filter(|name| is_staging_name(name)) {
        if let Err(error) = fs::remove_dir_all(saves.join(name)).await {
            log::warn!("{name} of an earlier import stays in the saves folder: {error}");
        }
    }
}

fn copy_in(
    planned: &Planned,
    saves: &Path,
    progress: &Progress,
    abandoned: &Abandoned,
) -> io::Result<()> {
    let landed = land(planned, saves, progress, abandoned);
    if landed.is_err() || abandoned.is_set() {
        for world in &planned.worlds {
            let staged = saves.join(staging_name(world));
            if let Err(error) = files::missing_is_fine(std::fs::remove_dir_all(&staged)) {
                log::warn!(
                    "{} of an import that stopped stays in the saves folder: {error}",
                    staged.display()
                );
            }
        }
    }
    landed
}

fn land(
    planned: &Planned,
    saves: &Path,
    progress: &Progress,
    abandoned: &Abandoned,
) -> io::Result<()> {
    for copy in &planned.copies {
        if abandoned.is_set() {
            return Ok(());
        }
        if let Some(parent) = copy.to.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let part = part_path(&copy.to);
        let moved =
            std::fs::copy(&copy.from, &part).and_then(|_| files::move_into_place(&part, &copy.to));
        if let Err(error) = moved {
            let _ = std::fs::remove_file(&part);
            return Err(error);
        }
        progress.advance(copy.size);
        progress.advance_file();
    }
    for world in &planned.worlds {
        if abandoned.is_set() {
            return Ok(());
        }
        let staged = saves.join(staging_name(world));
        if !staged.exists() {
            continue;
        }
        let name = free_world_name(saves, world)?;
        files::move_into_place(&staged, &saves.join(&name))?;
        if name != *world {
            log::info!("the world {world} came in as {name}, the instance has one by its name");
        }
    }
    Ok(())
}

fn free_world_name(saves: &Path, world: &str) -> io::Result<String> {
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

async fn folders_in(folder: &Path) -> io::Result<Vec<String>> {
    let folder = folder.to_owned();
    files::blocking(std::convert::identity, move || folder_names(&folder)).await
}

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

async fn is_any_world_open(from: &Path) -> bool {
    let saves = from.join(SAVES);
    blocking_or_none("the look for an open world to import", move || {
        folder_names(&saves)
            .unwrap_or_default()
            .iter()
            .any(|world| is_world_open(&saves.join(world)))
    })
    .await
    .unwrap_or(false)
}

fn planned_of(from: &Path, entries: &[String], instance: &Path) -> io::Result<Planned> {
    let mut planned = Planned::default();
    let mut worlds: HashSet<String> = HashSet::new();
    for entry in entries {
        let from = from.join(entry);
        let metadata = match std::fs::symlink_metadata(&from) {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error),
        };
        if metadata.is_file() {
            let relative = Path::new(entry);
            let to = instance.join(entry);
            if content_folder_of(relative).is_some() && is_held_already(&to) {
                continue;
            }
            planned.copies.push(Copy {
                jar: is_mod_jar(relative),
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
                        if content_folder_of(&relative).is_some() && is_held_already(&to) {
                            continue;
                        }
                        if let Some(world) = world.filter(|world| worlds.insert(world.clone())) {
                            planned.worlds.push(world);
                        }
                        planned.copies.push(Copy {
                            jar: is_mod_jar(&relative),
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

fn content_folder_of(relative: &Path) -> Option<PackFolder> {
    let Some(Component::Normal(first)) = relative.components().next() else {
        return None;
    };
    folder_of(&first.to_string_lossy())
}

fn is_mod_jar(relative: &Path) -> bool {
    let mut parts = relative.components();
    let (Some(_), Some(Component::Normal(name)), None) = (parts.next(), parts.next(), parts.next())
    else {
        return false;
    };
    content_folder_of(relative) == Some(PackFolder::Mods) && is_jar_name(&name.to_string_lossy())
}

fn is_held_already(to: &Path) -> bool {
    let name = to.to_string_lossy();
    let toggled = match name.strip_suffix(DISABLED_SUFFIX) {
        Some(enabled) => PathBuf::from(enabled),
        None => PathBuf::from(format!("{name}{DISABLED_SUFFIX}")),
    };
    to.exists() || toggled.exists()
}

#[cfg(test)]
mod tests;
