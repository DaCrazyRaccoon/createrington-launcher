use std::collections::BTreeMap;

use launcher_nbt::{NbtError, BYTE, COMPOUND, DOUBLE, FLOAT, INT, INT_ARRAY, LIST, STRING};

use super::{
    Belt, Block, Bogey, Casing, Data, Frogport, Material, State, StructureError, Target, Template,
    AIR, BRACKET_MATERIAL, MATERIAL, MAX_BEAMS,
};
use crate::{
    facing::Facing,
    ids::BELT,
    struts::{Beam, Peer, Strut},
};

const FROGPORT: &str = "create:package_frogport";
const FACTORY_PANEL: &str = "create:factory_panel";
const FACTORY_GAUGE: &str = "create:factory_gauge";
const GAUGE_SLOTS: [&str; 4] = ["top_left", "top_right", "bottom_left", "bottom_right"];
const NO_MATERIAL: &str = "create:copycat_base";
const COPYCAT_BRACKET: &str = "createmoregirder:copycat_bracket";

/// A cursor over a structure's tags that counts how many lists and compounds deep it stands, so a tag it passes over is held to the nesting limit wherever it lies. A compound is read through `entries` and a list through `items`: nothing else moves the count. It also counts what is built from the file: a record kept for a tag takes its room first, through `take_room`, and a list of them through `records`.
pub(super) struct Reader<'a> {
    nbt: launcher_nbt::Reader<'a>,
    depth: usize,
    room: usize,
}

macro_rules! numbers {
    ($($name:ident: $kind:ty),*) => {
        $(pub(super) fn $name(&mut self) -> Result<$kind, StructureError> {
            Ok(self.nbt.$name()?)
        })*
    };
}

impl<'a> Reader<'a> {
    /// A reader that stands in the root compound, before its first tag, with `room` bytes for what is built from the file.
    pub(super) fn at_root(bytes: &'a [u8], room: usize) -> Result<Self, StructureError> {
        let mut nbt = launcher_nbt::Reader::at_root(bytes)?;
        nbt.skip_string()?;
        Ok(Self {
            nbt,
            depth: 0,
            room,
        })
    }

    /// Takes the room of one `T` out of what the file may still have built from it, and refuses the file when that much is not left. Without it a tag of one byte becomes a record of hundreds.
    pub(super) fn take_room<T>(&mut self) -> Result<(), StructureError> {
        self.take_room_of::<T>(1)
    }

    /// An empty list with the room for every record a list of `count` compounds becomes, taken as `take_room` takes it: a list that announces more than the file may build is refused at its header, and none grows past what was taken. A list of anything else becomes no record and takes no room.
    pub(super) fn records<T>(&mut self, item: u8, count: usize) -> Result<Vec<T>, StructureError> {
        let count = if item == COMPOUND { count } else { 0 };
        self.take_room_of::<T>(count)?;
        Ok(Vec::with_capacity(count))
    }

    fn take_room_of<T>(&mut self, count: usize) -> Result<(), StructureError> {
        self.room = count
            .checked_mul(size_of::<T>())
            .and_then(|size| self.room.checked_sub(size))
            .ok_or(StructureError::TooLarge)?;
        Ok(())
    }

    numbers!(u8: u8, i32: i32, i64: i64, f32: f32, f64: f64, string: String, length: usize);

    /// The kind of a list's items and how many it holds. The items are then read through `items`.
    pub(super) fn list_header(&mut self) -> Result<(u8, usize), StructureError> {
        Ok(self.nbt.list_header()?)
    }

    /// Passes over so many bytes of an array.
    pub(super) fn pass_bytes(&mut self, count: usize) -> Result<(), StructureError> {
        self.nbt.take(count)?;
        Ok(())
    }

    /// Hands `read` the kind and the name of every tag of the compound the reader stands at, one level deeper.
    pub(super) fn entries(
        &mut self,
        mut read: impl FnMut(&mut Self, u8, String) -> Result<(), StructureError>,
    ) -> Result<(), StructureError> {
        self.depth += 1;
        while let Some((kind, name)) = self.nbt.entry()? {
            read(self, kind, name)?;
        }
        self.depth -= 1;
        Ok(())
    }

