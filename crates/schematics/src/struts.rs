use std::collections::BTreeMap;

use serde_json::Value;

use crate::{
    facing::Facing,
    girders::{self, Kind},
    ids::MORE_GIRDER,
    mesh::{self, Corner, Lay},
    obj,
};

mod caps;

use caps::Caps;

const BITS_N_BOBS: &str = "bits_n_bobs";
const CREATE_GIRDER_TEXTURE: &str = "create:block/girder";
const STRUT: &str = "_strut";
const SURFACE: f64 = 0.376;
const CUT: f64 = 0.626;
const SUNK_BY: f64 = 1.0 / 16.0;
const SHORTEST_SPAN: f64 = 1.0e-4;
const CABLE_SAG: f64 = 0.05;
const CABLE_STEP: f64 = 0.5;
const CABLE_PIECES: f64 = 64.0;
const SHORTEST_PIECE: f64 = 9.999_999e-9;
const LONGEST_SPAN: u64 = 30;
const NUMBERS_OF_A_QUAD: usize = 30;

/// What a strut's block data says of the beams it holds and, once the blocks around it are known, how each is drawn.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
pub(crate) struct Strut {
    /// Whether its bracket and the start of its beams sit a sixteenth of a block deeper in the block it hangs on, as More Girder draws a strut on the long side of a lying girder. The mod's `GirderStrutAnchorOffset` takes the axis a strut must not face from the girder: for a plain girder the way it lies, for a girder around a shaft the `axis` of the block, which is the way the shaft runs, across the girder. So on such a girder the strut on top, below or on an end sits deeper, and the one on a long side does not.
    pub(crate) sunk: bool,
    pub(crate) beams: Vec<Beam>,
}

/// A beam from a strut to the strut at its other end. Each of the two draws its own half.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Beam {
    /// Where the other strut is, in blocks from this one.
    pub(crate) offset: [i32; 3],
    /// The strut items More Girder says the whole beam takes, nothing when the data names none.
    pub(crate) cost: u32,
    /// How the other strut sits, or `None` for a beam that is not drawn: one toward a place farther than either mod ties two struts, one of More Girder with no strut of the mod at its other end, one of Bits 'n Bobs whose data does not say how the other end faces.
    pub(crate) peer: Option<Peer>,
    /// Whether a cable is pulled tight, so it does not sag.
    pub(crate) taut: bool,
}

/// The strut at the other end of a beam: the way it faces, and whether it sits deeper as `Strut::sunk` says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct Peer {
    pub(crate) facing: Facing,
    pub(crate) sunk: bool,
}

/// A block of a structure as its reader knows it: its name and its properties.
pub(crate) type Placed<'a> = (&'a str, &'a BTreeMap<String, String>);

/// The models and textures a strut's beams are drawn from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Look {
    /// The model repeated every block along a beam.
    pub(crate) segment: String,
    /// The texture the cut ends of a beam are closed with.
    pub(crate) cap: String,
    cable: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Maker {
    MoreGirder,
    BitsNBobs,
}

fn maker_of(name: &str) -> Option<Maker> {
    match name.split_once(':')? {
        (MORE_GIRDER, path) if path.ends_with(STRUT) => Some(Maker::MoreGirder),
        (BITS_N_BOBS, "girder_strut" | "weathered_girder_strut" | "cable_girder_strut") => {
            Some(Maker::BitsNBobs)
        }
        _ => None,
    }
}

/// Whether a block is a strut that draws beams: one of Create: More Girder or of Bits 'n Bobs.
pub(crate) fn is_strut(name: &str) -> bool {
    maker_of(name).is_some()
}

/// Whether a block decides how a strut next to it or tied to it is drawn: a strut, or a girder a strut can hang on.
pub(crate) fn shapes_a_strut(name: &str) -> bool {
    is_strut(name) || girders::kind_of(name).is_some()
}

