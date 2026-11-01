//! Swapping one block of a schematic for another: in the structure the viewer draws, and in the file the game reads.

use std::collections::BTreeMap;

use serde_json::Value;

use crate::{
    nbt::{self, Tag},
    structure::{NbtError, Structure},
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

/// Swaps the blocks of a structure as the viewer draws them. A swapped block keeps the properties the new one also has; one the new block has and the old one had not takes its first value, so the viewer finds a model for it.
pub(crate) fn apply(structure: &mut Structure, swaps: &Swaps, targets: &Targets) {
    for state in &mut structure.palette {
        let Some(to) = swaps.get(&state.name) else {
            continue;
        };
        state.name.clone_from(to);
        if let Some(properties) = targets.get(to) {
            state
                .properties
                .retain(|key, _| properties.contains_key(key));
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
    structure.entities = std::mem::take(&mut structure.entities)
        .into_iter()
        .map(|name| swaps.get(&name).cloned().unwrap_or(name))
        .collect();
}

/// The file with its palettes swapped and nothing else changed. A swapped block keeps the properties the new one also has; one the new block has and the old one had not is left out, so the game gives it the block's default.
pub(crate) fn rewrite(bytes: &[u8], swaps: &Swaps, targets: &Targets) -> Result<Vec<u8>, NbtError> {
    let (name, mut root) = nbt::read(bytes)?;
    if let Some(Tag::List(_, entries)) = root.get_mut("palette") {
        swap_palette(entries, swaps, targets);
    }
    if let Some(Tag::List(_, palettes)) = root.get_mut("palettes") {
        for palette in palettes {
            if let Tag::List(_, entries) = palette {
                swap_palette(entries, swaps, targets);
            }
        }
    }
    Ok(nbt::write(&name, &root))
}

fn swap_palette(entries: &mut [Tag], swaps: &Swaps, targets: &Targets) {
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
            *name = Tag::String(to.clone().into_bytes());
        }
        let Some(properties) = targets.get(&to) else {
            continue;
        };
        let emptied = match entry.get_mut("Properties") {
            Some(Tag::Compound(kept)) => {
                kept.retain(|(key, _)| {
                    std::str::from_utf8(key).is_ok_and(|key| properties.contains_key(key))
                });
                kept.is_empty()
            }
            _ => false,
        };
        if emptied {
            entry.remove("Properties");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structure::{self, tests::structure_nbt, unpack};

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
    fn a_swap_changes_only_the_palette_and_keeps_the_properties_the_new_block_has() {
        let bytes = unpack(&structure_nbt()).unwrap();
        let swaps: Swaps = [
            ("create:shaft".to_owned(), "create:stairs".to_owned()),
            ("minecraft:stone".to_owned(), "minecraft:dirt".to_owned()),
        ]
        .into();
        let written = rewrite(&bytes, &swaps, &targets()).unwrap();
        let read = structure::read(&written).unwrap();
        let before = structure::read(&bytes).unwrap();
        assert_eq!(read.blocks, before.blocks);
        assert_eq!(read.size, before.size);
        assert_eq!(read.palette[1].name, "create:stairs");
        assert!(read.palette[1].properties.is_empty());
        assert_eq!(read.palette[2].name, "minecraft:dirt");
        assert_eq!(read.palette[0].name, "minecraft:air");
        let (_, tree) = nbt::read(&written).unwrap();
        let Some(Tag::List(_, blocks)) = tree.get("blocks") else {
            panic!("no blocks");
        };
        assert!(blocks[0].get("nbt").is_some());
        assert_eq!(
            rewrite(&bytes, &Swaps::new(), &Targets::new()).unwrap(),
            bytes
        );

        let mut drawn = before.clone();
        apply(&mut drawn, &swaps, &targets());
        assert_eq!(drawn.palette[1].name, "create:stairs");
        assert_eq!(drawn.palette[1].properties["facing"], "east");
        assert_eq!(drawn.palette[1].properties["half"], "bottom");
        assert!(!drawn.palette[1].properties.contains_key("axis"));
        assert_eq!(drawn.entities.iter().collect::<Vec<_>>(), ["create:stairs"]);
    }

    #[test]
    fn a_property_both_blocks_have_is_kept_in_the_file() {
        let bytes = unpack(&structure_nbt()).unwrap();
        let mut targets = targets();
        targets.insert(
            "create:cogwheel".to_owned(),
            [("axis".to_owned(), vec!["x".to_owned(), "y".to_owned()])].into(),
        );
        let swaps: Swaps = [("create:shaft".to_owned(), "create:cogwheel".to_owned())].into();
        let read = structure::read(&rewrite(&bytes, &swaps, &targets).unwrap()).unwrap();
        assert_eq!(read.palette[1].name, "create:cogwheel");
        assert_eq!(
            read.palette[1].properties.iter().collect::<Vec<_>>(),
            [(&"axis".to_owned(), &"y".to_owned())]
        );
    }
}
