use std::{
    io::{self, Read, Write},
    ops::Range,
};

use flate2::{read::GzDecoder, write::GzEncoder, Compression};

const MAX_LENGTH: usize = 16 * 1024 * 1024;
const MAX_UNPACKED: u64 = 64 * 1024 * 1024;
/// How deep lists and compounds may nest, as the game limits it.
const MAX_DEPTH: usize = 512;
/// The longest name the game's own world screens take.
pub(crate) const MAX_NAME_CHARS: usize = 32;

const END: u8 = 0;
const BYTE: u8 = 1;
const INT: u8 = 3;
const LONG: u8 = 4;
const STRING: u8 = 8;
const LIST: u8 = 9;
const COMPOUND: u8 = 10;

/// What the page shows of a world, read from the `Data` compound of its `level.dat`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Level {
    pub(crate) name: Option<String>,
    pub(crate) last_played_ms: Option<i64>,
    pub(crate) game_type: Option<i32>,
    pub(crate) hardcore: bool,
    pub(crate) cheats: bool,
    pub(crate) version: Option<String>,
    pub(crate) seed: Option<i64>,
    name_span: Option<Range<usize>>,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NbtError {
    #[error("the file ends before its data does")]
    Truncated,
    #[error("tag type {0} is not known")]
    UnknownTag(u8),
    #[error("a length in the file is out of bounds")]
    BadLength,
    #[error("the file does not start with a compound")]
    NoRoot,
    #[error("the file nests deeper than {MAX_DEPTH} levels")]
    TooDeep,
    #[error("the file names no world")]
    NoName,
    #[error("the name is too long for the file")]
    LongName,
}

/// The bytes of a gzipped `level.dat`, unpacked, refusing what unpacks past a sane size.
pub(crate) fn unpack(packed: &[u8]) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    GzDecoder::new(packed)
        .take(MAX_UNPACKED + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_UNPACKED {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "level.dat unpacks too large",
        ));
    }
    Ok(bytes)
}

pub(crate) fn pack(bytes: &[u8]) -> io::Result<Vec<u8>> {
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(bytes)?;
    encoder.finish()
}

/// Reads the fields the page shows, skipping everything else in the file.
pub(crate) fn read(bytes: &[u8]) -> Result<Level, NbtError> {
    let mut reader = Reader { bytes, at: 0 };
    if reader.u8()? != COMPOUND {
        return Err(NbtError::NoRoot);
    }
    reader.skip_string()?;
    let mut level = Level::default();
    while let Some((kind, name)) = reader.entry()? {
        if kind == COMPOUND && name == "Data" {
            reader.data(&mut level)?;
            return Ok(level);
        }
        reader.skip(kind, 1)?;
    }
    Ok(level)
}

/// The same file with another world name, every other byte as it was.
pub(crate) fn renamed(bytes: &[u8], name: &str) -> Result<Vec<u8>, NbtError> {
    let span = read(bytes)?.name_span.ok_or(NbtError::NoName)?;
    let encoded = modified_utf8(name);
    let length = u16::try_from(encoded.len()).map_err(|_| NbtError::LongName)?;
    let mut out = Vec::with_capacity(bytes.len() + encoded.len());
    out.extend_from_slice(&bytes[..span.start]);
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(&encoded);
    out.extend_from_slice(&bytes[span.end..]);
    Ok(out)
}

