use std::collections::BTreeMap;

use serde_json::Value;

use crate::{
    assets::{self, Flattened},
    facing::Facing,
};

pub(crate) const EPSILON: f32 = 1.0e-4;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Corner {
    pub(crate) at: [f32; 3],
    pub(crate) uv: [f32; 2],
}

#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Quad {
    pub(crate) corners: Vec<Corner>,
    pub(crate) texture: usize,
    pub(crate) facing: Facing,
}

#[derive(Debug, Default)]
pub(crate) struct Segment {
    pub(crate) quads: Vec<Quad>,
    pub(crate) textures: Vec<String>,
}

pub(crate) struct Turn {
    origin: [f32; 3],
    axis: usize,
    sin: f32,
    cos: f32,
    stretch: f32,
}

impl Turn {
    pub(crate) fn read(rotation: &Value) -> Option<Self> {
        let angle = rotation.get("angle")?.as_f64()? as f32;
        if angle == 0.0 {
            return None;
        }
        let axis = match rotation.get("axis")?.as_str()? {
            "x" => 0,
            "y" => 1,
            "z" => 2,
            _ => return None,
        };
        let numbers = rotation.get("origin")?.as_array()?;
        let mut origin = [0.0; 3];
        for (slot, number) in origin.iter_mut().zip(numbers) {
            *slot = number.as_f64()? as f32 / 16.0;
        }
        let (sin, cos) = angle.to_radians().sin_cos();
        let rescaled = rotation
            .get("rescale")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        Some(Self {
            origin,
            axis,
            sin,
            cos,
            stretch: if rescaled && cos != 0.0 {
                1.0 / cos
            } else {
                1.0
            },
        })
    }

    fn turned(&self, at: [f32; 3]) -> [f32; 3] {
        let a = (self.axis + 1) % 3;
        let b = (self.axis + 2) % 3;
        let from = [0, 1, 2].map(|axis| at[axis] - self.origin[axis]);
        let mut turned = from;
        turned[a] = (from[a] * self.cos - from[b] * self.sin) * self.stretch;
        turned[b] = (from[a] * self.sin + from[b] * self.cos) * self.stretch;
        [0, 1, 2].map(|axis| turned[axis] + self.origin[axis])
    }
}

pub(crate) struct Face {
    pub(crate) facing: Facing,
    pub(crate) from: [f32; 3],
    pub(crate) to: [f32; 3],
    pub(crate) uv: Option<[f32; 4]>,
    pub(crate) quarter_turns: usize,
}

impl Segment {
    pub(crate) fn add(&mut self, face: &Face, turn: Option<&Turn>, texture: String) {
        let [x0, y0, z0] = face.from;
        let [x1, y1, z1] = face.to;
        let (places, uv_of_box) = match face.facing {
            Facing::Down => (
                [[x0, y0, z1], [x0, y0, z0], [x1, y0, z0], [x1, y0, z1]],
                [x0, 16.0 - z1, x1, 16.0 - z0],
            ),
            Facing::Up => (
                [[x0, y1, z0], [x0, y1, z1], [x1, y1, z1], [x1, y1, z0]],
                [x0, z0, x1, z1],
            ),
            Facing::North => (
                [[x1, y1, z0], [x1, y0, z0], [x0, y0, z0], [x0, y1, z0]],
                [16.0 - x1, 16.0 - y1, 16.0 - x0, 16.0 - y0],
            ),
            Facing::South => (
                [[x0, y1, z1], [x0, y0, z1], [x1, y0, z1], [x1, y1, z1]],
                [x0, 16.0 - y1, x1, 16.0 - y0],
            ),
            Facing::West => (
                [[x0, y1, z0], [x0, y0, z0], [x0, y0, z1], [x0, y1, z1]],
                [z0, 16.0 - y1, z1, 16.0 - y0],
            ),
            Facing::East => (
                [[x1, y1, z1], [x1, y0, z1], [x1, y0, z0], [x1, y1, z0]],
                [16.0 - z1, 16.0 - y1, 16.0 - z0, 16.0 - y0],
            ),
        };
        let uv = face.uv.unwrap_or(uv_of_box);
        let texture = match self.textures.iter().position(|known| *known == texture) {
            Some(at) => at,
            None => {
                self.textures.push(texture);
                self.textures.len() - 1
            }
        };
        let corners = places
            .iter()
            .enumerate()
            .map(|(index, place)| {
                let shifted = (index + face.quarter_turns) % 4;
                let u = uv[if shifted == 0 || shifted == 1 { 0 } else { 2 }];
                let v = uv[if shifted == 0 || shifted == 3 { 1 } else { 3 }];
                let at = place.map(|value| value / 16.0);
                Corner {
                    at: turn.map_or(at, |turn| turn.turned(at)),
                    uv: [u / 16.0, v / 16.0],
                }
            })
            .collect();
        let corners: Vec<Corner> = corners;
        let places: Vec<[f32; 3]> = corners.iter().map(|corner| corner.at).collect();
        let facing = match turn {
            Some(_) => Facing::nearest(ring_normal(&places)),
            None => face.facing,
        };
        self.quads.push(Quad {
            corners,
            texture,
            facing,
        });
    }

