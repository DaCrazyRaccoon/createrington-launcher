use std::collections::BTreeMap;

use launcher_nbt::{NbtError, Reader, COMPOUND, LIST, STRING};
use serde_json::Value;

use crate::structure::{self, Structure};

const CARRIED_PALETTE: [&str; 4] = ["nbt", "Contraption", "Blocks", "Palette"];

/// The block IDs a schematic's swaps replace, each with the block it becomes.
pub type Swaps = BTreeMap<String, String>;

/// The properties of each block a swap brings in, with their values in the order its blockstate file names them.
pub(crate) type Targets = BTreeMap<String, BTreeMap<String, Vec<String>>>;

/// The properties a blockstate file lets its block have, each with its values in the order it first names them: from the keys of its variants and the `when` of its multipart pieces.
pub(crate) fn properties_of(state: &Value) -> BTreeMap<String, Vec<String>> {
    let mut found: BTreeMap<String, Vec<String>> = BTreeMap::new();
    let mut add = |key: &str, value: &str| {
        let values = found.entry(key.to_owned()).or_default();
        if !values.iter().any(|known| known == value) {
            values.push(value.to_owned());
        }
    };
    if let Some(variants) = state.get("variants").and_then(Value::as_object) {
        for key in variants.keys() {
            for pair in key.split(',').filter(|pair| !pair.is_empty()) {
                if let Some((name, value)) = pair.split_once('=') {
                    add(name, value);
                }
            }
        }
    }
    let mut whens: Vec<&Value> = state
        .get("multipart")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|part| part.get("when"))
        .collect();
    while let Some(when) = whens.pop() {
        let Some(conditions) = when.as_object() else {
            continue;
        };
        for (key, value) in conditions {
            match (key.as_str(), value) {
                ("OR" | "AND", Value::Array(nested)) => whens.extend(nested),
                (_, Value::String(values)) => {
                    for value in values.split('|') {
                        add(key, value);
                    }
                }
                (_, Value::Bool(value)) => add(key, if *value { "true" } else { "false" }),
                _ => {}
            }
        }
    }
    found
}

/// Swaps the blocks of a structure as the viewer draws them. A swapped block keeps every property it had; one the new block has and the old one had not takes its first value, so the viewer finds a model for it. A block swapped for air is taken out, as the reader leaves air out.
pub(crate) fn apply(structure: &mut Structure, swaps: &Swaps, targets: &Targets) {
    for state in &mut structure.palette {
        let Some(to) = swaps.get(&state.name) else {
            continue;
        };
        state.name.clone_from(to);
        if let Some(properties) = targets.get(to) {
            for (key, values) in properties {
                if let Some(first) = values.first() {
                    state
                        .properties
                        .entry(key.clone())
                        .or_insert_with(|| first.clone());
                }
            }
        }
    }
    structure.block_entities = std::mem::take(&mut structure.block_entities)
        .into_iter()
        .map(|name| swaps.get(&name).cloned().unwrap_or(name))
        .filter(|name| !structure::is_empty_block(name))
        .collect();
    let palette = &structure.palette;
    let without_air = |blocks: &[u32]| -> Vec<u32> {
        blocks
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|[.., state]| {
                palette
                    .get(*state as usize)
                    .is_none_or(|state| !structure::is_empty_block(&state.name))
            })
            .flatten()
            .copied()
            .collect()
    };
    structure.blocks = without_air(&structure.blocks);
    for part in &mut structure.sub_levels {
        part.blocks = without_air(&part.blocks);
    }
}

/// The file with its palettes swapped, those of its sub-levels and of the blocks its contraptions carry too, and nothing else changed: every other byte is copied as the file holds it, up to the end of its root compound, so nothing is built from the file but the file. A swapped block keeps every property it had, also those its blockstate file does not name, such as `waterlogged`: the game reads the ones the new block has, passes over the rest, and gives the new block's other ones their defaults.
pub(crate) fn rewrite(bytes: &[u8], swaps: &Swaps) -> Result<Vec<u8>, NbtError> {
    let mut reader = Reader::at_root(bytes)?;
    reader.skip_string()?;
    let mut file = Rewriting {
        bytes,
        reader,
        depth: 0,
        swaps,
        written: Vec::with_capacity(bytes.len()),
        copied: 0,
    };
    file.template(false)?;
    let end = file.reader.offset();
    file.written.extend_from_slice(&bytes[file.copied..end]);
    Ok(file.written)
}

