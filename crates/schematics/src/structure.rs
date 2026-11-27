use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    io::{self, Read},
};

use flate2::read::GzDecoder;
use launcher_nbt::NbtError;
use serde::Serialize;

use crate::{
    girders::Girder,
    struts::{self, Strut},
};

mod entities;
mod reader;

pub(crate) use entities::Entity;
use entities::Found;
use reader::Reader;

const MAX_UNPACKED: u64 = 256 * 1024 * 1024;
/// The most blocks the viewer is given. Larger builds are listed but not shown.
pub(crate) const MAX_BLOCKS: usize = 1_000_000;
const MAX_BUILT: usize = MAX_UNPACKED as usize;
const _: () = assert!(MAX_BLOCKS * (size_of::<Block>() + size_of::<Data>()) <= MAX_BUILT);
const MAX_SIDE: i32 = 4096;
const MAX_BEAMS: usize = 256;
const MAX_REACH: f64 = 30_000_000.0;

pub(crate) const AIR: &str = "minecraft:air";
const EMPTY_BLOCKS: [&str; 4] = [
    AIR,
    "minecraft:cave_air",
    "minecraft:void_air",
    "minecraft:structure_void",
];

/// Whether a block is one the reader leaves out: air, and the structure void.
pub(crate) fn is_empty_block(name: &str) -> bool {
    EMPTY_BLOCKS.contains(&name)
}

/// Why a file is not a structure the launcher reads.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum StructureError {
    #[error(transparent)]
    Nbt(#[from] NbtError),
    #[error("the file has no size, palette or blocks")]
    NotAStructure,
    #[error("a block lies outside the structure or names no palette entry")]
    BadBlock,
    #[error("the structure has more than {MAX_BLOCKS} blocks, or more to build than one file may")]
    TooLarge,
}

/// The key a copycat with one material stores it under; a copycat of several parts keys each part by its property.
pub(crate) const MATERIAL: &str = "material";
/// The key the block a copycat bracket copies is stored under, next to the materials of the block the bracket holds.
pub(crate) const BRACKET_MATERIAL: &str = "bracket";

/// One block state of the palette: a block ID and its properties, with what the data of its blocks says and what the blocks around a girder add.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct State {
    pub(crate) name: String,
    pub(crate) properties: BTreeMap<String, String>,
    pub(crate) data: Data,
    /// For a girder, what the blocks around it add to its look.
    pub(crate) girder: Option<Girder>,
}

/// What a block's data says of its look and of the items it holds. Blocks of one state whose data differs here get a palette entry each.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub(crate) struct Data {
    /// For a copycat, the blocks it copies, by part.
    pub(crate) materials: BTreeMap<String, Material>,
    pub(crate) bogey: Option<Bogey>,
    pub(crate) belt: Option<Belt>,
    pub(crate) frogport: Option<Frogport>,
    /// For a belt tunnel, the sides with flaps: one bit per direction number the game stores.
    pub(crate) flaps: Option<u8>,
    /// For a strut, the beams it holds.
    pub(crate) strut: Option<Strut>,
    /// The bracket that holds a shaft, a cogwheel or a pipe, as the block state its data names.
    pub(crate) bracket: Option<Material>,
    /// Which way a More Girder copycat turns the faces of the block it copies, and its copycat bracket those of its own: two numbers of 0 to 5, and 0 where nothing is copied.
    pub(crate) turns: [u8; 2],
    /// The items the game asks for on top of the block: what a copycat used up to copy its material, and the gauges of a factory gauge block.
    pub(crate) held: BTreeMap<String, u32>,
}

/// What a belt's block data says of its look, kept only when it differs from a bare belt.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub(crate) struct Belt {
    pub(crate) casing: Casing,
    /// Whether a cased belt wears a cover over its casing.
    pub(crate) covered: bool,
    /// The dye's name in lower case, as Create names the dyed belt textures.
    pub(crate) dye: Option<String>,
}

/// The casing a belt's block data names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub(crate) enum Casing {
    #[default]
    None,
    Andesite,
    Brass,
}

