use std::{io, path::Path};

use launcher_api::ProjectSource;

use crate::{
    cfpack::{self, PackManifest},
    error::InstallError,
    instance::Origin,
    loader::GameVersion,
    mrpack::{self, PackIndex},
    pack,
};

/// The pack file an instance installs from, read.
pub(crate) enum KeptPack {
    Modrinth(PackIndex),
    Curseforge(PackManifest),
}

impl KeptPack {
    /// Reads the pack file at `path` in whichever format it is, told apart by the entry it has: a Modrinth pack by its index, a CurseForge zip by its manifest. `NotAPack` for a file in neither format, or that is no zip at all.
    pub(crate) async fn read(path: &Path) -> Result<Self, InstallError> {
        let formats = [mrpack::INDEX_ENTRY, pack::MANIFEST_ENTRY];
        let (entry, contents) = pack::open_pack(path, &formats).await?;
        match entry {
            mrpack::INDEX_ENTRY => PackIndex::parse(&contents).map(Self::Modrinth),
            _ => PackManifest::parse(contents).map(Self::Curseforge),
        }
    }

    /// Reads the pack file the instance with `origin` keeps, in the format of its origin. `None` for an instance that installs from no pack file; `PackFileGone` when the file is gone.
    pub(crate) async fn read_kept(
        origin: &Origin,
        instance: &Path,
    ) -> Result<Option<Self>, InstallError> {
        let read = match origin {
            Origin::Modrinth { .. } => mrpack::read_index(&instance.join(mrpack::PACK_FILE))
                .await
                .map(Self::Modrinth),
            Origin::Curseforge { .. } => cfpack::read_manifest(&instance.join(cfpack::PACK_ZIP))
                .await
                .map(Self::Curseforge),
            Origin::Createrington { .. } | Origin::Custom { .. } => return Ok(None),
        };
        match read {
            Err(InstallError::Disk(error)) if error.kind() == io::ErrorKind::NotFound => {
                Err(InstallError::PackFileGone)
            }
            read => read.map(Some),
        }
    }

    /// The site whose format the file is in.
    pub(crate) fn site(&self) -> ProjectSource {
        match self {
            Self::Modrinth(_) => ProjectSource::Modrinth,
            Self::Curseforge(_) => ProjectSource::Curseforge,
        }
    }

    /// What the pack file is called in the instance.
    pub(crate) fn file_name(&self) -> &'static str {
        match self {
            Self::Modrinth(_) => mrpack::PACK_FILE,
            Self::Curseforge(_) => cfpack::PACK_ZIP,
        }
    }

    pub(crate) fn name(&self) -> &str {
        match self {
            Self::Modrinth(index) => &index.name,
            Self::Curseforge(manifest) => manifest.name(),
        }
    }

    pub(crate) fn version(&self) -> &str {
        match self {
            Self::Modrinth(index) => &index.version,
            Self::Curseforge(manifest) => manifest.version(),
        }
    }

    pub(crate) fn game(&self) -> &GameVersion {
        match self {
            Self::Modrinth(index) => &index.game,
            Self::Curseforge(manifest) => &manifest.game,
        }
    }

    /// How many files the pack brings for the game on this computer.
    pub(crate) fn file_count(&self) -> usize {
        match self {
            Self::Modrinth(index) => index.file_count(),
            Self::Curseforge(manifest) => manifest.file_ids().len(),
        }
    }

    /// What the Downloads page calls the pack file of the release.
    pub(crate) fn download_name(&self) -> String {
        match self {
            Self::Modrinth(index) => mrpack::download_name(index),
            Self::Curseforge(manifest) => cfpack::download_name(manifest),
        }
    }
}

/// The pack file an instance with `origin` keeps, by name. `None` for an instance that installs from no pack file.
pub(crate) fn kept_pack_file(origin: &Origin) -> Option<&'static str> {
    match origin {
        Origin::Modrinth { .. } => Some(mrpack::PACK_FILE),
        Origin::Curseforge { .. } => Some(cfpack::PACK_ZIP),
        Origin::Createrington { .. } | Origin::Custom { .. } => None,
    }
}

#[cfg(test)]
mod tests {
    use launcher_testing::Scratch;

    use super::*;
    use crate::{
        mrpack::tests::{dependencies, index_json, pack_file},
        pack::tests::{manifest_of, zip_of, LOADER, MODS},
        testing::archive_of,
    };

    fn modrinth() -> Origin {
        Origin::Modrinth {
            project_id: None,
            version_id: None,
        }
    }

    fn curseforge() -> Origin {
        Origin::Curseforge {
            project_id: None,
            file_id: None,
        }
    }

    #[tokio::test]
    async fn pack_file_is_read_in_the_format_its_entry_names() {
        let folder = Scratch::new("kept-formats");
        let index = index_json("1.0.0", dependencies("1.21.1", None), vec![]);
        let mrpack = folder.join("a.mrpack");
        std::fs::write(&mrpack, pack_file(&index, &[])).unwrap();
        let zip = folder.join("a.zip");
        std::fs::write(&zip, zip_of(&manifest_of("1.21.1", LOADER, &MODS), &[])).unwrap();
        let manifest = serde_json::to_vec(&manifest_of("1.21.1", LOADER, &MODS)).unwrap();
        let both = folder.join("both.zip");
        std::fs::write(
            &both,
            pack_file(&index, &[(pack::MANIFEST_ENTRY, &manifest)]),
        )
        .unwrap();
        let neither = folder.join("neither.zip");
        std::fs::write(&neither, archive_of(&[("readme.txt", b"hi")])).unwrap();

        let read = KeptPack::read(&mrpack).await.unwrap();
        assert_eq!(read.site(), ProjectSource::Modrinth);
        assert_eq!(read.file_name(), mrpack::PACK_FILE);
        assert_eq!(read.version(), "1.0.0");
        let read = KeptPack::read(&zip).await.unwrap();
        assert_eq!(read.site(), ProjectSource::Curseforge);
        assert_eq!(read.file_name(), cfpack::PACK_ZIP);
        assert_eq!(read.file_count(), MODS.len());
        let read = KeptPack::read(&both).await.unwrap();
        assert_eq!(read.site(), ProjectSource::Modrinth, "the index wins");
        assert!(matches!(
            KeptPack::read(&neither).await,
            Err(InstallError::NotAPack)
        ));
    }

    #[tokio::test]
    async fn kept_pack_file_is_read_in_the_format_of_the_origin_and_one_that_is_gone_is_told() {
        let instance = Scratch::new("kept-gone");
        for origin in [modrinth(), curseforge()] {
            assert!(matches!(
                KeptPack::read_kept(&origin, &instance).await,
                Err(InstallError::PackFileGone)
            ));
        }
        let custom = Origin::Custom {
            minecraft_version: "1.21.1".into(),
            loader: None,
        };
        assert!(KeptPack::read_kept(&custom, &instance)
            .await
            .unwrap()
            .is_none());

        let zip = zip_of(&manifest_of("1.21.1", LOADER, &MODS), &[]);
        std::fs::write(instance.join(mrpack::PACK_FILE), &zip).unwrap();
        std::fs::write(instance.join(cfpack::PACK_ZIP), &zip).unwrap();
        assert!(matches!(
            KeptPack::read_kept(&modrinth(), &instance).await,
            Err(InstallError::NotAPack)
        ));
        let kept = KeptPack::read_kept(&curseforge(), &instance).await.unwrap();
        assert_eq!(
            kept.map(|kept| kept.version().to_owned()).as_deref(),
            Some("1.3.3")
        );
    }
}
