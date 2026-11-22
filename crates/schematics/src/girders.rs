use std::collections::{BTreeMap, HashMap};

use crate::{
    facing::Facing,
    ids::{MORE_GIRDER, SHAFT_MODEL},
    pose::Pose,
    structure::{State, Structure, MATERIAL},
};

const CREATE_GIRDER: &str = "create:metal_girder";
const CREATE_ENCASED: &str = "create:metal_girder_encased_shaft";
const CREATE_BRACKETS: &str = "create:block/metal_girder";
const ENCASED: &str = "_encased_shaft";
const SIDES: [Facing; 4] = [Facing::North, Facing::South, Facing::West, Facing::East];

/// What the blocks around a girder add to its look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) struct Girder {
    /// The sides a lying girder ends on a block that fills that side, where it wears a bracket: north, south, west, east.
    pub(crate) ends: [bool; 4],
    /// Where a pole of a More Girder beam stands in a stack of poles of its block, when it stands in one.
    pub(crate) stack: Option<Stack>,
}

/// The place of a pole in a stack of poles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Stack {
    Top,
    Middle,
    Bottom,
}

/// The kinds of girder Create and Create: More Girder have.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Kind {
    Truss,
    Beam,
    /// A girder built around a shaft. Only Create's wears a bracket where it ends on a block.
    Encased {
        with_brackets: bool,
    },
}

/// The kind of girder a block is, a copycat of More Girder among them, or `None` when it is no girder. The one place that tells a girder by its name.
pub(crate) fn kind_of(name: &str) -> Option<Kind> {
    match name {
        CREATE_GIRDER => return Some(Kind::Truss),
        CREATE_ENCASED => {
            return Some(Kind::Encased {
                with_brackets: true,
            })
        }
        _ => {}
    }
    let (namespace, path) = name.split_once(':')?;
    if namespace != MORE_GIRDER {
        return None;
    }
    if path.ends_with(ENCASED) {
        Some(Kind::Encased {
            with_brackets: false,
        })
    } else if path.ends_with("_truss") {
        Some(Kind::Truss)
    } else if path.ends_with("_beam") {
        Some(Kind::Beam)
    } else {
        None
    }
}

/// The girder a girder around a shaft is built from, by block ID, or `None` for any other block.
pub(crate) fn plain_girder_of(name: &str) -> Option<String> {
    match kind_of(name)? {
        Kind::Encased { .. } => name.strip_suffix(ENCASED).map(str::to_owned),
        Kind::Truss | Kind::Beam => None,
    }
}

fn is_set(properties: &BTreeMap<String, String>, key: &str) -> bool {
    properties.get(key).is_some_and(|value| value == "true")
}

fn is_pole(state: &State) -> bool {
    !is_set(&state.properties, "x") && !is_set(&state.properties, "z")
}

