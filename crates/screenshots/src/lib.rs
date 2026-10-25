mod error;
mod name;
mod thumbs;

use std::{
    borrow::Cow,
    io,
    path::PathBuf,
    sync::{Arc, Mutex, PoisonError},
    time::UNIX_EPOCH,
};

use image::ImageReader;
use launcher_install::{Instance, Layout};
use serde::Serialize;

use crate::thumbs::{Key, Thumbnails};

pub use error::{ScreenshotsError, ScreenshotsFailure, ScreenshotsFailureKind};
pub use name::Taken;

/// The folder of an instance the game writes screenshots to.
pub const SCREENSHOTS_DIR: &str = "screenshots";
const THUMBNAILS_DIR: &str = "thumbnails";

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
    thumbnails: Thumbnails,
    clipboard: Arc<Mutex<Option<arboard::Clipboard>>>,
}

impl Screenshots {
    pub fn new(layout: &Layout) -> Self {
        Self {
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

    /// The pictures in the screenshots folder, newest first: by the date in the name, by the modified time for a file the game did not name. A missing folder holds none.
    pub async fn list(&self, instance: &Instance) -> Result<Vec<Screenshot>, ScreenshotsError> {
        let folder = Self::folder(instance);
        let mut entries = match tokio::fs::read_dir(&folder).await {
            Ok(entries) => entries,
            Err(error) if error.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
            Err(error) => return Err(ScreenshotsError::Folder(error)),
        };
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
            rows.push(Screenshot {
                taken: Taken::from_name(&name),
                name,
                modified_at: modified_at(&metadata),
                bytes: metadata.len(),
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
        blocking(move || trash::delete(&path).map_err(ScreenshotsError::Delete)).await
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

/// The screenshot's path and metadata, once the name is a plain picture name and the file is there.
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

async fn blocking<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, ScreenshotsError> + Send + 'static,
) -> Result<T, ScreenshotsError> {
    tokio::task::spawn_blocking(work)
        .await
        .map_err(|error| ScreenshotsError::Read(io::Error::other(error)))?
}

impl Taken {
    /// The moment as a civil date in UTC, so a file without a date in its name sorts among the named ones.
    fn from_unix(seconds: u64) -> Self {
        let days = seconds / 86_400;
        let rest = seconds % 86_400;
        let (year, month, day) = civil_from_days(days as i64);
        Self {
            year: year.clamp(0, u16::MAX as i64) as u16,
            month,
            day,
            hour: (rest / 3600) as u8,
            minute: (rest % 3600 / 60) as u8,
            second: (rest % 60) as u8,
        }
    }
}

fn civil_from_days(days: i64) -> (i64, u8, u8) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u8;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u8;
    let year = yoe + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use image::{ImageBuffer, Rgba};
    use launcher_core::config::Channel;
    use launcher_install::Instances;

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

    async fn instance_in(dir: &Path) -> Instance {
        let instances = Instances::new(dir, Channel::Dev);
        let instance = instances.list().await.unwrap().remove(0);
        std::fs::create_dir_all(Screenshots::folder(&instance)).unwrap();
        instance
    }

    fn picture(path: &Path) {
        ImageBuffer::from_fn(64, 32, |x, y| Rgba([x as u8, y as u8, 7, 255]))
            .save(path)
            .unwrap();
    }

    #[test]
    fn a_moment_becomes_the_civil_date_in_utc() {
        assert_eq!(
            Taken::from_unix(0),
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
            Taken::from_unix(1_791_990_000),
            Taken {
                year: 2026,
                month: 10,
                day: 14,
                hour: 15,
                minute: 0,
                second: 0
            }
        );
        assert_eq!(
            Taken::from_unix(951_782_400),
            Taken {
                year: 2000,
                month: 2,
                day: 29,
                hour: 0,
                minute: 0,
                second: 0
            }
        );
    }

    #[tokio::test]
    async fn lists_the_pictures_newest_first_and_nothing_else() {
        let dir = scratch("list");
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
        let screenshots = Screenshots::new(&Layout::new(&dir));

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
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn a_missing_folder_holds_no_screenshots() {
        let dir = scratch("missing");
        let instance = instance_in(&dir).await;
        std::fs::remove_dir_all(Screenshots::folder(&instance)).unwrap();
        let screenshots = Screenshots::new(&Layout::new(&dir));

        assert_eq!(screenshots.list(&instance).await.unwrap(), Vec::new());
        assert!(Screenshots::folder_made(&instance).await.unwrap().is_dir());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn serves_the_thumbnail_and_the_original_of_a_named_file_only() {
        let dir = scratch("serve");
        let instance = instance_in(&dir).await;
        let folder = Screenshots::folder(&instance);
        picture(&folder.join("2026-10-07_18.32.11.png"));
        std::fs::write(dir.join("outside.png"), b"x").unwrap();
        let screenshots = Screenshots::new(&Layout::new(&dir));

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
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_row_serialises_for_the_window() {
        let row = Screenshot {
            name: "2026-10-07_18.32.11.png".to_owned(),
            taken: Taken::from_name("2026-10-07_18.32.11.png"),
            modified_at: 5,
            bytes: 9,
        };
        assert_eq!(
            serde_json::to_value(row).unwrap(),
            serde_json::json!({
                "name": "2026-10-07_18.32.11.png",
                "taken": { "year": 2026, "month": 10, "day": 7, "hour": 18, "minute": 32, "second": 11 },
                "modifiedAt": 5,
                "bytes": 9
            })
        );
    }
}
