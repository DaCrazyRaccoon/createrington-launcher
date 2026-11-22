use std::collections::BTreeMap;

use crate::{
    structure::{Entity, State, MATERIAL},
    struts,
};

const GLUES: [(&str, u32); 2] = [("create:super_glue", 99), ("simulated:honey_glue", 100)];
const FRAMES: [&str; 2] = ["minecraft:item_frame", "minecraft:glow_item_frame"];
const ARMOR_STAND: &str = "minecraft:armor_stand";
const PLACED_AS_THEMSELVES: [&str; 2] =
    ["create:crafting_blueprint", "simulated:contraption_diagram"];

const SHAFT: &str = "create:shaft";
const COGWHEEL: &str = "create:cogwheel";
const LARGE_COGWHEEL: &str = "create:large_cogwheel";
const FLUID_PIPE: &str = "create:fluid_pipe";
const BELT: &str = "create:belt";
const BELT_CONNECTOR: &str = "create:belt_connector";
const WHITE_ENVELOPE: &str = "aeronautics:white_envelope";

const BOARD_SIDES: [&str; 6] = ["up", "down", "north", "south", "east", "west"];
const BYTES: [&str; 8] = [
    "top_northeast",
    "top_northwest",
    "top_southeast",
    "top_southwest",
    "bottom_northeast",
    "bottom_northwest",
    "bottom_southeast",
    "bottom_southwest",
];
const BYTE_PANELS: [&str; 4] = ["bottom_left", "bottom_right", "top_left", "top_right"];
const HALF_LAYERS: [&str; 2] = ["positive_layers", "negative_layers"];

const ITEMS_NAMED_OTHERWISE: [(&str, &str); 17] = [
    ("farmersdelight:cabbages", "farmersdelight:cabbage_seeds"),
    (
        "farmersdelight:budding_tomatoes",
        "farmersdelight:tomato_seeds",
    ),
    ("farmersdelight:onions", "farmersdelight:onion"),
    ("minecraft:redstone_wire", "minecraft:redstone"),
    ("minecraft:tripwire", "minecraft:string"),
    ("minecraft:wheat", "minecraft:wheat_seeds"),
    ("minecraft:carrots", "minecraft:carrot"),
    ("minecraft:potatoes", "minecraft:potato"),
    ("minecraft:beetroots", "minecraft:beetroot_seeds"),
    ("minecraft:melon_stem", "minecraft:melon_seeds"),
    ("minecraft:pumpkin_stem", "minecraft:pumpkin_seeds"),
    ("minecraft:cocoa", "minecraft:cocoa_beans"),
    ("minecraft:sweet_berry_bush", "minecraft:sweet_berries"),
    ("minecraft:cave_vines", "minecraft:glow_berries"),
    ("minecraft:torchflower_crop", "minecraft:torchflower_seeds"),
    ("minecraft:pitcher_crop", "minecraft:pitcher_pod"),
    ("minecraft:powder_snow", "minecraft:powder_snow_bucket"),
];

/// The items a structure takes to build, and the item each of its blocks is listed under.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Checklist {
    /// How many of each item, by item ID.
    pub(crate) items: BTreeMap<String, u32>,
    /// By palette entry, the item that stands for its blocks in a list: the block's own item when it asks for that, else the first one it asks for. A state that asks for nothing goes under the item another state of its block has, so both halves of a door are one row. `None` for a block the schematicannon cannot place and for an entry no block uses.
    pub(crate) rows: Vec<Option<String>>,
}

