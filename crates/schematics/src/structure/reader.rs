use std::{
    collections::BTreeMap,
    ops::{Deref, DerefMut},
};

use launcher_nbt::{BYTE, COMPOUND, DOUBLE, FLOAT, INT, INT_ARRAY, LIST, STRING};

use super::{
    Belt, Block, Bogey, Casing, Data, Frogport, Material, State, StructureError, Target, Template,
    AIR, BRACKET_MATERIAL, MATERIAL, MAX_BLOCKS,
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

pub(super) struct Reader<'a>(pub(super) launcher_nbt::Reader<'a>);

impl<'a> Deref for Reader<'a> {
    type Target = launcher_nbt::Reader<'a>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Reader<'_> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl Reader<'_> {
    pub(super) fn template(
        &mut self,
        keep_blocks: bool,
        nested: bool,
    ) -> Result<Template, StructureError> {
        let depth = if nested { 3 } else { 1 };
        let mut template = Template::default();
        while let Some((kind, name)) = self.entry()? {
            match (kind, name.as_str()) {
                (LIST, "size") => template.size = Some(self.position()?),
                (LIST, "palette") => template.palette = Some(self.palette()?),
                (LIST, "palettes") => {
                    let (item, count) = self.list_header()?;
                    if item != LIST && count > 0 {
                        return Err(StructureError::NotAStructure);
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
    ) -> Result<Option<[f64; N]>, StructureError> {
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

    fn material(&mut self, depth: usize) -> Result<Material, StructureError> {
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

    pub(super) fn stack(&mut self, depth: usize) -> Result<Option<(String, u32)>, StructureError> {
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

    pub(super) fn data(&mut self) -> Result<Data, StructureError> {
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

    fn beams(&mut self, depth: usize) -> Result<Vec<Beam>, StructureError> {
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

    fn directions(&mut self, depth: usize) -> Result<u8, StructureError> {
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

    fn target(&mut self) -> Result<Option<Target>, StructureError> {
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

    fn three_ints(&mut self, kind: u8, depth: usize) -> Result<Option<[i32; 3]>, StructureError> {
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

    fn bogey(&mut self) -> Result<Bogey, StructureError> {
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

    fn blocks(&mut self, with_data: bool) -> Result<Vec<Block>, StructureError> {
        let (item, count) = self.list_header()?;
        if count == 0 {
            return Ok(Vec::new());
        }
        if item != COMPOUND {
            return Err(StructureError::NotAStructure);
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
                return Err(StructureError::BadBlock);
            };
            blocks.push(Block {
                at: [x, y, z, state],
                data,
                entity,
            });
        }
        Ok(blocks)
    }
}