/// What a Frogport's block data says of its look: the way it faces and whether it wears goggles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Frogport {
    yaw_bits: u32,
    pub(crate) goggles: bool,
}

impl Frogport {
    pub(crate) fn new(yaw: f32, goggles: bool) -> Self {
        Self {
            yaw_bits: yaw.to_bits(),
            goggles,
        }
    }

    /// The way it faces, in the degrees Create turns it by.
    pub(crate) fn yaw(self) -> f32 {
        f32::from_bits(self.yaw_bits)
    }
}

/// Where a Frogport's block data says it sends packages: a block relative to it, and on a chain conveyor how far along the chain toward which neighbour.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Target {
    pub(crate) relative: [i32; 3],
    pub(crate) chain_pos: Option<f32>,
    pub(crate) connection: Option<[i32; 3]>,
}

/// What a train bogey's block data says of its look: the style chosen, whether it hangs upside down, and which way a Blocks & Bogies bogey was turned.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub(crate) struct Bogey {
    pub(crate) style: Option<String>,
    /// Only Rails' monorail bogey can hang upside down; Create's renderer and Rails' other styles never read the flag.
    pub(crate) upside_down: bool,
    /// Blocks & Bogies' `IsForwards`, flipped each time a player turns the bogey.
    pub(crate) is_forwards: bool,
    /// Blocks & Bogies' `AssemblyDirection`, a direction's name such as `SOUTH`.
    pub(crate) assembly_direction: Option<String>,
}

/// A block a copycat copies.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct Material {
    pub name: String,
    pub properties: BTreeMap<String, String>,
}

/// A structure template as the game and Create write it: its size, its palette and the blocks that are not air. Also the parts of the build that move on their own, and the entities it keeps next to its blocks.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct Structure {
    pub(crate) size: [i32; 3],
    /// The states of the main structure, then those of each sub-level, then those of each contraption: every block of the file names one of them.
    pub(crate) palette: Vec<State>,
    /// Four numbers a block: x, y, z and its palette index.
    pub(crate) blocks: Vec<u32>,
    /// The IDs of the blocks the file keeps block entity data for.
    pub(crate) block_entities: BTreeSet<String>,
    /// Sable's sub-levels, then the blocks each contraption carries, a contraption inside a sub-level placed and turned with it.
    pub(crate) sub_levels: Vec<SubLevel>,
    /// Every entity the main structure lists, as the schematicannon reads them: also those Sable lists there a second time, far outside the build, for an entity of a sub-level.
    pub(crate) entities: Vec<Entity>,
    /// The entities of the sub-levels that the main structure does not list too.
    pub(crate) moving_entities: Vec<Entity>,
}

/// A part of a schematic that moves on its own in the game: a box of blocks with its own place and turn. Either what Sable calls a sub-level, such as a turret on a swivel bearing, or the blocks a contraption carries, such as a cannon's barrel or what a bearing turns.
#[derive(Debug, Clone, PartialEq, Default, Serialize)]
#[cfg_attr(feature = "bindings", derive(ts_rs::TS), ts(export))]
#[serde(rename_all = "camelCase")]
pub struct SubLevel {
    /// Width, height and length of its box in blocks.
    pub size: [i32; 3],
    /// Four numbers a block that is not air: x, y, z in its own box and its index in the view's palette.
    pub blocks: Vec<u32>,
    /// Where the low corner of its box lies, in blocks from the low corner of the main structure.
    pub position: [f64; 3],
    /// The quaternion its box is turned by about its low corner: x, y, z and w, of length one.
    pub orientation: [f64; 4],
}

impl Structure {
    /// The blocks of every sub-level and contraption, one stretch each.
    pub(crate) fn moving_blocks(&self) -> Vec<&[u32]> {
        self.sub_levels
            .iter()
            .map(|part| part.blocks.as_slice())
            .collect()
    }
}