/// Java's modified UTF-8, which the game writes strings in: NUL as two bytes, characters outside the basic plane as two three-byte halves.
fn modified_utf8(text: &str) -> Vec<u8> {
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

fn from_modified_utf8(bytes: &[u8]) -> String {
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
        } else {
            units.push(0xfffd);
            at += 1;
        }
    }
    String::from_utf16_lossy(&units)
}

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, count: usize) -> Result<&[u8], NbtError> {
        let end = self.at.checked_add(count).ok_or(NbtError::BadLength)?;
        let taken = self.bytes.get(self.at..end).ok_or(NbtError::Truncated)?;
        self.at = end;
        Ok(taken)
    }

    fn u8(&mut self) -> Result<u8, NbtError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, NbtError> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn i32(&mut self) -> Result<i32, NbtError> {
        let bytes = self.take(4)?;
        Ok(i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn i64(&mut self) -> Result<i64, NbtError> {
        let bytes = self.take(8)?;
        let mut array = [0u8; 8];
        array.copy_from_slice(bytes);
        Ok(i64::from_be_bytes(array))
    }

    fn length(&mut self) -> Result<usize, NbtError> {
        let length = usize::try_from(self.i32()?).map_err(|_| NbtError::BadLength)?;
        if length > MAX_LENGTH {
            return Err(NbtError::BadLength);
        }
        Ok(length)
    }

    fn string(&mut self) -> Result<String, NbtError> {
        let length = usize::from(self.u16()?);
        Ok(from_modified_utf8(self.take(length)?))
    }

    fn skip_string(&mut self) -> Result<(), NbtError> {
        let length = usize::from(self.u16()?);
        self.take(length).map(drop)
    }

    fn entry(&mut self) -> Result<Option<(u8, String)>, NbtError> {
        let kind = self.u8()?;
        if kind == END {
            return Ok(None);
        }
        Ok(Some((kind, self.string()?)))
    }

    fn skip(&mut self, kind: u8, depth: usize) -> Result<(), NbtError> {
        if depth >= MAX_DEPTH && (kind == LIST || kind == COMPOUND) {
            return Err(NbtError::TooDeep);
        }
        match kind {
            1..=6 => self.take(fixed_size(kind)).map(drop),
            7 => {
                let length = self.length()?;
                self.take(length).map(drop)
            }
            STRING => self.skip_string(),
            LIST => {
                let item = self.u8()?;
                let count = self.length()?;
                if (1..=6).contains(&item) {
                    let size = count
                        .checked_mul(fixed_size(item))
                        .ok_or(NbtError::BadLength)?;
                    return self.take(size).map(drop);
                }
                if item == END {
                    return Ok(());
                }
                for _ in 0..count {
                    self.skip(item, depth + 1)?;
                }
                Ok(())
            }
            COMPOUND => {
                while let Some((kind, _)) = self.entry()? {
                    self.skip(kind, depth + 1)?;
                }
                Ok(())
            }
            11 | 12 => {
                let count = self.length()?;
                let size = count
                    .checked_mul(if kind == 11 { 4 } else { 8 })
                    .ok_or(NbtError::BadLength)?;
                self.take(size).map(drop)
            }
            other => Err(NbtError::UnknownTag(other)),
        }
    }

    fn data(&mut self, level: &mut Level) -> Result<(), NbtError> {
        while let Some((kind, name)) = self.entry()? {
            match (kind, name.as_str()) {
                (STRING, "LevelName") => {
                    let start = self.at;
                    level.name = Some(self.string()?);
                    level.name_span = Some(start..self.at);
                }
                (LONG, "LastPlayed") => level.last_played_ms = Some(self.i64()?),
                (INT, "GameType") => level.game_type = Some(self.i32()?),
                (BYTE, "hardcore") => level.hardcore = self.u8()? != 0,
                (BYTE, "allowCommands") => level.cheats = self.u8()? != 0,
                (COMPOUND, "Version") => {
                    while let Some((kind, name)) = self.entry()? {
                        match (kind, name.as_str()) {
                            (STRING, "Name") => level.version = Some(self.string()?),
                            _ => self.skip(kind, 3)?,
                        }
                    }
                }
                (LONG, "RandomSeed") => level.seed = Some(self.i64()?),
                (COMPOUND, "WorldGenSettings") => {
                    while let Some((kind, name)) = self.entry()? {
                        match (kind, name.as_str()) {
                            (LONG, "seed") => level.seed = Some(self.i64()?),
                            _ => self.skip(kind, 3)?,
                        }
                    }
                }
                (COMPOUND, "difficulty_settings") => {
                    while let Some((kind, name)) = self.entry()? {
                        match (kind, name.as_str()) {
                            (BYTE, "hardcore") => level.hardcore |= self.u8()? != 0,
                            _ => self.skip(kind, 3)?,
                        }
                    }
                }
                _ => self.skip(kind, 2)?,
            }
        }
        Ok(())
    }
}

fn fixed_size(kind: u8) -> usize {
    match kind {
        1 => 1,
        2 => 2,
        3 | 5 => 4,
        _ => 8,
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn string(text: &str) -> Vec<u8> {
        let encoded = modified_utf8(text);
        let mut bytes = (encoded.len() as u16).to_be_bytes().to_vec();
        bytes.extend(encoded);
        bytes
    }

    fn entry(kind: u8, name: &str, payload: &[u8]) -> Vec<u8> {
        let mut bytes = vec![kind];
        bytes.extend(string(name));
        bytes.extend_from_slice(payload);
        bytes
    }

    /// A `level.dat` as the game writes it, unpacked, with a player compound around the fields so they have to be found.
    pub(crate) fn level_dat(name: &str) -> Vec<u8> {
        let mut version = entry(3, "Id", &4189i32.to_be_bytes());
        version.extend(entry(STRING, "Name", &string("1.21.1")));
        version.push(END);
        let mut player = entry(LIST, "Pos", &[6, 0, 0, 0, 3]);
        player.extend([0u8; 24]);
        player.extend(entry(7, "Seed", &[0, 0, 0, 2, 9, 9]));
        player.extend(entry(11, "UUID", &[0, 0, 0, 1, 1, 2, 3, 4]));
        player.push(END);
        let mut settings = entry(COMPOUND, "dimensions", &[END]);
        settings.extend(entry(
            LONG,
            "seed",
            &(-4_172_144_997_902_289_642i64).to_be_bytes(),
        ));
        settings.extend(entry(BYTE, "generate_features", &[1]));
        settings.push(END);
        let mut data = entry(COMPOUND, "Player", &player);
        data.extend(entry(COMPOUND, "WorldGenSettings", &settings));
        data.extend(entry(STRING, "LevelName", &string(name)));
        data.extend(entry(INT, "GameType", &1i32.to_be_bytes()));
        data.extend(entry(BYTE, "hardcore", &[0]));
        data.extend(entry(BYTE, "allowCommands", &[1]));
        data.extend(entry(
            LONG,
            "LastPlayed",
            &1_761_400_000_000i64.to_be_bytes(),
        ));
        data.extend(entry(COMPOUND, "Version", &version));
        data.push(END);
        let mut bytes = vec![COMPOUND, 0, 0];
        bytes.extend(entry(COMPOUND, "Data", &data));
        bytes.push(END);
        bytes
    }

    #[test]
    fn the_fields_of_the_data_compound_are_read_past_the_player() {
        let level = read(&level_dat("Rails 'n Sails base")).unwrap();
        assert_eq!(level.name.as_deref(), Some("Rails 'n Sails base"));
        assert_eq!(level.last_played_ms, Some(1_761_400_000_000));
        assert_eq!(level.game_type, Some(1));
        assert!(!level.hardcore);
        assert!(level.cheats);
        assert_eq!(level.version.as_deref(), Some("1.21.1"));
        assert_eq!(level.seed, Some(-4_172_144_997_902_289_642));
    }

    #[test]
    fn hardcore_is_also_read_where_newer_versions_keep_it() {
        let mut settings = entry(BYTE, "hardcore", &[1]);
        settings.push(END);
        let mut data = entry(COMPOUND, "difficulty_settings", &settings);
        data.push(END);
        let mut bytes = vec![COMPOUND, 0, 0];
        bytes.extend(entry(COMPOUND, "Data", &data));
        bytes.push(END);
        assert!(read(&bytes).unwrap().hardcore);
    }

    #[test]
    fn the_seed_of_a_world_from_before_1_16_is_read_where_it_kept_it() {
        let mut data = entry(LONG, "RandomSeed", &42i64.to_be_bytes());
        data.push(END);
        let mut bytes = vec![COMPOUND, 0, 0];
        bytes.extend(entry(COMPOUND, "Data", &data));
        bytes.push(END);
        assert_eq!(read(&bytes).unwrap().seed, Some(42));
    }

    #[test]
    fn a_rename_changes_the_name_and_no_other_byte() {
        let before = level_dat("Old");
        let after = renamed(&before, "Base \u{1F3E0} n\u{0}o").unwrap();
        let level = read(&after).unwrap();
        assert_eq!(level.name.as_deref(), Some("Base \u{1F3E0} n\u{0}o"));
        assert_eq!(level.version.as_deref(), Some("1.21.1"));
        assert_eq!(level.last_played_ms, Some(1_761_400_000_000));
        let back = renamed(&after, "Old").unwrap();
        assert_eq!(back, before);
    }

    #[test]
    fn modified_utf8_writes_nul_and_astral_characters_the_java_way() {
        assert_eq!(modified_utf8("a\u{0}"), [b'a', 0xc0, 0x80]);
        assert_eq!(modified_utf8("\u{1F3E0}").len(), 6);
        assert_eq!(
            from_modified_utf8(&modified_utf8("é \u{1F3E0}")),
            "é \u{1F3E0}"
        );
        assert_eq!(from_modified_utf8(&[0xff, b'a']), "\u{fffd}a");
    }

    #[test]
    fn broken_files_are_refused_and_never_read_past_their_end() {
        let whole = level_dat("World");
        for end in 0..whole.len() - 1 {
            assert!(read(&whole[..end]).is_err(), "cut at {end}");
        }
        assert_eq!(read(&[8, 0, 0]), Err(NbtError::NoRoot));
        let mut unknown = vec![COMPOUND, 0, 0];
        unknown.extend(entry(13, "x", &[]));
        assert_eq!(read(&unknown), Err(NbtError::UnknownTag(13)));
    }

    #[test]
    fn a_file_that_nests_without_end_is_refused_before_the_stack_runs_out() {
        let mut bytes = vec![COMPOUND, 0, 0, LIST, 0, 1, b'x'];
        for _ in 0..2000 {
            bytes.extend([LIST, 0, 0, 0, 1]);
        }
        assert_eq!(read(&bytes), Err(NbtError::TooDeep));
    }

    #[test]
    fn a_file_without_a_name_cannot_be_renamed() {
        let bytes = vec![COMPOUND, 0, 0, END];
        assert_eq!(renamed(&bytes, "x"), Err(NbtError::NoName));
    }

    #[test]
    fn the_gzip_round_trip_keeps_the_bytes() {
        let bytes = level_dat("World");
        assert_eq!(unpack(&pack(&bytes).unwrap()).unwrap(), bytes);
        assert!(unpack(b"not gzip").is_err());
    }
}
