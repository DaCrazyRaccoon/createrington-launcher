use std::io::Write;

use flate2::{write::GzEncoder, Compression};
use launcher_nbt::{BYTE, COMPOUND, DOUBLE, END, FLOAT, INT, INT_ARRAY, LIST, STRING};

use super::*;
use crate::{facing::Facing, struts::Peer};

pub(crate) fn string(text: &str) -> Vec<u8> {
    let mut bytes = (text.len() as u16).to_be_bytes().to_vec();
    bytes.extend_from_slice(text.as_bytes());
    bytes
}

pub(crate) fn entry(kind: u8, name: &str, payload: &[u8]) -> Vec<u8> {
    let mut bytes = vec![kind];
    bytes.extend(string(name));
    bytes.extend_from_slice(payload);
    bytes
}

fn ints(values: &[i32]) -> Vec<u8> {
    let mut bytes = vec![INT];
    bytes.extend((values.len() as i32).to_be_bytes());
    for value in values {
        bytes.extend(value.to_be_bytes());
    }
    bytes
}

fn state(name: &str, properties: &[(&str, &str)]) -> Vec<u8> {
    let mut bytes = entry(STRING, "Name", &string(name));
    if !properties.is_empty() {
        let mut inner = Vec::new();
        for (key, value) in properties {
            inner.extend(entry(STRING, key, &string(value)));
        }
        inner.push(END);
        bytes.extend(entry(COMPOUND, "Properties", &inner));
    }
    bytes.push(END);
    bytes
}

pub(crate) fn list_of_compounds(items: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes = vec![COMPOUND];
    bytes.extend((items.len() as i32).to_be_bytes());
    for item in items {
        bytes.extend(item);
    }
    bytes
}

fn block(pos: [i32; 3], index: i32, with_nbt: bool) -> Vec<u8> {
    let mut bytes = entry(LIST, "pos", &ints(&pos));
    bytes.extend(entry(INT, "state", &index.to_be_bytes()));
    if with_nbt {
        let mut nbt = entry(STRING, "id", &string("create:belt"));
        nbt.extend(entry(LIST, "Items", &[END, 0, 0, 0, 0]));
        nbt.push(END);
        bytes.extend(entry(COMPOUND, "nbt", &nbt));
    }
    bytes.push(END);
    bytes
}

/// A structure as Create writes it, packed: a 2 x 2 x 1 frame with a shaft, a stone, and air that is listed.
pub(crate) fn structure_nbt() -> Vec<u8> {
    packed(frame())
}

/// The same frame as Create writes it with Sable in the pack, packed: next to it a sub-level of a stone under a shaft, a quarter turn about the y axis, and one the file gives no place.
pub(crate) fn moving_structure_nbt() -> Vec<u8> {
    let mut root = frame();
    root.extend(entry(
        LIST,
        "sub_levels",
        &list_of_compounds(&[
            turret(Some([0.5, 2.0, 0.25]), Some([0.0, 2.0, 0.0, 2.0])),
            turret(None, Some([0.0, 0.0, 0.0, 1.0])),
        ]),
    ));
    packed(root)
}

/// A structure of blocks that are drawn from their block data, packed: a girder that ends on a stone with a strut on it, a second strut three blocks east with a beam between the two, a bogey that names its style, a dyed belt under an andesite casing with a cover, a copycat beam that copies stone, and a shaft in a bracket.
pub(crate) fn code_drawn_structure_nbt() -> Vec<u8> {
    let strut = |toward: i32| {
        compound(&[
            entry(STRING, "id", &string("createmoregirder:girder_strut")),
            entry(
                LIST,
                "Connections",
                &connections(&[([toward, 0, 0], Some(3), None)]),
            ),
        ])
    };
    let bogey = compound(&[
        entry(STRING, "id", &string("create:bogey")),
        entry(
            COMPOUND,
            "BogeyData",
            &compound(&[entry(STRING, "BogeyStyle", &string("create:standard"))]),
        ),
    ]);
    let belt = compound(&[
        entry(STRING, "id", &string("create:belt")),
        entry(STRING, "Casing", &string("ANDESITE")),
        entry(BYTE, "Covered", &[1]),
        entry(STRING, "Dye", &string("RED")),
    ]);
    let copying = compound(&[entry(
        COMPOUND,
        "MimickedState",
        &compound(&[entry(STRING, "Name", &string("minecraft:stone"))]),
    )]);
    let held = compound(&[entry(
        COMPOUND,
        "Bracket",
        &compound(&[
            entry(STRING, "Name", &string("create:metal_bracket")),
            entry(
                COMPOUND,
                "Properties",
                &compound(&[entry(STRING, "type", &string("shaft"))]),
            ),
        ]),
    )]);
    let palette = list_of_compounds(&[
        state("create:small_bogey", &[("axis", "z")]),
        state(
            "create:belt",
            &[
                ("slope", "horizontal"),
                ("part", "start"),
                ("facing", "north"),
            ],
        ),
        state("createmoregirder:andesite_truss_strut", &[("facing", "up")]),
        state(
            "createmoregirder:copycat_beam",
            &[("x", "false"), ("z", "true")],
        ),
        state("minecraft:stone", &[]),
        state(
            "createmoregirder:andesite_truss",
            &[("x", "true"), ("z", "false")],
        ),
        state("create:shaft", &[("axis", "x")]),
    ]);
    let blocks = list_of_compounds(&[
        block([0, 0, 0], 4, false),
        block([1, 0, 0], 5, false),
        copycat([1, 1, 0], 2, &strut(3)),
        copycat([4, 1, 0], 2, &strut(-3)),
        copycat([0, 0, 2], 0, &bogey),
        copycat([2, 0, 2], 1, &belt),
        copycat([4, 0, 2], 3, &copying),
        copycat([0, 1, 2], 6, &held),
    ]);
    let mut root = vec![COMPOUND, 0, 0];
    root.extend(entry(LIST, "size", &ints(&[5, 2, 3])));
    root.extend(entry(LIST, "palette", &palette));
    root.extend(entry(LIST, "blocks", &blocks));
    packed(root)
}

/// A lone strut of Bits 'n Bobs that faces up, packed, with a beam toward each of the offsets whose data says the strut there faces down.
pub(crate) fn strut_structure_nbt(toward: &[[i32; 3]]) -> Vec<u8> {
    let beams: Vec<_> = toward
        .iter()
        .map(|offset| (*offset, None, Some(0)))
        .collect();
    let strut = compound(&[
        entry(STRING, "id", &string("bits_n_bobs:girder_strut")),
        entry(LIST, "Connections", &connections(&beams)),
    ]);
    let palette = list_of_compounds(&[state("bits_n_bobs:girder_strut", &[("facing", "up")])]);
    let mut root = vec![COMPOUND, 0, 0];
    root.extend(entry(LIST, "size", &ints(&[1, 1, 1])));
    root.extend(entry(LIST, "palette", &palette));
    root.extend(entry(
        LIST,
        "blocks",
        &list_of_compounds(&[copycat([0, 0, 0], 0, &strut)]),
    ));
    packed(root)
}

fn doubles(values: &[(&str, f64)]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for (name, value) in values {
        bytes.extend(entry(DOUBLE, name, &value.to_be_bytes()));
    }
    bytes.push(END);
    bytes
}

fn turret(position: Option<[f64; 3]>, orientation: Option<[f64; 4]>) -> Vec<u8> {
    turret_with(position, orientation, &[])
}

fn entity_list(entities: &[Vec<u8>]) -> Vec<u8> {
    if entities.is_empty() {
        return vec![END, 0, 0, 0, 0];
    }
    list_of_compounds(entities)
}

fn turret_with(
    position: Option<[f64; 3]>,
    orientation: Option<[f64; 4]>,
    entities: &[Vec<u8>],
) -> Vec<u8> {
    let palette = list_of_compounds(&[
        state("minecraft:stone", &[]),
        state("minecraft:air", &[]),
        state("create:shaft", &[("axis", "x")]),
    ]);
    let blocks = list_of_compounds(&[
        block([0, 0, 0], 0, false),
        block([0, 1, 0], 2, true),
        block([0, 2, 0], 1, false),
    ]);
    let mut part = entry(LIST, "size", &ints(&[1, 3, 1]));
    part.extend(entry(LIST, "blocks", &blocks));
    part.extend(entry(LIST, "palette", &palette));
    part.extend(entry(LIST, "entities", &entity_list(entities)));
    part.extend(entry(11, "uuid", &[0, 0, 0, 1, 0, 0, 0, 7]));
    if let Some([x, y, z]) = position {
        part.extend(entry(
            COMPOUND,
            "position",
            &doubles(&[("z", z), ("x", x), ("y", y)]),
        ));
    }
    if let Some([x, y, z, w]) = orientation {
        part.extend(entry(
            COMPOUND,
            "orientation",
            &doubles(&[("z", z), ("x", x), ("w", w), ("y", y)]),
        ));
    }
    part.push(END);
    part
}

