use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
};

use launcher_api::{PackFileSource, PackFolder};
use serde::{Deserialize, Serialize};

use crate::{
    error::InstallError,
    hash::Sha1,
    marker::{self, Versioned},
    pack::{key, toggled, PackRecord, DISABLED_SUFFIX},
};

pub(crate) const ADDED_FILE: &str = "added.json";
const FOLDERS: [PackFolder; 3] = [
    PackFolder::Mods,
    PackFolder::Resourcepacks,
    PackFolder::Shaderpacks,
];

/// Where content a player added through the launcher comes from, with the IDs to look it up again.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "source",
    rename_all = "lowercase",
    rename_all_fields = "camelCase"
)]
pub enum ContentSource {
    Curseforge {
        project_id: u64,
        file_id: u64,
    },
    Modrinth {
        project_id: String,
        version_id: String,
    },
}

/// One mod, resource pack or shader the player added through the launcher, as the instance records it. Nothing writes these records yet: the screen for added content will.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AddedFile {
    #[serde(flatten)]
    pub source: ContentSource,
    /// Relative to the instance, with forward slashes, as the launcher put the file there.
    pub path: String,
    pub size: u64,
    pub sha1: Sha1,
    /// In seconds since 1970.
    pub added_at: u64,
}

#[derive(Default, Serialize, Deserialize)]
struct Added {
    files: Vec<AddedFile>,
}

impl Versioned for Added {
    const FORMAT: u32 = 1;
}

/// Where a file of an instance came from.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(
    tag = "origin",
    rename_all = "kebab-case",
    rename_all_fields = "camelCase"
)]
pub enum ContentOrigin {
    /// The installed pack release shipped it. The project and the source are known once the app has been asked about the file.
    Pack {
        file_id: u64,
        project_id: Option<u64>,
        source: Option<PackFileSource>,
    },
    /// The player added it through the launcher.
    Added {
        #[serde(flatten)]
        source: ContentSource,
        added_at: u64,
    },
    /// The player, or the game, put it into the folder.
    ByHand,
}

/// One mod, resource pack or shader an instance holds, as its folder has it right now.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ContentEntry {
    pub folder: PackFolder,
    /// The name in the folder, without the ending that switches a file off.
    pub name: String,
    /// Relative to the instance, with forward slashes.
    pub path: String,
    /// Of the file, or of everything inside for a folder.
    pub size: u64,
    pub enabled: bool,
    pub origin: ContentOrigin,
}

/// The content the player added through the launcher, as the instance records it. An instance without the record holds none. A record a newer launcher wrote is an error.
pub(crate) async fn added(instance: &Path) -> Result<Vec<AddedFile>, InstallError> {
    let record: Option<Added> = marker::read(&instance.join(ADDED_FILE)).await?;
    Ok(record.map(|added| added.files).unwrap_or_default())
}

#[cfg(test)]
pub(crate) async fn write_added(instance: &Path, files: Vec<AddedFile>) -> io::Result<()> {
    marker::write(&instance.join(ADDED_FILE), &Added { files }).await
}

/// Everything in the mods, resource packs and shaders folders of the instance, told apart by where it came from. A file of the pack or of the added content is recognised whether the player switched it on or off since, and whatever else is there was put there by hand.
pub(crate) async fn list(
    instance: &Path,
    record: Option<&PackRecord>,
    added: &[AddedFile],
) -> io::Result<Vec<ContentEntry>> {
    let mut known = HashMap::new();
    let mut know = |path: &str, origin: ContentOrigin| {
        known.insert(key(&toggled(path)), origin.clone());
        known.insert(key(path), origin);
    };
    for file in record
        .map(|record| record.files.as_slice())
        .unwrap_or_default()
    {
        let origin = ContentOrigin::Pack {
            file_id: file.file_id,
            project_id: file.project_id,
            source: file.source.clone(),
        };
        know(&file.file.path, origin);
    }
    for file in added {
        let origin = ContentOrigin::Added {
            source: file.source.clone(),
            added_at: file.added_at,
        };
        know(&file.path, origin);
    }
    let instance = instance.to_owned();
    let scan = move || {
        let mut entries = Vec::new();
        for folder in FOLDERS {
            let found = match std::fs::read_dir(instance.join(folder.name())) {
                Ok(found) => found,
                Err(error) if error.kind() == io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error),
            };
            for entry in found {
                let entry = entry?;
                let found = entry.file_name().to_string_lossy().into_owned();
                let size = match entry.file_type()?.is_dir() {
                    true => size_of_folder(entry.path())?,
                    false => entry.metadata()?.len(),
                };
                let path = format!("{}/{found}", folder.name());
                let (name, enabled) = match found.strip_suffix(DISABLED_SUFFIX) {
                    Some(name) => (name.to_owned(), false),
                    None => (found.clone(), true),
                };
                let origin = known
                    .get(&key(&path))
                    .cloned()
                    .unwrap_or(ContentOrigin::ByHand);
                entries.push(ContentEntry {
                    folder,
                    name,
                    path,
                    size,
                    enabled,
                    origin,
                });
            }
        }
        entries.sort_by(|one, other| {
            (one.folder.name(), key(&one.name)).cmp(&(other.folder.name(), key(&other.name)))
        });
        Ok(entries)
    };
    tokio::task::spawn_blocking(scan)
        .await
        .map_err(io::Error::other)?
}

