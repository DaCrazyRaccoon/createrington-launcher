use serde_json::json;

use super::*;
use crate::mesh::boxes_of;

const TRUSS_STRUT: &str = "createmoregirder:andesite_truss_strut";
const SEGMENT: &str = "createmoregirder:block/andesite_truss_strut/strut";
const WEB: &str = "createmoregirder:block/andesite_truss";
const CABLE: &str = "bits_n_bobs:block/girder_strut/cable";

fn properties(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect()
}

fn beam(offset: [i32; 3], cost: u32, facing: Option<Facing>) -> Beam {
    Beam {
        offset,
        cost,
        peer: facing.map(|facing| Peer {
            facing,
            sunk: false,
        }),
        taut: false,
    }
}

fn strut(beams: Vec<Beam>) -> Strut {
    Strut { sunk: false, beams }
}

fn models() -> BTreeMap<String, Value> {
    let faces = |keys: &[&str]| -> Value {
        keys.iter()
            .map(|key| {
                (
                    (*key).to_owned(),
                    json!({"uv": [0, 0, 8, 4], "texture": "#0"}),
                )
            })
            .collect::<serde_json::Map<String, Value>>()
            .into()
    };
    let every = ["down", "up", "north", "south", "west", "east"];
    [
        (
            SEGMENT.to_owned(),
            json!({
                "parent": "block/block",
                "textures": {"0": WEB, "particle": WEB},
                "elements": [{"from": [6, 4, 0], "to": [10, 12, 16], "faces": faces(&every)}]
            }),
        ),
        (
            CABLE.to_owned(),
            json!({
                "textures": {"0": "bits_n_bobs:block/cable"},
                "elements": [{"from": [7, 7, 0], "to": [9, 9, 16], "faces": faces(&every)}]
            }),
        ),
    ]
    .into_iter()
    .collect()
}

fn mesh(
    name: &str,
    properties: &BTreeMap<String, String>,
    strut: &Strut,
    models: &BTreeMap<String, Value>,
    paint: Option<&[String; 6]>,
) -> Vec<obj::Group> {
    let mut room = usize::MAX;
    super::mesh(name, properties, strut, models, paint, &mut room)
}

fn corners(groups: &[obj::Group], texture: &str) -> Vec<[f32; 5]> {
    groups
        .iter()
        .filter(|group| group.texture == texture)
        .flat_map(|group| group.corners.as_chunks::<5>().0.iter().copied())
        .collect()
}

fn reach(corners: &[[f32; 5]], axis: usize) -> (f32, f32) {
    corners
        .iter()
        .fold((f32::INFINITY, f32::NEG_INFINITY), |(low, high), corner| {
            (low.min(corner[axis]), high.max(corner[axis]))
        })
}

fn near(found: f32, wanted: f32) {
    assert!((found - wanted).abs() < 1e-3, "{found} != {wanted}");
}

#[test]
fn a_strut_is_told_by_its_name_and_draws_from_its_mods_models() {
    let look = look_of(TRUSS_STRUT).unwrap();
    assert_eq!(look.segment, SEGMENT);
    assert_eq!(look.cap, WEB);
    let waxed = look_of("createmoregirder:waxed_exposed_copper_beam_strut").unwrap();
    assert_eq!(
        waxed.segment,
        "createmoregirder:block/waxed_exposed_copper_beam_strut/strut"
    );
    assert_eq!(waxed.cap, "createmoregirder:block/exposed_copper_beam");
    let create = look_of("createmoregirder:create_metal_girder_strut").unwrap();
    assert_eq!(create.cap, "create:block/girder");
    let weathered = look_of("bits_n_bobs:weathered_girder_strut").unwrap();
    assert_eq!(
        weathered.segment,
        "bits_n_bobs:block/girder_strut/weathered_girder"
    );
    assert_eq!(weathered.cap, "bits_n_bobs:block/weathered_iron_block");
    assert_eq!(
        look_of("bits_n_bobs:cable_girder_strut").unwrap().segment,
        CABLE
    );
    for other in [
        "createmoregirder:andesite_truss",
        "struts:girder_strut_structure",
        "bits_n_bobs:headlamp",
        "minecraft:stone",
    ] {
        assert!(!is_strut(other), "{other}");
        assert!(look_of(other).is_none(), "{other}");
    }
    assert!(shapes_a_strut("createmoregirder:brass_beam"));
    assert!(shapes_a_strut("create:metal_girder_encased_shaft"));
    assert!(!shapes_a_strut("minecraft:stone"));
}

