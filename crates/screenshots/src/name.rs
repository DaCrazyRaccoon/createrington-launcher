use std::path::{Component, Path};

use serde::Serialize;

const PICTURE_EXTENSIONS: [&str; 3] = ["png", "jpg", "jpeg"];

/// When the game took a screenshot, as its file name says it: local time, no zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
pub struct Taken {
    pub year: u16,
    pub month: u8,
    pub day: u8,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

impl Taken {
    /// Reads `2026-10-07_18.32.11.png`, with the `_1` the game appends to a second shot in the same second. Any other name has no date.
    pub fn from_name(name: &str) -> Option<Self> {
        let bytes = name.as_bytes();
        if bytes.len() < 19 {
            return None;
        }
        let digits = |from: usize, len: usize| -> Option<u16> {
            let part = name.get(from..from + len)?;
            if !part.bytes().all(|byte| byte.is_ascii_digit()) {
                return None;
            }
            part.parse().ok()
        };
        let separators = [(4, b'-'), (7, b'-'), (10, b'_'), (13, b'.'), (16, b'.')];
        if separators.iter().any(|(at, wanted)| bytes[*at] != *wanted) {
            return None;
        }
        if !matches!(bytes.get(19), Some(b'.') | Some(b'_')) {
            return None;
        }
        let taken = Self {
            year: digits(0, 4)?,
            month: digits(5, 2)? as u8,
            day: digits(8, 2)? as u8,
            hour: digits(11, 2)? as u8,
            minute: digits(14, 2)? as u8,
            second: digits(17, 2)? as u8,
        };
        let sound = (1..=12).contains(&taken.month)
            && (1..=31).contains(&taken.day)
            && taken.hour < 24
            && taken.minute < 60
            && taken.second < 60;
        sound.then_some(taken)
    }
}

/// Whether a file name is one the page shows and one that names a file right inside the folder: a picture by its extension, and one plain path component on every platform (no separator, no drive, no stream).
pub(crate) fn is_picture_name(name: &str) -> bool {
    if name.starts_with('.') || name.contains(['/', '\\', ':', '\0']) {
        return false;
    }
    let mut components = Path::new(name).components();
    let plain = matches!(components.next(), Some(Component::Normal(part)) if part == name)
        && components.next().is_none();
    if !plain {
        return false;
    }
    let Some((_, extension)) = name.rsplit_once('.') else {
        return false;
    };
    PICTURE_EXTENSIONS
        .iter()
        .any(|known| extension.eq_ignore_ascii_case(known))
}

/// The media type a picture is served as, by its extension.
pub(crate) fn media_type(name: &str) -> &'static str {
    match name.rsplit_once('.').map(|(_, extension)| extension) {
        Some(extension) if extension.eq_ignore_ascii_case("png") => "image/png",
        _ => "image/jpeg",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_date_the_game_puts_in_the_name() {
        assert_eq!(
            Taken::from_name("2026-10-07_18.32.11.png"),
            Some(Taken {
                year: 2026,
                month: 10,
                day: 7,
                hour: 18,
                minute: 32,
                second: 11
            })
        );
        assert_eq!(
            Taken::from_name("2026-10-07_18.32.11_1.png").map(|taken| taken.second),
            Some(11)
        );
    }

    #[test]
    fn any_other_name_has_no_date() {
        for name in [
            "screenshot.png",
            "2026-10-07.png",
            "2026-13-07_18.32.11.png",
            "2026-10-07_25.32.11.png",
            "2026-10-07_18.32.11x.png",
            "2026-1a-07_18.32.11.png",
            "",
        ] {
            assert_eq!(Taken::from_name(name), None, "{name}");
        }
    }

    #[test]
    fn dates_order_as_they_happened() {
        let earlier = Taken::from_name("2026-10-07_18.32.11.png").unwrap();
        let later = Taken::from_name("2026-10-07_18.32.12.png").unwrap();
        let next_year = Taken::from_name("2027-01-01_00.00.00.png").unwrap();
        assert!(earlier < later && later < next_year);
    }

    #[test]
    fn only_a_plain_picture_name_is_one() {
        assert!(is_picture_name("2026-10-07_18.32.11.png"));
        assert!(is_picture_name("shot.JPG"));
        assert!(is_picture_name("a picture.jpeg"));
        for name in [
            "notes.txt",
            "mods/x.png",
            "..\\x.png",
            "..",
            ".hidden.png",
            "C:x.png",
            "C:\\x.png",
            "a.png:b.png",
            "png",
            "",
        ] {
            assert!(!is_picture_name(name), "{name}");
        }
    }

    #[test]
    fn media_type_follows_the_extension() {
        assert_eq!(media_type("x.png"), "image/png");
        assert_eq!(media_type("x.PNG"), "image/png");
        assert_eq!(media_type("x.jpg"), "image/jpeg");
        assert_eq!(media_type("x.jpeg"), "image/jpeg");
    }
}