    pub(crate) fn for_length(&self, length: f32) -> Vec<Quad> {
        let whole = (length + EPSILON).floor().max(0.0);
        let rest = length - whole;
        let mut quads = Vec::with_capacity(self.quads.len() * (whole as usize + 1));
        for index in 0..whole as usize {
            quads.extend(self.quads.iter().map(|quad| quad.moved_along(index as f32)));
        }
        if rest > EPSILON {
            quads.extend(
                self.quads
                    .iter()
                    .filter_map(|quad| quad.cut_after(rest))
                    .map(|quad| quad.moved_along(whole)),
            );
        }
        if quads.is_empty() {
            quads.extend(
                self.quads
                    .iter()
                    .filter_map(|quad| quad.cut_after(rest.max(EPSILON))),
            );
        }
        quads
    }

    pub(crate) fn for_length_from(&self, length: f32, start: f32) -> Vec<Quad> {
        if length <= EPSILON {
            return Vec::new();
        }
        let skipped = start - start.floor();
        if skipped <= EPSILON {
            return self.for_length(length);
        }
        self.for_length(length + skipped)
            .iter()
            .filter_map(|quad| quad.cut_before(skipped))
            .map(|quad| quad.moved_along(-skipped))
            .collect()
    }
}

impl Quad {
    fn moved_along(&self, by: f32) -> Self {
        Self {
            corners: self
                .corners
                .iter()
                .map(|corner| Corner {
                    at: [corner.at[0], corner.at[1], corner.at[2] + by],
                    uv: corner.uv,
                })
                .collect(),
            texture: self.texture,
            facing: self.facing,
        }
    }

    fn reach(&self) -> (f32, f32) {
        self.corners.iter().fold(
            (f32::INFINITY, f32::NEG_INFINITY),
            |(nearest, farthest), corner| (nearest.min(corner.at[2]), farthest.max(corner.at[2])),
        )
    }

    fn cut_after(&self, end: f32) -> Option<Self> {
        let (nearest, farthest) = self.reach();
        if end >= farthest - EPSILON {
            return Some(self.clone());
        }
        if end <= nearest + EPSILON {
            return Some(self.moved_along(end - farthest));
        }
        self.kept(end, |along| along <= end + EPSILON)
    }

    fn cut_before(&self, start: f32) -> Option<Self> {
        let (nearest, farthest) = self.reach();
        if start <= nearest + EPSILON {
            return Some(self.clone());
        }
        if start >= farthest - EPSILON {
            return None;
        }
        self.kept(start, |along| along >= start - EPSILON)
    }

