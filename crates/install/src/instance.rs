use std::{
    collections::HashSet,
    fmt,
    fs::Metadata,
    io,
    path::{Path, PathBuf},
    sync::Arc,
    time::{SystemTime, UNIX_EPOCH},
};

use launcher_api::{Project, ProjectSource};
use launcher_core::config::Channel;
use serde::{Deserialize, Deserializer, Serialize};
use tokio::fs;
use uuid::Uuid;

use crate::{
    error::InstallError,
    layout::Layout,
    loader::GameVersion,
    marker::{self, Shared, Versioned},
    pack::ADDING_FILE,
};

pub(crate) const INSTANCE_FILE: &str = "instance.json";
const CREATERINGTON: &str = "Createrington";
const MAIN_PACK_SLUG: &str = "createrington";
const UNNAMED_FOLDER: &str = "Modpack";
const FOLDER_NAME_LENGTH: usize = 64;
const FOLDER_NAME_BYTES: usize = 200;
const REFUSED_CHARACTERS: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
const DEVICE_NAMES: [&str; 4] = ["CON", "PRN", "AUX", "NUL"];
const PORT_NAMES: [&str; 2] = ["COM", "LPT"];

/// What tells one instance from another. It is made up when the instance is created and says nothing about what the instance holds.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct InstanceId(String);

impl InstanceId {
    fn new() -> Self {
        Self(Uuid::new_v4().to_string())
    }
}

impl fmt::Display for InstanceId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::str::FromStr for InstanceId {
    type Err = std::convert::Infallible;

    fn from_str(id: &str) -> Result<Self, Self::Err> {
        Ok(Self(id.to_owned()))
    }
}

/// Where an instance comes from: the pack it holds, or what the player made it for when it holds none.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "source", rename_all = "lowercase")]
pub enum Origin {
    /// A pack the main app offers under this slug.
    Createrington { slug: String },
    /// No pack: Minecraft `minecraft_version`, plain or with `loader` as a pack manifest would name it, like `neoforge-21.1.249`. The player fills the instance through the Contents page.
    #[serde(rename_all = "camelCase")]
    Custom {
        minecraft_version: String,
        loader: Option<String>,
    },
    /// A Modrinth modpack, installed from the pack file the instance keeps. The IDs are Modrinth's for the version the file is and its project, when Modrinth knows the file; a pack it does not know, like an export of the player's own, has none.
    #[serde(rename_all = "camelCase")]
    Modrinth {
        project_id: Option<String>,
        version_id: Option<String>,
    },
    /// A CurseForge modpack that is not the app's, installed from the pack zip the instance keeps. The IDs are CurseForge's for the file the zip is and its project, when CurseForge knows the zip; one it does not know, like an export of the player's own, has none.
    #[serde(rename_all = "camelCase")]
    Curseforge {
        project_id: Option<String>,
        file_id: Option<String>,
    },
}

impl Origin {
    /// The slug of the pack the app offers for the instance. `None` for an instance without a pack.
    pub fn pack_slug(&self) -> Option<&str> {
        match self {
            Self::Createrington { slug } => Some(slug),
            Self::Custom { .. } | Self::Modrinth { .. } | Self::Curseforge { .. } => None,
        }
    }

    /// The site of the modpack an instance installs from the pack file it keeps, and the project's ID there when the site knows the file. `None` for every other instance.
    pub fn pack_site(&self) -> Option<(ProjectSource, Option<&str>)> {
        match self {
            Self::Modrinth { project_id, .. } => {
                Some((ProjectSource::Modrinth, project_id.as_deref()))
            }
            Self::Curseforge { project_id, .. } => {
                Some((ProjectSource::Curseforge, project_id.as_deref()))
            }
            Self::Createrington { .. } | Self::Custom { .. } => None,
        }
    }

    /// The ID of the pack file's version on its site, as `pack_site` names the site. `None` when the site does not know the file, and for every other instance.
    pub fn pack_version_id(&self) -> Option<&str> {
        match self {
            Self::Modrinth { version_id, .. } => version_id.as_deref(),
            Self::Curseforge { file_id, .. } => file_id.as_deref(),
            Self::Createrington { .. } | Self::Custom { .. } => None,
        }
    }

    /// The same origin holding the pack file of this version, for an instance that installs from a pack file. Any other origin stays as it is.
    pub(crate) fn holding(&self, version_id: &str) -> Self {
        match self {
            Self::Modrinth { project_id, .. } => Self::Modrinth {
                project_id: project_id.clone(),
                version_id: Some(version_id.to_owned()),
            },
            Self::Curseforge { project_id, .. } => Self::Curseforge {
                project_id: project_id.clone(),
                file_id: Some(version_id.to_owned()),
            },
            other @ (Self::Createrington { .. } | Self::Custom { .. }) => other.clone(),
        }
    }

    fn of_stored(origin: StoredOrigin, slug: Option<String>) -> Self {
        match origin {
            StoredOrigin::Createrington => Self::Createrington {
                slug: slug.unwrap_or_else(main_pack_slug),
            },
            StoredOrigin::Custom {
                minecraft_version,
                loader,
            } => Self::Custom {
                minecraft_version,
                loader,
            },
            StoredOrigin::Modrinth {
                project_id,
                version_id,
            } => Self::Modrinth {
                project_id,
                version_id,
            },
            StoredOrigin::Curseforge {
                project_id,
                file_id,
            } => Self::Curseforge {
                project_id,
                file_id,
            },
        }
    }

    fn stored(&self) -> (StoredOrigin, Option<String>) {
        match self {
            Self::Createrington { slug } => (StoredOrigin::Createrington, Some(slug.clone())),
            Self::Custom {
                minecraft_version,
                loader,
            } => {
                let origin = StoredOrigin::Custom {
                    minecraft_version: minecraft_version.clone(),
                    loader: loader.clone(),
                };
                (origin, None)
            }
            Self::Modrinth {
                project_id,
                version_id,
            } => {
                let origin = StoredOrigin::Modrinth {
                    project_id: project_id.clone(),
                    version_id: version_id.clone(),
                };
                (origin, None)
            }
            Self::Curseforge {
                project_id,
                file_id,
            } => {
                let origin = StoredOrigin::Curseforge {
                    project_id: project_id.clone(),
                    file_id: file_id.clone(),
                };
                (origin, None)
            }
        }
    }
}

/// The origin as the instance file holds it. The slug of a Createrington instance sits next to it in the file, where the files from before other origins had it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "lowercase")]
enum StoredOrigin {
    Createrington,
    #[serde(rename_all = "camelCase")]
    Custom {
        minecraft_version: String,
        loader: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Modrinth {
        #[serde(default)]
        project_id: Option<String>,
        #[serde(default)]
        version_id: Option<String>,
    },
    #[serde(rename_all = "camelCase")]
    Curseforge {
        #[serde(default)]
        project_id: Option<String>,
        #[serde(default)]
        file_id: Option<String>,
    },
}

/// What an instance keeps of its modpack's project, for showing the instance: the name, the summary, the icon and the page as the pack's site publishes them. A shape of its own, so the instance file does not follow what the app answers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceProject {
    pub name: String,
    pub summary: Option<String>,
    pub icon_url: Option<String>,
    /// The project's page.
    pub url: String,
}

