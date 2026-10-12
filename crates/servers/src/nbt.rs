use std::collections::BTreeMap;

const MAX_LENGTH: usize = 16 * 1024 * 1024;
/// How deep lists and compounds may nest, as the game limits it.
const MAX_DEPTH: usize = 512;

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

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NbtError {
    #[error("the file ends before its data does")]
    Truncated,
    #[error("the file is compressed")]
    Compressed,
    #[error("tag type {0} is not known")]
    UnknownTag(u8),
    #[error("a length in the file is out of bounds")]
    BadLength,
    #[error("the file does not start with a compound")]
    NoRoot,
    #[error("the file nests deeper than {MAX_DEPTH} levels")]
    TooDeep,
}

/// Reads an uncompressed file: its root compound with the name it carries.
pub(crate) fn read(bytes: &[u8]) -> Result<(String, Tag), NbtError> {
    if bytes.starts_with(&[0x1f, 0x8b]) {
        return Err(NbtError::Compressed);
    }
    let mut reader = Reader { bytes, at: 0 };
    let kind = reader.u8()?;
    if kind != 10 {
        return Err(NbtError::NoRoot);
    }
    let name = reader.string()?;
    let root = reader.payload(kind, 0)?;
    Ok((name, root))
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

    fn i16(&mut self) -> Result<i16, NbtError> {
        let bytes = self.take(2)?;
        Ok(i16::from_be_bytes([bytes[0], bytes[1]]))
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
        let length = usize::from(self.i16()? as u16);
        let bytes = self.take(length)?;
        Ok(String::from_utf8_lossy(bytes).into_owned())
    }

    fn payload(&mut self, kind: u8, depth: usize) -> Result<Tag, NbtError> {
        if depth >= MAX_DEPTH && (kind == 9 || kind == 10) {
            return Err(NbtError::TooDeep);
        }
        Ok(match kind {
            1 => Tag::Byte(self.u8()? as i8),
            2 => Tag::Short(self.i16()?),
            3 => Tag::Int(self.i32()?),
            4 => Tag::Long(self.i64()?),
            5 => Tag::Float(f32::from_bits(self.i32()? as u32)),
            6 => Tag::Double(f64::from_bits(self.i64()? as u64)),
            7 => {
                let length = self.length()?;
                Tag::ByteArray(self.take(length)?.to_vec())
            }
            8 => Tag::String(self.string()?),
            9 => {
                let item_kind = self.u8()?;
                let length = self.length()?;
                let mut items = Vec::new();
                for _ in 0..length {
                    items.push(self.payload(item_kind, depth + 1)?);
                }
                Tag::List(items)
            }
            10 => {
                let mut entries = BTreeMap::new();
                loop {
                    let item_kind = self.u8()?;
                    if item_kind == 0 {
                        break;
                    }
                    let name = self.string()?;
                    entries.insert(name, self.payload(item_kind, depth + 1)?);
                }
                Tag::Compound(entries)
            }
            11 => {
                let length = self.length()?;
                let mut items = Vec::with_capacity(length.min(1024));
                for _ in 0..length {
                    items.push(self.i32()?);
                }
                Tag::IntArray(items)
            }
            12 => {
                let length = self.length()?;
                let mut items = Vec::with_capacity(length.min(1024));
                for _ in 0..length {
                    items.push(self.i64()?);
                }
                Tag::LongArray(items)
            }
            other => return Err(NbtError::UnknownTag(other)),
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn string(text: &str) -> Vec<u8> {
        let mut bytes = (text.len() as u16).to_be_bytes().to_vec();
        bytes.extend_from_slice(text.as_bytes());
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
        assert_eq!(read(&file[..file.len() - 3]), Err(NbtError::Truncated));
        assert_eq!(read(&[0x1f, 0x8b, 0x08]), Err(NbtError::Compressed));
        assert_eq!(read(&[8, 0, 0]), Err(NbtError::NoRoot));
        assert_eq!(read(&[]), Err(NbtError::Truncated));

        let mut unknown = vec![10];
        unknown.extend(string(""));
        unknown.extend(entry(13, "x", &[]));
        assert_eq!(read(&unknown), Err(NbtError::UnknownTag(13)));

        let mut huge = vec![10];
        huge.extend(string(""));
        huge.extend(entry(7, "bytes", &[0x7f, 0xff, 0xff, 0xff]));
        assert_eq!(read(&huge), Err(NbtError::BadLength));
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
        assert_eq!(read(&deep), Err(NbtError::TooDeep));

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
