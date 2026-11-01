use std::{
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

use crate::error::SchematicsError;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const TEMP_SUFFIX: &str = ".part";
/// Numbers the temporary files, so two writes of one picture never share one.
static PARTS: AtomicU64 = AtomicU64::new(0);

/// What tells a kept picture apart, as its file name: a hash of what it was made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Key(u64);

impl Key {
    /// The key of a schematic's thumbnail: its path, its size and its modified time, so a changed file gets a new one.
    pub fn of_file(path: &Path, bytes: u64, modified_at: u64) -> Self {
        let mut hash = Hash::new();
        hash.feed(path.to_string_lossy().as_bytes());
        hash.feed(&[0]);
        hash.feed(&bytes.to_le_bytes());
        hash.feed(&modified_at.to_le_bytes());
        Self(hash.0)
    }

    /// The key of a picture that is its own content, so the same picture is kept once.
    pub fn of_bytes(bytes: &[u8]) -> Self {
        let mut hash = Hash::new();
        hash.feed(bytes);
        Self(hash.0)
    }

    /// The key as the window names it in a URL: 16 hex digits.
    pub fn hex(self) -> String {
        format!("{:016x}", self.0)
    }

    /// The key a URL named, when it is one.
    pub fn parse(hex: &str) -> Option<Self> {
        (hex.len() == 16)
            .then(|| u64::from_str_radix(hex, 16).ok())
            .flatten()
            .map(Self)
    }
}

struct Hash(u64);

impl Hash {
    fn new() -> Self {
        Self(0xcbf2_9ce4_8422_2325)
    }

    fn feed(&mut self, data: &[u8]) {
        for byte in data {
            self.0 ^= u64::from(*byte);
            self.0 = self.0.wrapping_mul(0x0000_0100_0000_01b3);
        }
    }
}

/// Files the launcher kept in one folder of the cache, one per key: the thumbnails the window drew, the atlases and the mesh data the viewer reads. A file that cannot be read is simply made again.
#[derive(Debug, Clone)]
pub(crate) struct Kept {
    folder: PathBuf,
    extension: &'static str,
    /// What every file kept here starts with, empty when anything may be kept.
    signature: &'static [u8],
}

impl Kept {
    /// A folder of PNGs.
    pub fn pictures(folder: PathBuf) -> Self {
        Self {
            folder,
            extension: "png",
            signature: PNG_SIGNATURE,
        }
    }

    /// A folder of bytes the window reads as they are.
    pub fn data(folder: PathBuf) -> Self {
        Self {
            folder,
            extension: "bin",
            signature: b"",
        }
    }

    fn path(&self, key: Key) -> PathBuf {
        self.folder
            .join(format!("{}.{}", key.hex(), self.extension))
    }

    pub fn has(&self, key: Key) -> bool {
        self.path(key).is_file()
    }

    /// The kept file, or `None` when there is none to read.
    pub fn read(&self, key: Key) -> Option<Vec<u8>> {
        let kept = self.path(key);
        match fs::read(&kept) {
            Ok(bytes) => Some(bytes),
            Err(error) if error.kind() == io::ErrorKind::NotFound => None,
            Err(error) => {
                log::debug!("the file {} is made again: {error}", kept.display());
                None
            }
        }
    }

    /// Keeps `bytes` under `key`, through a temporary file, so a reader never sees half a file. Refuses what does not start with the folder's signature.
    pub fn keep(&self, key: Key, bytes: &[u8]) -> Result<(), SchematicsError> {
        if !bytes.starts_with(self.signature) {
            return Err(SchematicsError::Picture);
        }
        fs::create_dir_all(&self.folder).map_err(SchematicsError::Keep)?;
        let kept = self.path(key);
        let mut part = kept.as_os_str().to_owned();
        part.push(format!(
            ".{}{TEMP_SUFFIX}",
            PARTS.fetch_add(1, Ordering::Relaxed)
        ));
        let part = PathBuf::from(part);
        fs::write(&part, bytes).map_err(SchematicsError::Keep)?;
        fs::rename(&part, &kept).map_err(|error| {
            let _ = fs::remove_file(&part);
            SchematicsError::Keep(error)
        })
    }

    /// Keeps `bytes` under `key` unless that key is kept already.
    pub fn keep_once(&self, key: Key, bytes: &[u8]) -> Result<(), SchematicsError> {
        if self.has(key) {
            return Ok(());
        }
        self.keep(key, bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_tell_files_and_pictures_apart_and_survive_the_url() {
        let one = Key::of_file(Path::new("a.nbt"), 10, 20);
        assert_eq!(one, Key::of_file(Path::new("a.nbt"), 10, 20));
        assert_ne!(one, Key::of_file(Path::new("a.nbt"), 10, 21));
        assert_ne!(one, Key::of_file(Path::new("b.nbt"), 10, 20));
        assert_ne!(Key::of_bytes(b"png one"), Key::of_bytes(b"png two"));
        assert_eq!(Key::parse(&one.hex()), Some(one));
        assert_eq!(Key::parse("nope"), None);
        assert_eq!(Key::parse("../../etc/passwd"), None);
    }

    #[test]
    fn keeps_a_png_once_and_refuses_what_is_not_one() {
        let dir = std::env::temp_dir().join(format!("launcher-kept-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let kept = Kept::pictures(dir.clone());
        let key = Key::of_bytes(b"first");
        assert!(!kept.has(key));
        assert_eq!(kept.read(key), None);
        let png = b"\x89PNG\r\n\x1a\nrest".to_vec();
        kept.keep(key, &png).unwrap();
        assert!(kept.has(key));
        assert_eq!(kept.read(key), Some(png.clone()));
        kept.keep_once(key, b"\x89PNG\r\n\x1a\nother").unwrap();
        assert_eq!(kept.read(key), Some(png));
        let refused = kept.keep(Key::of_bytes(b"second"), b"not a png");
        assert!(matches!(refused, Err(SchematicsError::Picture)));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn keeps_any_bytes_as_data_beside_pictures_of_the_same_key() {
        let dir = std::env::temp_dir().join(format!("launcher-kept-data-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let data = Kept::data(dir.clone());
        let pictures = Kept::pictures(dir.clone());
        let key = Key::of_bytes(b"numbers");
        data.keep(key, &[0, 0, 128, 63]).unwrap();
        assert_eq!(data.read(key), Some(vec![0, 0, 128, 63]));
        assert!(!pictures.has(key));
        assert!(dir.join(format!("{}.bin", key.hex())).is_file());
        let _ = fs::remove_dir_all(&dir);
    }
}