#[test]
fn the_cost_of_a_beam_is_split_between_its_ends_as_the_cannon_counts_it() {
    assert_eq!(items(&strut(vec![beam([3, -1, 0], 5, None)])), 3);
    assert_eq!(items(&strut(vec![beam([-3, 1, 0], 5, None)])), 2);
    assert_eq!(items(&strut(vec![beam([0, 2, -4], 5, None)])), 3);
    assert_eq!(items(&strut(vec![beam([0, 0, -4], 4, None)])), 2);
    assert_eq!(
        items(&strut(vec![
            beam([0, 0, 4], 7, None),
            beam([0, -2, 0], 3, None)
        ])),
        5
    );
    assert_eq!(items(&strut(vec![beam([0, 0, -4], 1, None)])), 1);
    assert_eq!(items(&strut(vec![beam([2, 0, 0], 0, None)])), 1);
    assert_eq!(items(&Strut::default()), 1);
}

#[test]
fn a_more_girder_strut_reads_its_other_end_and_its_depth_from_the_blocks_around_it() {
    let up = properties(&[("facing", "up")]);
    let west = properties(&[("facing", "west")]);
    let along_x = properties(&[("x", "true"), ("z", "false")]);
    let pole = properties(&[("x", "false"), ("z", "false")]);
    let encased = properties(&[("axis", "z")]);
    let level = [
        ([0, 0, 0], "createmoregirder:brass_truss", &along_x),
        ([4, 1, 0], "createmoregirder:brass_truss_strut", &west),
        (
            [5, 1, 0],
            "createmoregirder:iron_beam_encased_shaft",
            &encased,
        ),
        ([0, 5, 0], "bits_n_bobs:girder_strut", &up),
        ([9, 0, 0], "create:metal_girder", &pole),
    ];
    let block_at = |at: [i32; 3]| {
        level
            .iter()
            .find(|(place, ..)| *place == at)
            .map(|(_, name, properties)| (*name, *properties))
    };
    let read = strut(vec![
        beam([4, 0, 0], 4, None),
        beam([0, 4, 0], 4, Some(Facing::Down)),
        beam([7, 7, 7], 2, None),
        beam([i32::MAX, 0, 0], 2, None),
    ]);
    let settled = settled(read.clone(), TRUSS_STRUT, &up, [0, 1, 0], &block_at).unwrap();
    assert!(settled.sunk);
    assert_eq!(
        settled
            .beams
            .iter()
            .map(|beam| (beam.offset, beam.peer))
            .collect::<Vec<_>>(),
        [
            ([0, 4, 0], None),
            (
                [4, 0, 0],
                Some(Peer {
                    facing: Facing::West,
                    sunk: true
                })
            ),
            ([7, 7, 7], None),
            ([i32::MAX, 0, 0], None),
        ]
    );
    let along = super::settled(
        strut(Vec::new()),
        TRUSS_STRUT,
        &properties(&[("facing", "east")]),
        [1, 0, 0],
        &block_at,
    )
    .unwrap();
    assert!(!along.sunk);
    let on_a_pole =
        super::settled(strut(Vec::new()), TRUSS_STRUT, &up, [9, 1, 0], &block_at).unwrap();
    assert!(!on_a_pole.sunk);
    assert_eq!(
        shift_of(TRUSS_STRUT, &up, &settled),
        Some([0.0, -0.0625, 0.0])
    );
    assert_eq!(shift_of(TRUSS_STRUT, &up, &on_a_pole), None);
    assert_eq!(
        shift_of("createmoregirder:copycat_truss_strut", &up, &settled),
        None
    );
    assert!(super::settled(read, "minecraft:stone", &up, [0, 1, 0], &block_at).is_none());
}

#[test]
fn a_strut_on_a_girder_around_a_shaft_sinks_by_the_axis_the_mod_reads() {
    let around_a_shaft_along_z = properties(&[("axis", "z")]);
    let level = [
        (
            [0, 0, 0],
            "createmoregirder:iron_beam_encased_shaft",
            &around_a_shaft_along_z,
        ),
        (
            [0, 0, 5],
            "create:metal_girder_encased_shaft",
            &around_a_shaft_along_z,
        ),
    ];
    let block_at = |at: [i32; 3]| {
        level
            .iter()
            .find(|(place, ..)| *place == at)
            .map(|(_, name, properties)| (*name, *properties))
    };
    let is_sunk = |at: [i32; 3], facing: &str| {
        settled(
            Strut::default(),
            TRUSS_STRUT,
            &properties(&[("facing", facing)]),
            at,
            &block_at,
        )
        .unwrap()
        .sunk
    };
    assert!(
        is_sunk([1, 0, 0], "east"),
        "on the end of the girder, which lies along x: the mod compares with the shaft's axis"
    );
    assert!(is_sunk([0, 1, 0], "up"));
    assert!(is_sunk([0, -1, 0], "down"));
    assert!(
        !is_sunk([0, 0, 1], "south"),
        "on the long side of the girder, where the shaft comes out"
    );
    assert!(is_sunk([-1, 0, 5], "west"), "Create's own, the same way");
    assert!(!is_sunk([0, 0, 4], "north"));
}

