//! What the data folder holds, for the Storage section: each instance, the shared files by kind, the cache and the launcher's own data, with what a tidy would free.

use std::{
    fs,
    path::{Path, PathBuf},
};

use serde::Serialize;

use crate::{
    disk::size_of,
    error::InstallError,
    installers::Shared,
    instance::InstanceId,
    java::JAVA_DIR,
    layout::Layout,
    loader::LoaderKind,
    minecraft::{ASSETS_DIR, LIBRARIES_DIR, MINECRAFT_DIR},
    tidy::{self, Tidied},
};

/// What the data folder holds, in bytes.
#[derive(Debug, Default, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct StorageUsage {
    /// Every instance of the channel, the oldest first.
    pub instances: Vec<InstanceUsage>,
    /// The Java runtimes.
    pub java: u64,
    /// The Minecraft clients with their libraries and assets.
    pub minecraft: u64,
    /// The mod loaders.
    pub loaders: u64,
    /// The cache, web cache included.
    pub cache: u64,
    /// The settings and the download history, with whatever else lies in the folder.
    pub data: u64,
    /// Everything together.
    pub total: u64,
    /// What a tidy of the shared folder would remove.
    pub unused: Tidied,
}

/// The game folder of one instance.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct InstanceUsage {
    pub id: InstanceId,
    /// In bytes.
    pub size: u64,
}

pub(crate) async fn usage(shared: &Shared) -> Result<StorageUsage, InstallError> {
    let instances: Vec<(InstanceId, PathBuf)> = shared
        .instances
        .list()
        .await?
        .into_iter()
        .map(|instance| (instance.id.clone(), instance.folder().to_owned()))
        .collect();
    let unused = tidy::unused(shared).await.unwrap_or_default();
    let layout = shared.layout.clone();
    let mut usage = tokio::task::spawn_blocking(move || measure(&layout, &instances))
        .await
        .unwrap_or_default();
    usage.unused = unused;
    Ok(usage)
}

fn measure(layout: &Layout, instances: &[(InstanceId, PathBuf)]) -> StorageUsage {
    let mut usage = StorageUsage {
        instances: instances
            .iter()
            .map(|(id, folder)| InstanceUsage {
                id: id.clone(),
                size: size_of(folder),
            })
            .collect(),
        ..StorageUsage::default()
    };
    for entry in entries(&layout.instances()) {
        if !instances.iter().any(|(_, folder)| *folder == entry) {
            usage.data += size_of(&entry);
        }
    }
    for entry in entries(&layout.shared()) {
        let size = size_of(&entry);
        match entry.file_name().and_then(|name| name.to_str()) {
            Some(JAVA_DIR) => usage.java += size,
            Some(MINECRAFT_DIR | LIBRARIES_DIR | ASSETS_DIR) => usage.minecraft += size,
            Some(name) if is_loader_dir(name) => usage.loaders += size,
            _ => usage.data += size,
        }
    }
    usage.cache = size_of(&layout.cache());
    for entry in entries(layout.root()) {
        let known = [layout.instances(), layout.shared(), layout.cache()];
        if !known.contains(&entry) {
            usage.data += size_of(&entry);
        }
    }
    usage.total = usage
        .instances
        .iter()
        .map(|instance| instance.size)
        .sum::<u64>()
        + usage.java
        + usage.minecraft
        + usage.loaders
        + usage.cache
        + usage.data;
    usage
}

fn is_loader_dir(name: &str) -> bool {
    LoaderKind::ALL
        .iter()
        .any(|kind| kind.family().id() == name)
}

fn entries(folder: &Path) -> Vec<PathBuf> {
    fs::read_dir(folder).map_or_else(
        |_| Vec::new(),
        |entries| entries.flatten().map(|entry| entry.path()).collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::scratch_dir;

    fn written(path: &Path, bytes: usize) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, vec![0; bytes]).unwrap();
    }

    #[test]
    fn every_byte_of_the_folder_lands_in_one_bucket() {
        let dir = scratch_dir("storage-usage");
        let layout = Layout::new(&dir);
        let pack = layout.instances().join("Pack");
        let id: InstanceId = "pack".parse().unwrap();
        written(&pack.join("mods").join("a.jar"), 100);
        written(&pack.join("saves").join("w").join("level.dat"), 30);
        written(&layout.instances().join("stray.txt"), 1);
        let shared = layout.shared();
        written(
            &shared.join("java").join("gamma").join("bin").join("j"),
            200,
        );
        written(&shared.join("minecraft").join("1.21.1").join("c.jar"), 40);
        written(&shared.join("libraries").join("l.jar"), 20);
        written(&shared.join("assets").join("objects").join("o"), 10);
        written(&shared.join("neoforge").join("21.1.1").join("v.json"), 7);
        written(&shared.join("fabric").join("0.16.5").join("v.json"), 3);
        written(&shared.join("install.lock"), 2);
        written(&layout.projects(), 50);
        written(&layout.webview().join("Cache").join("d"), 25);
        written(&layout.settings(), 4);
        written(&dir.join("notes.txt"), 6);

        let usage = measure(&layout, &[(id.clone(), pack)]);

        assert_eq!(
            usage,
            StorageUsage {
                instances: vec![InstanceUsage { id, size: 130 }],
                java: 200,
                minecraft: 70,
                loaders: 10,
                cache: 75,
                data: 13,
                total: 498,
                unused: Tidied::default(),
            }
        );
        assert_eq!(
            measure(&Layout::new(dir.join("missing")), &[]),
            StorageUsage::default()
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
