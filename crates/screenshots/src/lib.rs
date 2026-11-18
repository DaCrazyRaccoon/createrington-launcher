mod error;
mod name;
mod thumbs;

use std::{
    borrow::Cow,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex, PoisonError},
    time::UNIX_EPOCH,
};

use base64::{engine::general_purpose::STANDARD as BASE64, Engine};
use image::ImageReader;
use jiff::{tz::TimeZone, Timestamp};
use launcher_install::{Instance, Layout};
use serde::Serialize;

use crate::thumbs::{Key, Thumbnails};

pub use error::{ScreenshotsError, ScreenshotsFailure, ScreenshotsFailureKind};
pub use name::Taken;

/// The folder of an instance the game writes screenshots to.
pub const SCREENSHOTS_DIR: &str = "screenshots";
const THUMBNAILS_DIR: &str = "thumbnails";
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const PICTURE_EXTENSION: &str = "png";
const WEBM_SIGNATURE: &[u8] = b"\x1a\x45\xdf\xa3";
const VIDEO_EXTENSION: &str = "webm";
const MOST_SAME_NAMES: u32 = 1000;

/// One screenshot of an instance, as the page lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Screenshot {
    /// The file name, which tells the screenshots of one instance apart.
    pub name: String,
    /// When the game took it, read from the name. `None` when the name is not one the game gives.
    pub taken: Option<Taken>,
    /// In seconds since 1970.
    pub modified_at: u64,
    pub bytes: u64,
    /// Whether its thumbnail is already kept, so showing it decodes nothing.
    pub thumbnail_made: bool,
}

impl Screenshot {
    fn order(&self) -> Taken {
        self.taken
            .unwrap_or_else(|| Taken::from_unix(self.modified_at))
    }
}

/// A screenshot as bytes the window can draw: the original, or its thumbnail.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Picture {
    pub bytes: Vec<u8>,
    pub media_type: &'static str,
}

/// The screenshots of every instance and the thumbnails the launcher keeps of them.
pub struct Screenshots {
    discard: fn(&Path) -> io::Result<()>,
    thumbnails: Thumbnails,
    clipboard: Arc<Mutex<Option<arboard::Clipboard>>>,
}

impl Screenshots {
    /// `discard` takes a screenshot the player deletes: the launcher passes the recycle bin.
    pub fn new(layout: &Layout, discard: fn(&Path) -> io::Result<()>) -> Self {
        Self {
            discard,
            thumbnails: Thumbnails::new(layout.cache().join(THUMBNAILS_DIR)),
            clipboard: Arc::new(Mutex::new(None)),
        }
    }

    /// The screenshots folder of an instance, whether it exists or not.
    pub fn folder(instance: &Instance) -> PathBuf {
        instance.folder().join(SCREENSHOTS_DIR)
    }

    /// The screenshots folder of an instance, made when it is missing, so it can be opened.
    pub async fn folder_made(instance: &Instance) -> Result<PathBuf, ScreenshotsError> {
        let folder = Self::folder(instance);
        tokio::fs::create_dir_all(&folder)
            .await
            .map_err(ScreenshotsError::Folder)?;
        Ok(folder)
    }

    /// The pictures in the screenshots folder, newest first: by the date in the name, by the modified time for a file the game did not name, both on this computer's clock. A missing folder holds none.
    pub async fn list(&self, instance: &Instance) -> Result<Vec<Screenshot>, ScreenshotsError> {
        let folder = Self::folder(instance);
        let mut entries = match tokio::fs::read_dir(&folder).await {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(ScreenshotsError::Folder(error)),
        };
        let kept = self.thumbnails.kept().await;
        let mut rows = Vec::new();
        while let Some(entry) = entries
            .next_entry()
            .await
            .map_err(ScreenshotsError::Folder)?
        {
            let Ok(name) = entry.file_name().into_string() else {
                continue;
            };
            if !name::is_picture_name(&name) {
                continue;
            }
            let Ok(metadata) = entry.metadata().await else {
                continue;
            };
            if !metadata.is_file() {
                continue;
            }
            let modified_at = modified_at(&metadata);
            let bytes = metadata.len();
            rows.push(Screenshot {
                taken: Taken::from_name(&name),
                thumbnail_made: kept.has(Key::of(&folder.join(&name), bytes, modified_at)),
                name,
                modified_at,
                bytes,
            });
        }
        rows.sort_by(|one, other| {
            other
                .order()
                .cmp(&one.order())
                .then_with(|| other.name.cmp(&one.name))
        });
        Ok(rows)
    }

