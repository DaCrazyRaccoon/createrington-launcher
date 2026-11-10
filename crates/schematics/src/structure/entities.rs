use super::{
    Block, Data, NbtError, Reader, State, Template, COMPOUND, DOUBLE, FLOAT, INT, INT_ARRAY, LIST,
    MAX_SIDE, STRING,
};

const LONG: u8 = 4;
const MAX_KEPT_AHEAD: usize = 4096;
const REACH: f64 = MAX_SIDE as f64;

const STATIONARY: &str = "create:stationary_contraption";
const GANTRY: &str = "create:gantry_contraption";
const ORIENTED: &str = "create:contraption";
const PITCH: &str = "createbigcannons:pitch_contraption";

const NO_TURN: Turn = [0.0, 0.0, 0.0, 1.0];
const CENTRE: [f64; 3] = [0.5, 0.5, 0.5];

type Turn = [f64; 4];

/// An entity a structure keeps next to its blocks, as far as the schematicannon may ask items for it.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(crate) struct Entity {
    pub(crate) id: String,
    /// The stacks it shows or wears, each an item ID and a count: the item in an item frame, the armour and the hands of an armor stand.
    pub(crate) stacks: Vec<(String, u32)>,
}

#[derive(Default)]
pub(super) struct Found {
    pub(super) entity: Entity,
    pub(super) uuid: Option<[i32; 4]>,
    pos: Option<[f64; 3]>,
    carried: Option<Carried>,
    angle: f32,
    axis: Option<String>,
    yaw: f32,
    pitch: f32,
    initial: Option<String>,
}

struct Carried {
    palette: Vec<State>,
    blocks: Vec<Block>,
}

impl Found {
    pub(super) fn part(
        &mut self,
        around: [i32; 3],
        within: Option<([f64; 3], Turn)>,
    ) -> Option<Template> {
        let pos = self.pos?;
        let inside = pos
            .iter()
            .zip(around)
            .all(|(at, side)| (-REACH..=f64::from(side) + REACH).contains(at));
        if !inside {
            return None;
        }
        let (origin, turn) = self.turn(pos)?;
        let carried = self.carried.take()?;
        let states = carried.palette.len();
        let blocks: Vec<Block> = carried
            .blocks
            .into_iter()
            .filter(|block| usize::try_from(block.at[3]).is_ok_and(|state| state < states))
            .collect();
        let mut low = [i32::MAX; 3];
        let mut high = [i32::MIN; 3];
        for block in &blocks {
            for axis in 0..3 {
                low[axis] = low[axis].min(block.at[axis]);
                high[axis] = high[axis].max(block.at[axis]);
            }
        }
        if blocks.is_empty() {
            return None;
        }
        let mut size = [0; 3];
        for axis in 0..3 {
            let side = i64::from(high[axis]) - i64::from(low[axis]) + 1;
            size[axis] = i32::try_from(side).ok().filter(|side| *side <= MAX_SIDE)?;
        }
        let blocks = blocks
            .into_iter()
            .map(|block| Block {
                at: [
                    block.at[0] - low[0],
                    block.at[1] - low[1],
                    block.at[2] - low[2],
                    block.at[3],
                ],
                ..block
            })
            .collect();
        let corner = turned(
            turn,
            [
                f64::from(low[0]) - CENTRE[0],
                f64::from(low[1]) - CENTRE[1],
                f64::from(low[2]) - CENTRE[2],
            ],
        );
        let mut position = [
            origin[0] + CENTRE[0] + corner[0],
            origin[1] + CENTRE[1] + corner[1],
            origin[2] + CENTRE[2] + corner[2],
        ];
        let mut orientation = turn;
        if let Some((moved, outer)) = within {
            let placed = turned(outer, position);
            position = [
                moved[0] + placed[0],
                moved[1] + placed[1],
                moved[2] + placed[2],
            ];
            orientation = times(outer, turn);
        }
        Some(Template {
            size: Some(size),
            palette: Some(carried.palette),
            blocks: Some(blocks),
            position: Some(position),
            orientation: Some(orientation),
            ..Template::default()
        })
    }

