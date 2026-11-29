use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{de::DeserializeOwned, Serialize};
use serde_json::Value;

use crate::{
    files::{write_whole, write_whole_to_disk},
    format::FIRST,
};

const FORMAT_KEY: &str = "format";
const BROKEN_SUFFIX: &str = ".broken";

/// A record the launcher writes for itself as a JSON file. Its format number is written into the file, and a file without one counts as format 1.
pub trait Versioned: Serialize + DeserializeOwned {
    /// The format this launcher writes, and the newest one it knows.
    const FORMAT: u32;

    /// The format the record was read in, for a record this launcher writes back after a newer one wrote it: the file keeps the newer number. A record that is never written back that way has nothing to say.
    fn written_in(&self) -> u32 {
        Self::FORMAT
    }

    /// Reads a record that was written in an older format. The file itself changes the next time the record is written.
    fn from_older(_format: u32, json: Value) -> serde_json::Result<Self> {
        serde_json::from_value(json)
    }
}

/// Why a file gave no record.
#[derive(Debug, thiserror::Error)]
pub enum Unread {
    #[error("it could not be read: {0}")]
    Io(#[source] io::Error),
    #[error("it is not a valid record: {0}")]
    NotARecord(#[source] serde_json::Error),
    #[error("it has no readable format number")]
    NoFormat,
}

impl Unread {
    /// Whether there was no file to read, which is no trouble worth a warning.
    pub fn is_missing(&self) -> bool {
        matches!(self, Self::Io(error) if error.kind() == io::ErrorKind::NotFound)
    }

    /// Whether the file is there and readable but holds nothing this launcher can take as the record.
    pub fn is_invalid(&self) -> bool {
        !matches!(self, Self::Io(_))
    }

    /// The same trouble as an I/O error that names the file.
    pub fn into_io(self, path: &Path) -> io::Error {
        match self {
            Self::Io(error) => error,
            invalid => io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{}: {invalid}", path.display()),
            ),
        }
    }
}

#[derive(Serialize)]
struct Stamped<'a, T> {
    format: u32,
    #[serde(flatten)]
    record: &'a T,
}

/// What a file holds before it is taken as a record: its format number and its JSON.
pub fn read_stored(path: &Path) -> Result<(u32, Value), Unread> {
    let bytes = fs::read(path).map_err(Unread::Io)?;
    let json: Value = serde_json::from_slice(&bytes).map_err(Unread::NotARecord)?;
    let format = match json.get(FORMAT_KEY) {
        None => Some(FIRST),
        Some(format) => format
            .as_u64()
            .and_then(|format| u32::try_from(format).ok()),
    };
    Ok((format.ok_or(Unread::NoFormat)?, json))
}

/// The record in JSON of the given format: through `from_older` when the format is older than this launcher's, as it is otherwise. A newer format is read for what this launcher knows of it.
pub fn parse<T: Versioned>(format: u32, json: Value) -> serde_json::Result<T> {
    match format < T::FORMAT {
        true => T::from_older(format, json),
        false => serde_json::from_value(json),
    }
}

/// The record in the file, `None` when there is no file. A file of a newer launcher is read for what this one knows of it. Blocks.
pub fn read<T: Versioned>(path: &Path) -> Result<Option<T>, Unread> {
    match read_stored(path) {
        Ok((format, json)) => parse(format, json).map(Some).map_err(Unread::NotARecord),
        Err(unread) if unread.is_missing() => Ok(None),
        Err(unread) => Err(unread),
    }
}

/// The record a change starts from: the one in the file, the default when there is no file or it holds nothing valid, and the error when the file is there but could not be read, so the change never replaces a record it did not see. A file that holds nothing valid is set aside first. Blocks.
pub fn read_to_change<T: Versioned + Default>(path: &Path) -> io::Result<T> {
    match read(path) {
        Ok(record) => Ok(record.unwrap_or_default()),
        Err(unread) if unread.is_invalid() => {
            log::warn!("{} gave no record: {unread}", path.display());
            set_aside(path)?;
            Ok(T::default())
        }
        Err(unread) => Err(unread.into_io(path)),
    }
}

/// The record as the bytes of a file a person can read, with the newer of this launcher's format number and the one the record was read in.
pub fn to_pretty<T: Versioned>(record: &T) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec_pretty(&stamped(record))
}

