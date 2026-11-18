use launcher_nbt::{
    number_size, NbtError, Reader, BYTE, BYTE_ARRAY, COMPOUND, DOUBLE, END, INT_ARRAY, LIST,
    LONG_ARRAY, MAX_DEPTH, MAX_LENGTH, STRING,
};

/// One tag. Numbers and arrays keep their bytes as the file holds them, strings their modified UTF-8.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Tag {
    /// A byte, short, int, long, float or double: its kind and its big-endian bytes.
    Number(u8, Vec<u8>),
    /// A byte, int or long array: its kind, its length and its bytes.
    Array(u8, i32, Vec<u8>),
    String(Vec<u8>),
    /// The kind of its items and the items.
    List(u8, Vec<Tag>),
    /// The named tags in the order of the file.
    Compound(Vec<(Vec<u8>, Tag)>),
}

impl Tag {
    fn kind(&self) -> u8 {
        match self {
            Self::Number(kind, _) | Self::Array(kind, _, _) => *kind,
            Self::String(_) => STRING,
            Self::List(..) => LIST,
            Self::Compound(_) => COMPOUND,
        }
    }

    /// The tag a compound holds under `name`.
    pub(crate) fn get(&self, name: &str) -> Option<&Tag> {
        match self {
            Self::Compound(entries) => entries
                .iter()
                .find(|(key, _)| key == name.as_bytes())
                .map(|(_, tag)| tag),
            _ => None,
        }
    }

    /// As `get`, to change it.
    pub(crate) fn get_mut(&mut self, name: &str) -> Option<&mut Tag> {
        match self {
            Self::Compound(entries) => entries
                .iter_mut()
                .find(|(key, _)| key == name.as_bytes())
                .map(|(_, tag)| tag),
            _ => None,
        }
    }

    /// The text of a string tag, when it is plain UTF-8.
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            Self::String(bytes) => std::str::from_utf8(bytes).ok(),
            _ => None,
        }
    }
}

/// Reads a file's root compound and its name.
pub(crate) fn read(bytes: &[u8]) -> Result<(Vec<u8>, Tag), NbtError> {
    let mut reader = Reader::at_root(bytes)?;
    let name = reader.string_bytes()?.to_vec();
    let root = payload(&mut reader, COMPOUND, 0)?;
    Ok((name, root))
}

/// Writes a root compound under its name, as `read` read it.
pub(crate) fn write(name: &[u8], root: &Tag) -> Vec<u8> {
    let mut out = vec![COMPOUND];
    put_string(&mut out, name);
    put_payload(&mut out, root);
    out
}

fn count(reader: &mut Reader) -> Result<(i32, usize), NbtError> {
    let length = reader.i32()?;
    let count = usize::try_from(length.max(0)).map_err(|_| NbtError::BadLength)?;
    Ok((length, count))
}

fn payload(reader: &mut Reader, kind: u8, depth: usize) -> Result<Tag, NbtError> {
    if depth >= MAX_DEPTH {
        return Err(NbtError::TooDeep);
    }
    Ok(match kind {
        BYTE..=DOUBLE => Tag::Number(kind, reader.take(number_size(kind))?.to_vec()),
        BYTE_ARRAY | INT_ARRAY | LONG_ARRAY => {
            let (length, count) = count(reader)?;
            let size = count
                .checked_mul(array_item_size(kind))
                .filter(|size| *size <= MAX_LENGTH)
                .ok_or(NbtError::BadLength)?;
            Tag::Array(kind, length, reader.take(size)?.to_vec())
        }
        STRING => Tag::String(reader.string_bytes()?.to_vec()),
        LIST => {
            let item = reader.u8()?;
            let (_, count) = count(reader)?;
            if count > MAX_LENGTH {
                return Err(NbtError::BadLength);
            }
            if count > 0 && !(BYTE..=LONG_ARRAY).contains(&item) {
                return Err(NbtError::UnknownTag(item));
            }
            let mut items = Vec::with_capacity(count.min(4096));
            for _ in 0..count {
                items.push(payload(reader, item, depth + 1)?);
            }
            Tag::List(item, items)
        }
        COMPOUND => {
            let mut entries = Vec::new();
            loop {
                let entry = reader.u8()?;
                if entry == END {
                    break;
                }
                let name = reader.string_bytes()?.to_vec();
                entries.push((name, payload(reader, entry, depth + 1)?));
            }
            Tag::Compound(entries)
        }
        other => return Err(NbtError::UnknownTag(other)),
    })
}

fn array_item_size(kind: u8) -> usize {
    match kind {
        BYTE_ARRAY => 1,
        INT_ARRAY => 4,
        _ => 8,
    }
}

fn put_string(out: &mut Vec<u8>, bytes: &[u8]) {
    let length = u16::try_from(bytes.len()).unwrap_or(u16::MAX);
    out.extend(length.to_be_bytes());
    out.extend(&bytes[..usize::from(length)]);
}

fn put_payload(out: &mut Vec<u8>, tag: &Tag) {
    match tag {
        Tag::Number(_, bytes) => out.extend(bytes),
        Tag::Array(_, length, bytes) => {
            out.extend(length.to_be_bytes());
            out.extend(bytes);
        }
        Tag::String(bytes) => put_string(out, bytes),
        Tag::List(item, items) => {
            out.push(*item);
            let length = i32::try_from(items.len()).unwrap_or(i32::MAX);
            out.extend(length.to_be_bytes());
            for item in items {
                put_payload(out, item);
            }
        }
        Tag::Compound(entries) => {
            for (name, entry) in entries {
                out.push(entry.kind());
                put_string(out, name);
                put_payload(out, entry);
            }
            out.push(END);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structure::{tests::structure_nbt, unpack};

    #[test]
    fn a_file_is_written_back_byte_for_byte() {
        let bytes = unpack(&structure_nbt()).unwrap();
        let (name, root) = read(&bytes).unwrap();
        assert_eq!(write(&name, &root), bytes);
        assert!(root.get("palette").is_some());
        assert_eq!(read(&[8, 0, 0]).unwrap_err(), NbtError::NoRoot);
        assert_eq!(read(&[10, 0, 0, 1, 0]).unwrap_err(), NbtError::Truncated);
    }

    #[test]
    #[ignore = "reads real schematics: set LAUNCHER_LIVE_SCHEMATICS to a schematics folder"]
    fn every_real_schematic_is_written_back_byte_for_byte() {
        let folder = std::env::var("LAUNCHER_LIVE_SCHEMATICS")
            .expect("set LAUNCHER_LIVE_SCHEMATICS to a schematics folder");
        let mut checked = 0;
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            if path.extension().is_none_or(|ext| ext != "nbt") {
                continue;
            }
            let bytes = unpack(&std::fs::read(&path).unwrap()).unwrap();
            let (name, root) = read(&bytes).unwrap();
            assert!(write(&name, &root) == bytes, "{}", path.display());
            checked += 1;
        }
        assert!(checked > 0);
    }
}