fn packed(mut root: Vec<u8>) -> Vec<u8> {
    root.push(END);
    let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(&root).unwrap();
    encoder.finish().unwrap()
}

fn frame() -> Vec<u8> {
    frame_with(&[])
}

fn frame_with(entities: &[Vec<u8>]) -> Vec<u8> {
    let palette = list_of_compounds(&[
        state("minecraft:air", &[]),
        state("create:shaft", &[("axis", "y"), ("waterlogged", "false")]),
        state("minecraft:stone", &[]),
    ]);
    let blocks = list_of_compounds(&[
        block([0, 0, 0], 1, true),
        block([1, 0, 0], 2, false),
        block([0, 1, 0], 0, false),
    ]);
    let mut root = vec![COMPOUND, 0, 0];
    root.extend(entry(INT, "DataVersion", &3955i32.to_be_bytes()));
    root.extend(entry(LIST, "size", &ints(&[2, 2, 1])));
    root.extend(entry(LIST, "entities", &entity_list(entities)));
    root.extend(entry(LIST, "blocks", &blocks));
    root.extend(entry(LIST, "palette", &palette));
    root
}

#[test]
fn the_sub_levels_are_read_into_the_same_palette_with_their_place_and_turn() {
    let bytes = unpack(&moving_structure_nbt()).unwrap();
    let structure = read(&bytes).unwrap();
    assert_eq!(structure.size, [2, 2, 1]);
    assert_eq!(structure.blocks, vec![0, 0, 0, 1, 1, 0, 0, 2]);
    let names: Vec<&str> = structure
        .palette
        .iter()
        .map(|state| state.name.as_str())
        .collect();
    assert_eq!(
        names,
        [
            "minecraft:air",
            "create:shaft",
            "minecraft:stone",
            "minecraft:stone",
            "minecraft:air",
            "create:shaft"
        ]
    );
    assert_eq!(structure.palette[5].properties["axis"], "x");
    let [part] = structure.sub_levels.as_slice() else {
        panic!("one sub-level has a place: {:?}", structure.sub_levels);
    };
    assert_eq!(part.size, [1, 3, 1]);
    assert_eq!(part.blocks, vec![0, 0, 0, 3, 0, 1, 0, 5]);
    assert_eq!(part.position, [0.5, 2.0, 0.25]);
    let half = 0.5f64.sqrt();
    for (read, wanted) in part.orientation.iter().zip([0.0, half, 0.0, half]) {
        assert!((read - wanted).abs() < 1e-12, "{:?}", part.orientation);
    }
    assert_eq!(structure.moving_blocks(), [part.blocks.as_slice()]);
    assert_eq!(measure(&bytes).unwrap(), ([2, 2, 1], 4));
    for end in 0..bytes.len() - 1 {
        assert!(read(&bytes[..end]).is_err(), "cut at {end}");
    }
}

#[test]
fn a_sub_level_without_a_usable_place_or_a_structure_is_left_out() {
    let with = |parts: &[Vec<u8>]| {
        let mut root = frame();
        root.extend(entry(LIST, "sub_levels", &list_of_compounds(parts)));
        root.push(END);
        read(&root).unwrap()
    };
    let upright = Some([0.0, 0.0, 0.0, 1.0]);
    for part in [
        turret(Some([0.0, 0.0, 0.0]), None),
        turret(Some([0.0, 0.0, 0.0]), Some([0.0, 0.0, 0.0, 0.0])),
        turret(Some([0.0, f64::NAN, 0.0]), upright),
        turret(Some([0.0, 0.0, 1e300]), upright),
        turret(Some([0.0, 0.0, 0.0]), Some([f64::INFINITY, 0.0, 0.0, 1.0])),
        compound(&[
            entry(
                COMPOUND,
                "position",
                &doubles(&[("x", 0.0), ("y", 0.0), ("z", 0.0)]),
            ),
            entry(
                COMPOUND,
                "orientation",
                &doubles(&[("x", 0.0), ("y", 0.0), ("z", 0.0), ("w", 1.0)]),
            ),
        ]),
    ] {
        let structure = with(&[part]);
        assert!(structure.sub_levels.is_empty());
        assert_eq!(structure.palette.len(), 3);
    }
    let mut nested = turret(Some([0.0, 0.0, 0.0]), upright);
    nested.pop();
    nested.extend(entry(
        LIST,
        "sub_levels",
        &list_of_compounds(&[turret(Some([0.0, 0.0, 0.0]), upright)]),
    ));
    nested.push(END);
    assert_eq!(with(&[nested]).sub_levels.len(), 1);

    let mut numbers = frame();
    numbers.extend(entry(LIST, "sub_levels", &ints(&[1, 2, 3])));
    numbers.push(END);
    assert!(read(&numbers).unwrap().sub_levels.is_empty());
}

#[test]
fn a_block_outside_its_sub_level_is_refused() {
    let palette = list_of_compounds(&[state("minecraft:stone", &[])]);
    for (pos, index) in [([0, 1, 0], 0), ([0, 0, 0], 3)] {
        let mut part = entry(LIST, "size", &ints(&[1, 1, 1]));
        part.extend(entry(LIST, "palette", &palette));
        part.extend(entry(
            LIST,
            "blocks",
            &list_of_compounds(&[block(pos, index, false)]),
        ));
        part.extend(entry(
            COMPOUND,
            "position",
            &doubles(&[("x", 0.0), ("y", 0.0), ("z", 0.0)]),
        ));
        part.extend(entry(
            COMPOUND,
            "orientation",
            &doubles(&[("x", 0.0), ("y", 0.0), ("z", 0.0), ("w", 1.0)]),
        ));
        part.push(END);
        let mut root = frame();
        root.extend(entry(LIST, "sub_levels", &list_of_compounds(&[part])));
        root.push(END);
        assert_eq!(
            read(&root),
            Err(StructureError::BadBlock),
            "{pos:?} {index}"
        );
    }
}

#[test]
fn a_structure_is_read_without_its_air() {
    let bytes = unpack(&structure_nbt()).unwrap();
    let structure = read(&bytes).unwrap();
    assert_eq!(structure.size, [2, 2, 1]);
    assert_eq!(structure.palette.len(), 3);
    assert_eq!(structure.palette[1].name, "create:shaft");
    assert_eq!(structure.palette[1].properties["axis"], "y");
    assert_eq!(structure.blocks, vec![0, 0, 0, 1, 1, 0, 0, 2]);
    assert_eq!(
        structure.block_entities.iter().collect::<Vec<_>>(),
        ["create:shaft"]
    );
    assert_eq!(measure(&bytes).unwrap(), ([2, 2, 1], 2));
}

pub(crate) fn compound(entries: &[Vec<u8>]) -> Vec<u8> {
    let mut bytes: Vec<u8> = entries.concat();
    bytes.push(END);
    bytes
}

fn copycat(pos: [i32; 3], index: i32, nbt: &[u8]) -> Vec<u8> {
    let mut bytes = entry(LIST, "pos", &ints(&pos));
    bytes.extend(entry(INT, "state", &index.to_be_bytes()));
    bytes.extend(entry(COMPOUND, "nbt", nbt));
    bytes.push(END);
    bytes
}

