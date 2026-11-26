use std::{
    fs, io,
    path::{Path, PathBuf},
};

use launcher_auth::SkinVariant;
use launcher_core::{
    files::{missing_is_fine, write_whole_to_disk},
    state::{self, Versioned},
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{
    error::SkinsError,
    picture::{arms_of, data_url, id_of, is_id},
};

const INDEX_FILE: &str = "skins.json";
const LONGEST_NAME: usize = 40;
const UNNAMED: &str = "Skin";

/// A skin the player keeps in the launcher, with its picture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct SavedSkin {
    pub id: String,
    pub name: String,
    pub variant: SkinVariant,
    /// The texture Minecraft knows this skin as, once the player has worn it.
    pub texture: Option<String>,
    /// The picture as a `data:` address.
    pub picture: String,
}

#[derive(Clone, Serialize, Deserialize)]
struct Entry {
    id: String,
    name: String,
    #[serde(default)]
    variant: SkinVariant,
    #[serde(default)]
    texture: Option<String>,
    #[serde(flatten)]
    unknown: Map<String, Value>,
}

#[derive(Default, Serialize, Deserialize)]
struct Index {
    #[serde(default = "launcher_core::format::first", skip_serializing)]
    format: u32,
    #[serde(default)]
    skins: Vec<Entry>,
    #[serde(flatten)]
    unknown: Map<String, Value>,
}

impl Versioned for Index {
    const FORMAT: u32 = 1;

    fn written_in(&self) -> u32 {
        self.format
    }
}

/// The folder of skins the player keeps: one PNG each, and a list that names them. One caller at a time, which `Skins` sees to. Every method blocks.
#[derive(Clone)]
pub(crate) struct Library {
    folder: PathBuf,
}

impl Library {
    pub(crate) fn at(folder: PathBuf) -> Self {
        Self { folder }
    }

    fn index(&self) -> Result<Index, SkinsError> {
        state::read_to_change(&self.folder.join(INDEX_FILE)).map_err(SkinsError::Read)
    }

    fn write(&self, index: &Index) -> Result<(), SkinsError> {
        state::write(&self.folder.join(INDEX_FILE), index).map_err(SkinsError::Save)
    }

    fn picture_path(&self, id: &str) -> PathBuf {
        self.folder.join(format!("{id}.png"))
    }

    fn shown(&self, entry: &Entry) -> io::Result<SavedSkin> {
        let bytes = fs::read(self.picture_path(&entry.id))?;
        Ok(SavedSkin {
            id: entry.id.clone(),
            name: entry.name.clone(),
            variant: entry.variant,
            texture: entry.texture.clone(),
            picture: data_url(&bytes),
        })
    }

    /// Every kept skin, the newest first. A skin whose picture is gone is left out.
    pub(crate) fn list(&self) -> Result<Vec<SavedSkin>, SkinsError> {
        let index = self.index()?;
        Ok(index
            .skins
            .iter()
            .rev()
            .filter_map(|entry| match self.shown(entry) {
                Ok(skin) => Some(skin),
                Err(error) => {
                    log::warn!("the kept skin {} has no picture: {error}", entry.id);
                    None
                }
            })
            .collect())
    }

    /// Keeps the picture `bytes` under `name`. A picture that is kept already stays as it is named, and learns its `texture` when one is given.
    pub(crate) fn keep(
        &self,
        name: &str,
        variant: SkinVariant,
        texture: Option<&str>,
        bytes: &[u8],
    ) -> Result<SavedSkin, SkinsError> {
        let id = id_of(bytes);
        let mut index = self.index()?;
        let entry = match index.skins.iter_mut().find(|entry| entry.id == id) {
            Some(kept) => {
                if texture.is_some() {
                    kept.texture = texture.map(str::to_owned);
                }
                kept.clone()
            }
            None => {
                let entry = Entry {
                    id: id.clone(),
                    name: unused_name(&index, &name_of(name), None),
                    variant,
                    texture: texture.map(str::to_owned),
                    unknown: Map::new(),
                };
                index.skins.push(entry.clone());
                entry
            }
        };
        write_whole_to_disk(&self.picture_path(&id), bytes).map_err(SkinsError::Save)?;
        self.write(&index)?;
        self.shown(&entry).map_err(SkinsError::Read)
    }

