use std::collections::BTreeMap;

use launcher_nbt::{
    NbtError, Reader, BYTE, BYTE_ARRAY, COMPOUND, DOUBLE, FLOAT, INT, INT_ARRAY, LIST, LONG,
    LONG_ARRAY, MAX_DEPTH, SHORT, STRING,
};

/// One value of the game's named binary tag format, enough to read the files the game writes about itself.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Tag {
    Byte(i8),
    Short(i16),
    Int(i32),
    Long(i64),
    Float(f32),
    Double(f64),
    ByteArray(Vec<u8>),
    String(String),
    List(Vec<Tag>),
    Compound(BTreeMap<String, Tag>),
    IntArray(Vec<i32>),
    LongArray(Vec<i64>),
}

impl Tag {
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(text) => Some(text),
            _ => None,
        }
    }

    pub(crate) fn as_byte(&self) -> Option<i8> {
        match self {
            Self::Byte(value) => Some(*value),
            _ => None,
        }
    }

    pub(crate) fn as_list(&self) -> Option<&[Tag]> {
        match self {
            Self::List(items) => Some(items),
            _ => None,
        }
    }

    pub(crate) fn as_compound(&self) -> Option<&BTreeMap<String, Tag>> {
        match self {
            Self::Compound(entries) => Some(entries),
            _ => None,
        }
    }
}

/// Why a file is not a server list the launcher reads.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum FormatError {
    #[error(transparent)]
    Nbt(#[from] NbtError),
    #[error("the file is compressed")]
    Compressed,
}

/// Reads an uncompressed file: its root compound with the name it carries.
pub(crate) fn read(bytes: &[u8]) -> Result<(String, Tag), FormatError> {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        return Err(FormatError::Compressed);
    }
    let mut reader = Reader::at_root(bytes)?;
    let name = reader.string()?;
    let root = payload(&mut reader, COMPOUND, 0)?;
    Ok((name, root))
}

