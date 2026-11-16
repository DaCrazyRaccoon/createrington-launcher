use std::{
    collections::HashSet,
    io::{self, Cursor},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex, PoisonError,
    },
};

use image::{codecs::jpeg::JpegEncoder, ImageReader};
use tokio::sync::oneshot;

use crate::error::ScreenshotsError;

const THUMBNAIL_WIDTH: u32 = 640;
const THUMBNAIL_HEIGHT: u32 = 360;
const JPEG_QUALITY: u8 = 85;
const DECODERS: usize = 3;
const TEMP_SUFFIX: &str = ".part";
static PARTS: AtomicU64 = AtomicU64::new(0);

/// The thumbnails the launcher made, in the cache folder: one JPEG per screenshot, told apart by the file's path, size and modified time, so a changed file gets a new one. The old one is never asked for again and stays until the player clears the cache.
#[derive(Clone)]
pub(crate) struct Thumbnails {
    folder: PathBuf,
    decoders: Arc<Decoders>,
}

struct Decoders {
    state: Mutex<Waiting>,
}

struct Waiting {
    free: usize,
    queue: Vec<oneshot::Sender<Decoding>>,
}

struct Decoding {
    decoders: Arc<Decoders>,
}

impl Decoders {
    fn new(count: usize) -> Arc<Self> {
        Arc::new(Self {
            state: Mutex::new(Waiting {
                free: count,
                queue: Vec::new(),
            }),
        })
    }

    async fn acquire(self: &Arc<Self>) -> Option<Decoding> {
        let turn = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state.free > 0 {
                state.free -= 1;
                return Some(Decoding {
                    decoders: Arc::clone(self),
                });
            }
            let (sender, turn) = oneshot::channel();
            state.queue.push(sender);
            turn
        };
        turn.await.ok()
    }

    fn release(self: &Arc<Self>) {
        let newest = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(newest) = state.queue.pop() else {
                state.free += 1;
                return;
            };
            newest
        };
        let handed = Decoding {
            decoders: Arc::clone(self),
        };
        if let Err(unclaimed) = newest.send(handed) {
            drop(unclaimed);
        }
    }
}

impl Drop for Decoding {
    fn drop(&mut self) {
        self.decoders.release();
    }
}

/// What tells a thumbnail apart: the screenshot's path, its size and its modified time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Key(u64);

impl Key {
    pub(crate) fn of(path: &Path, bytes: u64, modified_at: u64) -> Self {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let mut feed = |data: &[u8]| {
            for byte in data {
                hash ^= u64::from(*byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
            }
        };
        feed(path.to_string_lossy().as_bytes());
        feed(&[0]);
        feed(&bytes.to_le_bytes());
        feed(&modified_at.to_le_bytes());
        Self(hash)
    }

    fn file_name(self) -> String {
        format!("{:016x}.jpg", self.0)
    }
}

/// The thumbnails that were kept when the folder was read, so a whole list of screenshots is checked with one look at it.
pub(crate) struct Kept(HashSet<String>);

impl Kept {
    pub(crate) fn has(&self, key: Key) -> bool {
        self.0.contains(&key.file_name())
    }
}

impl Thumbnails {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            decoders: Decoders::new(DECODERS),
        }
    }

    /// The thumbnails kept right now. A folder that is missing or cannot be read keeps none.
    pub(crate) async fn kept(&self) -> Kept {
        let mut names = HashSet::new();
        if let Ok(mut entries) = tokio::fs::read_dir(&self.folder).await {
            while let Ok(Some(entry)) = entries.next_entry().await {
                if let Ok(name) = entry.file_name().into_string() {
                    names.insert(name);
                }
            }
        }
        Kept(names)
    }

    /// The thumbnail of `source` as JPEG bytes: the kept one, or one made now and kept. A second request for the same thumbnail that waited for a decoder finds the first one's work and decodes nothing.
    pub(crate) async fn of(&self, source: &Path, key: Key) -> Result<Vec<u8>, ScreenshotsError> {
        let kept = self.folder.join(key.file_name());
        if let Some(bytes) = read_kept(&kept).await {
            return Ok(bytes);
        }
        let _decoding =
            self.decoders.acquire().await.ok_or_else(|| {
                ScreenshotsError::Read(io::Error::other("the launcher is closing"))
            })?;
        if let Some(bytes) = read_kept(&kept).await {
            return Ok(bytes);
        }
        let source = source.to_path_buf();
        let bytes = tokio::task::spawn_blocking(move || make(&source))
            .await
            .map_err(|error| ScreenshotsError::Read(io::Error::other(error)))??;
        if let Err(error) = self.keep(&kept, &bytes).await {
            log::warn!(
                "the thumbnail {} could not be kept: {error}",
                kept.display()
            );
        }
        Ok(bytes)
    }

    async fn keep(&self, kept: &Path, bytes: &[u8]) -> io::Result<()> {
        tokio::fs::create_dir_all(&self.folder).await?;
        let mut part = kept.as_os_str().to_owned();
        part.push(format!(
            ".{}{TEMP_SUFFIX}",
            PARTS.fetch_add(1, Ordering::Relaxed)
        ));
        let part = PathBuf::from(part);
        tokio::fs::write(&part, bytes).await?;
        match tokio::fs::rename(&part, kept).await {
            Ok(()) => Ok(()),
            Err(error) => {
                let _ = tokio::fs::remove_file(&part).await;
                Err(error)
            }
        }
    }
}

async fn read_kept(kept: &Path) -> Option<Vec<u8>> {
    match tokio::fs::read(kept).await {
        Ok(bytes) => Some(bytes),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => {
            log::debug!("the thumbnail {} is made again: {error}", kept.display());
            None
        }
    }
}

