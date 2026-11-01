//! The parts Create and Steam 'n' Rails draw for a train bogey in code, placed the way their renderers place them with the wheels at rest.

use std::collections::BTreeMap;

use crate::{
    blocks_bogies::{self, Drawn},
    pose::Pose,
    structure::Bogey,
};

/// How far below its block's middle a bogey's renderer starts.
const DROP: f32 = -1.5 - 1.0 / 128.0;
/// The scale Create draws a frame at, so it does not flicker against the block.
const FRAME_SCALE: f32 = 1.0 - 1.0 / 512.0;
const STANDARD: &str = "create:standard";

const SHAFT: &str = "create:block/shaft";
const SHAFT_HALF: &str = "create:block/shaft_half";
const FRAME: &str = "create:block/track/bogey/bogey_frame";
const SMALL_WHEELS: &str = "create:block/track/bogey/bogey_wheel";
const DRIVE: &str = "create:block/track/bogey/bogey_drive";
const DRIVE_BELT: &str = "create:block/track/bogey/bogey_drive_belt";
const PISTON: &str = "create:block/track/bogey/bogey_drive_piston";
const LARGE_WHEELS: &str = "create:block/track/bogey/bogey_drive_wheel";
const PIN: &str = "create:block/track/bogey/bogey_drive_wheel_pin";

const LONG_SHAFTED_WHEELS: &str = "railways:block/bogey/wheels/long_shaft_wheels";
const MEDIUM_WHEELS: &str = "railways:block/bogey/medium/shared/wheels";
const SEMI_BLIND_WHEELS: &str = "railways:block/bogey/large/wheels/semi_blind_wheels";
const FULL_BLIND_WHEELS: &str = "railways:block/bogey/large/wheels/full_blind_wheels";
const WIDE_WHEELS: &str = "railways:block/bogey/wide/wheels";
const NARROW_WHEELS: &str = "railways:block/bogey/narrow/wheels";
const NARROW_SCOTCH_WHEELS: &str = "railways:block/bogey/narrow/scotch_wheels";
const NARROW_SCOTCH_PINS: &str = "railways:block/bogey/narrow/scotch_wheel_pins";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Size {
    Small,
    Large,
}

/// Every bogey block: its size, and the style it has when its data names none.
const BLOCKS: [(&str, Size, &str); 27] = [
    ("create:small_bogey", Size::Small, STANDARD),
    ("create:large_bogey", Size::Large, STANDARD),
    (
        "railways:singleaxle_bogey",
        Size::Small,
        "railways:singleaxle",
    ),
    (
        "railways:doubleaxle_bogey",
        Size::Small,
        "railways:passenger",
    ),
    (
        "railways:large_platform_doubleaxle_bogey",
        Size::Small,
        "railways:passenger",
    ),
    (
        "railways:tripleaxle_bogey",
        Size::Small,
        "railways:heavyweight",
    ),
    (
        "railways:wide_doubleaxle_bogey",
        Size::Small,
        "railways:wide_default",
    ),
    (
        "railways:wide_scotch_bogey",
        Size::Large,
        "railways:wide_default",
    ),
    (
        "railways:wide_comically_large_bogey",
        Size::Large,
        "railways:wide_comically_large",
    ),
    (
        "railways:narrow_small_bogey",
        Size::Small,
        "railways:narrow_default",
    ),
    (
        "railways:narrow_scotch_bogey",
        Size::Large,
        "railways:narrow_default",
    ),
    (
        "railways:narrow_double_scotch_bogey",
        Size::Large,
        "railways:narrow_double_scotch",
    ),
    ("railways:handcar", Size::Small, "railways:handcar"),
    (
        "railways:medium_bogey",
        Size::Small,
        "railways:medium_standard",
    ),
    (
        "railways:medium_triple_wheel",
        Size::Small,
        "railways:medium_triple_wheel",
    ),
    (
        "railways:medium_quadruple_wheel",
        Size::Small,
        "railways:medium_quadruple_wheel",
    ),
    (
        "railways:medium_quintuple_wheel",
        Size::Small,
        "railways:medium_quintuple_wheel",
    ),
    (
        "railways:medium_2_0_2_trailing",
        Size::Small,
        "railways:medium_2_0_2_trailing",
    ),
    (
        "railways:medium_4_0_4_trailing",
        Size::Small,
        "railways:medium_4_0_4_trailing",
    ),
    (
        "railways:large_create_styled_0_4_0",
        Size::Large,
        "railways:large_create_style_0_4_0",
    ),
    (
        "railways:large_create_styled_0_6_0",
        Size::Large,
        "railways:large_create_style_0_6_0",
    ),
    (
        "railways:large_create_styled_0_8_0",
        Size::Large,
        "railways:large_create_style_0_8_0",
    ),
    (
        "railways:large_create_styled_0_10_0",
        Size::Large,
        "railways:large_create_style_0_10_0",
    ),
    (
        "railways:large_create_styled_0_12_0",
        Size::Large,
        "railways:large_create_style_0_12_0",
    ),
    ("railways:mono_bogey", Size::Small, "railways:monobogey"),
    (
        "railways:invisible_bogey",
        Size::Small,
        "railways:invisible",
    ),
    (
        "railways:invisible_mono_bogey",
        Size::Small,
        "railways:invisible_monobogey",
    ),
];