    /// A small JPEG of the screenshot, made once and kept in the cache.
    pub async fn thumbnail(
        &self,
        instance: &Instance,
        name: &str,
    ) -> Result<Picture, ScreenshotsError> {
        let (path, metadata) = file(instance, name).await?;
        let key = Key::of(&path, metadata.len(), modified_at(&metadata));
        Ok(Picture {
            bytes: self.thumbnails.of(&path, key).await?,
            media_type: "image/jpeg",
        })
    }

    /// The screenshot as the game wrote it.
    pub async fn original(
        &self,
        instance: &Instance,
        name: &str,
    ) -> Result<Picture, ScreenshotsError> {
        let (path, _) = file(instance, name).await?;
        Ok(Picture {
            bytes: tokio::fs::read(&path)
                .await
                .map_err(ScreenshotsError::Read)?,
            media_type: name::media_type(name),
        })
    }

    /// The file itself, for a file manager to show.
    pub async fn file(&self, instance: &Instance, name: &str) -> Result<PathBuf, ScreenshotsError> {
        Ok(file(instance, name).await?.0)
    }

    /// Moves the screenshot to the recycle bin.
    pub async fn delete(&self, instance: &Instance, name: &str) -> Result<(), ScreenshotsError> {
        let (path, _) = file(instance, name).await?;
        let discard = self.discard;
        blocking(move || discard(&path).map_err(ScreenshotsError::Delete)).await
    }

    /// Writes a PNG the window drew into the screenshots folder as `<stem>.png`, or `<stem>_1.png` and on when that name is taken, and answers the name. A character the file system refuses in `stem` becomes `_`. `png` is the picture's bytes in base64.
    pub async fn save(
        &self,
        instance: &Instance,
        stem: &str,
        png: String,
    ) -> Result<String, ScreenshotsError> {
        let folder = Self::folder_made(instance).await?;
        let stem = plain_stem(stem);
        blocking(move || {
            let bytes = BASE64.decode(png).map_err(|_| ScreenshotsError::Picture)?;
            if !bytes.starts_with(PNG_SIGNATURE) {
                return Err(ScreenshotsError::Picture);
            }
            write_new(&folder, &stem, PICTURE_EXTENSION, &bytes).map_err(ScreenshotsError::Save)
        })
        .await
    }

    /// Puts the picture on the clipboard, so it can be pasted into a chat.
    pub async fn copy(&self, instance: &Instance, name: &str) -> Result<(), ScreenshotsError> {
        let (path, _) = file(instance, name).await?;
        let clipboard = Arc::clone(&self.clipboard);
        blocking(move || {
            let picture = ImageReader::open(&path)
                .map_err(ScreenshotsError::Read)?
                .with_guessed_format()
                .map_err(ScreenshotsError::Read)?
                .decode()
                .map_err(ScreenshotsError::Decode)?
                .into_rgba8();
            let (width, height) = picture.dimensions();
            let data = arboard::ImageData {
                width: width as usize,
                height: height as usize,
                bytes: Cow::Owned(picture.into_raw()),
            };
            let mut held = clipboard.lock().unwrap_or_else(PoisonError::into_inner);
            let clipboard = match held.as_mut() {
                Some(clipboard) => clipboard,
                None => {
                    held.insert(arboard::Clipboard::new().map_err(ScreenshotsError::Clipboard)?)
                }
            };
            clipboard
                .set_image(data)
                .map_err(ScreenshotsError::Clipboard)
        })
        .await
    }
}

async fn file(
    instance: &Instance,
    name: &str,
) -> Result<(PathBuf, std::fs::Metadata), ScreenshotsError> {
    if !name::is_picture_name(name) {
        return Err(ScreenshotsError::Unknown);
    }
    let path = Screenshots::folder(instance).join(name);
    match tokio::fs::metadata(&path).await {
        Ok(metadata) if metadata.is_file() => Ok((path, metadata)),
        Ok(_) => Err(ScreenshotsError::Unknown),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Err(ScreenshotsError::Unknown),
        Err(error) => Err(ScreenshotsError::Read(error)),
    }
}

fn modified_at(metadata: &std::fs::Metadata) -> u64 {
    metadata
        .modified()
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|since| since.as_secs())
        .unwrap_or(0)
}

