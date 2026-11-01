//! The parts Create draws for a belt in code and the textures it swaps on one, placed the way its renderer and its block model place them at rest.

use std::collections::BTreeMap;

use crate::{
    pose::Pose,
    structure::{Belt, Casing},
};

const BELT: &str = "create:belt";
const PULLEY: &str = "create:block/belt_pulley";
const BELT_TEXTURE: &str = "create:block/belt";
const OFFSET_TEXTURE: &str = "create:block/belt_offset";
const DIAGONAL_TEXTURE: &str = "create:block/belt_diagonal";
const BRASS_CASING: &str = "create:block/belt/brass_belt_casing";
const ANDESITE_CASING: &str = "create:block/belt/andesite_belt_casing";

/// The parts drawn for a block, as matrices from each model's space into the block's, or nothing when the block is not a belt.
pub(crate) fn parts(
    name: &str,
    properties: &BTreeMap<String, String>,
    belt: Option<&Belt>,
) -> Vec<(String, Pose)> {
    if name != BELT {
        return Vec::new();
    }
    let property = |key: &str, default: &'static str| {
        properties
            .get(key)
            .map_or(default, String::as_str)
            .to_owned()
    };
    let slope = property("slope", "horizontal");
    let part = property("part", "start");
    let facing = property("facing", "north");
    let Some(angle) = horizontal_angle(&facing) else {
        return Vec::new();
    };
    let upward = slope == "upward";
    let downward = slope == "downward";
    let diagonal = upward || downward;
    let sideways = slope == "sideways";
    let positive = facing == "south" || facing == "east";
    let base = Pose::IDENTITY
        .center()
        .rotate_y(angle + if upward { 180.0 } else { 0.0 } + if sideways { 270.0 } else { 0.0 })
        .rotate_z(if sideways { 90.0 } else { 0.0 })
        .rotate_x(if !diagonal && slope != "horizontal" {
            90.0
        } else {
            0.0
        })
        .uncenter();
    let mut start = part == "start";
    let mut end = part == "end";
    if downward || slope == "vertical" && positive {
        std::mem::swap(&mut start, &mut end);
    }
    let piece = if start {
        "start"
    } else if end {
        "end"
    } else {
        "middle"
    };
    let mut parts = Vec::new();
    if diagonal {
        parts.push((format!("create:block/belt/diagonal_{piece}"), base));
    } else {
        parts.push((format!("create:block/belt/{piece}_bottom"), base));
        parts.push((format!("create:block/belt/{piece}"), base));
    }
    if part != "middle" {
        let axis = if sideways {
            'y'
        } else if facing == "north" || facing == "south" {
            'x'
        } else {
            'z'
        };
        let mut pose = Pose::IDENTITY.center();
        match axis {
            'x' => pose = pose.rotate_y(90.0),
            'y' => pose = pose.rotate_x(90.0),
            _ => {}
        }
        parts.push((PULLEY.to_owned(), pose.rotate_x(90.0).uncenter()));
    }
    if let Some(belt) = belt.filter(|belt| belt.covered) {
        let casing = match belt.casing {
            Casing::None => None,
            Casing::Andesite => Some("andesite"),
            Casing::Brass => Some("brass"),
        };
        if let Some(casing) = casing {
            let along = if facing == "east" || facing == "west" {
                'x'
            } else {
                'z'
            };
            parts.push((
                format!("create:block/belt_cover/{casing}_belt_cover_{along}"),
                Pose::IDENTITY,
            ));
        }
    }
    parts
}

/// The textures Create draws in place of others on a block, by the texture its models name: a dyed belt's colour, an andesite casing over the brass one its models name.
pub(crate) fn swapped_textures(name: &str, belt: Option<&Belt>) -> BTreeMap<String, String> {
    let mut swapped = BTreeMap::new();
    let Some(belt) = belt.filter(|_| name == BELT) else {
        return swapped;
    };
    if let Some(dye) = &belt.dye {
        let scroll = format!("create:block/belt/{dye}_scroll");
        swapped.insert(BELT_TEXTURE.to_owned(), scroll.clone());
        swapped.insert(OFFSET_TEXTURE.to_owned(), scroll);
        swapped.insert(
            DIAGONAL_TEXTURE.to_owned(),
            format!("create:block/belt/{dye}_diagonal_scroll"),
        );
    }
    if belt.casing == Casing::Andesite {
        swapped.insert(BRASS_CASING.to_owned(), ANDESITE_CASING.to_owned());
    }
    swapped
}