/// The models a bogey's renderer draws, each with where in the bogey's own space.
#[derive(Default)]
struct Parts(Vec<(&'static str, Pose)>);

impl Parts {
    fn at(&mut self, model: &'static str, x: f32, y: f32, z: f32) -> &mut Self {
        self.pose(model, Pose::IDENTITY.translate(x, y, z))
    }

    fn pose(&mut self, model: &'static str, pose: Pose) -> &mut Self {
        self.0.push((model, pose));
        self
    }

    /// A shaft along Z, turned from upright the way the renderers do it.
    fn shaft_z(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        let pose = Pose::IDENTITY
            .translate(x, y, z)
            .center()
            .rotate_x(90.0)
            .uncenter();
        self.pose(SHAFT, pose)
    }

    /// A shaft along X.
    fn shaft_x(&mut self, x: f32, y: f32, z: f32) -> &mut Self {
        let pose = Pose::IDENTITY
            .translate(x, y, z)
            .center()
            .rotate_z(-90.0)
            .uncenter();
        self.pose(SHAFT, pose)
    }

    /// The two shafts Create's standard bogeys and several of Rails' draw across the middle.
    fn middle_shafts(&mut self, y: f32) -> &mut Self {
        self.shaft_z(-0.5, y, 0.0).shaft_z(-0.5, y, -1.0)
    }
}

/// The parts drawn for a block, as matrices from each model's space into the block's, or nothing when the block is not a bogey. Create: Blocks & Bogies' bogeys are drawn from its own tables. A bogey of a mod not in the tables, known by its bogey data, is drawn as Create's standard one: large when a word of its path is `large`.
pub(crate) fn parts(
    name: &str,
    properties: &BTreeMap<String, String>,
    bogey: Option<&Bogey>,
) -> Vec<(&'static str, Pose)> {
    let style = bogey.and_then(|bogey| bogey.style.as_deref());
    let forwards = bogey.is_none_or(|bogey| {
        blocks_bogies::forwards(bogey.is_forwards, bogey.assembly_direction.as_deref())
    });
    let mut parts = Parts::default();
    match blocks_bogies::parts(name, style, forwards) {
        Some(Drawn::Parts(drawn)) => parts.0 = drawn,
        Some(Drawn::CreateStandard(size)) => {
            let size = match size {
                blocks_bogies::Size::Small => Size::Small,
                blocks_bogies::Size::Large => Size::Large,
            };
            draw(STANDARD, size, false, &mut parts);
        }
        None => {
            let known = BLOCKS
                .iter()
                .find(|(block, ..)| *block == name)
                .map(|(_, size, style)| (*size, *style));
            let other = || {
                let path = name.split_once(':').map_or(name, |(_, path)| path);
                let size = if path.split(['_', '/']).any(|word| word == "large") {
                    Size::Large
                } else {
                    Size::Small
                };
                bogey.map(|_| (size, STANDARD))
            };
            let Some((size, default_style)) = known.or_else(other) else {
                return Vec::new();
            };
            let upside_down = bogey.is_some_and(|bogey| bogey.upside_down)
                || properties.get("upside_down").is_some_and(|up| up == "true");
            let drawn = style.is_some_and(|style| draw(style, size, upside_down, &mut parts));
            if !drawn {
                draw(default_style, size, upside_down, &mut parts);
            }
        }
    }
    let mut base = Pose::IDENTITY.center();
    if properties.get("axis").is_some_and(|axis| axis == "x") {
        base = base.rotate_y(90.0);
    }
    let base = base.translate(0.0, DROP, 0.0);
    parts
        .0
        .into_iter()
        .map(|(model, pose)| (model, base.then(pose)))
        .collect()
}

/// Adds the parts of a style at a size, or answers `false` when the style has no renderer for it.
fn draw(style: &str, size: Size, upside_down: bool, parts: &mut Parts) -> bool {
    let Some(style) = style
        .strip_prefix("railways:")
        .or_else(|| (style == STANDARD).then_some("standard"))
    else {
        return false;
    };
    match (style, size) {
        ("standard", Size::Small) => {
            parts
                .middle_shafts(0.25)
                .pose(FRAME, Pose::IDENTITY.scale(FRAME_SCALE))
                .at(SMALL_WHEELS, 0.0, 0.75, 1.0)
                .at(SMALL_WHEELS, 0.0, 0.75, -1.0);
        }
        ("standard", Size::Large) => {
            parts
                .middle_shafts(0.25)
                .shaft_x(-0.5, 0.25, 0.5)
                .shaft_x(-0.5, 0.25, -1.5)
                .pose(DRIVE, Pose::IDENTITY.scale(FRAME_SCALE))
                .pose(DRIVE_BELT, Pose::IDENTITY.scale(FRAME_SCALE))
                .at(PISTON, 0.0, 0.0, 0.0)
                .at(LARGE_WHEELS, 0.0, 1.0, 0.0)
                .at(PIN, 0.0, 1.25, 0.0);
        }
        ("singleaxle" | "leafspring" | "coilspring", Size::Small) => {
            parts
                .at(rails_frame(style), 0.0, 0.0, 0.0)
                .at(SMALL_WHEELS, 0.0, 0.75, 0.0);
        }
        ("archbar" | "blomberg", Size::Small) => {
            double_axle(parts, rails_frame(style), SMALL_WHEELS, 0.75).middle_shafts(0.25);
        }
        ("freight" | "y25", Size::Small) => {
            double_axle(parts, rails_frame(style), LONG_SHAFTED_WHEELS, 0.0).middle_shafts(0.25);
        }
        ("passenger" | "modern", Size::Small) => {
            double_axle(parts, rails_frame(style), LONG_SHAFTED_WHEELS, 0.0);
        }
        ("heavyweight", Size::Small) => {
            triple_axle(parts, rails_frame(style), LONG_SHAFTED_WHEELS, 0.0);
        }
        ("radial", Size::Small) => triple_axle(parts, rails_frame(style), SMALL_WHEELS, 0.75),
        ("medium_standard", Size::Small) => {
            parts
                .middle_shafts(0.25)
                .at(medium_frame("standard"), 0.0, 0.0, 0.0)
                .at(MEDIUM_WHEELS, 0.0, 0.0, 1.0)
                .at(MEDIUM_WHEELS, 0.0, 0.0, -1.0);
        }
        ("medium_single_wheel", Size::Small) => {
            parts
                .middle_shafts(0.25)
                .at(medium_frame("single_wheel"), 0.0, 0.0, 0.0)
                .at(MEDIUM_WHEELS, 0.0, 0.75 - 0.8125, 0.0);
        }
        ("medium_2_0_2_trailing", Size::Small) => {
            parts
                .middle_shafts(0.25)
                .at(medium_frame("2_0_2_trailing"), 0.0, 0.0, 0.0)
                .at(MEDIUM_WHEELS, 0.0, 0.0, 0.0);
        }
        ("medium_4_0_4_trailing", Size::Small) => {
            parts
                .middle_shafts(0.25)
                .at(medium_frame("4_0_4_trailing"), 0.0, 0.0, 0.0)
                .at(MEDIUM_WHEELS, 0.0, 0.0, 0.75)
                .at(MEDIUM_WHEELS, 0.0, 0.0, -0.75);
        }
        ("medium_triple_wheel" | "medium_6_0_6_trailing" | "medium_6_0_6_tender", Size::Small) => {
            let frame = match style {
                "medium_triple_wheel" => medium_frame("triple_wheel"),
                "medium_6_0_6_trailing" => medium_frame("6_0_6_trailing"),
                _ => medium_frame("6_0_6_tender"),
            };
            parts
                .shaft_z(-0.5, 0.31, 0.5)
                .shaft_z(-0.5, 0.31, -1.5)
                .at(frame, 0.0, 0.0, 0.0);
            for side in -1..=1 {
                parts.at(MEDIUM_WHEELS, 0.0, 0.0, side as f32 * 1.5);
            }
        }
        ("medium_quadruple_wheel" | "medium_8_0_8_tender", Size::Small) => {
            let frame = match style {
                "medium_quadruple_wheel" => medium_frame("quadruple_wheel"),
                _ => medium_frame("8_0_8_tender"),
            };
            for side in 0..4 {
                parts.shaft_z(-0.5, 0.31, 1.0 - side as f32);
            }
            parts.at(frame, 0.0, 0.0, 0.0);
            for side in -1..3 {
                parts.at(MEDIUM_WHEELS, 0.0, 0.0, -0.75 + side as f32 * 1.5);
            }
        }
        ("medium_quintuple_wheel" | "medium_10_0_10_tender", Size::Small) => {
            let frame = match style {
                "medium_quintuple_wheel" => medium_frame("quintuple_wheel"),
                _ => medium_frame("10_0_10_tender"),
            };
            for side in 0..4 {
                parts.shaft_z(-0.5, 0.31, 1.8 - side as f32 * 1.5);
            }
            parts.at(frame, 0.0, 0.0, 0.0);
            for side in -1..4 {
                parts.at(MEDIUM_WHEELS, 0.0, 0.0, -1.5 + side as f32 * 1.5);
            }
        }
        ("large_create_style_0_4_0", Size::Large) => {
            large_create_styled(parts, "0_4_0", 1.87);
            for side in [-1.0, 1.0] {
                parts
                    .shaft_z(-0.5, 0.25, -0.5 + side * 1.2)
                    .at(LARGE_WHEELS, 0.0, 1.0, side * 0.8732)
                    .at(PIN, 0.0, 1.25, side * 0.8732);
            }
        }
        ("large_create_style_0_6_0", Size::Large) => {
            large_create_styled(parts, "0_6_0", 2.681);
            for side in [-2.0, -1.0, 1.0, 2.0] {
                parts.shaft_z(-0.5, 0.25, -0.5 + side);
            }
            parts.at(SEMI_BLIND_WHEELS, 0.0, 0.0, 0.0);
            for side in [-1.0, 1.0] {
                parts.at(LARGE_WHEELS, 0.0, 1.0, side * 1.6842);
            }
            for side in [-1.0, 0.0, 1.0] {
                parts.at(PIN, 0.0, 1.25, side * 1.6842);
            }
        }
        ("large_create_style_0_8_0", Size::Large) => {
            large_create_styled(parts, "0_8_0", 3.617);
            for side in [-2.0, -1.0, 1.0, 2.0] {
                parts.shaft_z(-0.5, 0.25, -0.5 + side * -1.6);
            }
            for side in [-1.0, 1.0] {
                parts.at(LARGE_WHEELS, 0.0, 1.0, side * 2.62).at(
                    SEMI_BLIND_WHEELS,
                    0.0,
                    0.0,
                    side * 0.8732,
                );
            }
            for side in 0..4 {
                parts.at(PIN, 0.0, 1.25, -2.62 + side as f32 * 1.7467);
            }
        }
        ("large_create_style_0_10_0", Size::Large) => {
            large_create_styled(parts, "0_10_0", 4.3675);
            for side in -3..=2 {
                parts.shaft_z(-0.5, 0.25, -1.3 + side as f32 * -1.6);
            }
            parts.at(FULL_BLIND_WHEELS, 0.0, 0.0, 0.0);
            for side in [-1.0, 1.0] {
                parts.at(SEMI_BLIND_WHEELS, 0.0, 0.0, side * 1.684).at(
                    LARGE_WHEELS,
                    0.0,
                    1.0,
                    side * 3.3684,
                );
            }
            for side in -2..=2 {
                parts.at(PIN, 0.0, 1.25, side as f32 * 1.6842);
            }
        }
        ("large_create_style_0_12_0", Size::Large) => {
            large_create_styled(parts, "0_12_0", 5.364);
            for side in [-3.0, -2.0, -1.0, 1.0, 2.0, 3.0] {
                parts.shaft_z(-0.5, 0.25, -0.5 + side * -1.7);
            }
            for side in [-1.0, 1.0] {
                parts
                    .at(FULL_BLIND_WHEELS, 0.0, 0.0, side * 0.8733)
                    .at(SEMI_BLIND_WHEELS, 0.0, 0.0, side * 2.62)
                    .at(LARGE_WHEELS, 0.0, 1.0, side * 4.3665);
            }
            for side in -3..3 {
                parts.at(PIN, 0.0, 1.25, 0.8733 + side as f32 * 1.74657);
            }
        }
        ("wide_default", Size::Small) => {
            parts
                .shaft_z(-0.5, 0.375, 0.5)
                .shaft_z(-0.5, 0.375, -1.5)
                .at("railways:block/bogey/wide/default/frame", 0.0, 0.3125, 0.0)
                .at(WIDE_WHEELS, 0.0, 0.875, 1.5)
                .at(WIDE_WHEELS, 0.0, 0.875, -1.5);
        }
        ("wide_default", Size::Large) => {
            wide_secondary_shafts(parts.middle_shafts(0.25));
            parts
                .at("railways:block/bogey/wide/scotch_yoke/frame", 0.0, 0.0, 0.0)
                .at("railways:block/bogey/wide/scotch_yoke/belt", 0.0, 0.0, 0.0)
                .at(
                    "railways:block/bogey/wide/scotch_yoke/pistons",
                    0.0,
                    1.0,
                    0.0,
                )
                .at(
                    "railways:block/bogey/wide/scotch_yoke/wheels",
                    0.0,
                    1.0,
                    0.0,
                )
                .at("railways:block/bogey/wide/scotch_yoke/pins", 0.0, 1.25, 0.0);
        }
        ("wide_comically_large", Size::Large) => {
            wide_secondary_shafts(parts.middle_shafts(0.25));
            parts
                .at(
                    "railways:block/bogey/wide/comically_large/frame",
                    0.0,
                    0.25,
                    0.0,
                )
                .at(
                    "railways:block/bogey/wide/comically_large/pistons",
                    0.0,
                    1.5,
                    0.0,
                )
                .at(
                    "railways:block/bogey/wide/comically_large/wheels",
                    0.0,
                    1.5,
                    0.0,
                )
                .at(
                    "railways:block/bogey/wide/comically_large/pins",
                    0.0,
                    1.5 + 0.5625,
                    0.0,
                );
        }
        ("narrow_default", Size::Small) => {
            parts
                .at(SHAFT_HALF, -0.5, 0.0625, -1.125)
                .at(SHAFT_HALF, -0.5, 0.0625, -1.125 + 0.75)
                .at(
                    "railways:block/bogey/narrow/default_small/frame",
                    0.0,
                    0.3125,
                    0.0,
                )
                .at(NARROW_WHEELS, 0.0, 0.6875, 0.625)
                .at(NARROW_WHEELS, 0.0, 0.6875, -0.625);
        }
        ("narrow_default", Size::Large) => {
            parts
                .middle_shafts(0.0625)
                .shaft_x(-0.5, 0.375, 0.375)
                .shaft_x(-0.5, 0.375, 0.375 - 1.75)
                .at(
                    "railways:block/bogey/narrow/default_scotch/frame",
                    0.0,
                    0.3125,
                    0.0,
                )
                .at(
                    "railways:block/bogey/narrow/default_scotch/pistons",
                    0.0,
                    0.3125,
                    0.0,
                )
                .at(NARROW_SCOTCH_WHEELS, 0.0, 0.875, 0.0)
                .at(NARROW_SCOTCH_PINS, 0.0, 1.125, 0.0);
        }
        ("narrow_double_scotch", Size::Large) => {
            parts
                .shaft_z(-0.5, 0.0625, 0.4375)
                .shaft_z(-0.5, 0.0625, 0.4375 - 1.875)
                .shaft_x(-0.5, 0.375, 1.125)
                .shaft_x(-0.5, 0.375, 1.125 - 3.25)
                .at(
                    "railways:block/bogey/narrow/double_scotch/frame",
                    0.0,
                    0.3125,
                    0.0,
                )
                .at(
                    "railways:block/bogey/narrow/double_scotch/pistons",
                    0.0,
                    0.875,
                    0.0,
                );
            for side in [-1.0, 1.0] {
                parts.at(NARROW_SCOTCH_WHEELS, 0.0, 0.875, side * 0.75).at(
                    NARROW_SCOTCH_PINS,
                    0.0,
                    1.125,
                    side * 0.75,
                );
            }
        }
        ("handcar", Size::Small) => handcar(parts),
        ("monobogey", Size::Small) => monobogey(parts, upside_down),
        ("invisible" | "invisible_monobogey", Size::Small) => {}
        _ => return false,
    }
    true
}

fn rails_frame(style: &str) -> &'static str {
    match style {
        "singleaxle" => "railways:block/bogey/singleaxle/frame",
        "leafspring" => "railways:block/bogey/leafspring/frame",
        "coilspring" => "railways:block/bogey/coilspring/frame",
        "archbar" => "railways:block/bogey/archbar/frame",
        "blomberg" => "railways:block/bogey/blomberg/frame",
        "freight" => "railways:block/bogey/freight/frame",
        "y25" => "railways:block/bogey/y25/frame",
        "passenger" => "railways:block/bogey/passenger/frame",
        "modern" => "railways:block/bogey/modern/frame",
        "heavyweight" => "railways:block/bogey/heavyweight/frame",
        _ => "railways:block/bogey/radial/frame",
    }
}

fn medium_frame(kind: &str) -> &'static str {
    match kind {
        "standard" => "railways:block/bogey/medium/standard/frame",
        "single_wheel" => "railways:block/bogey/medium/single_wheel/frame",
        "2_0_2_trailing" => "railways:block/bogey/medium/2_0_2_trailing/frame",
        "4_0_4_trailing" => "railways:block/bogey/medium/4_0_4_trailing/frame",
        "triple_wheel" => "railways:block/bogey/medium/triple_wheel/frame",
        "6_0_6_trailing" => "railways:block/bogey/medium/6_0_6_trailing/frame",
        "6_0_6_tender" => "railways:block/bogey/medium/6_0_6_tender/frame",
        "quadruple_wheel" => "railways:block/bogey/medium/quadruple_wheel/frame",
        "8_0_8_tender" => "railways:block/bogey/medium/8_0_8_tender/frame",
        "quintuple_wheel" => "railways:block/bogey/medium/quintuple_wheel/frame",
        _ => "railways:block/bogey/medium/10_0_10_tender/frame",
    }
}