    fn kept(&self, edge: f32, is_kept: impl Fn(f32) -> bool) -> Option<Self> {
        let mut corners = Vec::with_capacity(self.corners.len() + 1);
        for (index, current) in self.corners.iter().enumerate() {
            let next = &self.corners[(index + 1) % self.corners.len()];
            let crossing = || {
                let step = next.at[2] - current.at[2];
                let along = if step.abs() < EPSILON {
                    0.0
                } else {
                    (edge - current.at[2]) / step
                };
                between(current, next, along)
            };
            match (is_kept(current.at[2]), is_kept(next.at[2])) {
                (true, true) => corners.push(*next),
                (true, false) => corners.push(crossing()),
                (false, true) => {
                    corners.push(crossing());
                    corners.push(*next);
                }
                (false, false) => {}
            }
        }
        (corners.len() >= 3).then_some(Self {
            corners,
            texture: self.texture,
            facing: self.facing,
        })
    }
}

fn between(from: &Corner, to: &Corner, along: f32) -> Corner {
    Corner {
        at: [0, 1, 2].map(|axis| from.at[axis] + (to.at[axis] - from.at[axis]) * along),
        uv: [0, 1].map(|axis| from.uv[axis] + along * (to.uv[axis] - from.uv[axis])),
    }
}

pub(crate) struct Lay {
    start: [f32; 3],
    yaw: (f32, f32),
    pitch: (f32, f32),
}

impl Lay {
    pub(crate) fn along(start: [f64; 3], direction: [f64; 3]) -> Self {
        let [x, y, z] = direction;
        let flat = (x * x + z * z).sqrt();
        let yaw = if flat == 0.0 { 0.0 } else { x.atan2(z) as f32 };
        let pitch = y.atan2(flat) as f32;
        Self {
            start: start.map(|value| value as f32),
            yaw: yaw.sin_cos(),
            pitch: (-pitch).sin_cos(),
        }
    }

    pub(crate) fn placed(&self, at: [f32; 3]) -> [f32; 3] {
        let [x, y, z] = at.map(|value| value - 0.5);
        let (sin, cos) = self.pitch;
        let (y, z) = (y * cos - z * sin, y * sin + z * cos);
        let (sin, cos) = self.yaw;
        let (x, z) = (x * cos + z * sin, z * cos - x * sin);
        [x + self.start[0], y + self.start[1], z + self.start[2]]
    }
}

pub(crate) struct Cut {
    pub(crate) polygon: Vec<Corner>,
    pub(crate) edges: Vec<[[f32; 3]; 2]>,
    pub(crate) clipped: bool,
}

pub(crate) fn cut(corners: &[Corner], point: [f32; 3], normal: [f32; 3]) -> Cut {
    let mut found = Cut {
        polygon: Vec::with_capacity(corners.len() + 1),
        edges: Vec::new(),
        clipped: false,
    };
    let Some(mut previous) = corners.last().copied() else {
        return found;
    };
    let height = |corner: &Corner| dot(minus(corner.at, point), normal);
    let mut previous_height = height(&previous);
    let mut previous_kept = previous_height >= -EPSILON;
    let mut open: Option<Corner> = None;
    for current in corners {
        let current_height = height(current);
        let kept = current_height >= -EPSILON;
        let mut on_plane = Vec::with_capacity(3);
        if previous_height.abs() <= EPSILON {
            on_plane.push(previous);
        }
        if kept != previous_kept {
            let crossing = between(
                &previous,
                current,
                previous_height / (previous_height - current_height),
            );
            found.polygon.push(crossing);
            on_plane.push(crossing);
            found.clipped = true;
        }
        if kept {
            found.polygon.push(*current);
        } else {
            found.clipped = true;
        }
        if current_height.abs() <= EPSILON {
            on_plane.push(*current);
        }
        for corner in on_plane {
            match open {
                None => open = Some(corner),
                Some(start) if !is_same_place(start.at, corner.at) => {
                    found.edges.push([start.at, corner.at]);
                    open = None;
                }
                Some(_) => {}
            }
        }
        previous = *current;
        previous_height = current_height;
        previous_kept = kept;
    }
    found
}

pub(crate) fn fan(polygon: &[Corner], out: &mut Vec<f32>) {
    let mut ring: Vec<Corner> = Vec::with_capacity(polygon.len());
    for corner in polygon {
        if ring
            .last()
            .is_none_or(|last| !is_same_place(last.at, corner.at))
        {
            ring.push(*corner);
        }
    }
    if ring.len() >= 2 && is_same_place(ring[0].at, ring[ring.len() - 1].at) {
        ring.pop();
    }
    for index in 1..ring.len().saturating_sub(1) {
        for corner in [ring[0], ring[index], ring[index + 1]] {
            out.extend(corner.at);
            out.extend(corner.uv);
        }
    }
}