#[test]
fn a_copycat_gets_a_palette_entry_of_its_own_per_material() {
    let stone = compound(&[entry(STRING, "Name", &string("minecraft:stone"))]);
    let pillar = compound(&[
        entry(STRING, "Name", &string("minecraft:quartz_pillar")),
        entry(
            COMPOUND,
            "Properties",
            &compound(&[entry(STRING, "axis", &string("z"))]),
        ),
    ]);
    let base = compound(&[entry(STRING, "Name", &string("create:copycat_base"))]);
    let part = |material: &[u8]| {
        compound(&[
            entry(1, "enableCT", &[1]),
            entry(COMPOUND, "material", material),
            entry(COMPOUND, "consumedItem", &compound(&[])),
        ])
    };
    let palette = list_of_compounds(&[
        state("copycats:copycat_slope", &[("facing", "east")]),
        state("copycats:copycat_slab", &[("type", "bottom")]),
    ]);
    let blocks = list_of_compounds(&[
        copycat(
            [0, 0, 0],
            0,
            &compound(&[
                entry(STRING, "id", &string("copycats:copycat")),
                entry(COMPOUND, "Material", &stone),
            ]),
        ),
        copycat(
            [1, 0, 0],
            0,
            &compound(&[entry(COMPOUND, "Material", &pillar)]),
        ),
        copycat(
            [2, 0, 0],
            0,
            &compound(&[entry(COMPOUND, "Material", &stone)]),
        ),
        copycat(
            [3, 0, 0],
            0,
            &compound(&[entry(COMPOUND, "Material", &base)]),
        ),
        copycat(
            [4, 0, 0],
            1,
            &compound(&[entry(
                COMPOUND,
                "material_data",
                &compound(&[
                    entry(COMPOUND, "bottom", &part(&stone)),
                    entry(COMPOUND, "top", &part(&base)),
                ]),
            )]),
        ),
        block([5, 0, 0], 1, true),
    ]);
    let mut root = vec![COMPOUND, 0, 0];
    root.extend(entry(LIST, "size", &ints(&[6, 1, 1])));
    root.extend(entry(LIST, "palette", &palette));
    root.extend(entry(LIST, "blocks", &blocks));
    root.push(END);
    let structure = read(&root).unwrap();
    assert_eq!(
        structure.blocks,
        vec![0, 0, 0, 2, 1, 0, 0, 3, 2, 0, 0, 2, 3, 0, 0, 0, 4, 0, 0, 4, 5, 0, 0, 1]
    );
    assert_eq!(structure.palette.len(), 5);
    let slope = &structure.palette[2];
    assert_eq!(slope.name, "copycats:copycat_slope");
    assert_eq!(slope.properties["facing"], "east");
    assert_eq!(slope.data.materials.len(), 1);
    assert_eq!(slope.data.materials[MATERIAL].name, "minecraft:stone");
    assert!(slope.data.materials[MATERIAL].properties.is_empty());
    let of_pillar = &structure.palette[3].data.materials[MATERIAL];
    assert_eq!(of_pillar.name, "minecraft:quartz_pillar");
    assert_eq!(of_pillar.properties["axis"], "z");
    let slab = &structure.palette[4];
    assert_eq!(slab.name, "copycats:copycat_slab");
    assert_eq!(slab.data.materials.keys().collect::<Vec<_>>(), ["bottom"]);
    assert_eq!(slab.data.materials["bottom"].name, "minecraft:stone");
    assert!(structure.palette[0].data.materials.is_empty());
    assert_eq!(measure(&root).unwrap(), ([6, 1, 1], 6));
}

#[test]
fn a_block_keeps_the_items_its_data_holds_for_the_game_to_ask_for() {
    let stone = compound(&[entry(STRING, "Name", &string("minecraft:stone"))]);
    let stack = |id: &str, count: i32| {
        compound(&[
            entry(INT, "count", &count.to_be_bytes()),
            entry(STRING, "id", &string(id)),
        ])
    };
    let part = |item: &[u8]| {
        compound(&[
            entry(COMPOUND, "material", &stone),
            entry(COMPOUND, "consumedItem", item),
        ])
    };
    let palette = list_of_compounds(&[
        state("create:copycat_step", &[]),
        state("copycats:copycat_slab", &[("type", "double")]),
        state("create:factory_gauge", &[]),
        state("minecraft:lectern", &[]),
    ]);
    let blocks = list_of_compounds(&[
        copycat(
            [0, 0, 0],
            0,
            &compound(&[
                entry(COMPOUND, "Item", &stack("minecraft:stone", 1)),
                entry(COMPOUND, "Material", &stone),
            ]),
        ),
        copycat(
            [1, 0, 0],
            0,
            &compound(&[
                entry(COMPOUND, "Item", &compound(&[])),
                entry(COMPOUND, "Material", &stone),
            ]),
        ),
        copycat(
            [2, 0, 0],
            1,
            &compound(&[entry(
                COMPOUND,
                "material_data",
                &compound(&[
                    entry(COMPOUND, "bottom", &part(&stack("stone", 1))),
                    entry(COMPOUND, "top", &part(&stack("minecraft:stone", 1))),
                ]),
            )]),
        ),
        copycat(
            [3, 0, 0],
            2,
            &compound(&[
                entry(STRING, "id", &string("create:factory_panel")),
                entry(COMPOUND, "top_left", &compound(&[])),
                entry(COMPOUND, "bottom_right", &compound(&[])),
            ]),
        ),
        copycat(
            [4, 0, 0],
            3,
            &compound(&[entry(COMPOUND, "Item", &stack("minecraft:book", 1))]),
        ),
    ]);
    let mut root = vec![COMPOUND, 0, 0];
    root.extend(entry(LIST, "size", &ints(&[5, 1, 1])));
    root.extend(entry(LIST, "palette", &palette));
    root.extend(entry(LIST, "blocks", &blocks));
    root.push(END);
    let structure = read(&root).unwrap();
    let held = |at: usize| -> Vec<(&str, u32)> {
        let state = structure.blocks[at * 4 + 3] as usize;
        structure.palette[state]
            .data
            .held
            .iter()
            .map(|(item, count)| (item.as_str(), *count))
            .collect()
    };
    assert_eq!(held(0), [("minecraft:stone", 1)]);
    assert!(held(1).is_empty());
    assert_ne!(structure.blocks[3], structure.blocks[7]);
    assert_eq!(held(2), [("minecraft:stone", 2)]);
    assert_eq!(held(3), [("create:factory_gauge", 2)]);
    assert!(held(4).is_empty());
}

#[test]
fn a_bogey_gets_a_palette_entry_of_its_own_per_style() {
    let data = |style: &str, upside_down: u8, is_forwards: u8, direction: &str| {
        compound(&[
            entry(STRING, "id", &string("railways:bogey")),
            entry(
                COMPOUND,
                "BogeyData",
                &compound(&[
                    entry(STRING, "BogeyStyle", &string(style)),
                    entry(BYTE, "UpsideDown", &[upside_down]),
                    entry(BYTE, "IsForwards", &[is_forwards]),
                    entry(STRING, "AssemblyDirection", &string(direction)),
                    entry(INT, "Other", &7i32.to_be_bytes()),
                ]),
            ),
        ])
    };
    let palette = list_of_compounds(&[state("railways:doubleaxle_bogey", &[("axis", "z")])]);
    let blocks = list_of_compounds(&[
        copycat([0, 0, 0], 0, &data("railways:blomberg", 0, 1, "SOUTH")),
        copycat([1, 0, 0], 0, &data("railways:blomberg", 0, 1, "SOUTH")),
        copycat([2, 0, 0], 0, &data("railways:modern", 1, 0, "WEST")),
        block([3, 0, 0], 0, false),
    ]);
    let mut root = vec![COMPOUND, 0, 0];
    root.extend(entry(LIST, "size", &ints(&[4, 1, 1])));
    root.extend(entry(LIST, "palette", &palette));
    root.extend(entry(LIST, "blocks", &blocks));
    root.push(END);
    let structure = read(&root).unwrap();
    assert_eq!(
        structure.blocks,
        vec![0, 0, 0, 1, 1, 0, 0, 1, 2, 0, 0, 2, 3, 0, 0, 0]
    );
    assert_eq!(structure.palette[0].data.bogey, None);
    assert_eq!(
        structure.palette[1].data.bogey,
        Some(Bogey {
            style: Some("railways:blomberg".to_owned()),
            upside_down: false,
            is_forwards: true,
            assembly_direction: Some("SOUTH".to_owned()),
        })
    );
    assert_eq!(structure.palette[1].properties["axis"], "z");
    assert_eq!(
        structure.palette[2].data.bogey,
        Some(Bogey {
            style: Some("railways:modern".to_owned()),
            upside_down: true,
            is_forwards: false,
            assembly_direction: Some("WEST".to_owned()),
        })
    );
}

