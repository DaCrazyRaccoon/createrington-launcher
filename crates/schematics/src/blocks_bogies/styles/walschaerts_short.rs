use super::{
    shafts, EXTRA_LARGE_10S, EXTRA_LARGE_4S, EXTRA_LARGE_6S, EXTRA_LARGE_8S, LARGE_10S, LARGE_12S,
    LARGE_4S, LARGE_6S, LARGE_8S,
};
use crate::blocks_bogies::{piece, Gear, Renderer, Size};

pub(super) const RENDERERS: &[Renderer] = &[
    Renderer {
        style: "double_axle_walschaerts_short",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl4p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl4sw/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/e_crank"), 0, 20, 18)
                .turns()
                .back(0, 20, -18),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 18)
                .turns()
                .mirrored(),
        ],
        shafts: shafts::DOUBLE_AXLE_LARGE,
        gear: Some(Gear {
            params: EXTRA_LARGE_4S,
            rods: walschaerts_rods!(
                "extra_large/xl4sw",
                "extra_large/xl4sw",
                "extra_large/shared"
            ),
        }),
    },
    Renderer {
        style: "double_axle_walschaerts_short",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l4p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l4sw/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/e_crank"), 0, 16, 14)
                .turns()
                .back(0, 16, -14),
            piece(bb!("large/shared/wheels"), 0, 16, 14)
                .turns()
                .mirrored(),
        ],
        shafts: shafts::DOUBLE_AXLE_SMALL,
        gear: Some(Gear {
            params: LARGE_4S,
            rods: walschaerts_rods!("large/l4sw", "large/l4sw", "large/shared"),
        }),
    },
    Renderer {
        style: "triple_axle_walschaerts_extended_short",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl6lew/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl6sew/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 0).turns(),
            piece(bb!("extra_large/shared/e_crank"), 0, 20, 0).turns(),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 55)
                .turns()
                .back(0, 20, 36),
            piece(bb!("extra_large/shared/wheels"), 0, 20, -36)
                .turns()
                .back(0, 20, -55),
        ],
        shafts: shafts::TRIPLE_AXLE_EXTENDED_LARGE,
        gear: Some(Gear {
            params: EXTRA_LARGE_6S,
            rods: walschaerts_rods!(
                "extra_large/xl6sew",
                "extra_large/xl6sw",
                "extra_large/shared"
            ),
        }),
    },
    Renderer {
        style: "triple_axle_walschaerts_extended_short",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l6lew/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l6sew/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 0).turns(),
            piece(bb!("large/shared/e_crank"), 0, 16, 0).turns(),
            piece(bb!("large/shared/wheels"), 0, 16, 38)
                .turns()
                .back(0, 16, 27),
            piece(bb!("large/shared/wheels"), 0, 16, -27)
                .turns()
                .back(0, 16, -38),
        ],
        shafts: shafts::TRIPLE_AXLE_EXTENDED_SMALL,
        gear: Some(Gear {
            params: LARGE_6S,
            rods: walschaerts_rods!("large/l6sew", "large/l6sw", "large/shared"),
        }),
    },
    Renderer {
        style: "triple_axle_walschaerts_short",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl6p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl6sw/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 0).turns(),
            piece(bb!("extra_large/shared/e_crank"), 0, 20, 0).turns(),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 36)
                .turns()
                .mirrored(),
        ],
        shafts: shafts::TRIPLE_AXLE_LARGE,
        gear: Some(Gear {
            params: EXTRA_LARGE_6S,
            rods: walschaerts_rods!(
                "extra_large/xl6sw",
                "extra_large/xl6sw",
                "extra_large/shared"
            ),
        }),
    },
    Renderer {
        style: "triple_axle_walschaerts_short",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l6p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l6sw/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 0).turns(),
            piece(bb!("large/shared/e_crank"), 0, 16, 0).turns(),
            piece(bb!("large/shared/wheels"), 0, 16, 27)
                .turns()
                .mirrored(),
        ],
        shafts: shafts::TRIPLE_AXLE_SMALL,
        gear: Some(Gear {
            params: LARGE_6S,
            rods: walschaerts_rods!("large/l6sw", "large/l6sw", "large/shared"),
        }),
    },
    Renderer {
        style: "quadruple_axle_walschaerts_short",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl8p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl8sw/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/e_crank"), 0, 20, 18)
                .turns()
                .back(0, 20, -18),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 54)
                .turns()
                .mirrored(),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 18)
                .turns()
                .mirrored(),
        ],
        shafts: shafts::QUADRUPLE_AXLE_LARGE,
        gear: Some(Gear {
            params: EXTRA_LARGE_8S,
            rods: walschaerts_rods!(
                "extra_large/xl8sw",
                "extra_large/xl8sw",
                "extra_large/shared"
            ),
        }),
    },
    Renderer {
        style: "quadruple_axle_walschaerts_short",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l8p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l8sw/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/e_crank"), 0, 16, 14)
                .turns()
                .back(0, 16, -14),
            piece(bb!("large/shared/wheels"), 0, 16, 42)
                .turns()
                .mirrored(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 14)
                .turns()
                .mirrored(),
        ],
        shafts: shafts::QUADRUPLE_AXLE_SMALL,
        gear: Some(Gear {
            params: LARGE_8S,
            rods: walschaerts_rods!("large/l8sw", "large/l8sw", "large/shared"),
        }),
    },
    Renderer {
        style: "quintuple_axle_walschaerts_short",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl10p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl10sw/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/wheels_b"), 0, 20, 0).turns(),
            piece(bb!("extra_large/shared/e_crank"), 0, 20, 0).turns(),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 72)
                .turns()
                .mirrored(),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 36)
                .turns()
                .mirrored(),
        ],
        shafts: shafts::QUINTUPLE_AXLE_LARGE,
        gear: Some(Gear {
            params: EXTRA_LARGE_10S,
            rods: walschaerts_rods!(
                "extra_large/xl10sw",
                "extra_large/xl10sw",
                "extra_large/shared"
            ),
        }),
    },
    Renderer {
        style: "quintuple_axle_walschaerts_short",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l10p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l10sw/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels_b"), 0, 16, 0).turns(),
            piece(bb!("large/shared/e_crank"), 0, 16, 0).turns(),
            piece(bb!("large/shared/wheels"), 0, 16, 54)
                .turns()
                .mirrored(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 27)
                .turns()
                .mirrored(),
        ],
        shafts: shafts::QUINTUPLE_AXLE_SMALL,
        gear: Some(Gear {
            params: LARGE_10S,
            rods: walschaerts_rods!("large/l10sw", "large/l10sw", "large/shared"),
        }),
    },
    Renderer {
        style: "sextuple_axle_walschaerts_short",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l12lw/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l12sw/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/e_crank"), 0, 16, 14)
                .turns()
                .back(0, 16, -14),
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
            params: LARGE_12S,
            rods: walschaerts_rods!("large/l12sw", "large/l12sw", "large/shared"),
        }),
    },
];