pub(crate) fn ring_normal(ring: &[[f32; 3]]) -> [f32; 3] {
    let mut normal = [0.0f32; 3];
    for (index, current) in ring.iter().enumerate() {
        let next = ring[(index + 1) % ring.len()];
        normal[0] += (current[1] - next[1]) * (current[2] + next[2]);
        normal[1] += (current[2] - next[2]) * (current[0] + next[0]);
        normal[2] += (current[0] - next[0]) * (current[1] + next[1]);
    }
    unit(normal)
}

pub(crate) fn is_same_place(one: [f32; 3], other: [f32; 3]) -> bool {
    is_within(one, other, EPSILON)
}

pub(crate) fn is_within(one: [f32; 3], other: [f32; 3], reach: f32) -> bool {
    let apart = minus(one, other);
    dot(apart, apart) <= reach * reach
}

pub(crate) fn minus(one: [f32; 3], other: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|axis| one[axis] - other[axis])
}

pub(crate) fn dot(one: [f32; 3], other: [f32; 3]) -> f32 {
    one[0] * other[0] + one[1] * other[1] + one[2] * other[2]
}

pub(crate) fn cross(one: [f32; 3], other: [f32; 3]) -> [f32; 3] {
    [
        one[1] * other[2] - one[2] * other[1],
        one[2] * other[0] - one[0] * other[2],
        one[0] * other[1] - one[1] * other[0],
    ]
}

pub(crate) fn unit(vector: [f32; 3]) -> [f32; 3] {
    let length = dot(vector, vector).sqrt();
    vector.map(|part| part / length)
}

/// The faces of the boxes a model draws, its parents' when it has none of its own, each with its texture followed to an ID. With `every_face` also the faces the game culls against a neighbour, else only those it always draws, as a model the game adds as a part shows them. `None` when the model is not among `models` or draws no such face.
pub(crate) fn boxes_of(
    model: &str,
    models: &BTreeMap<String, Value>,
    every_face: bool,
) -> Option<Segment> {
    let Flattened { textures, elements } = assets::flattened(model, models)?;
    let mut segment = Segment::default();
    for element in elements? {
        let corner = |key: &str| -> Option<[f32; 3]> {
            let numbers = element.get(key)?.as_array()?;
            let mut corner = [0.0; 3];
            for (slot, number) in corner.iter_mut().zip(numbers) {
                *slot = number.as_f64()? as f32;
            }
            (numbers.len() == 3).then_some(corner)
        };
        let (Some(from), Some(to)) = (corner("from"), corner("to")) else {
            continue;
        };
        let Some(faces) = element.get("faces").and_then(Value::as_object) else {
            continue;
        };
        let turn = element.get("rotation").and_then(Turn::read);
        for facing in Facing::ALL {
            let Some(face) = faces.get(facing.name()) else {
                continue;
            };
            if !every_face && face.get("cullface").is_some() {
                continue;
            }
            let texture = face
                .get("texture")
                .and_then(Value::as_str)
                .and_then(|reference| assets::follow(reference, &textures));
            let Some(texture) = texture else {
                continue;
            };
            let uv = face
                .get("uv")
                .and_then(Value::as_array)
                .filter(|uv| uv.len() == 4)
                .and_then(|uv| {
                    let mut read = [0.0; 4];
                    for (slot, number) in read.iter_mut().zip(uv) {
                        *slot = number.as_f64()? as f32;
                    }
                    Some(read)
                });
            let quarter_turns = face.get("rotation").and_then(Value::as_i64).unwrap_or(0) / 90;
            let face = Face {
                facing,
                from,
                to,
                uv,
                quarter_turns: quarter_turns.rem_euclid(4) as usize,
            };
            segment.add(&face, turn.as_ref(), texture);
        }
    }
    (!segment.quads.is_empty()).then_some(segment)
}