fn plain_stem(stem: &str) -> String {
    let cleaned: String = stem
        .chars()
        .map(|c| match c {
            '/' | '\\' | ':' | '*' | '?' | '"' | '<' | '>' | '|' => '_',
            c if c.is_control() => '_',
            c => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_start_matches('.').trim_end_matches('.');
    match trimmed.is_empty() {
        true => "screenshot".to_owned(),
        false => trimmed.to_owned(),
    }
}

fn write_new(folder: &Path, stem: &str, extension: &str, bytes: &[u8]) -> io::Result<String> {
    for attempt in 0..MOST_SAME_NAMES {
        let name = if attempt == 0 {
            format!("{stem}.{extension}")
        } else {
            format!("{stem}_{attempt}.{extension}")
        };
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(folder.join(&name))
        {
            Ok(mut file) => {
                file.write_all(bytes)?;
                return Ok(name);
            }
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::new(
        io::ErrorKind::AlreadyExists,
        "every name for the file is taken",
    ))
}

/// Writes a WebM video the window recorded into `folder` as `<stem>.webm`, or `<stem>_1.webm` and on when that name is taken, and answers the name.
pub async fn save_video(
    folder: PathBuf,
    stem: &str,
    bytes: Vec<u8>,
) -> Result<String, ScreenshotsError> {
    let stem = plain_stem(stem);
    blocking(move || {
        if !bytes.starts_with(WEBM_SIGNATURE) {
            return Err(ScreenshotsError::Video);
        }
        std::fs::create_dir_all(&folder).map_err(ScreenshotsError::VideoSave)?;
        write_new(&folder, &stem, VIDEO_EXTENSION, &bytes).map_err(ScreenshotsError::VideoSave)
    })
    .await
}

/// A video `save_video` wrote into `folder`, for a file manager to show.
pub async fn video_file(folder: &Path, name: &str) -> Result<PathBuf, ScreenshotsError> {
    let plain = matches!(
        Path::new(name).components().collect::<Vec<_>>().as_slice(),
        [std::path::Component::Normal(_)]
    );
    let video = Path::new(name)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(VIDEO_EXTENSION));
    if !plain || !video {
        return Err(ScreenshotsError::Unknown);
    }
    let path = folder.join(name);
    match tokio::fs::metadata(&path).await {
        Ok(metadata) if metadata.is_file() => Ok(path),
        Ok(_) => Err(ScreenshotsError::Unknown),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Err(ScreenshotsError::Unknown),
        Err(error) => Err(ScreenshotsError::Read(error)),
    }
}

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ScreenshotsError> + Send + 'static,
) -> Result<T, ScreenshotsError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| ScreenshotsError::Read(io::Error::other(error)))?
}

impl Taken {
    fn from_unix(seconds: u64) -> Self {
        Self::from_unix_in(seconds, TimeZone::system())
    }