#[test]
fn a_belt_gets_a_palette_entry_of_its_own_only_when_its_data_changes_its_look() {
    let data = |id: &str, casing: &str, covered: u8, dye: Option<&str>| {
        let mut entries = vec![
            entry(STRING, "id", &string(id)),
            entry(STRING, "Casing", &string(casing)),
            entry(BYTE, "Covered", &[covered]),
            entry(INT, "Length", &5i32.to_be_bytes()),
        ];
        if let Some(dye) = dye {
            entries.push(entry(STRING, "Dye", &string(dye)));
        }
        compound(&entries)
    };
    let palette = list_of_compounds(&[state(
        "create:belt",
        &[("slope", "horizontal"), ("part", "middle")],
    )]);
    let blocks = list_of_compounds(&[
        copycat([0, 0, 0], 0, &data("create:belt", "NONE", 0, None)),
        copycat(
            [1, 0, 0],
            0,
            &data("create:belt", "ANDESITE", 1, Some("LIGHT_BLUE")),
        ),
        copycat([2, 0, 0], 0, &data("create:belt", "BRASS", 0, Some("../x"))),
        copycat([3, 0, 0], 0, &data("create:other", "BRASS", 1, None)),
    ]);
    let mut root = vec![COMPOUND, 0, 0];
    root.extend(entry(LIST, "size", &ints(&[4, 1, 1])));
    root.extend(entry(LIST, "palette", &palette));
    root.extend(entry(LIST, "blocks", &blocks));
    root.push(END);
    let structure = read(&root).unwrap();
    assert_eq!(
        structure.blocks,
        vec![0, 0, 0, 0, 1, 0, 0, 1, 2, 0, 0, 2, 3, 0, 0, 0]
    );
    assert_eq!(
        structure.palette[1].data.belt,
        Some(Belt {
            casing: Casing::Andesite,
            covered: true,
            dye: Some("light_blue".to_owned()),
        })
    );
    assert_eq!(
        structure.palette[2].data.belt,
        Some(Belt {
            casing: Casing::Brass,
            ..Belt::default()
        })
    );
    assert_eq!(structure.palette[1].properties["part"], "middle");
}

#[test]
fn a_frogport_keeps_the_way_it_faces_and_its_goggles() {
    let float = |value: f32| value.to_bits().to_be_bytes();
    let int_array = |values: [i32; 3]| {
        let mut bytes = 3i32.to_be_bytes().to_vec();
        for value in values {
            bytes.extend(value.to_be_bytes());
        }
        bytes
    };
    let placed = compound(&[
        entry(STRING, "id", &string("create:package_frogport")),
        entry(FLOAT, "PlacedYaw", &float(157.5)),
    ]);
    let aimed = compound(&[
        entry(STRING, "id", &string("create:package_frogport")),
        entry(FLOAT, "PlacedYaw", &float(12.0)),
        entry(BYTE, "Goggles", &[1]),
        entry(
            COMPOUND,
            "Target",
            &compound(&[
                entry(STRING, "type", &string("create:train_station")),
                entry(INT_ARRAY, "relative_pos", &int_array([-2, 0, 0])),
            ]),
        ),
    ]);
    let unreadable = compound(&[
        entry(STRING, "id", &string("create:package_frogport")),
        entry(FLOAT, "PlacedYaw", &float(45.0)),
        entry(
            COMPOUND,
            "Target",
            &compound(&[entry(
                COMPOUND,
                "relative_pos",
                &compound(&[entry(INT, "X", &(-2i32).to_be_bytes())]),
            )]),
        ),
    ]);
    let palette = list_of_compounds(&[state("create_vibrant_vaults:lime_package_frogport", &[])]);
    let blocks = list_of_compounds(&[
        copycat([0, 0, 0], 0, &placed),
        copycat([1, 0, 0], 0, &aimed),
        copycat([2, 0, 0], 0, &unreadable),
    ]);
    let mut root = vec![COMPOUND, 0, 0];
    root.extend(entry(LIST, "size", &ints(&[3, 1, 1])));
    root.extend(entry(LIST, "palette", &palette));
    root.extend(entry(LIST, "blocks", &blocks));
    root.push(END);
    let structure = read(&root).unwrap();
    assert_eq!(structure.blocks, vec![0, 0, 0, 1, 1, 0, 0, 2, 2, 0, 0, 3]);
    assert_eq!(
        structure.palette[3].data.frogport,
        Some(Frogport::new(45.0, false))
    );
    assert_eq!(
        structure.palette[1].data.frogport,
        Some(Frogport::new(157.5, false))
    );
    let aimed = structure.palette[2].data.frogport.unwrap();
    assert!(aimed.goggles);
    assert!((aimed.yaw() - 90.0).abs() < 1e-3, "{}", aimed.yaw());
}

#[test]
fn a_tunnel_keeps_the_sides_its_flaps_hang_on() {
    let data = |id: &str, flaps: &[i32]| {
        compound(&[
            entry(STRING, "id", &string(id)),
            entry(LIST, "Flaps", &ints(flaps)),
            entry(LIST, "Sides", &ints(flaps)),
        ])
    };
    let palette = list_of_compounds(&[state("create:brass_tunnel", &[("axis", "x")])]);
    let blocks = list_of_compounds(&[
        copycat([0, 0, 0], 0, &data("create:brass_tunnel", &[4, 5])),
        copycat([1, 0, 0], 0, &data("create:brass_tunnel", &[5, 4, 9])),
        copycat([2, 0, 0], 0, &data("create:brass_tunnel", &[])),
        copycat([3, 0, 0], 0, &data("create:other", &[2])),
    ]);
    let mut root = vec![COMPOUND, 0, 0];
    root.extend(entry(LIST, "size", &ints(&[4, 1, 1])));
    root.extend(entry(LIST, "palette", &palette));
    root.extend(entry(LIST, "blocks", &blocks));
    root.push(END);
    let structure = read(&root).unwrap();
    assert_eq!(
        structure.blocks,
        vec![0, 0, 0, 1, 1, 0, 0, 1, 2, 0, 0, 0, 3, 0, 0, 0]
    );
    assert_eq!(structure.palette[1].data.flaps, Some(1 << 4 | 1 << 5));
    assert_eq!(structure.palette[0].data.flaps, None);
}

#[test]
fn the_first_of_several_palettes_is_read() {
    let first = list_of_compounds(&[state("minecraft:oak_log", &[("axis", "x")])]);
    let second = list_of_compounds(&[state("minecraft:oak_log", &[("axis", "z")])]);
    let mut palettes = vec![LIST];
    palettes.extend(2i32.to_be_bytes());
    palettes.extend(first);
    palettes.extend(second);
    let mut root = vec![COMPOUND, 0, 0];
    root.extend(entry(LIST, "size", &ints(&[1, 1, 1])));
    root.extend(entry(LIST, "palettes", &palettes));
    root.extend(entry(
        LIST,
        "blocks",
        &list_of_compounds(&[block([0, 0, 0], 0, false)]),
    ));
    root.push(END);
    let structure = read(&root).unwrap();
    assert_eq!(structure.palette[0].properties["axis"], "x");
    assert_eq!(structure.blocks, vec![0, 0, 0, 0]);
}

#[test]
fn broken_files_are_refused_and_never_read_past_their_end() {
    let whole = unpack(&structure_nbt()).unwrap();
    for end in 0..whole.len() - 1 {
        assert!(read(&whole[..end]).is_err(), "cut at {end}");
    }
    assert_eq!(read(&[8, 0, 0]), Err(NbtError::NoRoot.into()));
    assert_eq!(
        read(&[COMPOUND, 0, 0, END]),
        Err(StructureError::NotAStructure)
    );
    assert!(unpack(&[0x1f, 0x8b, 0, 0]).is_err());
}

#[test]
fn a_block_outside_the_structure_or_the_palette_is_refused() {
    for (pos, index) in [([2, 0, 0], 0), ([0, -1, 0], 0), ([0, 0, 0], 5)] {
        let mut root = vec![COMPOUND, 0, 0];
        root.extend(entry(LIST, "size", &ints(&[2, 2, 2])));
        root.extend(entry(
            LIST,
            "palette",
            &list_of_compounds(&[state("minecraft:stone", &[])]),
        ));
        root.extend(entry(
            LIST,
            "blocks",
            &list_of_compounds(&[block(pos, index, false)]),
        ));
        root.push(END);
        assert_eq!(
            read(&root),
            Err(StructureError::BadBlock),
            "{pos:?} {index}"
        );
    }
}

