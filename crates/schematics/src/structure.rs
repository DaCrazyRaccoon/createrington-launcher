use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    io::{self, Read},
};

use flate2::read::GzDecoder;

use crate::{
    girders::Girder,
    struts::{self, Beam, Facing, Peer, Strut},
};

mod entities;

pub(crate) use entities::Entity;
use entities::Found;

const MAX_UNPACKED: u64 = 256 * 1024 * 1024;
const MAX_LENGTH: usize = 64 * 1024 * 1024;
const MAX_DEPTH: usize = 512;
/// The most blocks the viewer is given. Larger builds are listed but not shown.
pub(crate) const MAX_BLOCKS: usize = 1_000_000;
const MAX_SIDE: i32 = 4096;
const MAX_REACH: f64 = 30_000_000.0;

const END: u8 = 0;
const INT: u8 = 3;
const BYTE: u8 = 1;
const FLOAT: u8 = 5;
const DOUBLE: u8 = 6;
const STRING: u8 = 8;
const LIST: u8 = 9;
const COMPOUND: u8 = 10;
const INT_ARRAY: u8 = 11;

const BELT: &str = "create:belt";
const FROGPORT: &str = "create:package_frogport";
const FACTORY_PANEL: &str = "create:factory_panel";
const FACTORY_GAUGE: &str = "create:factory_gauge";
const GAUGE_SLOTS: [&str; 4] = ["top_left", "top_right", "bottom_left", "bottom_right"];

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

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum NbtError {
    #[error("the file ends before its data does")]
    Truncated,
    #[error("tag type {0} is not known")]
    UnknownTag(u8),
    #[error("a length in the file is out of bounds")]
    BadLength,
    #[error("the file does not start with a compound")]
    NoRoot,
    #[error("the file nests deeper than {MAX_DEPTH} levels")]
    TooDeep,
    #[error("the file has no size, palette or blocks")]
    NotAStructure,
    #[error("a block lies outside the structure or names no palette entry")]
    BadBlock,
    #[error("the structure has more than {MAX_BLOCKS} blocks")]
    TooLarge,
}

/// The key a copycat with one material stores it under; a copycat of several parts keys each part by its property.
pub(crate) const MATERIAL: &str = "material";
/// The key the block a copycat bracket copies is stored under, next to the materials of the block the bracket holds.
pub(crate) const BRACKET_MATERIAL: &str = "bracket";
const NO_MATERIAL: &str = "create:copycat_base";
const COPYCAT_BRACKET: &str = "createmoregirder:copycat_bracket";

/// One block state of the palette: a block ID and its properties. A copycat also names the blocks it copies, by part, and a train bogey, a belt, a Frogport and a strut what their block data says of their look.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct State {
    pub(crate) name: String,
    pub(crate) properties: BTreeMap<String, String>,
    pub(crate) materials: BTreeMap<String, Material>,
    pub(crate) bogey: Option<Bogey>,
    pub(crate) belt: Option<Belt>,
    pub(crate) frogport: Option<Frogport>,
    /// For a belt tunnel, the sides with flaps: one bit per direction number the game stores.
    pub(crate) flaps: Option<u8>,
    /// For a strut, the beams it holds.
    pub(crate) strut: Option<Strut>,
    /// For a girder, what the blocks around it add to its look.
    pub(crate) girder: Option<Girder>,
    /// The bracket that holds a shaft, a cogwheel or a pipe, as the block state its data names.
    pub(crate) bracket: Option<Material>,
    /// Which way a More Girder copycat turns the faces of the block it copies, and its copycat bracket those of its own: two numbers of 0 to 5.
    pub(crate) turns: [u8; 2],
    /// The items its block data holds that the game asks for on top of the block: what a copycat used up to copy its material, and the gauges of a factory gauge block.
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

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
struct Data {
    materials: BTreeMap<String, Material>,
    bogey: Option<Bogey>,
    belt: Option<Belt>,
    frogport: Option<Frogport>,
    flaps: Option<u8>,
    strut: Option<Strut>,
    bracket: Option<Material>,
    turns: [u8; 2],
    held: BTreeMap<String, u32>,
}

impl Data {
    fn is_empty(&self) -> bool {
        self.materials.is_empty()
            && self.bogey.is_none()
            && self.belt.is_none()
            && self.frogport.is_none()
            && self.flaps.is_none()
            && self.strut.is_none()
            && self.bracket.is_none()
            && self.held.is_empty()
    }
}

