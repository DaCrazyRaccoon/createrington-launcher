use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    io::{self, Read},
};

use flate2::read::GzDecoder;

const MAX_UNPACKED: u64 = 256 * 1024 * 1024;
const MAX_LENGTH: usize = 64 * 1024 * 1024;
/// How deep lists and compounds may nest, as the game limits it.
const MAX_DEPTH: usize = 512;
/// The most blocks the viewer is given. Larger builds are listed but not shown.
pub(crate) const MAX_BLOCKS: usize = 1_000_000;
/// The longest side a structure may have, so its positions fit the viewer's numbers.
const MAX_SIDE: i32 = 4096;

const END: u8 = 0;
const INT: u8 = 3;
const BYTE: u8 = 1;
const FLOAT: u8 = 5;
const STRING: u8 = 8;
const LIST: u8 = 9;
const COMPOUND: u8 = 10;
const INT_ARRAY: u8 = 11;

const BELT: &str = "create:belt";
const FROGPORT: &str = "create:package_frogport";

pub(crate) const AIR: &str = "minecraft:air";
/// Blocks that stand for nothing: a structure stores them, nobody draws them.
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
/// The block a copycat part holds when nothing was copied into it.
const NO_MATERIAL: &str = "create:copycat_base";

/// One block state of the palette: a block ID and its properties. A copycat also names the blocks it copies, by part, and a train bogey, a belt and a Frogport what their block data says of their look.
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

/// What of a block's data the viewer draws by.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
struct Data {
    materials: BTreeMap<String, Material>,
    bogey: Option<Bogey>,
    belt: Option<Belt>,
    frogport: Option<Frogport>,
    flaps: Option<u8>,
}

impl Data {
    fn is_empty(&self) -> bool {
        self.materials.is_empty()
            && self.bogey.is_none()
            && self.belt.is_none()
            && self.frogport.is_none()
            && self.flaps.is_none()
    }
}

/// A block a copycat copies: the block ID and its properties.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub(crate) struct Material {
    pub(crate) name: String,
    pub(crate) properties: BTreeMap<String, String>,
}

/// A structure template as the game and Create write it: its size, its palette and the blocks that are not air.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Structure {
    pub(crate) size: [i32; 3],
    pub(crate) palette: Vec<State>,
    /// Four numbers a block: x, y, z and its palette index.
    pub(crate) blocks: Vec<u32>,
    /// The IDs of the blocks the file keeps block entity data for.
    pub(crate) entities: BTreeSet<String>,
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

/// Reads the size and the number of blocks that are not air, skipping the rest, for the list.
pub(crate) fn measure(bytes: &[u8]) -> Result<([i32; 3], u64), NbtError> {
    let (structure, counted) = read_with(bytes, false)?;
    Ok((structure.size, counted as u64))
}

/// Reads the whole structure for the viewer.
pub(crate) fn read(bytes: &[u8]) -> Result<Structure, NbtError> {
    let (structure, counted) = read_with(bytes, true)?;
    if counted > MAX_BLOCKS {
        return Err(NbtError::TooLarge);
    }
    Ok(structure)
}

