use std::{collections::HashSet, io, path::PathBuf, sync::Arc};

use launcher_core::{config::Channel, time::seconds_now};
use tokio::fs;

use crate::{
    error::InstallError,
    layout::Layout,
    loader::GameVersion,
    marker::{self, Shared},
    pack::ADDING_FILE,
};

use super::{
    folder_name, found_metadata, is_empty_folder, is_same_name, main_pack_slug, numbered,
    unnumbered, Instance, InstanceId, InstanceProject, Named, Origin, Stored, CREATERINGTON,
    INSTANCE_FILE,
};

/// The instances of one channel. Their folders are the only list of them: a folder with an instance file is an instance, and a folder that is deleted is gone. A clone is the same list.
#[derive(Clone)]
pub struct Instances {
    folder: PathBuf,
    channel: Channel,
    changing: Arc<tokio::sync::Mutex<()>>,
    creating: Arc<tokio::sync::Mutex<()>>,
}

impl Instances {
    /// `root` is the launcher's local data folder.
    pub fn new(root: impl Into<PathBuf>, channel: Channel) -> Self {
        Self {
            folder: Layout::new(root).instances(),
            channel,
            changing: Arc::default(),
            creating: Arc::default(),
        }
    }

    /// Removes every instance that was still being made when the launcher last ran, its pack file half downloaded or its folder half copied from another instance: it is marked as such and would only fail. For the start of the launcher, before any add runs.
    pub(crate) fn remove_unfinished_adds(&self) {
        let Ok(entries) = std::fs::read_dir(&self.folder) else {
            return;
        };
        for entry in entries.flatten() {
            let folder = entry.path();
            if !folder.join(ADDING_FILE).is_file() {
                continue;
            }
            match std::fs::remove_dir_all(&folder) {
                Ok(()) => log::info!(
                    "removed {}, which the launcher never finished making",
                    folder.display()
                ),
                Err(error) => log::warn!(
                    "{} was never finished and could not be removed: {error}",
                    folder.display()
                ),
            }
        }
    }

    /// Every instance of this channel, the oldest first. A copied folder gets an ID of its own and the folder it was copied from keeps its ID. A channel without an instance gets an empty one for Createrington, in a folder that waits for the name of its modpack.
    pub async fn list(&self) -> Result<Vec<Instance>, InstallError> {
        let _changing = self.changing.lock().await;
        let listed = async {
            let mut instances = self.told_apart(self.read().await?).await?;
            if instances.is_empty() {
                instances.push(self.create_main_pack().await?);
            }
            Ok(instances)
        };
        listed.await.map_err(|error| {
            log::error!(
                "the instances in {} could not be listed: {error}",
                self.folder.display()
            );
            InstallError::Unlisted(error)
        })
    }

    /// The instance of the pack with this slug: the oldest one there is, or else a new one, empty, in a folder named after the pack. `name` is what the app's list calls the pack and `project` the pack's project, when the app described one: its name wins, as in `Instance::describe`. A channel without an instance gets the one for Createrington first, as `list` gives it.
    pub async fn of_pack(
        &self,
        slug: &str,
        name: &str,
        project: Option<InstanceProject>,
    ) -> Result<Instance, InstallError> {
        let _changing = self.changing.lock().await;
        let found = async {
            let mut instances = self.told_apart(self.read().await?).await?;
            if instances.is_empty() {
                instances.push(self.create_main_pack().await?);
            }
            let of_pack = instances
                .into_iter()
                .find(|instance| instance.pack_slug() == Some(slug));
            if let Some(instance) = of_pack {
                return Ok(instance);
            }
            let project = project.map(InstanceProject::tidied);
            let name = match project.as_ref().map(|project| project.name.as_str()) {
                Some("") | None => name.trim(),
                Some(named) => named,
            };
            let name = name.to_owned();
            let origin = Origin::Createrington {
                slug: slug.to_owned(),
            };
            self.create(&name, origin, project, false).await
        };
        found.await.map_err(|error| {
            log::error!("no instance of the pack {slug} could be made: {error}");
            InstallError::Disk(error)
        })
    }

    /// A new instance without a pack, in a folder named after `name` that stays: it runs Minecraft `minecraft_version`, plain or with `loader` as a pack manifest names it. A loader this launcher does not install is refused; the version is the caller's to check, as `Installers::create_custom` does. An empty name is the game's.
    pub(crate) async fn create_custom(
        &self,
        name: &str,
        minecraft_version: &str,
        loader: Option<&str>,
    ) -> Result<Instance, InstallError> {
        let game = GameVersion::parse(minecraft_version, loader)?;
        let name = match name.trim() {
            "" => game.to_string(),
            name => name.to_owned(),
        };
        let origin = Origin::Custom {
            minecraft_version: minecraft_version.to_owned(),
            loader: loader.map(str::to_owned),
        };
        let _changing = self.changing.lock().await;
        self.create(&name, origin, None, false)
            .await
            .map_err(|error| {
                log::error!("no instance for {game} could be made: {error}");
                InstallError::Disk(error)
            })
    }