/// A block a copycat copies: the block ID and its properties.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub(crate) struct Material {
    pub(crate) name: String,
    pub(crate) properties: BTreeMap<String, String>,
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

/// A part of a build that moves on its own: a box of blocks, where its low corner lies and how it is turned about that corner. Sable writes one under `sub_levels`, such as a turret on a swivel bearing; the blocks a contraption entity carries, such as a cannon's barrel, are read into the same shape.
#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) struct SubLevel {
    pub(crate) size: [i32; 3],
    /// Four numbers a block: x, y, z in its own box and its index in the structure's palette.
    pub(crate) blocks: Vec<u32>,
    /// Where the low corner of its box lies, in blocks from the low corner of the main structure.
    pub(crate) position: [f64; 3],
    /// The quaternion its box is turned by about its low corner: x, y, z and w, of length one.
    pub(crate) orientation: [f64; 4],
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
pub(crate) fn measure(bytes: &[u8]) -> Result<([i32; 3], u64), NbtError> {
    let (structure, counted) = read_with(bytes, false)?;
    Ok((structure.size, counted as u64))
}

/// Reads the whole structure for the viewer, with its sub-levels, its entities and the blocks its contraptions carry. A sub-level the file gives no size, palette, blocks or usable place is left out, and so is a contraption of a kind whose place and turn are not known, one that lies far outside the box it is listed in, and one a sub-level lists too.
pub(crate) fn read(bytes: &[u8]) -> Result<Structure, NbtError> {
    let (structure, counted) = read_with(bytes, true)?;
    if counted > MAX_BLOCKS {
        return Err(NbtError::TooLarge);
    }
    Ok(structure)
}

