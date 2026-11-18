use std::{
    collections::HashSet,
    fs, io,
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
};

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const JPEG_SIGNATURE: &[u8] = b"\xff\xd8\xff";
const TEMP_SUFFIX: &str = ".part";
const KEY_DIGITS: usize = 16;
static PARTS: AtomicU64 = AtomicU64::new(0);

/// What tells a kept file apart, as its file name: a hash of what it was made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Key(u64);

impl Key {
    /// The key of what was made from a file: its path, its size and its modified time, so a changed file gets a new one.
    pub fn of_file(path: &Path, bytes: u64, modified_at: u64) -> Self {
        let mut hash = Hash::new();
        hash.feed(path.to_string_lossy().as_bytes());
        hash.feed(&[0]);
        hash.feed(&bytes.to_le_bytes());
        hash.feed(&modified_at.to_le_bytes());
        Self(hash.0)
    }

    /// The key of bytes that are their own content, so the same bytes are kept once.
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
        (hex.len() == KEY_DIGITS && hex.bytes().all(|digit| digit.is_ascii_hexdigit()))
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

/// Why bytes were not kept.
#[derive(Debug, thiserror::Error)]
pub enum KeepError {
    #[error("the bytes are not of the kind the folder keeps")]
    Kind,
    #[error("the file could not be written: {0}")]
    Write(#[source] io::Error),
}

/// Files the launcher made and keeps in one folder of the cache, one per key. A file that cannot be read is simply made again.
#[derive(Debug, Clone)]
pub struct Kept {
    folder: PathBuf,
    extension: &'static str,
    signature: &'static [u8],
}

impl Kept {
    /// A folder of PNGs.
    pub fn pngs(folder: PathBuf) -> Self {
        Self {
            folder,
            extension: "png",
            signature: PNG_SIGNATURE,
        }
    }