fn make(source: &Path) -> Result<Vec<u8>, ScreenshotsError> {
    let picture = ImageReader::open(source)
        .map_err(ScreenshotsError::Read)?
        .with_guessed_format()
        .map_err(ScreenshotsError::Read)?
        .decode()
        .map_err(ScreenshotsError::Decode)?;
    let fits = picture.width() <= THUMBNAIL_WIDTH && picture.height() <= THUMBNAIL_HEIGHT;
    let small = if fits {
        picture.to_rgb8()
    } else {
        picture
            .thumbnail(THUMBNAIL_WIDTH, THUMBNAIL_HEIGHT)
            .to_rgb8()
    };
    let mut bytes = Vec::new();
    small
        .write_with_encoder(JpegEncoder::new_with_quality(
            Cursor::new(&mut bytes),
            JPEG_QUALITY,
        ))
        .map_err(ScreenshotsError::Decode)?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use image::{ImageBuffer, Rgba};

    use super::*;

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "launcher-screenshots-{name}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn picture(path: &Path, width: u32, height: u32) {
        let picture =
            ImageBuffer::from_fn(width, height, |x, _| Rgba([(x % 256) as u8, 40, 200, 255]));
        picture.save(path).unwrap();
    }

    #[test]
    fn key_tells_a_changed_file_from_the_same_one() {
        let path = Path::new("a/2026-10-07_18.32.11.png");
        let same = Key::of(path, 10, 20);
        assert_eq!(same, Key::of(path, 10, 20));
        assert_ne!(same, Key::of(path, 11, 20));
        assert_ne!(same, Key::of(path, 10, 21));
        assert_ne!(
            same,
            Key::of(Path::new("b/2026-10-07_18.32.11.png"), 10, 20)
        );
        assert_eq!(same.file_name().len(), 16 + 4);
    }

    #[tokio::test]
    async fn makes_a_small_jpeg_once_and_serves_it_again() {
        let dir = scratch("thumbs");
        let source = dir.join("2026-10-07_18.32.11.png");
        picture(&source, 1920, 1080);
        let thumbs = Thumbnails::new(dir.join("cache"));
        let key = Key::of(&source, 1, 2);

        let bytes = thumbs.of(&source, key).await.unwrap();
        let small = image::load_from_memory(&bytes).unwrap();
        assert_eq!((small.width(), small.height()), (640, 360));
        let kept = dir.join("cache").join(key.file_name());
        assert_eq!(std::fs::read(&kept).unwrap(), bytes);

        std::fs::remove_file(&source).unwrap();
        assert_eq!(thumbs.of(&source, key).await.unwrap(), bytes);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn two_requests_at_once_agree_and_leave_one_file() {
        let dir = scratch("twice");
        let source = dir.join("shot.png");
        picture(&source, 1920, 1080);
        let thumbs = Thumbnails::new(dir.join("cache"));
        let key = Key::of(&source, 1, 2);

        let (one, other) = tokio::join!(thumbs.of(&source, key), thumbs.of(&source, key));
        assert_eq!(one.unwrap(), other.unwrap());
        let left: Vec<String> = std::fs::read_dir(dir.join("cache"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, [key.file_name()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn the_newest_waiting_request_decodes_first() {
        let decoders = Decoders::new(1);
        let running = decoders.acquire().await.unwrap();
        let order = Arc::new(Mutex::new(Vec::new()));
        let mut waiting = Vec::new();
        for name in ["first", "second", "third"] {
            let shared = Arc::clone(&decoders);
            let order = Arc::clone(&order);
            waiting.push(tokio::spawn(async move {
                let _decoding = shared.acquire().await.unwrap();
                order.lock().unwrap().push(name);
            }));
            while decoders.state.lock().unwrap().queue.len() < waiting.len() {
                tokio::task::yield_now().await;
            }
        }

        drop(running);
        for task in waiting {
            task.await.unwrap();
        }
        assert_eq!(*order.lock().unwrap(), ["third", "second", "first"]);
        assert_eq!(decoders.state.lock().unwrap().free, 1);
    }

    #[tokio::test]
    async fn a_request_that_gave_up_waiting_does_not_hold_a_decoder() {
        let decoders = Decoders::new(1);
        let running = decoders.acquire().await.unwrap();
        let gave_up = tokio::spawn({
            let decoders = Arc::clone(&decoders);
            async move { decoders.acquire().await.map(|_| ()) }
        });
        while decoders.state.lock().unwrap().queue.is_empty() {
            tokio::task::yield_now().await;
        }
        gave_up.abort();
        let _ = gave_up.await;

        drop(running);
        assert_eq!(decoders.state.lock().unwrap().free, 1);
        assert!(decoders.acquire().await.is_some());
    }

    #[tokio::test]
    async fn keeps_the_shape_of_a_narrow_picture() {
        let dir = scratch("narrow");
        let source = dir.join("shot.png");
        picture(&source, 1024, 768);
        let thumbs = Thumbnails::new(dir.join("cache"));

        let bytes = thumbs.of(&source, Key::of(&source, 1, 2)).await.unwrap();
        let small = image::load_from_memory(&bytes).unwrap();
        assert_eq!((small.width(), small.height()), (480, 360));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_file_that_is_no_picture_is_refused() {
        let dir = scratch("text");
        let source = dir.join("shot.png");
        std::fs::write(&source, b"not a picture").unwrap();
        let thumbs = Thumbnails::new(dir.join("cache"));

        let error = thumbs
            .of(&source, Key::of(&source, 1, 2))
            .await
            .unwrap_err();
        assert_eq!(error.kind(), crate::ScreenshotsFailureKind::Decode);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
