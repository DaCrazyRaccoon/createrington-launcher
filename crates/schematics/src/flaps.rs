//! The flaps Create draws in code over the opening of a funnel or a belt tunnel, at rest, placed the way its `FlapStuffs` places them.

use std::collections::BTreeMap;

use crate::pose::{horizontal_angle, Pose};

const FLAP_COUNT: usize = 4;
const X_OFFSET: f32 = 0.075 / 16.0;
const SEGMENT_STEP: f32 = -3.05 / 16.0;

const FUNNEL_FLAP: &str = "create:block/funnel/flap";
const BELT_FUNNEL_FLAP: &str = "create:block/belt_funnel/flap";
const TUNNEL_FLAP: &str = "create:block/belt_tunnel/flap";

const FUNNELS: [&str; 2] = ["create:andesite_funnel", "create:brass_funnel"];
const BELT_FUNNELS: [&str; 2] = ["create:andesite_belt_funnel", "create:brass_belt_funnel"];
/// The belt tunnels, whose block data names the sides that have flaps.
pub(crate) const TUNNELS: [&str; 2] = ["create:andesite_tunnel", "create:brass_tunnel"];

/// The horizontal sides by the number the game stores a direction under.
const SIDES: [(u8, &str); 4] = [(2, "north"), (3, "south"), (4, "west"), (5, "east")];

/// The flaps drawn for a block, or nothing when it is not a funnel or tunnel with flaps. A funnel has them when it faces sideways; a tunnel on each side its data names, `sides` holding one bit per direction number.
pub(crate) fn parts(
    name: &str,
    properties: &BTreeMap<String, String>,
    sides: Option<u8>,
) -> Vec<(&'static str, Pose)> {
    let facing = properties.get("facing").map(String::as_str);
    let mut parts = Vec::new();
    if FUNNELS.contains(&name) {
        if let Some(facing) = facing {
            flaps(&mut parts, FUNNEL_FLAP, facing, 1.0 / 16.0);
        }
    } else if BELT_FUNNELS.contains(&name) {
        let offset = match properties.get("shape").map(String::as_str) {
            Some("extended") => -8.0 / 16.0,
            Some("pulling" | "pushing") => 2.0 / 16.0,
            _ => 0.0,
        };
        if let Some(facing) = facing {
            flaps(&mut parts, BELT_FUNNEL_FLAP, facing, offset);
        }
    } else if TUNNELS.contains(&name) {
        let sides = sides.unwrap_or(0);
        for (number, side) in SIDES {
            if sides & (1 << number) != 0 {
                flaps(&mut parts, TUNNEL_FLAP, side, 0.0);
            }
        }
    }
    parts
}

fn flaps(parts: &mut Vec<(&'static str, Pose)>, model: &'static str, facing: &str, z: f32) {
    let Some(angle) = opposite(facing).and_then(horizontal_angle) else {
        return;
    };
    let base = Pose::IDENTITY
        .center()
        .rotate_y(angle)
        .uncenter()
        .translate(X_OFFSET, 0.0, z);
    for segment in 0..FLAP_COUNT {
        parts.push((
            model,
            base.translate(segment as f32 * SEGMENT_STEP, 0.0, 0.0),
        ));
    }
}

fn opposite(facing: &str) -> Option<&'static str> {
    match facing {
        "north" => Some("south"),
        "south" => Some("north"),
        "west" => Some("east"),
        "east" => Some("west"),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn properties(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
        pairs
            .iter()
            .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
            .collect()
    }

    fn near(found: [f32; 3], wanted: [f32; 3]) {
        for (found, wanted) in found.iter().zip(wanted) {
            assert!((found - wanted).abs() < 1e-5, "{found:?} != {wanted:?}");
        }
    }

    #[test]
    fn a_sideways_funnel_hangs_four_flaps_side_by_side() {
        let parts = parts(
            "create:brass_funnel",
            &properties(&[("facing", "north")]),
            None,
        );
        assert_eq!(parts.len(), FLAP_COUNT);
        assert!(parts.iter().all(|(model, _)| *model == FUNNEL_FLAP));
        for (segment, (_, pose)) in parts.iter().enumerate() {
            near(
                pose.apply([0.0; 3]),
                [X_OFFSET + segment as f32 * SEGMENT_STEP, 0.0, 1.0 / 16.0],
            );
        }
        let east = super::parts(
            "create:andesite_funnel",
            &properties(&[("facing", "east")]),
            None,
        );
        near(east[0].1.apply([0.0; 3]), [1.0 - 1.0 / 16.0, 0.0, X_OFFSET]);
        assert!(super::parts(
            "create:brass_funnel",
            &properties(&[("facing", "up")]),
            None
        )
        .is_empty());
    }

    #[test]
    fn a_belt_funnel_moves_its_flaps_with_its_shape() {
        let offset_of = |shape: &str| {
            let parts = parts(
                "create:brass_belt_funnel",
                &properties(&[("facing", "north"), ("shape", shape)]),
                None,
            );
            assert_eq!(parts[0].0, BELT_FUNNEL_FLAP);
            parts[0].1.apply([0.0; 3])[2]
        };
        assert!((offset_of("retracted") - 0.0).abs() < 1e-6);
        assert!((offset_of("pushing") - 2.0 / 16.0).abs() < 1e-6);
        assert!((offset_of("extended") + 8.0 / 16.0).abs() < 1e-6);
    }

    #[test]
    fn a_tunnel_draws_flaps_on_the_sides_its_data_names() {
        let both = parts(
            "create:brass_tunnel",
            &properties(&[("axis", "x")]),
            Some(1 << 4 | 1 << 5),
        );
        assert_eq!(both.len(), 2 * FLAP_COUNT);
        assert!(both.iter().all(|(model, _)| *model == TUNNEL_FLAP));
        let east = parts(
            "create:brass_tunnel",
            &properties(&[("axis", "x")]),
            Some(1 << 5),
        );
        near(east[0].1.apply([0.0; 3]), [1.0, 0.0, X_OFFSET]);
        let north = parts(
            "create:brass_tunnel",
            &properties(&[("axis", "z")]),
            Some(1 << 2),
        );
        near(north[0].1.apply([0.0; 3]), [X_OFFSET, 0.0, 0.0]);
        assert!(parts("create:andesite_tunnel", &properties(&[]), None).is_empty());
        assert!(parts(
            "create:shaft",
            &properties(&[("facing", "north")]),
            Some(1 << 2)
        )
        .is_empty());
    }
}
