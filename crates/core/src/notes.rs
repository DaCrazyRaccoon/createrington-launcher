/// Release notes bundled into this build, as a JSON array with the newest entry first.
/// Staging builds carry the tester notes, production builds the player notes, development builds none.
pub fn bundled() -> &'static str {
    include_str!(concat!(env!("OUT_DIR"), "/release-notes.json"))
}

#[cfg(test)]
mod tests {
    use std::{fs, path::Path};

    use super::*;
    use crate::config;

    #[test]
    fn bundles_only_the_notes_of_this_channel() {
        let notes_dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../release-notes");
        let expected = config::channel()
            .notes_file()
            .and_then(|name| fs::read_to_string(notes_dir.join(name)).ok())
            .unwrap_or_else(|| "[]".to_string());
        assert_eq!(bundled(), expected);
    }

    #[test]
    fn bundled_notes_are_a_json_array() {
        let parsed: serde_json::Value = serde_json::from_str(bundled()).unwrap();
        assert!(parsed.is_array());
    }
}
