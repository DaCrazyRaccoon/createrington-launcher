use std::{
    fs, io,
    path::{Path, PathBuf},
};

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::config::Channel;

const STATE_FORMAT: u32 = 1;

/// What one release of the launcher changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseNote {
    pub version: String,
    /// The day of the release, as `YYYY-MM-DD`.
    pub date: String,
    pub summary: String,
    pub changes: Vec<Change>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Change {
    #[serde(rename = "type")]
    pub kind: ChangeKind,
    pub title: String,
    pub description: String,
}

/// A kind this launcher does not know is read as `Changed`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ChangeKind {
    Added,
    Improved,
    Fixed,
    Removed,
    #[serde(other)]
    Changed,
}

/// The notes of this build with whether they are due to be shown.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReleaseNotes {
    /// Newest first. Empty for a build without notes.
    pub notes: Vec<ReleaseNote>,
    /// This version runs here for the first time after another one, the newest note is about it, and `mark_seen` was not called since.
    pub unseen: bool,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Seen {
    #[serde(default = "crate::format::first")]
    format: u32,
    seen_version: String,
    #[serde(flatten)]
    unknown: Map<String, Value>,
}

/// Release notes bundled into this build, as a JSON array with the newest entry first.
/// Staging builds carry the tester notes, production builds the player notes, development builds none.
pub fn bundled() -> &'static str {
    include_str!(concat!(env!("OUT_DIR"), "/release-notes.json"))
}

/// The bundled notes with whether `version` is new here. `dir` is the launcher's local data folder. The first start in a folder is noted as seen and shows nothing: there is no earlier version to compare with. So is a version the newest note is not about, like a build without a note of its own or an older build started after a newer one. Notes that cannot be read count as no notes.
pub fn load(dir: &Path, channel: Channel, version: &str) -> ReleaseNotes {
    let notes = parse(bundled()).unwrap_or_else(|error| {
        log::warn!("the bundled release notes cannot be read: {error}");
        Vec::new()
    });
    with_state(notes, dir, channel, version)
}

fn with_state(
    notes: Vec<ReleaseNote>,
    dir: &Path,
    channel: Channel,
    version: &str,
) -> ReleaseNotes {
    let newest_is_this = notes.first().is_some_and(|note| note.version == version);
    let unseen = match seen(dir, channel) {
        Some(seen) if seen == version => false,
        Some(_) if newest_is_this => true,
        _ => {
            note_seen(dir, channel, version);
            false
        }
    };
    ReleaseNotes { notes, unseen }
}

/// Notes that the release notes of `version` were shown, so the next start does not show them again.
pub fn mark_seen(dir: &Path, channel: Channel, version: &str) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let seen = match state(dir, channel) {
        Some(state) => Seen {
            seen_version: version.to_owned(),
            ..state
        },
        None => Seen {
            format: STATE_FORMAT,
            seen_version: version.to_owned(),
            unknown: Map::new(),
        },
    };
    let text = serde_json::to_string(&seen).map_err(io::Error::other)?;
    fs::write(state_file(dir, channel), text)
}

fn parse(json: &str) -> Result<Vec<ReleaseNote>, serde_json::Error> {
    serde_json::from_str(json)
}

fn state_file(dir: &Path, channel: Channel) -> PathBuf {
    dir.join(format!("{}.json", channel.log_file_name()))
}

fn state(dir: &Path, channel: Channel) -> Option<Seen> {
    let text = fs::read_to_string(state_file(dir, channel)).ok()?;
    let state: Seen = serde_json::from_str(&text).ok()?;
    Some(Seen {
        format: state.format.max(STATE_FORMAT),
        ..state
    })
}

fn seen(dir: &Path, channel: Channel) -> Option<String> {
    Some(state(dir, channel)?.seen_version)
}

