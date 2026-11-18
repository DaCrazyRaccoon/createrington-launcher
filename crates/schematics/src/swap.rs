use std::collections::BTreeMap;

use launcher_nbt::NbtError;
use serde_json::Value;

use crate::{
    nbt::{self, Tag},
    structure::{self, Structure},
};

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

/// The file with its palettes swapped, those of its sub-levels and of the blocks its contraptions carry too, and nothing else changed. A swapped block keeps every property it had, also those its blockstate file does not name, such as `waterlogged`: the game reads the ones the new block has, passes over the rest, and gives the new block's other ones their defaults.
pub(crate) fn rewrite(bytes: &[u8], swaps: &Swaps) -> Result<Vec<u8>, NbtError> {
    let (name, mut root) = nbt::read(bytes)?;
    swap_template(&mut root, swaps);
    if let Some(Tag::List(_, parts)) = root.get_mut("sub_levels") {
        for part in parts {
            swap_template(part, swaps);
        }
    }
    Ok(nbt::write(&name, &root))
}

fn swap_template(template: &mut Tag, swaps: &Swaps) {
    if let Some(Tag::List(_, entries)) = template.get_mut("palette") {
        swap_palette(entries, swaps);
    }
    if let Some(Tag::List(_, palettes)) = template.get_mut("palettes") {
        for palette in palettes {
            if let Tag::List(_, entries) = palette {
                swap_palette(entries, swaps);
            }
        }
    }
    if let Some(Tag::List(_, entities)) = template.get_mut("entities") {
        for entity in entities {
            let carried = ["nbt", "Contraption", "Blocks", "Palette"]
                .into_iter()
                .try_fold(entity, |tag, key| tag.get_mut(key));
            if let Some(Tag::List(_, entries)) = carried {
                swap_palette(entries, swaps);
            }
        }
    }
}

fn swap_palette(entries: &mut [Tag], swaps: &Swaps) {
    for entry in entries {
        let Some(to) = entry
            .get("Name")
            .and_then(Tag::as_str)
            .and_then(|name| swaps.get(name))
            .cloned()
        else {
            continue;
        };
        if let Some(name) = entry.get_mut("Name") {
            *name = Tag::String(to.into_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structure::{
        self,
        tests::{carrying_structure_nbt, moving_structure_nbt, structure_nbt},
        unpack,
    };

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
        let (_, tree) = nbt::read(&written).unwrap();
        let Some(Tag::List(_, blocks)) = tree.get("blocks") else {
            panic!("no blocks");
        };
        assert!(blocks[0].get("nbt").is_some());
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
        let (_, tree) = nbt::read(&rewrite(&bytes, &swaps).unwrap()).unwrap();
        let Some(Tag::List(_, parts)) = tree.get("sub_levels") else {
            panic!("no sub-levels");
        };
        assert_eq!(parts.len(), 2);
        assert!(parts[0].get("uuid").is_some());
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
