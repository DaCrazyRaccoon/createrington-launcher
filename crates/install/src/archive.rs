use std::{
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

use zip::{result::ZipError, ZipArchive};

use crate::error::InstallError;

const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
const MANIFEST_ENTRY: &str = "META-INF/MANIFEST.MF";
const MAIN_CLASS: &str = "Main-Class:";

/// One file to take out of an archive.
#[derive(Debug)]
pub(crate) struct Extract {
    pub entry: String,
    pub target: PathBuf,
}

/// A file inside an archive.
pub(crate) struct Entry {
    pub name: String,
    /// The size of the file once unpacked.
    pub size: u64,
}

/// Every file of a zip or jar file. Folders are left out.
pub(crate) async fn entries(archive: &Path) -> Result<Vec<Entry>, InstallError> {
    let archive = archive.to_owned();
    blocking(move || {
        let mut archive = open(&archive)?;
        let mut entries = Vec::new();
        for index in 0..archive.len() {
            let file = archive.by_index(index).map_err(InstallError::Archive)?;
            if !file.is_dir() {
                entries.push(Entry {
                    name: file.name().to_owned(),
                    size: file.size(),
                });
            }
        }
        Ok(entries)
    })
    .await
}

/// The contents of the named entries of a zip or jar file, in the order they were asked for.
pub(crate) async fn read(archive: &Path, entries: &[&str]) -> Result<Vec<Vec<u8>>, InstallError> {
    let archive = archive.to_owned();
    let entries: Vec<String> = entries.iter().map(|entry| (*entry).to_owned()).collect();
    blocking(move || {
        let mut archive = open(&archive)?;
        entries
            .iter()
            .map(|entry| read_entry(&mut archive, entry))
            .collect()
    })
    .await
}

/// Writes entries of a zip or jar file to disk.
pub(crate) async fn extract(archive: &Path, files: Vec<Extract>) -> Result<(), InstallError> {
    let archive = archive.to_owned();
    blocking(move || {
        let mut archive = open(&archive)?;
        for file in &files {
            let contents = read_entry(&mut archive, &file.entry)?;
            if let Some(folder) = file.target.parent() {
                std::fs::create_dir_all(folder).map_err(InstallError::Disk)?;
            }
            std::fs::write(&file.target, contents).map_err(InstallError::Disk)?;
        }
        Ok(())
    })
    .await
}

/// The class a jar file names as its program, from its manifest.
pub(crate) async fn main_class(jar: &Path) -> Result<String, InstallError> {
    let manifest = read(jar, &[MANIFEST_ENTRY]).await?.remove(0);
    let manifest = String::from_utf8_lossy(&manifest).replace("\r\n", "\n");
    manifest
        .replace("\n ", "")
        .lines()
        .find_map(|line| line.strip_prefix(MAIN_CLASS))
        .map(|class| class.trim().to_owned())
        .filter(|class| !class.is_empty())
        .ok_or(InstallError::Archive(ZipError::InvalidArchive(
            "the jar file names no main class".into(),
        )))
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, InstallError> + Send + 'static,
) -> Result<T, InstallError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| InstallError::Disk(io::Error::other(error)))?
}

fn open(archive: &Path) -> Result<ZipArchive<File>, InstallError> {
    let file = File::open(archive).map_err(InstallError::Disk)?;
    ZipArchive::new(file).map_err(InstallError::Archive)
}

