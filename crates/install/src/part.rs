use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tokio::fs;

use crate::{
    download::write_in_place,
    error::{self, InstallError},
    hash::Sha1,
    layout::single_name,
    marker::{self, InstalledFile, Newer, Recorded, Shared, Versioned},
};

const METADATA_FILE: &str = "version.json";

/// A record that lists the files its part put on disk.
pub(crate) trait Listing: Versioned + Send + 'static {
    fn files(&self) -> &[InstalledFile];

    fn into_files(self) -> Vec<InstalledFile>;
}

/// The record of a part that keeps nothing but its files: the Minecraft client and every loader. The paths are relative to the shared folder.
#[derive(Serialize, Deserialize)]
pub(crate) struct FilesRecord {
    pub files: Vec<InstalledFile>,
}

impl Versioned for FilesRecord {
    const FORMAT: u32 = 1;
}

impl Listing for FilesRecord {
    fn files(&self) -> &[InstalledFile] {
        &self.files
    }

    fn into_files(self) -> Vec<InstalledFile> {
        self.files
    }
}

/// Where a part lies under the shared folder: what is its own in a folder, its record next to that folder.
pub(crate) struct Place {
    /// The folder relative to the shared one, with forward slashes.
    pub name: String,
    pub folder: PathBuf,
    pub marker: PathBuf,
}

impl Place {
    /// The place of the part `id` among the parts kept in `dir`. An `id` that is not one plain name is refused.
    pub(crate) fn of(shared: &Path, dir: &str, id: &str) -> Result<Self, InstallError> {
        single_name(id).ok_or(InstallError::UnsafePath)?;
        let parts = shared.join(dir);
        Ok(Self {
            name: format!("{dir}/{id}"),
            folder: parts.join(id),
            marker: parts.join(format!("{id}.json")),
        })
    }

    /// Where the part stores the metadata it is run from.
    pub(crate) fn metadata(&self) -> PathBuf {
        self.folder.join(METADATA_FILE)
    }

    /// How a record lists `metadata` once it is stored at this place.
    pub(crate) fn metadata_file(&self, metadata: &[u8]) -> InstalledFile {
        InstalledFile {
            path: format!("{}/{METADATA_FILE}", self.name),
            size: metadata.len() as u64,
            sha1: Sha1::of(metadata),
        }
    }
}

/// The record of a part that is completely installed and still has every file below `base`. A part that lost files counts as not installed and keeps its marker: this is asked without the lock on the shared folder, by whoever wants to know whether a game can start, so it changes nothing, and the install that follows writes the marker anew. `name` is what the log calls the part.
pub(crate) async fn installed<T: Listing>(
    name: &str,
    base: &Path,
    marker: &Path,
) -> Result<Option<Shared<T>>, InstallError> {
    let Some(found) = marker::read_shared::<T>(marker).await? else {
        return Ok(None);
    };
    let base = base.to_owned();
    let (found, in_place) = error::blocking(move || {
        let in_place = marker::are_in_place(&base, found.record.files());
        Ok((found, in_place))
    })
    .await?;
    if !in_place {
        log::warn!("{name} has lost files");
        return marker::unusable(found.newer);
    }
    Ok(Some(found))
}

/// The stored metadata of a part at `place` that is completely installed and still has all its files, read by `parse`.
pub(crate) async fn installed_metadata<M>(
    name: &str,
    shared: &Path,
    place: &Place,
    parse: impl FnOnce(&[u8]) -> serde_json::Result<M>,
) -> Result<Option<M>, InstallError> {
    let Some(found) = installed::<FilesRecord>(name, shared, &place.marker).await? else {
        return Ok(None);
    };
    let Ok(stored) = fs::read(place.metadata()).await else {
        return marker::unusable(found.newer);
    };
    match parse(&stored) {
        Ok(metadata) => Ok(Some(metadata)),
        Err(error) => {
            log::warn!("the stored metadata of {name} is unreadable: {error}");
            marker::unusable(found.newer)
        }
    }
}

/// The files the install of a part recorded at `marker`, when there was one, relative to `base`.
pub(crate) async fn recorded<T: Listing>(
    name: String,
    base: &Path,
    marker: PathBuf,
) -> Result<Option<Recorded>, InstallError> {
    let found = marker::read_shared::<T>(&marker).await?;
    Ok(found.map(|found| Recorded {
        name,
        base: base.to_owned(),
        marker,
        files: found.record.into_files(),
        newer: found.newer,
    }))
}

/// The files the marker at `marker` lists.
pub(crate) async fn listed<T: Listing>(
    marker: &Path,
) -> Result<Option<Shared<Vec<InstalledFile>>>, Newer> {
    let found = marker::read_shared::<T>(marker).await?;
    Ok(found.map(|found| found.map(T::into_files)))
}

/// Completes the install of a part whose files are all on disk: stores its metadata, then writes the record that makes it installed.
pub(crate) async fn finish(
    name: &str,
    place: &Place,
    metadata: &[u8],
    record: &FilesRecord,
) -> Result<(), InstallError> {
    write_in_place(&place.metadata(), metadata)
        .await
        .map_err(InstallError::Disk)?;
    marker::write(&place.marker, record)
        .await
        .map_err(InstallError::Disk)?;
    log::info!("installed {name}");
    Ok(())
}

#[cfg(test)]
mod tests {
    use launcher_testing::Scratch;

    use super::*;

    const NAME: &str = "a part";
    const METADATA: &[u8] = br#"{"id":"1.21.1"}"#;