/// The turn Create gives a block facing a direction, in degrees.
fn horizontal_angle(facing: &str) -> Option<f32> {
    match facing {
        "south" => Some(0.0),
        "west" => Some(-90.0),
        "north" => Some(180.0),
        "east" => Some(-270.0),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn properties(slope: &str, part: &str, facing: &str) -> BTreeMap<String, String> {
        [("slope", slope), ("part", part), ("facing", facing)]
            .into_iter()
            .map(|(key, value)| (key.to_owned(), value.to_owned()))
            .collect()
    }

    fn models(parts: &[(String, Pose)]) -> Vec<&str> {
        parts.iter().map(|(model, _)| model.as_str()).collect()
    }

    fn near(found: [f32; 3], wanted: [f32; 3]) {
        for (found, wanted) in found.iter().zip(wanted) {
            assert!((found - wanted).abs() < 1e-4, "{found:?} != {wanted:?}");
        }
    }

    #[test]
    fn a_flat_belt_draws_its_top_and_bottom_and_a_pulley_at_each_end() {
        let start = parts(
            "create:belt",
            &properties("horizontal", "start", "north"),
            None,
        );
        assert_eq!(
            models(&start),
            [
                "create:block/belt/start_bottom",
                "create:block/belt/start",
                PULLEY
            ]
        );
        let middle = parts(
            "create:belt",
            &properties("horizontal", "middle", "north"),
            None,
        );
        assert_eq!(
            models(&middle),
            [
                "create:block/belt/middle_bottom",
                "create:block/belt/middle"
            ]
        );
        let pulley = parts(
            "create:belt",
            &properties("horizontal", "pulley", "east"),
            None,
        );
        assert_eq!(
            models(&pulley),
            [
                "create:block/belt/middle_bottom",
                "create:block/belt/middle",
                PULLEY
            ]
        );
        assert!(parts(
            "create:shaft",
            &properties("horizontal", "start", "north"),
            None
        )
        .is_empty());
    }

    #[test]
    fn a_belt_turns_with_its_facing() {
        let south = parts(
            "create:belt",
            &properties("horizontal", "middle", "south"),
            None,
        );
        near(south[1].1.apply([0.0, 0.0, 0.0]), [0.0, 0.0, 0.0]);
        let north = parts(
            "create:belt",
            &properties("horizontal", "middle", "north"),
            None,
        );
        near(north[1].1.apply([0.0, 0.0, 0.0]), [1.0, 0.0, 1.0]);
        let east = parts(
            "create:belt",
            &properties("horizontal", "middle", "east"),
            None,
        );
        near(east[1].1.apply([0.0, 0.0, 1.0]), [1.0, 0.0, 1.0]);
        near(east[1].1.apply([0.0, 0.0, 0.0]), [0.0, 0.0, 1.0]);
    }

    #[test]
    fn a_downward_or_positive_vertical_belt_swaps_its_start_and_end() {
        let down = parts(
            "create:belt",
            &properties("downward", "start", "north"),
            None,
        );
        assert_eq!(models(&down)[0], "create:block/belt/diagonal_end");
        let up = parts("create:belt", &properties("upward", "start", "north"), None);
        assert_eq!(models(&up), ["create:block/belt/diagonal_start", PULLEY]);
        let vertical = parts(
            "create:belt",
            &properties("vertical", "start", "south"),
            None,
        );
        assert_eq!(models(&vertical)[1], "create:block/belt/end");
        let vertical = parts(
            "create:belt",
            &properties("vertical", "start", "north"),
            None,
        );
        assert_eq!(models(&vertical)[1], "create:block/belt/start");
    }

    #[test]
    fn a_vertical_belt_stands_up_and_a_sideways_one_lies_on_its_side() {
        let vertical = parts(
            "create:belt",
            &properties("vertical", "middle", "south"),
            None,
        );
        near(vertical[1].1.apply([0.5, 1.0, 0.5]), [0.5, 0.5, 1.0]);
        let sideways = parts(
            "create:belt",
            &properties("sideways", "middle", "south"),
            None,
        );
        let up = sideways[1].1.apply([0.5, 1.0, 0.5]);
        assert!((up[1] - 0.5).abs() < 1e-4, "{up:?}");
    }

    #[test]
    fn the_pulley_shaft_runs_across_the_belt() {
        let shaft_end = |slope: &str, facing: &str| {
            let parts = parts("create:belt", &properties(slope, "end", facing), None);
            parts.last().unwrap().1.apply([0.5, 1.0, 0.5])
        };
        near(shaft_end("horizontal", "north"), [1.0, 0.5, 0.5]);
        near(shaft_end("horizontal", "east"), [0.5, 0.5, 1.0]);
        near(shaft_end("sideways", "north"), [0.5, 0.0, 0.5]);
    }

    #[test]
    fn a_covered_cased_belt_wears_its_cover_and_a_bare_one_none() {
        let covered = |casing| Belt {
            casing,
            covered: true,
            dye: None,
        };
        let andesite = parts(
            "create:belt",
            &properties("horizontal", "middle", "west"),
            Some(&covered(Casing::Andesite)),
        );
        assert_eq!(
            models(&andesite).last(),
            Some(&"create:block/belt_cover/andesite_belt_cover_x")
        );
        let brass = parts(
            "create:belt",
            &properties("horizontal", "middle", "north"),
            Some(&covered(Casing::Brass)),
        );
        assert_eq!(
            models(&brass).last(),
            Some(&"create:block/belt_cover/brass_belt_cover_z")
        );
        let bare = parts(
            "create:belt",
            &properties("horizontal", "middle", "north"),
            Some(&covered(Casing::None)),
        );
        assert_eq!(bare.len(), 2);
    }

    #[test]
    fn a_dyed_or_andesite_belt_swaps_its_textures() {
        let belt = Belt {
            casing: Casing::Andesite,
            covered: false,
            dye: Some("light_blue".to_owned()),
        };
        let swapped = swapped_textures("create:belt", Some(&belt));
        assert_eq!(swapped[BELT_TEXTURE], "create:block/belt/light_blue_scroll");
        assert_eq!(
            swapped[OFFSET_TEXTURE],
            "create:block/belt/light_blue_scroll"
        );
        assert_eq!(
            swapped[DIAGONAL_TEXTURE],
            "create:block/belt/light_blue_diagonal_scroll"
        );
        assert_eq!(swapped[BRASS_CASING], ANDESITE_CASING);
        let brass = Belt {
            casing: Casing::Brass,
            ..Belt::default()
        };
        assert!(swapped_textures("create:belt", Some(&brass)).is_empty());
        assert!(swapped_textures("create:belt", None).is_empty());
        assert!(swapped_textures("create:shaft", Some(&belt)).is_empty());
    }
}