fn axis_the_mod_takes_for_the_girder(
    name: &str,
    properties: &BTreeMap<String, String>,
) -> Option<usize> {
    let property = |key: &str| properties.get(key).map(String::as_str);
    match girders::kind_of(name)? {
        Kind::Truss | Kind::Beam => {
            match (property("x") == Some("true"), property("z") == Some("true")) {
                (true, false) => Some(0),
                (false, true) => Some(2),
                _ => None,
            }
        }
        Kind::Encased { .. } => match property("axis") {
            Some("x") => Some(0),
            Some("z") => Some(2),
            _ => None,
        },
    }
}

/// What a strut's beams are drawn from, or `None` when the block is not a strut. More Girder keeps a segment model per block and closes the ends with its girder's texture; Bits 'n Bobs has three kinds.
pub(crate) fn look_of(name: &str) -> Option<Look> {
    let (namespace, path) = name.split_once(':')?;
    let look = |segment: String, cap: String, cable: bool| Look {
        segment,
        cap,
        cable,
    };
    match maker_of(name)? {
        Maker::MoreGirder => {
            let cap = match path {
                "create_metal_girder_strut" => CREATE_GIRDER_TEXTURE.to_owned(),
                _ => {
                    let girder = path.strip_suffix(STRUT).unwrap_or(path);
                    let girder = girder.strip_prefix("waxed_").unwrap_or(girder);
                    format!("{namespace}:block/{girder}")
                }
            };
            Some(look(format!("{namespace}:block/{path}/strut"), cap, false))
        }
        Maker::BitsNBobs => {
            let (model, cap) = match path {
                "weathered_girder_strut" => ("weathered_girder", "weathered_iron_block"),
                "cable_girder_strut" => ("cable", "industrial_iron_block"),
                _ => ("girder", "industrial_iron_block"),
            };
            Some(look(
                format!("{namespace}:block/girder_strut/{model}"),
                format!("{namespace}:block/{cap}"),
                path == "cable_girder_strut",
            ))
        }
    }
}

/// A strut's data with what the blocks around it add, or `None` when the block is not a strut. A beam toward a place more than 30 blocks away is one neither mod ties, so it is not drawn. More Girder reads from the blocks themselves how the other end of a beam faces and which ends sit deeper, and draws no beam toward a place without a strut of the mod; a strut of Bits 'n Bobs keeps the facing its data names. `block_at` answers the name and properties of the block at a place of the same structure.
pub(crate) fn settled<'a>(
    mut strut: Strut,
    name: &str,
    properties: &BTreeMap<String, String>,
    at: [i32; 3],
    block_at: &dyn Fn([i32; 3]) -> Option<Placed<'a>>,
) -> Option<Strut> {
    let maker = maker_of(name)?;
    strut.beams.sort_by_key(|beam| beam.offset);
    strut.beams.dedup_by_key(|beam| beam.offset);
    for beam in &mut strut.beams {
        beam.peer = beam.peer.filter(|_| can_reach(beam.offset));
    }
    if maker == Maker::BitsNBobs {
        return Some(strut);
    }
    let facing_of = |properties: &BTreeMap<String, String>| {
        properties
            .get("facing")
            .and_then(|facing| Facing::named(facing))
    };
    let sinks = |at: [i32; 3], facing: Facing| {
        stepped(at, facing.normal().map(|step| -step))
            .and_then(block_at)
            .and_then(|(name, properties)| axis_the_mod_takes_for_the_girder(name, properties))
            .is_some_and(|axis| axis != facing.axis())
    };
    strut.sunk = facing_of(properties).is_some_and(|facing| sinks(at, facing));
    for beam in &mut strut.beams {
        beam.taut = false;
        let other = stepped(at, beam.offset).filter(|_| can_reach(beam.offset));
        beam.peer = other.and_then(|other| {
            let (name, properties) = block_at(other)?;
            let facing = facing_of(properties).filter(|_| maker_of(name) == Some(maker))?;
            Some(Peer {
                facing,
                sunk: sinks(other, facing),
            })
        });
    }
    Some(strut)
}

fn can_reach(offset: [i32; 3]) -> bool {
    let apart: u64 = offset
        .iter()
        .map(|part| u64::from(part.unsigned_abs()).pow(2))
        .sum();
    apart <= LONGEST_SPAN * LONGEST_SPAN
}

