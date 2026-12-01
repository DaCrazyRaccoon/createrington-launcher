use std::{
    collections::HashSet,
    io::{self, Cursor},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
};

use image::{codecs::jpeg::JpegEncoder, ImageReader};
use launcher_core::files::{blocking_or_none, Kept, Key};
use tokio::sync::oneshot;

use crate::error::{blocking, ScreenshotsError};

const THUMBNAIL_WIDTH: u32 = 640;
const THUMBNAIL_HEIGHT: u32 = 360;
const JPEG_QUALITY: u8 = 85;
// A decoded 4K screenshot takes tens of megabytes, so this does not follow the number of cores.
const DECODERS: usize = 3;

/// The thumbnails the launcher made, in the cache folder: one JPEG per screenshot, told apart by the file's path, size and modified time, so a changed file gets a new one. The old one is never asked for again and stays until the player clears the cache.
#[derive(Clone)]
pub(crate) struct Thumbnails {
    kept: Kept,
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

impl Thumbnails {
    pub(crate) fn new(folder: PathBuf) -> Self {
        Self {
            kept: Kept::jpegs(folder),
            decoders: Decoders::new(DECODERS),
        }
    }

    /// The thumbnails kept right now, so a whole list of screenshots is checked with one look at the folder.
    pub(crate) async fn kept(&self) -> HashSet<Key> {
        let kept = self.kept.clone();
        blocking_or_none("the look at the kept thumbnails", move || kept.keys())
            .await
            .unwrap_or_default()
    }

    /// The thumbnail of `source` as JPEG bytes: the kept one, or one made now and kept. A second request for the same thumbnail that waited for a decoder finds the first one's work and decodes nothing.
    pub(crate) async fn of(&self, source: &Path, key: Key) -> Result<Vec<u8>, ScreenshotsError> {
        if let Some(bytes) = self.read(key).await {
            return Ok(bytes);
        }
        let _decoding =
            self.decoders.acquire().await.ok_or_else(|| {
                ScreenshotsError::Read(io::Error::other("the launcher is closing"))
            })?;
        if let Some(bytes) = self.read(key).await {
            return Ok(bytes);
        }
        let kept = self.kept.clone();
        let source = source.to_path_buf();
        blocking(move || {
            let bytes = make(&source)?;
            if let Err(error) = kept.keep(key, &bytes) {
                log::warn!(
                    "the thumbnail {} could not be kept: {error}",
                    kept.path(key).display()
                );
            }
            Ok(bytes)
        })
        .await
    }

    async fn read(&self, key: Key) -> Option<Vec<u8>> {
        let kept = self.kept.clone();
        blocking_or_none("the read of a kept thumbnail", move || kept.read(key))
            .await
            .flatten()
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

    use launcher_testing::Scratch;

    use super::*;

    fn picture(path: &Path, width: u32, height: u32) {
        let picture =
            ImageBuffer::from_fn(width, height, |x, _| Rgba([(x % 256) as u8, 40, 200, 255]));
        picture.save(path).unwrap();
    }

    #[tokio::test]
    async fn makes_a_small_jpeg_once_and_serves_it_again() {
        let dir = Scratch::new("thumbs");
        let source = dir.join("2026-10-07_18.32.11.png");
        picture(&source, 1920, 1080);
        let thumbs = Thumbnails::new(dir.join("cache"));
        let key = Key::of_file(&source, 1, 2);

        let bytes = thumbs.of(&source, key).await.unwrap();
        let small = image::load_from_memory(&bytes).unwrap();
        assert_eq!((small.width(), small.height()), (640, 360));
        assert_eq!(thumbs.kept.read(key), Some(bytes.clone()));
        assert_eq!(thumbs.kept().await, HashSet::from([key]));

        std::fs::remove_file(&source).unwrap();
        assert_eq!(thumbs.of(&source, key).await.unwrap(), bytes);
    }

    #[tokio::test]
    async fn two_requests_at_once_agree_and_leave_one_file() {
        let dir = Scratch::new("twice");
        let source = dir.join("shot.png");
        picture(&source, 1920, 1080);
        let thumbs = Thumbnails::new(dir.join("cache"));
        let key = Key::of_file(&source, 1, 2);

        let (one, other) = tokio::join!(thumbs.of(&source, key), thumbs.of(&source, key));
        assert_eq!(one.unwrap(), other.unwrap());
        let left: Vec<String> = std::fs::read_dir(dir.join("cache"))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(left, [format!("{}.jpg", key.hex())]);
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
        let dir = Scratch::new("narrow");
        let source = dir.join("shot.png");
        picture(&source, 1024, 768);
        let thumbs = Thumbnails::new(dir.join("cache"));

        let bytes = thumbs
            .of(&source, Key::of_file(&source, 1, 2))
            .await
            .unwrap();
        let small = image::load_from_memory(&bytes).unwrap();
        assert_eq!((small.width(), small.height()), (480, 360));
    }

    #[tokio::test]
    async fn a_file_that_is_no_picture_is_refused() {
        let dir = Scratch::new("text");
        let source = dir.join("shot.png");
        std::fs::write(&source, b"not a picture").unwrap();
        let thumbs = Thumbnails::new(dir.join("cache"));

        let error = thumbs
            .of(&source, Key::of_file(&source, 1, 2))
            .await
            .unwrap_err();
        assert_eq!(error.kind(), crate::ScreenshotsFailureKind::Decode);
    }
}