/// Counts what it takes to build blocks the way Create's schematicannon counts its material checklist: for every block the items `ItemRequirement` asks for, by the rules Create and its addons give their own blocks, and nothing for a block the cannon passes over (the second half of a door, a bed or a tall plant, the head of a piston, a block no item places). `blocks` holds stretches of four numbers a block, the last its index in `palette`: the main structure's, or those of its sub-levels. `has_item` says whether an item goes by an ID.
pub(crate) fn of(
    palette: &[State],
    blocks: &[&[u32]],
    has_item: &mut dyn FnMut(&str) -> bool,
) -> Checklist {
    let mut placed = vec![0u32; palette.len()];
    for [.., state] in blocks.iter().flat_map(|stretch| stretch.as_chunks::<4>().0) {
        if let Some(count) = placed.get_mut(*state as usize) {
            *count += 1;
        }
    }
    let mut items: BTreeMap<String, u32> = BTreeMap::new();
    let mut rows: Vec<Option<String>> = vec![None; palette.len()];
    let mut of_block: BTreeMap<&str, String> = BTreeMap::new();
    for (index, state) in palette.iter().enumerate() {
        if placed[index] == 0 {
            continue;
        }
        let asked = asked_for(state, has_item);
        let row = asked
            .iter()
            .find(|(item, _)| *item == state.name)
            .or(asked.first())
            .map(|(item, _)| item.clone());
        if let Some(row) = &row {
            let shared = of_block
                .entry(state.name.as_str())
                .or_insert_with(|| row.clone());
            if state.name == BELT && row == BELT_CONNECTOR {
                shared.clone_from(row);
            }
        }
        rows[index] = row;
        for (item, count) in asked {
            let total = items.entry(item).or_default();
            *total = total.saturating_add(count.saturating_mul(placed[index]));
        }
    }
    for (index, state) in palette.iter().enumerate() {
        let one_row_a_block = rows[index].is_none() || state.name == BELT;
        if placed[index] > 0 && one_row_a_block {
            rows[index] = of_block.get(state.name.as_str()).cloned();
        }
    }
    Checklist { items, rows }
}

/// Adds to `items` what the schematicannon asks for entities, by Create's `ItemRequirement.of(Entity)`: an item frame and the item in it, an armor stand and what it wears and holds, a crafting blueprint, a contraption diagram, and glue. Glue is used, not used up: so many pieces of it take one glue item for each durability of it they start, on top of the glue items something else asks for, as `MaterialChecklist.getRequiredAmount` adds them. Every other entity, a contraption among them, asks for nothing.
pub(crate) fn add_entities(items: &mut BTreeMap<String, u32>, entities: &[Entity]) {
    let mut add = |item: &str, count: u32| {
        let total = items.entry(item.to_owned()).or_default();
        *total = total.saturating_add(count);
    };
    let mut glued = [0u32; GLUES.len()];
    for entity in entities {
        let id = entity.id.as_str();
        if let Some(glue) = GLUES.iter().position(|(item, _)| *item == id) {
            glued[glue] += 1;
        } else if FRAMES.contains(&id) {
            add(id, 1);
            if let Some((shown, count)) = entity.stacks.first() {
                add(shown, *count);
            }
        } else if id == ARMOR_STAND {
            add(id, 1);
            for (worn, count) in &entity.stacks {
                add(worn, *count);
            }
        } else if PLACED_AS_THEMSELVES.contains(&id) {
            add(id, 1);
        }
    }
    for ((item, durability), pieces) in GLUES.iter().zip(glued) {
        if pieces > 0 {
            add(item, pieces.div_ceil(*durability));
        }
    }
}

fn asked_for(state: &State, has_item: &mut dyn FnMut(&str) -> bool) -> Vec<(String, u32)> {
    let property = |key: &str| state.properties.get(key).map(String::as_str);
    let second_half = property("half") == Some("upper")
        || property("part") == Some("head")
        || state.name == "minecraft:piston_head";
    if second_half {
        return Vec::new();
    }
    let Some(mut asked) = mod_rule(state).or_else(|| default_rule(state, has_item)) else {
        return Vec::new();
    };
    asked.extend(
        state
            .data
            .held
            .iter()
            .map(|(item, count)| (item.clone(), *count)),
    );
    asked.retain(|(_, count)| *count > 0);
    asked
}