/// Two wheel sets a block before and behind the middle; `wheel_y` is where their axles sit.
fn double_axle<'a>(
    parts: &'a mut Parts,
    frame: &'static str,
    wheels: &'static str,
    wheel_y: f32,
) -> &'a mut Parts {
    parts
        .at(frame, 0.0, 0.0, 0.0)
        .at(wheels, 0.0, wheel_y, 1.0)
        .at(wheels, 0.0, wheel_y, -1.0)
}

fn triple_axle(parts: &mut Parts, frame: &'static str, wheels: &'static str, wheel_y: f32) {
    parts
        .shaft_z(-0.5, 0.25, 0.5)
        .shaft_z(-0.5, 0.25, -1.5)
        .at(frame, 0.0, 0.0, 0.0);
    for side in -1..=1 {
        parts.at(wheels, 0.0, wheel_y, side as f32 * 1.5);
    }
}

/// The frame, the piston and the two shafts across of Rails' large Create styled bogeys, which sit `reach` before and behind the middle.
fn large_create_styled(parts: &mut Parts, kind: &str, reach: f32) {
    let (frame, piston) = match kind {
        "0_4_0" => (
            "railways:block/bogey/large/create_styled_0_4_0/frame/frame",
            "railways:block/bogey/large/create_styled_0_4_0/piston/piston",
        ),
        "0_6_0" => (
            "railways:block/bogey/large/create_styled_0_6_0/frame/frame",
            "railways:block/bogey/large/create_styled_0_6_0/piston/piston",
        ),
        "0_8_0" => (
            "railways:block/bogey/large/create_styled_0_8_0/frame/frame",
            "railways:block/bogey/large/create_styled_0_8_0/piston/piston",
        ),
        "0_10_0" => (
            "railways:block/bogey/large/create_styled_0_10_0/frame/frame",
            "railways:block/bogey/large/create_styled_0_10_0/piston/piston",
        ),
        _ => (
            "railways:block/bogey/large/create_styled_0_12_0/frame/frame",
            "railways:block/bogey/large/create_styled_0_12_0/piston/piston",
        ),
    };
    parts
        .shaft_x(-0.5, 0.25, -0.5 - reach)
        .shaft_x(-0.5, 0.25, -0.5 + reach)
        .at(frame, 0.0, 0.0, 0.0)
        .at(piston, 0.0, 0.0, 0.0);
}

