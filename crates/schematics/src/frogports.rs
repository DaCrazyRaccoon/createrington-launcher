//! The parts Create draws for a Frogport in code, at rest: its body and head, turned the way it faces. Create: Vibrant Vaults' coloured Frogports keep the same models in a folder of their own block's name.

use crate::{
    pose::Pose,
    structure::{Frogport, Target},
};

/// How far from a chain conveyor's middle its chain runs around it.
const LOOP_REACH: f32 = 0.875;

/// The parts drawn for a block, or nothing when its data is not a Frogport's. The models sit in `<namespace>:block/<path>/`, next to the block's own model.
pub(crate) fn parts(name: &str, frogport: Option<&Frogport>) -> Vec<(String, Pose)> {
    let (Some(frogport), Some((namespace, path))) = (frogport, name.split_once(':')) else {
        return Vec::new();
    };
    let folder = format!("{namespace}:block/{path}");
    let pose = Pose::IDENTITY.center().rotate_y(frogport.yaw()).uncenter();
    let head = if frogport.goggles {
        "head_goggles"
    } else {
        "head"
    };
    vec![
        (format!("{folder}/body"), pose),
        (format!("{folder}/{head}"), pose),
    ]
}

/// The way a Frogport faces, in the degrees Create turns it by: toward the spot it sends packages to when it has a target, else as it was placed. A chain between two conveyors is taken from the middle of one to the middle of the other.
pub(crate) fn facing(placed: f32, target: Option<&Target>) -> f32 {
    let Some(target) = target else {
        return placed;
    };
    let [x, _, z] = target.relative.map(|value| value as f32);
    let (dx, dz) = match (target.chain_pos, target.connection) {
        (Some(along), Some(connection)) => {
            let [cx, cy, cz] = connection.map(|value| value as f32);
            let length = (cx * cx + cy * cy + cz * cz).sqrt();
            if length == 0.0 {
                (x, z)
            } else {
                let reach = along.min(length) / length;
                (x + cx * reach, z + cz * reach)
            }
        }
        (Some(around), None) => {
            let (sin, cos) = around.to_radians().sin_cos();
            (x + LOOP_REACH * sin, z + LOOP_REACH * cos)
        }
        _ => (x, z),
    };
    dx.atan2(dz).to_degrees() + 180.0
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(found: f32, wanted: f32) {
        assert!((found - wanted).abs() < 1e-3, "{found} != {wanted}");
    }

    #[test]
    fn a_frogport_draws_its_body_and_head_from_its_own_folder() {
        let parts = parts(
            "create_vibrant_vaults:lime_package_frogport",
            Some(&Frogport::new(90.0, false)),
        );
        let models: Vec<&str> = parts.iter().map(|(model, _)| model.as_str()).collect();
        assert_eq!(
            models,
            [
                "create_vibrant_vaults:block/lime_package_frogport/body",
                "create_vibrant_vaults:block/lime_package_frogport/head",
            ]
        );
        let corner = parts[0].1.apply([0.0, 0.0, 0.0]);
        for (found, wanted) in corner.iter().zip([0.0, 0.0, 1.0]) {
            near(*found, wanted);
        }
        let goggled = super::parts("create:package_frogport", Some(&Frogport::new(0.0, true)));
        assert_eq!(goggled[1].0, "create:block/package_frogport/head_goggles");
        assert!(super::parts("create:package_frogport", None).is_empty());
    }

    #[test]
    fn a_frogport_faces_its_target_or_the_way_it_was_placed() {
        near(facing(157.5, None), 157.5);
        let station = Target {
            relative: [0, -1, 3],
            ..Target::default()
        };
        near(facing(0.0, Some(&station)), 180.0);
        let west = Target {
            relative: [-2, 0, 0],
            ..Target::default()
        };
        near(facing(0.0, Some(&west)), 90.0);
        let around = Target {
            relative: [0, 1, 0],
            chain_pos: Some(90.0),
            connection: None,
        };
        near(facing(0.0, Some(&around)), 270.0);
        let along = Target {
            relative: [0, 1, -1],
            chain_pos: Some(10.0),
            connection: Some([4, 0, 0]),
        };
        near(
            facing(0.0, Some(&along)),
            4f32.atan2(-1.0).to_degrees() + 180.0,
        );
    }
}