impl InstanceProject {
    fn of(project: &Project) -> Self {
        Self {
            name: project.name.clone(),
            summary: project.summary.clone(),
            icon_url: project.icon_url.clone(),
            url: project.url.clone(),
        }
        .tidied()
    }

    fn tidied(self) -> Self {
        Self {
            name: self.name.trim().to_owned(),
            icon_url: self.icon_url.filter(|url| !url.is_empty()),
            ..self
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stored {
    id: InstanceId,
    name: String,
    channel: Channel,
    origin: StoredOrigin,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    slug: Option<String>,
    created_at: u64,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "readable_project"
    )]
    project: Option<InstanceProject>,
    #[serde(default, skip_serializing_if = "is_false")]
    unnamed_folder: bool,
}

impl Versioned for Stored {
    const FORMAT: u32 = 1;
}

impl Stored {
    /// The record with the slug that a file from before packs had names leaves out.
    fn healed(self) -> Self {
        let (origin, slug) = Origin::of_stored(self.origin, self.slug).stored();
        Self {
            origin,
            slug,
            ..self
        }
    }
}

fn main_pack_slug() -> String {
    MAIN_PACK_SLUG.into()
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn readable_project<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Option<InstanceProject>, D::Error> {
    let stored = Option::<serde_json::Value>::deserialize(deserializer)?;
    Ok(stored.and_then(|stored| serde_json::from_value(stored).ok()))
}

/// One modpack on this computer: a game folder of its own, and what the file in that folder says about it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Instance {
    pub id: InstanceId,
    /// The modpack's name as its site publishes it once the app has described the pack, until then what the instance was created with.
    pub name: String,
    /// An instance file from before packs had names is the main pack's.
    pub origin: Origin,
    /// In seconds since 1970.
    pub created_at: u64,
    /// The modpack as its site publishes it: icon, summary, page. `None` until the app has described the pack, and when the instance file holds one this launcher cannot read.
    pub project: Option<InstanceProject>,
    #[serde(skip)]
    folder: PathBuf,
    #[serde(skip)]
    newer: bool,
    #[serde(skip)]
    unnamed_folder: bool,
}

/// What became of an instance that was asked into the folder named after its modpack.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Named {
    /// It is in another folder now.
    Moved,
    /// It is in the folder it stays in.
    InPlace,
    /// It does not know yet what its modpack is called.
    NotYet,
}

impl Instance {
    /// The game folder: mods, config, saves, options.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The name of the game folder. No other instance has it.
    pub fn folder_name(&self) -> String {
        self.folder
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned()
    }

    /// An error for an instance a newer launcher created: this one neither installs into it, nor starts it, nor writes anything into its folder. It can only be removed.
    pub fn usable(&self) -> Result<(), InstallError> {
        match self.newer {
            true => Err(InstallError::NewerLauncher),
            false => Ok(()),
        }
    }

    /// Whether the folder still has the name the instance was created with, before the app said what its modpack is called. Such a folder is named after the modpack once, by `Instances::name_folder`, and stays where it is from then on. An install into it ends the wait too, through `keep_folder`.
    pub(crate) fn waits_for_its_name(&self) -> bool {
        self.unnamed_folder && !self.newer
    }

    /// Names the instance after this project and keeps what it shows of the project, as the app describes the pack. A project without a name leaves the instance its own. Answers whether the file changed. An instance of a newer launcher is left as it is. An instance file that cannot be read, or that a newer launcher wrote since, is an error and stays as it is. The instance file is read and written without the lock `Instances` lists under, which an instance cannot reach: the caller keeps two calls for one instance apart, and an ID a listing gave a copied folder in between is given again by the next listing.
    pub(crate) async fn describe(&self, project: &Project) -> Result<bool, InstallError> {
        if self.newer {
            return Ok(false);
        }
        let file = self.folder.join(INSTANCE_FILE);
        let record = reread(&file).await?;
        let shown = InstanceProject::of(project);
        let name = match shown.name.as_str() {
            "" => record.name.clone(),
            name => name.to_owned(),
        };
        if record.name == name && record.project.as_ref() == Some(&shown) {
            return Ok(false);
        }
        let described = Stored {
            name,
            project: Some(shown),
            ..record.healed()
        };
        marker::write(&file, &described)
            .await
            .map_err(InstallError::Disk)?;
        log::info!("the instance {} is {} now", self.id, described.name);
        Ok(true)
    }

    /// Notes that the pack file in the folder is the one of this version on its site now, as `Origin::holding` says. Answers whether the file changed. An instance of a newer launcher, and one that installs from no pack file, is left as it is. The file is read and written as `describe` does it, with the same errors, and the caller keeps the two apart.
    pub(crate) async fn hold_pack_version(&self, version_id: &str) -> Result<bool, InstallError> {
        if self.newer || self.origin.pack_site().is_none() {
            return Ok(false);
        }
        let file = self.folder.join(INSTANCE_FILE);
        let record = reread(&file).await?;
        let (origin, slug) = Origin::of_stored(record.origin.clone(), record.slug.clone())
            .holding(version_id)
            .stored();
        if record.origin == origin {
            return Ok(false);
        }
        let held = Stored {
            origin,
            slug,
            ..record
        };
        marker::write(&file, &held)
            .await
            .map_err(InstallError::Disk)?;
        log::info!(
            "the instance {} holds version {version_id} of its modpack now",
            self.id
        );
        Ok(true)
    }

    /// Notes that the folder keeps the name it has, because something is installed into it from now on: it no longer waits for the name of its modpack. Answers whether the file changed. The file is read and written as `describe` does it, with the same errors, and the caller keeps the two apart.
    pub(crate) async fn keep_folder(&self) -> Result<bool, InstallError> {
        if self.newer {
            return Ok(false);
        }
        let file = self.folder.join(INSTANCE_FILE);
        let record = reread(&file).await?;
        if !record.unnamed_folder {
            return Ok(false);
        }
        let kept = Stored {
            unnamed_folder: false,
            ..record.healed()
        };
        marker::write(&file, &kept)
            .await
            .map_err(InstallError::Disk)?;
        log::info!(
            "the instance {} keeps the folder {}",
            self.id,
            self.folder.display()
        );
        Ok(true)
    }

    /// The instance's name and the picture of its project as its file says right now. `name` and `project` are what the file said when this value was read, and `describe` may have changed them since.
    pub(crate) async fn shown_now(&self) -> (String, Option<String>) {
        let file = self.folder.join(INSTANCE_FILE);
        match marker::read_shared::<Stored>(&file).await {
            Ok(Some(Shared { record, .. })) if record.id == self.id => (
                record.name,
                record.project.and_then(|project| project.icon_url),
            ),
            _ => (self.name.clone(), self.icon_url()),
        }
    }

    /// The picture of the instance's project, when its site publishes one.
    pub(crate) fn icon_url(&self) -> Option<String> {
        self.project.as_ref()?.icon_url.clone()
    }

    /// The slug of the pack the app offers for this instance, as `Origin::pack_slug`.
    pub fn pack_slug(&self) -> Option<&str> {
        self.origin.pack_slug()
    }