/// Gives every girder of a structure what the blocks around it add to its look, as Create's `GirderBlock.isConnected` and More Girder's connected poles decide it: a bracket where a lying girder ends on a block that fills that side or on a bracket that faces it, and for a pole of a beam its place in a stack. A girder with something to add gets a palette entry of its own. `is_whole` says whether a block of a name fills its whole space. Nixie tubes, placards and chutes, which the game also ends a girder on, are passed over.
pub(crate) fn settle(structure: &mut Structure, is_whole: &mut dyn FnMut(&str) -> bool) {
    let mut entries: HashMap<(u32, Girder), u32> = HashMap::new();
    let Structure {
        palette,
        blocks,
        sub_levels,
        ..
    } = structure;
    let grids = std::iter::once(blocks).chain(sub_levels.iter_mut().map(|part| &mut part.blocks));
    for grid in grids {
        let has_girders = grid
            .as_chunks::<4>()
            .0
            .iter()
            .any(|[.., entry]| kind_of(&palette[*entry as usize].name).is_some());
        if !has_girders {
            continue;
        }
        let placed: HashMap<[u32; 3], u32> = grid
            .as_chunks::<4>()
            .0
            .iter()
            .map(|[x, y, z, entry]| ([*x, *y, *z], *entry))
            .collect();
        for block in grid.as_chunks_mut::<4>().0 {
            let [x, y, z, entry] = *block;
            let state = &palette[entry as usize];
            let Some(kind) = kind_of(&state.name) else {
                continue;
            };
            let beside = |step: [i32; 3]| -> Option<&State> {
                let place = [
                    x.checked_add_signed(step[0])?,
                    y.checked_add_signed(step[1])?,
                    z.checked_add_signed(step[2])?,
                ];
                placed.get(&place).map(|entry| &palette[*entry as usize])
            };
            let mut girder = Girder::default();
            for (side, facing) in SIDES.into_iter().enumerate() {
                let along_x = matches!(facing, Facing::West | Facing::East);
                let reaches = match kind {
                    Kind::Truss | Kind::Beam => {
                        is_set(&state.properties, if along_x { "x" } else { "z" })
                    }
                    Kind::Encased { with_brackets } => {
                        let shaft = state.properties.get("axis").map(String::as_str);
                        with_brackets && shaft != Some(if along_x { "x" } else { "z" })
                    }
                };
                let Some(neighbour) = beside(facing.normal()).filter(|_| reaches) else {
                    continue;
                };
                let faced_by_a_bracket = neighbour
                    .data
                    .bracket
                    .as_ref()
                    .and_then(|bracket| bracket.properties.get("facing"))
                    .is_some_and(|toward| toward == facing.name());
                girder.ends[side] = faced_by_a_bracket || is_whole(&neighbour.name);
            }
            let copies = state.data.materials.contains_key(MATERIAL);
            if kind == Kind::Beam && is_pole(state) && !copies {
                let joins = |step: i32| {
                    beside([0, step, 0])
                        .is_some_and(|other| other.name == state.name && is_pole(other))
                };
                girder.stack = match (joins(1), joins(-1)) {
                    (true, true) => Some(Stack::Middle),
                    (true, false) => Some(Stack::Bottom),
                    (false, true) => Some(Stack::Top),
                    (false, false) => None,
                };
            }
            if girder == Girder::default() {
                continue;
            }
            let own = *entries.entry((entry, girder)).or_insert_with(|| {
                palette.push(State {
                    girder: Some(girder),
                    ..palette[entry as usize].clone()
                });
                (palette.len() - 1) as u32
            });
            block[3] = own;
        }
    }
}

/// Whether the parts of a girder draw all of it, so the models its blockstate names are left out: a pole in a stack wears a model of its own.
pub(crate) fn replaces_own_models(girder: Option<&Girder>) -> bool {
    girder.is_some_and(|girder| girder.stack.is_some())
}

/// The model of the bracket at each end of a girder that meets a block.
pub(crate) fn brackets(name: &str, girder: Option<&Girder>) -> Vec<String> {
    let (Some(kind), Some(girder), Some((namespace, path))) =
        (kind_of(name), girder, name.split_once(':'))
    else {
        return Vec::new();
    };
    let folder = match kind {
        Kind::Encased { .. } => CREATE_BRACKETS.to_owned(),
        _ if name == CREATE_GIRDER => CREATE_BRACKETS.to_owned(),
        _ => format!("{namespace}:block/{path}"),
    };
    SIDES
        .into_iter()
        .zip(girder.ends)
        .filter(|(_, ends)| *ends)
        .map(|(facing, _)| format!("{folder}/bracket_{}", facing.name()))
        .collect()
}

