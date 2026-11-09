use crate::blocks_bogies::{piece, shaft_x, shaft_z, Renderer, Size};

pub(super) const RENDERERS: &[Renderer] = &[
    Renderer {
        style: "double_axle_rodless",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl4p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl4p/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/shared/wheels_single"), 0, 20, 18).mirrored(),
            shaft_z(0, 12, 9).mirrored(),
            shaft_z(0, 12, 28).mirrored(),
            shaft_x(0, 12, 34).mirrored(),
        ],
        gear: None,
    },
    Renderer {
        style: "double_axle_rodless",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l4p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/l4p/frame"), 0, 0, 0).scaled(),
            piece(bb!("large/shared/wheels_single"), 0, 16, 14).mirrored(),
            shaft_z(0, 12, 24).mirrored(),
            shaft_x(0, 12, 30).mirrored(),
        ],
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
            shaft_x(0, 12, 71).back(0, 12, 52),
            piece(bb!("extra_large/shared/wheels_single"), 0, 20, -36)
                .turns()
                .back(0, 20, -55),
            shaft_x(0, 12, -52).back(0, 12, -71),
            shaft_z(0, 12, -45).mirrored(),
            shaft_z(0, 12, -27).mirrored(),
            shaft_z(0, 12, -9).mirrored(),
            shaft_z(0, 12, 65).back(0, 12, -65),
        ],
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
            shaft_z(0, 12, 48).back(0, 12, 37),
            shaft_z(0, 12, 14).mirrored(),
            shaft_x(0, 12, 54).back(0, 12, 43),
            piece(bb!("large/shared/wheels_single"), 0, 16, -27)
                .turns()
                .back(0, 16, -38),
            shaft_z(0, 12, -37).back(0, 12, -48),
            shaft_x(0, 12, -43).back(0, 12, -54),
            shaft_z(0, 12, 28).back(0, 12, -28),
        ],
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
            shaft_x(0, 12, 52).mirrored(),
            shaft_z(0, 12, -45).mirrored(),
            shaft_z(0, 12, -27).mirrored(),
            shaft_z(0, 12, -9).mirrored(),
        ],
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
            shaft_z(0, 12, 37).mirrored(),
            shaft_z(0, 12, 14).mirrored(),
            shaft_x(0, 12, 43).mirrored(),
        ],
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
            shaft_x(0, 12, 70).mirrored(),
            shaft_z(0, 12, -63).mirrored(),
            shaft_z(0, 12, -45).mirrored(),
            shaft_z(0, 12, -27).mirrored(),
            shaft_z(0, 12, -9).mirrored(),
        ],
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
            shaft_z(0, 12, 28).mirrored(),
            shaft_z(0, 12, 52).mirrored(),
            shaft_x(0, 12, 58).mirrored(),
        ],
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
            shaft_x(0, 12, 88).mirrored(),
            shaft_z(0, 12, -81).mirrored(),
            shaft_z(0, 12, -63).mirrored(),
            shaft_z(0, 12, -45).mirrored(),
            shaft_z(0, 12, -27).mirrored(),
            shaft_z(0, 12, -9).mirrored(),
        ],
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
            shaft_z(0, 12, 64).mirrored(),
            shaft_x(0, 12, 70).mirrored(),
            shaft_z(0, 12, -41),
            shaft_z(0, 12, -14),
            shaft_z(0, 12, 13),
            shaft_z(0, 12, 40),
        ],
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
            shaft_z(0, 12, 80).mirrored(),
            shaft_x(0, 12, 86).mirrored(),
            shaft_z(0, 12, 56).mirrored(),
            shaft_z(0, 12, 28).mirrored(),
        ],
        gear: None,
    },
];
