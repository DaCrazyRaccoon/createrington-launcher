use std::{
    fs::{self, File},
    io::{self, BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
};

use zip::{write::SimpleFileOptions, CompressionMethod, ZipArchive, ZipWriter};

pub(crate) use launcher_install::SESSION_LOCK;

use crate::level;

pub(crate) const LEVEL_DAT: &str = "level.dat";
const LEVEL_DAT_OLD: &str = "level.dat_old";
const MAX_LEVEL_BYTES: u64 = 64 * 1024 * 1024;
const MAX_WORLD_ENTRIES: usize = 200_000;
const SPARE_BYTES: u64 = 100_000_000;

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

/// Copies a world into a folder that does not exist yet, leaving out the session lock. However deep its folders go, the walk keeps them in a list of its own, never on the thread's stack.
pub(crate) fn copy_world(from: &Path, to: &Path) -> io::Result<()> {
    let mut folders = vec![(from.to_owned(), to.to_owned())];
    while let Some((from, to)) = folders.pop() {
        fs::create_dir(&to)?;
        for entry in fs::read_dir(&from)? {
            let entry = entry?;
            let kind = entry.file_type()?;
            let target = to.join(entry.file_name());
            if kind.is_dir() {
                folders.push((entry.path(), target));
            } else if kind.is_file() && entry.file_name() != SESSION_LOCK {
                fs::copy(entry.path(), target)?;
            }
        }
    }
    Ok(())
}

/// Zips a world as the game's own backup does: every file under `<folder>/`, the session lock left out. Written next to `to` first, so a cut off backup never looks finished. Its folders are walked as `copy_world` walks them, off the thread's stack.
pub(crate) fn zip_world(world: &Path, folder: &str, to: &Path) -> io::Result<()> {
    let part = to.with_extension("zip.part");
    let written = (|| {
        let mut zip = ZipWriter::new(BufWriter::new(File::create(&part)?));
        let options = SimpleFileOptions::default()
            .compression_method(CompressionMethod::Deflated)
            // Region files are compressed already: a higher level takes longer and saves little.
            .compression_level(Some(1))
            .large_file(true);
        let mut folders = vec![(world.to_owned(), folder.to_owned())];
        while let Some((folder, prefix)) = folders.pop() {
            for entry in fs::read_dir(&folder)? {
                let entry = entry?;
                let kind = entry.file_type()?;
                let name = entry.file_name().to_string_lossy().into_owned();
                let inside = format!("{prefix}/{name}");
                if kind.is_dir() {
                    folders.push((entry.path(), inside));
                } else if kind.is_file() && name != SESSION_LOCK {
                    zip.start_file(inside, options).map_err(io::Error::other)?;
                    io::copy(&mut BufReader::new(File::open(entry.path())?), &mut zip)?;
                }
            }
        }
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

/// Where the world sits inside a backup: under one folder, as the game zips it, or at the top.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Layout {
    pub(crate) folder: Option<String>,
    pub(crate) level: level::Level,
}

/// Reads where the world is in the zip and its `level.dat`. `None` when the zip holds no world.
pub(crate) fn backup_layout(zip: &Path) -> io::Result<Option<Layout>> {
    let mut archive = ZipArchive::new(BufReader::new(File::open(zip)?)).map_err(bad)?;
    let names = archive
        .file_names()
        .map(|name| name.map(|name| name.into_owned()))
        .collect::<Result<Vec<String>, _>>()
        .map_err(bad)?;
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
            || !launcher_core::files::is_plain_name(first)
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
        .take(MAX_LEVEL_BYTES)
        .read_to_end(&mut packed)?;
    let level = level::unpack(&packed)
        .ok()
        .and_then(|bytes| level::read(&bytes).ok())
        .unwrap_or_default();
    Ok(Some(Layout { folder, level }))
}

/// Unpacks the world of a backup into a folder that does not exist yet. Every entry has to stay inside it. Nothing is written when the world holds more entries than `MAX_WORLD_ENTRIES` (`InvalidData`), or when what its entries say they hold does not fit on the drive with some to spare, as `ask_free_space` tells it (`StorageFull`); a drive whose free space is not known passes. No entry writes more than it says it holds: the zip reader refuses it.
pub(crate) fn unzip_world(
    zip: &Path,
    folder: Option<&str>,
    to: &Path,
    ask_free_space: fn(&Path) -> io::Result<u64>,
) -> io::Result<()> {
    unzip_within(zip, folder, to, ask_free_space, MAX_WORLD_ENTRIES)
}

fn unzip_within(
    zip: &Path,
    folder: Option<&str>,
    to: &Path,
    ask_free_space: fn(&Path) -> io::Result<u64>,
    most_entries: usize,
) -> io::Result<()> {
    let mut archive = ZipArchive::new(BufReader::new(File::open(zip)?)).map_err(bad)?;
    let mut kept = Vec::new();
    let mut bytes = 0u64;
    for index in 0..archive.len() {
        let entry = archive.by_index_raw(index).map_err(bad)?;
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
        if kept.len() == most_entries {
            return Err(bad("the backup holds more entries than a world"));
        }
        if !entry.is_dir() {
            bytes = bytes.saturating_add(entry.size());
        }
        kept.push((index, relative, entry.is_dir()));
    }
    let needed = bytes.saturating_add(SPARE_BYTES);
    match ask_free_space(to) {
        Ok(free) if free < needed => {
            return Err(io::Error::new(
                io::ErrorKind::StorageFull,
                format!("the world needs {needed} bytes and the drive has {free} free"),
            ));
        }
        Ok(_) => {}
        Err(error) => log::warn!("the free disk space is not known: {error}"),
    }
    fs::create_dir(to)?;
    for (index, relative, is_dir) in kept {
        let target = to.join(&relative);
        if is_dir {
            fs::create_dir_all(&target)?;
            continue;
        }
        if let Some(parent) = target.parent() {
            fs::create_dir_all(parent)?;
        }
        let mut entry = archive.by_index(index).map_err(bad)?;
        io::copy(&mut entry, &mut BufWriter::new(File::create(&target)?))?;
    }
    Ok(())
}

/// The packed bytes of the world's `level.dat`, read no further than a `level.dat` can be long. `InvalidData` when it is longer.
pub(crate) fn read_level(world: &Path) -> io::Result<Vec<u8>> {
    let mut packed = Vec::new();
    File::open(world.join(LEVEL_DAT))?
        .take(MAX_LEVEL_BYTES + 1)
        .read_to_end(&mut packed)?;
    if packed.len() as u64 > MAX_LEVEL_BYTES {
        return Err(bad("level.dat is longer than a level.dat can be"));
    }
    Ok(packed)
}

/// Writes the world's `level.dat` with another name, keeping the one before as `level.dat_old` as the game does.
pub(crate) fn rename_level(world: &Path, name: &str) -> io::Result<()> {
    let path = world.join(LEVEL_DAT);
    let packed = read_level(world)?;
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

fn hidden_next_to(target: &Path, purpose: &str) -> PathBuf {
    let name = target
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    target.with_file_name(format!(".{name}.{purpose}"))
}

/// A folder next to `target` that no list of worlds shows and that nothing has yet: `.<name>.<purpose>`, else numbered as `free_name` numbers. What already has that name is left as it is.
pub(crate) fn free_hidden_next_to(target: &Path, purpose: &str) -> PathBuf {
    let hidden = hidden_next_to(target, purpose);
    let name = hidden
        .file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_default();
    match hidden.parent() {
        Some(parent) => parent.join(free_name(parent, &name, "")),
        None => hidden,
    }
}

fn bad(error: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, error)
}

#[cfg(test)]
mod tests {
    use launcher_testing::Scratch;

    use super::*;

    const REGION: &str = "region/r.0.0.mca";
    const REGION_BYTES: u64 = 4096;

    fn plenty(_: &Path) -> io::Result<u64> {
        Ok(u64::MAX)
    }

    fn region_backup(path: &Path) -> PathBuf {
        let mut zip = ZipWriter::new(File::create(path).unwrap());
        zip.start_file(REGION, SimpleFileOptions::default())
            .unwrap();
        zip.write_all(&[7; REGION_BYTES as usize]).unwrap();
        zip.finish().unwrap();
        path.to_owned()
    }

    fn entries_backup(path: &Path, counted: usize) -> PathBuf {
        let mut zip = ZipWriter::new(BufWriter::new(File::create(path).unwrap()));
        let options = SimpleFileOptions::default();
        for at in 0..counted {
            zip.add_directory(format!("World/{at}/"), options).unwrap();
        }
        zip.start_file(format!("World/{SESSION_LOCK}"), options)
            .unwrap();
        zip.start_file("Other/level.dat", options).unwrap();
        zip.finish().unwrap().flush().unwrap();
        path.to_owned()
    }

    #[test]
    fn a_backup_with_more_entries_than_a_world_writes_nothing() {
        let scratch = Scratch::new("unzip-entries");
        let to = scratch.join("restored");
        let most = entries_backup(&scratch.join("most.zip"), 3);
        let more = entries_backup(&scratch.join("more.zip"), 4);

        let counted = unzip_within(&most, Some("World"), &to, |_| Ok(0), 3).unwrap_err();
        let refused = unzip_within(&more, Some("World"), &to, plenty, 3).unwrap_err();

        assert_eq!(counted.kind(), io::ErrorKind::StorageFull, "{counted}");
        assert_eq!(refused.kind(), io::ErrorKind::InvalidData, "{refused}");
        assert!(!to.exists());
    }

    #[test]
    fn a_backup_is_unpacked_only_when_what_it_holds_fits_on_the_drive_with_room_to_spare() {
        let scratch = Scratch::new("unzip-space");
        let zip = region_backup(&scratch.join("region.zip"));
        let to = |name: &str| scratch.join(name);

        let short = unzip_world(&zip, None, &to("short"), |_| {
            Ok(REGION_BYTES + SPARE_BYTES - 1)
        })
        .unwrap_err();
        unzip_world(
            &zip,
            None,
            &to("enough"),
            |_| Ok(REGION_BYTES + SPARE_BYTES),
        )
        .unwrap();
        unzip_world(&zip, None, &to("unknown"), |_| {
            Err(io::ErrorKind::Unsupported.into())
        })
        .unwrap();

        assert_eq!(short.kind(), io::ErrorKind::StorageFull, "{short}");
        assert!(!to("short").exists());
        for unpacked in ["enough", "unknown"] {
            let region = fs::read(to(unpacked).join(REGION)).unwrap();
            assert_eq!(region.len() as u64, REGION_BYTES, "{unpacked}");
        }
    }

    #[test]
    fn an_entry_that_holds_more_than_it_says_is_not_written_past_what_it_says() {
        let scratch = Scratch::new("unzip-declared");
        let zip = region_backup(&scratch.join("region.zip"));
        let mut bytes = fs::read(&zip).unwrap();
        let central = bytes
            .windows(4)
            .position(|window| window == b"PK\x01\x02")
            .unwrap();
        bytes[central + 24..central + 28].copy_from_slice(&10u32.to_le_bytes());
        fs::write(&zip, bytes).unwrap();
        let to = scratch.join("restored");

        let refused = unzip_world(&zip, None, &to, plenty).unwrap_err();

        assert_eq!(refused.kind(), io::ErrorKind::InvalidData, "{refused}");
        let written = fs::metadata(to.join(REGION)).map_or(0, |file| file.len());
        assert!(written <= 10, "{written} bytes written");
    }

    #[test]
    fn a_world_of_deep_folders_is_copied_and_zipped_without_running_out_of_stack() {
        const DEPTH: usize = 300;
        const SMALL_STACK: usize = 256 * 1024;
        let scratch = Scratch::new("deep-world");
        let world = scratch.join("World");
        let mut deepest = world.clone();
        for _ in 0..DEPTH {
            deepest.push("d");
        }
        fs::create_dir_all(&deepest).unwrap();
        fs::write(deepest.join("deep.txt"), "deep").unwrap();
        let (copy, zip) = (scratch.join("Copy"), scratch.join("World.zip"));
        let (from, to, backup) = (world.clone(), copy.clone(), zip.clone());

        std::thread::Builder::new()
            .stack_size(SMALL_STACK)
            .spawn(move || {
                copy_world(&from, &to)?;
                zip_world(&from, "World", &backup)
            })
            .unwrap()
            .join()
            .unwrap()
            .unwrap();

        let mut copied = copy;
        for _ in 0..DEPTH {
            copied.push("d");
        }
        assert_eq!(fs::read_to_string(copied.join("deep.txt")).unwrap(), "deep");
        let mut archive = ZipArchive::new(File::open(&zip).unwrap()).unwrap();
        let mut zipped = String::new();
        archive
            .by_name(&format!("World/{}deep.txt", "d/".repeat(DEPTH)))
            .unwrap()
            .read_to_string(&mut zipped)
            .unwrap();
        assert_eq!(zipped, "deep");
    }

    #[test]
    fn a_world_is_brought_back_whatever_letters_its_names_hold() {
        for name in [
            "Мой мир",
            "Světlo",
            "Hrátky",
            "Můj svět",
            "我的世界",
            "🌍🌍",
        ] {
            let scratch = Scratch::new("letters");
            let (world, zip, back) = (
                scratch.join("world"),
                scratch.join("backup.zip"),
                scratch.join("back"),
            );
            fs::create_dir_all(world.join(name)).unwrap();
            fs::write(world.join(LEVEL_DAT), b"level").unwrap();
            fs::write(world.join(name).join(format!("{name}.dat")), name).unwrap();
            zip_world(&world, name, &zip).unwrap();

            unzip_world(&zip, Some(name), &back, plenty).unwrap();

            let held = fs::read_to_string(back.join(name).join(format!("{name}.dat")));
            assert_eq!(held.unwrap(), name);
            assert_eq!(fs::read(back.join(LEVEL_DAT)).unwrap(), b"level");
        }
    }

    #[test]
    fn a_level_dat_is_read_no_further_than_one_can_be_long() {
        let scratch = Scratch::new("level-length");
        let world = |name: &str, length: u64| {
            let world = scratch.join(name);
            fs::create_dir_all(&world).unwrap();
            File::create(world.join(LEVEL_DAT))
                .unwrap()
                .set_len(length)
                .unwrap();
            world
        };

        let longest = read_level(&world("longest", MAX_LEVEL_BYTES)).unwrap();
        let longer = read_level(&world("longer", MAX_LEVEL_BYTES + 1)).unwrap_err();

        assert_eq!(longest.len() as u64, MAX_LEVEL_BYTES);
        assert_eq!(longer.kind(), io::ErrorKind::InvalidData, "{longer}");
        assert!(read_level(&scratch.join("missing")).is_err());
    }
}