/// The structure, with its blocks only when `keep_blocks`, and how many blocks are not air.
fn read_with(bytes: &[u8], keep_blocks: bool) -> Result<(Structure, usize), NbtError> {
    let mut reader = Reader { bytes, at: 0 };
    if reader.u8()? != COMPOUND {
        return Err(NbtError::NoRoot);
    }
    reader.skip_string()?;
    let mut size = None;
    let mut palette = None;
    let mut raw_blocks: Vec<Block> = Vec::new();
    let mut has_blocks = false;
    while let Some((kind, name)) = reader.entry()? {
        match (kind, name.as_str()) {
            (LIST, "size") => size = Some(reader.position()?),
            (LIST, "palette") => palette = Some(reader.palette()?),
            (LIST, "palettes") => {
                let (item, count) = reader.list_header()?;
                if item != LIST && count > 0 {
                    return Err(NbtError::NotAStructure);
                }
                for index in 0..count {
                    match index {
                        0 => palette = Some(reader.palette()?),
                        _ => reader.skip(LIST, 2)?,
                    }
                }
            }
            (LIST, "blocks") => {
                has_blocks = true;
                raw_blocks = reader.blocks(keep_blocks)?;
            }
            _ => reader.skip(kind, 1)?,
        }
    }
    let (Some(size), Some(mut palette), true) = (size, palette, has_blocks) else {
        return Err(NbtError::NotAStructure);
    };
    if size.iter().any(|side| !(0..=MAX_SIDE).contains(side)) {
        return Err(NbtError::BadBlock);
    }
    let empty: Vec<bool> = palette
        .iter()
        .map(|state| EMPTY_BLOCKS.contains(&state.name.as_str()))
        .collect();
    let mut blocks = Vec::new();
    let mut entities = BTreeSet::new();
    let mut counted = 0usize;
    let mut with_data: HashMap<(usize, Data), usize> = HashMap::new();
    for block in raw_blocks {
        let [x, y, z, state] = block.at;
        let inside =
            (0..size[0]).contains(&x) && (0..size[1]).contains(&y) && (0..size[2]).contains(&z);
        let mut index = usize::try_from(state).map_err(|_| NbtError::BadBlock)?;
        if !inside || index >= palette.len() {
            return Err(NbtError::BadBlock);
        }
        if empty[index] {
            continue;
        }
        counted += 1;
        if keep_blocks && counted <= MAX_BLOCKS {
            if block.entity && !entities.contains(&palette[index].name) {
                entities.insert(palette[index].name.clone());
            }
            if !block.data.is_empty() {
                index =
                    *with_data
                        .entry((index, block.data))
                        .or_insert_with_key(|(index, data)| {
                            palette.push(State {
                                materials: data.materials.clone(),
                                bogey: data.bogey.clone(),
                                belt: data.belt.clone(),
                                frogport: data.frogport,
                                flaps: data.flaps,
                                ..palette[*index].clone()
                            });
                            palette.len() - 1
                        });
            }
            blocks.extend([x as u32, y as u32, z as u32, index as u32]);
        }
    }
    let structure = Structure {
        size,
        palette,
        blocks,
        entities,
    };
    Ok((structure, counted))
}

/// A block as the file lists it: x, y, z, its palette index, and what of its block data the viewer draws by, when it was read.
struct Block {
    at: [i32; 4],
    data: Data,
    entity: bool,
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

    /// A compound with a block's `Name` and `Properties`, as the palette and a copycat's block data write one.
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

    /// What of a block's data the viewer draws by. The materials a copycat names: `Material` for a copycat of one part, `material_data` with a `material` a part for the rest, a part that holds nothing left out. A bogey's `BogeyData`: its `BogeyStyle`, `UpsideDown`, `IsForwards` and `AssemblyDirection`. A belt's `Casing`, `Covered` and `Dye`. A Frogport's `PlacedYaw`, `Goggles` and `Target`. A belt tunnel's `Flaps`.
    fn data(&mut self) -> Result<Data, NbtError> {
        let mut materials = BTreeMap::new();
        let mut bogey = None;
        let mut id = None;
        let mut belt = Belt::default();
        let mut placed_yaw = 0.0;
        let mut goggles = false;
        let mut target = None;
        let mut flaps = 0u8;
        while let Some((kind, name)) = self.entry()? {
            match (kind, name.as_str()) {
                (STRING, "id") => id = Some(self.string()?),
                (LIST, "Flaps") => flaps = self.directions(4)?,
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
                (COMPOUND, "Material") => {
                    materials.insert(MATERIAL.to_owned(), self.material(4)?);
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
                                _ => self.skip(kind, 6)?,
                            }
                        }
                    }
                }
                _ => self.skip(kind, 4)?,
            }
        }
        materials.retain(|_, material| material.name != NO_MATERIAL);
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
        Ok(Data {
            materials,
            bogey,
            belt,
            frogport,
            flaps,
        })
    }

    /// A list of direction numbers as one bit each; a number outside the six directions or an entry that is not an int is left out.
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

    /// A package port's `Target`: `relative_pos`, and for a chain conveyor `chain_pos` and `connection`. `None` when its `relative_pos` cannot be read, so the port is drawn as if it had no target.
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

    /// A block position written as an int array or a list of ints, or `None` when it is not three ints.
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
pub(crate) mod tests {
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
        root.push(END);
        let mut encoder = GzEncoder::new(Vec::new(), Compression::default());
        encoder.write_all(&root).unwrap();
        encoder.finish().unwrap()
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
        let palette =
            list_of_compounds(&[state("create_vibrant_vaults:lime_package_frogport", &[])]);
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
}
