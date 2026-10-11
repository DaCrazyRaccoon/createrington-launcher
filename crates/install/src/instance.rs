use std::{
    collections::HashSet,
    fmt, io,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use launcher_api::Project;
use launcher_core::config::Channel;
use serde::{Deserialize, Deserializer, Serialize};
use tokio::fs;
use uuid::Uuid;

use crate::{
    error::InstallError,
    layout::Layout,
    marker::{self, Shared, Versioned},
};

pub(crate) const INSTANCE_FILE: &str = "instance.json";
const CREATERINGTON: &str = "Createrington";
const UNNAMED_FOLDER: &str = "modpack";
const FOLDER_NAME_LENGTH: usize = 48;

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

/// Where the pack of an instance comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "source", rename_all = "lowercase")]
pub enum Origin {
    /// The modpack the main app announces.
    Createrington,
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
            name: project.name.trim().to_owned(),
            summary: project.summary.clone(),
            icon_url: project.icon_url.clone().filter(|url| !url.is_empty()),
            url: project.url.clone(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stored {
    id: InstanceId,
    name: String,
    channel: Channel,
    origin: Origin,
    created_at: u64,
    #[serde(
        default,
        skip_serializing_if = "Option::is_none",
        deserialize_with = "readable_project"
    )]
    project: Option<InstanceProject>,
}

impl Versioned for Stored {
    const FORMAT: u32 = 1;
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
    pub origin: Origin,
    /// In seconds since 1970.
    pub created_at: u64,
    /// The modpack as its site publishes it: icon, summary, page. `None` until the app has described the pack, and when the instance file holds one this launcher cannot read.
    pub project: Option<InstanceProject>,
    #[serde(skip)]
    folder: PathBuf,
    #[serde(skip)]
    newer: bool,
}

impl Instance {
    /// The game folder: mods, config, saves, options.
    pub fn folder(&self) -> &Path {
        &self.folder
    }

    /// The name of the game folder. No other instance has it, on any channel.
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

    /// Names the instance after this project and keeps what it shows of the project, as the app describes the pack. A project without a name leaves the instance its own. Answers whether the file changed. An instance of a newer launcher is left as it is. The instance file is read and written without the lock `Instances` lists under, which an instance cannot reach: the caller keeps two calls for one instance apart, and an ID a listing gave a copied folder in between is given again by the next listing.
    pub(crate) async fn describe(&self, project: &Project) -> io::Result<bool> {
        if self.newer {
            return Ok(false);
        }
        let file = self.folder.join(INSTANCE_FILE);
        let Ok(Some(Shared {
            record,
            newer: false,
        })) = marker::read_shared::<Stored>(&file).await
        else {
            return Ok(false);
        };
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
            ..record
        };
        marker::write(&file, &described).await?;
        log::info!("the instance {} is {} now", self.id, described.name);
        Ok(true)
    }

    /// The instance's name as its file says right now. `name` is what the file said when this value was read, and `describe` may have renamed the instance since.
    pub(crate) async fn name_now(&self) -> String {
        let file = self.folder.join(INSTANCE_FILE);
        match marker::read_shared::<Stored>(&file).await {
            Ok(Some(Shared { record, .. })) if record.id == self.id => record.name,
            _ => self.name.clone(),
        }
    }

    fn stored(&self, channel: Channel) -> Stored {
        Stored {
            id: self.id.clone(),
            name: self.name.clone(),
            channel,
            origin: self.origin,
            created_at: self.created_at,
            project: self.project.clone(),
        }
    }
}

/// The instances of one channel. Their folders are the only list of them: a folder with an instance file is an instance, and a folder that is deleted is gone.
pub struct Instances {
    folder: PathBuf,
    channel: Channel,
    changing: tokio::sync::Mutex<()>,
}

impl Instances {
    /// `root` is the launcher's local data folder.
    pub fn new(root: impl Into<PathBuf>, channel: Channel) -> Self {
        Self {
            folder: Layout::new(root).instances(),
            channel,
            changing: tokio::sync::Mutex::new(()),
        }
    }

