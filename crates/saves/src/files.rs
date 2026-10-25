use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Write},
    path::{Component, Path, PathBuf},
};

use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

use crate::level;

/// The file the game holds while it has the world open. Never copied: a copy would claim to be open.
pub(crate) const SESSION_LOCK: &str = "session.lock";
pub(crate) const LEVEL_DAT: &str = "level.dat";
const LEVEL_DAT_OLD: &str = "level.dat_old";
const MAX_LEVEL_IN_ZIP: u64 = 64 * 1024 * 1024;

/// Whether a name from the window is one plain folder or file name, never a path that leaves its folder.
pub(crate) fn is_plain_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 255
        && !name.starts_with('.')
        && !name.chars().any(|c| matches!(c, '/' | '\\' | ':' | '\0'))
        && matches!(
            Path::new(name).components().collect::<Vec<_>>().as_slice(),
            [Component::Normal(_)]
        )
}

/// Every byte under the folder, links not followed.
pub(crate) fn size_of(folder: &Path) -> u64 {
    let Ok(entries) = fs::read_dir(folder) else {
        return 0;
    };
    entries
        .flatten()
        .map(|entry| match entry.file_type() {
            Ok(kind) if kind.is_dir() => size_of(&entry.path()),
            Ok(kind) if kind.is_file() => entry.metadata().map_or(0, |metadata| metadata.len()),
            _ => 0,
        })
        .sum()
}

/// A name in `parent` that nothing has yet: `name`, else `name (1)`, `name (2)` and on, as the game names a second world.
pub(crate) fn free_name(parent: &Path, name: &str, extension: &str) -> String {
    let taken = |candidate: &str| parent.join(format!("{candidate}{extension}")).exists();
    if !taken(name) {
        return name.to_owned();
    }
    (1..)
        .map(|count| format!("{name} ({count})"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| name.to_owned())
}

/// Copies a world into a folder that does not exist yet, leaving out the session lock.
pub(crate) fn copy_world(from: &Path, to: &Path) -> io::Result<()> {
    fs::create_dir(to)?;
    for entry in fs::read_dir(from)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let target = to.join(entry.file_name());
        if kind.is_dir() {
            copy_world(&entry.path(), &target)?;
        } else if kind.is_file() && entry.file_name() != SESSION_LOCK {
            fs::copy(entry.path(), target)?;
        }
    }
    Ok(())
}

/// Zips a world as the game's own backup does: every file under `<folder>/`, the session lock left out. Written next to `to` first, so a cut off backup never looks finished.
pub(crate) fn zip_world(world: &Path, folder: &str, to: &Path) -> io::Result<()> {
    let part = to.with_extension("zip.part");
    let written = (|| {
        let mut zip = ZipWriter::new(BufWriter::new(File::create(&part)?));
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            .compression_level(Some(1))
            .large_file(true);
        add_files(&mut zip, world, folder, options)?;
        zip.finish().map_err(io::Error::other)?.flush()
    })();
    match written {
        Ok(()) => fs::rename(&part, to),
        Err(error) => {
            let _ = fs::remove_file(&part);
            Err(error)
        }
    }
}

fn add_files(
    zip: &mut ZipWriter<BufWriter<File>>,
    folder: &Path,
    prefix: &str,
    options: SimpleFileOptions,
) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let inside = format!("{prefix}/{name}");
        if kind.is_dir() {
            add_files(zip, &entry.path(), &inside, options)?;
        } else if kind.is_file() && name != SESSION_LOCK {
            zip.start_file(inside, options).map_err(io::Error::other)?;
            io::copy(&mut BufReader::new(File::open(entry.path())?), zip)?;
        }
    }
    Ok(())
}

/// Where the world sits inside a backup: under one folder, as the game zips it, or at the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Layout {
    pub(crate) folder: Option<String>,
    pub(crate) level: level::Level,
}