    fn turn(&self, pos: [f64; 3]) -> Option<([f64; 3], Turn)> {
        let centred = [pos[0] - 0.5, pos[1], pos[2] - 0.5];
        let (initial_yaw, along_x) = match self.initial.as_deref() {
            Some(way) if way.eq_ignore_ascii_case("west") => (90.0, true),
            Some(way) if way.eq_ignore_ascii_case("north") => (180.0, false),
            Some(way) if way.eq_ignore_ascii_case("east") => (270.0, true),
            _ => (0.0, false),
        };
        match self.entity.id.as_str() {
            STATIONARY => {
                let axis = match self.axis.as_deref() {
                    Some(axis) if axis.eq_ignore_ascii_case("x") => [1.0, 0.0, 0.0],
                    Some(axis) if axis.eq_ignore_ascii_case("z") => [0.0, 0.0, 1.0],
                    _ => [0.0, 1.0, 0.0],
                };
                Some((pos, about(axis, self.angle)))
            }
            GANTRY => Some((pos, NO_TURN)),
            ORIENTED => Some((
                centred,
                times(
                    times(about_y(-self.yaw), about([0.0, 0.0, 1.0], self.pitch)),
                    about_y(initial_yaw),
                ),
            )),
            PITCH => {
                let pitch_axis = if along_x {
                    [0.0, 0.0, 1.0]
                } else {
                    [1.0, 0.0, 0.0]
                };
                Some((
                    centred,
                    times(
                        about_y(initial_yaw - self.yaw),
                        about(pitch_axis, self.pitch),
                    ),
                ))
            }
            _ => None,
        }
    }
}

fn about(axis: [f64; 3], degrees: f32) -> Turn {
    let half = f64::from(degrees).to_radians() / 2.0;
    let sine = half.sin();
    [axis[0] * sine, axis[1] * sine, axis[2] * sine, half.cos()]
}

fn about_y(degrees: f32) -> Turn {
    about([0.0, 1.0, 0.0], degrees)
}

fn times(outer: Turn, inner: Turn) -> Turn {
    let [ax, ay, az, aw] = outer;
    let [bx, by, bz, bw] = inner;
    [
        aw * bx + ax * bw + ay * bz - az * by,
        aw * by - ax * bz + ay * bw + az * bx,
        aw * bz + ax * by - ay * bx + az * bw,
        aw * bw - ax * bx - ay * by - az * bz,
    ]
}