fn mod_rule(state: &State) -> Option<Vec<(String, u32)>> {
    let (namespace, path) = state.name.split_once(':')?;
    let property = |key: &str| state.properties.get(key).map(String::as_str);
    let number = |key: &str| {
        property(key)
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(0)
    };
    let set = |keys: &[&str]| {
        keys.iter()
            .filter(|key| property(key) == Some("true"))
            .count() as u32
    };
    let itself = |count: u32| vec![(state.name.clone(), count)];
    let items = |ids: &[&str]| ids.iter().map(|id| ((*id).to_owned(), 1)).collect();
    let with_what_it_copies = |mut asked: Vec<(String, u32)>, count: u32| {
        asked.extend(
            state
                .data
                .materials
                .get(MATERIAL)
                .map(|copied| (copied.name.clone(), count)),
        );
        asked
    };
    let asked: Vec<(String, u32)> = match (namespace, path) {
        ("create", "belt") => match property("part") {
            Some("middle") => Vec::new(),
            Some("start") => items(&[BELT_CONNECTOR, SHAFT]),
            _ => items(&[SHAFT]),
        },
        ("create", "metal_girder_encased_shaft") => items(&["create:metal_girder", SHAFT]),
        ("create", "blaze_burner") => match property("blaze") {
            Some("none") => items(&["create:empty_blaze_burner"]),
            _ => itself(1),
        },
        ("create", "lectern_controller") => {
            items(&["minecraft:lectern", "create:linked_controller"])
        }
        ("create", "elevator_contact") => items(&["create:redstone_contact"]),
        ("create", "cart_assembler") => {
            let rail = match property("rail_type") {
                Some("powered_rail") => "minecraft:powered_rail",
                Some("detector_rail") => "minecraft:detector_rail",
                Some("activator_rail") => "minecraft:activator_rail",
                Some("controller_rail") => "create:controller_rail",
                _ => "minecraft:rail",
            };
            items(&[rail, "create:cart_assembler"])
        }
        ("create", "factory_gauge") => Vec::new(),
        ("create", "andesite_belt_funnel") => items(&["create:andesite_funnel"]),
        ("create", "brass_belt_funnel") => items(&["create:brass_funnel"]),
        ("create", tube) if tube.ends_with("_nixie_tube") => items(&["create:nixie_tube"]),
        (
            "copycats",
            "copycat_layer"
            | "copycat_slice"
            | "copycat_vertical_slice"
            | "copycat_corner_slice"
            | "copycat_slope_layer",
        ) => itself(number("layers")),
        (
            "copycats",
            "copycat_half_layer" | "copycat_stacked_half_layer" | "copycat_vertical_half_layer",
        ) => itself(HALF_LAYERS.iter().map(|key| number(key)).sum()),
        ("copycats" | "create_connected", "copycat_board") => itself(set(&BOARD_SIDES)),
        ("copycats", "copycat_byte") => itself(set(&BYTES)),
        ("copycats", "copycat_byte_panel") => itself(set(&BYTE_PANELS)),
        ("simulated", sail) if sail.ends_with("_symmetric_sail") => {
            items(&["simulated:white_symmetric_sail"])
        }
        ("struts", "girder_strut_structure") => Vec::new(),
        ("createmoregirder", _) if struts::is_strut(&state.name) => {
            let count = state.data.strut.as_ref().map_or(1, struts::items);
            with_what_it_copies(itself(count), count)
        }
        ("createmoregirder", encased) if encased.ends_with("_encased_shaft") => {
            let girder = encased.strip_suffix("_encased_shaft").unwrap_or(encased);
            let girder = format!("{namespace}:{girder}");
            with_what_it_copies(items(&[SHAFT, &girder]), 1)
        }
        ("createmoregirder", "copycat_truss" | "copycat_beam") => with_what_it_copies(itself(1), 1),
        ("aeronautics", "envelope_encased_shaft") => items(&[WHITE_ENVELOPE, SHAFT]),
        ("aeronautics", envelope) if envelope.ends_with("_envelope") => items(&[WHITE_ENVELOPE]),
        (_, shaft) if shaft.ends_with("_encased_shaft") => items(&[SHAFT]),
        (_, cogwheel) if cogwheel.ends_with("_encased_large_cogwheel") => items(&[LARGE_COGWHEEL]),
        (_, cogwheel) if cogwheel.ends_with("_encased_cogwheel") => items(&[COGWHEEL]),
        ("create", "encased_fluid_pipe" | "glass_fluid_pipe") => items(&[FLUID_PIPE]),
        (_, pipe) if pipe.ends_with("_encased_fluid_pipe") => items(&[FLUID_PIPE]),
        (_, bogey) if bogey.ends_with("_bogey") => items(&["create:railway_casing"]),
        _ => return None,
    };
    Some(asked)
}

