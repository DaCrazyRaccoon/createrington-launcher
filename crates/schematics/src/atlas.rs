use std::collections::{BTreeMap, BTreeSet};

use image::{
    codecs::png::PngEncoder, imageops::FilterType, ImageEncoder, ImageFormat, Rgba, RgbaImage,
};

/// The smallest tile: the size of a vanilla texture.
const MIN_TILE: u32 = 16;
/// The largest tile, so a high resolution texture does not blow the atlas up.
const MAX_TILE: u32 = 64;
/// The widest atlas the viewer is given, within what every graphics card takes.
const MAX_ATLAS: u32 = 8192;
const MISSING_DARK: Rgba<u8> = Rgba([0, 0, 0, 255]);
const MISSING_BRIGHT: Rgba<u8> = Rgba([248, 0, 248, 255]);

/// Every texture in one square picture, as the viewer draws from it.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Atlas {
    pub(crate) png: Vec<u8>,
    /// Where each texture is, as fractions of the picture: left, top, right, bottom.
    pub(crate) uv: BTreeMap<String, [f32; 4]>,
    /// The textures without a single see-through pixel.
    pub(crate) opaque: BTreeSet<String>,
    /// The textures with pixels that are partly see-through, like stained glass.
    pub(crate) translucent: BTreeSet<String>,
}

/// Packs the textures, the first frame of each animated one, scaled to one tile size. The first tile is the game's missing texture. A texture that is not a PNG is left out.
pub(crate) fn build(textures: &BTreeMap<String, Vec<u8>>) -> Atlas {
    let frames: Vec<(&String, RgbaImage)> = textures
        .iter()
        .filter_map(|(id, png)| {
            let image = image::load_from_memory_with_format(png, ImageFormat::Png)
                .map_err(|error| log::debug!("the texture {id} is left out: {error}"))
                .ok()?
                .to_rgba8();
            let side = image.width().min(image.height());
            (side > 0).then(|| {
                (
                    id,
                    image::imageops::crop_imm(&image, 0, 0, side, side).to_image(),
                )
            })
        })
        .collect();
    let widest = frames
        .iter()
        .map(|(_, frame)| frame.width())
        .max()
        .unwrap_or(MIN_TILE);
    let (tile, side) = layout(frames.len() as u32 + 1, widest);
    let per_row = side / tile;
    let mut atlas = RgbaImage::new(side, side);
    for y in 0..tile {
        for x in 0..tile {
            let dark = (x < tile / 2) == (y < tile / 2);
            atlas.put_pixel(x, y, if dark { MISSING_DARK } else { MISSING_BRIGHT });
        }
    }
    let mut uv = BTreeMap::new();
    let mut opaque = BTreeSet::new();
    let mut translucent = BTreeSet::new();
    let part = tile as f32 / side as f32;
    for (index, (id, frame)) in frames.into_iter().enumerate() {
        let cell = index as u32 + 1;
        let (column, row) = (cell % per_row, cell / per_row);
        let scaled = match frame.width() == tile {
            true => frame,
            false => image::imageops::resize(&frame, tile, tile, FilterType::Nearest),
        };
        let alphas = scaled.pixels().map(|pixel| pixel.0[3]);
        let (mut any_clear, mut any_partial) = (false, false);
        for alpha in alphas {
            any_clear |= alpha < 255;
            any_partial |= alpha > 0 && alpha < 255;
        }
        if !any_clear {
            opaque.insert(id.clone());
        }
        if any_partial {
            translucent.insert(id.clone());
        }
        image::imageops::replace(
            &mut atlas,
            &scaled,
            (column * tile).into(),
            (row * tile).into(),
        );
        let (left, top) = (column as f32 * part, row as f32 * part);
        uv.insert(id.clone(), [left, top, left + part, top + part]);
    }
    let mut png = Vec::new();
    if let Err(error) =
        PngEncoder::new(&mut png).write_image(&atlas, side, side, image::ExtendedColorType::Rgba8)
    {
        log::warn!("the texture atlas could not be written: {error}");
        png.clear();
    }
    Atlas {
        png,
        uv,
        opaque,
        translucent,
    }
}