/// The bytes of a gzipped structure, unpacked, refusing what unpacks past a sane size. A file that is not gzipped is taken as it is.
pub(crate) fn unpack(packed: &[u8]) -> io::Result<Vec<u8>> {
    if !packed.starts_with(&[0x1f, 0x8b]) {
        return Ok(packed.to_vec());
    }
    let mut bytes = Vec::new();
    GzDecoder::new(packed)
        .take(MAX_UNPACKED + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_UNPACKED {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            "the structure unpacks too large",
        ));
    }
    Ok(bytes)
}

/// Reads the size of the main structure and the number of blocks that are not air, those of the sub-levels and the contraptions among them, skipping the rest, for the list.
pub(crate) fn measure(bytes: &[u8]) -> Result<([i32; 3], u64), StructureError> {
    let (structure, counted) = read_within(bytes, false, MAX_BUILT)?;
    Ok((structure.size, counted as u64))
}

/// Reads the whole structure for the viewer, with its sub-levels, its entities and the blocks its contraptions carry. A sub-level the file gives no size, palette, blocks or usable place is left out, and so is a contraption of a kind whose place and turn are not known, one that lies far outside the box it is listed in, and one a sub-level lists too.
pub(crate) fn read(bytes: &[u8]) -> Result<Structure, StructureError> {
    let (structure, counted) = read_within(bytes, true, MAX_BUILT)?;
    if counted > MAX_BLOCKS {
        return Err(StructureError::TooLarge);
    }
    Ok(structure)
}

fn read_within(
    bytes: &[u8],
    keep_blocks: bool,
    room: usize,
) -> Result<(Structure, usize), StructureError> {
    let mut root = Reader::at_root(bytes, room)?.template(keep_blocks, false)?;
    let moving = std::mem::take(&mut root.sub_levels);
    let listed = std::mem::take(&mut root.entities);
    let mut placing = Placing {
        palette: Vec::new(),
        block_entities: BTreeSet::new(),
        counted: 0,
        keep_blocks,
    };
    let (size, blocks) = placing.place(root)?.ok_or(StructureError::NotAStructure)?;
    let mut sub_levels = Vec::new();
    let mut inside = Vec::new();
    for mut template in moving {
        let Some((position, orientation)) = template.pose() else {
            continue;
        };
        let found = std::mem::take(&mut template.entities);
        if let Some((size, blocks)) = placing.place(template)? {
            sub_levels.push(SubLevel {
                size,
                blocks,
                position,
                orientation,
            });
            inside.extend(
                found
                    .into_iter()
                    .map(|entity| (entity, size, (position, orientation))),
            );
        }
    }
    let uuids = |found: &mut dyn Iterator<Item = &Found>| -> HashSet<[i32; 4]> {
        found.filter_map(|entity| entity.uuid).collect()
    };
    let in_sub_levels = uuids(&mut inside.iter().map(|(entity, ..)| entity));
    let in_root = uuids(&mut listed.iter());
    let mut carried = Vec::new();
    let mut entities = Vec::with_capacity(listed.len());
    for mut found in listed {
        let twice = found.uuid.is_some_and(|uuid| in_sub_levels.contains(&uuid));
        if !twice {
            carried.extend(found.part(size, None));
        }
        entities.push(found.entity);
    }
    let mut moving_entities = Vec::new();
    for (mut found, around, pose) in inside {
        carried.extend(found.part(around, Some(pose)));
        if found.uuid.is_none_or(|uuid| !in_root.contains(&uuid)) {
            moving_entities.push(found.entity);
        }
    }
    for template in carried {
        let Some((position, orientation)) = template.pose() else {
            continue;
        };
        if let Some((size, blocks)) = placing.place(template)? {
            sub_levels.push(SubLevel {
                size,
                blocks,
                position,
                orientation,
            });
        }
    }
    let structure = Structure {
        size,
        palette: placing.palette,
        blocks,
        block_entities: placing.block_entities,
        sub_levels,
        entities,
        moving_entities,
    };
    Ok((structure, placing.counted))
}

struct Block {
    at: [i32; 4],
    data: Option<Box<Data>>,
}

