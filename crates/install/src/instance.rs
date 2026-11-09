use std::{
    fmt,
    fs::Metadata,
    io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use launcher_api::{Project, ProjectSource};
use launcher_core::config::Channel;
use serde::{Deserialize, Deserializer, Serialize};
use tokio::fs;
use uuid::Uuid;

use crate::{
    error::InstallError,
    marker::{self, Shared, Versioned},
};

mod instances;

pub use instances::Instances;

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
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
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
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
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
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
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
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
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
pub(crate) mod tests;