    /// Keeps the file at `path` under its own name, with the arms its picture was drawn for.
    pub(crate) fn keep_file(&self, path: &Path) -> Result<SavedSkin, SkinsError> {
        let bytes = fs::read(path).map_err(SkinsError::File)?;
        let variant = arms_of(&bytes)?;
        let name = path
            .file_stem()
            .map(|stem| stem.to_string_lossy().into_owned())
            .unwrap_or_default();
        self.keep(&name, variant, None, &bytes)
    }

    /// Keeps the picture the player painted under `name`, with the arms it was painted for: a picture that is kept already gets those arms too.
    pub(crate) fn keep_painted(
        &self,
        name: &str,
        variant: SkinVariant,
        bytes: &[u8],
    ) -> Result<SavedSkin, SkinsError> {
        let kept = self.keep(name, variant, None, bytes)?;
        if kept.variant == variant {
            return Ok(kept);
        }
        let mut index = self.index()?;
        if let Some(entry) = index.skins.iter_mut().find(|entry| entry.id == kept.id) {
            entry.variant = variant;
        }
        self.write(&index)?;
        Ok(SavedSkin { variant, ..kept })
    }

    /// Gives the kept skin `id` the picture `bytes`, the arms of `variant` and the name `name`. It keeps its place, and is no longer the skin Minecraft knows. A kept skin that has that very picture already gives way to it.
    pub(crate) fn repaint(
        &self,
        id: &str,
        name: &str,
        variant: SkinVariant,
        bytes: &[u8],
    ) -> Result<SavedSkin, SkinsError> {
        if !is_id(id) {
            return Err(SkinsError::Unknown);
        }
        let mut index = self.index()?;
        let painted = id_of(bytes);
        if painted != id {
            index.skins.retain(|entry| entry.id != painted);
        }
        let named = unused_name(&index, &name_of(name), Some(id));
        let Some(entry) = index.skins.iter_mut().find(|entry| entry.id == id) else {
            return Err(SkinsError::Unknown);
        };
        entry.name = named;
        entry.variant = variant;
        if painted != id {
            entry.id = painted.clone();
            entry.texture = None;
        }
        let entry = entry.clone();
        write_whole_to_disk(&self.picture_path(&painted), bytes).map_err(SkinsError::Save)?;
        self.write(&index)?;
        if painted != id {
            missing_is_fine(fs::remove_file(self.picture_path(id))).map_err(SkinsError::Remove)?;
        }
        self.shown(&entry).map_err(SkinsError::Read)
    }

    /// Names the kept skin `id` anew. A name another kept skin goes by is numbered, an empty one becomes "Skin".
    pub(crate) fn rename(&self, id: &str, name: &str) -> Result<SavedSkin, SkinsError> {
        let mut index = self.index()?;
        let named = unused_name(&index, &name_of(name), Some(id));
        let Some(entry) = index.skins.iter_mut().find(|entry| entry.id == id) else {
            return Err(SkinsError::Unknown);
        };
        entry.name = named;
        let entry = entry.clone();
        self.write(&index)?;
        self.shown(&entry).map_err(SkinsError::Read)
    }

    /// The picture of the kept skin `id`.
    pub(crate) fn picture(&self, id: &str) -> Result<Vec<u8>, SkinsError> {
        if !is_id(id) || !self.index()?.skins.iter().any(|entry| entry.id == id) {
            return Err(SkinsError::Unknown);
        }
        fs::read(self.picture_path(id)).map_err(SkinsError::Read)
    }

    pub(crate) fn remove(&self, id: &str) -> Result<(), SkinsError> {
        let mut index = self.index()?;
        let kept = index.skins.len();
        index.skins.retain(|entry| entry.id != id);
        if !is_id(id) || index.skins.len() == kept {
            return Err(SkinsError::Unknown);
        }
        self.write(&index)?;
        missing_is_fine(fs::remove_file(self.picture_path(id))).map_err(SkinsError::Remove)
    }