/// The tile size and the atlas side for so many tiles: tiles as wide as the widest texture within bounds, smaller while the atlas would grow past its largest.
fn layout(cells: u32, widest: u32) -> (u32, u32) {
    let per_row = (f64::from(cells)).sqrt().ceil() as u32;
    let mut tile = widest.clamp(MIN_TILE, MAX_TILE).next_power_of_two();
    while tile > MIN_TILE && (per_row * tile).next_power_of_two() > MAX_ATLAS {
        tile /= 2;
    }
    (tile, (per_row * tile).next_power_of_two())
}

#[cfg(test)]
pub(crate) mod tests {
    use std::io::Cursor;

    use super::*;

    pub(crate) fn png(width: u32, height: u32, color: [u8; 4]) -> Vec<u8> {
        let image = RgbaImage::from_pixel(width, height, Rgba(color));
        let mut bytes = Vec::new();
        image
            .write_to(&mut Cursor::new(&mut bytes), ImageFormat::Png)
            .unwrap();
        bytes
    }

    #[test]
    fn textures_are_packed_into_one_square_with_their_first_frame() {
        let textures: BTreeMap<String, Vec<u8>> = [
            ("minecraft:block/stone", png(16, 16, [120, 120, 120, 255])),
            (
                "minecraft:block/water_still",
                png(16, 512, [40, 60, 200, 180]),
            ),
            ("minecraft:block/glass", png(16, 16, [0, 0, 0, 0])),
            ("create:block/big", png(32, 32, [200, 100, 0, 255])),
            ("broken:block/x", b"not a png".to_vec()),
        ]
        .into_iter()
        .map(|(id, png)| (id.to_owned(), png))
        .collect();

        let atlas = build(&textures);
        let picture = image::load_from_memory(&atlas.png).unwrap().to_rgba8();
        assert_eq!(picture.width(), picture.height());
        assert!(picture.width().is_power_of_two());
        assert_eq!(picture.width(), 128);
        assert_eq!(atlas.uv.len(), 4);
        assert!(!atlas.uv.contains_key("broken:block/x"));
        let [left, top, right, bottom] = atlas.uv["create:block/big"];
        assert_eq!(right - left, 0.25);
        assert_eq!(bottom - top, 0.25);
        let x = (left * 128.0) as u32;
        let y = (top * 128.0) as u32;
        assert_eq!(picture.get_pixel(x + 31, y + 31).0, [200, 100, 0, 255]);
        let [left, top, ..] = atlas.uv["minecraft:block/stone"];
        assert_eq!(
            picture
                .get_pixel((left * 128.0) as u32 + 31, (top * 128.0) as u32 + 31)
                .0,
            [120, 120, 120, 255]
        );
        assert_eq!(picture.get_pixel(x, y).0, [200, 100, 0, 255]);
        assert_eq!(picture.get_pixel(0, 0).0, MISSING_DARK.0);
        assert_eq!(
            atlas.opaque.iter().collect::<Vec<_>>(),
            ["create:block/big", "minecraft:block/stone"]
        );
        assert_eq!(
            atlas.translucent.iter().collect::<Vec<_>>(),
            ["minecraft:block/water_still"]
        );
    }

    #[test]
    fn many_textures_shrink_the_tiles_before_the_atlas_grows_too_large() {
        assert_eq!(layout(1, 16), (16, 16));
        assert_eq!(layout(5, 32), (32, 128));
        assert_eq!(layout(300, 128), (64, 2048));
        assert_eq!(layout(20_000, 64), (32, 8192));
        let (tile, side) = layout(1_000_000, 64);
        assert_eq!(tile, MIN_TILE);
        assert!(side > MAX_ATLAS);
    }
}