fn size_of_folder(folder: PathBuf) -> io::Result<u64> {
    let mut folders = vec![folder];
    let mut size = 0;
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder)? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                folders.push(entry.path());
            } else {
                size += entry.metadata()?.len();
            }
        }
    }
    Ok(size)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::{
        download::Downloader,
        pack::{
            self,
            tests::{publish_pack, MODS, OVERRIDES},
        },
        progress::Progress,
        testing::{scratch_dir, Site},
    };

    const LOADER: &str = "neoforge-21.1.249";

    fn modrinth(path: &str, contents: &[u8]) -> AddedFile {
        AddedFile {
            source: ContentSource::Modrinth {
                project_id: "AANobbMI".into(),
                version_id: "mc1.21.1-0.6.0".into(),
            },
            path: path.to_owned(),
            size: contents.len() as u64,
            sha1: Sha1::of(contents),
            added_at: 1_790_000_000,
        }
    }

    fn curseforge(path: &str, contents: &[u8]) -> AddedFile {
        AddedFile {
            source: ContentSource::Curseforge {
                project_id: 238222,
                file_id: 5_900_000,
            },
            path: path.to_owned(),
            size: contents.len() as u64,
            sha1: Sha1::of(contents),
            added_at: 1_790_000_001,
        }
    }

    fn write(instance: &Path, path: &str, contents: &[u8]) {
        let target = instance.join(path);
        std::fs::create_dir_all(target.parent().unwrap()).unwrap();
        std::fs::write(target, contents).unwrap();
    }

    async fn install_pack(instance: &Path, site: &Site) -> PackRecord {
        let source = publish_pack(site, "1.21.1", LOADER, &MODS, OVERRIDES);
        let downloader = Downloader::for_tests();
        let progress = Progress::new();
        let plan = pack::plan(instance, &downloader, &source, &source.pack(), false, None)
            .await
            .unwrap();
        progress.expect(plan.size());
        plan.install(&downloader, &progress, || Ok(()))
            .await
            .unwrap();
        pack::record(instance).await.unwrap().unwrap()
    }

    fn summary(entry: &ContentEntry) -> (String, bool, &'static str) {
        let origin = match entry.origin {
            ContentOrigin::Pack { .. } => "pack",
            ContentOrigin::Added { .. } => "added",
            ContentOrigin::ByHand => "by hand",
        };
        (entry.path.clone(), entry.enabled, origin)
    }

    #[tokio::test]
    async fn the_three_origins_are_told_apart_whatever_the_player_switched_since() {
        let instance = scratch_dir("content-origins");
        let site = Site::open().await;
        let record = install_pack(&instance, &site).await;
        let mods = instance.join("mods");
        std::fs::rename(
            mods.join("optional.jar.disabled"),
            mods.join("optional.jar"),
        )
        .unwrap();
        std::fs::rename(mods.join("create.jar"), mods.join("create.jar.disabled")).unwrap();
        write(&instance, "mods/sodium.jar", b"sodium");
        write(
            &instance,
            "resourcepacks/stay-true.zip.disabled",
            b"stay true",
        );
        let recorded = vec![
            modrinth("mods/sodium.jar", b"sodium"),
            curseforge("resourcepacks/stay-true.zip", b"stay true"),
        ];
        write_added(&instance, recorded.clone()).await.unwrap();
        write(&instance, "mods/Handmade.jar", b"by hand");
        write(&instance, "mods/old.jar.disabled", b"old");
        write(&instance, "resourcepacks/unpacked/pack.mcmeta", b"{}");
        write(&instance, "resourcepacks/unpacked/assets/a.png", b"png");

        let added = added(&instance).await.unwrap();
        assert_eq!(added, recorded);
        let listed = list(&instance, Some(&record), &added).await.unwrap();

        let summaries: Vec<_> = listed.iter().map(summary).collect();
        let expected = [
            ("mods/create.jar.disabled", false, "pack"),
            ("mods/Handmade.jar", true, "by hand"),
            ("mods/old.jar.disabled", false, "by hand"),
            ("mods/optional.jar", true, "pack"),
            ("mods/sodium.jar", true, "added"),
            ("resourcepacks/faithful.zip", true, "pack"),
            ("resourcepacks/stay-true.zip.disabled", false, "added"),
            ("resourcepacks/unpacked", true, "by hand"),
            ("shaderpacks/shader.zip", true, "pack"),
        ];
        let expected: Vec<_> = expected
            .iter()
            .map(|(path, enabled, origin)| (path.to_string(), *enabled, *origin))
            .collect();
        assert_eq!(summaries, expected);

        let create = &listed[0];
        assert_eq!(create.folder, PackFolder::Mods);
        assert_eq!(create.name, "create.jar");
        assert_eq!(create.size, 10);
        assert_eq!(
            create.origin,
            ContentOrigin::Pack {
                file_id: 11,
                project_id: Some(1011),
                source: Some(PackFileSource::Curseforge),
            }
        );
        assert_eq!(listed[3].name, "optional.jar");
        assert!(matches!(
            listed[3].origin,
            ContentOrigin::Pack { file_id: 12, .. }
        ));
        assert_eq!(
            listed[4].origin,
            ContentOrigin::Added {
                source: added[0].source.clone(),
                added_at: 1_790_000_000,
            }
        );
        assert_eq!(listed[6].name, "stay-true.zip");
        assert_eq!(
            listed[6].origin,
            ContentOrigin::Added {
                source: added[1].source.clone(),
                added_at: 1_790_000_001,
            }
        );
        let unpacked = &listed[7];
        assert_eq!(unpacked.folder, PackFolder::Resourcepacks);
        assert_eq!(unpacked.size, 2 + 3);
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn without_a_pack_and_a_record_everything_was_put_there_by_hand() {
        let instance = scratch_dir("content-by-hand");
        write(&instance, "mods/handmade.jar", b"by hand");

        let added = added(&instance).await.unwrap();
        let listed = list(&instance, None, &added).await.unwrap();

        assert!(added.is_empty());
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].path, "mods/handmade.jar");
        assert_eq!(listed[0].origin, ContentOrigin::ByHand);
        assert!(list(&instance.join("missing"), None, &[])
            .await
            .unwrap()
            .is_empty());
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn added_record_is_written_as_the_other_records_and_read_back() {
        let instance = scratch_dir("content-added-record");
        let files = vec![
            modrinth("mods/sodium.jar", b"sodium"),
            curseforge("shaderpacks/bsl.zip", b"bsl"),
        ];

        write_added(&instance, files.clone()).await.unwrap();

        let written: serde_json::Value =
            serde_json::from_slice(&std::fs::read(instance.join(ADDED_FILE)).unwrap()).unwrap();
        assert_eq!(
            written,
            json!({
                "format": 1,
                "files": [
                    {"source": "modrinth", "projectId": "AANobbMI", "versionId": "mc1.21.1-0.6.0", "path": "mods/sodium.jar", "size": 6, "sha1": Sha1::of(b"sodium").to_string(), "addedAt": 1_790_000_000},
                    {"source": "curseforge", "projectId": 238222, "fileId": 5_900_000, "path": "shaderpacks/bsl.zip", "size": 3, "sha1": Sha1::of(b"bsl").to_string(), "addedAt": 1_790_000_001}
                ]
            })
        );
        assert_eq!(added(&instance).await.unwrap(), files);
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[tokio::test]
    async fn added_record_of_a_newer_launcher_is_refused() {
        let instance = scratch_dir("content-added-newer");
        std::fs::write(
            instance.join(ADDED_FILE),
            br#"{"format":2,"files":[],"groups":[]}"#,
        )
        .unwrap();

        let result = added(&instance).await;

        assert!(matches!(result, Err(InstallError::NewerLauncher)));
        let _ = std::fs::remove_dir_all(&instance);
    }

    #[test]
    fn an_entry_is_told_to_the_ui_with_its_origin_flat() {
        let entry = ContentEntry {
            folder: PackFolder::Mods,
            name: "sodium.jar".into(),
            path: "mods/sodium.jar.disabled".into(),
            size: 6,
            enabled: false,
            origin: ContentOrigin::Added {
                source: ContentSource::Modrinth {
                    project_id: "AANobbMI".into(),
                    version_id: "mc1.21.1-0.6.0".into(),
                },
                added_at: 1_790_000_000,
            },
        };
        assert_eq!(
            serde_json::to_value(&entry).unwrap(),
            json!({
                "folder": "mods",
                "name": "sodium.jar",
                "path": "mods/sodium.jar.disabled",
                "size": 6,
                "enabled": false,
                "origin": {"origin": "added", "source": "modrinth", "projectId": "AANobbMI", "versionId": "mc1.21.1-0.6.0", "addedAt": 1_790_000_000}
            })
        );

        let pack = ContentOrigin::Pack {
            file_id: 11,
            project_id: None,
            source: None,
        };
        assert_eq!(
            serde_json::to_value(&pack).unwrap(),
            json!({"origin": "pack", "fileId": 11, "projectId": null, "source": null})
        );
        assert_eq!(
            serde_json::to_value(ContentOrigin::ByHand).unwrap(),
            json!({"origin": "by-hand"})
        );
    }
}