    /// Notes that the kept skin `id` is worn as `texture` with the arms of `variant`.
    pub(crate) fn worn_as(
        &self,
        id: &str,
        texture: Option<&str>,
        variant: SkinVariant,
    ) -> Result<(), SkinsError> {
        let mut index = self.index()?;
        let Some(entry) = index.skins.iter_mut().find(|entry| entry.id == id) else {
            return Err(SkinsError::Unknown);
        };
        entry.variant = variant;
        if texture.is_some() {
            entry.texture = texture.map(str::to_owned);
        }
        self.write(&index)
    }

    pub(crate) fn holds_texture(&self, texture: &str) -> Result<bool, SkinsError> {
        Ok(self
            .index()?
            .skins
            .iter()
            .any(|entry| entry.texture.as_deref() == Some(texture)))
    }
}

fn unused_name(index: &Index, wanted: &str, own: Option<&str>) -> String {
    let is_taken = |name: &str| {
        index
            .skins
            .iter()
            .any(|entry| entry.name == name && Some(entry.id.as_str()) != own)
    };
    if !is_taken(wanted) {
        return wanted.to_owned();
    }
    (2..)
        .map(|number| {
            let suffix = format!(" {number}");
            let room = LONGEST_NAME.saturating_sub(suffix.chars().count());
            let cut: String = wanted.chars().take(room).collect();
            format!("{}{suffix}", cut.trim_end())
        })
        .find(|numbered| !is_taken(numbered))
        .unwrap_or_else(|| wanted.to_owned())
}

