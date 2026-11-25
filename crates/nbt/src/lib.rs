mod reader;
mod text;

pub use reader::Reader;
pub use text::modified_utf8;

pub const END: u8 = 0;
pub const BYTE: u8 = 1;
pub const SHORT: u8 = 2;
pub const INT: u8 = 3;
pub const LONG: u8 = 4;
pub const FLOAT: u8 = 5;
pub const DOUBLE: u8 = 6;
pub const BYTE_ARRAY: u8 = 7;
pub const STRING: u8 = 8;
pub const LIST: u8 = 9;
pub const COMPOUND: u8 = 10;
pub const INT_ARRAY: u8 = 11;
pub const LONG_ARRAY: u8 = 12;

/// The deepest a file may nest its lists and compounds.
pub const MAX_DEPTH: usize = 512;
/// The longest list or array a file may announce.
pub const MAX_LENGTH: usize = 64 * 1024 * 1024;

/// Why a file is not the game's named binary tag format.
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
}

/// How many bytes a byte, short, int, long, float or double takes.
pub fn number_size(kind: u8) -> usize {
    match kind {
        BYTE => 1,
        SHORT => 2,
        INT | FLOAT => 4,
        _ => 8,
    }
}