#[test]
fn a_bits_n_bobs_strut_keeps_the_facing_its_data_names() {
    let read = strut(vec![
        beam([0, 3, 7], 0, Some(Facing::Down)),
        beam([0, 3, 7], 0, Some(Facing::Down)),
        beam([0, -3, 0], 0, None),
    ]);
    let settled = settled(
        read,
        "bits_n_bobs:girder_strut",
        &properties(&[("facing", "south")]),
        [0, 0, 0],
        &|_| None,
    )
    .unwrap();
    assert!(!settled.sunk);
    assert_eq!(
        settled.beams,
        [
            beam([0, -3, 0], 0, None),
            beam([0, 3, 7], 0, Some(Facing::Down))
        ]
    );
    assert_eq!(Facing::numbered(3), Facing::South);
    assert_eq!(Facing::numbered(-4), Facing::West);
    assert_eq!(Facing::numbered(11), Facing::East);
}

#[test]
fn a_beam_toward_a_place_farther_than_the_mods_tie_two_struts_is_not_drawn() {
    for near in [
        [0, 0, 0],
        [30, 0, 0],
        [0, -30, 0],
        [-18, 0, 24],
        [17, 17, 17],
    ] {
        assert!(can_reach(near), "{near:?}");
    }
    for far in [
        [31, 0, 0],
        [18, 1, 24],
        [-18, -18, -18],
        [i32::MAX, 0, 0],
        [i32::MIN, i32::MIN, i32::MIN],
    ] {
        assert!(!can_reach(far), "{far:?}");
    }
    let up = properties(&[("facing", "up")]);
    let down = properties(&[("facing", "down")]);
    let read = strut(vec![
        beam([0, 30, 0], 2, Some(Facing::Down)),
        beam([0, 31, 0], 2, Some(Facing::Down)),
        beam([i32::MAX, 0, 0], 2, Some(Facing::West)),
    ]);
    let drawn = |settled: Strut| -> Vec<bool> {
        assert_eq!(settled.beams.len(), 3, "a beam that is not drawn is kept");
        settled
            .beams
            .iter()
            .map(|beam| beam.peer.is_some())
            .collect()
    };
    let of_bits_n_bobs = settled(
        read.clone(),
        "bits_n_bobs:girder_strut",
        &up,
        [0, 0, 0],
        &|_| None,
    );
    assert_eq!(drawn(of_bits_n_bobs.unwrap()), [true, false, false]);
    let struts_everywhere = |_| Some((TRUSS_STRUT, &down));
    let of_more_girder = settled(read, TRUSS_STRUT, &up, [0, 0, 0], &struts_everywhere);
    assert_eq!(drawn(of_more_girder.unwrap()), [true, false, false]);
}

#[test]
fn a_strut_draws_no_further_beam_once_the_room_for_meshes_is_spent() {
    let up = properties(&[("facing", "up")]);
    let two = strut(vec![
        beam([0, 4, 0], 4, Some(Facing::Down)),
        beam([4, 4, 0], 4, Some(Facing::Down)),
    ]);
    let first = strut(vec![two.beams[0].clone()]);
    let both = mesh(TRUSS_STRUT, &up, &two, &models(), None);
    let only_the_first = mesh(TRUSS_STRUT, &up, &first, &models(), None);
    assert!(corners(&both, WEB).len() > corners(&only_the_first, WEB).len());

    let mut room = 10_000;
    let roomy = super::mesh(TRUSS_STRUT, &up, &first, &models(), None, &mut room);
    assert_eq!(roomy, only_the_first);
    assert_eq!(
        room,
        10_000 - 18 * 30,
        "two whole segments and a cut one of six quads each, thirty numbers a quad"
    );

    let mut room = 1;
    let cut_short = super::mesh(TRUSS_STRUT, &up, &two, &models(), None, &mut room);
    assert_eq!(room, 0);
    assert_eq!(cut_short, only_the_first);

    let mut room = 0;
    assert!(super::mesh(TRUSS_STRUT, &up, &two, &models(), None, &mut room).is_empty());
}

