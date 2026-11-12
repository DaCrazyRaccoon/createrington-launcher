use std::collections::BTreeMap;

use serde_json::Value;

use crate::{
    assets::{self, Flattened},
    obj,
    structure::Material,
    struts::{self, mesh, Facing},
};

const MORE_GIRDER: &str = "createmoregirder";
const COPYCAT: &str = "copycat_";
const KEPT_TEXTURE: &str = "bearing_hole_fixed";
const TURNS: [[Facing; 6]; 6] = {
    use Facing::{Down, East, North, South, Up, West};
    [
        [Down, Up, North, South, West, East],
        [Up, Down, North, South, East, West],
        [North, South, Up, Down, West, East],
        [South, North, Down, Up, West, East],
        [East, West, North, South, Down, Up],
        [West, East, North, South, Up, Down],
    ]
};

/// The texture a More Girder copycat paints each of its sides with, in the order the game numbers the sides.
pub(crate) type Faces = [String; 6];

/// A box model a copycat is painted on, and the quarter turns its blockstate draws it with.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Piece {
    pub(crate) model: String,
    pub(crate) x: f32,
    pub(crate) y: f32,
    /// Whether the faces the game culls against a neighbour are drawn too, as for a block's own model; a part the game adds draws only the others.
    pub(crate) every_face: bool,
}

/// Whether a block is one of More Girder's copycats, which paint their own model with the faces of the block they copy.
pub(crate) fn is_copycat(name: &str) -> bool {
    name.split_once(':')
        .is_some_and(|(namespace, path)| namespace == MORE_GIRDER && path.starts_with(COPYCAT))
}

/// The texture of each side of a copied block as More Girder's `MimicFaceSampler` picks it: of the faces the block's model shows on that side, the first without a tint, else the first that looks that way without being culled, else the particle texture. `turn` is the copycat's face rotation, which of six ways the sides of the copied block are dealt to its own. Only the first layer of a side is taken, and a layer keeps no inset of its own. `None` when the block has no blockstate or model among those given.
pub(crate) fn faces_of(
    copied: &Material,
    turn: u8,
    blockstates: &BTreeMap<String, Value>,
    models: &BTreeMap<String, Value>,
) -> Option<Faces> {
    struct Shown {
        culled_toward: Option<Facing>,
        facing: Facing,
        texture: String,
    }
    let state = blockstates.get(&copied.name)?;
    let mut shown = Vec::new();
    let mut particle = None;
    for variant in assets::variants_for(state, &copied.properties) {
        let Some(Flattened { textures, elements }) = assets::flattened(&variant.model, models)
        else {
            continue;
        };
        if particle.is_none() {
            particle = textures
                .get("particle")
                .and_then(|reference| assets::follow(reference, &textures));
        }
        for element in elements.unwrap_or_default() {
            let Some(faces) = element.get("faces").and_then(Value::as_object) else {
                continue;
            };
            for facing in Facing::ALL {
                let Some(face) = faces.get(facing.name()) else {
                    continue;
                };
                let tinted = face
                    .get("tintindex")
                    .and_then(Value::as_i64)
                    .is_some_and(|tint| tint != -1);
                let texture = face
                    .get("texture")
                    .and_then(Value::as_str)
                    .and_then(|reference| assets::follow(reference, &textures));
                let Some(texture) = texture.filter(|_| !tinted) else {
                    continue;
                };
                shown.push(Shown {
                    culled_toward: face
                        .get("cullface")
                        .and_then(Value::as_str)
                        .and_then(Facing::named)
                        .map(|side| side.turned(variant.x, variant.y)),
                    facing: facing.turned(variant.x, variant.y),
                    texture,
                });
            }
        }
    }
    let texture_of = |side: Facing| {
        shown
            .iter()
            .find(|face| face.culled_toward == Some(side))
            .or_else(|| {
                shown
                    .iter()
                    .find(|face| face.culled_toward.is_none() && face.facing == side)
            })
            .map(|face| face.texture.clone())
            .or_else(|| particle.clone())
    };
    let dealt = TURNS[usize::from(turn) % TURNS.len()];
    let mut faces = Vec::with_capacity(6);
    for side in dealt {
        faces.push(texture_of(side)?);
    }
    faces.try_into().ok()
}