fn default_rule(
    state: &State,
    has_item: &mut dyn FnMut(&str) -> bool,
) -> Option<Vec<(String, u32)>> {
    let item = item_that_places(&state.name, has_item)?;
    let property = |key: &str| state.properties.get(key).map(String::as_str);
    let number = |key: &str| {
        property(key)
            .and_then(|value| value.parse::<u32>().ok())
            .unwrap_or(1)
    };
    let asked = match state.name.as_str() {
        _ if property("type") == Some("double") => (item, 2),
        "minecraft:turtle_egg" => (item, number("eggs")),
        "minecraft:sea_pickle" => (item, number("pickles")),
        "minecraft:snow" => (item, number("layers")),
        "farmersdelight:rich_soil_farmland" => ("farmersdelight:rich_soil".to_owned(), 1),
        "minecraft:farmland" | "minecraft:dirt_path" => ("minecraft:dirt".to_owned(), 1),
        "minecraft:tall_grass" => ("minecraft:short_grass".to_owned(), 2),
        "minecraft:large_fern" => ("minecraft:fern".to_owned(), 2),
        _ => (item, 1),
    };
    Some(vec![asked])
}

fn item_that_places(block: &str, has_item: &mut dyn FnMut(&str) -> bool) -> Option<String> {
    if has_item(block) {
        return Some(block.to_owned());
    }
    if let Some((_, item)) = ITEMS_NAMED_OTHERWISE
        .iter()
        .find(|(named, _)| *named == block)
    {
        return Some((*item).to_owned());
    }
    let standing = block.replacen("wall_", "", 1);
    (standing != block && has_item(&standing)).then_some(standing)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::structure::Structure;

    const NO_ITEM: [&str; 10] = [
        "farmersdelight:cabbages",
        "minecraft:wall_torch",
        "minecraft:oak_wall_sign",
        "minecraft:potted_allium",
        "minecraft:water",
        "minecraft:redstone_wire",
        "create:powered_shaft",
        "create:belt",
        "create:andesite_encased_shaft",
        "simulated:gray_symmetric_sail",
    ];

    fn state(name: &str, properties: &[(&str, &str)]) -> State {
        State {
            name: name.to_owned(),
            properties: properties
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
            ..State::default()
        }
    }

    fn checklist(placed: &[(State, u32)]) -> Checklist {
        let mut structure = Structure::default();
        for (index, (state, count)) in placed.iter().enumerate() {
            structure.palette.push(state.clone());
            for at in 0..*count {
                structure.blocks.extend([at, 0, index as u32, index as u32]);
            }
        }
        of(&structure.palette, &[&structure.blocks], &mut |id| {
            !NO_ITEM.contains(&id)
        })
    }

    fn items(checklist: &Checklist) -> Vec<(&str, u32)> {
        checklist
            .items
            .iter()
            .map(|(item, count)| (item.as_str(), *count))
            .collect()
    }

    fn rows(checklist: &Checklist) -> Vec<&str> {
        checklist
            .rows
            .iter()
            .map(|row| row.as_deref().unwrap_or("none"))
            .collect()
    }

    #[test]
    fn entities_ask_for_what_the_schematicannon_asks_for_them() {
        let entity = |id: &str, stacks: &[(&str, u32)]| Entity {
            id: id.to_owned(),
            stacks: stacks
                .iter()
                .map(|(item, count)| ((*item).to_owned(), *count))
                .collect(),
        };
        let mut entities = vec![
            entity("minecraft:item_frame", &[("minecraft:diamond", 1)]),
            entity("minecraft:glow_item_frame", &[]),
            entity(
                "minecraft:armor_stand",
                &[("minecraft:iron_helmet", 1), ("minecraft:arrow", 16)],
            ),
            entity("create:crafting_blueprint", &[]),
            entity("simulated:contraption_diagram", &[]),
            entity("create:super_glue", &[]),
            entity("createbigcannons:pitch_contraption", &[]),
            entity("powergrid:cord", &[("powergrid:copper_cord", 1)]),
        ];
        entities.extend((0..101).map(|_| entity("simulated:honey_glue", &[])));
        let mut asked = BTreeMap::from([("minecraft:arrow".to_owned(), 4)]);
        add_entities(&mut asked, &entities);
        let asked: Vec<(&str, u32)> = asked
            .iter()
            .map(|(item, count)| (item.as_str(), *count))
            .collect();
        assert_eq!(
            asked,
            [
                ("create:crafting_blueprint", 1),
                ("create:super_glue", 1),
                ("minecraft:armor_stand", 1),
                ("minecraft:arrow", 20),
                ("minecraft:diamond", 1),
                ("minecraft:glow_item_frame", 1),
                ("minecraft:iron_helmet", 1),
                ("minecraft:item_frame", 1),
                ("simulated:contraption_diagram", 1),
                ("simulated:honey_glue", 2),
            ]
        );

        let mut held = BTreeMap::from([("create:super_glue".to_owned(), 3)]);
        add_entities(&mut held, &[entity("create:super_glue", &[])]);
        assert_eq!(held["create:super_glue"], 4);
        let mut framed = BTreeMap::new();
        let mut shown = vec![entity("minecraft:item_frame", &[("create:super_glue", 1)])];
        shown.extend((0..5).map(|_| entity("create:super_glue", &[])));
        shown.extend((0..100).map(|_| entity("simulated:honey_glue", &[])));
        add_entities(&mut framed, &shown);
        assert_eq!(framed["create:super_glue"], 2);
        assert_eq!(framed["simulated:honey_glue"], 1);
        let mut none = BTreeMap::new();
        add_entities(&mut none, &[]);
        assert!(none.is_empty());
    }

    #[test]
    fn a_plain_block_asks_for_its_item_and_a_double_slab_for_two() {
        let found = checklist(&[
            (state("minecraft:stone", &[]), 3),
            (state("minecraft:oak_slab", &[("type", "double")]), 2),
            (state("minecraft:oak_slab", &[("type", "top")]), 1),
            (state("minecraft:sea_pickle", &[("pickles", "3")]), 1),
            (state("minecraft:snow", &[("layers", "4")]), 2),
            (state("minecraft:farmland", &[]), 2),
            (state("minecraft:dirt_path", &[]), 1),
            (state("minecraft:tall_grass", &[("half", "lower")]), 1),
            (state("minecraft:tall_grass", &[("half", "upper")]), 1),
        ]);
        assert_eq!(
            items(&found),
            [
                ("minecraft:dirt", 3),
                ("minecraft:oak_slab", 5),
                ("minecraft:sea_pickle", 3),
                ("minecraft:short_grass", 2),
                ("minecraft:snow", 8),
                ("minecraft:stone", 3),
            ]
        );
        assert_eq!(
            rows(&found),
            [
                "minecraft:stone",
                "minecraft:oak_slab",
                "minecraft:oak_slab",
                "minecraft:sea_pickle",
                "minecraft:snow",
                "minecraft:dirt",
                "minecraft:dirt",
                "minecraft:short_grass",
                "minecraft:short_grass",
            ]
        );
    }

    #[test]
    fn the_second_half_of_a_door_or_a_bed_and_a_block_without_an_item_ask_for_nothing() {
        let found = checklist(&[
            (state("minecraft:oak_door", &[("half", "lower")]), 2),
            (state("minecraft:oak_door", &[("half", "upper")]), 2),
            (state("minecraft:red_bed", &[("part", "foot")]), 1),
            (state("minecraft:red_bed", &[("part", "head")]), 1),
            (state("minecraft:piston_head", &[]), 1),
            (state("minecraft:potted_allium", &[]), 1),
            (state("minecraft:water", &[]), 9),
            (state("create:powered_shaft", &[]), 1),
            (state("minecraft:oak_stairs", &[("half", "top")]), 1),
        ]);
        assert_eq!(
            items(&found),
            [
                ("minecraft:oak_door", 2),
                ("minecraft:oak_stairs", 1),
                ("minecraft:red_bed", 1),
            ]
        );
        assert_eq!(
            rows(&found),
            [
                "minecraft:oak_door",
                "minecraft:oak_door",
                "minecraft:red_bed",
                "minecraft:red_bed",
                "none",
                "none",
                "none",
                "none",
                "minecraft:oak_stairs",
            ]
        );
    }

    #[test]
    fn an_entry_no_block_uses_has_no_row() {
        let found = checklist(&[
            (state("minecraft:stone", &[]), 0),
            (state("minecraft:dirt", &[]), 1),
        ]);
        assert_eq!(items(&found), [("minecraft:dirt", 1)]);
        assert_eq!(rows(&found), ["none", "minecraft:dirt"]);
    }

    #[test]
    fn a_block_on_a_wall_and_a_crop_ask_for_the_item_that_places_them() {
        let found = checklist(&[
            (state("minecraft:wall_torch", &[]), 4),
            (state("minecraft:torch", &[]), 1),
            (state("minecraft:oak_wall_sign", &[]), 2),
            (state("minecraft:redstone_wire", &[]), 7),
            (state("farmersdelight:cabbages", &[("age", "3")]), 2),
        ]);
        assert_eq!(
            items(&found),
            [
                ("farmersdelight:cabbage_seeds", 2),
                ("minecraft:oak_sign", 2),
                ("minecraft:redstone", 7),
                ("minecraft:torch", 5),
            ]
        );
        assert_eq!(
            rows(&found),
            [
                "minecraft:torch",
                "minecraft:torch",
                "minecraft:oak_sign",
                "minecraft:redstone",
                "farmersdelight:cabbage_seeds",
            ]
        );
    }

    #[test]
    fn a_copycat_asks_for_itself_by_its_parts_and_for_what_it_used_up() {
        let mut slab = state("copycats:copycat_slab", &[("type", "double")]);
        slab.data.held.insert("minecraft:stone".to_owned(), 2);
        let mut layer = state("copycats:copycat_layer", &[("layers", "3")]);
        layer.data.held.insert("minecraft:stone".to_owned(), 1);
        let mut step = state("create:copycat_step", &[]);
        step.data.held.insert("minecraft:oak_planks".to_owned(), 1);
        let mut upper = state("copycats:copycat_door", &[("half", "upper")]);
        upper.data.held.insert("minecraft:glass".to_owned(), 1);
        let found = checklist(&[
            (slab, 2),
            (layer, 1),
            (step, 4),
            (upper, 1),
            (
                state(
                    "copycats:copycat_half_layer",
                    &[("positive_layers", "2"), ("negative_layers", "5")],
                ),
                1,
            ),
            (
                state(
                    "copycats:copycat_board",
                    &[("up", "true"), ("down", "true"), ("north", "false")],
                ),
                2,
            ),
            (
                state(
                    "copycats:copycat_byte",
                    &[
                        ("top_northeast", "true"),
                        ("bottom_southwest", "true"),
                        ("top_northwest", "true"),
                        ("waterlogged", "true"),
                    ],
                ),
                1,
            ),
            (state("copycats:copycat_layer", &[("layers", "0")]), 1),
        ]);
        assert_eq!(
            items(&found),
            [
                ("copycats:copycat_board", 4),
                ("copycats:copycat_byte", 3),
                ("copycats:copycat_half_layer", 7),
                ("copycats:copycat_layer", 3),
                ("copycats:copycat_slab", 4),
                ("create:copycat_step", 4),
                ("minecraft:oak_planks", 4),
                ("minecraft:stone", 5),
            ]
        );
        assert_eq!(
            rows(&found),
            [
                "copycats:copycat_slab",
                "copycats:copycat_layer",
                "create:copycat_step",
                "none",
                "copycats:copycat_half_layer",
                "copycats:copycat_board",
                "copycats:copycat_byte",
                "copycats:copycat_layer",
            ]
        );
    }

    #[test]
    fn the_blocks_create_builds_from_other_items_ask_for_those() {
        let mut gauge = state("create:factory_gauge", &[]);
        gauge.data.held.insert("create:factory_gauge".to_owned(), 3);
        let found = checklist(&[
            (state("create:belt", &[("part", "start")]), 1),
            (state("create:belt", &[("part", "middle")]), 5),
            (state("create:belt", &[("part", "end")]), 1),
            (state("create:andesite_encased_shaft", &[]), 2),
            (state("createcasing:brass_encased_cogwheel", &[]), 1),
            (state("create:brass_encased_large_cogwheel", &[]), 1),
            (state("create:metal_girder_encased_shaft", &[]), 1),
            (state("create:glass_fluid_pipe", &[]), 3),
            (state("create:blaze_burner", &[("blaze", "none")]), 1),
            (state("create:blaze_burner", &[("blaze", "kindled")]), 1),
            (state("create:red_nixie_tube", &[]), 2),
            (state("create:small_bogey", &[]), 2),
            (
                state("create:cart_assembler", &[("rail_type", "powered_rail")]),
                1,
            ),
            (gauge, 1),
            (state("simulated:gray_symmetric_sail", &[]), 6),
            (state("simulated:white_symmetric_sail", &[]), 1),
            (state("aeronautics:light_gray_envelope", &[]), 2),
        ]);
        assert_eq!(
            items(&found),
            [
                ("aeronautics:white_envelope", 2),
                ("create:belt_connector", 1),
                ("create:blaze_burner", 1),
                ("create:cart_assembler", 1),
                ("create:cogwheel", 1),
                ("create:empty_blaze_burner", 1),
                ("create:factory_gauge", 3),
                ("create:fluid_pipe", 3),
                ("create:large_cogwheel", 1),
                ("create:metal_girder", 1),
                ("create:nixie_tube", 2),
                ("create:railway_casing", 2),
                ("create:shaft", 5),
                ("minecraft:powered_rail", 1),
                ("simulated:white_symmetric_sail", 7),
            ]
        );
        assert_eq!(
            rows(&found),
            [
                "create:belt_connector",
                "create:belt_connector",
                "create:belt_connector",
                "create:shaft",
                "create:cogwheel",
                "create:large_cogwheel",
                "create:metal_girder",
                "create:fluid_pipe",
                "create:empty_blaze_burner",
                "create:blaze_burner",
                "create:nixie_tube",
                "create:railway_casing",
                "create:cart_assembler",
                "create:factory_gauge",
                "simulated:white_symmetric_sail",
                "simulated:white_symmetric_sail",
                "aeronautics:white_envelope",
            ]
        );
    }

    #[test]
    fn a_more_girder_strut_asks_for_its_share_of_its_beams() {
        use crate::struts::{Beam, Strut};
        let strut = |beams: &[([i32; 3], u32)]| {
            let mut strut = state("createmoregirder:iron_truss_strut", &[("facing", "up")]);
            strut.data.strut = Some(Strut {
                sunk: false,
                beams: beams
                    .iter()
                    .map(|(offset, cost)| Beam {
                        offset: *offset,
                        cost: *cost,
                        peer: None,
                        taut: false,
                    })
                    .collect(),
            });
            strut
        };
        let mut cable = state("bits_n_bobs:cable_girder_strut", &[]);
        cable.data.strut = strut(&[([4, 0, 0], 9)]).data.strut;
        let found = checklist(&[
            (strut(&[([6, 0, 0], 7)]), 1),
            (strut(&[([-6, 0, 0], 7)]), 1),
            (strut(&[([0, 0, 3], 3), ([0, -4, 0], 4)]), 2),
            (state("createmoregirder:iron_truss_strut", &[]), 1),
            (cable, 2),
        ]);
        assert_eq!(
            items(&found),
            [
                ("bits_n_bobs:cable_girder_strut", 2),
                ("createmoregirder:iron_truss_strut", 4 + 3 + 2 * 4 + 1),
            ]
        );
    }

    #[test]
    fn more_girder_asks_for_the_girder_around_a_shaft_and_for_what_a_copycat_copies() {
        use crate::{
            structure::Material,
            struts::{Beam, Strut},
        };
        let copying = |name: &str, copied: &str| {
            let mut copycat = state(name, &[]);
            copycat.data.materials.insert(
                MATERIAL.to_owned(),
                Material {
                    name: copied.to_owned(),
                    properties: BTreeMap::new(),
                },
            );
            copycat
        };
        let mut strut = copying("createmoregirder:copycat_truss_strut", "minecraft:oak_log");
        strut.data.strut = Some(Strut {
            sunk: false,
            beams: vec![Beam {
                offset: [5, 0, 0],
                cost: 7,
                peer: None,
                taut: false,
            }],
        });
        let mut shaft = state("create:shaft", &[]);
        shaft
            .data
            .held
            .insert("createmoregirder:brass_bracket".to_owned(), 1);
        let found = checklist(&[
            (
                state("createmoregirder:waxed_copper_truss_encased_shaft", &[]),
                2,
            ),
            (
                copying(
                    "createmoregirder:copycat_beam_encased_shaft",
                    "minecraft:oak_planks",
                ),
                1,
            ),
            (
                copying("createmoregirder:copycat_truss", "minecraft:stone"),
                3,
            ),
            (state("createmoregirder:copycat_beam", &[]), 1),
            (strut, 1),
            (shaft, 2),
        ]);
        assert_eq!(
            items(&found),
            [
                ("create:shaft", 5),
                ("createmoregirder:brass_bracket", 2),
                ("createmoregirder:copycat_beam", 2),
                ("createmoregirder:copycat_truss", 3),
                ("createmoregirder:copycat_truss_strut", 4),
                ("createmoregirder:waxed_copper_truss", 2),
                ("minecraft:oak_log", 4),
                ("minecraft:oak_planks", 1),
                ("minecraft:stone", 3),
            ]
        );
        assert_eq!(
            rows(&found),
            [
                "create:shaft",
                "create:shaft",
                "createmoregirder:copycat_truss",
                "createmoregirder:copycat_beam",
                "createmoregirder:copycat_truss_strut",
                "create:shaft",
            ]
        );
    }

    #[test]
    fn every_part_of_a_belt_is_one_row_also_when_its_start_is_cut_off() {
        let whole = checklist(&[
            (state("create:belt", &[("part", "end")]), 1),
            (state("create:belt", &[("part", "middle")]), 2),
            (state("create:belt", &[("part", "start")]), 1),
        ]);
        assert_eq!(rows(&whole), ["create:belt_connector"; 3]);
        let cut = checklist(&[
            (state("create:belt", &[("part", "middle")]), 2),
            (state("create:belt", &[("part", "end")]), 1),
        ]);
        assert_eq!(items(&cut), [("create:shaft", 1)]);
        assert_eq!(rows(&cut), ["create:shaft"; 2]);
        let middle = checklist(&[(state("create:belt", &[("part", "middle")]), 4)]);
        assert!(middle.items.is_empty());
        assert_eq!(rows(&middle), ["none"]);
    }
}
