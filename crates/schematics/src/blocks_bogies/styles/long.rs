use super::{
    EXTRA_LARGE_10L, EXTRA_LARGE_4L, EXTRA_LARGE_4XL, EXTRA_LARGE_6L, EXTRA_LARGE_6S,
    EXTRA_LARGE_8L, LARGE_10L, LARGE_12L, LARGE_4L, LARGE_4XL, LARGE_6L, LARGE_6S, LARGE_8L,
};
use crate::blocks_bogies::{piece, shaft_x, shaft_z, Gear, Renderer, Rod, Size};

pub(super) const RENDERERS: &[Renderer] = &[
    Renderer {
        style: "single_axle_long",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl2l/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl2p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 0).turns(),
            shaft_z(0, 12, 8).mirrored(),
            shaft_x(0, 12, -16).mirrored(),
        ],
        gear: Some(Gear {
            params: EXTRA_LARGE_6S,
            rods: &[
                rod!(Connecting, "large/l2l", "c_rod"),
                rod!(Main, "extra_large/xl6sw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "single_axle_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l2l/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l2p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/shared/wheels"), 0, 16, 0).turns(),
            shaft_z(0, 12, 8).mirrored(),
            shaft_x(0, 12, -16).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_6S,
            rods: &[
                rod!(Connecting, "large/l2l", "c_rod"),
                rod!(Main, "large/l6sw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "double_axle_long",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl4p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl4l/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 18)
                .turns()
                .mirrored(),
            shaft_z(0, 12, 9).mirrored(),
            shaft_z(0, 12, 28).mirrored(),
            shaft_x(0, 12, 34).mirrored(),
        ],
        gear: Some(Gear {
            params: EXTRA_LARGE_4L,
            rods: &[
                rod!(Connecting, "extra_large/xl4l", "c_rod"),
                rod!(Main, "extra_large/xl4lw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "double_axle_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l4p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l4l/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels"), 0, 16, 14)
                .turns()
                .mirrored(),
            shaft_z(0, 12, 24).mirrored(),
            shaft_x(0, 12, 30).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_4L,
            rods: &[
                rod!(Connecting, "large/l4l", "c_rod"),
                rod!(Main, "large/l4lw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "double_axle_extra_long",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl4p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl4le/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 18)
                .turns()
                .mirrored(),
            shaft_z(0, 12, 9).mirrored(),
            shaft_z(0, 12, 28).mirrored(),
            shaft_x(0, 12, 34).mirrored(),
        ],
        gear: Some(Gear {
            params: EXTRA_LARGE_4XL,
            rods: &[
                rod!(Connecting, "extra_large/xl4le", "c_rod"),
                rod!(Main, "extra_large/xl4lew", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "double_axle_extra_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l4p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l4le/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels"), 0, 16, 14)
                .turns()
                .mirrored(),
            shaft_z(0, 12, 24).mirrored(),
            shaft_x(0, 12, 30).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_4XL,
            rods: &[
                rod!(Connecting, "large/l4le", "c_rod"),
                rod!(Main, "large/l4lew", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "triple_axle_extended_long",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl6lew/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl6le/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 0).turns(),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 55)
                .turns()
                .back(0, 20, 36),
            shaft_x(0, 12, 71).back(0, 12, 52),
            piece(bb!("extra_large/shared/wheels"), 0, 20, -36)
                .turns()
                .back(0, 20, -55),
            shaft_x(0, 12, -52).back(0, 12, -71),
            shaft_z(0, 12, -45).mirrored(),
            shaft_z(0, 12, -27).mirrored(),
            shaft_z(0, 12, -9).mirrored(),
            shaft_z(0, 12, 65).back(0, 12, -65),
        ],
        gear: Some(Gear {
            params: EXTRA_LARGE_6L,
            rods: &[
                rod!(Connecting, "extra_large/xl6le", "c_rod"),
                rod!(Main, "extra_large/xl6lw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "triple_axle_extended_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l6lew/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l6le/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 0).turns(),
            piece(bb!("large/shared/wheels"), 0, 16, 38)
                .turns()
                .back(0, 16, 27),
            shaft_z(0, 12, 48).back(0, 12, 37),
            shaft_z(0, 12, 14).mirrored(),
            shaft_x(0, 12, 54).back(0, 12, 43),
            piece(bb!("large/shared/wheels"), 0, 16, -27)
                .turns()
                .back(0, 16, -38),
            shaft_z(0, 12, -37).back(0, 12, -48),
            shaft_x(0, 12, -43).back(0, 12, -54),
            shaft_z(0, 12, 28).back(0, 12, -28),
        ],
        gear: Some(Gear {
            params: LARGE_6L,
            rods: &[
                rod!(Connecting, "large/l6le", "c_rod"),
                rod!(Main, "large/l6lw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "triple_axle_long",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl6p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl6l/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 0).turns(),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 36)
                .turns()
                .mirrored(),
            shaft_x(0, 12, 52).mirrored(),
            shaft_z(0, 12, -45).mirrored(),
            shaft_z(0, 12, -27).mirrored(),
            shaft_z(0, 12, -9).mirrored(),
        ],
        gear: Some(Gear {
            params: EXTRA_LARGE_6L,
            rods: &[
                rod!(Connecting, "extra_large/xl6l", "c_rod"),
                rod!(Main, "extra_large/xl6lw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "triple_axle_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l6p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l6l/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 0).turns(),
            piece(bb!("large/shared/wheels"), 0, 16, 27)
                .turns()
                .mirrored(),
            shaft_z(0, 12, 37).mirrored(),
            shaft_z(0, 12, 14).mirrored(),
            shaft_x(0, 12, 43).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_6L,
            rods: &[
                rod!(Connecting, "large/l6l", "c_rod"),
                rod!(Main, "large/l6lw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "quadruple_axle_long",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl8p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl8l/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 54)
                .turns()
                .mirrored(),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 18)
                .turns()
                .mirrored(),
            shaft_x(0, 12, 70).mirrored(),
            shaft_z(0, 12, -63).mirrored(),
            shaft_z(0, 12, -45).mirrored(),
            shaft_z(0, 12, -27).mirrored(),
            shaft_z(0, 12, -9).mirrored(),
        ],
        gear: Some(Gear {
            params: EXTRA_LARGE_8L,
            rods: &[
                rod!(Connecting, "extra_large/xl8l", "c_rod"),
                rod!(Main, "extra_large/xl8lw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "quadruple_axle_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l8p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l8l/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels"), 0, 16, 42)
                .turns()
                .mirrored(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 14)
                .turns()
                .mirrored(),
            shaft_z(0, 12, 28).mirrored(),
            shaft_z(0, 12, 52).mirrored(),
            shaft_x(0, 12, 58).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_8L,
            rods: &[
                rod!(Connecting, "large/l8l", "c_rod"),
                rod!(Main, "large/l8lw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "quintuple_axle_long",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl10p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl10l/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/wheels_b"), 0, 20, 0).turns(),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 72)
                .turns()
                .mirrored(),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 36)
                .turns()
                .mirrored(),
            shaft_x(0, 12, 88).mirrored(),
            shaft_z(0, 12, -81).mirrored(),
            shaft_z(0, 12, -63).mirrored(),
            shaft_z(0, 12, -45).mirrored(),
            shaft_z(0, 12, -27).mirrored(),
            shaft_z(0, 12, -9).mirrored(),
        ],
        gear: Some(Gear {
            params: EXTRA_LARGE_10L,
            rods: &[
                rod!(Connecting, "extra_large/xl10l", "c_rod"),
                rod!(Main, "extra_large/xl10lw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "quintuple_axle_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l10p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l10l/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels_b"), 0, 16, 0).turns(),
            piece(bb!("large/shared/wheels"), 0, 16, 54)
                .turns()
                .mirrored(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 27)
                .turns()
                .mirrored(),
            shaft_z(0, 12, 64).mirrored(),
            shaft_x(0, 12, 70).mirrored(),
            shaft_z(0, 12, -41),
            shaft_z(0, 12, -14),
            shaft_z(0, 12, 13),
            shaft_z(0, 12, 40),
        ],
        gear: Some(Gear {
            params: LARGE_10L,
            rods: &[
                rod!(Connecting, "large/l10l", "c_rod"),
                rod!(Main, "large/l10lw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "sextuple_axle_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l12lw/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l12l/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels"), 0, 16, 70)
                .turns()
                .mirrored(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 42)
                .turns()
                .mirrored(),
            piece(bb!("large/shared/wheels_b"), 0, 16, 14)
                .turns()
                .mirrored(),
            shaft_z(0, 12, 80).mirrored(),
            shaft_x(0, 12, 86).mirrored(),
            shaft_z(0, 12, 56).mirrored(),
            shaft_z(0, 12, 28).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_12L,
            rods: &[
                rod!(Connecting, "large/l12l", "c_rod"),
                rod!(Main, "large/l12lw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_g"),
            ],
        }),
    },
];