    fn from_unix_in(seconds: u64, zone: TimeZone) -> Self {
        let moment = i64::try_from(seconds)
            .ok()
            .and_then(|seconds| Timestamp::from_second(seconds).ok())
            .unwrap_or(Timestamp::UNIX_EPOCH)
            .to_zoned_datetime(zone);
        Self {
            year: moment.year().max(0) as u16,
            month: moment.month() as u8,
            day: moment.day() as u8,
            hour: moment.hour() as u8,
            minute: moment.minute() as u8,
            second: moment.second() as u8,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use image::{ImageBuffer, Rgba};
    use launcher_testing::{remove, remove_nothing, Scratch};

    use super::*;

    async fn instance_in(dir: &Path) -> Instance {
        let instance = launcher_testing::instance_in(dir).await;
        std::fs::create_dir_all(Screenshots::folder(&instance)).unwrap();
        instance
    }

    fn picture(path: &Path) {
        ImageBuffer::from_fn(64, 32, |x, y| Rgba([x as u8, y as u8, 7, 255]))
            .save(path)
            .unwrap();
    }

    #[test]
    fn a_moment_becomes_the_date_on_the_clock_of_its_zone() {
        assert_eq!(
            Taken::from_unix_in(0, TimeZone::UTC),
            Taken {
                year: 1970,
                month: 1,
                day: 1,
                hour: 0,
                minute: 0,
                second: 0
            }
        );
        assert_eq!(
            Taken::from_unix_in(951_782_400, TimeZone::UTC),
            Taken {
                year: 2000,
                month: 2,
                day: 29,
                hour: 0,
                minute: 0,
                second: 0
            }
        );
        let late = Taken {
            year: 2026,
            month: 10,
            day: 14,
            hour: 23,
            minute: 30,
            second: 5,
        };
        assert_eq!(Taken::from_unix_in(1_792_020_605, TimeZone::UTC), late);
        let ahead = TimeZone::fixed(jiff::tz::Offset::constant(2));
        assert_eq!(
            Taken::from_unix_in(1_792_020_605, ahead),
            Taken {
                day: 15,
                hour: 1,
                ..late
            }
        );
        let behind = TimeZone::fixed(jiff::tz::Offset::constant(-5));
        assert_eq!(
            Taken::from_unix_in(1_792_020_605, behind),
            Taken { hour: 18, ..late }
        );
        assert_eq!(Taken::from_unix_in(u64::MAX, TimeZone::UTC).year, 1970);
    }

    #[tokio::test]
    async fn a_recorded_video_is_saved_under_a_free_name_and_found_again() {
        let dir = Scratch::new("video");
        let folder = dir.join("Videos");
        let webm = b"\x1a\x45\xdf\xa3 rest of the video".to_vec();
        let first = save_video(folder.clone(), "ship: build", webm.clone())
            .await
            .unwrap();
        let second = save_video(folder.clone(), "ship: build", webm)
            .await
            .unwrap();
        assert_eq!(first, "ship_ build.webm");
        assert_eq!(second, "ship_ build_1.webm");
        assert_eq!(
            video_file(&folder, &first).await.unwrap(),
            folder.join(&first)
        );

        let not_webm = save_video(folder.clone(), "x", b"\x89PNG".to_vec())
            .await
            .unwrap_err();
        assert_eq!(not_webm.kind(), ScreenshotsFailureKind::Video);
        for name in ["../ship_ build.webm", "ship_ build.png", "missing.webm"] {
            assert_eq!(
                video_file(&folder, name).await.unwrap_err().kind(),
                ScreenshotsFailureKind::UnknownScreenshot,
                "{name}"
            );
        }
    }

    #[tokio::test]
    async fn lists_the_pictures_newest_first_and_nothing_else() {
        let dir = Scratch::new("list");
        let instance = instance_in(&dir).await;
        let folder = Screenshots::folder(&instance);
        for name in [
            "2026-10-07_18.32.11.png",
            "2026-10-07_18.32.11_1.png",
            "2026-10-09_09.00.00.png",
            "pasted.jpg",
            "notes.txt",
        ] {
            std::fs::write(folder.join(name), b"x").unwrap();
        }
        std::fs::create_dir_all(folder.join("subfolder.png")).unwrap();
        let screenshots = Screenshots::new(&Layout::new(&dir), remove);

        let rows = screenshots.list(&instance).await.unwrap();
        let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names[0], "pasted.jpg", "modified now, so newest");
        assert_eq!(
            &names[1..],
            [
                "2026-10-09_09.00.00.png",
                "2026-10-07_18.32.11_1.png",
                "2026-10-07_18.32.11.png"
            ]
        );
        assert_eq!(rows[1].taken.map(|taken| taken.day), Some(9));
        assert_eq!(rows[0].taken, None);
        assert_eq!(rows[0].bytes, 1);
        assert!(rows[0].modified_at > 1_700_000_000);
    }

    #[tokio::test]
    async fn a_picture_the_game_did_not_name_is_placed_by_the_local_time_it_was_written() {
        let dir = Scratch::new("clocks");
        let instance = instance_in(&dir).await;
        let folder = Screenshots::folder(&instance);
        let written: u32 = 1_791_990_000;
        let local = Timestamp::from_second(i64::from(written))
            .unwrap()
            .to_zoned_datetime(TimeZone::system());
        let named = |minutes: i64| {
            (&local + jiff::SignedDuration::from_mins(minutes))
                .strftime("%Y-%m-%d_%H.%M.%S.png")
                .to_string()
        };
        let (earlier, later) = (named(-1), named(1));
        for name in [earlier.as_str(), later.as_str(), "pasted.png"] {
            std::fs::write(folder.join(name), b"x").unwrap();
        }
        std::fs::File::options()
            .write(true)
            .open(folder.join("pasted.png"))
            .unwrap()
            .set_modified(UNIX_EPOCH + std::time::Duration::from_secs(u64::from(written)))
            .unwrap();
        let screenshots = Screenshots::new(&Layout::new(&dir), remove);

        let rows = screenshots.list(&instance).await.unwrap();
        let names: Vec<&str> = rows.iter().map(|row| row.name.as_str()).collect();
        assert_eq!(names, [later.as_str(), "pasted.png", earlier.as_str()]);
    }

    #[tokio::test]
    async fn a_missing_folder_holds_no_screenshots() {
        let dir = Scratch::new("missing");
        let instance = instance_in(&dir).await;
        std::fs::remove_dir_all(Screenshots::folder(&instance)).unwrap();
        let screenshots = Screenshots::new(&Layout::new(&dir), remove);

        assert_eq!(screenshots.list(&instance).await.unwrap(), Vec::new());
        assert!(Screenshots::folder_made(&instance).await.unwrap().is_dir());
    }

    #[tokio::test]
    async fn the_list_says_which_thumbnails_are_made() {
        let dir = Scratch::new("made");
        let instance = instance_in(&dir).await;
        let folder = Screenshots::folder(&instance);
        picture(&folder.join("2026-10-07_18.32.11.png"));
        picture(&folder.join("2026-10-09_09.00.00.png"));
        let screenshots = Screenshots::new(&Layout::new(&dir), remove);
        let made = |rows: Vec<Screenshot>| -> Vec<(String, bool)> {
            rows.into_iter()
                .map(|row| (row.name, row.thumbnail_made))
                .collect()
        };

        assert_eq!(
            made(screenshots.list(&instance).await.unwrap()),
            [
                ("2026-10-09_09.00.00.png".to_owned(), false),
                ("2026-10-07_18.32.11.png".to_owned(), false)
            ]
        );
        screenshots
            .thumbnail(&instance, "2026-10-07_18.32.11.png")
            .await
            .unwrap();
        assert_eq!(
            made(screenshots.list(&instance).await.unwrap()),
            [
                ("2026-10-09_09.00.00.png".to_owned(), false),
                ("2026-10-07_18.32.11.png".to_owned(), true)
            ]
        );
    }

    #[tokio::test]
    async fn a_deleted_screenshot_goes_to_the_discarder_and_one_it_refuses_stays() {
        let dir = Scratch::new("delete");
        let instance = instance_in(&dir).await;
        let folder = Screenshots::folder(&instance);
        let name = "2026-10-07_18.32.11.png";
        picture(&folder.join(name));
        std::fs::write(dir.join("outside.png"), b"x").unwrap();

        let refusing = Screenshots::new(&Layout::new(&dir), remove_nothing);
        let refused = refusing.delete(&instance, name).await.unwrap_err();
        assert_eq!(refused.kind(), ScreenshotsFailureKind::Delete);
        assert!(folder.join(name).is_file());

        let screenshots = Screenshots::new(&Layout::new(&dir), remove);
        for bad in ["../outside.png", "missing.png", ""] {
            let unknown = screenshots.delete(&instance, bad).await.unwrap_err();
            assert_eq!(
                unknown.kind(),
                ScreenshotsFailureKind::UnknownScreenshot,
                "{bad}"
            );
        }
        screenshots.delete(&instance, name).await.unwrap();
        assert!(!folder.join(name).exists());
        assert!(dir.join("outside.png").is_file());
        assert_eq!(screenshots.list(&instance).await.unwrap(), Vec::new());
    }

    #[tokio::test]
    async fn serves_the_thumbnail_and_the_original_of_a_named_file_only() {
        let dir = Scratch::new("serve");
        let instance = instance_in(&dir).await;
        let folder = Screenshots::folder(&instance);
        picture(&folder.join("2026-10-07_18.32.11.png"));
        std::fs::write(dir.join("outside.png"), b"x").unwrap();
        let screenshots = Screenshots::new(&Layout::new(&dir), remove);

        let thumbnail = screenshots
            .thumbnail(&instance, "2026-10-07_18.32.11.png")
            .await
            .unwrap();
        assert_eq!(thumbnail.media_type, "image/jpeg");
        let small = image::load_from_memory(&thumbnail.bytes).unwrap();
        assert_eq!((small.width(), small.height()), (64, 32));
        let original = screenshots
            .original(&instance, "2026-10-07_18.32.11.png")
            .await
            .unwrap();
        assert_eq!(original.media_type, "image/png");
        assert_eq!(
            original.bytes,
            std::fs::read(folder.join("2026-10-07_18.32.11.png")).unwrap()
        );
        assert!(screenshots
            .file(&instance, "2026-10-07_18.32.11.png")
            .await
            .unwrap()
            .ends_with("2026-10-07_18.32.11.png"));

        for name in [
            "../outside.png",
            "..\\outside.png",
            "missing.png",
            "notes.txt",
        ] {
            let error = screenshots.original(&instance, name).await.unwrap_err();
            assert_eq!(
                error.kind(),
                ScreenshotsFailureKind::UnknownScreenshot,
                "{name}"
            );
        }
    }

    #[test]
    fn a_row_serialises_for_the_window() {
        let row = Screenshot {
            name: "2026-10-07_18.32.11.png".to_owned(),
            taken: Taken::from_name("2026-10-07_18.32.11.png"),
            modified_at: 5,
            bytes: 9,
            thumbnail_made: true,
        };
        assert_eq!(
            serde_json::to_value(row).unwrap(),
            serde_json::json!({
                "name": "2026-10-07_18.32.11.png",
                "taken": { "year": 2026, "month": 10, "day": 7, "hour": 18, "minute": 32, "second": 11 },
                "modifiedAt": 5,
                "bytes": 9,
                "thumbnailMade": true
            })
        );
    }

    fn png_base64() -> String {
        let mut bytes = Vec::new();
        ImageBuffer::from_fn(4, 4, |x, y| Rgba([x as u8, y as u8, 7, 255]))
            .write_to(&mut io::Cursor::new(&mut bytes), image::ImageFormat::Png)
            .unwrap();
        BASE64.encode(bytes)
    }

    #[tokio::test]
    async fn saves_a_png_under_the_stem_and_steps_the_name_when_it_is_taken() {
        let dir = Scratch::new("save");
        let instance = instance_in(&dir).await;
        let layout = Layout::new(&dir);
        let screenshots = Screenshots::new(&layout, remove);
        let first = screenshots
            .save(&instance, "heli 2026-10-31_00.07.09", png_base64())
            .await
            .unwrap();
        assert_eq!(first, "heli 2026-10-31_00.07.09.png");
        let second = screenshots
            .save(&instance, "heli 2026-10-31_00.07.09", png_base64())
            .await
            .unwrap();
        assert_eq!(second, "heli 2026-10-31_00.07.09_1.png");
        let saved = Screenshots::folder(&instance).join(&first);
        assert!(ImageReader::open(&saved).unwrap().decode().is_ok());
    }

    #[tokio::test]
    async fn refuses_a_picture_that_is_not_a_png() {
        let dir = Scratch::new("save-refused");
        let instance = instance_in(&dir).await;
        let layout = Layout::new(&dir);
        let screenshots = Screenshots::new(&layout, remove);
        let not_png = screenshots
            .save(&instance, "x", BASE64.encode(b"hello"))
            .await
            .unwrap_err();
        assert_eq!(not_png.kind(), ScreenshotsFailureKind::Picture);
        let garbage = screenshots
            .save(&instance, "x", "not base64!".to_owned())
            .await
            .unwrap_err();
        assert_eq!(garbage.kind(), ScreenshotsFailureKind::Picture);
        assert_eq!(
            std::fs::read_dir(Screenshots::folder(&instance))
                .unwrap()
                .count(),
            0
        );
    }

    #[tokio::test]
    async fn cleans_a_name_the_file_system_refuses_and_keeps_it_in_the_folder() {
        let dir = Scratch::new("save-cleaned");
        let instance = instance_in(&dir).await;
        let layout = Layout::new(&dir);
        let screenshots = Screenshots::new(&layout, remove);
        for (stem, saved) in [
            ("../x", "_x.png"),
            ("a/b", "a_b.png"),
            ("", "screenshot.png"),
            (".hidden", "hidden.png"),
            ("what? 2026-10-31_00.07.09", "what_ 2026-10-31_00.07.09.png"),
            (" ship", "ship.png"),
            ("tab\there", "tab_here.png"),
        ] {
            let name = screenshots
                .save(&instance, stem, png_base64())
                .await
                .unwrap();
            assert_eq!(name, saved, "{stem:?}");
            assert!(Screenshots::folder(&instance).join(&name).is_file());
        }
        assert!(!instance.folder().join("x.png").exists());
    }
}