    /// A new instance for a modpack of a content site, in a folder named after `name` that stays, with `origin` and what the pack's project shows of itself. The caller puts the pack file into the folder.
    pub(crate) async fn create_pack(
        &self,
        name: &str,
        origin: Origin,
        project: Option<InstanceProject>,
    ) -> Result<Instance, InstallError> {
        let _changing = self.changing.lock().await;
        self.create(name, origin, project, false)
            .await
            .map_err(|error| {
                log::error!("no instance for the modpack {name} could be made: {error}");
                InstallError::Disk(error)
            })
    }

    /// A new instance for a copy of `of`, in a folder named after `name` that stays: the same origin and the same project, under `name`, which it keeps whatever its modpack is called. The caller fills the folder.
    pub(crate) async fn create_copy(
        &self,
        of: &Instance,
        name: &str,
    ) -> Result<Instance, InstallError> {
        let _changing = self.changing.lock().await;
        self.create_named(name, of.origin.clone(), of.project.clone(), false, true)
            .await
            .map_err(|error| {
                log::error!("no copy of the instance {} could be made: {error}", of.id);
                InstallError::Disk(error)
            })
    }

    /// The first name no instance of this channel has, counted up from `name` without its own number: `Createrington (2)` after `Createrington`, and `Createrington (3)` when that is taken or `name` is `Createrington (2)` itself.
    pub(crate) async fn free_name(&self, name: &str) -> Result<String, InstallError> {
        let _changing = self.changing.lock().await;
        let taken: HashSet<String> = self
            .read()
            .await
            .map_err(InstallError::Disk)?
            .into_iter()
            .map(|instance| instance.name.to_lowercase())
            .collect();
        let first = unnumbered(name.trim());
        Ok((2..)
            .map(|number| numbered(first, number))
            .find(|candidate| !taken.contains(&candidate.to_lowercase()))
            .unwrap_or_else(|| name.to_owned()))
    }

    /// The instance with this ID, as its folder says right now. Changes nothing on disk.
    pub async fn find(&self, id: &InstanceId) -> Result<Instance, InstallError> {
        let _changing = self.changing.lock().await;
        let instances = self.read().await.map_err(InstallError::Disk)?;
        instances
            .into_iter()
            .find(|instance| instance.id == *id)
            .ok_or(InstallError::UnknownInstance)
    }

    /// Names the folder of the instance with this ID after its modpack, once. An instance whose folder waits for its name moves into the folder named after it and is noted as named, so it stays there whatever it is called later. Every other instance stays where it is. The caller makes sure that nothing works in the folder meanwhile, and that the instance file is not written by anything else.
    pub(crate) async fn name_folder(&self, id: &InstanceId) -> io::Result<Named> {
        let _changing = self.changing.lock().await;
        let instances = self.read().await?;
        let Some(mut instance) = instances.into_iter().find(|instance| instance.id == *id) else {
            return Ok(Named::InPlace);
        };
        if !instance.waits_for_its_name() {
            return Ok(Named::InPlace);
        }
        if instance.project.is_none() {
            return Ok(Named::NotYet);
        }
        let first = folder_name(&instance.name);
        let current = instance.folder_name();
        let mut number = 1;
        let free = loop {
            let candidate = numbered(&first, number);
            if is_same_name(&candidate, &current) {
                break None;
            }
            let folder = self.folder.join(candidate);
            if !fs::try_exists(&folder).await? {
                break Some(folder);
            }
            number += 1;
        };
        let named = match free {
            Some(folder) => {
                fs::rename(&instance.folder, &folder).await?;
                log::info!(
                    "the instance {} moved from {} to {}",
                    instance.id,
                    instance.folder.display(),
                    folder.display()
                );
                instance.folder = folder;
                Named::Moved
            }
            None => Named::InPlace,
        };
        instance.unnamed_folder = false;
        let file = instance.folder.join(INSTANCE_FILE);
        if let Err(error) = marker::write(&file, &instance.stored(self.channel)).await {
            log::warn!(
                "the folder of the instance {} could not be noted as named: {error}",
                instance.id
            );
        }
        Ok(named)
    }

    /// Keeps new instances from being made until the guard is dropped, so a snapshot stays the whole list. A creation that waits for it holds the lock `list` and `find` take, so they wait as well; the holder must not take that lock itself.
    pub(crate) async fn hold_creations(&self) -> tokio::sync::OwnedMutexGuard<()> {
        Arc::clone(&self.creating).lock_owned().await
    }