fn name_of(given: &str) -> String {
    let name: String = given.trim().chars().take(LONGEST_NAME).collect();
    match name.trim() {
        "" => UNNAMED.to_owned(),
        trimmed => trimmed.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use launcher_testing::Scratch;

    use super::*;
    use crate::picture::tests::png;

    #[test]
    fn kept_skins_are_listed_the_newest_first_with_their_pictures() {
        let scratch = Scratch::new("skins-listed");
        let library = Library::at(scratch.join("skins"));
        let first = png(64, 64, 1, false);
        let second = png(64, 64, 2, true);

        library
            .keep("First", SkinVariant::Classic, None, &first)
            .unwrap();
        let kept = library
            .keep("Second", SkinVariant::Slim, Some("abc"), &second)
            .unwrap();

        let listed = library.list().unwrap();
        assert_eq!(
            listed.iter().map(|skin| &*skin.name).collect::<Vec<_>>(),
            ["Second", "First"]
        );
        assert_eq!(listed[0], kept);
        assert_eq!(listed[0].picture, data_url(&second));
        assert_eq!(listed[0].texture.as_deref(), Some("abc"));
        assert_eq!(library.picture(&kept.id).unwrap(), second);
        assert!(library.holds_texture("abc").unwrap());
        assert!(!library.holds_texture("def").unwrap());
    }

    #[test]
    fn the_same_picture_is_kept_once_and_keeps_its_first_name() {
        let scratch = Scratch::new("skins-once");
        let library = Library::at(scratch.join("skins"));
        let picture = png(64, 64, 1, false);

        library
            .keep("Mine", SkinVariant::Classic, None, &picture)
            .unwrap();
        let again = library
            .keep("Earlier skin", SkinVariant::Classic, Some("abc"), &picture)
            .unwrap();

        assert_eq!(again.name, "Mine");
        assert_eq!(again.texture.as_deref(), Some("abc"));
        assert_eq!(library.list().unwrap().len(), 1);
    }

    #[test]
    fn a_file_is_kept_under_its_own_name_with_the_arms_it_was_drawn_for() {
        let scratch = Scratch::new("skins-file");
        let library = Library::at(scratch.join("skins"));
        let file = scratch.join("Winter coat.png");
        fs::write(&file, png(64, 64, 1, true)).unwrap();
        let text = scratch.join("notes.png");
        fs::write(&text, b"not a picture").unwrap();

        let kept = library.keep_file(&file).unwrap();

        assert_eq!(kept.name, "Winter coat");
        assert_eq!(kept.variant, SkinVariant::Slim);
        assert!(matches!(
            library.keep_file(&text),
            Err(SkinsError::NotASkin)
        ));
        assert!(matches!(
            library.keep_file(&scratch.join("gone.png")),
            Err(SkinsError::File(_))
        ));
        assert_eq!(library.list().unwrap().len(), 1);
    }

    #[test]
    fn a_removed_skin_is_gone_with_its_picture_and_an_unknown_one_says_so() {
        let scratch = Scratch::new("skins-removed");
        let library = Library::at(scratch.join("skins"));
        let kept = library
            .keep("Mine", SkinVariant::Classic, None, &png(64, 64, 1, false))
            .unwrap();

        library.remove(&kept.id).unwrap();

        assert!(library.list().unwrap().is_empty());
        assert!(!scratch
            .join("skins")
            .join(format!("{}.png", kept.id))
            .exists());
        assert!(matches!(library.remove(&kept.id), Err(SkinsError::Unknown)));
        assert!(matches!(
            library.picture("../../settings"),
            Err(SkinsError::Unknown)
        ));
    }

    #[test]
    fn a_worn_skin_remembers_its_texture_and_arms() {
        let scratch = Scratch::new("skins-worn");
        let library = Library::at(scratch.join("skins"));
        let kept = library
            .keep("Mine", SkinVariant::Classic, None, &png(64, 64, 1, false))
            .unwrap();

        library
            .worn_as(&kept.id, Some("abc"), SkinVariant::Slim)
            .unwrap();

        let listed = library.list().unwrap();
        assert_eq!(listed[0].texture.as_deref(), Some("abc"));
        assert_eq!(listed[0].variant, SkinVariant::Slim);
    }

    #[test]
    fn a_repainted_skin_keeps_its_name_and_place_and_forgets_its_texture() {
        let scratch = Scratch::new("skins-repainted");
        let library = Library::at(scratch.join("skins"));
        let first = library
            .keep(
                "First",
                SkinVariant::Classic,
                Some("abc"),
                &png(64, 64, 1, false),
            )
            .unwrap();
        let second = library
            .keep("Second", SkinVariant::Classic, None, &png(64, 64, 2, false))
            .unwrap();
        let painted = png(64, 64, 3, true);

        let repainted = library
            .repaint(&first.id, "First", SkinVariant::Slim, &painted)
            .unwrap();

        assert_eq!(repainted.name, "First");
        assert_eq!(repainted.variant, SkinVariant::Slim);
        assert_eq!(repainted.texture, None);
        assert_eq!(repainted.picture, data_url(&painted));
        let listed = library.list().unwrap();
        assert_eq!(
            listed.iter().map(|skin| &*skin.name).collect::<Vec<_>>(),
            ["Second", "First"]
        );
        assert!(!scratch
            .join("skins")
            .join(format!("{}.png", first.id))
            .exists());

        let twin = library
            .repaint(
                &repainted.id,
                "Second",
                SkinVariant::Slim,
                &png(64, 64, 2, false),
            )
            .unwrap();
        assert_eq!(twin.id, second.id);
        assert_eq!(twin.name, "Second");
        assert_eq!(library.list().unwrap().len(), 1);
        assert!(matches!(
            library.repaint(&first.id, "First", SkinVariant::Slim, &painted),
            Err(SkinsError::Unknown)
        ));
    }

    #[test]
    fn a_kept_skin_is_named_anew_and_keeps_its_picture_and_its_place() {
        let scratch = Scratch::new("skins-renamed");
        let library = Library::at(scratch.join("skins"));
        let first = library
            .keep(
                "First",
                SkinVariant::Classic,
                Some("abc"),
                &png(64, 64, 1, false),
            )
            .unwrap();
        library
            .keep("Second", SkinVariant::Classic, None, &png(64, 64, 2, false))
            .unwrap();

        let renamed = library.rename(&first.id, "  Winter coat ").unwrap();

        assert_eq!(renamed.name, "Winter coat");
        assert_eq!(renamed.id, first.id);
        assert_eq!(renamed.texture.as_deref(), Some("abc"));
        let listed = library.list().unwrap();
        assert_eq!(
            listed.iter().map(|skin| &*skin.name).collect::<Vec<_>>(),
            ["Second", "Winter coat"]
        );
        let same = library.rename(&first.id, "Winter coat").unwrap();
        assert_eq!(same.name, "Winter coat");
        let taken = library.rename(&first.id, "Second").unwrap();
        assert_eq!(taken.name, "Second 2");
        let empty = library.rename(&first.id, "   ").unwrap();
        assert_eq!(empty.name, "Skin");
        assert!(matches!(
            library.rename("0000000000000000", "Gone"),
            Err(SkinsError::Unknown)
        ));
    }

    #[test]
    fn a_second_skin_of_a_name_is_numbered() {
        let scratch = Scratch::new("skins-numbered");
        let library = Library::at(scratch.join("skins"));

        let names: Vec<String> = (1..=3)
            .map(|shade| {
                library
                    .keep(
                        "My skin",
                        SkinVariant::Classic,
                        None,
                        &png(64, 64, shade, false),
                    )
                    .unwrap()
                    .name
            })
            .collect();

        assert_eq!(names, ["My skin", "My skin 2", "My skin 3"]);

        let long = "a".repeat(LONGEST_NAME);
        let first = library
            .keep(&long, SkinVariant::Classic, None, &png(64, 64, 8, false))
            .unwrap();
        let second = library
            .keep(&long, SkinVariant::Classic, None, &png(64, 64, 9, false))
            .unwrap();
        assert_eq!(first.name, long);
        assert_eq!(second.name, format!("{} 2", "a".repeat(LONGEST_NAME - 2)));
        assert_eq!(second.name.chars().count(), LONGEST_NAME);
    }

    #[test]
    fn a_painted_picture_that_is_kept_already_takes_the_arms_it_was_painted_for() {
        let scratch = Scratch::new("skins-painted-arms");
        let library = Library::at(scratch.join("skins"));
        let picture = png(64, 64, 1, false);
        library
            .keep("Steve", SkinVariant::Classic, Some("abc"), &picture)
            .unwrap();

        let painted = library
            .keep_painted("Steve, edited", SkinVariant::Slim, &picture)
            .unwrap();

        assert_eq!(painted.name, "Steve");
        assert_eq!(painted.variant, SkinVariant::Slim);
        let listed = library.list().unwrap();
        assert_eq!(listed.len(), 1);
        assert_eq!(listed[0].variant, SkinVariant::Slim);
        assert_eq!(listed[0].texture.as_deref(), Some("abc"));
    }

    #[test]
    fn a_list_that_names_a_file_outside_the_folder_repaints_nothing_there() {
        let scratch = Scratch::new("skins-outside");
        let folder = scratch.join("skins");
        fs::create_dir_all(&folder).unwrap();
        let outside = scratch.join("outside.png");
        fs::write(&outside, b"not ours").unwrap();
        fs::write(
            folder.join(INDEX_FILE),
            br#"{"format":1,"skins":[{"id":"../outside","name":"Bad","variant":"classic"}]}"#,
        )
        .unwrap();
        let library = Library::at(folder);

        let refused = library.repaint(
            "../outside",
            "Bad",
            SkinVariant::Slim,
            &png(64, 64, 1, false),
        );

        assert!(matches!(refused, Err(SkinsError::Unknown)));
        assert_eq!(fs::read(&outside).unwrap(), b"not ours");
    }

    #[test]
    fn a_name_is_cut_to_a_length_a_tile_can_show_and_never_empty() {
        assert_eq!(name_of("  Winter coat "), "Winter coat");
        assert_eq!(name_of("   "), "Skin");
        assert_eq!(name_of(&"a".repeat(60)).len(), 40);
    }
}
