use std::{
    fs::File,
    io::{Cursor, Read},
    path::Path,
    time::Duration,
};

use base64::{engine::general_purpose::STANDARD, Engine};
use image::{DynamicImage, GenericImageView, ImageFormat, ImageReader, ImageResult, Limits};
use launcher_auth::{is_texture, SkinVariant};
use launcher_core::http::{body_within, BodyError};
use reqwest::Client;
use sha2::{Digest, Sha256};

use crate::error::SkinsError;

pub(crate) const TEXTURES_URL: &str = "https://textures.minecraft.net/texture";
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(20);
const LARGEST: usize = 1 << 20;
const MOST_DECODED: u64 = 4 << 20;
const SIDE: u32 = 64;
const LEGACY_HEIGHT: u32 = 32;
const ID_CHARS: usize = 16;
pub(crate) const CHECK_TIMEOUT: Duration = Duration::from_secs(8);
const SLIM_GAPS: [Area; 2] = [(54, 20, 2, 12), (46, 52, 2, 12)];
const ARM_FRONTS: [Area; 2] = [(44, 20, 1, 12), (36, 52, 1, 12)];

type Area = (u32, u32, u32, u32);

fn pixels_of((left, top, width, height): Area) -> impl Iterator<Item = (u32, u32)> {
    (top..top + height).flat_map(move |y| (left..left + width).map(move |x| (x, y)))
}

/// The arms the picture was drawn for, `NotASkin` unless `bytes` are a PNG of a size a skin has. A skin has slim arms when both arms leave the last two columns of a classic arm empty and something is painted on one of them: an empty column on one side alone, or arms with nothing on them, say nothing.
pub(crate) fn arms_of(bytes: &[u8]) -> Result<SkinVariant, SkinsError> {
    if bytes.len() > LARGEST {
        return Err(SkinsError::NotASkin);
    }
    let picture = picture_of(bytes).map_err(|_| SkinsError::NotASkin)?;
    match picture.dimensions() {
        (SIDE, SIDE) => {
            let is_painted = |(x, y): (u32, u32)| picture.get_pixel(x, y).0[3] != 0;
            let gaps_are_empty = !SLIM_GAPS.into_iter().flat_map(pixels_of).any(is_painted);
            let arms_are_painted = ARM_FRONTS.into_iter().flat_map(pixels_of).any(is_painted);
            Ok(match gaps_are_empty && arms_are_painted {
                true => SkinVariant::Slim,
                false => SkinVariant::Classic,
            })
        }
        (SIDE, LEGACY_HEIGHT) => Ok(SkinVariant::Classic),
        _ => Err(SkinsError::NotASkin),
    }
}

fn picture_of(bytes: &[u8]) -> ImageResult<DynamicImage> {
    let mut limits = Limits::default();
    limits.max_image_width = Some(SIDE);
    limits.max_image_height = Some(SIDE);
    limits.max_alloc = Some(MOST_DECODED);
    let mut reader = ImageReader::with_format(Cursor::new(bytes), ImageFormat::Png);
    reader.limits(limits);
    reader.decode()
}

/// The bytes of the file at `path`, read no further than a skin can be long. `NotASkin` when the file is longer.
pub(crate) fn read_file(path: &Path) -> Result<Vec<u8>, SkinsError> {
    let mut bytes = Vec::new();
    File::open(path)
        .and_then(|file| file.take(LARGEST as u64 + 1).read_to_end(&mut bytes))
        .map_err(SkinsError::File)?;
    if bytes.len() > LARGEST {
        return Err(SkinsError::NotASkin);
    }
    Ok(bytes)
}

/// The bytes of a picture the window sends as base64. `NotASkin` when they are no skin.
pub(crate) fn decoded(image: &str) -> Result<Vec<u8>, SkinsError> {
    let bytes = STANDARD.decode(image).map_err(|_| SkinsError::NotASkin)?;
    arms_of(&bytes)?;
    Ok(bytes)
}

/// The picture as an address the window can show without asking again.
pub(crate) fn data_url(bytes: &[u8]) -> String {
    format!("data:image/png;base64,{}", STANDARD.encode(bytes))
}

/// The name a kept picture goes by: the same bytes always get the same one.
pub(crate) fn id_of(bytes: &[u8]) -> String {
    let digest = Sha256::digest(bytes);
    let hex: String = digest.iter().map(|byte| format!("{byte:02x}")).collect();
    hex[..ID_CHARS].to_owned()
}

pub(crate) fn is_id(text: &str) -> bool {
    text.len() == ID_CHARS && is_hex(text)
}

