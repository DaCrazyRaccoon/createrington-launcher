use std::io::Write;

use flate2::{write::GzEncoder, Compression};

use super::*;

fn string(text: &str) -> Vec<u8> {
    let mut bytes = (text.len() as u16).to_be_bytes().to_vec();
    bytes.extend_from_slice(text.as_bytes());
    bytes
}

fn entry(kind: u8, name: &str, payload: &[u8]) -> Vec<u8> {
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

fn list_of_compounds(items: &[Vec<u8>]) -> Vec<u8> {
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

fn doubles(values: &[(&str, f64)]) -> Vec<u8> {
    let mut bytes = Vec::new();
    for (name, value) in values {
        bytes.extend(entry(DOUBLE, name, &value.to_be_bytes()));
    }
    bytes.push(END);
    bytes
}

fn turret(position: Option<[f64; 3]>, orientation: Option<[f64; 4]>) -> Vec<u8> {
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
    part.extend(entry(LIST, "entities", &[END, 0, 0, 0, 0]));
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
    root.extend(entry(LIST, "entities", &[END, 0, 0, 0, 0]));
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
        assert_eq!(read(&root), Err(NbtError::BadBlock), "{pos:?} {index}");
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
        structure.entities.iter().collect::<Vec<_>>(),
        ["create:shaft"]
    );
    assert_eq!(measure(&bytes).unwrap(), ([2, 2, 1], 2));
}

fn compound(entries: &[Vec<u8>]) -> Vec<u8> {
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
    assert_eq!(slope.materials.len(), 1);
    assert_eq!(slope.materials[MATERIAL].name, "minecraft:stone");
    assert!(slope.materials[MATERIAL].properties.is_empty());
    let of_pillar = &structure.palette[3].materials[MATERIAL];
    assert_eq!(of_pillar.name, "minecraft:quartz_pillar");
    assert_eq!(of_pillar.properties["axis"], "z");
    let slab = &structure.palette[4];
    assert_eq!(slab.name, "copycats:copycat_slab");
    assert_eq!(slab.materials.keys().collect::<Vec<_>>(), ["bottom"]);
    assert_eq!(slab.materials["bottom"].name, "minecraft:stone");
    assert!(structure.palette[0].materials.is_empty());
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
    assert_eq!(structure.palette[0].bogey, None);
    assert_eq!(
        structure.palette[1].bogey,
        Some(Bogey {
            style: Some("railways:blomberg".to_owned()),
            upside_down: false,
            is_forwards: true,
            assembly_direction: Some("SOUTH".to_owned()),
        })
    );
    assert_eq!(structure.palette[1].properties["axis"], "z");
    assert_eq!(
        structure.palette[2].bogey,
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
        structure.palette[1].belt,
        Some(Belt {
            casing: Casing::Andesite,
            covered: true,
            dye: Some("light_blue".to_owned()),
        })
    );
    assert_eq!(
        structure.palette[2].belt,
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
        structure.palette[3].frogport,
        Some(Frogport::new(45.0, false))
    );
    assert_eq!(
        structure.palette[1].frogport,
        Some(Frogport::new(157.5, false))
    );
    let aimed = structure.palette[2].frogport.unwrap();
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
    assert_eq!(structure.palette[1].flaps, Some(1 << 4 | 1 << 5));
    assert_eq!(structure.palette[0].flaps, None);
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
    assert_eq!(read(&[8, 0, 0]), Err(NbtError::NoRoot));
    assert_eq!(read(&[COMPOUND, 0, 0, END]), Err(NbtError::NotAStructure));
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
        assert_eq!(read(&root), Err(NbtError::BadBlock), "{pos:?} {index}");
    }
}

#[test]
fn a_file_that_nests_without_end_is_refused_before_the_stack_runs_out() {
    let mut bytes = vec![COMPOUND, 0, 0, LIST, 0, 1, b'x'];
    for _ in 0..2000 {
        bytes.extend([LIST, 0, 0, 0, 1]);
    }
    assert_eq!(read(&bytes), Err(NbtError::TooDeep));
}