    /// Calls `read` once for each of the `count` items of the list whose header was just read, one level deeper, with the item's index.
    pub(super) fn items(
        &mut self,
        count: usize,
        mut read: impl FnMut(&mut Self, usize) -> Result<(), StructureError>,
    ) -> Result<(), StructureError> {
        self.depth += 1;
        for index in 0..count {
            read(self, index)?;
        }
        self.depth -= 1;
        Ok(())
    }

    /// Passes over the payload of a tag of `kind` where the reader stands.
    pub(super) fn pass(&mut self, kind: u8) -> Result<(), StructureError> {
        Ok(self.nbt.skip(kind, self.depth)?)
    }

    pub(super) fn template(
        &mut self,
        keep_blocks: bool,
        nested: bool,
    ) -> Result<Template, StructureError> {
        let mut template = Template::default();
        self.entries(|reader, kind, name| {
            match (kind, name.as_str()) {
                (LIST, "size") => template.size = Some(reader.position()?),
                (LIST, "palette") => template.palette = Some(reader.palette()?),
                (LIST, "palettes") => {
                    let (item, count) = reader.list_header()?;
                    if item != LIST && count > 0 {
                        return Err(StructureError::NotAStructure);
                    }
                    reader.items(count, |reader, index| {
                        match index {
                            0 => template.palette = Some(reader.palette()?),
                            _ => reader.pass(LIST)?,
                        }
                        Ok(())
                    })?;
                }
                (LIST, "blocks") => template.blocks = Some(reader.blocks(keep_blocks)?),
                (LIST, "entities") => template.entities = reader.entities(keep_blocks)?,
                (LIST, "sub_levels") if !nested => {
                    let (item, count) = reader.list_header()?;
                    let mut parts = reader.records(item, count)?;
                    reader.items(count, |reader, _| {
                        match item {
                            COMPOUND => parts.push(reader.template(keep_blocks, true)?),
                            _ => reader.pass(item)?,
                        }
                        Ok(())
                    })?;
                    template.sub_levels = parts;
                }
                (COMPOUND, "position") if nested => {
                    template.position = reader.doubles(["x", "y", "z"])?;
                }
                (COMPOUND, "orientation") if nested => {
                    template.orientation = reader.doubles(["x", "y", "z", "w"])?;
                }
                _ => reader.pass(kind)?,
            }
            Ok(())
        })?;
        Ok(template)
    }

    fn doubles<const N: usize>(
        &mut self,
        keys: [&str; N],
    ) -> Result<Option<[f64; N]>, StructureError> {
        let mut found = [None; N];
        self.entries(|reader, kind, name| {
            match keys.iter().position(|key| *key == name) {
                Some(at) if kind == DOUBLE => found[at] = Some(reader.f64()?),
                _ => reader.pass(kind)?,
            }
            Ok(())
        })?;
        let mut values = [0.0; N];
        for (value, read) in values.iter_mut().zip(found) {
            match read {
                Some(read) => *value = read,
                None => return Ok(None),
            }
        }
        Ok(Some(values))
    }

    fn position(&mut self) -> Result<[i32; 3], StructureError> {
        let (item, count) = self.list_header()?;
        if item != INT || count != 3 {
            return Err(StructureError::NotAStructure);
        }
        Ok([self.i32()?, self.i32()?, self.i32()?])
    }

    pub(super) fn palette(&mut self) -> Result<Vec<State>, StructureError> {
        let (item, count) = self.list_header()?;
        if count == 0 {
            return Ok(Vec::new());
        }
        if item != COMPOUND {
            return Err(StructureError::NotAStructure);
        }
        let mut palette = self.records(item, count)?;
        self.items(count, |reader, _| {
            let material = reader.material()?;
            palette.push(State {
                name: material.name,
                properties: material.properties,
                ..State::default()
            });
            Ok(())
        })?;
        Ok(palette)
    }