fn is_hex(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

pub(crate) fn url_of(textures_url: &str, texture: &str) -> String {
    format!("{textures_url}/{texture}")
}

/// The picture of `texture` from the server at `textures_url`. `Unknown` when `texture` cannot name one, `NotASkin` when what comes back is no skin.
pub(crate) async fn download(
    http: &Client,
    textures_url: &str,
    texture: &str,
) -> Result<Vec<u8>, SkinsError> {
    let (bytes, _) = downloaded_within(http, textures_url, texture, DOWNLOAD_TIMEOUT).await?;
    Ok(bytes)
}

/// The arms the picture of `texture` was drawn for, `None` when the picture cannot be had soon or is no skin.
pub(crate) async fn arms_at(
    http: &Client,
    textures_url: &str,
    texture: &str,
) -> Option<SkinVariant> {
    let (_, arms) = downloaded_within(http, textures_url, texture, CHECK_TIMEOUT)
        .await
        .ok()?;
    Some(arms)
}

async fn downloaded_within(
    http: &Client,
    textures_url: &str,
    texture: &str,
    timeout: Duration,
) -> Result<(Vec<u8>, SkinVariant), SkinsError> {
    if !is_texture(texture) {
        return Err(SkinsError::Unknown);
    }
    let response = http
        .get(url_of(textures_url, texture))
        .timeout(timeout)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(SkinsError::Download)?;
    let bytes = match body_within(response, LARGEST).await {
        Ok(bytes) => bytes,
        Err(BodyError::Download(error)) => return Err(SkinsError::Download(error)),
        Err(BodyError::TooLong { .. }) => return Err(SkinsError::NotASkin),
    };
    let arms = arms_of(&bytes)?;
    Ok((bytes, arms))
}

#[cfg(test)]
pub(crate) mod tests {
    use image::{ImageError, Rgba, RgbaImage};

    use launcher_testing::Scratch;

    use super::*;

    /// A PNG of `width` by `height` in one colour, with the columns only classic arms use left empty when `slim`.
    pub(crate) fn png(width: u32, height: u32, shade: u8, slim: bool) -> Vec<u8> {
        let emptied: &[Area] = if slim { &SLIM_GAPS } else { &[] };
        png_without(width, height, shade, emptied)
    }

    fn png_without(width: u32, height: u32, shade: u8, emptied: &[Area]) -> Vec<u8> {
        let mut picture = RgbaImage::from_pixel(width, height, Rgba([shade, 60, 60, 255]));
        for (x, y) in emptied.iter().copied().flat_map(pixels_of) {
            picture.put_pixel(x, y, Rgba([0, 0, 0, 0]));
        }
        let mut bytes = Vec::new();
        picture
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap();
        bytes
    }

    #[test]
    fn a_skin_is_a_png_of_one_of_the_two_sizes() {
        assert_eq!(
            arms_of(&png(64, 64, 1, false)).unwrap(),
            SkinVariant::Classic
        );
        assert_eq!(arms_of(&png(64, 64, 1, true)).unwrap(), SkinVariant::Slim);
        assert_eq!(
            arms_of(&png(64, 32, 1, false)).unwrap(),
            SkinVariant::Classic
        );
        for refused in [
            png(32, 32, 1, false),
            png(128, 128, 1, false),
            b"text".to_vec(),
        ] {
            assert!(matches!(arms_of(&refused), Err(SkinsError::NotASkin)));
        }
    }

    #[test]
    fn a_picture_larger_than_a_skin_is_refused_before_it_is_decoded() {
        for larger in [png(65, 64, 1, false), png(64, 65, 1, false)] {
            assert!(matches!(picture_of(&larger), Err(ImageError::Limits(_))));
            assert!(matches!(arms_of(&larger), Err(SkinsError::NotASkin)));
        }
        assert!(picture_of(&png(32, 32, 1, false)).is_ok());
    }

    #[test]
    fn a_file_is_read_no_further_than_a_skin_can_be_long() {
        let scratch = Scratch::new("skin-file-length");
        let skin = png(64, 64, 1, false);
        let padded = |length: usize| {
            let mut bytes = skin.clone();
            bytes.resize(length, 0);
            let path = scratch.join(format!("{length}.png"));
            std::fs::write(&path, bytes).unwrap();
            path
        };

        let longest = read_file(&padded(LARGEST)).unwrap();

        assert_eq!(longest.len(), LARGEST);
        assert_eq!(arms_of(&longest).unwrap(), SkinVariant::Classic);
        assert!(matches!(
            read_file(&padded(LARGEST + 1)),
            Err(SkinsError::NotASkin)
        ));
        assert!(matches!(
            read_file(&scratch.join("gone.png")),
            Err(SkinsError::File(_))
        ));
    }

    #[test]
    fn arms_are_slim_only_when_both_leave_their_last_columns_empty_and_are_painted() {
        let one_side = png_without(64, 64, 1, &SLIM_GAPS[..1]);
        let bare_arms = png_without(64, 64, 1, &[(40, 16, 16, 16), (32, 48, 16, 16)]);

        assert_eq!(arms_of(&one_side).unwrap(), SkinVariant::Classic);
        assert_eq!(arms_of(&bare_arms).unwrap(), SkinVariant::Classic);
    }

    #[test]
    fn the_same_picture_always_goes_by_the_same_name() {
        let picture = png(64, 64, 1, false);
        assert_eq!(id_of(&picture), id_of(&picture));
        assert_ne!(id_of(&picture), id_of(&png(64, 64, 2, false)));
        assert!(is_id(&id_of(&picture)));
        assert!(!is_id("../../settings"));
    }

    #[test]
    fn a_picture_from_the_window_has_to_be_a_skin() {
        let picture = png(64, 64, 1, false);
        assert_eq!(decoded(&STANDARD.encode(&picture)).unwrap(), picture);
        assert!(matches!(decoded("not base64!"), Err(SkinsError::NotASkin)));
        assert!(matches!(decoded("YWJj"), Err(SkinsError::NotASkin)));
    }

    #[test]
    fn a_picture_travels_to_the_window_as_a_data_address() {
        assert_eq!(data_url(b"abc"), "data:image/png;base64,YWJj");
    }
}
