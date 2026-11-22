/// The format of every file the launcher wrote before its files carried a format number. A file without a number has this format.
pub(crate) const FIRST: u32 = 1;

/// `FIRST`, in the shape serde takes as the default of a `format` field.
pub fn first() -> u32 {
    FIRST
}