/// Like `to_pretty`, on one line: for a record only the launcher reads.
pub fn to_compact<T: Versioned>(record: &T) -> serde_json::Result<Vec<u8>> {
    serde_json::to_vec(&stamped(record))
}

/// Writes the record as `to_pretty` makes it, whole or not at all. Blocks.
pub fn write<T: Versioned>(path: &Path, record: &T) -> io::Result<()> {
    write_whole(path, &to_pretty(record)?)
}

/// Like `write`, and the bytes are on the disk before the record has its name: for one the player would have to make again after a power cut.
pub fn write_to_disk<T: Versioned>(path: &Path, record: &T) -> io::Result<()> {
    write_whole_to_disk(path, &to_pretty(record)?)
}

/// Writes the record as `to_compact` makes it, whole or not at all. Blocks.
pub(crate) fn write_compact<T: Versioned>(path: &Path, record: &T) -> io::Result<()> {
    write_whole(path, &to_compact(record)?)
}

fn stamped<T: Versioned>(record: &T) -> Stamped<'_, T> {
    Stamped {
        format: record.written_in().max(T::FORMAT),
        record,
    }
}

fn broken_of(path: &Path) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(BROKEN_SUFFIX);
    path.with_file_name(name)
}

/// Moves a file that holds nothing valid aside, so that a write does not replace what a person may have typed into it, and answers where it is kept. Blocks.
pub fn set_aside(path: &Path) -> io::Result<PathBuf> {
    let kept = broken_of(path);
    fs::rename(path, &kept)?;
    log::warn!(
        "{} holds nothing valid, it is kept as {}",
        path.display(),
        kept.display()
    );
    Ok(kept)
}

#[cfg(test)]
mod tests {
    use launcher_testing::Scratch;
    use serde::Deserialize;
    use serde_json::{json, Map};

    use super::*;

