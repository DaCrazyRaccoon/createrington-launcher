/// The text as Java's modified UTF-8, the way the game writes every string of a file.
pub fn modified_utf8(text: &str) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    for unit in text.encode_utf16() {
        match unit {
            0x0001..=0x007f => out.push(unit as u8),
            0x0000 | 0x0080..=0x07ff => {
                out.push(0xc0 | (unit >> 6) as u8);
                out.push(0x80 | (unit & 0x3f) as u8);
            }
            _ => {
                out.push(0xe0 | (unit >> 12) as u8);
                out.push(0x80 | ((unit >> 6) & 0x3f) as u8);
                out.push(0x80 | (unit & 0x3f) as u8);
            }
        }
    }
    out
}

pub(crate) fn from_modified_utf8(bytes: &[u8]) -> String {
    let mut units = Vec::with_capacity(bytes.len());
    let mut at = 0;
    while at < bytes.len() {
        let first = u16::from(bytes[at]);
        let continuation = |offset: usize| {
            bytes
                .get(at + offset)
                .filter(|byte| *byte & 0xc0 == 0x80)
                .map(|byte| u16::from(byte & 0x3f))
        };
        if first & 0x80 == 0 {
            units.push(first);
            at += 1;
        } else if first & 0xe0 == 0xc0 {
            match continuation(1) {
                Some(second) => {
                    units.push(((first & 0x1f) << 6) | second);
                    at += 2;
                }
                None => {
                    units.push(0xfffd);
                    at += 1;
                }
            }
        } else if first & 0xf0 == 0xe0 {
            match (continuation(1), continuation(2)) {
                (Some(second), Some(third)) => {
                    units.push(((first & 0x0f) << 12) | (second << 6) | third);
                    at += 3;
                }
                _ => {
                    units.push(0xfffd);
                    at += 1;
                }
            }
        } else if first & 0xf8 == 0xf0 {
            match (continuation(1), continuation(2), continuation(3)) {
                (Some(second), Some(third), Some(fourth)) => {
                    let point = (u32::from(first & 0x07) << 18)
                        | (u32::from(second) << 12)
                        | (u32::from(third) << 6)
                        | u32::from(fourth);
                    match char::from_u32(point) {
                        Some(character) => {
                            units.extend_from_slice(character.encode_utf16(&mut [0; 2]));
                        }
                        None => units.push(0xfffd),
                    }
                    at += 4;
                }
                _ => {
                    units.push(0xfffd);
                    at += 1;
                }
            }
        } else {
            units.push(0xfffd);
            at += 1;
        }
    }
    String::from_utf16_lossy(&units)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nul_and_astral_characters_are_written_the_java_way() {
        assert_eq!(modified_utf8("a\u{0}"), [b'a', 0xc0, 0x80]);
        assert_eq!(modified_utf8("\u{1F3E0}").len(), 6);
        assert_eq!(
            from_modified_utf8(&modified_utf8("é \u{1F3E0}")),
            "é \u{1F3E0}"
        );
    }

    #[test]
    fn plain_utf8_from_a_tool_that_is_not_java_reads_the_same() {
        let text = "Rails 'n Sails é \u{1F3E0}";
        assert_eq!(from_modified_utf8(text.as_bytes()), text);
        assert_eq!(from_modified_utf8(&[0xf0, 0x9f, b'a']), "\u{fffd}\u{fffd}a");
    }

    #[test]
    fn bytes_that_are_no_text_become_replacement_characters() {
        assert_eq!(from_modified_utf8(&[0xff, b'a']), "\u{fffd}a");
        assert_eq!(from_modified_utf8(&[0xc3]), "\u{fffd}");
        assert_eq!(from_modified_utf8(&[0xe2, 0x82]), "\u{fffd}\u{fffd}");
    }
}
