use std::{
    io::Cursor,
    path::{Path, PathBuf},
    time::Duration,
};

use image::{
    codecs::ico::{IcoEncoder, IcoFrame},
    imageops::{self, FilterType},
    DynamicImage, ExtendedColorType, ImageFormat, ImageReader, Limits, RgbaImage,
};
use launcher_core::{
    files::{blocking, write_whole},
    http::client_builder,
};
use launcher_install::Instance;

const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_BYTES: usize = 8 * 1024 * 1024;
const ICO_SIZES: [u32; 5] = [256, 64, 48, 32, 16];
const PNG_SIZE: u32 = 256;
const MAX_SIDE: u32 = 4096;

/// Why a modpack's picture could not become a shortcut's icon. The shortcut then shows the launcher's own.
#[derive(Debug, thiserror::Error)]
pub enum IconError {
    #[error("the picture could not be downloaded: {0}")]
    Download(#[from] reqwest::Error),
    #[error("the picture is too large for an icon")]
    TooLarge,
    #[error("the picture could not be read: {0}")]
    Picture(#[from] image::ImageError),
    #[error("the icon could not be written: {0}")]
    Write(#[from] std::io::Error),
    #[error("the icon could not be made: {0}")]
    Join(#[from] tokio::task::JoinError),
}

/// Turns a modpack's published picture into an icon file a shortcut can show, kept in a folder of its own.
pub struct Icons {
    http: reqwest::Client,
    dir: PathBuf,
}

impl Icons {
    pub fn new(dir: impl Into<PathBuf>) -> Result<Self, reqwest::Error> {
        let http = client_builder().timeout(TIMEOUT).build()?;
        Ok(Self {
            http,
            dir: dir.into(),
        })
    }

    /// Downloads the picture at `url` and writes it as the icon named `key`, replacing the one written before. Answers the icon's path.
    pub(crate) async fn icon(&self, key: &str, url: &str) -> Result<PathBuf, IconError> {
        let mut response = self.http.get(url).send().await?.error_for_status()?;
        if response
            .content_length()
            .is_some_and(|length| length > MAX_BYTES as u64)
        {
            return Err(IconError::TooLarge);
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await? {
            bytes.extend_from_slice(&chunk);
            if bytes.len() > MAX_BYTES {
                return Err(IconError::TooLarge);
            }
        }
        let icon = tokio::task::spawn_blocking(move || icon_bytes(&bytes)).await??;
        let path = self.dir.join(format!("{key}.{ICON_EXTENSION}"));
        write_replacing(&path, icon).await?;
        Ok(path)
    }

    /// The icon a shortcut to `instance` shows: its modpack's picture, else the launcher's own `bundled` PNG on a desktop that needs an icon file, else none, for the program's own. A picture that cannot be had is no error, the next one is taken.
    pub async fn icon_for(&self, instance: &Instance, bundled: Option<&[u8]>) -> Option<PathBuf> {
        let picture = instance
            .project
            .as_ref()
            .and_then(|project| project.icon_url.as_deref());
        if let Some(url) = picture {
            match self.icon(&instance.id.to_string(), url).await {
                Ok(icon) => return Some(icon),
                Err(error) => log::warn!("the shortcut shows the launcher's icon: {error}"),
            }
        }
        match self.bundled(bundled?).await {
            Ok(icon) => Some(icon),
            Err(error) => {
                log::warn!("the shortcut has no icon: {error}");
                None
            }
        }
    }

    /// Removes the icon named `key`, once the instance it was made for is gone. An icon that is not there is no error.
    pub async fn forget(&self, key: &str) -> std::io::Result<()> {
        match tokio::fs::remove_file(self.dir.join(format!("{key}.{ICON_EXTENSION}"))).await {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// Writes the launcher's own PNG icon into the folder, for a shortcut whose modpack has no picture where the desktop needs an icon file. Answers its path.
    pub(crate) async fn bundled(&self, png: &[u8]) -> Result<PathBuf, IconError> {
        let path = self.dir.join(BUNDLED_ICON);
        write_replacing(&path, png).await?;
        Ok(path)
    }
}

const BUNDLED_ICON: &str = "launcher.png";

const ICON_EXTENSION: &str = if cfg!(windows) { "ico" } else { "png" };

fn icon_bytes(picture: &[u8]) -> Result<Vec<u8>, image::ImageError> {
    if cfg!(windows) {
        ico(picture)
    } else {
        png(picture)
    }
}

async fn write_replacing(path: &Path, bytes: impl Into<Vec<u8>>) -> std::io::Result<()> {
    let (path, bytes) = (path.to_owned(), bytes.into());
    blocking(std::convert::identity, move || write_whole(&path, &bytes)).await
}

fn decoded(picture: &[u8]) -> Result<DynamicImage, image::ImageError> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(MAX_SIDE);
    limits.max_image_height = Some(MAX_SIDE);
    let mut reader = ImageReader::new(Cursor::new(picture)).with_guessed_format()?;
    reader.limits(limits);
    reader.decode()
}

fn squared(picture: DynamicImage) -> RgbaImage {
    let picture = picture.into_rgba8();
    let (width, height) = picture.dimensions();
    if width == height {
        return picture;
    }
    let side = width.max(height);
    let mut canvas = RgbaImage::new(side, side);
    imageops::overlay(
        &mut canvas,
        &picture,
        i64::from((side - width) / 2),
        i64::from((side - height) / 2),
    );
    canvas
}

fn ico(picture: &[u8]) -> Result<Vec<u8>, image::ImageError> {
    let square = squared(decoded(picture)?);
    let resized: Vec<RgbaImage> = ICO_SIZES
        .iter()
        .map(|&size| imageops::resize(&square, size, size, FilterType::Lanczos3))
        .collect();
    let frames = resized
        .iter()
        .map(|frame| {
            IcoFrame::as_png(
                frame.as_raw(),
                frame.width(),
                frame.height(),
                ExtendedColorType::Rgba8,
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut bytes = Vec::new();
    IcoEncoder::new(&mut bytes).encode_images(&frames)?;
    Ok(bytes)
}

fn png(picture: &[u8]) -> Result<Vec<u8>, image::ImageError> {
    let square = squared(decoded(picture)?);
    let resized = imageops::resize(&square, PNG_SIZE, PNG_SIZE, FilterType::Lanczos3);
    let mut bytes = Cursor::new(Vec::new());
    resized.write_to(&mut bytes, ImageFormat::Png)?;
    Ok(bytes.into_inner())
}

#[cfg(test)]
mod tests {
    use image::{ImageReader, Rgba};
    use launcher_install::InstanceProject;
    use launcher_testing::{instance_in, Scratch, Site};

    use super::*;

    fn picture(width: u32, height: u32, format: ImageFormat) -> Vec<u8> {
        let picture = RgbaImage::from_pixel(width, height, Rgba([200, 40, 40, 255]));
        let mut bytes = Cursor::new(Vec::new());
        DynamicImage::ImageRgba8(picture)
            .write_to(&mut bytes, format)
            .unwrap();
        bytes.into_inner()
    }

    #[test]
    fn an_icon_holds_every_size_explorer_asks_for() {
        let icon = ico(&picture(400, 400, ImageFormat::Png)).unwrap();
        assert_eq!(&icon[..4], &[0, 0, 1, 0]);
        let count = u16::from_le_bytes([icon[4], icon[5]]);
        assert_eq!(usize::from(count), ICO_SIZES.len());
        let read = ImageReader::with_format(Cursor::new(&icon), ImageFormat::Ico)
            .decode()
            .unwrap();
        assert_eq!((read.width(), read.height()), (256, 256));
    }

    #[test]
    fn a_wide_picture_is_centred_on_a_clear_square() {
        let png = png(&picture(200, 100, ImageFormat::Png)).unwrap();
        let read = image::load_from_memory(&png).unwrap().into_rgba8();
        assert_eq!(read.dimensions(), (256, 256));
        assert_eq!(read.get_pixel(128, 2)[3], 0);
        assert_eq!(read.get_pixel(128, 128), &Rgba([200, 40, 40, 255]));
    }

    #[test]
    fn a_webp_or_jpeg_picture_becomes_an_icon() {
        assert!(ico(&picture(64, 64, ImageFormat::WebP)).is_ok());
        assert!(ico(&picture(64, 64, ImageFormat::Jpeg)).is_ok());
    }

    #[test]
    fn a_picture_with_a_side_too_long_for_an_icon_is_refused_before_it_is_squared() {
        for (width, height) in [(MAX_SIDE + 1, 1), (1, MAX_SIDE + 1), (500_000, 1)] {
            let long = picture(width, height, ImageFormat::Png);
            assert!(
                matches!(decoded(&long), Err(image::ImageError::Limits(_))),
                "{width} x {height}"
            );
            assert!(ico(&long).is_err(), "{width} x {height}");
            assert!(png(&long).is_err(), "{width} x {height}");
        }
        assert!(decoded(&picture(MAX_SIDE, 1, ImageFormat::Png)).is_ok());
    }

    #[test]
    fn what_is_not_a_picture_is_refused() {
        assert!(ico(b"<html>not found</html>").is_err());
    }

    #[tokio::test]
    async fn the_bundled_icon_is_written_as_it_is() {
        let dir = Scratch::new("bundled");
        let png = picture(16, 16, ImageFormat::Png);

        let path = Icons::new(&dir).unwrap().bundled(&png).await.unwrap();

        assert_eq!(path, dir.join("launcher.png"));
        assert_eq!(std::fs::read(&path).unwrap(), png);
    }

    fn with_picture(instance: &Instance, url: String) -> Instance {
        let mut pictured = instance.clone();
        pictured.project = Some(InstanceProject {
            name: "Pack".to_owned(),
            summary: None,
            icon_url: Some(url),
            url: String::new(),
        });
        pictured
    }

    #[tokio::test]
    async fn a_shortcut_shows_the_modpacks_picture_then_the_launchers_then_none() {
        let site = Site::open().await;
        site.page("/pack.png", picture(32, 32, ImageFormat::Png));
        site.page("/broken.png", "<html>not a picture</html>");
        let dir = Scratch::new("icon-for");
        let icons = Icons::new(dir.join("icons")).unwrap();
        let plain = instance_in(&dir).await;
        let id = plain.id.to_string();
        let launchers = picture(16, 16, ImageFormat::Png);
        let bundled = Some(launchers.as_slice());

        let pictured = with_picture(&plain, site.url("/pack.png"));
        let own = icons.icon_for(&pictured, bundled).await.unwrap();
        assert_eq!(
            own,
            dir.join("icons").join(format!("{id}.{ICON_EXTENSION}"))
        );

        let broken = with_picture(&plain, site.url("/broken.png"));
        let fallback = icons.icon_for(&broken, bundled).await.unwrap();
        assert_eq!(fallback, dir.join("icons").join("launcher.png"));
        assert_eq!(icons.icon_for(&broken, None).await, None);

        assert_eq!(icons.icon_for(&plain, bundled).await, Some(fallback));
        assert_eq!(icons.icon_for(&plain, None).await, None);
    }

    #[tokio::test]
    async fn icon_is_downloaded_and_written_under_its_key() {
        let site = Site::open().await;
        site.page("/pack.png", picture(32, 32, ImageFormat::Png));
        let dir = Scratch::new("icons");

        let icons = Icons::new(&dir).unwrap();
        let path = icons.icon("abc", &site.url("/pack.png")).await.unwrap();

        assert_eq!(path, dir.join(format!("abc.{ICON_EXTENSION}")));
        assert!(std::fs::metadata(&path).unwrap().len() > 0);
        assert!(!dir.join("abc.part").exists());
        icons.forget("abc").await.unwrap();
        assert!(!path.exists());
        icons.forget("abc").await.unwrap();
    }
}