struct Rewriting<'a> {
    bytes: &'a [u8],
    reader: Reader<'a>,
    depth: usize,
    swaps: &'a Swaps,
    written: Vec<u8>,
    copied: usize,
}

impl Rewriting<'_> {
    fn entries(
        &mut self,
        mut read: impl FnMut(&mut Self, u8, &str) -> Result<bool, NbtError>,
    ) -> Result<(), NbtError> {
        self.depth += 1;
        while let Some((kind, name)) = self.reader.entry()? {
            if !read(self, kind, &name)? {
                self.reader.skip(kind, self.depth)?;
            }
        }
        self.depth -= 1;
        Ok(())
    }

    fn items(
        &mut self,
        wanted: u8,
        mut read: impl FnMut(&mut Self) -> Result<(), NbtError>,
    ) -> Result<(), NbtError> {
        let (item, count) = self.reader.list_header()?;
        self.depth += 1;
        for _ in 0..count {
            if item == wanted {
                read(self)?;
            } else {
                self.reader.skip(item, self.depth)?;
            }
        }
        self.depth -= 1;
        Ok(())
    }

    fn template(&mut self, nested: bool) -> Result<(), NbtError> {
        self.entries(|file, kind, name| {
            match (kind, name) {
                (LIST, "palette") => file.palette()?,
                (LIST, "palettes") => file.items(LIST, Self::palette)?,
                (LIST, "entities") => {
                    file.items(COMPOUND, |file| file.carried_palette(&CARRIED_PALETTE))?;
                }
                (LIST, "sub_levels") if !nested => {
                    file.items(COMPOUND, |file| file.template(true))?;
                }
                _ => return Ok(false),
            }
            Ok(true)
        })
    }

    fn carried_palette(&mut self, path: &[&str]) -> Result<(), NbtError> {
        self.entries(|file, kind, name| {
            match path {
                [last] if kind == LIST && name == *last => file.palette()?,
                [next, rest @ ..] if !rest.is_empty() && kind == COMPOUND && name == *next => {
                    file.carried_palette(rest)?;
                }
                _ => return Ok(false),
            }
            Ok(true)
        })
    }

    fn palette(&mut self) -> Result<(), NbtError> {
        self.items(COMPOUND, |file| {
            file.entries(|file, kind, name| {
                if (kind, name) != (STRING, "Name") {
                    return Ok(false);
                }
                file.name()?;
                Ok(true)
            })
        })
    }

    fn name(&mut self) -> Result<(), NbtError> {
        let start = self.reader.offset();
        let name = self.reader.string_bytes()?;
        let swaps = self.swaps;
        let Some(to) = std::str::from_utf8(name)
            .ok()
            .and_then(|name| swaps.get(name))
        else {
            return Ok(());
        };
        self.written
            .extend_from_slice(&self.bytes[self.copied..start]);
        let length = u16::try_from(to.len()).unwrap_or(u16::MAX);
        self.written.extend(length.to_be_bytes());
        self.written
            .extend_from_slice(&to.as_bytes()[..usize::from(length)]);
        self.copied = self.reader.offset();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use launcher_nbt::{END, MAX_DEPTH};

    use super::*;
    use crate::structure::{
        self,
        tests::{
            carrying_structure_nbt, code_drawn_structure_nbt, compound, entry, list_of_compounds,
            moving_structure_nbt, string, structure_nbt,
        },
        unpack,
    };

    fn with_every(from: &str, to: &str, bytes: &[u8]) -> Vec<u8> {
        let from = string(from);
        let mut out = Vec::new();
        let mut at = 0;
        while at < bytes.len() {
            if bytes[at..].starts_with(&from) {
                out.extend(string(to));
                at += from.len();
            } else {
                out.push(bytes[at]);
                at += 1;
            }
        }
        out
    }

    #[test]
    fn a_file_is_written_back_byte_for_byte_up_to_the_end_of_its_root() {
        for packed in [
            structure_nbt(),
            moving_structure_nbt(),
            carrying_structure_nbt(),
            code_drawn_structure_nbt(),
        ] {
            let bytes = unpack(&packed).unwrap();
            assert_eq!(rewrite(&bytes, &Swaps::new()).unwrap(), bytes);
            let followed = [bytes.as_slice(), b"more"].concat();
            assert_eq!(rewrite(&followed, &Swaps::new()).unwrap(), bytes);
        }
        assert_eq!(
            rewrite(&[8, 0, 0], &Swaps::new()).unwrap_err(),
            NbtError::NoRoot
        );
        assert_eq!(
            rewrite(&[10, 0, 0, 1, 0], &Swaps::new()).unwrap_err(),
            NbtError::Truncated
        );
    }

    #[test]
    fn a_swap_reaches_every_palette_of_a_file_that_keeps_several() {
        let palette = |axis: &str| {
            let properties = compound(&[entry(STRING, "axis", &string(axis))]);
            list_of_compounds(&[compound(&[
                entry(STRING, "Name", &string("minecraft:oak_log")),
                entry(COMPOUND, "Properties", &properties),
            ])])
        };
        let palettes = [&[LIST, 0, 0, 0, 2][..], &palette("x"), &palette("z")].concat();
        let bytes = [
            &[COMPOUND, 0, 0][..],
            &entry(LIST, "palettes", &palettes),
            &[END],
        ]
        .concat();
        let swaps: Swaps = [(
            "minecraft:oak_log".to_owned(),
            "minecraft:birch_log".to_owned(),
        )]
        .into();
        let written = rewrite(&bytes, &swaps).unwrap();
        assert_eq!(written.len(), bytes.len() + 4);
        assert_eq!(
            written,
            with_every("minecraft:oak_log", "minecraft:birch_log", &bytes)
        );
    }

    #[test]
    fn a_file_that_ends_early_is_refused_and_never_read_past_its_end() {
        let swaps: Swaps = [("create:shaft".to_owned(), "create:stairs".to_owned())].into();
        for packed in [moving_structure_nbt(), carrying_structure_nbt()] {
            let whole = unpack(&packed).unwrap();
            for end in 0..whole.len() - 1 {
                assert!(rewrite(&whole[..end], &swaps).is_err(), "cut at {end}");
            }
        }
    }

    #[test]
    fn a_tag_that_is_copied_is_held_to_the_nesting_limit_wherever_it_lies() {
        let unknown = |lists: usize| {
            let mut nested = [LIST, 0, 0, 0, 1].repeat(lists - 1);
            nested.extend([END, 0, 0, 0, 0]);
            entry(LIST, "unknown", &nested)
        };
        let in_the_structure = |tag: &[u8]| [&[COMPOUND, 0, 0], tag, &[END]].concat();
        let in_a_palette = |tag: &[u8]| {
            let palette = list_of_compounds(&[compound(&[tag.to_vec()])]);
            in_the_structure(&entry(LIST, "palette", &palette))
        };
        let in_a_carried_palette = |tag: &[u8]| {
            let palette = list_of_compounds(&[compound(&[tag.to_vec()])]);
            let carried = CARRIED_PALETTE[..3]
                .iter()
                .rfold(entry(LIST, "Palette", &palette), |inner, name| {
                    entry(COMPOUND, name, &compound(&[inner]))
                });
            let entities = list_of_compounds(&[compound(&[carried])]);
            let part = compound(&[entry(LIST, "entities", &entities)]);
            in_the_structure(&entry(LIST, "sub_levels", &list_of_compounds(&[part])))
        };
        type With<'a> = &'a dyn Fn(&[u8]) -> Vec<u8>;
        let places: [(&str, usize, With); 3] = [
            ("the structure", 1, &in_the_structure),
            ("a palette entry", 3, &in_a_palette),
            (
                "a palette entry of a contraption in a sub-level",
                10,
                &in_a_carried_palette,
            ),
        ];
        for (place, depth, with) in places {
            let most = MAX_DEPTH - depth;
            let fits = with(&unknown(most));
            assert_eq!(rewrite(&fits, &Swaps::new()).unwrap(), fits, "{place}");
            assert_eq!(
                rewrite(&with(&unknown(most + 1)), &Swaps::new()).unwrap_err(),
                NbtError::TooDeep,
                "{place}"
            );
        }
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
            let written = rewrite(&bytes, &Swaps::new()).unwrap();
            assert!(written == bytes, "{}", path.display());
            checked += 1;
        }
        assert!(checked > 0);
    }

    #[test]
    fn a_swap_reaches_the_blocks_a_contraption_carries() {
        let bytes = unpack(&carrying_structure_nbt()).unwrap();
        let before = structure::read(&bytes).unwrap();
        assert_eq!(before.sub_levels.len(), 3);
        let swaps: Swaps = [("create:shaft".to_owned(), "create:stairs".to_owned())].into();
        let written = rewrite(&bytes, &swaps).unwrap();
        let read = structure::read(&written).unwrap();
        assert_eq!(read.palette[6].name, "minecraft:stone");
        assert_eq!(read.palette[7].name, "create:stairs");
        assert_eq!(read.palette[7].properties["axis"], "z");
        assert_eq!(read.palette[9].name, "create:stairs");
        assert_eq!(read.sub_levels, before.sub_levels);
        assert_eq!(written, with_every("create:shaft", "create:stairs", &bytes));
        assert_eq!(rewrite(&bytes, &Swaps::new()).unwrap(), bytes);

        let mut drawn = before.clone();
        apply(&mut drawn, &swaps, &targets());
        assert_eq!(drawn.palette[9].name, "create:stairs");
        assert_eq!(drawn.palette[9].properties["facing"], "east");
        assert_eq!(drawn.sub_levels, before.sub_levels);

        let mut cleared = before.clone();
        let to_air: Swaps = [("minecraft:stone".to_owned(), "minecraft:air".to_owned())].into();
        apply(&mut cleared, &to_air, &Targets::new());
        assert_eq!(cleared.sub_levels[1].blocks, vec![1, 0, 0, 7]);
        assert_eq!(cleared.sub_levels[2].blocks, vec![1, 0, 0, 9]);
    }

    fn targets() -> Targets {
        let stairs = serde_json::json!({"variants": {"facing=east,half=bottom": {"model": "a"}, "facing=north,half=top": {"model": "b"}}});
        let fence = serde_json::json!({"multipart": [{"apply": {"model": "post"}}, {"when": {"north": "true|side"}, "apply": {"model": "side"}}, {"when": {"OR": [{"east": "true"}, {"up": true}]}, "apply": {"model": "x"}}]});
        [
            ("create:stairs".to_owned(), properties_of(&stairs)),
            ("create:fence".to_owned(), properties_of(&fence)),
            ("minecraft:dirt".to_owned(), BTreeMap::new()),
        ]
        .into()
    }

    #[test]
    fn a_blockstate_names_its_properties_and_their_values() {
        let found = targets();
        assert_eq!(found["create:stairs"]["facing"], ["east", "north"]);
        assert_eq!(found["create:stairs"]["half"], ["bottom", "top"]);
        assert_eq!(found["create:fence"]["north"], ["true", "side"]);
        assert_eq!(found["create:fence"]["east"], ["true"]);
        assert_eq!(found["create:fence"]["up"], ["true"]);
    }

    #[test]
    fn a_swap_changes_only_the_names_in_the_palette_and_keeps_every_property() {
        let bytes = unpack(&structure_nbt()).unwrap();
        let swaps: Swaps = [
            ("create:shaft".to_owned(), "create:stairs".to_owned()),
            ("minecraft:stone".to_owned(), "minecraft:dirt".to_owned()),
        ]
        .into();
        let written = rewrite(&bytes, &swaps).unwrap();
        let read = structure::read(&written).unwrap();
        let before = structure::read(&bytes).unwrap();
        assert_eq!(read.blocks, before.blocks);
        assert_eq!(read.size, before.size);
        assert_eq!(read.palette[1].name, "create:stairs");
        assert_eq!(read.palette[1].properties, before.palette[1].properties);
        assert_eq!(read.palette[1].properties["waterlogged"], "false");
        assert_eq!(read.palette[2].name, "minecraft:dirt");
        assert_eq!(read.palette[0].name, "minecraft:air");
        assert_eq!(
            read.block_entities.iter().collect::<Vec<_>>(),
            ["create:stairs"]
        );
        let named = with_every("create:shaft", "create:stairs", &bytes);
        assert_eq!(
            written,
            with_every("minecraft:stone", "minecraft:dirt", &named)
        );
        assert_eq!(rewrite(&bytes, &Swaps::new()).unwrap(), bytes);

        let mut drawn = before.clone();
        apply(&mut drawn, &swaps, &targets());
        assert_eq!(drawn.palette[1].name, "create:stairs");
        assert_eq!(drawn.palette[1].properties["facing"], "east");
        assert_eq!(drawn.palette[1].properties["half"], "bottom");
        assert_eq!(drawn.palette[1].properties["axis"], "y");
        assert_eq!(
            drawn.block_entities.iter().collect::<Vec<_>>(),
            ["create:stairs"]
        );

        let mut cleared = before.clone();
        let to_air: Swaps = [
            ("minecraft:stone".to_owned(), "minecraft:air".to_owned()),
            ("create:shaft".to_owned(), "minecraft:air".to_owned()),
        ]
        .into();
        apply(&mut cleared, &to_air, &Targets::new());
        assert!(cleared.blocks.is_empty());
        assert!(cleared.block_entities.is_empty());
        let read = structure::read(&rewrite(&bytes, &to_air).unwrap()).unwrap();
        assert!(read.blocks.is_empty());
    }

    #[test]
    fn a_swap_reaches_the_palettes_of_the_sub_levels() {
        let bytes = unpack(&moving_structure_nbt()).unwrap();
        let before = structure::read(&bytes).unwrap();
        let swaps: Swaps = [("create:shaft".to_owned(), "create:stairs".to_owned())].into();
        let read = structure::read(&rewrite(&bytes, &swaps).unwrap()).unwrap();
        assert_eq!(read.palette[1].name, "create:stairs");
        assert_eq!(read.palette[5].name, "create:stairs");
        assert_eq!(read.palette[5].properties["axis"], "x");
        assert_eq!(read.palette[3].name, "minecraft:stone");
        assert_eq!(read.sub_levels, before.sub_levels);
        assert_eq!(read.blocks, before.blocks);
        assert_eq!(
            rewrite(&bytes, &swaps).unwrap(),
            with_every("create:shaft", "create:stairs", &bytes)
        );
        assert_eq!(rewrite(&bytes, &Swaps::new()).unwrap(), bytes);

        let mut drawn = before.clone();
        apply(&mut drawn, &swaps, &targets());
        assert_eq!(drawn.palette[5].name, "create:stairs");
        assert_eq!(drawn.palette[5].properties["facing"], "east");
        assert_eq!(drawn.sub_levels[0].blocks, before.sub_levels[0].blocks);

        let mut cleared = before.clone();
        let to_air: Swaps = [("minecraft:stone".to_owned(), "minecraft:air".to_owned())].into();
        apply(&mut cleared, &to_air, &Targets::new());
        assert_eq!(cleared.blocks, vec![0, 0, 0, 1]);
        assert_eq!(cleared.sub_levels[0].blocks, vec![0, 1, 0, 5]);
        assert_eq!(cleared.sub_levels[0].position, [0.5, 2.0, 0.25]);
    }
}
