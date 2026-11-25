use std::time::Duration;

use base64::{engine::general_purpose::STANDARD, Engine};
use image::{GenericImageView, ImageFormat};
use launcher_auth::SkinVariant;
use reqwest::Client;
use sha2::{Digest, Sha256};

use crate::error::SkinsError;

pub(crate) const TEXTURES_URL: &str = "https://textures.minecraft.net/texture";
const DOWNLOAD_TIMEOUT: Duration = Duration::from_secs(20);
const LARGEST: usize = 1 << 20;
const SIDE: u32 = 64;
const LEGACY_HEIGHT: u32 = 32;
const LONGEST_TEXTURE: usize = 64;
const ID_CHARS: usize = 16;
const SLIM_GAP: (u32, u32, u32, u32) = (54, 20, 2, 12);

/// The arms the picture was drawn for, `NotASkin` unless `bytes` are a PNG of a size a skin has. A skin whose right arm leaves its last columns empty has slim arms.
pub(crate) fn arms_of(bytes: &[u8]) -> Result<SkinVariant, SkinsError> {
    if bytes.len() > LARGEST {
        return Err(SkinsError::NotASkin);
    }
    let picture = image::load_from_memory_with_format(bytes, ImageFormat::Png)
        .map_err(|_| SkinsError::NotASkin)?;
    match picture.dimensions() {
        (SIDE, SIDE) => {
            let (left, top, width, height) = SLIM_GAP;
            let empty = (top..top + height)
                .flat_map(|y| (left..left + width).map(move |x| (x, y)))
                .all(|(x, y)| picture.get_pixel(x, y).0[3] == 0);
            Ok(match empty {
                true => SkinVariant::Slim,
                false => SkinVariant::Classic,
            })
        }
        (SIDE, LEGACY_HEIGHT) => Ok(SkinVariant::Classic),
        _ => Err(SkinsError::NotASkin),
    }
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

/// Whether `text` can name a texture on Mojang's servers.
pub(crate) fn is_texture(text: &str) -> bool {
    !text.is_empty() && text.len() <= LONGEST_TEXTURE && is_hex(text)
}

fn is_hex(text: &str) -> bool {
    text.bytes()
        .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// The texture the address of a skin names, `None` when its last part is not one.
pub(crate) fn texture_of(url: &str) -> Option<&str> {
    let last = url.rsplit('/').next()?;
    is_texture(last).then_some(last)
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
    if !is_texture(texture) {
        return Err(SkinsError::Unknown);
    }
    let response = http
        .get(url_of(textures_url, texture))
        .timeout(DOWNLOAD_TIMEOUT)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(SkinsError::Download)?;
    let bytes = response.bytes().await.map_err(SkinsError::Download)?;
    arms_of(&bytes)?;
    Ok(bytes.to_vec())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Cursor;

    use image::{Rgba, RgbaImage};

    use super::*;

    /// A PNG of `width` by `height` in one colour, with the columns only a classic right arm uses left empty when `slim`.
    pub(crate) fn png(width: u32, height: u32, shade: u8, slim: bool) -> Vec<u8> {
        let mut picture = RgbaImage::from_pixel(width, height, Rgba([shade, 60, 60, 255]));
        if slim {
            let (left, top, gap_width, gap_height) = SLIM_GAP;
            for y in top..top + gap_height {
                for x in left..left + gap_width {
                    picture.put_pixel(x, y, Rgba([0, 0, 0, 0]));
                }
            }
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
    fn the_same_picture_always_goes_by_the_same_name() {
        let picture = png(64, 64, 1, false);
        assert_eq!(id_of(&picture), id_of(&picture));
        assert_ne!(id_of(&picture), id_of(&png(64, 64, 2, false)));
        assert!(is_id(&id_of(&picture)));
        assert!(!is_id("../../settings"));
    }

    #[test]
    fn a_texture_is_read_from_the_end_of_a_skin_address() {
        assert_eq!(
            texture_of("https://textures.minecraft.net/texture/31f477eb"),
            Some("31f477eb")
        );
        assert_eq!(texture_of("https://example.com/skin.png"), None);
        assert_eq!(texture_of("https://example.com/"), None);
        assert!(!is_texture("31F477EB"));
        assert!(!is_texture(&"a".repeat(65)));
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