/// Reads where the world is in the zip and its `level.dat`. `None` when the zip holds no world.
pub(crate) fn backup_layout(zip: &Path) -> io::Result<Option<Layout>> {
    let mut archive = ZipArchive::new(BufReader::new(File::open(zip)?)).map_err(bad)?;
    let names: Vec<String> = archive.file_names().map(str::to_owned).collect();
    let folder = if names.iter().any(|name| name == LEVEL_DAT) {
        None
    } else {
        let mut tops = names
            .iter()
            .filter_map(|name| name.split_once('/').map(|(top, _)| top));
        let Some(first) = tops.next() else {
            return Ok(None);
        };
        if !tops.all(|top| top == first)
            || !is_plain_name(first)
            || !names
                .iter()
                .any(|name| *name == format!("{first}/{LEVEL_DAT}"))
        {
            return Ok(None);
        }
        Some(first.to_owned())
    };
    let inside = match &folder {
        Some(folder) => format!("{folder}/{LEVEL_DAT}"),
        None => LEVEL_DAT.to_owned(),
    };
    let mut packed = Vec::new();
    archive
        .by_name(&inside)
        .map_err(bad)?
        .take(MAX_LEVEL_IN_ZIP)
        .read_to_end(&mut packed)?;
    let level = level::unpack(&packed)
        .ok()
        .and_then(|bytes| level::read(&bytes).ok())
        .unwrap_or_default();
    Ok(Some(Layout { folder, level }))
}

/// Unpacks the world of a backup into a folder that does not exist yet. Every entry has to stay inside it.
pub(crate) fn unzip_world(zip: &Path, folder: Option<&str>, to: &Path) -> io::Result<()> {
    let mut archive = ZipArchive::new(BufReader::new(File::open(zip)?)).map_err(bad)?;
    fs::create_dir(to)?;
    for index in 0..archive.len() {
        let mut entry = archive.by_index(index).map_err(bad)?;
        let Some(path) = entry.enclosed_name() else {
            return Err(bad("an entry leaves the world"));
        };
        let relative = match folder {
            Some(folder) => match path.strip_prefix(folder) {
                Ok(rest) => rest.to_path_buf(),
                Err(_) => continue,
            },
            None => path,
        };
        if relative.as_os_str().is_empty() || relative.ends_with(SESSION_LOCK) {
            continue;
        }
        let target = to.join(&relative);
        if entry.is_dir() {
            fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        io::copy(&mut entry, &mut BufWriter::new(File::create(&target)?))?;
    }
    Ok(())
}

/// Writes the world's `level.dat` with another name, keeping the one before as `level.dat_old` as the game does.
pub(crate) fn rename_level(world: &Path, name: &str) -> io::Result<()> {
    let path = world.join(LEVEL_DAT);
    let packed = fs::read(&path)?;
    let bytes = level::unpack(&packed)?;
    let renamed = level::renamed(&bytes, name).map_err(io::Error::other)?;
    let next = world.join("level.dat.launcher");
    fs::write(&next, level::pack(&renamed)?)?;
    fs::copy(&path, world.join(LEVEL_DAT_OLD))?;
    fs::rename(&next, &path)
}

/// A temporary folder next to `target` for a world that is not whole yet.
pub(crate) fn staging_next_to(target: &Path) -> PathBuf {
    hidden_next_to(target, "restoring")
}

/// A folder next to `target` that no list shows, as `.<name>.<purpose>`.
pub(crate) fn hidden_next_to(target: &Path, purpose: &str) -> PathBuf {
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    target.with_file_name(format!(".{name}.{purpose}"))
}

fn bad(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_plain_name_is_taken_from_the_window() {
        for good in ["New World", "New World (1)", "Café", "a.b"] {
            assert!(is_plain_name(good), "{good}");
        }
        for bad in [
            "", ".", "..", "../x", "a/b", "a\\b", "C:x", "C:\\x", ".hidden", "/abs",
        ] {
            assert!(!is_plain_name(bad), "{bad}");
        }
    }
}