    /// Every instance of this channel, the oldest first. The game folder a channel had before there were instances becomes one where it is, unless it already holds an instance file, readable or not. A copied folder gets an ID of its own and the folder it was copied from keeps its ID. A channel without an instance gets an empty one for Createrington.
    pub async fn list(&self) -> Result<Vec<Instance>, InstallError> {
        let _changing = self.changing.lock().await;
        let listed = async {
            self.adopt_first().await?;
            let mut instances = self.told_apart(self.read().await?).await?;
            if instances.is_empty() {
                let created = self.create(CREATERINGTON, Origin::Createrington).await?;
                instances.push(created);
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

    /// The instance with this ID, as its folder says right now. Changes nothing on disk.
    pub async fn find(&self, id: &InstanceId) -> Result<Instance, InstallError> {
        let instances = self.read().await.map_err(InstallError::Disk)?;
        instances
            .into_iter()
            .find(|instance| instance.id == *id)
            .ok_or(InstallError::UnknownInstance)
    }

    async fn read(&self) -> io::Result<Vec<Instance>> {
        let mut entries = match fs::read_dir(&self.folder).await {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(error),
        };
        let mut instances = Vec::new();
        while let Some(entry) = entries.next_entry().await? {
            let found = entry.metadata().await?;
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
            origin: record.origin,
            created_at: record.created_at,
            project: record.project,
            folder,
            newer,
        })
    }

    async fn adopt_first(&self) -> io::Result<()> {
        let folder = self.folder.join(self.channel.first_instance_name());
        let Ok(found) = fs::metadata(&folder).await else {
            return Ok(());
        };
        let file = folder.join(INSTANCE_FILE);
        if !found.is_dir() || fs::try_exists(&file).await? {
            return Ok(());
        }
        let stored = Stored {
            id: InstanceId::new(),
            name: CREATERINGTON.into(),
            channel: self.channel,
            origin: Origin::Createrington,
            created_at: found.created().map_or_else(|_| now(), seconds),
            project: None,
        };
        marker::write(&file, &stored).await?;
        log::info!(
            "the game folder {} is now the instance {}",
            folder.display(),
            stored.id
        );
        Ok(())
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

    async fn create(&self, name: &str, origin: Origin) -> io::Result<Instance> {
        fs::create_dir_all(&self.folder).await?;
        let first = format!("{}{}", self.channel.instance_prefix(), folder_name(name));
        let mut number = 1;
        let folder = loop {
            let candidate = match number {
                1 => first.clone(),
                number => format!("{first}-{number}"),
            };
            let folder = self.folder.join(candidate);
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
            project: None,
            folder,
            newer: false,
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
        if character.is_ascii_alphanumeric() {
            folder.push(character.to_ascii_lowercase());
        } else if !folder.is_empty() && !folder.ends_with('-') {
            folder.push('-');
        }
    }
    folder.truncate(FOLDER_NAME_LENGTH);
    match folder.trim_end_matches('-') {
        "" => UNNAMED_FOLDER.into(),
        folder => folder.into(),
    }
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

    /// The one instance of the dev channel in `root`, in the folder a dev build had before there were instances.
    pub(crate) async fn first_instance(root: &Path) -> Instance {
        std::fs::create_dir_all(root.join("instances/dev")).unwrap();
        let mut instances = Instances::new(root, Channel::Dev).list().await.unwrap();
        assert_eq!(instances.len(), 1);
        instances.remove(0)
    }

    /// One more instance of the dev channel in `root`.
    pub(crate) async fn another_instance(root: &Path, name: &str) -> Instance {
        Instances::new(root, Channel::Dev)
            .create(name, Origin::Createrington)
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
        let folder = root.join("instances").join("dev-createrington");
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
            assert_eq!(folders(&root), ["dev-createrington"]);

            assert!(listed[0]
                .describe(&project("Createrington Pack"))
                .await
                .unwrap());
            let healed = instances.find(&listed[0].id).await.unwrap();
            assert_eq!(healed.project.unwrap().name, "Createrington Pack");
        }
    }

    #[tokio::test]
    async fn a_channel_without_an_instance_gets_an_empty_one_for_createrington() {
        let root = scratch_dir("instance-first");
        let instances = Instances::new(&root, Channel::Staging);

        let listed = instances.list().await.unwrap();

        assert_eq!(listed.len(), 1);
        let instance = &listed[0];
        let folder = root.join("instances").join("staging-createrington");
        assert_eq!(instance.folder(), folder);
        assert_eq!(instance.folder_name(), "staging-createrington");
        assert_eq!(instance.name, "Createrington");
        assert_eq!(instance.origin, Origin::Createrington);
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
                "createdAt": instance.created_at,
            })
        );
        assert_eq!(std::fs::read_dir(&folder).unwrap().count(), 1);

        assert_eq!(instances.list().await.unwrap(), listed);
        assert_eq!(folders(&root), ["staging-createrington"]);
    }

    #[tokio::test]
    async fn a_production_build_names_the_folder_after_the_modpack_alone() {
        let root = scratch_dir("instance-production");

        let listed = Instances::new(&root, Channel::Production)
            .list()
            .await
            .unwrap();

        assert_eq!(listed[0].folder(), root.join("instances/createrington"));
    }

