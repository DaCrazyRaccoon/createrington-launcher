use std::path::Path;

use launcher_api::ProjectSource;

use crate::{
    archive,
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
        match tokio::fs::metadata(path).await {
            Ok(found) if found.is_file() => {}
            Ok(_) => return Err(InstallError::NotAPack),
            Err(error) => return Err(InstallError::Disk(error)),
        }
        let entries = match archive::entries(path).await {
            Ok(entries) => entries,
            Err(InstallError::Archive(error)) => {
                log::warn!("{} is not a zip file: {error}", path.display());
                return Err(InstallError::NotAPack);
            }
            Err(error) => return Err(error),
        };
        if entries.iter().any(|entry| entry == mrpack::INDEX_ENTRY) {
            mrpack::read_index(path).await.map(Self::Modrinth)
        } else if entries.iter().any(|entry| entry == pack::MANIFEST_ENTRY) {
            cfpack::read_manifest(path).await.map(Self::Curseforge)
        } else {
            log::warn!(
                "{} has neither {} nor {}",
                path.display(),
                mrpack::INDEX_ENTRY,
                pack::MANIFEST_ENTRY
            );
            Err(InstallError::NotAPack)
        }
    }

    /// Reads the pack file the instance with `origin` keeps. `None` for an instance that installs from no pack file; `PackFileGone` when the file is gone.
    pub(crate) async fn read_kept(
        origin: &Origin,
        instance: &Path,
    ) -> Result<Option<Self>, InstallError> {
        match origin {
            Origin::Modrinth { .. } => mrpack::read_kept_index(instance)
                .await
                .map(|index| Some(Self::Modrinth(index))),
            Origin::Curseforge { .. } => cfpack::read_kept_manifest(instance)
                .await
                .map(|manifest| Some(Self::Curseforge(manifest))),
            Origin::Createrington { .. } | Origin::Custom { .. } => Ok(None),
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