    #[derive(Debug, PartialEq, Deserialize)]
    struct Metadata {
        id: String,
    }

    fn parse(stored: &[u8]) -> serde_json::Result<Metadata> {
        serde_json::from_slice(stored)
    }

    async fn install(shared: &Path) -> Place {
        let place = Place::of(shared, "minecraft", "1.21.1").unwrap();
        std::fs::create_dir_all(shared.join("libraries")).unwrap();
        std::fs::write(shared.join("libraries/a.jar"), b"library").unwrap();
        let record = FilesRecord {
            files: vec![
                InstalledFile {
                    path: "libraries/a.jar".into(),
                    size: 7,
                    sha1: Sha1::of(b"library"),
                },
                place.metadata_file(METADATA),
            ],
        };
        finish(NAME, &place, METADATA, &record).await.unwrap();
        place
    }

    fn mark_as_newer(place: &Place) {
        let record = std::fs::read_to_string(&place.marker).unwrap();
        let newer = record.replacen(r#""format":1"#, r#""format":2"#, 1);
        assert_ne!(newer, record);
        std::fs::write(&place.marker, newer).unwrap();
    }

    #[test]
    fn part_lies_in_a_folder_with_its_record_next_to_it() {
        let shared = Path::new("shared");

        let place = Place::of(shared, "neoforge", "21.1.249").unwrap();

        assert_eq!(place.name, "neoforge/21.1.249");
        assert_eq!(place.folder, shared.join("neoforge").join("21.1.249"));
        assert_eq!(place.marker, shared.join("neoforge").join("21.1.249.json"));
        assert_eq!(place.metadata(), place.folder.join("version.json"));
        let listed = place.metadata_file(METADATA);
        assert_eq!(listed.path, "neoforge/21.1.249/version.json");
        assert_eq!(listed.size, METADATA.len() as u64);
        assert_eq!(listed.sha1, Sha1::of(METADATA));
        for id in ["", "..", "../21.1.249", "a/b", "21.1.249/"] {
            assert!(
                matches!(
                    Place::of(shared, "neoforge", id),
                    Err(InstallError::UnsafePath)
                ),
                "{id}"
            );
        }
    }

    #[tokio::test]
    async fn finished_part_is_installed_recorded_and_listed() {
        let shared = Scratch::new("part-finished");
        let unfinished = Place::of(&shared, "minecraft", "1.21.1").unwrap();
        let none = installed_metadata(NAME, &shared, &unfinished, parse).await;
        assert_eq!(none.unwrap(), None);

        let place = install(&shared).await;

        let metadata = installed_metadata(NAME, &shared, &place, parse).await;
        assert_eq!(metadata.unwrap().unwrap().id, "1.21.1");
        assert_eq!(std::fs::read(place.metadata()).unwrap(), METADATA);
        let recorded = recorded::<FilesRecord>(NAME.into(), &shared, place.marker.clone())
            .await
            .unwrap()
            .unwrap();
        assert_eq!(recorded.name, NAME);
        assert_eq!(recorded.base, *shared);
        assert_eq!(recorded.marker, place.marker);
        assert!(!recorded.newer);
        let paths = |files: &[InstalledFile]| -> Vec<String> {
            files.iter().map(|file| file.path.clone()).collect()
        };
        let expected = ["libraries/a.jar", "minecraft/1.21.1/version.json"];
        assert_eq!(paths(&recorded.files), expected);
        let listed = listed::<FilesRecord>(&place.marker).await.unwrap().unwrap();
        assert_eq!(paths(&listed.record), expected);
        assert!(!listed.newer);
    }

    #[tokio::test]
    async fn part_that_lost_a_file_is_not_installed_and_keeps_its_marker() {
        let shared = Scratch::new("part-lost-file");
        let place = install(&shared).await;
        std::fs::write(shared.join("libraries/a.jar"), b"shorter").unwrap();
        assert!(installed_metadata(NAME, &shared, &place, parse)
            .await
            .unwrap()
            .is_some());

        std::fs::remove_file(shared.join("libraries/a.jar")).unwrap();
        let lost = installed_metadata(NAME, &shared, &place, parse).await;
        assert_eq!(lost.unwrap(), None);
        assert!(place.marker.is_file());

        std::fs::write(shared.join("libraries/a.jar"), b"library").unwrap();
        let back = installed_metadata(NAME, &shared, &place, parse).await;
        assert!(back.unwrap().is_some(), "a file that is back counts again");

        mark_as_newer(&place);
        std::fs::remove_file(shared.join("libraries/a.jar")).unwrap();
        let refused = installed_metadata(NAME, &shared, &place, parse).await;
        assert!(matches!(refused, Err(InstallError::NewerLauncher)));
        assert!(place.marker.is_file());
    }

    #[tokio::test]
    async fn part_without_readable_metadata_is_not_installed_and_keeps_its_marker() {
        let shared = Scratch::new("part-metadata");
        let place = install(&shared).await;
        let broken = br#"{"id":[1,21,1]}"#;
        assert_eq!(broken.len(), METADATA.len());

        std::fs::write(place.metadata(), broken).unwrap();
        let unreadable = installed_metadata(NAME, &shared, &place, parse).await;
        assert_eq!(unreadable.unwrap(), None);
        assert!(place.marker.is_file());

        mark_as_newer(&place);
        let refused = installed_metadata(NAME, &shared, &place, parse).await;
        assert!(matches!(refused, Err(InstallError::NewerLauncher)));
    }
}