    fn material(&mut self) -> Result<Material, StructureError> {
        let mut material = Material::default();
        self.entries(|reader, kind, name| {
            match (kind, name.as_str()) {
                (STRING, "Name") => material.name = reader.string()?,
                (COMPOUND, "Properties") => reader.entries(|reader, kind, key| {
                    match kind {
                        STRING => {
                            reader.take_room::<(String, String)>()?;
                            let value = reader.string()?;
                            material.properties.insert(key, value);
                        }
                        _ => reader.pass(kind)?,
                    }
                    Ok(())
                })?,
                _ => reader.pass(kind)?,
            }
            Ok(())
        })?;
        Ok(material)
    }

    pub(super) fn stack(&mut self) -> Result<Option<(String, u32)>, StructureError> {
        self.take_room::<(String, u32)>()?;
        let mut id = None;
        let mut count = 1;
        self.entries(|reader, kind, name| {
            match (kind, name.as_str()) {
                (STRING, "id") => id = Some(reader.string()?),
                (INT, "count") => count = reader.i32()?,
                (BYTE, "Count") => count = i32::from(reader.u8()? as i8),
                _ => reader.pass(kind)?,
            }
            Ok(())
        })?;
        let count = u32::try_from(count).unwrap_or(0);
        Ok(id
            .map(|id| crate::assets::full_id(&id))
            .filter(|id| count > 0 && id != AIR)
            .map(|id| (id, count)))
    }

    pub(super) fn data(&mut self) -> Result<Box<Data>, StructureError> {
        self.take_room::<Data>()?;
        let mut tags = BlockTags::default();
        self.entries(|reader, kind, name| reader.block_tag(&mut tags, kind, &name))?;
        Ok(Box::new(tags.settled()))
    }

    fn block_tag(
        &mut self,
        tags: &mut BlockTags,
        kind: u8,
        name: &str,
    ) -> Result<(), StructureError> {
        match (kind, name) {
            (STRING, "id") => tags.id = Some(self.string()?),
            (COMPOUND, "Item") => tags.used_up = self.stack()?,
            (COMPOUND, slot) if GAUGE_SLOTS.contains(&slot) => {
                tags.gauges += 1;
                self.pass(kind)?;
            }
            (LIST, "Flaps") => tags.flaps = self.directions()?,
            (LIST, "Connections") => tags.beams = self.beams()?,
            (LIST, "TensionedConnections") => tags.taut = self.beams()?,
            (STRING, "Casing") => {
                tags.belt.casing = match self.string()?.as_str() {
                    "ANDESITE" => Casing::Andesite,
                    "BRASS" => Casing::Brass,
                    _ => Casing::None,
                }
            }
            (BYTE, "Covered") => tags.belt.covered = self.u8()? != 0,
            (STRING, "Dye") => {
                let dye = self.string()?.to_ascii_lowercase();
                if !dye.is_empty() && dye.chars().all(|c| c.is_ascii_lowercase() || c == '_') {
                    tags.belt.dye = Some(dye);
                }
            }
            (FLOAT, "PlacedYaw") => tags.placed_yaw = self.f32()?,
            (BYTE, "Goggles") => tags.goggles = self.u8()? != 0,
            (COMPOUND, "Target") => tags.target = self.target()?,
            (COMPOUND, "Material" | "MimickedState") => {
                let copied = self.material()?;
                tags.materials.insert(MATERIAL.to_owned(), copied);
            }
            (INT, "FaceRotation") => tags.turns[0] = turn_numbered(self.i32()?),
            (COMPOUND, "Bracket") => tags.bracket = Some(self.material()?),
            (COMPOUND, "CMGMimickedBracket") => self.copied_by_the_bracket(tags)?,
            (COMPOUND, "BogeyData") => tags.bogey = Some(self.bogey()?),
            (COMPOUND, "material_data") => self.copied_by_part(tags)?,
            _ => self.pass(kind)?,
        }
        Ok(())
    }