    /// A folder of JPEGs.
    pub fn jpegs(folder: PathBuf) -> Self {
        Self {
            folder,
            extension: "jpg",
            signature: JPEG_SIGNATURE,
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

    /// Where the file of `key` is kept, whether it is there or not.
    pub fn path(&self, key: Key) -> PathBuf {
        self.folder
            .join(format!("{}.{}", key.hex(), self.extension))
    }

    /// Whether the file of `key` is kept.
    pub fn has(&self, key: Key) -> bool {
        self.path(key).is_file()
    }

    /// Every key kept right now, read with one look at the folder. A folder that is missing or cannot be read keeps none.
    pub fn keys(&self) -> HashSet<Key> {
        let Ok(entries) = fs::read_dir(&self.folder) else {
            return HashSet::new();
        };
        entries
            .flatten()
            .filter_map(|entry| {
                let name = entry.file_name().into_string().ok()?;
                let (hex, extension) = name.split_once('.')?;
                (extension == self.extension)
                    .then(|| Key::parse(hex))
                    .flatten()
            })
            .collect()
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

    /// Keeps `bytes` under `key`, through a temporary file, so a reader never sees half a file. Refuses what does not start as the folder's kind of file does.
    pub fn keep(&self, key: Key, bytes: &[u8]) -> Result<(), KeepError> {
        if !bytes.starts_with(self.signature) {
            return Err(KeepError::Kind);
        }
        fs::create_dir_all(&self.folder).map_err(KeepError::Write)?;
        let kept = self.path(key);
        let mut part = kept.as_os_str().to_owned();
        part.push(format!(
            ".{}{TEMP_SUFFIX}",
            PARTS.fetch_add(1, Ordering::Relaxed)
        ));
        let part = PathBuf::from(part);
        fs::write(&part, bytes)
            .and_then(|()| fs::rename(&part, &kept))
            .map_err(|error| {
                let _ = fs::remove_file(&part);
                KeepError::Write(error)
            })
    }

    /// Keeps `bytes` under `key` unless that key is kept already.
    pub fn keep_once(&self, key: Key, bytes: &[u8]) -> Result<(), KeepError> {
        if self.has(key) {
            return Ok(());
        }
        self.keep(key, bytes)
    }
}

#[cfg(test)]
mod tests {
    use launcher_testing::Scratch;

    use super::*;

    const PNG: &[u8] = b"\x89PNG\r\n\x1a\nrest";
    const JPEG: &[u8] = b"\xff\xd8\xff\xe0rest";

    #[test]
    fn keys_tell_files_and_bytes_apart_and_survive_the_url() {
        let one = Key::of_file(Path::new("a.nbt"), 10, 20);
        assert_eq!(one, Key::of_file(Path::new("a.nbt"), 10, 20));
        assert_ne!(one, Key::of_file(Path::new("a.nbt"), 10, 21));
        assert_ne!(one, Key::of_file(Path::new("a.nbt"), 11, 20));
        assert_ne!(one, Key::of_file(Path::new("b.nbt"), 10, 20));
        assert_ne!(Key::of_bytes(b"png one"), Key::of_bytes(b"png two"));
        assert_eq!(Key::parse(&one.hex()), Some(one));
        assert_eq!(Key::parse("nope"), None);
        assert_eq!(Key::parse("+123456789abcdef"), None);
        assert_eq!(Key::parse("../../etc/passwd"), None);
    }

    #[test]
    fn a_key_names_the_file_it_always_named() {
        let key = Key::of_file(Path::new("a/2026-10-07_18.32.11.png"), 10, 20);
        assert_eq!(key.hex(), "77de791df27a6429");
    }

    #[test]
    fn keeps_a_png_once_and_refuses_what_is_not_one() {
        let dir = Scratch::new("kept");
        let kept = Kept::pngs(dir.to_path_buf());
        let key = Key::of_bytes(b"first");
        assert!(!kept.has(key));
        assert_eq!(kept.read(key), None);
        kept.keep(key, PNG).unwrap();
        assert!(kept.has(key));
        assert_eq!(kept.read(key).as_deref(), Some(PNG));
        kept.keep_once(key, b"\x89PNG\r\n\x1a\nother").unwrap();
        assert_eq!(kept.read(key).as_deref(), Some(PNG));
        let refused = kept.keep(Key::of_bytes(b"second"), b"not a png");
        assert!(matches!(refused, Err(KeepError::Kind)));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    }

    #[test]
    fn keeps_a_jpeg_under_its_own_ending() {
        let dir = Scratch::new("kept-jpeg");
        let kept = Kept::jpegs(dir.to_path_buf());
        let key = Key::of_bytes(b"shot");
        kept.keep(key, JPEG).unwrap();
        assert_eq!(kept.path(key), dir.join(format!("{}.jpg", key.hex())));
        assert_eq!(kept.read(key).as_deref(), Some(JPEG));
        assert!(matches!(kept.keep(key, PNG), Err(KeepError::Kind)));
    }

    #[test]
    fn keeps_any_bytes_as_data_beside_pngs_of_the_same_key() {
        let dir = Scratch::new("kept-data");
        let data = Kept::data(dir.to_path_buf());
        let pngs = Kept::pngs(dir.to_path_buf());
        let key = Key::of_bytes(b"numbers");
        data.keep(key, &[0, 0, 128, 63]).unwrap();
        assert_eq!(data.read(key), Some(vec![0, 0, 128, 63]));
        assert!(!pngs.has(key));
        assert!(dir.join(format!("{}.bin", key.hex())).is_file());
    }

    #[test]
    fn one_look_at_the_folder_names_every_kept_key_of_its_kind() {
        let dir = Scratch::new("kept-keys");
        let jpegs = Kept::jpegs(dir.to_path_buf());
        assert!(jpegs.keys().is_empty());
        let one = Key::of_bytes(b"one");
        let other = Key::of_bytes(b"other");
        jpegs.keep(one, JPEG).unwrap();
        jpegs.keep(other, JPEG).unwrap();
        Kept::pngs(dir.to_path_buf())
            .keep(Key::of_bytes(b"a png"), PNG)
            .unwrap();
        fs::write(dir.join("notes.jpg"), b"not a key").unwrap();
        fs::write(dir.join(format!("{}.jpg.7.part", one.hex())), b"half").unwrap();

        assert_eq!(jpegs.keys(), HashSet::from([one, other]));
    }

    #[test]
    fn a_folder_that_cannot_be_made_keeps_nothing_and_leaves_no_part() {
        let dir = Scratch::new("kept-blocked");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("taken"), b"a file where the folder would be").unwrap();
        let kept = Kept::data(dir.join("taken"));

        let failed = kept.keep(Key::of_bytes(b"x"), b"x");

        assert!(matches!(failed, Err(KeepError::Write(_))));
        assert_eq!(fs::read_dir(&dir).unwrap().count(), 1);
    }
}