fn stepped(at: [i32; 3], by: [i32; 3]) -> Option<[i32; 3]> {
    Some([
        at[0].checked_add(by[0])?,
        at[1].checked_add(by[1])?,
        at[2].checked_add(by[2])?,
    ])
}

/// How far a strut's bracket is drawn from its place, in blocks: a sixteenth into the block it hangs on when it sits deeper, else not at all. A copycat strut keeps its bracket in place, only its beams start deeper.
pub(crate) fn shift_of(
    name: &str,
    properties: &BTreeMap<String, String>,
    strut: &Strut,
) -> Option<[f32; 3]> {
    let facing = properties
        .get("facing")
        .and_then(|facing| Facing::named(facing))
        .filter(|_| strut.sunk && !crate::mimic::is_copycat(name))?;
    Some(facing.normal().map(|step| -(step as f32) * SUNK_BY as f32))
}

/// The strut items the schematicannon asks a More Girder strut for. The cost of a beam is split between its two ends, the larger half to the end it leaves toward the east, else upward, else toward the south, and a strut whose beams cost nothing takes one item.
pub(crate) fn items(strut: &Strut) -> u32 {
    let share = strut.beams.iter().fold(0u32, |share, beam| {
        let [x, y, z] = beam.offset;
        let first = match (x, y) {
            (0, 0) => z > 0,
            (0, _) => y > 0,
            _ => x > 0,
        };
        share.saturating_add(if first {
            beam.cost.div_ceil(2)
        } else {
            beam.cost / 2
        })
    });
    share.max(1)
}