#[test]
fn what_a_file_builds_is_held_to_its_room_whatever_it_is_built_of() {
    const ITEMS: usize = 1000;
    let empties = list_of_compounds(&vec![vec![END]; ITEMS]);
    let names: Vec<String> = (0..ITEMS).map(|number| number.to_string()).collect();
    let stone = || list_of_compounds(&[state("minecraft:stone", &[])]);
    let structure = |palette: &[u8], blocks: &[Vec<u8>], more: &[u8]| {
        let mut bytes = vec![COMPOUND, 0, 0];
        bytes.extend(entry(LIST, "size", &ints(&[ITEMS as i32, 1, 1])));
        bytes.extend(entry(LIST, "palette", palette));
        bytes.extend(entry(LIST, "blocks", &list_of_compounds(blocks)));
        bytes.extend_from_slice(more);
        bytes.push(END);
        bytes
    };
    let listing = |list: &str, items: &[u8]| structure(&stone(), &[], &entry(LIST, list, items));
    let with_data = |tag: Vec<u8>| {
        let block = copycat([0, 0, 0], 0, &compound(&[tag]));
        structure(&stone(), &[block], &[])
    };
    let with_parts = |tag: &str| {
        let parts: Vec<Vec<u8>> = names
            .iter()
            .map(|part| entry(COMPOUND, part, &compound(&[entry(COMPOUND, tag, &[END])])))
            .collect();
        with_data(entry(COMPOUND, "material_data", &compound(&parts)))
    };
    let row = |with_nbt: bool| -> Vec<Vec<u8>> {
        (0..ITEMS as i32)
            .map(|x| match with_nbt {
                true => copycat([x, 0, 0], 0, &[END]),
                false => block([x, 0, 0], 0, false),
            })
            .collect()
    };
    let properties: Vec<(&str, &str)> = names.iter().map(|name| (name.as_str(), "x")).collect();
    let holding = entity(
        [0.0; 3],
        1,
        "minecraft:armor_stand",
        entry(LIST, "HandItems", &empties),
    );
    let carried: Vec<([i32; 3], i32)> = (0..ITEMS as i32).map(|x| ([x, 0, 0], 0)).collect();
    let carrier = entity([0.0; 3], 1, STATIONARY, carrying(&carried));

    let cases: [(&str, bool, Vec<u8>, usize); 10] = [
        (
            "the states of a palette",
            false,
            structure(&empties, &[], &[]),
            size_of::<State>(),
        ),
        (
            "the properties of a state",
            false,
            structure(
                &list_of_compounds(&[state("minecraft:stone", &properties)]),
                &[],
                &[],
            ),
            size_of::<(String, String)>(),
        ),
        (
            "the entities",
            false,
            listing("entities", &empties),
            size_of::<Found>(),
        ),
        (
            "the stacks an entity holds",
            false,
            listing("entities", &entity_list(&[holding])),
            size_of::<(String, u32)>(),
        ),
        (
            "the sub-levels",
            false,
            listing("sub_levels", &empties),
            size_of::<Template>(),
        ),
        (
            "the blocks",
            false,
            structure(&stone(), &row(false), &[]),
            size_of::<Block>(),
        ),
        (
            "the blocks a contraption carries",
            false,
            listing("entities", &entity_list(&[carrier])),
            size_of::<Block>(),
        ),
        (
            "the data of the blocks",
            true,
            structure(&stone(), &row(true), &[]),
            size_of::<Block>() + size_of::<Data>(),
        ),
        (
            "the materials of a copycat's parts",
            true,
            with_parts("material"),
            size_of::<(String, Material)>(),
        ),
        (
            "the items a copycat's parts used up",
            true,
            with_parts("consumedItem"),
            size_of::<(String, u32)>(),
        ),
    ];
    for (what, keep_blocks, file, record) in cases {
        let within = |room: usize| read_within(&file, keep_blocks, room).map(drop);
        assert_eq!(
            within(ITEMS * record - 1),
            Err(StructureError::TooLarge),
            "{what}"
        );
        assert_eq!(within(MAX_BUILT), Ok(()), "{what}");
    }
}

#[test]
fn a_list_of_three_numbers_is_read_and_one_of_any_other_length_is_passed_over() {
    let frogport = |target: Vec<u8>| {
        let nbt = compound(&[
            entry(STRING, "id", &string("create:package_frogport")),
            entry(COMPOUND, "Target", &compound(&[target])),
            entry(BYTE, "Goggles", &[1]),
        ]);
        let mut root = vec![COMPOUND, 0, 0];
        root.extend(entry(LIST, "size", &ints(&[1, 1, 1])));
        root.extend(entry(
            LIST,
            "palette",
            &list_of_compounds(&[state("create:package_frogport", &[])]),
        ));
        root.extend(entry(
            LIST,
            "blocks",
            &list_of_compounds(&[copycat([0, 0, 0], 0, &nbt)]),
        ));
        root.push(END);
        read(&root).map(|structure| structure.palette.len())
    };
    let array = |values: &[i32]| entry(INT_ARRAY, "relative_pos", &ints(values)[1..]);
    assert_eq!(frogport(array(&[0, 1, 0])), Ok(2));
    assert_eq!(
        frogport(entry(LIST, "relative_pos", &ints(&[0, 1, 0]))),
        Ok(2)
    );
    for other in [&[][..], &[1, 2], &[1, 2, 3, 4], &[7; 600]] {
        assert_eq!(frogport(array(other)), Ok(2), "{}", other.len());
        assert_eq!(
            frogport(entry(LIST, "relative_pos", &ints(other))),
            Ok(2),
            "{}",
            other.len()
        );
    }
    let mut cut = array(&[0, 1, 0, 2]);
    cut.truncate(cut.len() - 4);
    assert_eq!(frogport(cut), Err(NbtError::Truncated.into()));
}

fn entity(pos: [f64; 3], uuid: i32, id: &str, mut nbt: Vec<u8>) -> Vec<u8> {
    let mut place = vec![DOUBLE];
    place.extend(3i32.to_be_bytes());
    for part in pos {
        place.extend(part.to_be_bytes());
    }
    nbt.extend(entry(STRING, "id", &string(id)));
    nbt.extend(entry(INT_ARRAY, "UUID", &ints(&[0, 0, 0, uuid])[1..]));
    nbt.push(END);
    let mut bytes = entry(LIST, "pos", &place);
    bytes.extend(entry(LIST, "blockPos", &ints(&[0, 0, 0])));
    bytes.extend(entry(COMPOUND, "nbt", &nbt));
    bytes.push(END);
    bytes
}

fn carrying(blocks: &[([i32; 3], i32)]) -> Vec<u8> {
    let palette = list_of_compounds(&[
        state("minecraft:stone", &[]),
        state("create:shaft", &[("axis", "z")]),
    ]);
    let listed: Vec<Vec<u8>> = blocks
        .iter()
        .map(|([x, y, z], state)| {
            let packed = (i64::from(*x) & 0x3ff_ffff) << 38
                | (i64::from(*z) & 0x3ff_ffff) << 12
                | (i64::from(*y) & 0xfff);
            let mut bytes = entry(INT, "State", &state.to_be_bytes());
            bytes.extend(entry(4, "Pos", &packed.to_be_bytes()));
            bytes.push(END);
            bytes
        })
        .collect();
    let mut held = entry(LIST, "Palette", &palette);
    held.extend(entry(LIST, "BlockList", &list_of_compounds(&listed)));
    held.push(END);
    let mut contraption = entry(STRING, "Type", &string("create:bearing"));
    contraption.extend(entry(COMPOUND, "Blocks", &held));
    contraption.push(END);
    entry(COMPOUND, "Contraption", &contraption)
}

fn on_a_bearing(angle: f32, axis: &str, blocks: &[([i32; 3], i32)]) -> Vec<u8> {
    let mut nbt = carrying(blocks);
    nbt.extend(entry(FLOAT, "Angle", &angle.to_be_bytes()));
    nbt.extend(entry(STRING, "Axis", &string(axis)));
    nbt
}