fn wide_secondary_shafts(parts: &mut Parts) {
    for along in [0.0, 1.0] {
        for side in [0.0, 1.0] {
            parts.shaft_x(-1.0 + side, 0.25, 0.625 - along * 2.25);
        }
    }
}

/// Rails' handcar with its wheels at rest: the handle and the coupling rod follow from the crank by the same two-arm reach Rails works out.
fn handcar(parts: &mut Parts) {
    let crank = 0.1875 * std::f32::consts::SQRT_2;
    let (sin, cos) = (-22.5f32).to_radians().sin_cos();
    let coupling = [0.109375, 0.75 + crank * cos, -0.21875 + crank * sin];
    let top = (0.0, 2.4375);
    let bottom = (coupling[2], coupling[1]);
    let joint = joint_offset(top, bottom, 0.875, 1.125);
    let hinge = (joint.0 + bottom.0, joint.1 + bottom.1);
    let coupling_angle = joint.1.atan2(joint.0);
    let handle_angle = (hinge.1 - top.1).atan2(hinge.0 - top.0);
    parts
        .at("railways:block/bogey/handcar/frame", 0.0, 0.3125, 0.0)
        .pose(
            "railways:block/bogey/handcar/handle",
            Pose::IDENTITY
                .translate(0.0, 2.4375, 0.0)
                .rotate_z(180.0)
                .rotate_x((handle_angle - 57.5f32.to_radians()).to_degrees())
                .translate(0.0, -2.125, 0.0),
        )
        .pose(
            "railways:block/bogey/handcar/coupling",
            Pose::IDENTITY
                .translate(coupling[0], coupling[1], coupling[2])
                .rotate_x(-(coupling_angle - std::f32::consts::FRAC_PI_2).to_degrees()),
        )
        .pose(
            "railways:block/bogey/handcar/large_cog",
            Pose::IDENTITY
                .translate(-0.5, 0.75, -0.21875)
                .rotate_x(22.5)
                .rotate_z(90.0)
                .translate(0.0, -0.4375, 0.0),
        )
        .pose(
            "railways:block/bogey/handcar/small_cog",
            Pose::IDENTITY
                .translate(-0.5, 0.75, -1.0)
                .rotate_z(90.0)
                .translate(0.0, -0.4375, 0.0),
        )
        .at("railways:block/bogey/handcar/wheels", 0.0, 0.0, 1.0)
        .at("railways:block/bogey/handcar/wheels", 0.0, 0.0, -1.0);
}