#[derive(Default)]
struct Template {
    size: Option<[i32; 3]>,
    palette: Option<Vec<State>>,
    blocks: Option<Vec<Block>>,
    position: Option<[f64; 3]>,
    orientation: Option<[f64; 4]>,
    sub_levels: Vec<Template>,
    entities: Vec<Found>,
}

impl Template {
    fn pose(&self) -> Option<([f64; 3], [f64; 4])> {
        let position = self.position?;
        let orientation = self.orientation?;
        let length = orientation
            .iter()
            .map(|part| part * part)
            .sum::<f64>()
            .sqrt();
        let in_reach = position.iter().all(|part| part.abs() <= MAX_REACH);
        (in_reach && length.is_finite() && length > f64::EPSILON)
            .then(|| (position, orientation.map(|part| part / length)))
    }
}

type Placed = ([i32; 3], Vec<u32>);

struct Placing {
    palette: Vec<State>,
    block_entities: BTreeSet<String>,
    counted: usize,
    keep_blocks: bool,
}

impl Placing {
    fn place(&mut self, template: Template) -> Result<Option<Placed>, StructureError> {
        let (Some(size), Some(states), Some(raw_blocks)) =
            (template.size, template.palette, template.blocks)
        else {
            return Ok(None);
        };
        if size.iter().any(|side| !(0..=MAX_SIDE).contains(side)) {
            return Err(StructureError::BadBlock);
        }
        let empty: Vec<bool> = states
            .iter()
            .map(|state| EMPTY_BLOCKS.contains(&state.name.as_str()))
            .collect();
        let first = self.palette.len();
        self.palette.extend(states);
        let has_struts = raw_blocks
            .iter()
            .any(|block| block.data.as_ref().is_some_and(|data| data.strut.is_some()));
        let around: HashMap<[i32; 3], usize> = raw_blocks
            .iter()
            .filter(|_| has_struts)
            .filter_map(|block| {
                let [x, y, z, state] = block.at;
                let own = usize::try_from(state)
                    .ok()
                    .filter(|own| *own < empty.len())?;
                struts::shapes_a_strut(&self.palette[first + own].name)
                    .then_some(([x, y, z], first + own))
            })
            .collect();
        let mut blocks = Vec::new();
        let mut with_data: HashMap<(usize, Data), usize> = HashMap::new();
        for block in raw_blocks {
            let [x, y, z, state] = block.at;
            let inside =
                (0..size[0]).contains(&x) && (0..size[1]).contains(&y) && (0..size[2]).contains(&z);
            let own = usize::try_from(state).map_err(|_| StructureError::BadBlock)?;
            if !inside || own >= empty.len() {
                return Err(StructureError::BadBlock);
            }
            if empty[own] {
                continue;
            }
            self.counted += 1;
            if !self.keep_blocks || self.counted > MAX_BLOCKS {
                continue;
            }
            let mut index = first + own;
            if block.data.is_some() && !self.block_entities.contains(&self.palette[index].name) {
                self.block_entities.insert(self.palette[index].name.clone());
            }
            let mut data = block.data.map(|data| *data).unwrap_or_default();
            if let Some(read) = data.strut.take() {
                let state = &self.palette[index];
                let block_at = |at: [i32; 3]| {
                    let state = &self.palette[*around.get(&at)?];
                    Some((state.name.as_str(), &state.properties))
                };
                data.strut =
                    struts::settled(read, &state.name, &state.properties, [x, y, z], &block_at);
            }
            if data != Data::default() {
                let palette = &mut self.palette;
                index = *with_data
                    .entry((index, data))
                    .or_insert_with_key(|(index, data)| {
                        palette.push(State {
                            data: data.clone(),
                            ..palette[*index].clone()
                        });
                        palette.len() - 1
                    });
            }
            blocks.extend([x as u32, y as u32, z as u32, index as u32]);
        }
        Ok(Some((size, blocks)))
    }
}

#[cfg(test)]
pub(crate) mod tests;