fn on_a_cannon_mount(yaw: f32, pitch: f32, initial: &str, blocks: &[([i32; 3], i32)]) -> Vec<u8> {
    let mut nbt = carrying(blocks);
    nbt.extend(entry(FLOAT, "Yaw", &yaw.to_be_bytes()));
    nbt.extend(entry(FLOAT, "Pitch", &pitch.to_be_bytes()));
    nbt.extend(entry(STRING, "InitialOrientation", &string(initial)));
    nbt
}

fn middle_of(part: &SubLevel, block: usize) -> [f64; 3] {
    let cell = &part.blocks[block * 4..block * 4 + 3];
    let middle = [
        f64::from(cell[0]) + 0.5,
        f64::from(cell[1]) + 0.5,
        f64::from(cell[2]) + 0.5,
    ];
    let turned = entities::turned(part.orientation, middle);
    [
        part.position[0] + turned[0],
        part.position[1] + turned[1],
        part.position[2] + turned[2],
    ]
}

fn assert_near(read: [f64; 3], wanted: [f64; 3]) {
    for (one, other) in read.iter().zip(wanted) {
        assert!((one - other).abs() < 1e-9, "{read:?} is not {wanted:?}");
    }
}

const STATIONARY: &str = "create:stationary_contraption";
const PITCH: &str = "createbigcannons:pitch_contraption";

/// The frame with contraptions, packed: a stone and a shaft on a bearing next to it, and a sub-level that holds a cannon of the same two blocks.
pub(crate) fn carrying_structure_nbt() -> Vec<u8> {
    let blocks = [([0, 0, 0], 0), ([1, 0, 0], 1)];
    let mut root = frame_with(&[entity(
        [1.0, 1.0, 0.0],
        1,
        STATIONARY,
        on_a_bearing(0.0, "Y", &blocks),
    )]);
    root.extend(entry(
        LIST,
        "sub_levels",
        &list_of_compounds(&[turret_with(
            Some([0.5, 2.0, 0.25]),
            Some([0.0, 0.0, 0.0, 1.0]),
            &[entity(
                [0.5, 1.0, 0.5],
                2,
                PITCH,
                on_a_cannon_mount(0.0, 0.0, "SOUTH", &blocks),
            )],
        )]),
    ));
    packed(root)
}

#[test]
fn what_a_bearing_turns_is_read_as_a_part_turned_about_the_middle_of_its_anchor() {
    let blocks = [
        ([0, 0, 0], 0),
        ([1, 0, 0], 1),
        ([0, 0, -2], 0),
        ([5, 5, 5], 7),
    ];
    let mut root = frame_with(&[entity(
        [1.0, 1.0, 0.0],
        1,
        STATIONARY,
        on_a_bearing(90.0, "Y", &blocks),
    )]);
    root.push(END);
    let structure = read(&root).unwrap();
    assert_eq!(structure.blocks, vec![0, 0, 0, 1, 1, 0, 0, 2]);
    let [part] = structure.sub_levels.as_slice() else {
        panic!("one contraption: {:?}", structure.sub_levels);
    };
    assert_eq!(part.size, [2, 1, 3]);
    assert_eq!(part.blocks, vec![0, 0, 2, 3, 1, 0, 2, 4, 0, 0, 0, 3]);
    assert_eq!(structure.palette[3].name, "minecraft:stone");
    assert_eq!(structure.palette[4].properties["axis"], "z");
    assert_near(middle_of(part, 0), [1.5, 1.5, 0.5]);
    assert_near(middle_of(part, 1), [1.5, 1.5, -0.5]);
    assert_near(middle_of(part, 2), [-0.5, 1.5, 0.5]);
    assert_eq!(structure.entities.len(), 1);
    assert_eq!(structure.entities[0].id, STATIONARY);
    assert_eq!(measure(&root).unwrap(), ([2, 2, 1], 5));
    for end in 0..root.len() - 1 {
        assert!(read(&root[..end]).is_err(), "cut at {end}");
    }

    let mut still = frame_with(&[entity(
        [1.0, 1.0, 0.0],
        1,
        "create:gantry_contraption",
        on_a_bearing(90.0, "Y", &blocks),
    )]);
    still.push(END);
    let structure = read(&still).unwrap();
    assert_near(middle_of(&structure.sub_levels[0], 1), [2.5, 1.5, 0.5]);
}

#[test]
fn a_cannon_inside_a_sub_level_is_pitched_then_placed_and_turned_with_it() {
    let barrel = [([0, 0, 0], 0), ([0, 0, -1], 1), ([1, 0, 0], 0)];
    let half = 0.5f64.sqrt();
    let with = |yaw: f32, pitch: f32, initial: &str| {
        let cannon = entity(
            [0.5, 1.0, 0.5],
            1,
            PITCH,
            on_a_cannon_mount(yaw, pitch, initial, &barrel),
        );
        let mut root = frame();
        root.extend(entry(
            LIST,
            "sub_levels",
            &list_of_compounds(&[turret_with(
                Some([0.5, 2.0, 0.25]),
                Some([0.0, half, 0.0, half]),
                &[cannon],
            )]),
        ));
        root.push(END);
        read(&root).unwrap()
    };
    let structure = with(180.0, 90.0, "NORTH");
    let [_, cannon] = structure.sub_levels.as_slice() else {
        panic!("a sub-level and a contraption: {:?}", structure.sub_levels);
    };
    assert_eq!(cannon.size, [2, 1, 2]);
    assert_eq!(cannon.blocks, vec![0, 0, 1, 6, 0, 0, 0, 7, 1, 0, 1, 6]);
    assert_near(middle_of(cannon, 0), [1.0, 3.5, -0.25]);
    assert_near(middle_of(cannon, 1), [1.0, 4.5, -0.25]);
    assert_near(middle_of(cannon, 2), [1.0, 3.5, -1.25]);
    assert_eq!(structure.moving_entities.len(), 1);
    assert!(structure.entities.is_empty());

    let level = with(180.0, 0.0, "NORTH");
    assert_near(middle_of(&level.sub_levels[1], 1), [0.0, 3.5, -0.25]);
    let swung = with(90.0, 0.0, "NORTH");
    assert_near(middle_of(&swung.sub_levels[1], 1), [1.0, 3.5, 0.75]);
    let sideways = with(90.0, 90.0, "WEST");
    assert_near(middle_of(&sideways.sub_levels[1], 1), [0.0, 3.5, -0.25]);
    assert_near(middle_of(&sideways.sub_levels[1], 2), [1.0, 4.5, -0.25]);
}

#[test]
fn an_entity_the_root_lists_again_far_outside_the_build_is_read_once() {
    let barrel = [([0, 0, 0], 0)];
    let cannon = |pos: [f64; 3], uuid: i32| {
        entity(
            pos,
            uuid,
            PITCH,
            on_a_cannon_mount(0.0, 0.0, "SOUTH", &barrel),
        )
    };
    let glue = |uuid: i32| entity([0.5, 0.0, 0.5], uuid, "simulated:honey_glue", Vec::new());
    let far = [20482796.5, 166.0, 20497169.5];
    let mut root = frame_with(&[cannon(far, 1), cannon(far, 2), glue(3)]);
    root.extend(entry(
        LIST,
        "sub_levels",
        &list_of_compounds(&[turret_with(
            Some([0.5, 2.0, 0.25]),
            Some([0.0, 0.0, 0.0, 1.0]),
            &[cannon([0.5, 1.0, 0.5], 1), glue(3), glue(4)],
        )]),
    ));
    root.push(END);
    let structure = read(&root).unwrap();
    assert_eq!(structure.sub_levels.len(), 2);
    assert_near(middle_of(&structure.sub_levels[1], 0), [1.0, 3.5, 0.75]);
    let ids = |entities: &[Entity]| -> Vec<String> {
        entities.iter().map(|entity| entity.id.clone()).collect()
    };
    assert_eq!(
        ids(&structure.entities),
        [PITCH, PITCH, "simulated:honey_glue"]
    );
    assert_eq!(ids(&structure.moving_entities), ["simulated:honey_glue"]);
    assert_eq!(measure(&root).unwrap(), ([2, 2, 1], 5));
}

