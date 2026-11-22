use crate::{
    bogeys::Size,
    ids::{SHAFT_MODEL, SMALL_WHEELS_MODEL},
    pose::Pose,
};

macro_rules! bb {
    ($path:literal) => {
        concat!("create_bb:block/bogie/", $path)
    };
}

macro_rules! rod {
    ($kind:ident, $folder:literal, $name:literal) => {
        (
            $crate::blocks_bogies::Rod::$kind,
            concat!("create_bb:block/bogie/", $folder, "/right_", $name),
            concat!("create_bb:block/bogie/", $folder, "/left_", $name),
        )
    };
}

macro_rules! drive_rods {
    ($connecting:literal, $main:literal, $shared:literal) => {
        &[
            rod!(Connecting, $connecting, "c_rod"),
            rod!(Main, $main, "m_rod"),
            rod!(Piston, $shared, "p_rod_g"),
        ]
    };
}

macro_rules! walschaerts_rods {
    ($connecting:literal, $own:literal, $shared:literal) => {
        &[
            rod!(Connecting, $connecting, "c_rod"),
            rod!(Main, $own, "m_rod"),
            rod!(Piston, $shared, "p_rod_w"),
            rod!(Radius, $own, "r_rod"),
            rod!(ExpansionLink, $shared, "e_link"),
            rod!(Eccentric, $own, "e_rod"),
            rod!(CombinationLever, $shared, "c_lever"),
            rod!(UnionLink, $shared, "u_link"),
            rod!(ValveStem, $shared, "v_stem"),
        ]
    };
}

mod styles;

use styles::{BLOCKS, RENDERERS};

const NAMESPACE: &str = "create_bb:";
const FRAME_SCALE: f32 = 1.0 - 1.0 / 512.0;
const CREATE_STANDARD: [(&str, Size, Size); 1] =
    [("single_axle_scotch_yoke", Size::Small, Size::Large)];