#[test]
fn a_beam_runs_from_the_face_its_strut_hangs_on_to_the_middle_of_its_span() {
    let up = properties(&[("facing", "up")]);
    let groups = mesh(
        TRUSS_STRUT,
        &up,
        &strut(vec![beam([0, 4, 0], 4, Some(Facing::Down))]),
        &models(),
        None,
    );
    let web = corners(&groups, WEB);
    assert!(!web.is_empty());
    assert_eq!(groups.len(), 1, "the web and the cap share a texture");
    let (low, high) = reach(&web, 1);
    near(low, 0.5 - 0.626);
    near(high, 2.5);
    let (west, east) = reach(&web, 0);
    near(west, 0.375);
    near(east, 0.625);
    let (north, south) = reach(&web, 2);
    near(north, 0.25);
    near(south, 0.75);
    assert!(web
        .iter()
        .all(|corner| corner[3..].iter().all(|uv| (0.0..=1.0).contains(uv))));
    let other = mesh(
        TRUSS_STRUT,
        &properties(&[("facing", "down")]),
        &strut(vec![beam([0, -4, 0], 4, Some(Facing::Up))]),
        &models(),
        None,
    );
    let (low, high) = reach(&corners(&other, WEB), 1);
    near(low, -1.5);
    near(high, 0.5 + 0.626);
}

#[test]
fn a_beam_is_cut_at_the_supporting_face_and_the_cut_is_closed() {
    let south = properties(&[("facing", "south")]);
    let slanted = strut(vec![beam([0, 3, 7], 0, Some(Facing::Down))]);
    let with_girder = {
        let mut models = models();
        let segment = models[SEGMENT].clone();
        models.insert("bits_n_bobs:block/girder_strut/girder".to_owned(), segment);
        models
    };
    let groups = mesh(
        "bits_n_bobs:girder_strut",
        &south,
        &slanted,
        &with_girder,
        None,
    );
    let cut_at = 0.5 - 0.626;
    let web = corners(&groups, WEB);
    assert!(web.iter().all(|corner| corner[2] >= cut_at - 1e-3));
    let cap = corners(&groups, "bits_n_bobs:block/industrial_iron_block");
    assert!(cap.len() >= 6, "{} corners", cap.len());
    assert!(cap.iter().all(|corner| (corner[2] - cut_at).abs() < 1e-3));
    let (west, east) = reach(&cap, 0);
    near(west, 0.375);
    near(east, 0.625);
    for triangle in cap.as_chunks::<3>().0 {
        let [a, b, c] = triangle.map(|corner| [corner[0], corner[1], corner[2]]);
        let facing = mesh::cross(mesh::minus(b, a), mesh::minus(c, a));
        assert!(facing[2] <= 0.0, "a cap faces the block behind: {facing:?}");
    }
    let unseen = strut(vec![beam([0, 3, 7], 0, None)]);
    assert!(mesh("bits_n_bobs:girder_strut", &south, &unseen, &models(), None).is_empty());
    assert!(mesh(TRUSS_STRUT, &south, &slanted, &BTreeMap::new(), None).is_empty());
    assert!(mesh("minecraft:stone", &south, &slanted, &models(), None).is_empty());
}

#[test]
fn a_sunk_strut_starts_its_beam_and_its_cut_a_sixteenth_deeper() {
    let up = properties(&[("facing", "up")]);
    let mut sunk = strut(vec![beam([0, 4, 0], 4, Some(Facing::Down))]);
    sunk.sunk = true;
    let groups = mesh(TRUSS_STRUT, &up, &sunk, &models(), None);
    let (low, high) = reach(&corners(&groups, WEB), 1);
    near(low, 0.5 - 0.626 - 0.0625);
    near(high, 2.5 - 0.03125);
}

#[test]
fn a_copycat_strut_paints_its_beam_by_the_sides_of_its_segment() {
    let up = properties(&[("facing", "up")]);
    let faces: [String; 6] =
        ["down", "up", "north", "south", "west", "east"].map(|side| format!("a:block/{side}"));
    let groups = mesh(
        TRUSS_STRUT,
        &up,
        &strut(vec![beam([0, 4, 0], 4, Some(Facing::Down))]),
        &models(),
        Some(&faces),
    );
    let textures: Vec<&str> = groups.iter().map(|group| group.texture.as_str()).collect();
    assert_eq!(
        textures,
        [
            "a:block/down",
            "a:block/up",
            "a:block/north",
            "a:block/south",
            "a:block/west",
            "a:block/east"
        ]
    );
    let near_ends = corners(&groups, "a:block/north");
    assert!(
        near_ends.iter().all(|corner| corner[1] > 0.5),
        "the near end of the first segment lies behind the cut"
    );
    let west = corners(&groups, "a:block/west");
    assert!(west.iter().all(|corner| (corner[0] - 0.375).abs() < 1e-4));
    let cap_and_bottom = corners(&groups, "a:block/down");
    let (low, _) = reach(&cap_and_bottom, 1);
    near(low, 0.5 - 0.626);
}