    fn stored(&self, channel: Channel) -> Stored {
        let (origin, slug) = self.origin.stored();
        Stored {
            id: self.id.clone(),
            name: self.name.clone(),
            channel,
            origin,
            slug,
            created_at: self.created_at,
            project: self.project.clone(),
            unnamed_folder: self.unnamed_folder,
        }
    }
}

/// The instances of one channel. Their folders are the only list of them: a folder with an instance file is an instance, and a folder that is deleted is gone. A clone is the same list.
#[derive(Clone)]
pub struct Instances {
    folder: PathBuf,
    channel: Channel,
    changing: Arc<tokio::sync::Mutex<()>>,
}

impl Instances {
    /// `root` is the launcher's local data folder.
    pub fn new(root: impl Into<PathBuf>, channel: Channel) -> Self {
        Self {
            folder: Layout::new(root).instances(),
            channel,
            changing: Arc::default(),
        }
    }

    /// Removes every instance whose pack file was still being downloaded when the launcher last ran: it is marked as such and holds no pack, so it would only fail. For the start of the launcher, before any add runs.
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
                    "removed {}, whose pack file never finished downloading",
                    folder.display()
                ),
                Err(error) => log::warn!(
                    "{} never got its pack file and could not be removed: {error}",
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
            InstallError::Disk(error)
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

    async fn create(
        &self,
        name: &str,
        origin: Origin,
        project: Option<InstanceProject>,
        unnamed_folder: bool,
    ) -> io::Result<Instance> {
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
            created_at: now(),
            project,
            folder,
            newer: false,
            unnamed_folder,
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

async fn reread(file: &Path) -> Result<Stored, InstallError> {
    match marker::reread_shared::<Stored>(file).await? {
        Shared { newer: true, .. } => Err(InstallError::NewerLauncher),
        Shared { record, .. } => Ok(record),
    }
}

async fn found_metadata(entry: &fs::DirEntry) -> Option<Metadata> {
    match entry.metadata().await {
        Ok(found) => Some(found),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            log::warn!(
                "{} could not be looked at and is left out of the instances: {error}",
                entry.path().display()
            );
            None
        }
    }
}

async fn is_empty_folder(folder: &Path) -> bool {
    match fs::read_dir(folder).await {
        Ok(mut entries) => matches!(entries.next_entry().await, Ok(None)),
        Err(_) => false,
    }
}

fn now() -> u64 {
    seconds(SystemTime::now())
}

fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_secs())
}

fn folder_name(name: &str) -> String {
    let mut folder = String::new();
    for character in name.chars() {
        let refused = character.is_control() || REFUSED_CHARACTERS.contains(&character);
        if !refused && !character.is_whitespace() {
            folder.push(character);
        } else if !folder.is_empty() && !folder.ends_with(' ') {
            folder.push(' ');
        }
    }
    let mut kept = String::new();
    for character in folder.chars().take(FOLDER_NAME_LENGTH) {
        if kept.len() + character.len_utf8() > FOLDER_NAME_BYTES {
            break;
        }
        kept.push(character);
    }
    match kept.trim_matches([' ', '.']) {
        "" => UNNAMED_FOLDER.into(),
        folder if is_device_name(folder) => format!("_{folder}"),
        folder => folder.into(),
    }
}

fn is_device_name(folder: &str) -> bool {
    let name = folder.split('.').next().unwrap_or_default().trim_end();
    let name = name.to_uppercase();
    if DEVICE_NAMES.contains(&name.as_str()) {
        return true;
    }
    let mut characters = name.chars();
    let port: String = characters.by_ref().take(3).collect();
    let number = (characters.next(), characters.next());
    PORT_NAMES.contains(&port.as_str())
        && matches!(number, (Some('0'..='9' | '¹' | '²' | '³'), None))
}

fn numbered(folder: &str, number: u32) -> String {
    match number {
        1 => folder.to_owned(),
        number => format!("{folder} ({number})"),
    }
}