fn note_seen(dir: &Path, channel: Channel, version: &str) {
    if let Err(error) = mark_seen(dir, channel, version) {
        log::warn!("could not note which version ran here last: {error}");
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config;

    fn scratch_dir(test: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("launcher-notes-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    fn some_notes() -> Vec<ReleaseNote> {
        vec![ReleaseNote {
            version: "0.1.7".into(),
            date: "2026-10-04".into(),
            summary: "A summary.".into(),
            changes: Vec::new(),
        }]
    }

    fn notes_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../release-notes")
    }

    #[test]
    fn bundles_only_the_notes_of_this_channel() {
        let expected = config::channel()
            .notes_file()
            .and_then(|name| fs::read_to_string(notes_dir().join(name)).ok())
            .unwrap_or_else(|| "[]".to_string());
        assert_eq!(bundled(), expected);
    }

    #[test]
    fn bundled_notes_are_read() {
        assert!(parse(bundled()).is_ok());
    }

    #[test]
    fn every_notes_file_of_the_repository_is_read() {
        for channel in [Channel::Staging, Channel::Production] {
            let Some(name) = channel.notes_file() else {
                continue;
            };
            let Ok(text) = fs::read_to_string(notes_dir().join(name)) else {
                continue;
            };
            let notes = parse(&text).unwrap_or_else(|error| panic!("{name}: {error}"));
            assert!(notes.iter().all(|note| !note.version.is_empty()), "{name}");
        }
    }

    #[test]
    fn release_is_read_with_its_changes_and_a_kind_this_launcher_does_not_know() {
        let json = r#"[{"version":"0.1.7","date":"2026-10-04","summary":"A summary.","changes":[
            {"type":"added","title":"Sidebar","description":"A sidebar."},
            {"type":"improved","title":"Errors","description":"Better."},
            {"type":"fixed","title":"A fix","description":"Fixed."},
            {"type":"changed","title":"A change","description":"Changed."},
            {"type":"removed","title":"A removal","description":"Removed."},
            {"type":"security","title":"New kind","description":"Unknown here."}
        ]}]"#;

        let notes = parse(json).unwrap();

        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0].version, "0.1.7");
        assert_eq!(notes[0].date, "2026-10-04");
        let kinds: Vec<_> = notes[0].changes.iter().map(|change| change.kind).collect();
        assert_eq!(
            kinds,
            [
                ChangeKind::Added,
                ChangeKind::Improved,
                ChangeKind::Fixed,
                ChangeKind::Changed,
                ChangeKind::Removed,
                ChangeKind::Changed
            ]
        );
        assert_eq!(notes[0].changes[0].title, "Sidebar");
        let sent = serde_json::to_value(&notes[0].changes[5]).unwrap();
        assert_eq!(sent["type"], "changed");
    }

    #[test]
    fn notes_in_another_shape_are_not_read() {
        assert!(parse("").is_err());
        assert!(parse(r#"{"version":"0.1.7"}"#).is_err());
        assert!(parse(r#"[{"version":"0.1.7"}]"#).is_err());
        assert_eq!(parse("[]").unwrap(), []);
    }

    #[test]
    fn first_start_shows_nothing_and_an_update_is_unseen_until_it_was_shown() {
        let dir = scratch_dir("seen");
        let channel = Channel::Staging;
        let unseen = |version: &str| with_state(some_notes(), &dir, channel, version).unseen;

        assert!(!unseen("0.1.6"));
        assert_eq!(seen(&dir, channel).as_deref(), Some("0.1.6"));

        assert!(unseen("0.1.7"));
        assert!(unseen("0.1.7"));
        assert_eq!(seen(&dir, channel).as_deref(), Some("0.1.6"));

        mark_seen(&dir, channel, "0.1.7").unwrap();
        assert!(!unseen("0.1.7"));
        assert_eq!(
            fs::read_to_string(dir.join("launcher-staging.json")).unwrap(),
            r#"{"format":1,"seenVersion":"0.1.7"}"#
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn state_written_before_formats_were_numbered_is_read_and_gets_its_number() {
        let dir = scratch_dir("state-format-1");
        let channel = Channel::Staging;
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("launcher-staging.json"),
            r#"{"seenVersion":"0.1.9"}"#,
        )
        .unwrap();

        assert_eq!(seen(&dir, channel).as_deref(), Some("0.1.9"));
        mark_seen(&dir, channel, "0.2.0").unwrap();

        assert_eq!(
            fs::read_to_string(dir.join("launcher-staging.json")).unwrap(),
            r#"{"format":1,"seenVersion":"0.2.0"}"#
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn state_with_a_lower_number_is_written_with_the_number_of_this_launcher() {
        let dir = scratch_dir("state-lower");
        let channel = Channel::Staging;
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("launcher-staging.json"),
            r#"{"format":0,"seenVersion":"0.1.9"}"#,
        )
        .unwrap();

        mark_seen(&dir, channel, "0.2.0").unwrap();

        assert_eq!(
            fs::read_to_string(dir.join("launcher-staging.json")).unwrap(),
            r#"{"format":1,"seenVersion":"0.2.0"}"#
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn state_of_a_newer_launcher_keeps_what_this_one_does_not_know() {
        let dir = scratch_dir("state-newer");
        let channel = Channel::Staging;
        fs::create_dir_all(&dir).unwrap();
        fs::write(
            dir.join("launcher-staging.json"),
            r#"{"format":2,"seenVersion":"0.3.0","lastModpack":"createrington"}"#,
        )
        .unwrap();

        mark_seen(&dir, channel, "0.2.0").unwrap();

        assert_eq!(
            fs::read_to_string(dir.join("launcher-staging.json")).unwrap(),
            r#"{"format":2,"seenVersion":"0.2.0","lastModpack":"createrington"}"#
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_of_a_build_without_notes_shows_nothing_and_is_noted() {
        let dir = scratch_dir("no-notes");
        let channel = Channel::Dev;
        mark_seen(&dir, channel, "0.1.6").unwrap();

        let state = with_state(Vec::new(), &dir, channel, "0.1.7");

        assert_eq!(state.notes, []);
        assert!(!state.unseen);
        assert_eq!(seen(&dir, channel).as_deref(), Some("0.1.7"));
        assert!(!with_state(some_notes(), &dir, channel, "0.1.7").unseen);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn version_the_newest_note_is_not_about_shows_nothing_and_is_noted() {
        let dir = scratch_dir("other-version");
        let channel = Channel::Staging;

        mark_seen(&dir, channel, "0.1.7").unwrap();
        assert!(!with_state(some_notes(), &dir, channel, "0.1.8").unseen);
        assert_eq!(seen(&dir, channel).as_deref(), Some("0.1.8"));

        assert!(!with_state(some_notes(), &dir, channel, "0.1.6").unseen);
        assert_eq!(seen(&dir, channel).as_deref(), Some("0.1.6"));

        assert!(with_state(some_notes(), &dir, channel, "0.1.7").unseen);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn channels_and_an_unreadable_state_do_not_mix() {
        let dir = scratch_dir("channels");
        mark_seen(&dir, Channel::Staging, "0.1.6").unwrap();

        assert!(!with_state(some_notes(), &dir, Channel::Production, "1.0.0").unseen);
        assert_eq!(seen(&dir, Channel::Production).as_deref(), Some("1.0.0"));
        assert_eq!(seen(&dir, Channel::Staging).as_deref(), Some("0.1.6"));
        assert!(dir.join("launcher.json").is_file());

        fs::write(dir.join("launcher-staging.json"), "not json").unwrap();
        assert!(!with_state(some_notes(), &dir, Channel::Staging, "0.1.7").unseen);
        assert_eq!(seen(&dir, Channel::Staging).as_deref(), Some("0.1.7"));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn build_reads_its_own_notes_and_its_state() {
        let dir = scratch_dir("load");

        let state = load(&dir, config::channel(), "0.1.7");

        assert_eq!(state.notes, parse(bundled()).unwrap());
        assert!(!state.unseen);
        assert_eq!(seen(&dir, config::channel()).as_deref(), Some("0.1.7"));
        let _ = fs::remove_dir_all(&dir);
    }
}