    /// Every instance of this channel as the folders hold them now, read without the lock `list` takes and without making, numbering or moving any. `None` when a folder holds an instance file this launcher cannot read, or cannot be looked at, so what its instance runs on is not known. A readable file of another channel is not this channel's instance.
    pub(crate) async fn snapshot(&self) -> io::Result<Option<Vec<Instance>>> {
        let mut entries = match fs::read_dir(&self.folder).await {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Some(Vec::new())),
            Err(error) => return Err(error),
        };
        while let Some(entry) = entries.next_entry().await? {
            match entry.metadata().await {
                Ok(found) if !found.is_dir() => continue,
                Ok(_) => {}
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => {
                    log::warn!("{} could not be looked at: {error}", entry.path().display());
                    return Ok(None);
                }
            }
            let file = entry.path().join(INSTANCE_FILE);
            if !fs::try_exists(&file).await? {
                continue;
            }
            if !matches!(marker::read_shared::<Stored>(&file).await, Ok(Some(_))) {
                return Ok(None);
            }
        }
        self.read().await.map(Some)
    }

    async fn read(&self) -> io::Result<Vec<Instance>> {
        let mut entries = match fs::read_dir(&self.folder).await {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut instances = Vec::new();
        while let Some(entry) = entries.next_entry().await? {
            let Some(found) = found_metadata(&entry).await else {
                continue;
            };
            if !found.is_dir() {
                continue;
            }
            if let Some(instance) = self.read_one(entry.path()).await {
                instances.push((instance, found.created().ok()));
            }
        }
        instances.sort_by(|(one, one_made), (other, other_made)| {
            (one.created_at, one_made, &one.folder).cmp(&(
                other.created_at,
                other_made,
                &other.folder,
            ))
        });
        Ok(instances
            .into_iter()
            .map(|(instance, _)| instance)
            .collect())
    }

    async fn read_one(&self, folder: PathBuf) -> Option<Instance> {
        let file = folder.join(INSTANCE_FILE);
        let Shared { record, newer } = marker::read_shared::<Stored>(&file).await.ok()??;
        (record.channel == self.channel).then_some(Instance {
            id: record.id,
            name: record.name,
            origin: Origin::of_stored(record.origin, record.slug),
            created_at: record.created_at,
            project: record.project,
            folder,
            newer,
            unnamed_folder: record.unnamed_folder,
            own_name: record.own_name,
        })
    }

    async fn told_apart(&self, instances: Vec<Instance>) -> io::Result<Vec<Instance>> {
        let mut seen = HashSet::new();
        let mut apart = Vec::with_capacity(instances.len());
        for mut instance in instances {
            if !seen.insert(instance.id.clone()) {
                if instance.newer {
                    log::warn!(
                        "{} is a copy of another instance and was made by a newer launcher, it is left out",
                        instance.folder.display()
                    );
                    continue;
                }
                instance.id = InstanceId::new();
                instance.unnamed_folder = false;
                let file = instance.folder.join(INSTANCE_FILE);
                marker::write(&file, &instance.stored(self.channel)).await?;
                log::info!(
                    "{} is a copy of another instance and is now the instance {}",
                    instance.folder.display(),
                    instance.id
                );
                seen.insert(instance.id.clone());
            }
            apart.push(instance);
        }
        Ok(apart)
    }

    async fn create_main_pack(&self) -> io::Result<Instance> {
        let origin = Origin::Createrington {
            slug: main_pack_slug(),
        };
        self.create(CREATERINGTON, origin, None, true).await
    }

    pub(super) async fn create(
        &self,
        name: &str,
        origin: Origin,
        project: Option<InstanceProject>,
        unnamed_folder: bool,
    ) -> io::Result<Instance> {
        self.create_named(name, origin, project, unnamed_folder, false)
            .await
    }

    async fn create_named(
        &self,
        name: &str,
        origin: Origin,
        project: Option<InstanceProject>,
        unnamed_folder: bool,
        own_name: bool,
    ) -> io::Result<Instance> {
        let _creating = self.creating.lock().await;
        fs::create_dir_all(&self.folder).await?;
        let first = folder_name(name);
        let mut number = 1;
        let folder = loop {
            let folder = self.folder.join(numbered(&first, number));
            match fs::create_dir(&folder).await {
                Ok(()) => break folder,
                Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {
                    if is_empty_folder(&folder).await {
                        break folder;
                    }
                    number += 1;
                }
                Err(error) => return Err(error),
            }
        };
        let instance = Instance {
            id: InstanceId::new(),
            name: name.into(),
            origin,
            created_at: seconds_now(),
            project,
            folder,
            newer: false,
            unnamed_folder,
            own_name,
        };
        let file = instance.folder.join(INSTANCE_FILE);
        marker::write(&file, &instance.stored(self.channel)).await?;
        log::info!(
            "created the instance {} in {}",
            instance.id,
            instance.folder.display()
        );
        Ok(instance)
    }
}