fn is_same_name(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

#[cfg(test)]
pub(crate) mod tests {
    use serde_json::{json, Value};

    use super::*;
    use crate::testing::scratch_dir;

    fn file_of(folder: &Path) -> Value {
        serde_json::from_slice(&std::fs::read(folder.join(INSTANCE_FILE)).unwrap()).unwrap()
    }

    fn folders(root: &Path) -> Vec<String> {
        let mut names: Vec<String> = std::fs::read_dir(root.join("instances"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        names.sort();
        names
    }

    /// The one instance of the dev channel in `root`, in a folder the player gave a name of their own.
    pub(crate) async fn first_instance(root: &Path) -> Instance {
        let folder = root.join("instances/dev");
        std::fs::create_dir_all(&folder).unwrap();
        let stored = Stored {
            id: InstanceId::new(),
            name: CREATERINGTON.into(),
            channel: Channel::Dev,
            origin: StoredOrigin::Createrington,
            slug: Some(MAIN_PACK_SLUG.into()),
            created_at: now(),
            project: None,
            unnamed_folder: false,
        };
        marker::write(&folder.join(INSTANCE_FILE), &stored)
            .await
            .unwrap();
        let mut instances = Instances::new(root, Channel::Dev).list().await.unwrap();
        assert_eq!(instances.len(), 1);
        instances.remove(0)
    }

    /// One more instance of the dev channel in `root`.
    pub(crate) async fn another_instance(root: &Path, name: &str) -> Instance {
        let origin = Origin::Createrington {
            slug: MAIN_PACK_SLUG.into(),
        };
        Instances::new(root, Channel::Dev)
            .create(name, origin, None, false)
            .await
            .unwrap()
    }

    fn project(name: &str) -> Project {
        Project {
            source: launcher_api::ProjectSource::Curseforge,
            id: "995001".into(),
            slug: "createrington-pack".into(),
            kind: launcher_api::ContentKind::named("modpack"),
            name: name.into(),
            summary: Some("A synthetic test pack".into()),
            author: Some("author".into()),
            icon_url: Some("https://media.example/pack.png".into()),
            url: "https://www.curseforge.com/minecraft/modpacks/createrington-pack".into(),
            latest_files: Vec::new(),
        }
    }

    #[tokio::test]
    async fn an_instance_is_named_after_the_project_it_is_described_with() {
        let root = scratch_dir("instance-describe");
        let instances = Instances::new(&root, Channel::Dev);
        let first = instances.list().await.unwrap().remove(0);
        assert_eq!(first.project, None);
        assert_eq!(file_of(first.folder()).get("project"), None);
        let pack = project(" Createrington Pack ");

        assert!(first.describe(&pack).await.unwrap());
        assert!(!first.describe(&pack).await.unwrap());

        let described = instances.find(&first.id).await.unwrap();
        assert_eq!(described.name, "Createrington Pack");
        assert_eq!(described.folder(), first.folder());
        assert_eq!(file_of(first.folder())["channel"], json!("dev"));
        assert_eq!(
            file_of(first.folder())["project"],
            json!({
                "name": "Createrington Pack",
                "summary": "A synthetic test pack",
                "iconUrl": "https://media.example/pack.png",
                "url": "https://www.curseforge.com/minecraft/modpacks/createrington-pack",
            })
        );
        assert_eq!(
            serde_json::to_value(&described).unwrap()["project"],
            file_of(first.folder())["project"]
        );

        let renamed = project("Createrington Pack: Reloaded");
        assert!(described.describe(&renamed).await.unwrap());
        assert_eq!(
            instances.find(&first.id).await.unwrap().name,
            "Createrington Pack: Reloaded"
        );
        assert_eq!(instances.list().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn a_project_without_a_name_or_an_icon_leaves_the_instance_its_own() {
        let root = scratch_dir("instance-describe-bare");
        let instances = Instances::new(&root, Channel::Dev);
        let first = instances.list().await.unwrap().remove(0);
        let bare = Project {
            icon_url: Some(String::new()),
            ..project("  ")
        };

        assert!(first.describe(&bare).await.unwrap());

        let described = instances.find(&first.id).await.unwrap();
        assert_eq!(described.name, "Createrington");
        assert_eq!(described.project.unwrap().icon_url, None);
        assert!(!first.describe(&bare).await.unwrap());
    }

    #[tokio::test]
    async fn an_instance_whose_stored_project_cannot_be_read_is_still_that_instance() {
        let root = scratch_dir("instance-project-unreadable");
        let folder = root.join("instances").join("Createrington Pack");
        for (number, unreadable) in [json!("createrington"), json!({ "name": 7 }), json!(null)]
            .into_iter()
            .enumerate()
        {
            std::fs::create_dir_all(&folder).unwrap();
            let stored = json!({
                "format": 1,
                "id": "described-before",
                "name": "Createrington Pack",
                "channel": "dev",
                "origin": { "source": "createrington" },
                "createdAt": 1_790_000_000,
                "project": unreadable,
            });
            std::fs::write(
                folder.join(INSTANCE_FILE),
                serde_json::to_vec(&stored).unwrap(),
            )
            .unwrap();
            let instances = Instances::new(&root, Channel::Dev);

            let listed = instances.list().await.unwrap();

            assert_eq!(listed.len(), 1, "project {number}");
            assert_eq!(listed[0].folder(), folder);
            assert_eq!(listed[0].name, "Createrington Pack");
            assert_eq!(listed[0].project, None);
            assert_eq!(folders(&root), ["Createrington Pack"]);

            assert!(listed[0]
                .describe(&project("Createrington Pack"))
                .await
                .unwrap());
            let healed = instances.find(&listed[0].id).await.unwrap();
            assert_eq!(healed.project.unwrap().name, "Createrington Pack");
        }
    }

    #[tokio::test]
    async fn an_instance_from_before_packs_had_names_is_the_main_pack() {
        let root = scratch_dir("instance-slug");
        let folder = |name: &str| root.join("instances").join(name);
        for (name, slug) in [("Old", None), ("Test", Some("test-server"))] {
            std::fs::create_dir_all(folder(name)).unwrap();
            let mut stored = json!({
                "format": 1,
                "id": name,
                "name": name,
                "channel": "dev",
                "origin": { "source": "createrington" },
                "createdAt": 1_790_000_000,
            });
            if let Some(slug) = slug {
                stored["slug"] = json!(slug);
            }
            std::fs::write(
                folder(name).join(INSTANCE_FILE),
                serde_json::to_vec(&stored).unwrap(),
            )
            .unwrap();
        }
        let instances = Instances::new(&root, Channel::Dev);

        let listed = instances.list().await.unwrap();

        let slugs: Vec<_> = listed.iter().map(Instance::pack_slug).collect();
        assert_eq!(slugs, [Some("createrington"), Some("test-server")]);
        let old = &listed[0];
        assert!(old.describe(&project("Createrington Pack")).await.unwrap());
        assert_eq!(file_of(old.folder())["slug"], json!("createrington"));
        assert_eq!(
            instances.find(&listed[1].id).await.unwrap().pack_slug(),
            Some("test-server")
        );
    }

    #[tokio::test]
    async fn a_pack_gets_an_instance_of_its_own_once() {
        let root = scratch_dir("instance-of-pack");
        let instances = Instances::new(&root, Channel::Dev);
        let main = instances.list().await.unwrap().remove(0);

        let test = instances
            .of_pack("test-server", " Test server ", None)
            .await
            .unwrap();

        assert_ne!(test.id, main.id);
        assert_eq!(test.pack_slug(), Some("test-server"));
        assert_eq!(test.name, "Test server");
        assert_eq!(test.project, None);
        assert_eq!(test.folder(), root.join("instances/Test server"));
        assert!(!test.waits_for_its_name());
        assert_eq!(file_of(test.folder())["slug"], json!("test-server"));
        assert_eq!(file_of(test.folder()).get("unnamedFolder"), None);
        assert_eq!(std::fs::read_dir(test.folder()).unwrap().count(), 1);

        let again = instances
            .of_pack("test-server", "Renamed", None)
            .await
            .unwrap();
        assert_eq!(again, test);
        assert_eq!(
            instances.of_pack("createrington", "x", None).await.unwrap(),
            main
        );
        assert_eq!(instances.list().await.unwrap(), [main, test]);
        assert_eq!(folders(&root), ["Createrington", "Test server"]);
    }

    #[tokio::test]
    async fn a_new_instance_of_a_pack_is_named_after_its_project() {
        let root = scratch_dir("instance-of-pack-project");
        let instances = Instances::new(&root, Channel::Dev);
        let pack = project("Createrington Test: Snapshot");

        let test = instances
            .of_pack(
                "test-server",
                "Test server",
                Some(InstanceProject::of(&pack)),
            )
            .await
            .unwrap();

        assert_eq!(test.name, "Createrington Test: Snapshot");
        assert_eq!(
            test.folder(),
            root.join("instances/Createrington Test Snapshot")
        );
        assert_eq!(test.project, Some(InstanceProject::of(&pack)));
        assert_eq!(instances.find(&test.id).await.unwrap(), test);
        assert!(!test.describe(&pack).await.unwrap());

        let nameless = instances
            .of_pack(
                "nameless",
                "Nameless",
                Some(InstanceProject {
                    name: " ".into(),
                    summary: None,
                    icon_url: Some(String::new()),
                    url: "https://www.curseforge.com/minecraft/modpacks/nameless".into(),
                }),
            )
            .await
            .unwrap();
        assert_eq!(nameless.name, "Nameless");
        assert_eq!(nameless.folder(), root.join("instances/Nameless"));
        assert_eq!(
            nameless
                .project
                .as_ref()
                .map(|project| project.name.as_str()),
            Some("")
        );
        assert_eq!(
            nameless
                .project
                .as_ref()
                .and_then(|project| project.icon_url.as_deref()),
            None
        );

        let padded = instances
            .of_pack(
                "padded",
                "Padded",
                Some(InstanceProject {
                    name: " Padded Pack ".into(),
                    summary: None,
                    icon_url: None,
                    url: "https://www.curseforge.com/minecraft/modpacks/padded".into(),
                }),
            )
            .await
            .unwrap();
        assert_eq!(padded.name, "Padded Pack");
        assert_eq!(padded.folder(), root.join("instances/Padded Pack"));
    }

    #[tokio::test]
    async fn a_pack_asked_for_first_in_a_new_channel_comes_after_createrington() {
        let root = scratch_dir("instance-of-pack-first");
        let instances = Instances::new(&root, Channel::Dev);

        let test = instances
            .of_pack("test-server", "Test server", None)
            .await
            .unwrap();

        let listed = instances.list().await.unwrap();
        let slugs: Vec<_> = listed.iter().map(Instance::pack_slug).collect();
        assert_eq!(slugs, [Some("createrington"), Some("test-server")]);
        assert!(listed[0].waits_for_its_name());
        assert_eq!(listed[1], test);
        assert_eq!(
            instances.of_pack("createrington", "x", None).await.unwrap(),
            listed[0]
        );
    }

    #[tokio::test]
    async fn a_channel_without_an_instance_gets_an_empty_one_for_createrington() {
        let root = scratch_dir("instance-first");
        let instances = Instances::new(&root, Channel::Staging);

        let listed = instances.list().await.unwrap();

        assert_eq!(listed.len(), 1);
        let instance = &listed[0];
        let folder = root.join("instances").join("Createrington");
        assert_eq!(instance.folder(), folder);
        assert_eq!(instance.folder_name(), "Createrington");
        assert_eq!(instance.name, "Createrington");
        assert_eq!(
            instance.origin,
            Origin::Createrington {
                slug: "createrington".into()
            }
        );
        assert!(instance.created_at > 0);
        assert!(instance.usable().is_ok());
        assert_eq!(
            file_of(&folder),
            json!({
                "format": 1,
                "id": instance.id,
                "name": "Createrington",
                "channel": "staging",
                "origin": { "source": "createrington" },
                "slug": "createrington",
                "createdAt": instance.created_at,
                "unnamedFolder": true,
            })
        );
        assert!(instance.waits_for_its_name());
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);

        assert_eq!(instances.list().await.unwrap(), listed);
        assert_eq!(folders(&root), ["Createrington"]);
    }

    #[tokio::test]
    async fn no_channel_puts_its_name_on_the_folder() {
        for channel in [Channel::Dev, Channel::Staging, Channel::Production] {
            let root = scratch_dir(&format!("instance-channel-{channel:?}"));

            let listed = Instances::new(&root, channel).list().await.unwrap();

            assert_eq!(listed[0].folder(), root.join("instances/Createrington"));
        }
    }

    #[tokio::test]
    async fn a_game_folder_without_an_instance_file_is_left_as_it_is() {
        let root = scratch_dir("instance-no-file");
        let folder = root.join("instances").join("staging");
        std::fs::create_dir_all(folder.join("mods")).unwrap();
        std::fs::write(folder.join("pack.json"), b"{\"version\":\"1.3.3\"}").unwrap();
        std::fs::write(folder.join("mods/create.jar"), b"create").unwrap();

        let listed = Instances::new(&root, Channel::Staging)
            .list()
            .await
            .unwrap();

        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].folder(), root.join("instances/Createrington"));
        assert!(!folder.join(INSTANCE_FILE).exists());
        assert_eq!(folders(&root), ["Createrington", "staging"]);
    }

    #[tokio::test]
    async fn an_instance_another_channel_left_in_the_folder_is_not_listed() {
        let root = scratch_dir("instance-channels");
        let staging = Instances::new(&root, Channel::Staging);
        let production = Instances::new(&root, Channel::Production);

        let tester = staging.list().await.unwrap();
        let player = production.list().await.unwrap();

        assert_eq!(player.len(), 1);
        assert_eq!(player[0].folder(), root.join("instances/Createrington (2)"));
        assert_ne!(player[0].id, tester[0].id);
        assert_eq!(staging.list().await.unwrap(), tester);
        assert!(matches!(
            staging.find(&player[0].id).await,
            Err(InstallError::UnknownInstance)
        ));
        assert_eq!(production.find(&player[0].id).await.unwrap(), player[0]);
    }

    #[tokio::test]
    async fn a_folder_name_that_is_taken_gets_a_number() {
        let root = scratch_dir("instance-taken");
        std::fs::create_dir_all(root.join("instances/Createrington/saves")).unwrap();
        std::fs::write(root.join("instances/Createrington (2)"), b"a file").unwrap();

        let listed = Instances::new(&root, Channel::Dev).list().await.unwrap();

        assert_eq!(listed[0].folder(), root.join("instances/Createrington (3)"));
        assert!(!root.join("instances/Createrington/instance.json").exists());
    }

    #[tokio::test]
    async fn an_empty_folder_of_that_name_is_taken_over() {
        let root = scratch_dir("instance-empty-folder");
        std::fs::create_dir_all(root.join("instances/Createrington")).unwrap();

        let listed = Instances::new(&root, Channel::Dev).list().await.unwrap();

        assert_eq!(listed[0].folder(), root.join("instances/Createrington"));
        assert_eq!(folders(&root), ["Createrington"]);
    }

    fn waiting(root: &Path, folder: &str, format: u32) -> PathBuf {
        let folder = root.join("instances").join(folder);
        std::fs::create_dir_all(&folder).unwrap();
        let stored = json!({
            "format": format,
            "id": folder.file_name().unwrap().to_string_lossy(),
            "name": "Createrington Pack",
            "channel": "dev",
            "origin": { "source": "createrington" },
            "createdAt": 1_790_000_000,
            "project": {
                "name": "Createrington Pack",
                "summary": null,
                "iconUrl": null,
                "url": "https://www.curseforge.com/minecraft/modpacks/createrington-pack",
            },
            "unnamedFolder": true,
        });
        std::fs::write(
            folder.join(INSTANCE_FILE),
            serde_json::to_vec(&stored).unwrap(),
        )
        .unwrap();
        folder
    }

    #[tokio::test]
    async fn the_folder_of_the_first_instance_is_named_after_its_modpack_once() {
        let root = scratch_dir("instance-name-folder");
        let instances = Instances::new(&root, Channel::Dev);
        let first = instances.list().await.unwrap().remove(0);
        let named_now = || instances.name_folder(&first.id);

        assert_eq!(named_now().await.unwrap(), Named::NotYet);
        assert_eq!(folders(&root), ["Createrington"]);

        let pack = project("Createrington Rails 'n Sails");
        first.describe(&pack).await.unwrap();
        assert_eq!(named_now().await.unwrap(), Named::Moved);

        let named = instances.find(&first.id).await.unwrap();
        let folder = root.join("instances/Createrington Rails 'n Sails");
        assert_eq!(named.folder(), folder);
        assert_eq!(named.name, "Createrington Rails 'n Sails");
        assert!(!named.waits_for_its_name());
        assert_eq!(file_of(&folder)["id"], json!(first.id));
        assert_eq!(file_of(&folder)["project"]["name"], json!(named.name));
        assert_eq!(file_of(&folder).get("unnamedFolder"), None);
        assert_eq!(folders(&root), ["Createrington Rails 'n Sails"]);

        named
            .describe(&project("Createrington Skies"))
            .await
            .unwrap();
        assert_eq!(named_now().await.unwrap(), Named::InPlace);

        let renamed = instances.find(&first.id).await.unwrap();
        assert_eq!(renamed.name, "Createrington Skies");
        assert_eq!(renamed.folder(), folder);
        assert_eq!(instances.list().await.unwrap(), [renamed]);
    }

    #[tokio::test]
    async fn a_folder_that_has_the_name_of_the_modpack_already_stays_and_waits_no_longer() {
        let root = scratch_dir("instance-name-same");
        let instances = Instances::new(&root, Channel::Dev);
        let first = instances.list().await.unwrap().remove(0);
        first.describe(&project("createrington")).await.unwrap();

        let named = instances.name_folder(&first.id).await.unwrap();

        assert_eq!(named, Named::InPlace);
        assert_eq!(folders(&root), ["Createrington"]);
        let kept = instances.find(&first.id).await.unwrap();
        assert!(!kept.waits_for_its_name());
        assert_eq!(kept.name, "createrington");
    }

    #[tokio::test]
    async fn a_folder_that_is_kept_waits_no_longer_and_is_never_moved() {
        let root = scratch_dir("instance-keep-folder");
        let instances = Instances::new(&root, Channel::Dev);
        let first = instances.list().await.unwrap().remove(0);
        let pack = project("Createrington Pack");
        first.describe(&pack).await.unwrap();

        assert!(first.keep_folder().await.unwrap());
        assert!(!first.keep_folder().await.unwrap());

        let kept = instances.find(&first.id).await.unwrap();
        assert!(!kept.waits_for_its_name());
        assert_eq!(kept.name, "Createrington Pack");
        assert_eq!(file_of(first.folder()).get("unnamedFolder"), None);
        let named = instances.name_folder(&first.id).await.unwrap();
        assert_eq!(named, Named::InPlace);
        assert_eq!(folders(&root), ["Createrington"]);
    }

    #[tokio::test]
    async fn a_folder_whose_name_is_taken_gets_a_number() {
        let root = scratch_dir("instance-name-taken");
        std::fs::create_dir_all(root.join("instances/Createrington Pack/saves")).unwrap();
        std::fs::write(root.join("instances/Createrington Pack (2)"), b"a file").unwrap();
        let folder = waiting(&root, "Createrington", 1);
        let instances = Instances::new(&root, Channel::Dev);
        let id = instances.list().await.unwrap().remove(0).id;

        assert_eq!(instances.name_folder(&id).await.unwrap(), Named::Moved);

        assert!(!folder.exists());
        assert_eq!(
            instances.find(&id).await.unwrap().folder(),
            root.join("instances/Createrington Pack (3)")
        );
    }

    #[tokio::test]
    async fn an_instance_that_does_not_wait_for_a_name_is_never_moved() {
        let root = scratch_dir("instance-name-own");
        let own = first_instance(&root).await;
        own.describe(&project("Createrington Pack")).await.unwrap();
        let newer = waiting(&root, "newer", 2);
        let instances = Instances::new(&root, Channel::Dev);
        let listed = instances.list().await.unwrap();
        let newer_id = &listed.iter().find(|one| one.folder() == newer).unwrap().id;

        for id in [&own.id, newer_id, &InstanceId::new()] {
            assert_eq!(instances.name_folder(id).await.unwrap(), Named::InPlace);
        }

        assert_eq!(folders(&root), ["dev", "newer"]);
        assert_eq!(file_of(&newer)["unnamedFolder"], json!(true));
    }

    #[tokio::test]
    async fn a_copied_folder_is_an_instance_of_its_own() {
        let root = scratch_dir("instance-copy");
        let instances = Instances::new(&root, Channel::Dev);
        let first = instances.list().await.unwrap().remove(0);
        let copy = root.join("instances").join("Createrington - Copy");
        std::fs::create_dir_all(&copy).unwrap();
        std::fs::copy(first.folder().join(INSTANCE_FILE), copy.join(INSTANCE_FILE)).unwrap();

        let listed = instances.list().await.unwrap();

        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0], first);
        assert_eq!(listed[1].folder(), copy);
        assert_ne!(listed[1].id, first.id);
        assert_eq!(file_of(&copy)["id"], json!(listed[1].id));
        assert_eq!(file_of(first.folder())["id"], json!(first.id));
        assert!(listed[0].waits_for_its_name());
        assert!(!listed[1].waits_for_its_name());
        assert_eq!(file_of(&copy).get("unnamedFolder"), None);
        assert_eq!(instances.list().await.unwrap(), listed);
        assert_eq!(instances.find(&listed[1].id).await.unwrap(), listed[1]);
    }

    #[tokio::test]
    async fn a_copy_whose_name_comes_first_does_not_take_the_place_of_the_original() {
        let root = scratch_dir("instance-copy-first");
        let instances = Instances::new(&root, Channel::Dev);
        let first = instances.list().await.unwrap().remove(0);
        tokio::time::sleep(std::time::Duration::from_millis(50)).await;
        let copy = root.join("instances").join("Backup");
        std::fs::create_dir_all(&copy).unwrap();
        std::fs::copy(first.folder().join(INSTANCE_FILE), copy.join(INSTANCE_FILE)).unwrap();
        if std::fs::metadata(&copy)
            .and_then(|found| found.created())
            .is_err()
        {
            return;
        }

        let listed = instances.list().await.unwrap();

        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0], first);
        assert_eq!(listed[1].folder(), copy);
        assert_ne!(listed[1].id, first.id);
        assert_eq!(file_of(first.folder())["id"], json!(first.id));
    }

    #[tokio::test]
    async fn finding_an_instance_creates_nothing() {
        let root = scratch_dir("instance-find");
        let instances = Instances::new(&root, Channel::Dev);
        let unknown = InstanceId::new();

        assert!(matches!(
            instances.find(&unknown).await,
            Err(InstallError::UnknownInstance)
        ));
        assert!(!root.join("instances").exists());

        let created = instances.list().await.unwrap().remove(0);
        assert_eq!(instances.find(&created.id).await.unwrap(), created);

        std::fs::remove_dir_all(created.folder()).unwrap();
        assert!(matches!(
            instances.find(&created.id).await,
            Err(InstallError::UnknownInstance)
        ));
    }

    #[cfg(unix)]
    #[tokio::test]
    async fn a_folder_that_vanishes_while_the_list_is_read_is_left_out() {
        let root = scratch_dir("instance-vanished");
        let folder = root.join("instances").join("Createrington");
        std::fs::create_dir_all(&folder).unwrap();
        let mut entries = fs::read_dir(root.join("instances")).await.unwrap();
        let entry = entries.next_entry().await.unwrap().unwrap();
        std::fs::remove_dir_all(&folder).unwrap();

        assert!(found_metadata(&entry).await.is_none());
    }

    #[tokio::test]
    async fn an_instance_of_a_newer_launcher_is_listed_and_left_as_it_is() {
        let root = scratch_dir("instance-newer");
        let folder = root.join("instances").join("Createrington");
        std::fs::create_dir_all(&folder).unwrap();
        let newer = json!({
            "format": 2,
            "id": "made-by-a-newer-launcher",
            "name": "Createrington",
            "channel": "dev",
            "origin": { "source": "createrington" },
            "createdAt": 1_790_000_000,
            "somethingNew": true,
        });
        let written = serde_json::to_vec(&newer).unwrap();
        std::fs::write(folder.join(INSTANCE_FILE), &written).unwrap();

        let listed = Instances::new(&root, Channel::Dev).list().await.unwrap();

        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].folder(), folder);
        assert!(matches!(
            listed[0].usable(),
            Err(InstallError::NewerLauncher)
        ));
        assert_eq!(std::fs::read(folder.join(INSTANCE_FILE)).unwrap(), written);
        assert_eq!(folders(&root), ["Createrington"]);
    }

    #[tokio::test]
    async fn an_instance_file_that_cannot_be_read_is_an_error_and_stays_as_it_is() {
        let root = scratch_dir("instance-reread");
        let origin = Origin::Modrinth {
            project_id: Some("1KVo5zza".into()),
            version_id: Some("packVers".into()),
        };
        let instance = Instances::new(&root, Channel::Dev)
            .create_pack("Fabulously Optimized", origin, None)
            .await
            .unwrap();
        let file = instance.folder().join(INSTANCE_FILE);
        let written = std::fs::read(&file).unwrap();
        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir(&file).unwrap();

        let unreadable = [
            instance.hold_pack_version("newVers0").await,
            instance.describe(&project("Fabulously Optimized")).await,
            instance.keep_folder().await,
        ];

        for result in unreadable {
            assert!(matches!(result, Err(InstallError::Disk(_))), "{result:?}");
        }
        std::fs::remove_dir(&file).unwrap();
        assert!(matches!(
            instance.hold_pack_version("newVers0").await,
            Err(InstallError::Disk(error)) if error.kind() == io::ErrorKind::NotFound
        ));

        let damaged: [&[u8]; 3] = [
            b"{ not json",
            br#"{"format":"two","id":"kept"}"#,
            br#"{"id":"kept"}"#,
        ];
        for bytes in damaged {
            std::fs::write(&file, bytes).unwrap();
            let result = instance.hold_pack_version("newVers0").await;
            assert!(
                matches!(
                    result,
                    Err(InstallError::Disk(ref error)) if error.kind() == io::ErrorKind::InvalidData
                ),
                "{result:?}"
            );
            assert_eq!(std::fs::read(&file).unwrap(), bytes);
        }

        let mut newer: Value = serde_json::from_slice(&written).unwrap();
        newer["format"] = json!(Stored::FORMAT + 1);
        let newer = serde_json::to_vec(&newer).unwrap();
        std::fs::write(&file, &newer).unwrap();
        assert!(matches!(
            instance.hold_pack_version("newVers0").await,
            Err(InstallError::NewerLauncher)
        ));
        assert_eq!(std::fs::read(&file).unwrap(), newer);

        std::fs::write(&file, &written).unwrap();
        assert!(instance.hold_pack_version("newVers0").await.unwrap());
        assert_eq!(
            file_of(instance.folder())["origin"]["versionId"],
            json!("newVers0")
        );
    }

    #[tokio::test]
    async fn a_folder_without_a_readable_instance_file_is_not_an_instance() {
        let root = scratch_dir("instance-unreadable");
        let broken = root.join("instances").join("dev-broken");
        std::fs::create_dir_all(&broken).unwrap();
        std::fs::write(broken.join(INSTANCE_FILE), b"{ not json").unwrap();
        std::fs::create_dir_all(root.join("instances/dev-plain/saves")).unwrap();
        let before = root.join("instances").join("dev");
        std::fs::create_dir_all(&before).unwrap();
        let unknown = br#"{"id":"kept","name":"Other","channel":"dev","origin":{"source":"somewhere-new"},"createdAt":1}"#;
        std::fs::write(before.join(INSTANCE_FILE), unknown).unwrap();

        let listed = Instances::new(&root, Channel::Dev).list().await.unwrap();

        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].folder(), root.join("instances/Createrington"));
        assert_eq!(
            std::fs::read(broken.join(INSTANCE_FILE)).unwrap(),
            b"{ not json"
        );
        assert_eq!(std::fs::read(before.join(INSTANCE_FILE)).unwrap(), unknown);
    }

    #[test]
    fn a_folder_is_named_as_its_modpack_is() {
        for name in [
            "Createrington",
            "Createrington Rails 'n Sails",
            "All the Mods 10!",
            "Čeština",
            "Console",
            "COM10",
            "v1.2 (beta)",
        ] {
            assert_eq!(folder_name(name), name);
        }
    }

    #[test]
    fn a_folder_name_leaves_out_what_a_file_system_refuses() {
        assert_eq!(
            folder_name("Createrington: Reloaded"),
            "Createrington Reloaded"
        );
        assert_eq!(folder_name("  All  the\tMods\n10  "), "All the Mods 10");
        assert_eq!(folder_name("a<b>c\"d/e\\f|g?h*i"), "a b c d e f g h i");
        assert_eq!(folder_name("../..\\evil"), "evil");
        assert_eq!(folder_name("Pack v1."), "Pack v1");
        assert_eq!(folder_name(".hidden"), "hidden");
        for nameless in ["", "???", "...", " . ", "\u{7}"] {
            assert_eq!(folder_name(nameless), "Modpack", "{nameless:?}");
        }
    }

    #[test]
    fn a_folder_is_never_named_as_a_device_is() {
        for (name, folder) in [
            ("CON", "_CON"),
            ("nul", "_nul"),
            ("Aux.old", "_Aux.old"),
            ("PRN .txt", "_PRN .txt"),
            ("com1", "_com1"),
            ("LPT9.pack", "_LPT9.pack"),
            ("COM²", "_COM²"),
        ] {
            assert_eq!(folder_name(name), folder);
        }
    }

    #[test]
    fn a_long_folder_name_is_cut_at_a_character() {
        let long = folder_name(&"abc ".repeat(40));
        assert_eq!(long.chars().count(), FOLDER_NAME_LENGTH - 1);
        assert!(long.ends_with("abc"));

        let accented = folder_name(&"š".repeat(100));
        assert_eq!(accented.chars().count(), FOLDER_NAME_LENGTH);
    }

    #[test]
    fn a_folder_name_fits_a_file_system_that_counts_bytes() {
        let trains = folder_name(&"🚂".repeat(100));

        assert_eq!(trains.len(), FOLDER_NAME_BYTES);
        assert_eq!(trains.chars().count(), FOLDER_NAME_BYTES / 4);
        let previous_log = format!("game-{}.previous.log", numbered(&trains, 99));
        assert!(previous_log.len() <= 255, "{}", previous_log.len());

        let mixed = folder_name(&format!("{}é", "🚂".repeat(49)));
        assert_eq!(mixed.len(), 49 * 4 + 2);
        let cut = folder_name(&format!("{}éé🚂", "🚂".repeat(49)));
        assert_eq!(cut.len(), FOLDER_NAME_BYTES);
        assert!(cut.ends_with("éé"));
    }

    #[test]
    fn a_taken_folder_name_is_counted_from_two() {
        assert_eq!(numbered("Createrington", 1), "Createrington");
        assert_eq!(numbered("Createrington", 2), "Createrington (2)");
        assert!(is_same_name("Createrington Pack", "createrington pack"));
        assert!(!is_same_name("Createrington", "Createrington (2)"));
    }

    #[test]
    fn an_instance_is_told_to_the_ui_without_its_folder() {
        let instance = Instance {
            id: InstanceId("an-id".into()),
            name: "Createrington".into(),
            origin: Origin::Createrington {
                slug: "createrington".into(),
            },
            created_at: 1_790_000_000,
            project: None,
            folder: PathBuf::from("instances").join("Createrington"),
            newer: false,
            unnamed_folder: true,
        };

        assert_eq!(
            serde_json::to_value(&instance).unwrap(),
            json!({
                "id": "an-id",
                "name": "Createrington",
                "origin": { "source": "createrington", "slug": "createrington" },
                "createdAt": 1_790_000_000,
                "project": null,
            })
        );

        let custom = Instance {
            origin: Origin::Custom {
                minecraft_version: "1.21.1".into(),
                loader: None,
            },
            ..instance
        };
        assert_eq!(
            serde_json::to_value(&custom).unwrap()["origin"],
            json!({ "source": "custom", "minecraftVersion": "1.21.1", "loader": null })
        );

        let modrinth = Instance {
            origin: Origin::Modrinth {
                project_id: Some("1KVo5zza".into()),
                version_id: None,
            },
            ..custom
        };
        assert_eq!(
            serde_json::to_value(&modrinth).unwrap()["origin"],
            json!({ "source": "modrinth", "projectId": "1KVo5zza", "versionId": null })
        );
    }

    #[tokio::test]
    async fn a_modrinth_instance_keeps_its_ids_and_project_and_is_read_without_them() {
        let root = scratch_dir("instance-modrinth");
        let instances = Instances::new(&root, Channel::Dev);
        let project = InstanceProject {
            name: "Fabulously Optimized".into(),
            summary: Some("Fast".into()),
            icon_url: None,
            url: "https://modrinth.com/modpack/fabulously-optimized".into(),
        };

        let known = instances
            .create_pack(
                "Fabulously Optimized",
                Origin::Modrinth {
                    project_id: Some("1KVo5zza".into()),
                    version_id: Some("packVers".into()),
                },
                Some(project.clone()),
            )
            .await
            .unwrap();
        let unknown = instances
            .create_pack(
                "My Pack",
                Origin::Modrinth {
                    project_id: None,
                    version_id: None,
                },
                None,
            )
            .await
            .unwrap();

        assert_eq!(known.pack_slug(), None);
        assert_eq!(known.folder(), root.join("instances/Fabulously Optimized"));
        assert!(!known.waits_for_its_name());
        assert_eq!(known.project, Some(project));
        assert_eq!(
            file_of(known.folder())["origin"],
            json!({ "source": "modrinth", "projectId": "1KVo5zza", "versionId": "packVers" })
        );
        assert_eq!(unknown.name, "My Pack");
        assert_eq!(unknown.project, None);
        assert_eq!(
            file_of(unknown.folder())["origin"],
            json!({ "source": "modrinth", "projectId": null, "versionId": null })
        );

        let by_hand = root.join("instances").join("By Hand");
        std::fs::create_dir_all(&by_hand).unwrap();
        let stored = json!({
            "format": 1,
            "id": "by-hand",
            "name": "By Hand",
            "channel": "dev",
            "origin": { "source": "modrinth" },
            "createdAt": 1_790_000_000,
        });
        std::fs::write(
            by_hand.join(INSTANCE_FILE),
            serde_json::to_vec(&stored).unwrap(),
        )
        .unwrap();

        let listed = instances.list().await.unwrap();

        assert_eq!(listed.len(), 3);
        assert!(listed.contains(&known));
        assert!(listed.contains(&unknown));
        let read = listed
            .iter()
            .find(|instance| instance.name == "By Hand")
            .unwrap();
        assert_eq!(
            read.origin,
            Origin::Modrinth {
                project_id: None,
                version_id: None,
            }
        );
    }

    #[tokio::test]
    async fn a_custom_instance_is_made_for_its_game_and_has_no_pack() {
        let root = scratch_dir("instance-custom");
        let instances = Instances::new(&root, Channel::Dev);

        let plain = instances
            .create_custom(" Vanilla ", "1.21.1", None)
            .await
            .unwrap();
        let with_loader = instances
            .create_custom("", "1.21.1", Some("neoforge-21.1.249"))
            .await
            .unwrap();

        assert_eq!(plain.name, "Vanilla");
        assert_eq!(plain.pack_slug(), None);
        assert_eq!(
            plain.origin,
            Origin::Custom {
                minecraft_version: "1.21.1".into(),
                loader: None,
            }
        );
        assert_eq!(plain.folder(), root.join("instances/Vanilla"));
        assert!(!plain.waits_for_its_name());
        assert_eq!(
            file_of(plain.folder()),
            json!({
                "format": 1,
                "id": plain.id,
                "name": "Vanilla",
                "channel": "dev",
                "origin": { "source": "custom", "minecraftVersion": "1.21.1", "loader": null },
                "createdAt": plain.created_at,
            })
        );
        assert_eq!(with_loader.name, "Minecraft 1.21.1 with NeoForge 21.1.249");
        assert_eq!(
            file_of(with_loader.folder())["origin"],
            json!({ "source": "custom", "minecraftVersion": "1.21.1", "loader": "neoforge-21.1.249" })
        );

        let listed = instances.list().await.unwrap();
        assert_eq!(listed.len(), 2);
        assert!(listed.contains(&plain));
        assert!(listed.contains(&with_loader));
        assert_eq!(instances.find(&plain.id).await.unwrap(), plain);
        let main = instances
            .of_pack("createrington", "Createrington", None)
            .await
            .unwrap();
        assert_ne!(main.id, plain.id);
        assert_eq!(main.pack_slug(), Some("createrington"));
        assert_eq!(instances.list().await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn a_custom_instance_with_a_loader_this_launcher_does_not_install_is_refused() {
        let root = scratch_dir("instance-custom-loader");
        let instances = Instances::new(&root, Channel::Dev);

        let refused = instances
            .create_custom("LiteLoader", "1.21.1", Some("liteloader-1.12.2"))
            .await;

        assert!(matches!(
            refused,
            Err(InstallError::UnsupportedLoader(name)) if name == "liteloader-1.12.2"
        ));
        assert!(!root.join("instances").exists());
    }

    #[tokio::test]
    async fn a_custom_instance_written_by_hand_is_read() {
        let root = scratch_dir("instance-custom-by-hand");
        let folder = root.join("instances").join("Vanilla 1.19");
        std::fs::create_dir_all(&folder).unwrap();
        let stored = json!({
            "format": 1,
            "id": "by-hand",
            "name": "Vanilla 1.19",
            "channel": "dev",
            "origin": { "source": "custom", "minecraftVersion": "1.19", "loader": null },
            "createdAt": 1_790_000_000,
        });
        std::fs::write(
            folder.join(INSTANCE_FILE),
            serde_json::to_vec(&stored).unwrap(),
        )
        .unwrap();

        let listed = Instances::new(&root, Channel::Dev).list().await.unwrap();

        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].name, "Vanilla 1.19");
        assert_eq!(
            listed[0].origin,
            Origin::Custom {
                minecraft_version: "1.19".into(),
                loader: None,
            }
        );
        assert_eq!(folders(&root), ["Vanilla 1.19"]);
    }
}