fn read_entry(archive: &mut ZipArchive<File>, entry: &str) -> Result<Vec<u8>, InstallError> {
    let file = archive.by_name(entry).map_err(|error| {
        log::error!("could not read {entry} of a downloaded archive: {error}");
        InstallError::Archive(error)
    })?;
    let mut contents = Vec::new();
    file.take(MAX_ENTRY_BYTES + 1)
        .read_to_end(&mut contents)
        .map_err(|error| InstallError::Archive(ZipError::Io(error)))?;
    if contents.len() as u64 > MAX_ENTRY_BYTES {
        return Err(InstallError::Oversized);
    }
    Ok(contents)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{archive_of, scratch_dir};

    #[tokio::test]
    async fn entries_are_read_in_the_order_asked() {
        let dir = scratch_dir("archive-read");
        let path = dir.join("installer.jar");
        std::fs::write(
            &path,
            archive_of(&[
                ("version.json", b"version"),
                ("data/client.lzma", b"patches"),
            ]),
        )
        .unwrap();

        let read = read(&path, &["data/client.lzma", "version.json"])
            .await
            .unwrap();

        assert_eq!(read, [b"patches".to_vec(), b"version".to_vec()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn files_are_listed_with_their_sizes() {
        let dir = scratch_dir("archive-entries");
        let path = dir.join("pack.zip");
        std::fs::write(
            &path,
            archive_of(&[
                ("manifest.json", b"{}"),
                ("overrides/", b""),
                ("overrides/config/create.toml", b"settings"),
            ]),
        )
        .unwrap();

        let entries = entries(&path).await.unwrap();

        let listed: Vec<_> = entries
            .iter()
            .map(|entry| (entry.name.as_str(), entry.size))
            .collect();
        assert_eq!(
            listed,
            [("manifest.json", 2), ("overrides/config/create.toml", 8)]
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn missing_entry_and_broken_archive_are_reported() {
        let dir = scratch_dir("archive-broken");
        let path = dir.join("installer.jar");
        std::fs::write(&path, archive_of(&[("version.json", b"version")])).unwrap();
        let broken = dir.join("broken.jar");
        std::fs::write(&broken, b"not a zip file").unwrap();

        assert!(matches!(
            read(&path, &["install_profile.json"]).await,
            Err(InstallError::Archive(ZipError::FileNotFound))
        ));
        assert!(matches!(
            read(&broken, &["version.json"]).await,
            Err(InstallError::Archive(_))
        ));
        assert!(matches!(
            read(&dir.join("missing.jar"), &["version.json"]).await,
            Err(InstallError::Disk(_))
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn entries_are_written_where_they_are_asked_to_go() {
        let dir = scratch_dir("archive-extract");
        let path = dir.join("installer.jar");
        std::fs::write(&path, archive_of(&[("data/client.lzma", b"patches")])).unwrap();
        let target = dir.join("work").join("data").join("client.lzma");

        extract(
            &path,
            vec![Extract {
                entry: "data/client.lzma".into(),
                target: target.clone(),
            }],
        )
        .await
        .unwrap();

        assert_eq!(std::fs::read(target).unwrap(), b"patches");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn main_class_is_read_from_the_manifest_even_when_it_wraps() {
        let dir = scratch_dir("archive-manifest");
        let plain = dir.join("plain.jar");
        let manifest =
            b"Manifest-Version: 1.0\r\nMain-Class: net.neoforged.binarypatcher.ConsoleTool\r\n\r\n";
        std::fs::write(&plain, archive_of(&[(MANIFEST_ENTRY, manifest)])).unwrap();
        let wrapped = dir.join("wrapped.jar");
        let manifest =
            b"Manifest-Version: 1.0\nMain-Class: net.neoforged.installertools.Cons\n oleTool\nMulti-Release: true\n";
        std::fs::write(&wrapped, archive_of(&[(MANIFEST_ENTRY, manifest)])).unwrap();
        let library = dir.join("library.jar");
        std::fs::write(
            &library,
            archive_of(&[(MANIFEST_ENTRY, b"Manifest-Version: 1.0\n")]),
        )
        .unwrap();

        assert_eq!(
            main_class(&plain).await.unwrap(),
            "net.neoforged.binarypatcher.ConsoleTool"
        );
        assert_eq!(
            main_class(&wrapped).await.unwrap(),
            "net.neoforged.installertools.ConsoleTool"
        );
        assert!(matches!(
            main_class(&library).await,
            Err(InstallError::Archive(_))
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
