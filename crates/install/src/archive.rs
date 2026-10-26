use std::{
    fs::File,
    io::{self, BufWriter, Read, Write},
    path::{Path, PathBuf},
};

use sha1::Digest;
use zip::{result::ZipError, ZipArchive};

use crate::{abandon, error::InstallError, hash::Sha1};

const MAX_ENTRY_BYTES: u64 = 64 * 1024 * 1024;
const COPY_BUFFER: usize = 64 * 1024;
const MANIFEST_ENTRY: &str = "META-INF/MANIFEST.MF";
const MAIN_CLASS: &str = "Main-Class:";

/// One file to take out of an archive.
#[derive(Debug)]
pub(crate) struct Extract {
    pub entry: String,
    pub target: PathBuf,
    /// What the entry held when it was measured, when it was: one that holds anything else now is refused as damaged, and no more than its size is ever written.
    pub measured: Option<Measured>,
}

/// What an entry holds, learned by streaming it through the hash without keeping it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Measured {
    pub size: u64,
    pub sha1: Sha1,
}

/// The name of every file of a zip or jar file. Folders are left out, and a name that cannot be decoded fails the listing, since no entry could be taken out by it.
pub(crate) async fn entries(archive: &Path) -> Result<Vec<String>, InstallError> {
    let archive = archive.to_owned();
    blocking(move || {
        let mut archive = open(&archive)?;
        let mut entries = Vec::new();
        for index in 0..archive.len() {
            let file = archive.by_index(index).map_err(InstallError::Archive)?;
            if !file.is_dir() {
                entries.push(file.name().map_err(InstallError::Archive)?.into_owned());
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

/// The size and SHA-1 of the named entries, in the order they were asked for, streamed so that none of them is held. Together they may hold `budget` bytes, counted as they decompress whatever their headers claim: the entry that takes them past it fails the call with `over` of its name.
pub(crate) async fn measure(
    archive: &Path,
    entries: &[&str],
    budget: u64,
    over: impl Fn(String) -> InstallError + Send + 'static,
) -> Result<Vec<Measured>, InstallError> {
    let archive = archive.to_owned();
    let entries: Vec<String> = entries.iter().map(|entry| (*entry).to_owned()).collect();
    let (_waiting, abandoned) = abandon::waiting();
    blocking(move || {
        let mut archive = open(&archive)?;
        let mut left = budget;
        let mut measured = Vec::with_capacity(entries.len());
        for entry in &entries {
            if abandoned.is_set() {
                break;
            }
            let mut hasher = sha1::Sha1::new();
            let size = match copy_entry(&mut archive, entry, left, &mut hasher)? {
                Some(size) => size,
                None => return Err(over(entry.clone())),
            };
            left -= size;
            measured.push(Measured {
                size,
                sha1: Sha1::from(hasher),
            });
        }
        Ok(measured)
    })
    .await
}

/// Writes entries of a zip or jar file to disk, each streamed to its target, and tells `advanced` the bytes as they are written. An extract that is dropped stops after the file it is at.
pub(crate) async fn extract(
    archive: &Path,
    files: Vec<Extract>,
    mut advanced: impl FnMut(u64) + Send + 'static,
) -> Result<(), InstallError> {
    let archive = archive.to_owned();
    let (_waiting, abandoned) = abandon::waiting();
    blocking(move || {
        let mut archive = open(&archive)?;
        for file in &files {
            if abandoned.is_set() {
                break;
            }
            if let Some(folder) = file.target.parent() {
                std::fs::create_dir_all(folder).map_err(InstallError::Disk)?;
            }
            let written = write_entry(&mut archive, file, &mut advanced);
            if written.is_err() {
                let _ = std::fs::remove_file(&file.target);
            }
            written?;
        }
        Ok(())
    })
    .await
}

fn write_entry(
    archive: &mut ZipArchive<File>,
    file: &Extract,
    advanced: &mut dyn FnMut(u64),
) -> Result<(), InstallError> {
    let target = File::create(&file.target).map_err(InstallError::Disk)?;
    let mut target = Tracked {
        inner: BufWriter::new(target),
        hasher: sha1::Sha1::new(),
        advanced,
    };
    let limit = file
        .measured
        .map_or(MAX_ENTRY_BYTES, |measured| measured.size);
    let written = match copy_entry(archive, &file.entry, limit, &mut target)? {
        Some(written) => written,
        None if file.measured.is_some() => return Err(changed(&file.entry)),
        None => return Err(InstallError::Oversized),
    };
    target.inner.flush().map_err(InstallError::Disk)?;
    let held = Measured {
        size: written,
        sha1: Sha1::from(target.hasher),
    };
    match file.measured {
        Some(measured) if measured != held => Err(changed(&file.entry)),
        _ => Ok(()),
    }
}

/// A writer that hashes what it passes on and tells how much that was.
struct Tracked<'a, W> {
    inner: W,
    hasher: sha1::Sha1,
    advanced: &'a mut dyn FnMut(u64),
}

impl<W: Write> Write for Tracked<'_, W> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let written = self.inner.write(buf)?;
        self.hasher.update(&buf[..written]);
        (self.advanced)(written as u64);
        Ok(written)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.inner.flush()
    }
}

fn changed(entry: &str) -> InstallError {
    log::error!("{entry} of a pack holds something else than when the pack was read");
    InstallError::Archive(ZipError::InvalidArchive(
        "an entry holds something else than when the archive was read".into(),
    ))
}

/// Streams the entry into `into`: how many bytes it holds, or `None` once it holds more than `limit`, where the copy stops. What cannot be read is `Archive`, what cannot be written is `Disk`.
fn copy_entry(
    archive: &mut ZipArchive<File>,
    entry: &str,
    limit: u64,
    into: &mut impl Write,
) -> Result<Option<u64>, InstallError> {
    let mut file = archive.by_name(entry).map_err(|error| {
        log::error!("could not read {entry} of a downloaded archive: {error}");
        InstallError::Archive(error)
    })?;
    let mut buffer = vec![0u8; COPY_BUFFER];
    let mut copied = 0u64;
    loop {
        let read = match file.read(&mut buffer) {
            Ok(0) => return Ok(Some(copied)),
            Ok(read) => read,
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            Err(error) => return Err(InstallError::Archive(ZipError::Io(error))),
        };
        copied += read as u64;
        if copied > limit {
            return Ok(None);
        }
        into.write_all(&buffer[..read])
            .map_err(InstallError::Disk)?;
    }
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
    let mut contents = Vec::new();
    match copy_entry(archive, entry, MAX_ENTRY_BYTES, &mut contents)? {
        Some(_) => Ok(contents),
        None => Err(InstallError::Oversized),
    }
}

#[cfg(test)]
mod tests {
    use std::{
        sync::{
            atomic::{AtomicU64, Ordering},
            Arc,
        },
        time::Duration,
    };

    use super::*;
    use crate::testing::{archive_of, scratch_dir};

    const EXTRACTED_ENTRIES: usize = 2000;
    const EXTRACTED_ENTRY_BYTES: usize = 16 * 1024;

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
    async fn files_are_listed_without_the_folders() {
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

        assert_eq!(entries, ["manifest.json", "overrides/config/create.toml"]);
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
        let advanced = Arc::new(AtomicU64::new(0));
        let counted = advanced.clone();

        extract(
            &path,
            vec![Extract {
                entry: "data/client.lzma".into(),
                target: target.clone(),
                measured: None,
            }],
            move |bytes| {
                counted.fetch_add(bytes, Ordering::Relaxed);
            },
        )
        .await
        .unwrap();

        assert_eq!(std::fs::read(target).unwrap(), b"patches");
        assert_eq!(advanced.load(Ordering::Relaxed), b"patches".len() as u64);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn entry_that_cannot_be_written_is_a_disk_error() {
        let dir = scratch_dir("archive-copy-full");
        let path = dir.join("pack.zip");
        std::fs::write(
            &path,
            archive_of(&[("overrides/config/create.toml", b"settings")]),
        )
        .unwrap();
        struct Full;
        impl Write for Full {
            fn write(&mut self, _: &[u8]) -> io::Result<usize> {
                Err(io::ErrorKind::StorageFull.into())
            }

            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        let mut archive = open(&path).unwrap();

        let failed = copy_entry(&mut archive, "overrides/config/create.toml", 100, &mut Full);

        assert!(matches!(
            failed,
            Err(InstallError::Disk(error)) if error.kind() == io::ErrorKind::StorageFull
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn entry_that_holds_something_else_than_measured_is_refused_and_leaves_nothing() {
        let dir = scratch_dir("archive-extract-measured");
        let path = dir.join("pack.zip");
        std::fs::write(
            &path,
            archive_of(&[
                ("overrides/config/create.toml", b"settings"),
                ("overrides/kubejs/startup.js", b"script"),
            ]),
        )
        .unwrap();
        let work = dir.join("work");
        let extract = |entry: &str, target: &str, size: u64, contents: &[u8]| Extract {
            entry: entry.into(),
            target: work.join(target),
            measured: Some(Measured {
                size,
                sha1: Sha1::of(contents),
            }),
        };
        let script = "overrides/kubejs/startup.js";

        let told = extract(
            "overrides/config/create.toml",
            "config/create.toml",
            8,
            b"settings",
        );
        super::extract(&path, vec![told], |_| {}).await.unwrap();
        let shorter = extract(script, "kubejs/startup.js", 5, b"script");
        let refused_shorter = super::extract(&path, vec![shorter], |_| {}).await;
        let longer = extract(script, "kubejs/startup.js", 7, b"script");
        let refused_longer = super::extract(&path, vec![longer], |_| {}).await;
        let other = extract(script, "kubejs/startup.js", 6, b"SCRIPT");
        let refused_other = super::extract(&path, vec![other], |_| {}).await;

        assert_eq!(
            std::fs::read(work.join("config/create.toml")).unwrap(),
            b"settings"
        );
        assert!(matches!(refused_shorter, Err(InstallError::Archive(_))));
        assert!(matches!(refused_longer, Err(InstallError::Archive(_))));
        assert!(matches!(refused_other, Err(InstallError::Archive(_))));
        assert!(!work.join("kubejs/startup.js").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn measure_hashes_the_entries_in_order_and_stops_at_the_budget() {
        let dir = scratch_dir("archive-measure");
        let path = dir.join("pack.zip");
        std::fs::write(
            &path,
            archive_of(&[
                ("overrides/config/create.toml", b"settings"),
                ("overrides/kubejs/startup.js", b"script"),
                ("overrides/options.txt", b"options"),
            ]),
        )
        .unwrap();
        let entries = [
            "overrides/kubejs/startup.js",
            "overrides/config/create.toml",
            "overrides/options.txt",
        ];
        let over = |entry: String| InstallError::OversizedPack {
            pack: "Test".into(),
            entry,
            limit: 0,
        };

        let measured = measure(&path, &entries, 6 + 8 + 7, over).await.unwrap();
        let refused = measure(&path, &entries, 6 + 8 + 6, over).await;
        let missing = measure(&path, &["overrides/gone.txt"], 100, over).await;

        assert_eq!(
            measured,
            [
                Measured {
                    size: 6,
                    sha1: Sha1::of(b"script")
                },
                Measured {
                    size: 8,
                    sha1: Sha1::of(b"settings")
                },
                Measured {
                    size: 7,
                    sha1: Sha1::of(b"options")
                },
            ]
        );
        assert!(matches!(
            refused,
            Err(InstallError::OversizedPack { entry, .. }) if entry == "overrides/options.txt"
        ));
        assert!(matches!(
            missing,
            Err(InstallError::Archive(ZipError::FileNotFound))
        ));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn extract_that_is_dropped_stops_writing() {
        let dir = scratch_dir("archive-extract-dropped");
        let path = dir.join("installer.jar");
        let contents = vec![b'x'; EXTRACTED_ENTRY_BYTES];
        let names: Vec<String> = (0..EXTRACTED_ENTRIES)
            .map(|index| format!("data/{index}.bin"))
            .collect();
        let entries: Vec<(&str, &[u8])> = names
            .iter()
            .map(|name| (name.as_str(), contents.as_slice()))
            .collect();
        std::fs::write(&path, archive_of(&entries)).unwrap();
        let work = dir.join("work");
        let files = names
            .iter()
            .map(|name| Extract {
                entry: name.clone(),
                target: work.join(name),
                measured: None,
            })
            .collect();
        let written = || {
            std::fs::read_dir(work.join("data"))
                .map(|folder| folder.count())
                .unwrap_or(0)
        };
        let started = async {
            while written() == 0 {
                tokio::time::sleep(Duration::from_millis(1)).await;
            }
        };

        tokio::select! {
            result = extract(&path, files, |_| {}) => panic!("the extract must still run: {result:?}"),
            () = started => {}
        }
        tokio::time::sleep(Duration::from_millis(300)).await;
        let stopped_at = written();
        tokio::time::sleep(Duration::from_millis(100)).await;

        assert!(stopped_at < EXTRACTED_ENTRIES);
        assert_eq!(written(), stopped_at);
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
