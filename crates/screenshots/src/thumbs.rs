use std::{
    io::{self, Cursor},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc,
    },
};

use image::{codecs::jpeg::JpegEncoder, ImageReader};
use tokio::sync::Semaphore;

use crate::error::ScreenshotsError;

/// A thumbnail fits in this box, so a tile of the grid never asks for more pixels than it draws.
const THUMBNAIL_WIDTH: u32 = 640;
const THUMBNAIL_HEIGHT: u32 = 360;
const JPEG_QUALITY: u8 = 85;
/// Decoding a screenshot of a 4K screen takes tens of megabytes: this many at once and no more.
const DECODERS: usize = 3;
const TEMP_SUFFIX: &str = ".part";
/// Numbers the temporary files, so two writes of one thumbnail never share one.
static PARTS: AtomicU64 = AtomicU64::new(0);

/// The thumbnails the launcher made, in the cache folder: one JPEG per screenshot, told apart by the file's path, size and modified time, so a changed file gets a new one and the old one is simply never asked for again.
#[derive(Clone)]
pub(crate) struct Thumbnails {
    folder: PathBuf,
    decoders: Arc<Semaphore>,
}

/// What tells a thumbnail apart: the screenshot's path, its size and its modified time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Key(u64);

impl Key {
    pub fn of(path: &Path, bytes: u64, modified_at: u64) -> Self {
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

impl Thumbnails {
    pub fn new(folder: PathBuf) -> Self {
        Self {
            folder,
            decoders: Arc::new(Semaphore::new(DECODERS)),
        }
    }

    /// The thumbnail of `source` as JPEG bytes: the kept one, or one made now and kept. A second request for the same thumbnail that waited for a decoder finds the first one's work and decodes nothing.
    pub async fn of(&self, source: &Path, key: Key) -> Result<Vec<u8>, ScreenshotsError> {
        let kept = self.folder.join(key.file_name());
        if let Some(bytes) = read_kept(&kept).await {
            return Ok(bytes);
        }
        let _decoding = self
            .decoders
            .acquire()
            .await
            .map_err(|_| ScreenshotsError::Read(io::Error::other("the launcher is closing")))?;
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