/// The triangles of box models painted with the faces of a copied block, by texture: every face takes the texture of the side it looks toward once its blockstate has turned it, keeping its place on the texture, as More Girder repaints a copycat's model. The hole a shaft runs through keeps its own texture.
pub(crate) fn painted(
    pieces: &[Piece],
    faces: &Faces,
    models: &BTreeMap<String, Value>,
) -> Vec<obj::Group> {
    let mut groups: Vec<obj::Group> = Vec::new();
    for piece in pieces {
        let Some(boxes) = struts::boxes_of(&piece.model, models, piece.every_face) else {
            continue;
        };
        for quad in &boxes.quads {
            let own = &boxes.textures[quad.texture];
            let texture = if own.ends_with(KEPT_TEXTURE) {
                own
            } else {
                &faces[quad.facing.turned(piece.x, piece.y) as usize]
            };
            let group = match groups.iter().position(|group| group.texture == *texture) {
                Some(group) => group,
                None => {
                    groups.push(obj::Group {
                        texture: texture.clone(),
                        corners: Vec::new(),
                    });
                    groups.len() - 1
                }
            };
            let turned: Vec<mesh::Corner> = quad
                .corners
                .iter()
                .map(|corner| mesh::Corner {
                    at: turned_about_the_middle(corner.at, piece.x, piece.y),
                    uv: corner.uv,
                })
                .collect();
            mesh::fan(&turned, &mut groups[group].corners);
        }
    }
    groups
}