#[test]
fn a_contraption_of_an_unknown_kind_or_without_usable_blocks_is_left_out() {
    let blocks = [([0, 0, 0], 0)];
    let none: [([i32; 3], i32); 0] = [];
    let wide = [([0, 0, 0], 0), ([5000, 0, 0], 0)];
    let outside = [([0, 0, 0], 2)];
    let mut legacy = entry(LIST, "Blocks", &list_of_compounds(&[vec![END]]));
    legacy.push(END);
    let mut root = frame_with(&[
        entity(
            [0.0, 0.0, 0.0],
            1,
            "create:carriage_contraption",
            on_a_bearing(0.0, "Y", &blocks),
        ),
        entity(
            [0.0, 0.0, 0.0],
            2,
            STATIONARY,
            on_a_bearing(0.0, "Y", &none),
        ),
        entity(
            [0.0, 0.0, 0.0],
            3,
            STATIONARY,
            on_a_bearing(0.0, "Y", &wide),
        ),
        entity(
            [0.0, 0.0, 0.0],
            4,
            STATIONARY,
            on_a_bearing(0.0, "Y", &outside),
        ),
        entity(
            [0.0, f64::NAN, 0.0],
            5,
            STATIONARY,
            on_a_bearing(0.0, "Y", &blocks),
        ),
        entity(
            [0.0, 0.0, 0.0],
            6,
            STATIONARY,
            on_a_bearing(f32::NAN, "Y", &blocks),
        ),
        entity(
            [0.0, 0.0, 0.0],
            7,
            STATIONARY,
            entry(COMPOUND, "Contraption", &legacy),
        ),
        entity([0.0, 0.0, 0.0], 8, "minecraft:pig", Vec::new()),
    ]);
    root.push(END);
    let structure = read(&root).unwrap();
    assert!(
        structure.sub_levels.is_empty(),
        "{:?}",
        structure.sub_levels
    );
    assert_eq!(structure.palette.len(), 3);
    assert_eq!(structure.entities.len(), 8);
    assert_eq!(measure(&root).unwrap(), ([2, 2, 1], 2));
}

#[test]
fn an_item_frame_and_an_armor_stand_keep_what_they_show_and_wear() {
    let stack = |id: &str, count: i32| {
        let mut bytes = entry(STRING, "id", &string(id));
        bytes.extend(entry(INT, "count", &count.to_be_bytes()));
        bytes.push(END);
        bytes
    };
    let framed = entry(COMPOUND, "Item", &stack("minecraft:diamond", 1));
    let mut worn = entry(
        LIST,
        "ArmorItems",
        &list_of_compounds(&[vec![END], vec![END], stack("iron_chestplate", 1), vec![END]]),
    );
    worn.extend(entry(
        LIST,
        "HandItems",
        &list_of_compounds(&[stack("minecraft:arrow", 16), vec![END]]),
    ));
    let mut root = frame_with(&[
        entity([0.5, 0.5, 0.03], 1, "minecraft:item_frame", framed),
        entity([0.5, 0.5, 0.03], 2, "glow_item_frame", Vec::new()),
        entity([0.5, 0.0, 0.5], 3, "minecraft:armor_stand", worn),
    ]);
    root.push(END);
    let structure = read(&root).unwrap();
    let stacks = |at: usize| -> Vec<(&str, u32)> {
        structure.entities[at]
            .stacks
            .iter()
            .map(|(item, count)| (item.as_str(), *count))
            .collect()
    };
    assert_eq!(stacks(0), [("minecraft:diamond", 1)]);
    assert_eq!(structure.entities[1].id, "minecraft:glow_item_frame");
    assert!(stacks(1).is_empty());
    assert_eq!(
        stacks(2),
        [("minecraft:iron_chestplate", 1), ("minecraft:arrow", 16)]
    );
    assert!(structure.sub_levels.is_empty());
}

#[test]
fn a_file_that_nests_without_end_is_refused_before_the_stack_runs_out() {
    let mut bytes = vec![COMPOUND, 0, 0, LIST, 0, 1, b'x'];
    for _ in 0..2000 {
        bytes.extend([LIST, 0, 0, 0, 1]);
    }
    assert_eq!(read(&bytes), Err(NbtError::TooDeep.into()));
}

fn connections(beams: &[([i32; 3], Option<i32>, Option<i32>)]) -> Vec<u8> {
    let beams: Vec<Vec<u8>> = beams
        .iter()
        .map(|([x, y, z], cost, facing)| {
            let mut beam = vec![
                entry(INT, "X", &x.to_be_bytes()),
                entry(INT, "Y", &y.to_be_bytes()),
                entry(INT, "Z", &z.to_be_bytes()),
            ];
            beam.extend(cost.map(|cost| entry(INT, "Cost", &cost.to_be_bytes())));
            beam.extend(facing.map(|facing| entry(INT, "Facing", &facing.to_be_bytes())));
            compound(&beam)
        })
        .collect();
    list_of_compounds(&beams)
}

#[test]
fn a_strut_keeps_the_first_beams_of_a_list_longer_than_a_strut_holds() {
    let toward: Vec<[i32; 3]> = (0..MAX_BEAMS as i32 + 40).map(|x| [x, 0, 0]).collect();
    let file = unpack(&strut_structure_nbt(&toward)).unwrap();
    let structure = read(&file).unwrap();
    let strut = structure.palette[1].data.strut.as_ref().unwrap();
    assert_eq!(strut.beams.len(), MAX_BEAMS);
    assert_eq!(strut.beams[0].offset, [0, 0, 0]);
    assert_eq!(
        strut.beams[MAX_BEAMS - 1].offset,
        [MAX_BEAMS as i32 - 1, 0, 0]
    );
    let kept = MAX_BEAMS * size_of::<crate::struts::Beam>();
    assert_eq!(
        read_within(&file, true, kept - 1).map(drop),
        Err(StructureError::TooLarge),
        "the beams it keeps take their room"
    );
}

#[test]
fn a_strut_keeps_its_beams_and_reads_their_other_ends_from_the_blocks_around_it() {
    let strut = |beams: &[([i32; 3], Option<i32>, Option<i32>)]| {
        compound(&[
            entry(STRING, "id", &string("createmoregirder:girder_strut")),
            entry(INT, "StoredFacing", &1i32.to_be_bytes()),
            entry(LIST, "Connections", &connections(beams)),
        ])
    };
    let palette = list_of_compounds(&[
        state(
            "createmoregirder:brass_truss_strut",
            &[("facing", "up"), ("reference_facing", "north")],
        ),
        state(
            "createmoregirder:brass_truss",
            &[("x", "true"), ("z", "false")],
        ),
        state("bits_n_bobs:cable_girder_strut", &[("facing", "west")]),
        state("minecraft:stone", &[]),
    ]);
    let mut cable = compound(&[
        entry(STRING, "id", &string("bits_n_bobs:girder_strut")),
        entry(
            LIST,
            "Connections",
            &connections(&[([-2, 2, 0], None, Some(5))]),
        ),
        entry(
            LIST,
            "TensionedConnections",
            &connections(&[([-2, 2, 0], None, None)]),
        ),
    ]);
    cable.truncate(cable.len() - 1);
    cable.extend(entry(LIST, "Unknown", &ints(&[1, 2])));
    cable.push(END);
    let blocks = list_of_compounds(&[
        block([0, 0, 0], 1, false),
        copycat([0, 1, 0], 0, &strut(&[([3, 0, 0], Some(3), None)])),
        copycat([3, 1, 0], 0, &strut(&[([-3, 0, 0], Some(3), None)])),
        copycat([3, 0, 2], 2, &cable),
        copycat([0, 0, 2], 3, &strut(&[([1, 0, 0], Some(9), None)])),
        copycat([1, 1, 2], 0, &strut(&[])),
    ]);
    let mut root = vec![COMPOUND, 0, 0];
    root.extend(entry(LIST, "size", &ints(&[4, 2, 3])));
    root.extend(entry(LIST, "palette", &palette));
    root.extend(entry(LIST, "blocks", &blocks));
    root.push(END);
    let structure = read(&root).unwrap();
    let entries: Vec<usize> = structure
        .blocks
        .as_chunks::<4>()
        .0
        .iter()
        .map(|[.., entry]| *entry as usize)
        .collect();
    assert_eq!(entries, [1, 4, 5, 6, 3, 0]);
    let on_the_girder = structure.palette[4].data.strut.as_ref().unwrap();
    assert!(on_the_girder.sunk);
    assert_eq!(on_the_girder.beams.len(), 1);
    assert_eq!(on_the_girder.beams[0].offset, [3, 0, 0]);
    assert_eq!(on_the_girder.beams[0].cost, 3);
    assert_eq!(
        on_the_girder.beams[0].peer,
        Some(Peer {
            facing: Facing::Up,
            sunk: false
        })
    );
    let other = structure.palette[5].data.strut.as_ref().unwrap();
    assert!(!other.sunk);
    assert_eq!(
        other.beams[0].peer,
        Some(Peer {
            facing: Facing::Up,
            sunk: true
        })
    );
    let cable = structure.palette[6].data.strut.as_ref().unwrap();
    assert_eq!(cable.beams[0].offset, [-2, 2, 0]);
    assert!(cable.beams[0].taut);
    assert_eq!(
        cable.beams[0].peer,
        Some(Peer {
            facing: Facing::East,
            sunk: false
        })
    );
    assert!(structure.palette[3].data.strut.is_none());
    assert!(structure.palette[0].data.strut.is_none());
    assert_eq!(structure.palette.len(), 7);
}