    #[derive(Debug, Default, PartialEq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Settings {
        #[serde(default = "crate::format::first", skip_serializing)]
        format: u32,
        #[serde(default)]
        memory_mb: u64,
        #[serde(flatten)]
        unknown: Map<String, Value>,
    }

    impl Versioned for Settings {
        const FORMAT: u32 = 2;

        fn written_in(&self) -> u32 {
            self.format
        }

        fn from_older(_format: u32, mut json: Value) -> serde_json::Result<Self> {
            if let Some(megabytes) = json.get("memory").and_then(Value::as_u64) {
                json["memoryMb"] = megabytes.into();
            }
            if let Some(fields) = json.as_object_mut() {
                fields.remove("memory");
            }
            serde_json::from_value(json)
        }
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize)]
    struct Marker {
        files: u32,
    }

    impl Versioned for Marker {
        const FORMAT: u32 = 3;
    }

    fn written(path: &Path) -> Value {
        serde_json::from_slice(&fs::read(path).unwrap()).unwrap()
    }

    #[test]
    fn a_record_comes_back_as_it_was_written_with_its_format() {
        let dir = Scratch::new("state-round-trip");
        let path = dir.join("deep/marker.json");

        write_compact(&path, &Marker { files: 7 }).unwrap();

        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            r#"{"format":3,"files":7}"#
        );
        assert_eq!(read::<Marker>(&path).unwrap(), Some(Marker { files: 7 }));
    }

    #[test]
    fn a_record_written_to_the_disk_first_is_the_same_file() {
        let dir = Scratch::new("state-to-disk");
        let (path, flushed) = (dir.join("later.json"), dir.join("flushed.json"));

        write(&path, &Marker { files: 7 }).unwrap();
        write_to_disk(&flushed, &Marker { files: 7 }).unwrap();

        assert_eq!(fs::read(&flushed).unwrap(), fs::read(&path).unwrap());
    }

    #[test]
    fn a_file_a_person_reads_is_written_on_several_lines_with_the_format_first() {
        let dir = Scratch::new("state-pretty");
        let path = dir.join("settings.json");
        let settings = Settings {
            format: 2,
            memory_mb: 4096,
            unknown: Map::new(),
        };

        write(&path, &settings).unwrap();

        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            "{\n  \"format\": 2,\n  \"memoryMb\": 4096\n}"
        );
    }

    #[test]
    fn no_file_is_no_record_and_no_trouble() {
        let dir = Scratch::new("state-missing");
        assert_eq!(read::<Marker>(&dir.join("marker.json")).unwrap(), None);
    }

    #[test]
    fn a_file_without_a_number_is_the_first_format_and_is_read_through_from_older() {
        let dir = Scratch::new("state-older");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, r#"{"memory": 2048}"#).unwrap();

        let settings: Settings = read(&path).unwrap().unwrap();

        assert_eq!(settings.memory_mb, 2048);
        assert_eq!(settings.format, 1);
        write(&path, &settings).unwrap();
        assert_eq!(written(&path), json!({"format": 2, "memoryMb": 2048}));
    }

    #[test]
    fn what_a_newer_launcher_wrote_survives_a_rewrite_with_its_number() {
        let dir = Scratch::new("state-newer");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(
            &path,
            r#"{"format": 5, "memoryMb": 1024, "theme": {"accent": "gold"}}"#,
        )
        .unwrap();

        let mut settings: Settings = read(&path).unwrap().unwrap();
        settings.memory_mb = 8192;
        write(&path, &settings).unwrap();

        assert_eq!(
            written(&path),
            json!({"format": 5, "memoryMb": 8192, "theme": {"accent": "gold"}})
        );
    }

    #[test]
    fn a_file_that_is_no_record_says_which_way_it_is_wrong() {
        let dir = Scratch::new("state-invalid");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("marker.json");

        fs::write(&path, b"{ not json").unwrap();
        let not_json = read::<Marker>(&path).unwrap_err();
        assert!(matches!(not_json, Unread::NotARecord(_)));
        assert!(not_json.is_invalid() && !not_json.is_missing());

        fs::write(&path, r#"{"format": 3, "files": "many"}"#).unwrap();
        assert!(matches!(read::<Marker>(&path), Err(Unread::NotARecord(_))));

        for format in [r#""three""#, "-1", "1.5", "4294967296"] {
            fs::write(&path, format!(r#"{{"format": {format}, "files": 1}}"#)).unwrap();
            assert!(
                matches!(read::<Marker>(&path), Err(Unread::NoFormat)),
                "{format}"
            );
        }

        fs::create_dir_all(dir.join("folder.json")).unwrap();
        let unreadable = read::<Marker>(&dir.join("folder.json")).unwrap_err();
        assert!(matches!(unreadable, Unread::Io(_)));
        assert!(!unreadable.is_invalid() && !unreadable.is_missing());
    }

    #[test]
    fn a_change_starts_from_the_record_the_default_or_an_error() {
        let dir = Scratch::new("state-to-change");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        assert_eq!(
            read_to_change::<Settings>(&path).unwrap(),
            Settings::default()
        );

        fs::write(&path, r#"{"format": 2, "memoryMb": 4096}"#).unwrap();
        assert_eq!(read_to_change::<Settings>(&path).unwrap().memory_mb, 4096);

        fs::write(&path, b"what a person typed").unwrap();
        assert_eq!(
            read_to_change::<Settings>(&path).unwrap(),
            Settings::default()
        );
        assert_eq!(fs::read(broken_of(&path)).unwrap(), b"what a person typed");
        assert!(!path.exists());

        fs::create_dir_all(&path).unwrap();
        assert!(read_to_change::<Settings>(&path).is_err());
        assert!(path.is_dir());
    }

    #[test]
    fn trouble_as_an_io_error_names_the_file() {
        let path = Path::new("data/accounts.json");
        let invalid = Unread::NoFormat.into_io(path);
        assert_eq!(invalid.kind(), io::ErrorKind::InvalidData);
        assert!(invalid.to_string().contains("accounts.json"));
        let denied = Unread::Io(io::ErrorKind::PermissionDenied.into()).into_io(path);
        assert_eq!(denied.kind(), io::ErrorKind::PermissionDenied);
    }

    #[test]
    fn a_file_set_aside_is_kept_next_to_where_it_was() {
        let dir = Scratch::new("state-aside");
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("settings.json");
        fs::write(&path, b"what a person typed").unwrap();

        let kept = set_aside(&path).unwrap();

        assert_eq!(kept, dir.join("settings.json.broken"));
        assert!(!path.exists());
        assert_eq!(fs::read(&kept).unwrap(), b"what a person typed");
        assert_eq!(
            set_aside(&path).unwrap_err().kind(),
            io::ErrorKind::NotFound
        );
    }
}