fn turned_about_the_middle(at: [f32; 3], x: f32, y: f32) -> [f32; 3] {
    let [mut px, mut py, mut pz] = at.map(|value| value - 0.5);
    for _ in 0..struts::quarter_turns(x) {
        (py, pz) = (pz, -py);
    }
    for _ in 0..struts::quarter_turns(y) {
        (px, pz) = (-pz, px);
    }
    [px + 0.5, py + 0.5, pz + 0.5]
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn material(name: &str, properties: &[(&str, &str)]) -> Material {
        Material {
            name: name.to_owned(),
            properties: properties
                .iter()
                .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
                .collect(),
        }
    }

    fn assets() -> (BTreeMap<String, Value>, BTreeMap<String, Value>) {
        let cube = |cull: bool| -> Value {
            let face = |side: &str, texture: &str| {
                let mut face = json!({ "texture": texture });
                if cull {
                    face["cullface"] = json!(side);
                }
                (side.to_owned(), face)
            };
            let faces: serde_json::Map<String, Value> = [
                face("down", "#end"),
                face("up", "#end"),
                face("north", "#side"),
                face("south", "#side"),
                face("west", "#side"),
                face("east", "#side"),
            ]
            .into_iter()
            .collect();
            json!({"elements": [{"from": [0, 0, 0], "to": [16, 16, 16], "faces": faces}]})
        };
        let blockstates = [
            (
                "minecraft:oak_log",
                json!({"variants": {
                    "axis=y": {"model": "minecraft:block/oak_log"},
                    "axis=z": {"model": "minecraft:block/oak_log", "x": 90},
                    "axis=x": {"model": "minecraft:block/oak_log", "x": 90, "y": 90}
                }}),
            ),
            (
                "minecraft:grass_block",
                json!({"variants": {"": {"model": "minecraft:block/grass_block"}}}),
            ),
            (
                "foxy:neon",
                json!({"variants": {"": {"model": "foxy:block/neon"}}}),
            ),
            (
                "createmoregirder:copycat_beam",
                json!({"multipart": [
                    {"apply": {"model": "createmoregirder:block/copycat_beam/block_x", "y": 90}, "when": {"z": "true"}}
                ]}),
            ),
        ]
        .into_iter()
        .map(|(name, state)| (name.to_owned(), state))
        .collect();
        let mut log = cube(true);
        log["textures"] = json!({"end": "minecraft:block/oak_log_top", "side": "minecraft:block/oak_log", "particle": "#side"});
        let mut neon = cube(false);
        neon["textures"] = json!({"end": "foxy:block/neon_end", "side": "foxy:block/neon", "particle": "foxy:block/dull"});
        let grass = json!({
            "textures": {"particle": "minecraft:block/dirt", "top": "minecraft:block/grass_block_top", "side": "minecraft:block/grass_block_side", "overlay": "minecraft:block/grass_block_side_overlay"},
            "elements": [
                {"from": [0, 0, 0], "to": [16, 16, 16], "faces": {
                    "up": {"texture": "#top", "cullface": "up", "tintindex": 0},
                    "north": {"texture": "#side", "cullface": "north"}
                }},
                {"from": [0, 0, 0], "to": [16, 16, 16], "faces": {
                    "north": {"texture": "#overlay", "cullface": "north", "tintindex": 0}
                }}
            ]
        });
        let beam = json!({
            "textures": {"0": "createmoregirder:block/copycat_truss/block_top", "hole": "createmoregirder:block/copycat_truss/bearing_hole_fixed"},
            "elements": [{"from": [0, 4, 6], "to": [16, 12, 10], "faces": {
                "up": {"uv": [0, 0, 16, 4], "texture": "#0"},
                "east": {"uv": [0, 0, 4, 8], "texture": "#0", "cullface": "east"},
                "south": {"uv": [0, 0, 16, 8], "texture": "#hole"}
            }}]
        });
        let models = [
            ("minecraft:block/oak_log", log),
            ("foxy:block/neon", neon),
            ("minecraft:block/grass_block", grass),
            ("createmoregirder:block/copycat_beam/block_x", beam),
        ]
        .into_iter()
        .map(|(name, model)| (name.to_owned(), model))
        .collect();
        (blockstates, models)
    }

    #[test]
    fn a_copied_block_shows_each_side_as_its_blockstate_turns_it() {
        let (blockstates, models) = assets();
        let end = "minecraft:block/oak_log_top";
        let side = "minecraft:block/oak_log";
        let upright = faces_of(
            &material("minecraft:oak_log", &[("axis", "y")]),
            0,
            &blockstates,
            &models,
        )
        .unwrap();
        assert_eq!(upright, [end, end, side, side, side, side]);
        let along_z = faces_of(
            &material("minecraft:oak_log", &[("axis", "z")]),
            0,
            &blockstates,
            &models,
        )
        .unwrap();
        assert_eq!(along_z, [side, side, end, end, side, side]);
        let along_x = faces_of(
            &material("minecraft:oak_log", &[("axis", "x")]),
            0,
            &blockstates,
            &models,
        )
        .unwrap();
        assert_eq!(along_x, [side, side, side, side, end, end]);
        let dealt_sideways = faces_of(
            &material("minecraft:oak_log", &[("axis", "y")]),
            4,
            &blockstates,
            &models,
        )
        .unwrap();
        assert_eq!(dealt_sideways, [side, side, side, side, end, end]);
        assert_eq!(
            faces_of(
                &material("minecraft:oak_log", &[("axis", "y")]),
                8,
                &blockstates,
                &models
            )
            .unwrap(),
            [side, side, end, end, side, side],
            "a turn past five is taken as the game takes it"
        );
    }

    #[test]
    fn a_side_without_a_face_takes_the_particle_and_a_tinted_face_is_passed_over() {
        let (blockstates, models) = assets();
        let neon = faces_of(&material("foxy:neon", &[]), 0, &blockstates, &models).unwrap();
        assert_eq!(neon[0], "foxy:block/neon_end", "an unculled face counts");
        assert_eq!(neon[2], "foxy:block/neon");
        let grass = faces_of(
            &material("minecraft:grass_block", &[]),
            0,
            &blockstates,
            &models,
        )
        .unwrap();
        assert_eq!(
            grass[1], "minecraft:block/dirt",
            "the tinted top is skipped"
        );
        assert_eq!(grass[2], "minecraft:block/grass_block_side");
        assert_eq!(grass[4], "minecraft:block/dirt");
        assert!(faces_of(
            &material("minecraft:unknown", &[]),
            0,
            &blockstates,
            &models
        )
        .is_none());
        assert!(is_copycat("createmoregirder:copycat_truss_strut"));
        assert!(!is_copycat("createmoregirder:brass_truss"));
        assert!(!is_copycat("copycats:copycat_block"));
    }

    #[test]
    fn a_model_is_painted_by_the_side_each_face_looks_toward() {
        let (_, models) = assets();
        let faces: Faces =
            ["down", "up", "north", "south", "west", "east"].map(|side| format!("a:block/{side}"));
        let piece = |y: f32, every_face: bool| Piece {
            model: "createmoregirder:block/copycat_beam/block_x".to_owned(),
            x: 0.0,
            y,
            every_face,
        };
        let straight = painted(&[piece(0.0, true)], &faces, &models);
        let textures = |groups: &[obj::Group]| -> Vec<String> {
            groups.iter().map(|group| group.texture.clone()).collect()
        };
        assert_eq!(
            textures(&straight),
            [
                "a:block/up",
                "createmoregirder:block/copycat_truss/bearing_hole_fixed",
                "a:block/east"
            ]
        );
        assert_eq!(straight[0].corners.len(), 30);
        assert_eq!(
            &straight[0].corners[3..5],
            [0.0, 0.0],
            "its place on the texture is kept"
        );
        let turned = painted(&[piece(90.0, true)], &faces, &models);
        assert_eq!(
            textures(&turned),
            [
                "a:block/up",
                "createmoregirder:block/copycat_truss/bearing_hole_fixed",
                "a:block/south"
            ]
        );
        let east_face = &turned[2].corners;
        assert!(east_face
            .as_chunks::<5>()
            .0
            .iter()
            .all(|corner| (corner[2] - 1.0).abs() < 1e-5));
        let as_a_part = painted(&[piece(0.0, false)], &faces, &models);
        assert_eq!(textures(&as_a_part).len(), 2, "the culled face is left out");
        assert!(painted(
            &[Piece {
                model: "a:block/unknown".to_owned(),
                ..piece(0.0, true)
            }],
            &faces,
            &models
        )
        .is_empty());
    }
}