#[test]
fn a_copycat_of_more_girder_and_a_bracket_keep_what_they_copy_and_how_it_is_turned() {
    let planks = compound(&[entry(STRING, "Name", &string("minecraft:oak_planks"))]);
    let air = compound(&[entry(STRING, "Name", &string("minecraft:air"))]);
    let bracket = |name: &str| {
        compound(&[
            entry(STRING, "Name", &string(name)),
            entry(
                COMPOUND,
                "Properties",
                &compound(&[entry(STRING, "type", &string("shaft"))]),
            ),
        ])
    };
    let copied_by_the_bracket = compound(&[
        entry(COMPOUND, "MimickedState", &planks),
        entry(INT, "FaceRotation", &4i32.to_be_bytes()),
    ]);
    let palette = list_of_compounds(&[
        state("createmoregirder:copycat_truss", &[("x", "true")]),
        state("create:shaft", &[("axis", "x")]),
    ]);
    let blocks = list_of_compounds(&[
        copycat(
            [0, 0, 0],
            0,
            &compound(&[
                entry(COMPOUND, "MimickedState", &planks),
                entry(INT, "FaceRotation", &8i32.to_be_bytes()),
            ]),
        ),
        copycat(
            [1, 0, 0],
            0,
            &compound(&[
                entry(COMPOUND, "MimickedState", &air),
                entry(INT, "FaceRotation", &3i32.to_be_bytes()),
            ]),
        ),
        copycat(
            [2, 0, 0],
            1,
            &compound(&[
                entry(
                    COMPOUND,
                    "Bracket",
                    &bracket("createmoregirder:copycat_bracket"),
                ),
                entry(COMPOUND, "CMGMimickedBracket", &copied_by_the_bracket),
            ]),
        ),
        copycat(
            [3, 0, 0],
            1,
            &compound(&[
                entry(COMPOUND, "Bracket", &bracket("create:metal_bracket")),
                entry(COMPOUND, "CMGMimickedBracket", &copied_by_the_bracket),
            ]),
        ),
    ]);
    let mut root = vec![COMPOUND, 0, 0];
    root.extend(entry(LIST, "size", &ints(&[4, 1, 1])));
    root.extend(entry(LIST, "palette", &palette));
    root.extend(entry(LIST, "blocks", &blocks));
    root.push(END);
    let structure = read(&root).unwrap();
    let entries: Vec<usize> = structure
        .blocks
        .as_chunks::<4>()
        .0
        .iter()
        .map(|[.., entry]| *entry as usize)
        .collect();
    assert_eq!(entries, [2, 0, 3, 4]);
    let girder = &structure.palette[2];
    assert_eq!(girder.data.materials[MATERIAL].name, "minecraft:oak_planks");
    assert_eq!(girder.data.turns, [2, 0]);
    assert!(girder.data.held.is_empty());
    let copying = &structure.palette[3];
    assert_eq!(
        copying
            .data
            .bracket
            .as_ref()
            .map(|bracket| bracket.name.as_str()),
        Some("createmoregirder:copycat_bracket")
    );
    assert_eq!(
        copying.data.bracket.as_ref().unwrap().properties["type"],
        "shaft"
    );
    assert_eq!(
        copying.data.materials[BRACKET_MATERIAL].name,
        "minecraft:oak_planks"
    );
    assert_eq!(copying.data.turns, [0, 4]);
    assert_eq!(
        copying.data.held.iter().collect::<Vec<_>>(),
        [
            (&"createmoregirder:copycat_bracket".to_owned(), &1),
            (&"minecraft:oak_planks".to_owned(), &1)
        ]
    );
    let plain = &structure.palette[4];
    assert!(plain.data.materials.is_empty());
    assert_eq!(plain.data.turns, [0, 0]);
    assert_eq!(
        plain.data.held.iter().collect::<Vec<_>>(),
        [(&"create:metal_bracket".to_owned(), &1)]
    );
}

#[test]
fn a_tag_is_held_to_the_nesting_limit_wherever_it_lies() {
    let unknown = |lists: usize| {
        let mut nested = [LIST, 0, 0, 0, 1].repeat(lists - 1);
        nested.extend([END, 0, 0, 0, 0]);
        entry(LIST, "unknown", &nested)
    };
    let stone = || list_of_compounds(&[state("minecraft:stone", &[])]);
    let carrying_a_block_with = |data: &[u8]| {
        let mut block = entry(INT, "State", &0i32.to_be_bytes());
        block.extend(entry(4, "Pos", &0i64.to_be_bytes()));
        block.extend(entry(COMPOUND, "Data", data));
        block.push(END);
        let blocks = compound(&[
            entry(LIST, "Palette", &stone()),
            entry(LIST, "BlockList", &list_of_compounds(&[block])),
        ]);
        let contraption = compound(&[entry(COMPOUND, "Blocks", &blocks)]);
        entity(
            [0.0; 3],
            1,
            STATIONARY,
            entry(COMPOUND, "Contraption", &contraption),
        )
    };
    let template = |tags: &[u8], data: &[u8], entities: &[Vec<u8>]| {
        let blocks = list_of_compounds(&[copycat([0, 0, 0], 0, data)]);
        let mut bytes = entry(LIST, "size", &ints(&[1, 1, 1]));
        bytes.extend(entry(LIST, "palette", &stone()));
        bytes.extend(entry(LIST, "blocks", &blocks));
        bytes.extend(entry(LIST, "entities", &entity_list(entities)));
        bytes.extend_from_slice(tags);
        bytes.push(END);
        bytes
    };
    let no_data = [END];
    let in_the_structure = |tag: &[u8]| template(tag, &no_data, &[]);
    let in_a_block = |tag: &[u8]| template(&[], &compound(&[tag.to_vec()]), &[]);
    let in_an_entity = |tag: &[u8]| {
        template(
            &[],
            &no_data,
            &[entity([0.0; 3], 1, "minecraft:pig", tag.to_vec())],
        )
    };
    let in_a_carried_block = |tag: &[u8]| {
        let carrier = carrying_a_block_with(&compound(&[tag.to_vec()]));
        template(&[], &no_data, &[carrier])
    };
    type With<'a> = &'a dyn Fn(&[u8]) -> Vec<u8>;
    let places: [(&str, usize, With); 4] = [
        ("the structure", 1, &in_the_structure),
        ("a block's data", 4, &in_a_block),
        ("an entity's data", 4, &in_an_entity),
        (
            "the data of a block a contraption carries",
            9,
            &in_a_carried_block,
        ),
    ];
    for (place, depth, with) in places {
        let rooted = |lists: usize| [vec![COMPOUND, 0, 0], with(&unknown(lists))].concat();
        let in_a_sub_level = |lists: usize| {
            let sub_levels = list_of_compounds(&[with(&unknown(lists))]);
            let tag = entry(LIST, "sub_levels", &sub_levels);
            [vec![COMPOUND, 0, 0], in_the_structure(&tag)].concat()
        };
        let most = launcher_nbt::MAX_DEPTH - depth;
        assert!(read(&rooted(most)).is_ok(), "{place}");
        assert_eq!(
            read(&rooted(most + 1)),
            Err(NbtError::TooDeep.into()),
            "{place}"
        );
        assert!(
            read(&in_a_sub_level(most - 2)).is_ok(),
            "{place} of a sub-level"
        );
        assert_eq!(
            read(&in_a_sub_level(most - 1)),
            Err(NbtError::TooDeep.into()),
            "{place} of a sub-level"
        );
    }
}
