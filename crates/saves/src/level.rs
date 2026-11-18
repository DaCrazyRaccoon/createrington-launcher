use std::{
    io::{self, Read, Write},
    ops::Range,
};

use flate2::{read::GzDecoder, write::GzEncoder, Compression};
use launcher_nbt::{modified_utf8, NbtError, Reader, BYTE, COMPOUND, INT, LONG, STRING};

const MAX_UNPACKED: u64 = 64 * 1024 * 1024;
/// The longest name the game's own world screens take.
pub(crate) const MAX_NAME_CHARS: usize = 32;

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
pub(crate) enum RenameError {
    #[error(transparent)]
    Nbt(#[from] NbtError),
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
    let mut reader = Reader::at_root(bytes)?;
    reader.skip_string()?;
    let mut level = Level::default();
    while let Some((kind, name)) = reader.entry()? {
        if kind == COMPOUND && name == "Data" {
            data(&mut reader, &mut level)?;
            return Ok(level);
        }
        reader.skip(kind, 1)?;
    }
    Ok(level)
}

/// The same file with another world name, every other byte as it was.
pub(crate) fn renamed(bytes: &[u8], name: &str) -> Result<Vec<u8>, RenameError> {
    let span = read(bytes)?.name_span.ok_or(RenameError::NoName)?;
    let encoded = modified_utf8(name);
    let length = u16::try_from(encoded.len()).map_err(|_| RenameError::LongName)?;
    let mut out = Vec::with_capacity(bytes.len() + encoded.len());
    out.extend_from_slice(&bytes[..span.start]);
    out.extend_from_slice(&length.to_be_bytes());
    out.extend_from_slice(&encoded);
    out.extend_from_slice(&bytes[span.end..]);
    Ok(out)
}

fn data(reader: &mut Reader, level: &mut Level) -> Result<(), NbtError> {
    while let Some((kind, name)) = reader.entry()? {
        match (kind, name.as_str()) {
            (STRING, "LevelName") => {
                let start = reader.offset();
                level.name = Some(reader.string()?);
                level.name_span = Some(start..reader.offset());
            }
            (LONG, "LastPlayed") => level.last_played_ms = Some(reader.i64()?),
            (INT, "GameType") => level.game_type = Some(reader.i32()?),
            (BYTE, "hardcore") => level.hardcore = reader.u8()? != 0,
            (BYTE, "allowCommands") => level.cheats = reader.u8()? != 0,
            (COMPOUND, "Version") => {
                while let Some((kind, name)) = reader.entry()? {
                    match (kind, name.as_str()) {
                        (STRING, "Name") => level.version = Some(reader.string()?),
                        _ => reader.skip(kind, 3)?,
                    }
                }
            }
            (LONG, "RandomSeed") => level.seed = Some(reader.i64()?),
            (COMPOUND, "WorldGenSettings") => {
                while let Some((kind, name)) = reader.entry()? {
                    match (kind, name.as_str()) {
                        (LONG, "seed") => level.seed = Some(reader.i64()?),
                        _ => reader.skip(kind, 3)?,
                    }
                }
            }
            (COMPOUND, "difficulty_settings") => {
                while let Some((kind, name)) = reader.entry()? {
                    match (kind, name.as_str()) {
                        (BYTE, "hardcore") => level.hardcore |= reader.u8()? != 0,
                        _ => reader.skip(kind, 3)?,
                    }
                }
            }
            _ => reader.skip(kind, 2)?,
        }
    }
    Ok(())
}

#[cfg(test)]
pub(crate) mod tests {
    use launcher_nbt::{END, LIST};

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
        assert_eq!(renamed(&bytes, "x"), Err(RenameError::NoName));
    }

    #[test]
    fn the_gzip_round_trip_keeps_the_bytes() {
        let bytes = level_dat("World");
        assert_eq!(unpack(&pack(&bytes).unwrap()).unwrap(), bytes);
        assert!(unpack(b"not gzip").is_err());
    }
}