fn payload(reader: &mut Reader, kind: u8, depth: usize) -> Result<Tag, NbtError> {
    if depth >= MAX_DEPTH && (kind == LIST || kind == COMPOUND) {
        return Err(NbtError::TooDeep);
    }
    Ok(match kind {
        BYTE => Tag::Byte(reader.u8()? as i8),
        SHORT => Tag::Short(reader.i16()?),
        INT => Tag::Int(reader.i32()?),
        LONG => Tag::Long(reader.i64()?),
        FLOAT => Tag::Float(reader.f32()?),
        DOUBLE => Tag::Double(reader.f64()?),
        BYTE_ARRAY => {
            let length = reader.length()?;
            Tag::ByteArray(reader.take(length)?.to_vec())
        }
        STRING => Tag::String(reader.string()?),
        LIST => {
            let (item_kind, length) = reader.list_header()?;
            let mut items = Vec::new();
            for _ in 0..length {
                items.push(payload(reader, item_kind, depth + 1)?);
            }
            Tag::List(items)
        }
        COMPOUND => {
            let mut entries = BTreeMap::new();
            while let Some((item_kind, name)) = reader.entry()? {
                entries.insert(name, payload(reader, item_kind, depth + 1)?);
            }
            Tag::Compound(entries)
        }
        INT_ARRAY => {
            let length = reader.length()?;
            let mut items = Vec::with_capacity(length.min(1024));
            for _ in 0..length {
                items.push(reader.i32()?);
            }
            Tag::IntArray(items)
        }
        LONG_ARRAY => {
            let length = reader.length()?;
            let mut items = Vec::with_capacity(length.min(1024));
            for _ in 0..length {
                items.push(reader.i64()?);
            }
            Tag::LongArray(items)
        }
        other => return Err(NbtError::UnknownTag(other)),
    })
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn string(text: &str) -> Vec<u8> {
        let encoded = launcher_nbt::modified_utf8(text);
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

    #[test]
    fn every_kind_of_tag_is_read_in_a_compound() {
        let mut file = vec![10];
        file.extend(string("root"));
        file.extend(entry(1, "byte", &[0xff]));
        file.extend(entry(2, "short", &[0x01, 0x02]));
        file.extend(entry(3, "int", &[0, 0, 0, 7]));
        file.extend(entry(4, "long", &[0, 0, 0, 0, 0, 0, 0, 9]));
        file.extend(entry(5, "float", &1.5f32.to_bits().to_be_bytes()));
        file.extend(entry(6, "double", &2.5f64.to_bits().to_be_bytes()));
        file.extend(entry(7, "bytes", &[0, 0, 0, 2, 0xaa, 0xbb]));
        file.extend(entry(8, "text", &string("Rails 'n Sails")));
        let mut list = vec![8, 0, 0, 0, 2];
        list.extend(string("a"));
        list.extend(string("b"));
        file.extend(entry(9, "list", &list));
        let mut inner = entry(1, "flag", &[1]);
        inner.push(0);
        file.extend(entry(10, "inner", &inner));
        file.extend(entry(11, "ints", &[0, 0, 0, 1, 0, 0, 0, 5]));
        file.extend(entry(12, "longs", &[0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 6]));
        file.push(0);

        let (name, root) = read(&file).unwrap();
        assert_eq!(name, "root");
        let entries = root.as_compound().unwrap();
        assert_eq!(entries["byte"], Tag::Byte(-1));
        assert_eq!(entries["short"], Tag::Short(0x0102));
        assert_eq!(entries["int"], Tag::Int(7));
        assert_eq!(entries["long"], Tag::Long(9));
        assert_eq!(entries["float"], Tag::Float(1.5));
        assert_eq!(entries["double"], Tag::Double(2.5));
        assert_eq!(entries["bytes"], Tag::ByteArray(vec![0xaa, 0xbb]));
        assert_eq!(entries["text"].as_str(), Some("Rails 'n Sails"));
        assert_eq!(
            entries["list"],
            Tag::List(vec![Tag::String("a".into()), Tag::String("b".into())])
        );
        assert_eq!(
            entries["inner"].as_compound().unwrap()["flag"].as_byte(),
            Some(1)
        );
        assert_eq!(entries["ints"], Tag::IntArray(vec![5]));
        assert_eq!(entries["longs"], Tag::LongArray(vec![6]));
    }

    #[test]
    fn broken_files_are_refused_and_never_read_past_their_end() {
        let mut file = vec![10];
        file.extend(string("root"));
        file.extend(entry(8, "text", &string("abc")));
        file.push(0);
        assert_eq!(
            read(&file[..file.len() - 3]),
            Err(NbtError::Truncated.into())
        );
        assert_eq!(read(&[0x1f, 0x8b, 0x08]), Err(FormatError::Compressed));
        assert_eq!(read(&[8, 0, 0]), Err(NbtError::NoRoot.into()));
        assert_eq!(read(&[]), Err(NbtError::Truncated.into()));

        let mut unknown = vec![10];
        unknown.extend(string(""));
        unknown.extend(entry(13, "x", &[]));
        assert_eq!(read(&unknown), Err(NbtError::UnknownTag(13).into()));

        let mut huge = vec![10];
        huge.extend(string(""));
        huge.extend(entry(7, "bytes", &[0x7f, 0xff, 0xff, 0xff]));
        assert_eq!(read(&huge), Err(NbtError::BadLength.into()));
    }

    #[test]
    fn a_file_that_nests_without_end_is_refused_before_the_stack_runs_out() {
        let mut deep = vec![10];
        deep.extend(string(""));
        deep.push(9);
        deep.extend(string("lists"));
        for _ in 0..MAX_DEPTH + 100 {
            deep.extend([9, 0, 0, 0, 1]);
        }
        deep.extend([1, 0, 0, 0, 0]);
        deep.push(0);
        assert_eq!(read(&deep), Err(NbtError::TooDeep.into()));

        let mut fine = vec![10];
        fine.extend(string(""));
        fine.push(9);
        fine.extend(string("lists"));
        for _ in 0..MAX_DEPTH - 2 {
            fine.extend([9, 0, 0, 0, 1]);
        }
        fine.extend([1, 0, 0, 0, 0]);
        fine.push(0);
        assert!(read(&fine).is_ok());
    }
}