#[test]
fn a_cable_sags_under_its_span_unless_it_is_pulled_tight() {
    let east = properties(&[("facing", "east")]);
    let hanging = strut(vec![beam([8, 0, 0], 0, Some(Facing::West))]);
    let cable = "bits_n_bobs:cable_girder_strut";
    let groups = mesh(cable, &east, &hanging, &models(), None);
    let rope = corners(&groups, "bits_n_bobs:block/cable");
    let (west, east_end) = reach(&rope, 0);
    assert!((west - (0.5 - 0.376)).abs() < 0.02, "{west}");
    assert!((east_end - 4.5).abs() < 0.02, "{east_end}");
    let (low, high) = reach(&rope, 1);
    let span = 8.0 + 2.0 * 0.376;
    assert!((low - (0.4375 - 0.05 * span)).abs() < 0.01, "{low}");
    assert!(high < 0.5625 + 1e-3 && high > 0.5, "{high}");
    let mut tight = hanging;
    tight.beams[0].taut = true;
    let groups = mesh(cable, &east, &tight, &models(), None);
    let (low, high) = reach(&corners(&groups, "bits_n_bobs:block/cable"), 1);
    near(low, 0.4375);
    near(high, 0.5625);
}

#[test]
fn a_segment_repeats_every_block_and_its_last_is_cut_to_length() {
    let segment = boxes_of(SEGMENT, &models(), false).unwrap();
    assert_eq!(segment.quads.len(), 6);
    assert_eq!(segment.textures, [WEB]);
    let quads = segment.for_length(2.25);
    assert_eq!(quads.len(), 18);
    let farthest = quads
        .iter()
        .flat_map(|quad| &quad.corners)
        .fold(0.0f32, |farthest, corner| farthest.max(corner.at[2]));
    near(farthest, 2.25);
    let east = &segment.quads[5];
    assert_eq!(
        east.corners
            .iter()
            .map(|corner| corner.at)
            .collect::<Vec<_>>(),
        [
            [0.625, 0.75, 1.0],
            [0.625, 0.25, 1.0],
            [0.625, 0.25, 0.0],
            [0.625, 0.75, 0.0]
        ]
    );
    assert_eq!(
        east.corners
            .iter()
            .map(|corner| corner.uv)
            .collect::<Vec<_>>(),
        [[0.0, 0.0], [0.0, 0.25], [0.5, 0.25], [0.5, 0.0]]
    );
    let from_the_middle = segment.for_length_from(1.0, 0.5);
    let (nearest, farthest) = from_the_middle
        .iter()
        .flat_map(|quad| &quad.corners)
        .fold((f32::INFINITY, 0.0f32), |(nearest, farthest), corner| {
            (nearest.min(corner.at[2]), farthest.max(corner.at[2]))
        });
    near(nearest, 0.0);
    near(farthest, 1.0);
}

#[test]
fn a_face_the_game_culls_or_a_model_without_boxes_draws_no_segment() {
    let models: BTreeMap<String, Value> = [
        (
            "a:block/culled".to_owned(),
            json!({
                "textures": {"0": "a:block/web"},
                "elements": [{"from": [0, 0, 0], "to": [16, 16, 16], "faces": {
                    "north": {"texture": "#0", "cullface": "north"},
                    "up": {"texture": "#0", "rotation": 90},
                    "down": {"texture": "#missing"}
                }}]
            }),
        ),
        ("a:block/empty".to_owned(), json!({"parent": "block/block"})),
    ]
    .into_iter()
    .collect();
    let segment = boxes_of("a:block/culled", &models, false).unwrap();
    assert_eq!(segment.quads.len(), 1);
    assert_eq!(
        segment.quads[0]
            .corners
            .iter()
            .map(|corner| corner.uv)
            .collect::<Vec<_>>(),
        [[0.0, 1.0], [1.0, 1.0], [1.0, 0.0], [0.0, 0.0]]
    );
    assert!(boxes_of("a:block/empty", &models, false).is_none());
    assert!(boxes_of("a:block/unknown", &models, false).is_none());
}
