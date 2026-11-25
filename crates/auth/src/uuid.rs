pub(crate) fn plain_uuid(uuid: &str) -> String {
    uuid.chars()
        .filter(|character| *character != '-')
        .map(|character| character.to_ascii_lowercase())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_uuid_reads_the_same_with_dashes_and_in_capitals() {
        assert_eq!(
            plain_uuid("01234567-89AB-cdef-0123-456789abcdef"),
            "0123456789abcdef0123456789abcdef"
        );
        assert_eq!(
            plain_uuid("0123456789abcdef0123456789abcdef"),
            "0123456789abcdef0123456789abcdef"
        );
        assert_eq!(plain_uuid(""), "");
    }
}