pub(super) fn turned(turn: Turn, point: [f64; 3]) -> [f64; 3] {
    let [x, y, z, w] = turn;
    let cross = |a: [f64; 3], b: [f64; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let once = cross([x, y, z], point);
    let twice = cross([x, y, z], once);
    [
        point[0] + 2.0 * (w * once[0] + twice[0]),
        point[1] + 2.0 * (w * once[1] + twice[1]),
        point[2] + 2.0 * (w * once[2] + twice[2]),
    ]
}

fn unpacked(pos: i64) -> [i32; 3] {
    [
        (pos >> 38) as i32,
        ((pos << 52) >> 52) as i32,
        ((pos << 26) >> 38) as i32,
    ]
}

impl Reader<'_> {
    pub(super) fn entities(
        &mut self,
        with_data: bool,
        depth: usize,
    ) -> Result<Vec<Found>, NbtError> {
        let (item, count) = self.list_header()?;
        let mut found = Vec::with_capacity(count.min(MAX_KEPT_AHEAD));
        for _ in 0..count {
            if item != COMPOUND {
                self.skip(item, depth + 1)?;
                continue;
            }
            let mut entity = Found::default();
            while let Some((kind, name)) = self.entry()? {
                match (kind, name.as_str()) {
                    (LIST, "pos") => entity.pos = self.place(depth + 2)?,
                    (COMPOUND, "nbt") => self.entity_data(&mut entity, with_data, depth + 2)?,
                    _ => self.skip(kind, depth + 1)?,
                }
            }
            found.push(entity);
        }
        Ok(found)
    }

    fn entity_data(
        &mut self,
        found: &mut Found,
        with_data: bool,
        depth: usize,
    ) -> Result<(), NbtError> {
        while let Some((kind, name)) = self.entry()? {
            match (kind, name.as_str()) {
                (STRING, "id") => found.entity.id = crate::assets::full_id(&self.string()?),
                (INT_ARRAY, "UUID") => found.uuid = self.uuid()?,
                (FLOAT, "Angle") => found.angle = self.f32()?,
                (FLOAT, "Yaw") => found.yaw = self.f32()?,
                (FLOAT, "Pitch") => found.pitch = self.f32()?,
                (STRING, "Axis") => found.axis = Some(self.string()?),
                (STRING, "InitialOrientation") => found.initial = Some(self.string()?),
                (COMPOUND, "Item") => found.entity.stacks.extend(self.stack(depth + 1)?),
                (LIST, "ArmorItems" | "HandItems") => {
                    let (item, count) = self.list_header()?;
                    for _ in 0..count {
                        match item {
                            COMPOUND => found.entity.stacks.extend(self.stack(depth + 2)?),
                            _ => self.skip(item, depth + 2)?,
                        }
                    }
                }
                (COMPOUND, "Contraption") => {
                    while let Some((kind, name)) = self.entry()? {
                        match (kind, name.as_str()) {
                            (COMPOUND, "Blocks") => {
                                found.carried = self.carried(with_data, depth + 2)?;
                            }
                            _ => self.skip(kind, depth + 1)?,
                        }
                    }
                }
                _ => self.skip(kind, depth)?,
            }
        }
        Ok(())
    }

    fn carried(&mut self, with_data: bool, depth: usize) -> Result<Option<Carried>, NbtError> {
        let mut palette = None;
        let mut blocks = None;
        while let Some((kind, name)) = self.entry()? {
            match (kind, name.as_str()) {
                (LIST, "Palette") => palette = Some(self.palette()?),
                (LIST, "BlockList") => blocks = Some(self.carried_blocks(with_data, depth)?),
                _ => self.skip(kind, depth)?,
            }
        }
        Ok(palette
            .zip(blocks)
            .map(|(palette, blocks)| Carried { palette, blocks }))
    }

    fn carried_blocks(&mut self, with_data: bool, depth: usize) -> Result<Vec<Block>, NbtError> {
        let (item, count) = self.list_header()?;
        let mut blocks = Vec::with_capacity(count.min(MAX_KEPT_AHEAD));
        for _ in 0..count {
            if item != COMPOUND {
                self.skip(item, depth + 1)?;
                continue;
            }
            let mut pos = None;
            let mut state = None;
            let mut data = Data::default();
            let mut entity = false;
            while let Some((kind, name)) = self.entry()? {
                match (kind, name.as_str()) {
                    (LONG, "Pos") => {
                        let bytes = self.take(8)?;
                        let mut eight = [0u8; 8];
                        eight.copy_from_slice(bytes);
                        pos = Some(i64::from_be_bytes(eight));
                    }
                    (INT, "State") => state = Some(self.i32()?),
                    (COMPOUND, "Data") if with_data => {
                        entity = true;
                        data = self.data()?;
                    }
                    _ => self.skip(kind, depth + 1)?,
                }
            }
            if let (Some(pos), Some(state)) = (pos, state) {
                let [x, y, z] = unpacked(pos);
                blocks.push(Block {
                    at: [x, y, z, state],
                    data,
                    entity,
                });
            }
        }
        Ok(blocks)
    }

    fn place(&mut self, depth: usize) -> Result<Option<[f64; 3]>, NbtError> {
        let (item, count) = self.list_header()?;
        if item != DOUBLE || count != 3 {
            for _ in 0..count {
                self.skip(item, depth)?;
            }
            return Ok(None);
        }
        Ok(Some([self.f64()?, self.f64()?, self.f64()?]))
    }

    fn uuid(&mut self) -> Result<Option<[i32; 4]>, NbtError> {
        let count = self.length()?;
        if count != 4 {
            let size = count.checked_mul(4).ok_or(NbtError::BadLength)?;
            self.take(size)?;
            return Ok(None);
        }
        Ok(Some([self.i32()?, self.i32()?, self.i32()?, self.i32()?]))
    }
}