/// The models a girder draws next to, or in place of, those its blockstate names: the shaft a girder is built around, a bracket at each end that meets a block, and the pole of a stack.
pub(crate) fn parts(
    name: &str,
    properties: &BTreeMap<String, String>,
    girder: Option<&Girder>,
) -> Vec<(String, Pose)> {
    let (Some(kind), Some((namespace, path))) = (kind_of(name), name.split_once(':')) else {
        return Vec::new();
    };
    let mut parts = Vec::new();
    if matches!(kind, Kind::Encased { .. }) {
        let turned = |x: f32, y: f32| Pose::IDENTITY.center().rotate_y(-y).rotate_x(-x).uncenter();
        match properties.get("axis").map(String::as_str) {
            Some("x") => parts.push((SHAFT_MODEL.to_owned(), turned(90.0, 90.0))),
            Some("z") => parts.push((SHAFT_MODEL.to_owned(), turned(90.0, 180.0))),
            _ => {}
        }
    }
    let Some(girder) = girder else {
        return parts;
    };
    parts.extend(
        brackets(name, Some(girder))
            .into_iter()
            .map(|model| (model, Pose::IDENTITY)),
    );
    let folder = format!("{namespace}:block/{path}");
    if let Some(stack) = girder.stack {
        let place = match stack {
            Stack::Top => "top",
            Stack::Middle => "middle",
            Stack::Bottom => "bottom",
        };
        parts.push((format!("{folder}/block_pole_{place}"), Pose::IDENTITY));
    }
    parts
}

#[cfg(test)]
mod tests {
    use super::*;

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

    fn structure(blocks: &[([u32; 3], State)]) -> Structure {
        let mut structure = Structure::default();
        for ([x, y, z], state) in blocks {
            let entry = match structure.palette.iter().position(|known| known == state) {
                Some(entry) => entry,
                None => {
                    structure.palette.push(state.clone());
                    structure.palette.len() - 1
                }
            };
            structure.blocks.extend([*x, *y, *z, entry as u32]);
        }
        structure
    }

    fn girder_at(structure: &Structure, block: usize) -> Option<Girder> {
        let entry = structure.blocks.as_chunks::<4>().0[block][3];
        structure.palette[entry as usize].girder
    }

    fn models(parts: &[(String, Pose)]) -> Vec<&str> {
        parts.iter().map(|(model, _)| model.as_str()).collect()
    }

    #[test]
    fn a_lying_girder_wears_a_bracket_where_it_ends_on_a_whole_block() {
        let along_x = [("x", "true"), ("z", "false")];
        let stone = state("minecraft:stone", &[]);
        let slab = state("minecraft:stone_slab", &[]);
        let truss = state("createmoregirder:iron_truss", &along_x);
        let mut settled = structure(&[
            ([0, 0, 0], stone.clone()),
            ([1, 0, 0], truss.clone()),
            ([2, 0, 0], truss.clone()),
            ([3, 0, 0], slab),
            ([1, 0, 1], stone.clone()),
            (
                [5, 0, 0],
                state("create:metal_girder", &[("x", "true"), ("z", "true")]),
            ),
            ([5, 0, 1], stone.clone()),
            ([6, 0, 0], stone),
        ]);
        settle(&mut settled, &mut |name| name == "minecraft:stone");
        assert_eq!(
            girder_at(&settled, 1).unwrap().ends,
            [false, false, true, false],
            "only toward the stone at its west end, not toward the stone at its side"
        );
        assert_eq!(
            girder_at(&settled, 2),
            None,
            "a slab does not fill its side"
        );
        assert_eq!(
            girder_at(&settled, 5).unwrap().ends,
            [false, true, false, true]
        );
        assert_eq!(settled.palette.len(), 6);
        let first = &settled.palette[settled.blocks[7] as usize];
        assert_eq!(
            models(&parts(
                &first.name,
                &first.properties,
                first.girder.as_ref()
            )),
            ["createmoregirder:block/iron_truss/bracket_west"]
        );
        let cross = &settled.palette[settled.blocks[23] as usize];
        assert_eq!(
            models(&parts(
                &cross.name,
                &cross.properties,
                cross.girder.as_ref()
            )),
            [
                "create:block/metal_girder/bracket_south",
                "create:block/metal_girder/bracket_east"
            ]
        );
        assert!(!replaces_own_models(first.girder.as_ref()));
    }