    fn copied_by_the_bracket(&mut self, tags: &mut BlockTags) -> Result<(), StructureError> {
        self.entries(|reader, kind, key| {
            match (kind, key.as_str()) {
                (COMPOUND, "MimickedState") => {
                    let copied = reader.material()?;
                    tags.materials.insert(BRACKET_MATERIAL.to_owned(), copied);
                }
                (INT, "FaceRotation") => tags.turns[1] = turn_numbered(reader.i32()?),
                _ => reader.pass(kind)?,
            }
            Ok(())
        })
    }

    fn copied_by_part(&mut self, tags: &mut BlockTags) -> Result<(), StructureError> {
        self.entries(|reader, kind, part| {
            if kind != COMPOUND {
                return reader.pass(kind);
            }
            reader.entries(|reader, kind, key| {
                match (kind, key.as_str()) {
                    (COMPOUND, "material") => {
                        reader.take_room::<(String, Material)>()?;
                        let copied = reader.material()?;
                        tags.materials.insert(part.clone(), copied);
                    }
                    (COMPOUND, "consumedItem") => {
                        if let Some((item, count)) = reader.stack()? {
                            *tags.held.entry(item).or_default() += count;
                        }
                    }
                    _ => reader.pass(kind)?,
                }
                Ok(())
            })
        })
    }

