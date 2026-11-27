use crate::{
    number_size, text::from_modified_utf8, NbtError, BYTE, BYTE_ARRAY, COMPOUND, DOUBLE, END,
    INT_ARRAY, LIST, LONG_ARRAY, MAX_DEPTH, MAX_LENGTH, STRING,
};

/// A cursor over the bytes of an unpacked file. Every read moves it on, and none reads past the end.
#[derive(Debug)]
pub struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl<'a> Reader<'a> {
    /// A reader that stands at the name of the root compound. A file that starts with another tag is refused.
    pub fn at_root(bytes: &'a [u8]) -> Result<Self, NbtError> {
        let mut reader = Self { bytes, at: 0 };
        if reader.u8()? != COMPOUND {
            return Err(NbtError::NoRoot);
        }
        Ok(reader)
    }

    /// How many bytes of the file lie behind the reader.
    pub fn offset(&self) -> usize {
        self.at
    }

    pub fn take(&mut self, count: usize) -> Result<&'a [u8], NbtError> {
        let end = self.at.checked_add(count).ok_or(NbtError::BadLength)?;
        let taken = self.bytes.get(self.at..end).ok_or(NbtError::Truncated)?;
        self.at = end;
        Ok(taken)
    }

    fn array<const N: usize>(&mut self) -> Result<[u8; N], NbtError> {
        let mut array = [0; N];
        array.copy_from_slice(self.take(N)?);
        Ok(array)
    }

    pub fn u8(&mut self) -> Result<u8, NbtError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, NbtError> {
        self.array().map(u16::from_be_bytes)
    }

    pub fn i16(&mut self) -> Result<i16, NbtError> {
        self.array().map(i16::from_be_bytes)
    }

    pub fn i32(&mut self) -> Result<i32, NbtError> {
        self.array().map(i32::from_be_bytes)
    }

    pub fn i64(&mut self) -> Result<i64, NbtError> {
        self.array().map(i64::from_be_bytes)
    }

    pub fn f32(&mut self) -> Result<f32, NbtError> {
        self.array().map(f32::from_be_bytes)
    }

    pub fn f64(&mut self) -> Result<f64, NbtError> {
        self.array().map(f64::from_be_bytes)
    }

    /// The length of a list or an array. A negative one and one over `MAX_LENGTH` are refused, and so is one over the bytes the file has left: every item takes a byte or more.
    pub fn length(&mut self) -> Result<usize, NbtError> {
        let length = usize::try_from(self.i32()?).map_err(|_| NbtError::BadLength)?;
        if length > MAX_LENGTH {
            return Err(NbtError::BadLength);
        }
        if length > self.bytes.len() - self.at {
            return Err(NbtError::Truncated);
        }
        Ok(length)
    }

    /// A string, read from Java's modified UTF-8.
    pub fn string(&mut self) -> Result<String, NbtError> {
        self.string_bytes().map(from_modified_utf8)
    }

    /// A string as the bytes the file holds.
    pub fn string_bytes(&mut self) -> Result<&'a [u8], NbtError> {
        let length = usize::from(self.u16()?);
        self.take(length)
    }

    pub fn skip_string(&mut self) -> Result<(), NbtError> {
        self.string_bytes().map(drop)
    }

    /// The kind and the name of a compound's next tag, `None` at the compound's end.
    pub fn entry(&mut self) -> Result<Option<(u8, String)>, NbtError> {
        let kind = self.u8()?;
        if kind == END {
            return Ok(None);
        }
        Ok(Some((kind, self.string()?)))
    }

    /// The kind of a list's items and how many it holds.
    pub fn list_header(&mut self) -> Result<(u8, usize), NbtError> {
        let item = self.u8()?;
        let count = self.length()?;
        Ok((item, count))
    }

    /// Passes over the payload of a tag of `kind` that lies `depth` lists and compounds deep.
    pub fn skip(&mut self, kind: u8, depth: usize) -> Result<(), NbtError> {
        if depth >= MAX_DEPTH && (kind == LIST || kind == COMPOUND) {
            return Err(NbtError::TooDeep);
        }
        match kind {
            BYTE..=DOUBLE => self.take(number_size(kind)).map(drop),
            BYTE_ARRAY => {
                let length = self.length()?;
                self.take(length).map(drop)
            }
            STRING => self.skip_string(),
            LIST => {
                let (item, count) = self.list_header()?;
                if (BYTE..=DOUBLE).contains(&item) {
                    let size = count
                        .checked_mul(number_size(item))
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
            INT_ARRAY | LONG_ARRAY => {
                let count = self.length()?;
                let size = count
                    .checked_mul(if kind == INT_ARRAY { 4 } else { 8 })
                    .ok_or(NbtError::BadLength)?;
                self.take(size).map(drop)
            }
            other => Err(NbtError::UnknownTag(other)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{modified_utf8, INT, LONG, SHORT};

    fn string(text: &str) -> Vec<u8> {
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

    fn every_kind() -> Vec<u8> {
        let mut file = vec![COMPOUND];
        file.extend(string("root"));
        file.extend(entry(BYTE, "byte", &[0xff]));
        file.extend(entry(SHORT, "short", &[0x01, 0x02]));
        file.extend(entry(INT, "int", &[0, 0, 0, 7]));
        file.extend(entry(LONG, "long", &[0, 0, 0, 0, 0, 0, 0, 9]));
        file.extend(entry(crate::FLOAT, "float", &1.5f32.to_be_bytes()));
        file.extend(entry(DOUBLE, "double", &2.5f64.to_be_bytes()));
        file.extend(entry(BYTE_ARRAY, "bytes", &[0, 0, 0, 2, 0xaa, 0xbb]));
        file.extend(entry(STRING, "text", &string("Base \u{1F3E0}")));
        file.extend(entry(LIST, "numbers", &[SHORT, 0, 0, 0, 2, 0, 1, 0, 2]));
        file.extend(entry(LIST, "nothing", &[END, 0, 0, 0, 0]));
        let mut texts = vec![STRING, 0, 0, 0, 2];
        texts.extend(string("a"));
        texts.extend(string("b"));
        file.extend(entry(LIST, "texts", &texts));
        let mut inner = entry(BYTE, "flag", &[1]);
        inner.push(END);
        file.extend(entry(COMPOUND, "inner", &inner));
        file.extend(entry(INT_ARRAY, "ints", &[0, 0, 0, 1, 0, 0, 0, 5]));
        file.extend(entry(
            LONG_ARRAY,
            "longs",
            &[0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 6],
        ));
        file.extend(entry(INT, "last", &[0, 0, 0, 42]));
        file.push(END);
        file
    }

    fn last_of(bytes: &[u8]) -> Result<Option<i32>, NbtError> {
        let mut reader = Reader::at_root(bytes)?;
        reader.skip_string()?;
        let mut last = None;
        while let Some((kind, name)) = reader.entry()? {
            match (kind, name.as_str()) {
                (INT, "last") => last = Some(reader.i32()?),
                _ => reader.skip(kind, 1)?,
            }
        }
        Ok(last)
    }

    #[test]
    fn every_kind_of_tag_is_passed_over_to_reach_the_one_after_it() {
        assert_eq!(last_of(&every_kind()), Ok(Some(42)));
    }

    #[test]
    fn every_kind_of_number_is_read_and_the_reader_moves_on() {
        let file = every_kind();
        let mut reader = Reader::at_root(&file).unwrap();
        assert_eq!(reader.string().unwrap(), "root");
        assert_eq!(reader.entry().unwrap(), Some((BYTE, "byte".to_owned())));
        assert_eq!(reader.u8().unwrap(), 0xff);
        reader.entry().unwrap();
        assert_eq!(reader.i16().unwrap(), 0x0102);
        reader.entry().unwrap();
        assert_eq!(reader.i32().unwrap(), 7);
        reader.entry().unwrap();
        assert_eq!(reader.i64().unwrap(), 9);
        reader.entry().unwrap();
        assert_eq!(reader.f32().unwrap(), 1.5);
        reader.entry().unwrap();
        assert_eq!(reader.f64().unwrap(), 2.5);
        reader.entry().unwrap();
        assert_eq!(reader.length().unwrap(), 2);
        assert_eq!(reader.take(2).unwrap(), [0xaa, 0xbb]);
        reader.entry().unwrap();
        let before = reader.offset();
        assert_eq!(reader.string().unwrap(), "Base \u{1F3E0}");
        assert_eq!(reader.offset() - before, 2 + 5 + 6);
        reader.entry().unwrap();
        assert_eq!(reader.list_header().unwrap(), (SHORT, 2));
    }

    #[test]
    fn a_string_is_also_handed_out_as_the_bytes_of_the_file() {
        let text = string("Base \u{1F3E0}");
        let mut file = vec![COMPOUND];
        file.extend(&text);
        let mut reader = Reader::at_root(&file).unwrap();
        assert_eq!(reader.string_bytes().unwrap(), &text[2..]);
    }

    #[test]
    fn a_broken_file_is_refused_and_never_read_past_its_end() {
        let whole = every_kind();
        for end in 0..whole.len() - 1 {
            assert_eq!(last_of(&whole[..end]), Err(NbtError::Truncated), "{end}");
        }
        assert_eq!(last_of(&[STRING, 0, 0]), Err(NbtError::NoRoot));

        let mut unknown = vec![COMPOUND, 0, 0];
        unknown.extend(entry(13, "x", &[]));
        assert_eq!(last_of(&unknown), Err(NbtError::UnknownTag(13)));

        let mut unknown_items = vec![COMPOUND, 0, 0];
        unknown_items.extend(entry(LIST, "x", &[13, 0, 0, 0, 1, 0]));
        assert_eq!(last_of(&unknown_items), Err(NbtError::UnknownTag(13)));
    }

    #[test]
    fn a_length_below_zero_or_over_the_limit_is_refused() {
        for (kind, length) in [
            (BYTE_ARRAY, -1i32),
            (BYTE_ARRAY, i32::MAX),
            (INT_ARRAY, -1),
            (LONG_ARRAY, i32::MAX),
        ] {
            let mut file = vec![COMPOUND, 0, 0];
            file.extend(entry(kind, "x", &length.to_be_bytes()));
            assert_eq!(last_of(&file), Err(NbtError::BadLength), "{kind} {length}");
        }
        let mut list = vec![COMPOUND, 0, 0];
        list.extend(entry(LIST, "x", &[BYTE, 0xff, 0xff, 0xff, 0xff]));
        assert_eq!(last_of(&list), Err(NbtError::BadLength));

        let at_the_limit = (MAX_LENGTH as i32).to_be_bytes();
        let mut file = vec![COMPOUND, 0, 0];
        file.extend(entry(BYTE_ARRAY, "x", &at_the_limit));
        assert_eq!(last_of(&file), Err(NbtError::Truncated));
    }

    #[test]
    fn a_list_that_announces_more_items_than_the_file_has_bytes_left_is_refused_at_its_header() {
        let announcing = |count: i32, items: &[u8]| {
            let mut file = vec![COMPOUND, 0, 0, LIST, 0, 0, COMPOUND];
            file.extend(count.to_be_bytes());
            file.extend_from_slice(items);
            file
        };
        let header_of = |file: &[u8]| {
            let mut reader = Reader::at_root(file)?;
            reader.skip_string()?;
            reader.entry()?;
            reader.list_header()
        };
        assert_eq!(header_of(&announcing(4, &[END; 4])), Ok((COMPOUND, 4)));
        assert_eq!(
            header_of(&announcing(5, &[END; 4])),
            Err(NbtError::Truncated)
        );
        assert_eq!(
            header_of(&announcing(MAX_LENGTH as i32, &[END; 4])),
            Err(NbtError::Truncated)
        );
        assert_eq!(last_of(&announcing(5, &[END; 6])), Ok(None));
    }

    #[test]
    fn a_file_that_nests_without_end_is_refused_before_the_stack_runs_out() {
        let nested = |levels: usize| {
            let mut file = vec![COMPOUND, 0, 0, LIST];
            file.extend(string("lists"));
            for _ in 0..levels {
                file.extend([LIST, 0, 0, 0, 1]);
            }
            file.extend([BYTE, 0, 0, 0, 0]);
            file.push(END);
            file
        };
        assert_eq!(last_of(&nested(MAX_DEPTH + 100)), Err(NbtError::TooDeep));
        assert_eq!(last_of(&nested(MAX_DEPTH - 2)), Ok(None));
    }
}
