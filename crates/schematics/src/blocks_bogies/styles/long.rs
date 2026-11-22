use super::{
    shafts, EXTRA_LARGE_10L, EXTRA_LARGE_4L, EXTRA_LARGE_4XL, EXTRA_LARGE_6L, EXTRA_LARGE_6S,
    EXTRA_LARGE_8L, LARGE_10L, LARGE_12L, LARGE_4L, LARGE_4XL, LARGE_6L, LARGE_6S, LARGE_8L,
};
use crate::blocks_bogies::{piece, Gear, Renderer, Size};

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
        ],
        shafts: shafts::SINGLE_AXLE,
        gear: Some(Gear {
            params: EXTRA_LARGE_6S,
            rods: drive_rods!("large/l2l", "extra_large/xl6sw", "extra_large/shared"),
        }),
    },
    Renderer {
        style: "single_axle_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l2l/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l2p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/shared/wheels"), 0, 16, 0).turns(),
        ],
        shafts: shafts::SINGLE_AXLE,
        gear: Some(Gear {
            params: LARGE_6S,
            rods: drive_rods!("large/l2l", "large/l6sw", "large/shared"),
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
        ],
        shafts: shafts::DOUBLE_AXLE_LARGE,
        gear: Some(Gear {
            params: EXTRA_LARGE_4L,
            rods: drive_rods!(
                "extra_large/xl4l",
                "extra_large/xl4lw",
                "extra_large/shared"
            ),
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
        ],
        shafts: shafts::DOUBLE_AXLE_SMALL,
        gear: Some(Gear {
            params: LARGE_4L,
            rods: drive_rods!("large/l4l", "large/l4lw", "large/shared"),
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
        ],
        shafts: shafts::DOUBLE_AXLE_LARGE,
        gear: Some(Gear {
            params: EXTRA_LARGE_4XL,
            rods: drive_rods!(
                "extra_large/xl4le",
                "extra_large/xl4lew",
                "extra_large/shared"
            ),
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
        ],
        shafts: shafts::DOUBLE_AXLE_SMALL,
        gear: Some(Gear {
            params: LARGE_4XL,
            rods: drive_rods!("large/l4le", "large/l4lew", "large/shared"),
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
            piece(bb!("extra_large/shared/wheels"), 0, 20, -36)
                .turns()
                .back(0, 20, -55),
        ],
        shafts: shafts::TRIPLE_AXLE_EXTENDED_LARGE,
        gear: Some(Gear {
            params: EXTRA_LARGE_6L,
            rods: drive_rods!(
                "extra_large/xl6le",
                "extra_large/xl6lw",
                "extra_large/shared"
            ),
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
            piece(bb!("large/shared/wheels"), 0, 16, -27)
                .turns()
                .back(0, 16, -38),
        ],
        shafts: shafts::TRIPLE_AXLE_EXTENDED_SMALL,
        gear: Some(Gear {
            params: LARGE_6L,
            rods: drive_rods!("large/l6le", "large/l6lw", "large/shared"),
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
        ],
        shafts: shafts::TRIPLE_AXLE_LARGE,
        gear: Some(Gear {
            params: EXTRA_LARGE_6L,
            rods: drive_rods!(
                "extra_large/xl6l",
                "extra_large/xl6lw",
                "extra_large/shared"
            ),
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
        ],
        shafts: shafts::TRIPLE_AXLE_SMALL,
        gear: Some(Gear {
            params: LARGE_6L,
            rods: drive_rods!("large/l6l", "large/l6lw", "large/shared"),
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
        ],
        shafts: shafts::QUADRUPLE_AXLE_LARGE,
        gear: Some(Gear {
            params: EXTRA_LARGE_8L,
            rods: drive_rods!(
                "extra_large/xl8l",
                "extra_large/xl8lw",
                "extra_large/shared"
            ),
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
        ],
        shafts: shafts::QUADRUPLE_AXLE_SMALL,
        gear: Some(Gear {
            params: LARGE_8L,
            rods: drive_rods!("large/l8l", "large/l8lw", "large/shared"),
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
        ],
        shafts: shafts::QUINTUPLE_AXLE_LARGE,
        gear: Some(Gear {
            params: EXTRA_LARGE_10L,
            rods: drive_rods!(
                "extra_large/xl10l",
                "extra_large/xl10lw",
                "extra_large/shared"
            ),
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
        ],
        shafts: shafts::QUINTUPLE_AXLE_SMALL,
        gear: Some(Gear {
            params: LARGE_10L,
            rods: drive_rods!("large/l10l", "large/l10lw", "large/shared"),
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
        ],
        shafts: shafts::SEXTUPLE_AXLE_SMALL,
        gear: Some(Gear {
            params: LARGE_12L,
            rods: drive_rods!("large/l12l", "large/l12lw", "large/shared"),
        }),
    },
];
