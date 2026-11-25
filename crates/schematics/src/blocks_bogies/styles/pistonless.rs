use super::{shafts, EXTRA_LARGE_6L, LARGE_12L, LARGE_6L};
use crate::blocks_bogies::{piece, Gear, Renderer, Size};

pub(super) const RENDERERS: &[Renderer] = &[
    Renderer {
        style: "single_axle_pistonless",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl2p/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl2p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/shared/wheels_single"), 0, 20, 0),
        ],
        shafts: shafts::SINGLE_AXLE,
        gear: None,
    },
    Renderer {
        style: "single_axle_pistonless",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l2p/frame"), 0, 0, 0).scaled(),
            piece(bb!("large/l2p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/shared/wheels_single"), 0, 16, 0),
        ],
        shafts: shafts::SINGLE_AXLE,
        gear: None,
    },
    Renderer {
        style: "double_axle_pistonless",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl4p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl4p/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl4p/right_c_rod"), 0, 26, 0),
            piece(bb!("extra_large/xl4p/left_c_rod"), 0, 20, 6),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 18).mirrored(),
        ],
        shafts: shafts::DOUBLE_AXLE_LARGE,
        gear: None,
    },
    Renderer {
        style: "double_axle_pistonless",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l4p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/l4p/frame"), 0, 0, 0).scaled(),
            piece(bb!("large/l4p/right_c_rod"), 0, 20, 0),
            piece(bb!("large/l4p/left_c_rod"), 0, 16, 4),
            piece(bb!("large/shared/wheels"), 0, 16, 14).mirrored(),
        ],
        shafts: shafts::DOUBLE_AXLE_SMALL,
        gear: None,
    },
    Renderer {
        style: "triple_axle_extended_pistonless",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl6lew/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl6ep/frame"), 0, 0, 0)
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
            rods: &[rod!(Connecting, "extra_large/xl6ep", "c_rod")],
        }),
    },
    Renderer {
        style: "triple_axle_extended_pistonless",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l6lew/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l6ep/frame"), 0, 0, 0).turns().scaled(),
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
            rods: &[rod!(Connecting, "large/l6ep", "c_rod")],
        }),
    },
    Renderer {
        style: "triple_axle_pistonless",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl6p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl6p/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl6p/right_c_rod"), 0, 26, 0),
            piece(bb!("extra_large/xl6p/left_c_rod"), 0, 20, 6),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 0),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 36).mirrored(),
        ],
        shafts: shafts::TRIPLE_AXLE_LARGE,
        gear: None,
    },
    Renderer {
        style: "triple_axle_pistonless",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l6p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/l6p/frame"), 0, 0, 0).scaled(),
            piece(bb!("large/l6p/right_c_rod"), 0, 20, 0),
            piece(bb!("large/l6p/left_c_rod"), 0, 16, 4),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 0),
            piece(bb!("large/shared/wheels"), 0, 16, 27).mirrored(),
        ],
        shafts: shafts::TRIPLE_AXLE_SMALL,
        gear: None,
    },
    Renderer {
        style: "quadruple_axle_pistonless",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl8p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl8p/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl8p/right_c_rod"), 0, 26, 0),
            piece(bb!("extra_large/xl8p/left_c_rod"), 0, 20, 6),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 54).mirrored(),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 18).mirrored(),
        ],
        shafts: shafts::QUADRUPLE_AXLE_LARGE,
        gear: None,
    },
    Renderer {
        style: "quadruple_axle_pistonless",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l8p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/l8p/frame"), 0, 0, 0).scaled(),
            piece(bb!("large/l8p/right_c_rod"), 0, 20, 0),
            piece(bb!("large/l8p/left_c_rod"), 0, 16, 4),
            piece(bb!("large/shared/wheels"), 0, 16, 42).mirrored(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 14).mirrored(),
        ],
        shafts: shafts::QUADRUPLE_AXLE_SMALL,
        gear: None,
    },
    Renderer {
        style: "quintuple_axle_pistonless",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl10p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl10p/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl10p/right_c_rod"), 0, 26, 0),
            piece(bb!("extra_large/xl10p/left_c_rod"), 0, 20, 6),
            piece(bb!("extra_large/shared/wheels_b"), 0, 20, 0),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 72).mirrored(),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 36).mirrored(),
        ],
        shafts: shafts::QUINTUPLE_AXLE_LARGE,
        gear: None,
    },
    Renderer {
        style: "quintuple_axle_pistonless",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l10p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/l10p/frame"), 0, 0, 0).scaled(),
            piece(bb!("large/l10p/right_c_rod"), 0, 20, 0),
            piece(bb!("large/l10p/left_c_rod"), 0, 16, 4),
            piece(bb!("large/shared/wheels_b"), 0, 16, 0),
            piece(bb!("large/shared/wheels"), 0, 16, 54).mirrored(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 27).mirrored(),
        ],
        shafts: shafts::QUINTUPLE_AXLE_SMALL,
        gear: None,
    },
    Renderer {
        style: "sextuple_axle_pistonless",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l12lw/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l12p/frame"), 0, 0, 0).turns().scaled(),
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
            rods: &[rod!(Connecting, "large/l12p", "c_rod")],
        }),
    },
];