    #[test]
    fn a_girder_around_a_shaft_draws_the_shaft_and_only_creates_wears_brackets() {
        let stone = state("minecraft:stone", &[]);
        let mut shaft = state("create:shaft", &[("axis", "z")]);
        shaft.data.bracket = Some(crate::structure::Material {
            name: "create:metal_bracket".to_owned(),
            properties: [("facing".to_owned(), "west".to_owned())].into(),
        });
        let mut settled = structure(&[
            ([0, 0, 0], stone.clone()),
            ([1, 0, 0], state(CREATE_ENCASED, &[("axis", "z")])),
            ([1, 0, 1], stone.clone()),
            ([0, 0, 3], stone),
            (
                [1, 0, 3],
                state(
                    "createmoregirder:brass_beam_encased_shaft",
                    &[("axis", "z")],
                ),
            ),
            ([0, 0, 5], shaft),
            ([1, 0, 5], state(CREATE_ENCASED, &[("axis", "z")])),
        ]);
        settle(&mut settled, &mut |name| name == "minecraft:stone");
        let entry = |block: usize| &settled.palette[settled.blocks[block * 4 + 3] as usize];
        assert_eq!(
            entry(1).girder.unwrap().ends,
            [false, false, true, false],
            "across its shaft, not along it"
        );
        assert_eq!(
            models(&parts(
                &entry(1).name,
                &entry(1).properties,
                entry(1).girder.as_ref()
            )),
            [SHAFT_MODEL, "create:block/metal_girder/bracket_west"]
        );
        assert_eq!(entry(4).girder, None);
        let own = parts(&entry(4).name, &entry(4).properties, None);
        assert_eq!(models(&own), [SHAFT_MODEL]);
        let end = own[0].1.apply([0.5, 1.0, 0.5]);
        assert!(
            (end[2] - 0.0).abs() < 1e-4 || (end[2] - 1.0).abs() < 1e-4,
            "{end:?}"
        );
        assert_eq!(
            entry(6).girder.unwrap().ends,
            [false, false, true, false],
            "a bracket that faces the girder counts as an end"
        );
        let along_x = parts(
            CREATE_ENCASED,
            &[("axis".to_owned(), "x".to_owned())].into(),
            None,
        );
        let end = along_x[0].1.apply([0.5, 1.0, 0.5]);
        assert!(
            (end[0] - 0.0).abs() < 1e-4 || (end[0] - 1.0).abs() < 1e-4,
            "{end:?}"
        );
    }

    #[test]
    fn the_poles_of_a_beam_join_in_a_stack_and_a_truss_or_a_copycat_does_not() {
        let pole = [("x", "false"), ("z", "false")];
        let beam = state("createmoregirder:brass_beam", &pole);
        let truss = state("createmoregirder:brass_truss", &pole);
        let mut copying = state("createmoregirder:copycat_beam", &pole);
        copying.data.materials.insert(
            MATERIAL.to_owned(),
            crate::structure::Material {
                name: "minecraft:stone".to_owned(),
                properties: BTreeMap::new(),
            },
        );
        let mut settled = structure(&[
            ([0, 0, 0], beam.clone()),
            ([0, 1, 0], beam.clone()),
            ([0, 2, 0], beam.clone()),
            (
                [0, 3, 0],
                state("createmoregirder:brass_beam", &[("x", "true")]),
            ),
            ([2, 0, 0], truss.clone()),
            ([2, 1, 0], truss),
            ([4, 0, 0], copying.clone()),
            ([4, 1, 0], copying),
            ([6, 0, 0], beam),
        ]);
        settle(&mut settled, &mut |_| false);
        let stacks: Vec<Option<Stack>> = (0..9)
            .map(|block| girder_at(&settled, block).and_then(|girder| girder.stack))
            .collect();
        assert_eq!(
            stacks,
            [
                Some(Stack::Bottom),
                Some(Stack::Middle),
                Some(Stack::Top),
                None,
                None,
                None,
                None,
                None,
                None
            ]
        );
        let middle = &settled.palette[settled.blocks[7] as usize];
        assert!(replaces_own_models(middle.girder.as_ref()));
        assert_eq!(
            models(&parts(
                &middle.name,
                &middle.properties,
                middle.girder.as_ref()
            )),
            ["createmoregirder:block/brass_beam/block_pole_middle"]
        );
        assert!(parts("minecraft:stone", &BTreeMap::new(), middle.girder.as_ref()).is_empty());
    }
}