    #[tokio::test]
    async fn the_game_folder_of_a_channel_becomes_an_instance_where_it_is() {
        let root = scratch_dir("instance-adopt");
        let folder = root.join("instances").join("staging");
        std::fs::create_dir_all(folder.join("mods")).unwrap();
        std::fs::write(folder.join("pack.json"), b"{\"version\":\"1.3.3\"}").unwrap();
        std::fs::write(folder.join("mods/create.jar"), b"create").unwrap();
        let instances = Instances::new(&root, Channel::Staging);

        let listed = instances.list().await.unwrap();

        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].folder(), folder);
        assert_eq!(listed[0].name, "Createrington");
        assert_eq!(file_of(&folder)["channel"], "staging");
        assert_eq!(
            std::fs::read(folder.join("pack.json")).unwrap(),
            b"{\"version\":\"1.3.3\"}"
        );
        assert_eq!(
            std::fs::read(folder.join("mods/create.jar")).unwrap(),
            b"create"
        );
        assert_eq!(folders(&root), ["staging"]);

        assert_eq!(instances.list().await.unwrap(), listed);
    }

    #[tokio::test]
    async fn channels_never_see_each_others_instances() {
        let root = scratch_dir("instance-channels");
        std::fs::create_dir_all(root.join("instances/production/saves")).unwrap();
        let staging = Instances::new(&root, Channel::Staging);
        let production = Instances::new(&root, Channel::Production);

        let tester = staging.list().await.unwrap();

        assert_eq!(folders(&root), ["production", "staging-createrington"]);
        assert!(!root.join("instances/production/instance.json").exists());

        let player = production.list().await.unwrap();

        assert_eq!(player.len(), 1);
        assert_eq!(player[0].folder(), root.join("instances/production"));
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
        std::fs::create_dir_all(root.join("instances/dev-createrington/saves")).unwrap();
        std::fs::write(root.join("instances/dev-createrington-2"), b"a file").unwrap();

        let listed = Instances::new(&root, Channel::Dev).list().await.unwrap();

        assert_eq!(
            listed[0].folder(),
            root.join("instances/dev-createrington-3")
        );
        assert!(!root
            .join("instances/dev-createrington/instance.json")
            .exists());
    }

    #[tokio::test]
    async fn an_empty_folder_of_that_name_is_taken_over() {
        let root = scratch_dir("instance-empty-folder");
        std::fs::create_dir_all(root.join("instances/dev-createrington")).unwrap();

        let listed = Instances::new(&root, Channel::Dev).list().await.unwrap();

        assert_eq!(listed[0].folder(), root.join("instances/dev-createrington"));
        assert_eq!(folders(&root), ["dev-createrington"]);
    }

    #[tokio::test]
    async fn a_copied_folder_is_an_instance_of_its_own() {
        let root = scratch_dir("instance-copy");
        let instances = Instances::new(&root, Channel::Dev);
        let first = instances.list().await.unwrap().remove(0);
        let copy = root.join("instances").join("dev-createrington - Copy");
        std::fs::create_dir_all(&copy).unwrap();
        std::fs::copy(first.folder().join(INSTANCE_FILE), copy.join(INSTANCE_FILE)).unwrap();

        let listed = instances.list().await.unwrap();

        assert_eq!(listed.len(), 2);
        assert_eq!(listed[0], first);
        assert_eq!(listed[1].folder(), copy);
        assert_ne!(listed[1].id, first.id);
        assert_eq!(file_of(&copy)["id"], json!(listed[1].id));
        assert_eq!(file_of(first.folder())["id"], json!(first.id));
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

    #[tokio::test]
    async fn an_instance_of_a_newer_launcher_is_listed_and_left_as_it_is() {
        let root = scratch_dir("instance-newer");
        let folder = root.join("instances").join("dev-createrington");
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
        assert_eq!(folders(&root), ["dev-createrington"]);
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
        assert_eq!(listed[0].folder(), root.join("instances/dev-createrington"));
        assert_eq!(
            std::fs::read(broken.join(INSTANCE_FILE)).unwrap(),
            b"{ not json"
        );
        assert_eq!(std::fs::read(before.join(INSTANCE_FILE)).unwrap(), unknown);
    }

    #[test]
    fn folder_names_are_plain_lowercase_words() {
        assert_eq!(folder_name("Createrington"), "createrington");
        assert_eq!(
            folder_name("Createrington Rails 'n Sails"),
            "createrington-rails-n-sails"
        );
        assert_eq!(folder_name("  All the Mods 10!  "), "all-the-mods-10");
        assert_eq!(folder_name("../..\\evil"), "evil");
        assert_eq!(folder_name("Čeština"), "e-tina");
        assert_eq!(folder_name("???"), "modpack");
        assert_eq!(folder_name(""), "modpack");
        let long = folder_name(&"word ".repeat(40));
        assert!(long.len() <= FOLDER_NAME_LENGTH);
        assert!(!long.ends_with('-'));
    }

    #[test]
    fn an_instance_is_told_to_the_ui_without_its_folder() {
        let instance = Instance {
            id: InstanceId("an-id".into()),
            name: "Createrington".into(),
            origin: Origin::Createrington,
            created_at: 1_790_000_000,
            project: None,
            folder: PathBuf::from("instances").join("staging"),
            newer: false,
        };

        assert_eq!(
            serde_json::to_value(&instance).unwrap(),
            json!({
                "id": "an-id",
                "name": "Createrington",
                "origin": { "source": "createrington" },
                "createdAt": 1_790_000_000,
                "project": null,
            })
        );
    }
}