fn read_with(bytes: &[u8], keep_blocks: bool) -> Result<(Structure, usize), NbtError> {
    let mut reader = Reader { bytes, at: 0 };
    if reader.u8()? != COMPOUND {
        return Err(NbtError::NoRoot);
    }
    reader.skip_string()?;
    let mut root = reader.template(keep_blocks, false)?;
    let moving = std::mem::take(&mut root.sub_levels);
    let listed = std::mem::take(&mut root.entities);
    let mut placing = Placing {
        palette: Vec::new(),
        block_entities: BTreeSet::new(),
        counted: 0,
        keep_blocks,
    };
    let (size, blocks) = placing.place(root)?.ok_or(NbtError::NotAStructure)?;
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
    data: Data,
    entity: bool,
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
    fn place(&mut self, template: Template) -> Result<Option<Placed>, NbtError> {
        let (Some(size), Some(states), Some(raw_blocks)) =
            (template.size, template.palette, template.blocks)
        else {
            return Ok(None);
        };
        if size.iter().any(|side| !(0..=MAX_SIDE).contains(side)) {
            return Err(NbtError::BadBlock);
        }
        let empty: Vec<bool> = states
            .iter()
            .map(|state| EMPTY_BLOCKS.contains(&state.name.as_str()))
            .collect();
        let first = self.palette.len();
        self.palette.extend(states);
        let has_struts = raw_blocks.iter().any(|block| block.data.strut.is_some());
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
            let own = usize::try_from(state).map_err(|_| NbtError::BadBlock)?;
            if !inside || own >= empty.len() {
                return Err(NbtError::BadBlock);
            }
            if empty[own] {
                continue;
            }
            self.counted += 1;
            if !self.keep_blocks || self.counted > MAX_BLOCKS {
                continue;
            }
            let mut index = first + own;
            if block.entity && !self.block_entities.contains(&self.palette[index].name) {
                self.block_entities.insert(self.palette[index].name.clone());
            }
            let mut data = block.data;
            if let Some(read) = data.strut.take() {
                let state = &self.palette[index];
                let block_at = |at: [i32; 3]| {
                    let state = &self.palette[*around.get(&at)?];
                    Some((state.name.as_str(), &state.properties))
                };
                data.strut =
                    struts::settled(read, &state.name, &state.properties, [x, y, z], &block_at);
            }
            if !data.is_empty() {
                let palette = &mut self.palette;
                index = *with_data
                    .entry((index, data))
                    .or_insert_with_key(|(index, data)| {
                        palette.push(State {
                            materials: data.materials.clone(),
                            bogey: data.bogey.clone(),
                            belt: data.belt.clone(),
                            frogport: data.frogport,
                            flaps: data.flaps,
                            strut: data.strut.clone(),
                            bracket: data.bracket.clone(),
                            turns: data.turns,
                            held: data.held.clone(),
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

struct Reader<'a> {
    bytes: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, count: usize) -> Result<&[u8], NbtError> {
        let end = self.at.checked_add(count).ok_or(NbtError::BadLength)?;
        let taken = self.bytes.get(self.at..end).ok_or(NbtError::Truncated)?;
        self.at = end;
        Ok(taken)
    }

    fn u8(&mut self) -> Result<u8, NbtError> {
        Ok(self.take(1)?[0])
    }

    fn u16(&mut self) -> Result<u16, NbtError> {
        let bytes = self.take(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    fn i32(&mut self) -> Result<i32, NbtError> {
        let bytes = self.take(4)?;
        Ok(i32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn f32(&mut self) -> Result<f32, NbtError> {
        Ok(f32::from_bits(self.i32()? as u32))
    }

    fn f64(&mut self) -> Result<f64, NbtError> {
        let bytes = self.take(8)?;
        let mut eight = [0u8; 8];
        eight.copy_from_slice(bytes);
        Ok(f64::from_be_bytes(eight))
    }

    fn template(&mut self, keep_blocks: bool, nested: bool) -> Result<Template, NbtError> {
        let depth = if nested { 3 } else { 1 };
        let mut template = Template::default();
        while let Some((kind, name)) = self.entry()? {
            match (kind, name.as_str()) {
                (LIST, "size") => template.size = Some(self.position()?),
                (LIST, "palette") => template.palette = Some(self.palette()?),
                (LIST, "palettes") => {
                    let (item, count) = self.list_header()?;
                    if item != LIST && count > 0 {
                        return Err(NbtError::NotAStructure);
                    }
                    for index in 0..count {
                        match index {
                            0 => template.palette = Some(self.palette()?),
                            _ => self.skip(LIST, depth + 1)?,
                        }
                    }
                }
                (LIST, "blocks") => template.blocks = Some(self.blocks(keep_blocks)?),
                (LIST, "entities") => template.entities = self.entities(keep_blocks, depth)?,
                (LIST, "sub_levels") if !nested => {
                    let (item, count) = self.list_header()?;
                    for _ in 0..count {
                        match item {
                            COMPOUND => template.sub_levels.push(self.template(keep_blocks, true)?),
                            _ => self.skip(item, depth + 1)?,
                        }
                    }
                }
                (COMPOUND, "position") if nested => {
                    template.position = self.doubles(["x", "y", "z"], depth + 1)?;
                }
                (COMPOUND, "orientation") if nested => {
                    template.orientation = self.doubles(["x", "y", "z", "w"], depth + 1)?;
                }
                _ => self.skip(kind, depth)?,
            }
        }
        Ok(template)
    }

    fn doubles<const N: usize>(
        &mut self,
        keys: [&str; N],
        depth: usize,
    ) -> Result<Option<[f64; N]>, NbtError> {
        let mut found = [None; N];
        while let Some((kind, name)) = self.entry()? {
            match keys.iter().position(|key| *key == name) {
                Some(at) if kind == DOUBLE => found[at] = Some(self.f64()?),
                _ => self.skip(kind, depth)?,
            }
        }
        let mut values = [0.0; N];
        for (value, read) in values.iter_mut().zip(found) {
            match read {
                Some(read) => *value = read,
                None => return Ok(None),
            }
        }
        Ok(Some(values))
    }

    fn length(&mut self) -> Result<usize, NbtError> {
        let length = usize::try_from(self.i32()?).map_err(|_| NbtError::BadLength)?;
        if length > MAX_LENGTH {
            return Err(NbtError::BadLength);
        }
        Ok(length)
    }

    fn string(&mut self) -> Result<String, NbtError> {
        let length = usize::from(self.u16()?);
        Ok(String::from_utf8_lossy(self.take(length)?).into_owned())
    }

    fn skip_string(&mut self) -> Result<(), NbtError> {
        let length = usize::from(self.u16()?);
        self.take(length).map(drop)
    }

    fn entry(&mut self) -> Result<Option<(u8, String)>, NbtError> {
        let kind = self.u8()?;
        if kind == END {
            return Ok(None);
        }
        Ok(Some((kind, self.string()?)))
    }

    fn list_header(&mut self) -> Result<(u8, usize), NbtError> {
        let item = self.u8()?;
        let count = self.length()?;
        Ok((item, count))
    }

    fn position(&mut self) -> Result<[i32; 3], NbtError> {
        let (item, count) = self.list_header()?;
        if item != INT || count != 3 {
            return Err(NbtError::NotAStructure);
        }
        Ok([self.i32()?, self.i32()?, self.i32()?])
    }

    fn palette(&mut self) -> Result<Vec<State>, NbtError> {
        let (item, count) = self.list_header()?;
        if count == 0 {
            return Ok(Vec::new());
        }
        if item != COMPOUND {
            return Err(NbtError::NotAStructure);
        }
        let mut palette = Vec::with_capacity(count.min(4096));
        for _ in 0..count {
            let material = self.material(3)?;
            palette.push(State {
                name: material.name,
                properties: material.properties,
                ..State::default()
            });
        }
        Ok(palette)
    }

    fn material(&mut self, depth: usize) -> Result<Material, NbtError> {
        let mut material = Material::default();
        while let Some((kind, name)) = self.entry()? {
            match (kind, name.as_str()) {
                (STRING, "Name") => material.name = self.string()?,
                (COMPOUND, "Properties") => {
                    while let Some((kind, key)) = self.entry()? {
                        match kind {
                            STRING => {
                                let value = self.string()?;
                                material.properties.insert(key, value);
                            }
                            _ => self.skip(kind, depth + 1)?,
                        }
                    }
                }
                _ => self.skip(kind, depth)?,
            }
        }
        Ok(material)
    }

    fn stack(&mut self, depth: usize) -> Result<Option<(String, u32)>, NbtError> {
        let mut id = None;
        let mut count = 1;
        while let Some((kind, name)) = self.entry()? {
            match (kind, name.as_str()) {
                (STRING, "id") => id = Some(self.string()?),
                (INT, "count") => count = self.i32()?,
                (BYTE, "Count") => count = i32::from(self.u8()? as i8),
                _ => self.skip(kind, depth)?,
            }
        }
        let count = u32::try_from(count).unwrap_or(0);
        Ok(id
            .map(|id| crate::assets::full_id(&id))
            .filter(|id| count > 0 && id != AIR)
            .map(|id| (id, count)))
    }

    fn data(&mut self) -> Result<Data, NbtError> {
        let mut materials = BTreeMap::new();
        let mut bogey = None;
        let mut id = None;
        let mut belt = Belt::default();
        let mut placed_yaw = 0.0;
        let mut goggles = false;
        let mut target = None;
        let mut flaps = 0u8;
        let mut held: BTreeMap<String, u32> = BTreeMap::new();
        let mut used_up = None;
        let mut gauges = 0;
        let mut beams = Vec::new();
        let mut taut = Vec::new();
        let mut bracket = None;
        let mut turns = [0u8; 2];
        let turn_of = |number: i32| number.rem_euclid(6) as u8;
        while let Some((kind, name)) = self.entry()? {
            match (kind, name.as_str()) {
                (STRING, "id") => id = Some(self.string()?),
                (COMPOUND, "Item") => used_up = self.stack(4)?,
                (COMPOUND, slot) if GAUGE_SLOTS.contains(&slot) => {
                    gauges += 1;
                    self.skip(kind, 4)?;
                }
                (LIST, "Flaps") => flaps = self.directions(4)?,
                (LIST, "Connections") => beams = self.beams(4)?,
                (LIST, "TensionedConnections") => taut = self.beams(4)?,
                (STRING, "Casing") => {
                    belt.casing = match self.string()?.as_str() {
                        "ANDESITE" => Casing::Andesite,
                        "BRASS" => Casing::Brass,
                        _ => Casing::None,
                    }
                }
                (BYTE, "Covered") => belt.covered = self.u8()? != 0,
                (STRING, "Dye") => {
                    let dye = self.string()?.to_ascii_lowercase();
                    if !dye.is_empty() && dye.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
                        belt.dye = Some(dye);
                    }
                }
                (FLOAT, "PlacedYaw") => placed_yaw = self.f32()?,
                (BYTE, "Goggles") => goggles = self.u8()? != 0,
                (COMPOUND, "Target") => target = self.target()?,
                (COMPOUND, "Material" | "MimickedState") => {
                    materials.insert(MATERIAL.to_owned(), self.material(4)?);
                }
                (INT, "FaceRotation") => turns[0] = turn_of(self.i32()?),
                (COMPOUND, "Bracket") => bracket = Some(self.material(4)?),
                (COMPOUND, "CMGMimickedBracket") => {
                    while let Some((kind, key)) = self.entry()? {
                        match (kind, key.as_str()) {
                            (COMPOUND, "MimickedState") => {
                                materials.insert(BRACKET_MATERIAL.to_owned(), self.material(5)?);
                            }
                            (INT, "FaceRotation") => turns[1] = turn_of(self.i32()?),
                            _ => self.skip(kind, 5)?,
                        }
                    }
                }
                (COMPOUND, "BogeyData") => bogey = Some(self.bogey()?),
                (COMPOUND, "material_data") => {
                    while let Some((kind, part)) = self.entry()? {
                        if kind != COMPOUND {
                            self.skip(kind, 5)?;
                            continue;
                        }
                        while let Some((kind, key)) = self.entry()? {
                            match (kind, key.as_str()) {
                                (COMPOUND, "material") => {
                                    materials.insert(part.clone(), self.material(6)?);
                                }
                                (COMPOUND, "consumedItem") => {
                                    if let Some((item, count)) = self.stack(6)? {
                                        *held.entry(item).or_default() += count;
                                    }
                                }
                                _ => self.skip(kind, 6)?,
                            }
                        }
                    }
                }
                _ => self.skip(kind, 4)?,
            }
        }
        if let (true, Some((item, count))) = (materials.contains_key(MATERIAL), used_up) {
            *held.entry(item).or_default() += count;
        }
        if id.as_deref() == Some(FACTORY_PANEL) && gauges > 0 {
            held.insert(FACTORY_GAUGE.to_owned(), gauges);
        }
        materials.retain(|_, material| material.name != NO_MATERIAL && material.name != AIR);
        let bracket = bracket.filter(|bracket| bracket.name != AIR);
        if bracket
            .as_ref()
            .is_none_or(|bracket| bracket.name != COPYCAT_BRACKET)
        {
            materials.remove(BRACKET_MATERIAL);
            turns[1] = 0;
        }
        if !materials.contains_key(MATERIAL) {
            turns[0] = 0;
        }
        for item in bracket
            .iter()
            .chain(materials.get(BRACKET_MATERIAL))
            .map(|block| &block.name)
        {
            *held.entry(item.clone()).or_default() += 1;
        }
        let belt = (id.as_deref() == Some(BELT) && belt != Belt::default()).then_some(belt);
        let frogport = (id.as_deref() == Some(FROGPORT)).then(|| {
            Frogport::new(
                crate::frogports::facing(placed_yaw, target.as_ref()),
                goggles,
            )
        });
        let tunnel = id
            .as_deref()
            .is_some_and(|id| crate::flaps::TUNNELS.contains(&id));
        let flaps = (tunnel && flaps != 0).then_some(flaps);
        for beam in &mut beams {
            beam.taut = taut.iter().any(|tight| tight.offset == beam.offset);
        }
        let strut = (!beams.is_empty()).then_some(Strut { sunk: false, beams });
        Ok(Data {
            materials,
            bogey,
            belt,
            frogport,
            flaps,
            strut,
            bracket,
            turns,
            held,
        })
    }

    fn beams(&mut self, depth: usize) -> Result<Vec<Beam>, NbtError> {
        let (item, count) = self.list_header()?;
        let mut beams = Vec::new();
        for _ in 0..count {
            if item != COMPOUND {
                self.skip(item, depth + 1)?;
                continue;
            }
            let mut offset = [0; 3];
            let mut cost = 0;
            let mut facing = None;
            while let Some((kind, name)) = self.entry()? {
                match (kind, name.as_str()) {
                    (INT, "X") => offset[0] = self.i32()?,
                    (INT, "Y") => offset[1] = self.i32()?,
                    (INT, "Z") => offset[2] = self.i32()?,
                    (INT, "Cost") => cost = self.i32()?,
                    (INT, "Facing") => facing = Some(Facing::numbered(self.i32()?)),
                    _ => self.skip(kind, depth + 2)?,
                }
            }
            beams.push(Beam {
                offset,
                cost: u32::try_from(cost).unwrap_or(0),
                peer: facing.map(|facing| Peer {
                    facing,
                    sunk: false,
                }),
                taut: false,
            });
        }
        Ok(beams)
    }

    fn directions(&mut self, depth: usize) -> Result<u8, NbtError> {
        let (item, count) = self.list_header()?;
        let mut bits = 0u8;
        for _ in 0..count {
            if item != INT {
                self.skip(item, depth + 1)?;
                continue;
            }
            if let Ok(number @ 0..=5) = u8::try_from(self.i32()?) {
                bits |= 1 << number;
            }
        }
        Ok(bits)
    }

    fn target(&mut self) -> Result<Option<Target>, NbtError> {
        let mut target = Target::default();
        let mut relative = None;
        while let Some((kind, name)) = self.entry()? {
            match (kind, name.as_str()) {
                (INT_ARRAY | LIST, "relative_pos") => relative = self.three_ints(kind, 5)?,
                (INT_ARRAY | LIST, "connection") => target.connection = self.three_ints(kind, 5)?,
                (FLOAT, "chain_pos") => target.chain_pos = Some(self.f32()?),
                _ => self.skip(kind, 5)?,
            }
        }
        Ok(relative.map(|relative| Target { relative, ..target }))
    }

    fn three_ints(&mut self, kind: u8, depth: usize) -> Result<Option<[i32; 3]>, NbtError> {
        let count = if kind == INT_ARRAY {
            self.length()?
        } else {
            let (item, count) = self.list_header()?;
            if item != INT {
                for _ in 0..count {
                    self.skip(item, depth + 1)?;
                }
                return Ok(None);
            }
            count
        };
        let mut values = Vec::with_capacity(count.min(3));
        for _ in 0..count {
            values.push(self.i32()?);
        }
        Ok(<[i32; 3]>::try_from(values).ok())
    }

    fn bogey(&mut self) -> Result<Bogey, NbtError> {
        let mut bogey = Bogey::default();
        while let Some((kind, name)) = self.entry()? {
            match (kind, name.as_str()) {
                (STRING, "BogeyStyle") => bogey.style = Some(self.string()?),
                (BYTE, "UpsideDown") => bogey.upside_down = self.u8()? != 0,
                (BYTE, "IsForwards") => bogey.is_forwards = self.u8()? != 0,
                (STRING, "AssemblyDirection") => bogey.assembly_direction = Some(self.string()?),
                _ => self.skip(kind, 5)?,
            }
        }
        Ok(bogey)
    }

    fn blocks(&mut self, with_data: bool) -> Result<Vec<Block>, NbtError> {
        let (item, count) = self.list_header()?;
        if count == 0 {
            return Ok(Vec::new());
        }
        if item != COMPOUND {
            return Err(NbtError::NotAStructure);
        }
        let mut blocks = Vec::with_capacity(count.min(MAX_BLOCKS));
        for _ in 0..count {
            let mut pos = None;
            let mut state = None;
            let mut data = Data::default();
            let mut entity = false;
            while let Some((kind, name)) = self.entry()? {
                match (kind, name.as_str()) {
                    (LIST, "pos") => pos = Some(self.position()?),
                    (INT, "state") => state = Some(self.i32()?),
                    (COMPOUND, "nbt") if with_data => {
                        entity = true;
                        data = self.data()?;
                    }
                    _ => self.skip(kind, 3)?,
                }
            }
            let (Some([x, y, z]), Some(state)) = (pos, state) else {
                return Err(NbtError::BadBlock);
            };
            blocks.push(Block {
                at: [x, y, z, state],
                data,
                entity,
            });
        }
        Ok(blocks)
    }

    fn skip(&mut self, kind: u8, depth: usize) -> Result<(), NbtError> {
        if depth >= MAX_DEPTH && (kind == LIST || kind == COMPOUND) {
            return Err(NbtError::TooDeep);
        }
        match kind {
            1..=6 => self.take(fixed_size(kind)).map(drop),
            7 => {
                let length = self.length()?;
                self.take(length).map(drop)
            }
            STRING => self.skip_string(),
            LIST => {
                let (item, count) = self.list_header()?;
                if (1..=6).contains(&item) {
                    let size = count
                        .checked_mul(fixed_size(item))
                        .ok_or(NbtError::BadLength)?;
                    return self.take(size).map(drop);
                }
                if item == END {
                    return Ok(());
                }
                for _ in 0..count {
                    self.skip(item, depth + 1)?;
                }
                Ok(())
            }
            COMPOUND => {
                while let Some((kind, _)) = self.entry()? {
                    self.skip(kind, depth + 1)?;
                }
                Ok(())
            }
            11 | 12 => {
                let count = self.length()?;
                let size = count
                    .checked_mul(if kind == 11 { 4 } else { 8 })
                    .ok_or(NbtError::BadLength)?;
                self.take(size).map(drop)
            }
            other => Err(NbtError::UnknownTag(other)),
        }
    }
}

fn fixed_size(kind: u8) -> usize {
    match kind {
        1 => 1,
        2 => 2,
        3 | 5 => 4,
        _ => 8,
    }
}

#[cfg(test)]
pub(crate) mod tests;