    fn beams(&mut self) -> Result<Vec<Beam>, StructureError> {
        let (item, count) = self.list_header()?;
        let mut beams = self.records(item, count.min(MAX_BEAMS))?;
        self.items(count, |reader, _| {
            if item != COMPOUND {
                return reader.pass(item);
            }
            let mut offset = [0; 3];
            let mut cost = 0;
            let mut facing = None;
            reader.entries(|reader, kind, name| {
                match (kind, name.as_str()) {
                    (INT, "X") => offset[0] = reader.i32()?,
                    (INT, "Y") => offset[1] = reader.i32()?,
                    (INT, "Z") => offset[2] = reader.i32()?,
                    (INT, "Cost") => cost = reader.i32()?,
                    (INT, "Facing") => facing = Some(Facing::numbered(reader.i32()?)),
                    _ => reader.pass(kind)?,
                }
                Ok(())
            })?;
            if beams.len() < MAX_BEAMS {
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
            Ok(())
        })?;
        Ok(beams)
    }

    fn directions(&mut self) -> Result<u8, StructureError> {
        let (item, count) = self.list_header()?;
        let mut bits = 0u8;
        self.items(count, |reader, _| {
            if item != INT {
                return reader.pass(item);
            }
            if let Ok(number @ 0..=5) = u8::try_from(reader.i32()?) {
                bits |= 1 << number;
            }
            Ok(())
        })?;
        Ok(bits)
    }

    fn target(&mut self) -> Result<Option<Target>, StructureError> {
        let mut target = Target::default();
        let mut relative = None;
        self.entries(|reader, kind, name| {
            match (kind, name.as_str()) {
                (INT_ARRAY | LIST, "relative_pos") => relative = reader.three_ints(kind)?,
                (INT_ARRAY | LIST, "connection") => target.connection = reader.three_ints(kind)?,
                (FLOAT, "chain_pos") => target.chain_pos = Some(reader.f32()?),
                _ => reader.pass(kind)?,
            }
            Ok(())
        })?;
        Ok(relative.map(|relative| Target { relative, ..target }))
    }

    fn three_ints(&mut self, kind: u8) -> Result<Option<[i32; 3]>, StructureError> {
        let count = if kind == INT_ARRAY {
            self.length()?
        } else {
            let (item, count) = self.list_header()?;
            if item != INT {
                self.items(count, |reader, _| reader.pass(item))?;
                return Ok(None);
            }
            count
        };
        if count != 3 {
            let size = count.checked_mul(4).ok_or(NbtError::BadLength)?;
            self.pass_bytes(size)?;
            return Ok(None);
        }
        Ok(Some([self.i32()?, self.i32()?, self.i32()?]))
    }

    fn bogey(&mut self) -> Result<Bogey, StructureError> {
        let mut bogey = Bogey::default();
        self.entries(|reader, kind, name| {
            match (kind, name.as_str()) {
                (STRING, "BogeyStyle") => bogey.style = Some(reader.string()?),
                (BYTE, "UpsideDown") => bogey.upside_down = reader.u8()? != 0,
                (BYTE, "IsForwards") => bogey.is_forwards = reader.u8()? != 0,
                (STRING, "AssemblyDirection") => {
                    bogey.assembly_direction = Some(reader.string()?);
                }
                _ => reader.pass(kind)?,
            }
            Ok(())
        })?;
        Ok(bogey)
    }

    fn blocks(&mut self, with_data: bool) -> Result<Vec<Block>, StructureError> {
        let (item, count) = self.list_header()?;
        if count == 0 {
            return Ok(Vec::new());
        }
        if item != COMPOUND {
            return Err(StructureError::NotAStructure);
        }
        let mut blocks = self.records(item, count)?;
        self.items(count, |reader, _| {
            let mut pos = None;
            let mut state = None;
            let mut data = None;
            reader.entries(|reader, kind, name| {
                match (kind, name.as_str()) {
                    (LIST, "pos") => pos = Some(reader.position()?),
                    (INT, "state") => state = Some(reader.i32()?),
                    (COMPOUND, "nbt") if with_data => data = Some(reader.data()?),
                    _ => reader.pass(kind)?,
                }
                Ok(())
            })?;
            let (Some([x, y, z]), Some(state)) = (pos, state) else {
                return Err(StructureError::BadBlock);
            };
            blocks.push(Block {
                at: [x, y, z, state],
                data,
            });
            Ok(())
        })?;
        Ok(blocks)
    }
}

fn turn_numbered(number: i32) -> u8 {
    number.rem_euclid(6) as u8
}

#[derive(Default)]
struct BlockTags {
    id: Option<String>,
    materials: BTreeMap<String, Material>,
    turns: [u8; 2],
    bracket: Option<Material>,
    used_up: Option<(String, u32)>,
    held: BTreeMap<String, u32>,
    gauges: u32,
    bogey: Option<Bogey>,
    belt: Belt,
    placed_yaw: f32,
    goggles: bool,
    target: Option<Target>,
    flaps: u8,
    beams: Vec<Beam>,
    taut: Vec<Beam>,
}

impl BlockTags {
    fn settled(mut self) -> Data {
        let is_block = |id: &str| self.id.as_deref() == Some(id);
        let belt = (is_block(BELT) && self.belt != Belt::default()).then_some(self.belt.clone());
        let frogport = is_block(FROGPORT).then(|| {
            Frogport::new(
                crate::frogports::facing(self.placed_yaw, self.target.as_ref()),
                self.goggles,
            )
        });
        let is_tunnel = crate::flaps::TUNNELS.iter().any(|tunnel| is_block(tunnel));
        let flaps = (is_tunnel && self.flaps != 0).then_some(self.flaps);
        let has_gauges = is_block(FACTORY_PANEL) && self.gauges > 0;
        for beam in &mut self.beams {
            beam.taut = self.taut.iter().any(|tight| tight.offset == beam.offset);
        }
        let strut = (!self.beams.is_empty()).then_some(Strut {
            sunk: false,
            beams: self.beams,
        });
        let Self {
            mut materials,
            mut turns,
            mut held,
            ..
        } = self;
        if let (true, Some((item, count))) = (materials.contains_key(MATERIAL), self.used_up) {
            *held.entry(item).or_default() += count;
        }
        if has_gauges {
            held.insert(FACTORY_GAUGE.to_owned(), self.gauges);
        }
        materials.retain(|_, material| material.name != NO_MATERIAL && material.name != AIR);
        let bracket = self.bracket.filter(|bracket| bracket.name != AIR);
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
        Data {
            materials,
            bogey: self.bogey,
            belt,
            frogport,
            flaps,
            strut,
            bracket,
            turns,
            held,
        }
    }
}