/// Where the joint of two arms sits from their lower end, the upper arm `upper` long from `top`, the lower `lower` long from `bottom`, as Rails' `DoubleArmIK` places it.
fn joint_offset(top: (f32, f32), bottom: (f32, f32), upper: f32, lower: f32) -> (f32, f32) {
    let (dx, dy) = (top.0 - bottom.0, top.1 - bottom.1);
    let reach = dx.hypot(dy);
    let y = (lower * lower + reach * reach - upper * upper) / (2.0 * reach);
    let x = (lower * lower - y * y).sqrt();
    let alpha = dx.atan2(dy);
    let theta = y.atan2(-x) - alpha;
    let r = x.hypot(y);
    (r * theta.cos(), r * theta.sin())
}

fn monobogey(parts: &mut Parts, upside_down: bool) {
    let frame = if upside_down {
        Pose::IDENTITY.rotate_z(180.0).translate(0.0, -3.0, 0.0)
    } else {
        Pose::IDENTITY
    };
    parts.pose("railways:block/bogey/monorail/frame", frame);
    let lift = if upside_down { 2.0 } else { 0.0 };
    for left in [true, false] {
        for front in [1.0, -1.0] {
            let shaft = Pose::IDENTITY
                .translate(
                    if left { -1.3125 } else { 0.3125 },
                    lift,
                    -0.5 + front * 0.5,
                )
                .center()
                .rotate_x(90.0)
                .uncenter();
            let wheel = Pose::IDENTITY
                .translate(if left { -0.8125 } else { 0.8125 }, lift, front)
                .translate(0.8125, 0.0, 1.0);
            parts
                .pose(SHAFT, shaft)
                .pose("railways:block/bogey/monorail/wheel", wheel);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn properties(axis: &str) -> BTreeMap<String, String> {
        [("axis".to_owned(), axis.to_owned())].into()
    }

    fn origin_of(parts: &[(&str, Pose)], model: &str) -> Vec<[f32; 3]> {
        parts
            .iter()
            .filter(|(found, _)| *found == model)
            .map(|(_, pose)| pose.apply([0.0; 3]))
            .collect()
    }

    fn near(found: [f32; 3], wanted: [f32; 3]) {
        for (found, wanted) in found.iter().zip(wanted) {
            assert!((found - wanted).abs() < 1e-4, "{found} != {wanted}");
        }
    }

    #[test]
    fn a_small_bogey_hangs_its_wheels_below_its_block_and_turns_with_its_axis() {
        let along_z = parts("create:small_bogey", &properties("z"), None);
        assert_eq!(along_z.len(), 5);
        let wheels = origin_of(&along_z, SMALL_WHEELS);
        near(wheels[0], [0.5, 0.5 + DROP + 0.75, 1.5]);
        near(wheels[1], [0.5, 0.5 + DROP + 0.75, -0.5]);
        let along_x = parts("create:small_bogey", &properties("x"), None);
        let wheels = origin_of(&along_x, SMALL_WHEELS);
        near(wheels[0], [1.5, 0.5 + DROP + 0.75, 0.5]);
    }

    #[test]
    fn the_style_in_the_data_picks_the_parts_and_an_unknown_one_falls_back() {
        let blomberg = Bogey {
            style: Some("railways:blomberg".to_owned()),
            ..Bogey::default()
        };
        let drawn = parts(
            "railways:doubleaxle_bogey",
            &properties("z"),
            Some(&blomberg),
        );
        assert_eq!(
            origin_of(&drawn, "railways:block/bogey/blomberg/frame").len(),
            1
        );
        assert_eq!(origin_of(&drawn, SMALL_WHEELS).len(), 2);
        assert_eq!(origin_of(&drawn, SHAFT).len(), 2);
        let unknown = Bogey {
            style: Some("othermod:fancy".to_owned()),
            ..Bogey::default()
        };
        let drawn = parts(
            "railways:doubleaxle_bogey",
            &properties("z"),
            Some(&unknown),
        );
        assert_eq!(
            origin_of(&drawn, "railways:block/bogey/passenger/frame").len(),
            1
        );
        let wrong_size = Bogey {
            style: Some("railways:large_create_style_0_4_0".to_owned()),
            ..Bogey::default()
        };
        let drawn = parts(
            "railways:doubleaxle_bogey",
            &properties("z"),
            Some(&wrong_size),
        );
        assert_eq!(
            origin_of(&drawn, "railways:block/bogey/passenger/frame").len(),
            1
        );
    }

    #[test]
    fn a_bogey_of_another_mod_is_drawn_as_create_standard_one() {
        let theirs = Bogey {
            style: Some("othermod:fancy".to_owned()),
            ..Bogey::default()
        };
        let small = parts("othermod:fancy_bogey", &properties("z"), Some(&theirs));
        assert_eq!(origin_of(&small, FRAME).len(), 1);
        assert_eq!(origin_of(&small, SMALL_WHEELS).len(), 2);
        let large = parts(
            "othermod:fancy_large_bogey",
            &properties("z"),
            Some(&theirs),
        );
        assert_eq!(origin_of(&large, DRIVE).len(), 1);
        assert_eq!(origin_of(&large, LARGE_WHEELS).len(), 1);
        for small_name in ["largemod:fancy_bogey", "othermod:enlarged_bogey"] {
            let small = parts(small_name, &properties("z"), Some(&theirs));
            assert_eq!(origin_of(&small, FRAME).len(), 1, "{small_name}");
        }
        assert!(parts("othermod:fancy_bogey", &properties("z"), None).is_empty());
    }

    #[test]
    fn a_blocks_and_bogies_bogey_hangs_its_own_parts_below_its_block() {
        let walschaerts = Bogey {
            style: Some("create_bb:triple_axle_walschaerts_short".to_owned()),
            ..Bogey::default()
        };
        let drawn = parts("create_bb:l_060_rot", &properties("x"), Some(&walschaerts));
        let frame = origin_of(&drawn, "create_bb:block/bogie/large/l6sw/frame");
        near(frame[0], [0.5, 0.5 + DROP, 0.5]);
        assert_eq!(origin_of(&drawn, FRAME).len(), 0);
        let turned = Bogey {
            is_forwards: true,
            ..walschaerts.clone()
        };
        let backwards = parts("create_bb:l_060_rot", &properties("z"), Some(&turned));
        let corner = backwards
            .iter()
            .find(|(model, _)| *model == "create_bb:block/bogie/large/l6sw/frame")
            .map(|(_, pose)| pose.apply([1.0, 0.0, 0.0]))
            .unwrap();
        near(corner, [0.5 - FRAME_SCALE, 0.5 + DROP, 0.5]);
        let yoke = Bogey {
            style: Some("create_bb:single_axle_scotch_yoke".to_owned()),
            ..Bogey::default()
        };
        let standard = parts("create_bb:l_020", &properties("z"), Some(&yoke));
        assert_eq!(origin_of(&standard, LARGE_WHEELS).len(), 1);
        let default = parts("create_bb:s_060_trailing", &properties("z"), None);
        assert_eq!(
            origin_of(&default, "create_bb:block/bogie/small/t6/frame").len(),
            1
        );
    }

    #[test]
    fn every_block_draws_its_default_style_and_other_blocks_nothing() {
        for (block, ..) in BLOCKS {
            let drawn = parts(block, &properties("z"), None);
            let invisible = block.contains("invisible");
            assert_eq!(drawn.is_empty(), invisible, "{block}");
        }
        assert!(parts("create:shaft", &properties("z"), None).is_empty());
    }

    #[test]
    fn an_upside_down_monobogey_turns_its_frame_over() {
        let up = Bogey {
            upside_down: true,
            ..Bogey::default()
        };
        let drawn = parts("railways:mono_bogey", &properties("z"), Some(&up));
        let frame = origin_of(&drawn, "railways:block/bogey/monorail/frame");
        near(frame[0], [0.5, 0.5 + DROP + 3.0, 0.5]);
        assert_eq!(origin_of(&drawn, SHAFT).len(), 4);
    }

    #[test]
    fn the_monobogey_wheels_sit_on_both_sides_of_the_rail_before_and_behind() {
        let middle = [-0.8125, 0.5, -1.0];
        let drawn = parts("railways:mono_bogey", &properties("z"), None);
        let mut wheels: Vec<[f32; 3]> = drawn
            .iter()
            .filter(|(model, _)| *model == "railways:block/bogey/monorail/wheel")
            .map(|(_, pose)| pose.apply(middle))
            .collect();
        wheels.sort_by(|a, b| a.partial_cmp(b).unwrap());
        let y = 0.5 + DROP + 0.5;
        for (found, wanted) in wheels.into_iter().zip([
            [0.5 - 0.8125, y, -0.5],
            [0.5 - 0.8125, y, 1.5],
            [0.5 + 0.8125, y, -0.5],
            [0.5 + 0.8125, y, 1.5],
        ]) {
            near(found, wanted);
        }
    }

    #[test]
    fn the_handcar_handle_reaches_the_crank_without_a_number_that_is_not_one() {
        let drawn = parts("railways:handcar", &properties("z"), None);
        assert_eq!(drawn.len(), 7);
        for (model, pose) in drawn {
            assert!(pose.columns().iter().all(|n| n.is_finite()), "{model}");
        }
    }
}