/// The triangles of every beam a strut draws, by texture, in the block's own space with the block filling 0 to 1. A beam starts on the strut's surface, runs toward the surface of the strut at its other end and stops halfway, the segment model repeated every block and the last one cut to what is left; whatever reaches behind the face the strut hangs on is cut off there and the cut closed with the cap texture. A cable of Bits 'n Bobs sags by a twentieth of its span unless it is pulled tight. With `paint`, the faces of the block a copycat strut copies, each face of a segment takes the texture of the side it looks toward in the segment's own space and the cut is closed with the bottom one. `room` is how many numbers the meshes of a view may still take: every quad laid along a beam takes its thirty out of it, whether or not the cut leaves it, and once it is spent no further beam is drawn. Nothing when the block is not a strut or its segment model is not among `models`.
pub(crate) fn mesh(
    name: &str,
    properties: &BTreeMap<String, String>,
    strut: &Strut,
    models: &BTreeMap<String, Value>,
    paint: Option<&[String; 6]>,
    room: &mut usize,
) -> Vec<obj::Group> {
    let (Some(look), Some(facing)) = (
        look_of(name),
        properties
            .get("facing")
            .and_then(|facing| Facing::named(facing)),
    ) else {
        return Vec::new();
    };
    let Some(segment) = mesh::boxes_of(&look.segment, models, false) else {
        return Vec::new();
    };
    let more_girder = maker_of(name) == Some(Maker::MoreGirder);
    let mut textures: Vec<&String> = match paint {
        Some(faces) => {
            let mut textures: Vec<&String> = Vec::new();
            for face in faces {
                if !textures.contains(&face) {
                    textures.push(face);
                }
            }
            textures
        }
        None => segment.textures.iter().collect(),
    };
    let cap_texture = paint.map_or(&look.cap, |faces| &faces[Facing::Down as usize]);
    let cap = match textures.iter().position(|texture| *texture == cap_texture) {
        Some(cap) => cap,
        None => {
            textures.push(cap_texture);
            textures.len() - 1
        }
    };
    let slots: Vec<usize> = match paint {
        Some(faces) => faces
            .iter()
            .map(|face| {
                textures
                    .iter()
                    .position(|texture| *texture == face)
                    .unwrap_or(cap)
            })
            .collect(),
        None => Vec::new(),
    };
    let mut groups: Vec<obj::Group> = textures
        .iter()
        .map(|texture| obj::Group {
            texture: (*texture).clone(),
            corners: Vec::new(),
        })
        .collect();
    let normal = facing.normal().map(f64::from);
    let depth = |sunk: bool| if sunk { SUNK_BY } else { 0.0 };
    let behind = |normal: [f64; 3], by: f64| [0, 1, 2].map(|axis| 0.5 - normal[axis] * by);
    let surface = behind(normal, SURFACE + depth(strut.sunk));
    let plane = Plane {
        point: behind(normal, CUT + depth(strut.sunk)).map(|value| value as f32),
        normal: normal.map(|value| value as f32),
    };
    for beam in &strut.beams {
        let Some(peer) = beam.peer else {
            continue;
        };
        if *room == 0 {
            break;
        }
        let toward = behind(
            peer.facing.normal().map(f64::from),
            SURFACE + depth(peer.sunk),
        );
        let end = [0, 1, 2].map(|axis| f64::from(beam.offset[axis]) + toward[axis]);
        let span = [0, 1, 2].map(|axis| end[axis] - surface[axis]);
        let length = span.iter().map(|part| part * part).sum::<f64>().sqrt();
        if length * length < SHORTEST_SPAN {
            continue;
        }
        let half = length / 2.0;
        let mut caps = Caps::default();
        let mut draw = |lay: &Lay, quads: Vec<mesh::Quad>| {
            *room = room.saturating_sub(quads.len() * NUMBERS_OF_A_QUAD);
            for quad in quads {
                let moved: Vec<Corner> = quad
                    .corners
                    .iter()
                    .map(|corner| Corner {
                        at: lay.placed(corner.at),
                        uv: corner.uv,
                    })
                    .collect();
                let cut = mesh::cut(&moved, plane.point, plane.normal);
                let slot = slots
                    .get(quad.facing as usize)
                    .copied()
                    .unwrap_or(quad.texture);
                mesh::fan(&cut.polygon, &mut groups[slot].corners);
                if cut.clipped {
                    caps.add(&cut.edges);
                }
            }
        };
        if look.cable {
            let sag = if beam.taut { 0.0 } else { CABLE_SAG * length };
            let mut along = 0.0f64;
            for [from, to] in cable_pieces(surface, span, length, half, sag) {
                let piece = [0, 1, 2].map(|axis| to[axis] - from[axis]);
                let reach = piece.iter().map(|part| part * part).sum::<f64>().sqrt() as f32;
                if reach <= mesh::EPSILON {
                    continue;
                }
                let direction = piece.map(|part| part / f64::from(reach));
                let origin = [0, 1, 2].map(|axis| from[axis] + direction[axis] * 0.5);
                let offset = (along - along.floor()) as f32;
                draw(
                    &Lay::along(origin, direction),
                    segment.for_length_from(reach, offset),
                );
                along += f64::from(reach);
            }
        } else {
            let drawn = if more_girder {
                half + 0.5
            } else {
                (half + 0.5).min(length)
            };
            let direction = span.map(|part| part / length);
            draw(
                &Lay::along(surface, direction),
                segment.for_length(drawn as f32),
            );
        }
        caps.close(plane.normal, &mut groups[cap].corners);
    }
    groups.retain(|group| !group.corners.is_empty());
    groups
}

struct Plane {
    point: [f32; 3],
    normal: [f32; 3],
}

fn cable_pieces(
    start: [f64; 3],
    span: [f64; 3],
    length: f64,
    drawn: f64,
    sag: f64,
) -> Vec<[[f64; 3]; 2]> {
    let last = (drawn.clamp(0.0, length) / length).min(1.0);
    let step = last.min(CABLE_STEP.max(length / CABLE_PIECES) / length);
    let point = |along: f64| {
        let mut point = [0, 1, 2].map(|axis| start[axis] + span[axis] * along);
        point[1] -= sag * 4.0 * along * (1.0 - along);
        point
    };
    let mut points = Vec::new();
    let mut along = 0.0;
    while along < last && step > 0.0 {
        points.push(point(along));
        along += step;
    }
    points.push(point(last));
    points
        .windows(2)
        .filter(|pair| {
            (0..3)
                .map(|axis| (pair[1][axis] - pair[0][axis]).powi(2))
                .sum::<f64>()
                > SHORTEST_PIECE
        })
        .map(|pair| [pair[0], pair[1]])
        .collect()
}

#[cfg(test)]
mod tests;
