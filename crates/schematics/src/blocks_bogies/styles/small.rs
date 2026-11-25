use super::shafts;
use crate::blocks_bogies::{piece, shaft_x, shaft_z, Renderer, Size, SMALL_WHEELS_MODEL};

pub(super) const RENDERERS: &[Renderer] = &[
    Renderer {
        style: "single_axle_trailing",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/t2/frame"), 0, 0, 0).scaled(),
            piece(bb!("small/shared/wheels"), 0, 12, 0),
        ],
        shafts: &[shaft_x(0, 12, 0), shaft_z(0, 12, 8).mirrored()],
        gear: None,
    },
    Renderer {
        style: "double_axle_trailing",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/t4/frame"), 0, 0, 0).scaled(),
            piece(bb!("small/shared/wheels"), 0, 12, 16).mirrored(),
        ],
        shafts: shafts::SINGLE_AXLE,
        gear: None,
    },
    Renderer {
        style: "triple_axle_trailing",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/t6/frame"), 0, 0, 0).scaled(),
            piece(bb!("small/shared/wheels"), 0, 12, -16).mirrored(),
            piece(bb!("small/shared/wheels"), 0, 12, 0),
        ],
        shafts: &[
            shaft_z(0, 12, 8).mirrored(),
            shaft_x(0, 12, -16).mirrored(),
            shaft_x(0, 12, 0),
        ],
        gear: None,
    },
    Renderer {
        style: "quadruple_axle_trailing",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/t8/frame"), 0, 0, 0).scaled(),
            piece(bb!("small/shared/wheels"), 0, 12, -24).mirrored(),
            piece(bb!("small/shared/wheels"), 0, 12, -8).mirrored(),
        ],
        shafts: &[
            shaft_x(0, 12, -24).mirrored(),
            shaft_x(0, 12, -8).mirrored(),
            shaft_z(0, 12, 16).mirrored(),
        ],
        gear: None,
    },
    Renderer {
        style: "single_axle_offset",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/s2e/frame"), 0, 0, 0).turns().scaled(),
            piece(SMALL_WHEELS_MODEL, 0, 12, -16).back(0, 12, 16),
        ],
        shafts: &[shaft_z(0, 12, -8).back(0, 12, 8)],
        gear: None,
    },
    Renderer {
        style: "single_axle_bogie",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/s2/frame"), 0, 0, 0).scaled(),
            piece(SMALL_WHEELS_MODEL, 0, 12, 0),
        ],
        shafts: &[shaft_z(0, 12, 8).mirrored()],
        gear: None,
    },
    Renderer {
        style: "triple_axle_bogie",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/s6/frame"), 0, 0, 0).scaled(),
            piece(SMALL_WHEELS_MODEL, 0, 12, -16).mirrored(),
            piece(SMALL_WHEELS_MODEL, 0, 12, 0),
        ],
        shafts: &[shaft_z(0, 12, 8).mirrored()],
        gear: None,
    },
    Renderer {
        style: "quadruple_axle_bogie",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/s8/frame"), 0, 0, 0).scaled(),
            piece(SMALL_WHEELS_MODEL, 0, 12, -24).mirrored(),
            piece(SMALL_WHEELS_MODEL, 0, 12, -8).mirrored(),
        ],
        shafts: &[shaft_z(0, 12, 16).mirrored()],
        gear: None,
    },
    Renderer {
        style: "quintuple_axle_bogie",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/s10/frame"), 0, 0, 0).scaled(),
            piece(SMALL_WHEELS_MODEL, 0, 12, -32).mirrored(),
            piece(SMALL_WHEELS_MODEL, 0, 12, -16).mirrored(),
            piece(SMALL_WHEELS_MODEL, 0, 12, 0),
        ],
        shafts: &[
            shaft_z(0, 12, -24).mirrored(),
            shaft_z(0, 12, -8).mirrored(),
        ],
        gear: None,
    },
];