/// What Blocks & Bogies draws for one of its bogey blocks.
#[derive(Debug, PartialEq)]
pub(crate) enum Drawn {
    /// Its own parts, in the bogey's space.
    Parts(Vec<(&'static str, Pose)>),
    /// Create's standard bogey of a size, which one style reuses.
    CreateStandard(Size),
}

#[derive(Clone, Copy)]
enum Axis {
    X,
    Z,
}

#[derive(Clone, Copy)]
struct Piece {
    model: &'static str,
    shaft: Option<Axis>,
    at: [i16; 3],
    back: [i16; 3],
    turns: bool,
    scaled: bool,
    mirrored: bool,
}

const fn piece(model: &'static str, x: i16, y: i16, z: i16) -> Piece {
    Piece {
        model,
        shaft: None,
        at: [x, y, z],
        back: [x, y, z],
        turns: false,
        scaled: false,
        mirrored: false,
    }
}

const fn shaft_x(x: i16, y: i16, z: i16) -> Piece {
    Piece {
        shaft: Some(Axis::X),
        ..piece(SHAFT_MODEL, x, y, z)
    }
}

const fn shaft_z(x: i16, y: i16, z: i16) -> Piece {
    Piece {
        shaft: Some(Axis::Z),
        ..piece(SHAFT_MODEL, x, y, z)
    }
}

impl Piece {
    const fn turns(self) -> Self {
        Self {
            turns: true,
            ..self
        }
    }

    const fn scaled(self) -> Self {
        Self {
            scaled: true,
            ..self
        }
    }

    const fn mirrored(self) -> Self {
        Self {
            mirrored: true,
            ..self
        }
    }

    const fn back(self, x: i16, y: i16, z: i16) -> Self {
        Self {
            back: [x, y, z],
            ..self
        }
    }

    fn place(&self, forwards: bool, parts: &mut Vec<(&'static str, Pose)>) {
        let [x, y, z] =
            if forwards { self.at } else { self.back }.map(|value| f32::from(value) / 16.0);
        let sides: &[f32] = if self.mirrored { &[1.0, -1.0] } else { &[1.0] };
        for side in sides {
            let at = Pose::IDENTITY.translate(x, y, z * side);
            let pose = match self.shaft {
                Some(Axis::Z) => at.rotate_x(90.0).uncenter(),
                Some(Axis::X) => at.rotate_z(-90.0).uncenter(),
                None => {
                    let turned = if self.turns && !forwards {
                        at.rotate_y(180.0)
                    } else {
                        at
                    };
                    if self.scaled {
                        turned.scale(FRAME_SCALE)
                    } else {
                        turned
                    }
                }
            };
            parts.push((self.model, pose));
        }
    }
}

struct Renderer {
    style: &'static str,
    size: Size,
    pieces: &'static [Piece],
    shafts: &'static [Piece],
    gear: Option<Gear>,
}

impl Renderer {
    fn place(&self, forwards: bool) -> Vec<(&'static str, Pose)> {
        let mut parts = Vec::new();
        for piece in self.pieces.iter().chain(self.shafts) {
            piece.place(forwards, &mut parts);
        }
        if let Some(gear) = &self.gear {
            gear.place(forwards, &mut parts);
        }
        parts
    }
}

struct Gear {
    params: Params,
    rods: &'static [(Rod, &'static str, &'static str)],
}

#[derive(Debug, Clone, Copy)]
enum Rod {
    Connecting,
    Main,
    Piston,
    Radius,
    ExpansionLink,
    Eccentric,
    CombinationLever,
    UnionLink,
    ValveStem,
}

#[derive(Debug, Clone, Copy)]
struct Params {
    eccentric_rod: f32,
    expansion_link: f32,
    eccentric_crank_radius: f32,
    expansion_link_x: f32,
    expansion_link_y: f32,
    radius_connect: f32,
    main_crank_radius: f32,
    main_rod_length: f32,
    radius_rod: f32,
    combination_lever_upper: f32,
    combination_lever_lower: f32,
    union_link: f32,
    drop_link: f32,
    valve_y: f32,
    y_offset: f32,
    x_offset: f32,
}

impl Params {
    const fn sixteenths(values: [i16; 18]) -> Self {
        let [eccentric_rod, expansion_link, eccentric_crank_radius, expansion_link_x, expansion_link_y, radius_connect, main_crank_radius, main_rod_length, radius_rod, _combination_lever, combination_lever_upper, combination_lever_lower, union_link, drop_link, valve_y, _piston_distance, y_offset, x_offset] =
            values;
        Self {
            eccentric_rod: eccentric_rod as f32 / 16.0,
            expansion_link: expansion_link as f32 / 16.0,
            eccentric_crank_radius: eccentric_crank_radius as f32 / 16.0,
            expansion_link_x: expansion_link_x as f32 / 16.0,
            expansion_link_y: expansion_link_y as f32 / 16.0,
            radius_connect: radius_connect as f32 / 16.0,
            main_crank_radius: main_crank_radius as f32 / 16.0,
            main_rod_length: main_rod_length as f32 / 16.0,
            radius_rod: radius_rod as f32 / 16.0,
            combination_lever_upper: combination_lever_upper as f32 / 16.0,
            combination_lever_lower: combination_lever_lower as f32 / 16.0,
            union_link: union_link as f32 / 16.0,
            drop_link: drop_link as f32 / 16.0,
            valve_y: valve_y as f32 / 16.0,
            y_offset: y_offset as f32 / 16.0,
            x_offset: x_offset as f32 / 16.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Point {
    x: f32,
    y: f32,
}

impl Point {
    fn distance(self, other: Point) -> f32 {
        ((self.x - other.x).powi(2) + (self.y - other.y).powi(2)).sqrt()
    }

    fn angle_from(self, other: Point) -> f32 {
        (self.y - other.y).atan2(self.x - other.x)
    }

    fn toward(self, toward: Point, along: f32) -> Point {
        let ratio = along / toward.distance(self);
        Point {
            x: self.x + ratio * (toward.x - self.x),
            y: self.y + ratio * (toward.y - self.y),
        }
    }
}

fn intersection(
    first: Point,
    first_radius: f32,
    second: Point,
    second_radius: f32,
    upper: bool,
) -> Point {
    let distance = second.distance(first);
    let distance_squared = distance * distance;
    let first_squared = first_radius * first_radius;
    let x_offset =
        (distance_squared - second_radius * second_radius + first_squared) / (2.0 * distance);
    let y_offset = if upper { -1.0 } else { 1.0 }
        * (1.0 / (2.0 * distance))
        * (4.0 * distance_squared * first_squared
            - (distance_squared - second_radius * second_radius + first_squared).powi(2))
        .sqrt();
    let (sin, cos) = second.angle_from(first).sin_cos();
    Point {
        x: cos * x_offset - sin * y_offset + first.x,
        y: sin * x_offset + cos * y_offset + first.y,
    }
}

fn x_intersection(point: Point, radius: f32, target_y: f32, upper: bool) -> Point {
    let x_offset = (radius * radius - (point.y - target_y).powi(2)).sqrt();
    Point {
        x: point.x + if upper { x_offset } else { -x_offset },
        y: target_y,
    }
}

struct Solved {
    main_rod_end: f32,
    eccentric_end: Point,
    radius_start: Point,
    union_start: f32,
    valve: f32,
    main_rod_angle: f32,
    eccentric_angle: f32,
    link_angle: f32,
    union_angle: f32,
    radius_angle: f32,
    lever_angle: f32,
}

fn solve(wheel_angle: f32, params: &Params) -> Solved {
    let main = wheel_angle.to_radians();
    let eccentric = -(wheel_angle + 90.0).to_radians();
    let eccentric_crank = Point {
        x: params.eccentric_crank_radius * eccentric.sin(),
        y: params.eccentric_crank_radius * eccentric.cos(),
    };
    let main_crank = Point {
        x: params.main_crank_radius * main.sin(),
        y: params.main_crank_radius * main.cos(),
    };
    let main_rod_end = x_intersection(main_crank, params.main_rod_length, 0.0, false);
    let link_pivot = Point {
        x: params.expansion_link_x,
        y: params.expansion_link_y,
    };
    let eccentric_end = intersection(
        eccentric_crank,
        params.eccentric_rod,
        link_pivot,
        params.expansion_link,
        true,
    );
    let union_start = Point {
        x: -main_rod_end.x,
        y: main_rod_end.y - params.drop_link,
    };
    let radius_start = link_pivot.toward(eccentric_end, params.radius_connect);
    let valve_start = x_intersection(
        Point {
            x: params.expansion_link_x,
            y: params.radius_connect,
        },
        params.radius_rod,
        params.valve_y,
        true,
    );
    let gap = |x: f32| {
        let valve = Point {
            x,
            y: params.valve_y,
        };
        let union_end = intersection(
            union_start,
            params.union_link,
            valve,
            params.combination_lever_lower,
            true,
        );
        let radius_end = intersection(
            radius_start,
            params.radius_rod,
            valve,
            params.combination_lever_upper,
            false,
        );
        let lever_end = valve.toward(union_end, -params.combination_lever_upper);
        radius_end.distance(lever_end)
    };
    let mut left = valve_start.x - params.combination_lever_upper;
    let mut right = valve_start.x + params.combination_lever_upper;
    let mut best = valve_start.x;
    let mut least = f32::MAX;
    for _ in 0..10 {
        let left_x = (2.0 * left + right) / 3.0;
        let right_x = (left + 2.0 * right) / 3.0;
        let (left_gap, right_gap) = (gap(left_x), gap(right_x));
        if left_gap < right_gap {
            right = right_x;
            if left_gap < least {
                least = left_gap;
                best = left_x;
            }
        } else {
            left = left_x;
            if right_gap < least {
                least = right_gap;
                best = right_x;
            }
        }
    }
    let valve = Point {
        x: best,
        y: params.valve_y,
    };
    let union_end = intersection(
        union_start,
        params.union_link,
        valve,
        params.combination_lever_lower,
        true,
    );
    let radius_end = intersection(
        radius_start,
        params.radius_rod,
        valve,
        params.combination_lever_upper,
        false,
    );
    let pi = std::f32::consts::PI;
    Solved {
        main_rod_end: main_rod_end.x,
        eccentric_end,
        radius_start,
        union_start: union_start.x,
        valve: best,
        main_rod_angle: pi - main_rod_end.angle_from(main_crank),
        eccentric_angle: eccentric_end.angle_from(eccentric_crank),
        link_angle: pi / 2.0 + eccentric_end.angle_from(link_pivot),
        union_angle: pi + union_start.angle_from(union_end),
        radius_angle: pi + radius_start.angle_from(radius_end),
        lever_angle: -pi / 2.0 + valve.angle_from(union_end),
    }
}

impl Gear {
    fn place(&self, forwards: bool, parts: &mut Vec<(&'static str, Pose)>) {
        let base = if forwards {
            Pose::IDENTITY
        } else {
            Pose::IDENTITY.rotate_y(180.0)
        };
        let p = &self.params;
        for side in 0..2u8 {
            let angle = f32::from(side) * 90.0;
            let solved = solve(angle, p);
            for (rod, right, left) in self.rods {
                let model = if side == 0 { right } else { left };
                let pose = match rod {
                    Rod::Connecting => base
                        .translate(0.0, p.y_offset, 0.0)
                        .rotate_x(angle)
                        .translate(0.0, p.main_crank_radius, 0.0)
                        .rotate_x(-angle),
                    Rod::Main => base
                        .translate(0.0, p.y_offset, solved.main_rod_end + p.x_offset)
                        .rotate_x(solved.main_rod_angle.to_degrees()),
                    Rod::Piston => base.translate(0.0, 0.0, solved.main_rod_end + p.x_offset),
                    Rod::ExpansionLink => base
                        .translate(
                            0.0,
                            p.expansion_link_y + p.y_offset,
                            -p.expansion_link_x + p.x_offset,
                        )
                        .rotate_x(solved.link_angle.to_degrees()),
                    Rod::Eccentric => base
                        .translate(
                            0.0,
                            solved.eccentric_end.y + p.y_offset,
                            -solved.eccentric_end.x + p.x_offset,
                        )
                        .rotate_x(solved.eccentric_angle.to_degrees()),
                    Rod::Radius => base
                        .translate(
                            0.0,
                            solved.radius_start.y + p.y_offset,
                            -solved.radius_start.x + p.x_offset,
                        )
                        .rotate_x(solved.radius_angle.to_degrees()),
                    Rod::UnionLink => base
                        .translate(
                            0.0,
                            p.y_offset - p.drop_link,
                            -solved.union_start + p.x_offset,
                        )
                        .rotate_x(solved.union_angle.to_degrees()),
                    Rod::CombinationLever => base
                        .translate(0.0, p.valve_y + p.y_offset, -solved.valve + p.x_offset)
                        .rotate_x(solved.lever_angle.to_degrees()),
                    Rod::ValveStem => base.translate(0.0, 0.0, -solved.valve + p.x_offset),
                };
                parts.push((model, pose));
            }
        }
    }
}

/// Which way a Blocks & Bogies bogey faces, from its data's `IsForwards` and `AssemblyDirection` (north when it names none), as its renderers read them.
pub(crate) fn faces_forwards(is_forwards: bool, assembly_direction: Option<&str>) -> bool {
    let positive = matches!(
        assembly_direction.unwrap_or("NORTH"),
        "NORTH" | "WEST" | "UP"
    );
    positive != is_forwards
}

/// What a Blocks & Bogies block draws for a style, or `None` when the block is not one of its bogeys. A style without a renderer for the block's size, or none at all, falls back to the block's own.
pub(crate) fn parts(block: &str, style: Option<&str>, forwards: bool) -> Option<Drawn> {
    let path = block.strip_prefix(NAMESPACE)?;
    let (_, size, default) = BLOCKS.iter().find(|(id, ..)| *id == path)?;
    let renderer_of = |style: &str| {
        if let Some((.., standard)) = CREATE_STANDARD
            .iter()
            .find(|(name, of, _)| *name == style && of == size)
        {
            return Some(Err(*standard));
        }
        RENDERERS
            .into_iter()
            .flatten()
            .find(|renderer| renderer.style == style && renderer.size == *size)
            .map(Ok)
    };
    let chosen = style
        .and_then(|style| style.strip_prefix(NAMESPACE))
        .and_then(renderer_of)
        .or_else(|| renderer_of(default))?;
    let renderer = match chosen {
        Ok(renderer) => renderer,
        Err(standard) => return Some(Drawn::CreateStandard(standard)),
    };
    Some(Drawn::Parts(renderer.place(forwards)))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn drawn(block: &str, style: Option<&str>, forwards: bool) -> Vec<(&'static str, Pose)> {
        match parts(block, style, forwards) {
            Some(Drawn::Parts(parts)) => parts,
            other => panic!("{block} {style:?}: {other:?}"),
        }
    }

    fn near(found: [f32; 3], wanted: [f32; 3]) {
        for (found, wanted) in found.iter().zip(wanted) {
            assert!((found - wanted).abs() < 1e-3, "{found:?} != {wanted:?}");
        }
    }

    const GOLDEN: &str = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/blocks_bogies/golden.jsonl"
    );
    const SHAFT_ALONG: &str = "block create:shaft#axis=";

    fn size_named(name: &str) -> Size {
        match name {
            "SMALL" => Size::Small,
            _ => Size::Large,
        }
    }

    #[test]
    fn every_renderer_places_its_parts_where_the_mod_does() {
        let path = std::env::var("BLOCKS_BOGIES_GOLDEN").unwrap_or_else(|_| GOLDEN.to_owned());
        let text = std::fs::read_to_string(path).unwrap();
        let mut checked = Vec::new();
        for line in text.lines() {
            let row: serde_json::Value = serde_json::from_str(line).unwrap();
            let style = row["style"]
                .as_str()
                .unwrap()
                .strip_prefix(NAMESPACE)
                .unwrap();
            let size = size_named(row["size"].as_str().unwrap());
            let Some(renderer) = RENDERERS
                .into_iter()
                .flatten()
                .find(|renderer| renderer.style == style && renderer.size == size)
            else {
                assert!(
                    CREATE_STANDARD
                        .iter()
                        .any(|(name, of, _)| *name == style && *of == size),
                    "{style} {size:?} is not in the table"
                );
                continue;
            };
            let forwards = row["forwards"].as_bool().unwrap();
            let ours = renderer.place(forwards);
            let theirs = row["parts"].as_array().unwrap();
            assert_eq!(ours.len(), theirs.len(), "{style} {size:?} {forwards}");
            let mut used = vec![false; ours.len()];
            for part in theirs {
                let part = part.as_array().unwrap();
                let name = part[0].as_str().unwrap();
                let numbers: Vec<f32> = part[1..]
                    .iter()
                    .map(|n| n.as_f64().unwrap() as f32)
                    .collect();
                let found = ours.iter().enumerate().position(|(index, (model, pose))| {
                    if used[index] {
                        return false;
                    }
                    if let Some(axis) = name.strip_prefix(SHAFT_ALONG) {
                        let center = pose.apply([0.5, 0.5, 0.5]);
                        let end = pose.apply([0.5, 1.0, 0.5]);
                        let along = match axis {
                            "x" => (end[0] - center[0]).abs(),
                            _ => (end[2] - center[2]).abs(),
                        };
                        *model == SHAFT_MODEL
                            && (0..3).all(|at| (center[at] - numbers[12 + at] - 0.5).abs() < 1e-3)
                            && (along - 0.5).abs() < 1e-3
                    } else {
                        *model == name
                            && pose
                                .columns()
                                .iter()
                                .zip(&numbers)
                                .all(|(ours, theirs)| (ours - theirs).abs() < 2e-3)
                    }
                });
                let Some(found) = found else {
                    panic!("{style} {size:?} forwards {forwards}: nothing of ours matches {name} {numbers:?}");
                };
                used[found] = true;
            }
            checked.push((style.to_owned(), size, forwards));
        }
        for renderer in RENDERERS.into_iter().flatten() {
            let turned_too = renderer.place(true) != renderer.place(false);
            for forwards in [true, false] {
                let wanted = forwards || turned_too;
                let row = (renderer.style.to_owned(), renderer.size, forwards);
                assert!(
                    !wanted || checked.contains(&row),
                    "the file has no row for {row:?}"
                );
            }
        }
    }

    #[test]
    #[ignore = "writes golden.jsonl from the tables: only for tables that were checked against the mod, as docs/blocks-and-bogies.md says"]
    fn the_golden_file_is_written_from_the_tables() {
        let number = |value: f32| {
            let rounded = (f64::from(value) * 1e4).round() / 1e4 + 0.0;
            format!("{rounded}")
        };
        let mut text = String::new();
        for renderer in RENDERERS.into_iter().flatten() {
            let turned_too = renderer.place(true) != renderer.place(false);
            for forwards in [true, false] {
                if !forwards && !turned_too {
                    continue;
                }
                let parts: Vec<String> = renderer
                    .place(forwards)
                    .into_iter()
                    .map(|(model, pose)| {
                        let (name, columns) = if model == SHAFT_MODEL {
                            let center = pose.apply([0.5, 0.5, 0.5]);
                            let end = pose.apply([0.5, 1.0, 0.5]);
                            let axis = if (end[0] - center[0]).abs() > 0.25 {
                                "x"
                            } else {
                                "z"
                            };
                            let [x, y, z] = center.map(|at| at - 0.5);
                            (
                                format!("{SHAFT_ALONG}{axis}"),
                                Pose::IDENTITY.translate(x, y, z).columns(),
                            )
                        } else {
                            (model.to_owned(), pose.columns())
                        };
                        format!("[\"{name}\",{}]", columns.map(number).join(","))
                    })
                    .collect();
                let size = match renderer.size {
                    Size::Small => "SMALL",
                    Size::Large => "LARGE",
                };
                text.push_str(&format!(
                    "{{\"style\":\"{NAMESPACE}{}\",\"size\":\"{size}\",\"forwards\":{forwards},\"parts\":[{}]}}
",
                    renderer.style,
                    parts.join(",")
                ));
            }
        }
        std::fs::write(GOLDEN, text).unwrap();
    }

    #[test]
    fn a_block_draws_its_data_s_style_or_its_own() {
        let walschaerts = drawn(
            "create_bb:l_060_rot",
            Some("create_bb:triple_axle_walschaerts_short"),
            true,
        );
        assert!(walschaerts
            .iter()
            .any(|(model, _)| *model == "create_bb:block/bogie/large/l6sw/frame"));
        assert_eq!(
            walschaerts
                .iter()
                .filter(|(model, _)| model.ends_with("_m_rod"))
                .count(),
            2
        );
        let frame = walschaerts
            .iter()
            .find(|(model, _)| *model == "create_bb:block/bogie/large/l6sw/frame")
            .map(|(_, pose)| pose.apply([1.0, 0.0, 0.0]))
            .unwrap();
        near(frame, [FRAME_SCALE, 0.0, 0.0]);
        let backwards = drawn(
            "create_bb:l_060_rot",
            Some("create_bb:triple_axle_walschaerts_short"),
            false,
        );
        let turned = backwards
            .iter()
            .find(|(model, _)| *model == "create_bb:block/bogie/large/l6sw/frame")
            .map(|(_, pose)| pose.apply([1.0, 0.0, 0.0]))
            .unwrap();
        near(turned, [-FRAME_SCALE, 0.0, 0.0]);
        assert!(parts("railways:l_060_rot", None, true).is_none());
        assert!(parts("create_bb:not_a_bogie", None, true).is_none());
        assert_eq!(
            parts(
                "create_bb:l_020",
                Some("create_bb:single_axle_scotch_yoke"),
                true
            ),
            Some(Drawn::CreateStandard(Size::Large))
        );
    }

    #[test]
    fn every_block_draws_its_default_style() {
        for &(id, size, default) in &BLOCKS {
            let drawn = parts(&format!("{NAMESPACE}{id}"), None, true);
            match CREATE_STANDARD
                .iter()
                .find(|(name, of, _)| *name == default && *of == size)
            {
                Some((.., standard)) => {
                    assert_eq!(drawn, Some(Drawn::CreateStandard(*standard)), "{id}");
                }
                None => assert!(
                    matches!(&drawn, Some(Drawn::Parts(parts)) if !parts.is_empty()),
                    "{id} draws nothing of {default}"
                ),
            }
        }
    }

    #[test]
    fn a_bogey_faces_forwards_until_it_is_turned() {
        assert!(faces_forwards(false, None));
        assert!(!faces_forwards(true, None));
        assert!(!faces_forwards(false, Some("SOUTH")));
        assert!(faces_forwards(true, Some("SOUTH")));
        assert!(faces_forwards(false, Some("WEST")));
        assert!(!faces_forwards(false, Some("EAST")));
        assert!(faces_forwards(false, Some("UP")));
        assert!(!faces_forwards(false, Some("DOWN")));
    }
}
