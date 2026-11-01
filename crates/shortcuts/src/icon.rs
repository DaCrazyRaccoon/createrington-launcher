use std::{
    io::Cursor,
    path::{Path, PathBuf},
    time::Duration,
};

use image::{
    codecs::ico::{IcoEncoder, IcoFrame},
    imageops::{self, FilterType},
    DynamicImage, ExtendedColorType, ImageFormat, RgbaImage,
};

const USER_AGENT: &str = concat!(
    "matejhozlar/createrington-launcher/",
    env!("CARGO_PKG_VERSION"),
    " (createrington.com)"
);
const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_BYTES: usize = 8 * 1024 * 1024;
const ICO_SIZES: [u32; 5] = [256, 64, 48, 32, 16];
const PNG_SIZE: u32 = 256;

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
        let http = reqwest::Client::builder()
            .user_agent(USER_AGENT)
            .timeout(TIMEOUT)
            .build()?;
        Ok(Self {
            http,
            dir: dir.into(),
        })
    }

    /// Downloads the picture at `url` and writes it as the icon named `key`, replacing the one written before. Answers the icon's path.
    pub async fn icon(&self, key: &str, url: &str) -> Result<PathBuf, IconError> {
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
        tokio::fs::create_dir_all(&self.dir).await?;
        let path = self.dir.join(format!("{key}.{ICON_EXTENSION}"));
        write_replacing(&path, &icon).await?;
        Ok(path)
    }

    /// Removes the icon named `key`, once the instance it was made for is gone. An icon that is not there is no error.
    pub async fn forget(&self, key: &str) -> std::io::Result<()> {
        match tokio::fs::remove_file(self.dir.join(format!("{key}.{ICON_EXTENSION}"))).await {
            Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    /// Writes the launcher's own PNG icon into the folder, for a shortcut whose modpack has no picture where the desktop needs an icon file. Answers its path.
    pub async fn bundled(&self, png: &[u8]) -> Result<PathBuf, IconError> {
        tokio::fs::create_dir_all(&self.dir).await?;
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

async fn write_replacing(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let part = path.with_extension("part");
    tokio::fs::write(&part, bytes).await?;
    tokio::fs::rename(&part, path).await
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
    let square = squared(image::load_from_memory(picture)?);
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
    let square = squared(image::load_from_memory(picture)?);
    let resized = imageops::resize(&square, PNG_SIZE, PNG_SIZE, FilterType::Lanczos3);
    let mut bytes = Cursor::new(Vec::new());
    resized.write_to(&mut bytes, ImageFormat::Png)?;
    Ok(bytes.into_inner())
}

#[cfg(test)]
mod tests {
    use image::{ImageReader, Rgba};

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
    fn what_is_not_a_picture_is_refused() {
        assert!(ico(b"<html>not found</html>").is_err());
    }

    #[tokio::test]
    async fn the_bundled_icon_is_written_as_it_is() {
        let dir = std::env::temp_dir().join(format!("launcher-bundled-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let png = picture(16, 16, ImageFormat::Png);

        let path = Icons::new(&dir).unwrap().bundled(&png).await.unwrap();

        assert_eq!(path, dir.join("launcher.png"));
        assert_eq!(std::fs::read(&path).unwrap(), png);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn icon_is_downloaded_and_written_under_its_key() {
        use tokio::io::{AsyncReadExt, AsyncWriteExt};

        let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let address = listener.local_addr().unwrap();
        let body = picture(32, 32, ImageFormat::Png);
        tokio::spawn(async move {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = [0; 1024];
            let _ = stream.read(&mut request).await.unwrap();
            let head = format!(
                "HTTP/1.1 200 OK\r\ncontent-type: image/png\r\ncontent-length: {}\r\nconnection: close\r\n\r\n",
                body.len()
            );
            stream.write_all(head.as_bytes()).await.unwrap();
            stream.write_all(&body).await.unwrap();
        });
        let dir = std::env::temp_dir().join(format!("launcher-icons-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let icons = Icons::new(&dir).unwrap();
        let path = icons
            .icon("abc", &format!("http://{address}/pack.png"))
            .await
            .unwrap();

        assert_eq!(path, dir.join(format!("abc.{ICON_EXTENSION}")));
        assert!(std::fs::metadata(&path).unwrap().len() > 0);
        assert!(!dir.join("abc.part").exists());
        icons.forget("abc").await.unwrap();
        assert!(!path.exists());
        icons.forget("abc").await.unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }
}
