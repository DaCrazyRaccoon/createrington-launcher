use super::shafts;
use crate::blocks_bogies::{piece, Renderer, Size};

pub(super) const RENDERERS: &[Renderer] = &[
    Renderer {
        style: "double_axle_rodless",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl4p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl4p/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/shared/wheels_single"), 0, 20, 18).mirrored(),
        ],
        shafts: shafts::DOUBLE_AXLE_LARGE,
        gear: None,
    },
    Renderer {
        style: "double_axle_rodless",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l4p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/l4p/frame"), 0, 0, 0).scaled(),
            piece(bb!("large/shared/wheels_single"), 0, 16, 14).mirrored(),
        ],
        shafts: shafts::DOUBLE_AXLE_SMALL,
        gear: None,
    },
    Renderer {
        style: "triple_axle_extended_rodless",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl6lew/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl6ep/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/wheels_s_b_single"), 0, 20, 0).turns(),
            piece(bb!("extra_large/shared/wheels_single"), 0, 20, 55)
                .turns()
                .back(0, 20, 36),
            piece(bb!("extra_large/shared/wheels_single"), 0, 20, -36)
                .turns()
                .back(0, 20, -55),
        ],
        shafts: shafts::TRIPLE_AXLE_EXTENDED_LARGE,
        gear: None,
    },
    Renderer {
        style: "triple_axle_extended_rodless",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l6lew/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l6ep/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels_s_b_single"), 0, 16, 0).turns(),
            piece(bb!("large/shared/wheels_single"), 0, 16, 38)
                .turns()
                .back(0, 16, 27),
            piece(bb!("large/shared/wheels_single"), 0, 16, -27)
                .turns()
                .back(0, 16, -38),
        ],
        shafts: shafts::TRIPLE_AXLE_EXTENDED_SMALL,
        gear: None,
    },
    Renderer {
        style: "triple_axle_rodless",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl6p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl6p/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/shared/wheels_s_b_single"), 0, 20, 0),
            piece(bb!("extra_large/shared/wheels_single"), 0, 20, 36).mirrored(),
        ],
        shafts: shafts::TRIPLE_AXLE_LARGE,
        gear: None,
    },
    Renderer {
        style: "triple_axle_rodless",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l6p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/l6p/frame"), 0, 0, 0).scaled(),
            piece(bb!("large/shared/wheels_s_b_single"), 0, 16, 0),
            piece(bb!("large/shared/wheels_single"), 0, 16, 27).mirrored(),
        ],
        shafts: shafts::TRIPLE_AXLE_SMALL,
        gear: None,
    },
    Renderer {
        style: "quadruple_axle_rodless",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl8p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl8p/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/shared/wheels_single"), 0, 20, 54).mirrored(),
            piece(bb!("extra_large/shared/wheels_s_b_single"), 0, 20, 18).mirrored(),
        ],
        shafts: shafts::QUADRUPLE_AXLE_LARGE,
        gear: None,
    },
    Renderer {
        style: "quadruple_axle_rodless",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l8p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/l8p/frame"), 0, 0, 0).scaled(),
            piece(bb!("large/shared/wheels_single"), 0, 16, 42).mirrored(),
            piece(bb!("large/shared/wheels_s_b_single"), 0, 16, 14).mirrored(),
        ],
        shafts: shafts::QUADRUPLE_AXLE_SMALL,
        gear: None,
    },
    Renderer {
        style: "quintuple_axle_rodless",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl10p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl10p/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/shared/wheels_b_single"), 0, 20, 0),
            piece(bb!("extra_large/shared/wheels_single"), 0, 20, 72).mirrored(),
            piece(bb!("extra_large/shared/wheels_s_b_single"), 0, 20, 36).mirrored(),
        ],
        shafts: shafts::QUINTUPLE_AXLE_LARGE,
        gear: None,
    },
    Renderer {
        style: "quintuple_axle_rodless",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l10p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/l10p/frame"), 0, 0, 0).scaled(),
            piece(bb!("large/shared/wheels_b_single"), 0, 16, 0),
            piece(bb!("large/shared/wheels_single"), 0, 16, 54).mirrored(),
            piece(bb!("large/shared/wheels_s_b_single"), 0, 16, 27).mirrored(),
        ],
        shafts: shafts::QUINTUPLE_AXLE_SMALL,
        gear: None,
    },
    Renderer {
        style: "sextuple_axle_rodless",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l12lw/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l12p/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels_single"), 0, 16, 70)
                .turns()
                .mirrored(),
            piece(bb!("large/shared/wheels_s_b_single"), 0, 16, 42)
                .turns()
                .mirrored(),
            piece(bb!("large/shared/wheels_b_single"), 0, 16, 14)
                .turns()
                .mirrored(),
        ],
        shafts: shafts::SEXTUPLE_AXLE_SMALL,
        gear: None,
    },
];
