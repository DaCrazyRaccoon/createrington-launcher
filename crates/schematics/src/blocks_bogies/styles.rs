//! Every Blocks & Bogies renderer at rest, transcribed from its 1.21.1 source: positions in sixteenths of a block, `turns` for a part its renderer turns round when the bogey runs backwards, `scaled` for one drawn at 511/512 so it does not flicker against another, `mirrored` for a pair at `z` and `-z`, `back` for a part that moves when the bogey runs backwards.

use super::{piece, shaft_x, shaft_z, Gear, Params, Renderer, Rod, Size, CREATE_WHEELS};

const EXTRA_LARGE_6L: Params = Params::sixteenths([
    32, 11, 4, 32, 11, 4, 6, 55, 30, 17, 3, 14, 7, 5, 9, 55, 20, 0,
]);
const LARGE_6L: Params =
    Params::sixteenths([24, 9, 3, 24, 9, 3, 4, 42, 24, 16, 3, 13, 6, 6, 7, 42, 16, 0]);
const LARGE_12L: Params = Params::sixteenths([
    49, 9, 3, 49, 9, 3, 4, 76, 33, 16, 3, 13, 6, 6, 7, 76, 16, -14,
]);
const EXTRA_LARGE_6S: Params = Params::sixteenths([
    25, 11, 4, 25, 11, 4, 6, 40, 22, 17, 3, 14, 7, 5, 9, 40, 20, 0,
]);
const LARGE_6S: Params =
    Params::sixteenths([16, 9, 3, 16, 9, 3, 4, 27, 18, 16, 3, 13, 6, 6, 7, 27, 16, 0]);
const EXTRA_LARGE_4L: Params = Params::sixteenths([
    32, 11, 4, 32, 11, 4, 6, 58, 33, 17, 3, 14, 7, 5, 9, 40, 20, 18,
]);
const LARGE_4L: Params = Params::sixteenths([
    24, 9, 3, 24, 9, 3, 4, 40, 22, 16, 3, 13, 6, 6, 7, 26, 16, 14,
]);
const EXTRA_LARGE_4XL: Params = Params::sixteenths([
    23, 11, 4, 23, 11, 4, 6, 39, 23, 17, 3, 14, 7, 5, 9, 39, 20, -18,
]);
const LARGE_4XL: Params = Params::sixteenths([
    16, 9, 3, 16, 9, 3, 4, 28, 19, 16, 3, 13, 6, 6, 7, 42, 16, -14,
]);
const EXTRA_LARGE_8L: Params = Params::sixteenths([
    31, 11, 4, 31, 11, 4, 6, 53, 29, 17, 3, 14, 7, 5, 9, 71, 20, -18,
]);
const LARGE_8L: Params = Params::sixteenths([
    24, 9, 3, 24, 9, 3, 4, 44, 26, 16, 3, 13, 6, 6, 7, 58, 16, -14,
]);
const EXTRA_LARGE_10L: Params = Params::sixteenths([
    58, 11, 4, 58, 11, 4, 6, 87, 36, 17, 3, 14, 7, 5, 9, 87, 20, 0,
]);
const LARGE_10L: Params =
    Params::sixteenths([41, 9, 3, 41, 9, 3, 4, 74, 39, 16, 3, 13, 6, 6, 7, 74, 16, 0]);
const EXTRA_LARGE_4S: Params = Params::sixteenths([
    23, 11, 4, 23, 11, 4, 6, 42, 26, 17, 3, 14, 7, 5, 9, 24, 20, 18,
]);
const LARGE_4S: Params = Params::sixteenths([
    15, 9, 3, 15, 9, 3, 4, 25, 17, 16, 3, 13, 6, 6, 7, 11, 16, 14,
]);
const EXTRA_LARGE_8S: Params = Params::sixteenths([
    58, 11, 4, 58, 11, 4, 6, 74, 23, 17, 3, 14, 7, 5, 9, 56, 20, 18,
]);
const LARGE_8S: Params = Params::sixteenths([
    41, 9, 3, 41, 9, 3, 4, 57, 23, 16, 3, 13, 6, 6, 7, 43, 16, 14,
]);
const EXTRA_LARGE_10S: Params = Params::sixteenths([
    33, 11, 4, 33, 11, 4, 6, 72, 46, 17, 3, 14, 7, 5, 9, 72, 20, 0,
]);
const LARGE_10S: Params =
    Params::sixteenths([40, 9, 3, 40, 9, 3, 4, 59, 26, 16, 3, 13, 6, 6, 7, 59, 16, 0]);
const LARGE_12S: Params = Params::sixteenths([
    53, 9, 3, 53, 9, 3, 4, 88, 41, 16, 3, 13, 6, 6, 7, 88, 16, 14,
]);

/// Every bogey block by its path: its size and the style it has when its data names none.
pub(super) const BLOCKS: [(&str, Size, &str); 31] = [
    ("l_020_rot", Size::Small, "single_axle_long"),
    ("l_040_rot", Size::Small, "double_axle_long"),
    ("l_060_rot", Size::Small, "triple_axle_long"),
    ("l_080_rot", Size::Small, "quadruple_axle_long"),
    ("l_0100_rot", Size::Small, "quintuple_axle_long"),
    ("l_0120_rot", Size::Small, "quintuple_axle_long"),
    ("xl_020_rot", Size::Large, "single_axle_long"),
    ("xl_040_rot", Size::Large, "double_axle_long"),
    ("xl_060_rot", Size::Large, "triple_axle_long"),
    ("xl_080_rot", Size::Large, "quadruple_axle_long"),
    ("xl_0100_rot", Size::Large, "quintuple_axle_long"),
    ("l_020", Size::Small, "single_axle_pistonless"),
    ("l_040", Size::Small, "double_axle_pistonless"),
    ("l_060", Size::Small, "triple_axle_pistonless"),
    ("l_080", Size::Small, "quadruple_axle_pistonless"),
    ("l_0100", Size::Small, "quintuple_axle_pistonless"),
    ("l_0120", Size::Small, "quintuple_axle_pistonless"),
    ("xl_020", Size::Large, "single_axle_pistonless"),
    ("xl_040", Size::Large, "double_axle_pistonless"),
    ("xl_060", Size::Large, "triple_axle_pistonless"),
    ("xl_080", Size::Large, "quadruple_axle_pistonless"),
    ("xl_0100", Size::Large, "quintuple_axle_pistonless"),
    ("s_020_trailing", Size::Small, "single_axle_trailing"),
    ("s_040_trailing", Size::Small, "double_axle_trailing"),
    ("s_060_trailing", Size::Small, "triple_axle_trailing"),
    ("s_080_trailing", Size::Small, "quadruple_axle_trailing"),
    ("s_020_standard", Size::Small, "single_axle_bogie"),
    ("s_060_standard", Size::Small, "triple_axle_bogie"),
    ("s_080_standard", Size::Small, "quadruple_axle_bogie"),
    ("s_0100_standard", Size::Small, "quintuple_axle_bogie"),
    ("s_020_offset", Size::Small, "single_axle_offset"),
];

/// Every style's renderer for each size it has.
pub(super) const RENDERERS: &[Renderer] = &[
    Renderer {
        style: "single_axle_trailing",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/t2/frame"), 0, 0, 0).scaled(),
            piece(bb!("small/shared/wheels"), 0, 12, 0),
            shaft_x(0, 12, 0),
            shaft_z(0, 12, 8).mirrored(),
        ],
        gear: None,
    },
    Renderer {
        style: "double_axle_trailing",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/t4/frame"), 0, 0, 0).scaled(),
            piece(bb!("small/shared/wheels"), 0, 12, 16).mirrored(),
            shaft_z(0, 12, 8).mirrored(),
            shaft_x(0, 12, -16).mirrored(),
        ],
        gear: None,
    },
    Renderer {
        style: "triple_axle_trailing",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/t6/frame"), 0, 0, 0).scaled(),
            shaft_z(0, 12, 8).mirrored(),
            piece(bb!("small/shared/wheels"), 0, 12, -16).mirrored(),
            shaft_x(0, 12, -16).mirrored(),
            piece(bb!("small/shared/wheels"), 0, 12, 0),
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
            shaft_x(0, 12, -24).mirrored(),
            piece(bb!("small/shared/wheels"), 0, 12, -8).mirrored(),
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
            shaft_z(0, 12, -8).back(0, 12, 8),
            piece(CREATE_WHEELS, 0, 12, -16).back(0, 12, 16),
        ],
        gear: None,
    },
    Renderer {
        style: "single_axle_bogie",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/s2/frame"), 0, 0, 0).scaled(),
            shaft_z(0, 12, 8).mirrored(),
            piece(CREATE_WHEELS, 0, 12, 0),
        ],
        gear: None,
    },
    Renderer {
        style: "triple_axle_bogie",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/s6/frame"), 0, 0, 0).scaled(),
            shaft_z(0, 12, 8).mirrored(),
            piece(CREATE_WHEELS, 0, 12, -16).mirrored(),
            piece(CREATE_WHEELS, 0, 12, 0),
        ],
        gear: None,
    },
    Renderer {
        style: "quadruple_axle_bogie",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/s8/frame"), 0, 0, 0).scaled(),
            piece(CREATE_WHEELS, 0, 12, -24).mirrored(),
            piece(CREATE_WHEELS, 0, 12, -8).mirrored(),
            shaft_z(0, 12, 16).mirrored(),
        ],
        gear: None,
    },
    Renderer {
        style: "quintuple_axle_bogie",
        size: Size::Small,
        pieces: &[
            piece(bb!("small/s10/frame"), 0, 0, 0).scaled(),
            shaft_z(0, 12, -24).mirrored(),
            shaft_z(0, 12, -8).mirrored(),
            piece(CREATE_WHEELS, 0, 12, -32).mirrored(),
            piece(CREATE_WHEELS, 0, 12, -16).mirrored(),
            piece(CREATE_WHEELS, 0, 12, 0),
        ],
        gear: None,
    },
    Renderer {
        style: "single_axle_pistonless",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl2p/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl2p/belts"), 0, 0, 0).scaled(),
            shaft_z(0, 12, 8).mirrored(),
            shaft_x(0, 12, -16).mirrored(),
            piece(bb!("extra_large/shared/wheels_single"), 0, 20, 0),
        ],
        gear: None,
    },
    Renderer {
        style: "single_axle_pistonless",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l2p/frame"), 0, 0, 0).scaled(),
            piece(bb!("large/l2p/belts"), 0, 0, 0).scaled(),
            shaft_z(0, 12, 8).mirrored(),
            shaft_x(0, 12, -16).mirrored(),
            piece(bb!("large/shared/wheels_single"), 0, 16, 0),
        ],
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
            shaft_z(0, 12, 9).mirrored(),
            shaft_z(0, 12, 28).mirrored(),
            shaft_x(0, 12, 34).mirrored(),
        ],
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
            shaft_z(0, 12, 24).mirrored(),
            shaft_x(0, 12, 30).mirrored(),
        ],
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
            shaft_x(0, 12, 52).mirrored(),
            shaft_z(0, 12, -45).mirrored(),
            shaft_z(0, 12, -27).mirrored(),
            shaft_z(0, 12, -9).mirrored(),
        ],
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
            shaft_z(0, 12, 37).mirrored(),
            shaft_z(0, 12, 14).mirrored(),
            shaft_x(0, 12, 43).mirrored(),
        ],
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
            shaft_x(0, 12, 70).mirrored(),
            shaft_z(0, 12, -63).mirrored(),
            shaft_z(0, 12, -45).mirrored(),
            shaft_z(0, 12, -27).mirrored(),
            shaft_z(0, 12, -9).mirrored(),
        ],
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
            shaft_z(0, 12, 28).mirrored(),
            shaft_z(0, 12, 52).mirrored(),
            shaft_x(0, 12, 58).mirrored(),
        ],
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
            shaft_z(0, 12, 80).mirrored(),
            shaft_x(0, 12, 86).mirrored(),
            shaft_z(0, 12, 56).mirrored(),
            shaft_z(0, 12, 28).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_12L,
            rods: &[rod!(Connecting, "large/l12p", "c_rod")],
        }),
    },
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
    Renderer {
        style: "single_axle_scotch_yoke",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl2c/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl2p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl2c/r_pin"), 0, 26, 0),
            piece(bb!("extra_large/xl2c/l_pin"), 0, 20, 6),
            piece(bb!("extra_large/xl2c/r_slider"), 0, 0, 0),
            piece(bb!("extra_large/xl2c/l_slider"), 0, 0, 6),
            shaft_z(0, 12, 8).mirrored(),
            shaft_x(0, 12, -16).mirrored(),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 0),
        ],
        gear: None,
    },
    Renderer {
        style: "double_axle_scotch_yoke",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl4p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl4c/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl4c/r_pin"), 0, 26, 0),
            piece(bb!("extra_large/xl4c/l_pin"), 0, 20, 6),
            piece(bb!("extra_large/xl4c/r_slider"), 0, 0, 0),
            piece(bb!("extra_large/xl4c/l_slider"), 0, 0, 6),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 18).mirrored(),
            shaft_z(0, 12, 9).mirrored(),
            shaft_z(0, 12, 28).mirrored(),
            shaft_x(0, 12, 34).mirrored(),
        ],
        gear: None,
    },
    Renderer {
        style: "double_axle_scotch_yoke",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l4p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/l4c/frame"), 0, 0, 0).scaled(),
            piece(bb!("large/l4c/r_pin"), 0, 20, 0),
            piece(bb!("large/l4c/l_pin"), 0, 16, 4),
            piece(bb!("large/l4c/r_slider"), 0, 0, 0),
            piece(bb!("large/l4c/l_slider"), 0, 0, 4),
            piece(bb!("large/shared/wheels"), 0, 16, 14).mirrored(),
            shaft_z(0, 12, 24).mirrored(),
            shaft_x(0, 12, 30).mirrored(),
        ],
        gear: None,
    },
    Renderer {
        style: "triple_axle_scotch_yoke",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl6p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl6c/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl6c/r_pin"), 0, 26, 0),
            piece(bb!("extra_large/xl6c/l_pin"), 0, 20, 6),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 0),
            piece(bb!("extra_large/xl6c/r_slider"), 0, 0, 0),
            piece(bb!("extra_large/xl6c/l_slider"), 0, 0, 6),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 36).mirrored(),
            shaft_x(0, 12, 52).mirrored(),
            shaft_z(0, 12, -45).mirrored(),
            shaft_z(0, 12, -27).mirrored(),
            shaft_z(0, 12, -9).mirrored(),
        ],
        gear: None,
    },
    Renderer {
        style: "triple_axle_scotch_yoke",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l6p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/l6c/frame"), 0, 0, 0).scaled(),
            piece(bb!("large/l6c/r_pin"), 0, 20, 0),
            piece(bb!("large/l6c/l_pin"), 0, 16, 4),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 0),
            piece(bb!("large/l6c/r_slider"), 0, 0, 0),
            piece(bb!("large/l6c/l_slider"), 0, 0, 4),
            piece(bb!("large/shared/wheels"), 0, 16, 27).mirrored(),
            shaft_z(0, 12, 37).mirrored(),
            shaft_z(0, 12, 14).mirrored(),
            shaft_x(0, 12, 43).mirrored(),
        ],
        gear: None,
    },
    Renderer {
        style: "quadruple_axle_scotch_yoke",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl8p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl8c/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl8c/r_pin"), 0, 26, 0),
            piece(bb!("extra_large/xl8c/l_pin"), 0, 20, 6),
            piece(bb!("extra_large/xl8c/r_slider"), 0, 0, 0),
            piece(bb!("extra_large/xl8c/l_slider"), 0, 0, 6),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 54).mirrored(),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 18).mirrored(),
            shaft_x(0, 12, 70).mirrored(),
            shaft_z(0, 12, -63).mirrored(),
            shaft_z(0, 12, -45).mirrored(),
            shaft_z(0, 12, -27).mirrored(),
            shaft_z(0, 12, -9).mirrored(),
        ],
        gear: None,
    },
    Renderer {
        style: "quadruple_axle_scotch_yoke",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l8p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/l8c/frame"), 0, 0, 0).scaled(),
            piece(bb!("large/l8c/r_pin"), 0, 20, 0),
            piece(bb!("large/l8c/l_pin"), 0, 16, 4),
            piece(bb!("large/l8c/r_slider"), 0, 0, 0),
            piece(bb!("large/l8c/l_slider"), 0, 0, 4),
            piece(bb!("large/shared/wheels"), 0, 16, 42).mirrored(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 14).mirrored(),
            shaft_z(0, 12, 28).mirrored(),
            shaft_z(0, 12, 52).mirrored(),
            shaft_x(0, 12, 58).mirrored(),
        ],
        gear: None,
    },
    Renderer {
        style: "quintuple_axle_scotch_yoke",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl10p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl10c/frame"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/xl10c/r_pin"), 0, 26, 0),
            piece(bb!("extra_large/xl10c/l_pin"), 0, 20, 6),
            piece(bb!("extra_large/shared/wheels_b"), 0, 20, 0),
            piece(bb!("extra_large/xl10c/r_slider"), 0, 0, 0),
            piece(bb!("extra_large/xl10c/l_slider"), 0, 0, 6),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 72).mirrored(),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 36).mirrored(),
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
        style: "quintuple_axle_scotch_yoke",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l10p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/l10c/frame"), 0, 0, 0).scaled(),
            piece(bb!("large/l10c/r_pin"), 0, 20, 0),
            piece(bb!("large/l10c/l_pin"), 0, 16, 4),
            piece(bb!("large/shared/wheels_b"), 0, 16, 0),
            piece(bb!("large/l10c/r_slider"), 0, 0, 0),
            piece(bb!("large/l10c/l_slider"), 0, 0, 4),
            piece(bb!("large/shared/wheels"), 0, 16, 54).mirrored(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 27).mirrored(),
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
        style: "sextuple_axle_scotch_yoke",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l12lw/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l12c/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l12c/r_pin"), 0, 20, 0),
            piece(bb!("large/l12c/l_pin"), 0, 16, 4),
            piece(bb!("large/l12c/r_slider"), 0, 0, 0),
            piece(bb!("large/l12c/l_slider"), 0, 0, 4),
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
        gear: None,
    },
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
    Renderer {
        style: "double_axle_short",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl4p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl4s/frame"), 0, 0, 0)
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
            params: EXTRA_LARGE_4S,
            rods: &[
                rod!(Connecting, "extra_large/xl4s", "c_rod"),
                rod!(Main, "extra_large/xl4sw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "double_axle_short",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l4p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l4s/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels"), 0, 16, 14)
                .turns()
                .mirrored(),
            shaft_z(0, 12, 24).mirrored(),
            shaft_x(0, 12, 30).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_4S,
            rods: &[
                rod!(Connecting, "large/l4s", "c_rod"),
                rod!(Main, "large/l4sw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "triple_axle_extended_short",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl6lew/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl6se/frame"), 0, 0, 0)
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
            params: EXTRA_LARGE_6S,
            rods: &[
                rod!(Connecting, "extra_large/xl6se", "c_rod"),
                rod!(Main, "extra_large/xl6sw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "triple_axle_extended_short",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l6lew/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l6se/frame"), 0, 0, 0).turns().scaled(),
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
            params: LARGE_6S,
            rods: &[
                rod!(Connecting, "large/l6se", "c_rod"),
                rod!(Main, "large/l6sw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "triple_axle_short",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl6p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl6s/frame"), 0, 0, 0)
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
            params: EXTRA_LARGE_6S,
            rods: &[
                rod!(Connecting, "extra_large/xl6s", "c_rod"),
                rod!(Main, "extra_large/xl6sw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "triple_axle_short",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l6p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l6s/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 0).turns(),
            piece(bb!("large/shared/wheels"), 0, 16, 27)
                .turns()
                .mirrored(),
            shaft_z(0, 12, 37).mirrored(),
            shaft_z(0, 12, 14).mirrored(),
            shaft_x(0, 12, 43).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_6S,
            rods: &[
                rod!(Connecting, "large/l6s", "c_rod"),
                rod!(Main, "large/l6sw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "quadruple_axle_short",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl8p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl8s/frame"), 0, 0, 0)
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
            params: EXTRA_LARGE_8S,
            rods: &[
                rod!(Connecting, "extra_large/xl8s", "c_rod"),
                rod!(Main, "extra_large/xl8sw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "quadruple_axle_short",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l8p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l8s/frame"), 0, 0, 0).turns().scaled(),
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
            params: LARGE_8S,
            rods: &[
                rod!(Connecting, "large/l8s", "c_rod"),
                rod!(Main, "large/l8sw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "quintuple_axle_short",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl10p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl10s/frame"), 0, 0, 0)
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
            params: EXTRA_LARGE_10S,
            rods: &[
                rod!(Connecting, "extra_large/xl10s", "c_rod"),
                rod!(Main, "extra_large/xl10sw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "quintuple_axle_short",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l10p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l10s/frame"), 0, 0, 0).turns().scaled(),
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
            params: LARGE_10S,
            rods: &[
                rod!(Connecting, "large/l10s", "c_rod"),
                rod!(Main, "large/l10sw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "sextuple_axle_short",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l12lw/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l12s/frame"), 0, 0, 0).turns().scaled(),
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
            params: LARGE_12S,
            rods: &[
                rod!(Connecting, "large/l12s", "c_rod"),
                rod!(Main, "large/l12sw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_g"),
            ],
        }),
    },
    Renderer {
        style: "single_axle_walschaerts_long",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl2lw/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl2p/belts"), 0, 0, 0).scaled(),
            piece(bb!("extra_large/shared/wheels"), 0, 20, 0).turns(),
            piece(bb!("extra_large/shared/e_crank"), 0, 20, 0).turns(),
            shaft_z(0, 12, 8).mirrored(),
            shaft_x(0, 12, -16).mirrored(),
        ],
        gear: Some(Gear {
            params: EXTRA_LARGE_6S,
            rods: &[
                rod!(Connecting, "large/l2lw", "c_rod"),
                rod!(Main, "extra_large/xl6sw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_w"),
                rod!(Radius, "extra_large/xl6sw", "r_rod"),
                rod!(ExpansionLink, "extra_large/shared", "e_link"),
                rod!(Eccentric, "extra_large/xl6sw", "e_rod"),
                rod!(CombinationLever, "extra_large/shared", "c_lever"),
                rod!(UnionLink, "extra_large/shared", "u_link"),
                rod!(ValveStem, "extra_large/shared", "v_stem"),
            ],
        }),
    },
    Renderer {
        style: "single_axle_walschaerts_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l2lw/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l2p/belts"), 0, 0, 0).scaled(),
            piece(bb!("large/shared/wheels"), 0, 16, 0).turns(),
            piece(bb!("large/shared/e_crank"), 0, 16, 0).turns(),
            shaft_z(0, 12, 8).mirrored(),
            shaft_x(0, 12, -16).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_6S,
            rods: &[
                rod!(Connecting, "large/l2lw", "c_rod"),
                rod!(Main, "large/l6sw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_w"),
                rod!(ExpansionLink, "large/shared", "e_link"),
                rod!(Eccentric, "large/l6sw", "e_rod"),
                rod!(Radius, "large/l6sw", "r_rod"),
                rod!(UnionLink, "large/shared", "u_link"),
                rod!(CombinationLever, "large/shared", "c_lever"),
                rod!(ValveStem, "large/shared", "v_stem"),
            ],
        }),
    },
    Renderer {
        style: "double_axle_walschaerts_long",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl4p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl4lw/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/e_crank"), 0, 20, 18)
                .turns()
                .back(0, 20, -18),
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
                rod!(Connecting, "extra_large/xl4lw", "c_rod"),
                rod!(Main, "extra_large/xl4lw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_w"),
                rod!(Radius, "extra_large/xl4lw", "r_rod"),
                rod!(ExpansionLink, "extra_large/shared", "e_link"),
                rod!(Eccentric, "extra_large/xl4lw", "e_rod"),
                rod!(CombinationLever, "extra_large/shared", "c_lever"),
                rod!(UnionLink, "extra_large/shared", "u_link"),
                rod!(ValveStem, "extra_large/shared", "v_stem"),
            ],
        }),
    },
    Renderer {
        style: "double_axle_walschaerts_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l4p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l4lw/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/e_crank"), 0, 16, 14)
                .turns()
                .back(0, 16, -14),
            piece(bb!("large/shared/wheels"), 0, 16, 14)
                .turns()
                .mirrored(),
            shaft_z(0, 12, 24).mirrored(),
            shaft_x(0, 12, 30).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_4L,
            rods: &[
                rod!(Connecting, "large/l4lw", "c_rod"),
                rod!(Main, "large/l4lw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_w"),
                rod!(Radius, "large/l4lw", "r_rod"),
                rod!(ExpansionLink, "large/shared", "e_link"),
                rod!(Eccentric, "large/l4lw", "e_rod"),
                rod!(CombinationLever, "large/shared", "c_lever"),
                rod!(UnionLink, "large/shared", "u_link"),
                rod!(ValveStem, "large/shared", "v_stem"),
            ],
        }),
    },
    Renderer {
        style: "double_axle_walschaerts_extra_long",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl4p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl4lew/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/e_crank"), 0, 20, -18)
                .turns()
                .back(0, 20, 18),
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
                rod!(Connecting, "extra_large/xl4lew", "c_rod"),
                rod!(Main, "extra_large/xl4lew", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_w"),
                rod!(Radius, "extra_large/xl4lew", "r_rod"),
                rod!(ExpansionLink, "extra_large/shared", "e_link"),
                rod!(Eccentric, "extra_large/xl4lew", "e_rod"),
                rod!(CombinationLever, "extra_large/shared", "c_lever"),
                rod!(UnionLink, "extra_large/shared", "u_link"),
                rod!(ValveStem, "extra_large/shared", "v_stem"),
            ],
        }),
    },
    Renderer {
        style: "double_axle_walschaerts_extra_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l4p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l4lew/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/e_crank"), 0, 16, -14)
                .turns()
                .back(0, 16, 14),
            piece(bb!("large/shared/wheels"), 0, 16, 14)
                .turns()
                .mirrored(),
            shaft_z(0, 12, 24).mirrored(),
            shaft_x(0, 12, 30).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_4XL,
            rods: &[
                rod!(Connecting, "large/l4lew", "c_rod"),
                rod!(Main, "large/l4lew", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_w"),
                rod!(Radius, "large/l4lew", "r_rod"),
                rod!(ExpansionLink, "large/shared", "e_link"),
                rod!(Eccentric, "large/l4lew", "e_rod"),
                rod!(CombinationLever, "large/shared", "c_lever"),
                rod!(UnionLink, "large/shared", "u_link"),
                rod!(ValveStem, "large/shared", "v_stem"),
            ],
        }),
    },
    Renderer {
        style: "triple_axle_walschaerts_extended_long",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl6lew/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl6lew/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 0).turns(),
            piece(bb!("extra_large/shared/e_crank"), 0, 20, 0).turns(),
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
                rod!(Connecting, "extra_large/xl6lew", "c_rod"),
                rod!(Main, "extra_large/xl6lw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_w"),
                rod!(Radius, "extra_large/xl6lw", "r_rod"),
                rod!(ExpansionLink, "extra_large/shared", "e_link"),
                rod!(Eccentric, "extra_large/xl6lw", "e_rod"),
                rod!(CombinationLever, "extra_large/shared", "c_lever"),
                rod!(UnionLink, "extra_large/shared", "u_link"),
                rod!(ValveStem, "extra_large/shared", "v_stem"),
            ],
        }),
    },
    Renderer {
        style: "triple_axle_walschaerts_extended_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l6lew/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l6lew/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 0).turns(),
            piece(bb!("large/shared/e_crank"), 0, 16, 0).turns(),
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
                rod!(Connecting, "large/l6lew", "c_rod"),
                rod!(Main, "large/l6lw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_w"),
                rod!(ExpansionLink, "large/shared", "e_link"),
                rod!(Eccentric, "large/l6lw", "e_rod"),
                rod!(Radius, "large/l6lw", "r_rod"),
                rod!(UnionLink, "large/shared", "u_link"),
                rod!(CombinationLever, "large/shared", "c_lever"),
                rod!(ValveStem, "large/shared", "v_stem"),
            ],
        }),
    },
    Renderer {
        style: "triple_axle_walschaerts_long",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl6p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl6lw/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/wheels_s_b"), 0, 20, 0).turns(),
            piece(bb!("extra_large/shared/e_crank"), 0, 20, 0).turns(),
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
                rod!(Connecting, "extra_large/xl6lw", "c_rod"),
                rod!(Main, "extra_large/xl6lw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_w"),
                rod!(Radius, "extra_large/xl6lw", "r_rod"),
                rod!(ExpansionLink, "extra_large/shared", "e_link"),
                rod!(Eccentric, "extra_large/xl6lw", "e_rod"),
                rod!(CombinationLever, "extra_large/shared", "c_lever"),
                rod!(UnionLink, "extra_large/shared", "u_link"),
                rod!(ValveStem, "extra_large/shared", "v_stem"),
            ],
        }),
    },
    Renderer {
        style: "triple_axle_walschaerts_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l6p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l6lw/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels_s_b"), 0, 16, 0).turns(),
            piece(bb!("large/shared/e_crank"), 0, 16, 0).turns(),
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
                rod!(Connecting, "large/l6lw", "c_rod"),
                rod!(Main, "large/l6lw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_w"),
                rod!(ExpansionLink, "large/shared", "e_link"),
                rod!(Eccentric, "large/l6lw", "e_rod"),
                rod!(Radius, "large/l6lw", "r_rod"),
                rod!(UnionLink, "large/shared", "u_link"),
                rod!(CombinationLever, "large/shared", "c_lever"),
                rod!(ValveStem, "large/shared", "v_stem"),
            ],
        }),
    },
    Renderer {
        style: "quadruple_axle_walschaerts_long",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl8p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl8lw/frame"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/shared/e_crank"), 0, 20, -18)
                .turns()
                .back(0, 20, 18),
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
                rod!(Connecting, "extra_large/xl8lw", "c_rod"),
                rod!(Main, "extra_large/xl8lw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_w"),
                rod!(Radius, "extra_large/xl8lw", "r_rod"),
                rod!(ExpansionLink, "extra_large/shared", "e_link"),
                rod!(Eccentric, "extra_large/xl8lw", "e_rod"),
                rod!(CombinationLever, "extra_large/shared", "c_lever"),
                rod!(UnionLink, "extra_large/shared", "u_link"),
                rod!(ValveStem, "extra_large/shared", "v_stem"),
            ],
        }),
    },
    Renderer {
        style: "quadruple_axle_walschaerts_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l8p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l8lw/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/e_crank"), 0, 16, -14)
                .turns()
                .back(0, 16, 14),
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
                rod!(Connecting, "large/l8lw", "c_rod"),
                rod!(Main, "large/l8lw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_w"),
                rod!(Radius, "large/l8lw", "r_rod"),
                rod!(ExpansionLink, "large/shared", "e_link"),
                rod!(Eccentric, "large/l8lw", "e_rod"),
                rod!(CombinationLever, "large/shared", "c_lever"),
                rod!(UnionLink, "large/shared", "u_link"),
                rod!(ValveStem, "large/shared", "v_stem"),
            ],
        }),
    },
    Renderer {
        style: "quintuple_axle_walschaerts_long",
        size: Size::Large,
        pieces: &[
            piece(bb!("extra_large/xl10p/belts"), 0, 0, 0)
                .turns()
                .scaled(),
            piece(bb!("extra_large/xl10lw/frame"), 0, 0, 0)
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
                rod!(Connecting, "extra_large/xl10lw", "c_rod"),
                rod!(Main, "extra_large/xl10lw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_w"),
                rod!(Radius, "extra_large/xl10lw", "r_rod"),
                rod!(ExpansionLink, "extra_large/shared", "e_link"),
                rod!(Eccentric, "extra_large/xl10lw", "e_rod"),
                rod!(CombinationLever, "extra_large/shared", "c_lever"),
                rod!(UnionLink, "extra_large/shared", "u_link"),
                rod!(ValveStem, "extra_large/shared", "v_stem"),
            ],
        }),
    },
    Renderer {
        style: "quintuple_axle_walschaerts_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l10p/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l10lw/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/wheels_b"), 0, 16, 0).turns(),
            piece(bb!("large/shared/e_crank"), 0, 16, 0).turns(),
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
                rod!(Connecting, "large/l10lw", "c_rod"),
                rod!(Main, "large/l10lw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_w"),
                rod!(Radius, "large/l10lw", "r_rod"),
                rod!(ExpansionLink, "large/shared", "e_link"),
                rod!(Eccentric, "large/l10lw", "e_rod"),
                rod!(CombinationLever, "large/shared", "c_lever"),
                rod!(UnionLink, "large/shared", "u_link"),
                rod!(ValveStem, "large/shared", "v_stem"),
            ],
        }),
    },
    Renderer {
        style: "sextuple_axle_walschaerts_long",
        size: Size::Small,
        pieces: &[
            piece(bb!("large/l12lw/belts"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/l12lw/frame"), 0, 0, 0).turns().scaled(),
            piece(bb!("large/shared/e_crank"), 0, 16, -14)
                .turns()
                .back(0, 16, 14),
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
                rod!(Connecting, "large/l12lw", "c_rod"),
                rod!(Main, "large/l12lw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_w"),
                rod!(Radius, "large/l12lw", "r_rod"),
                rod!(ExpansionLink, "large/shared", "e_link"),
                rod!(Eccentric, "large/l12lw", "e_rod"),
                rod!(CombinationLever, "large/shared", "c_lever"),
                rod!(UnionLink, "large/shared", "u_link"),
                rod!(ValveStem, "large/shared", "v_stem"),
            ],
        }),
    },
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
            shaft_z(0, 12, 9).mirrored(),
            shaft_z(0, 12, 28).mirrored(),
            shaft_x(0, 12, 34).mirrored(),
        ],
        gear: Some(Gear {
            params: EXTRA_LARGE_4S,
            rods: &[
                rod!(Connecting, "extra_large/xl4sw", "c_rod"),
                rod!(Main, "extra_large/xl4sw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_w"),
                rod!(Radius, "extra_large/xl4sw", "r_rod"),
                rod!(ExpansionLink, "extra_large/shared", "e_link"),
                rod!(Eccentric, "extra_large/xl4sw", "e_rod"),
                rod!(CombinationLever, "extra_large/shared", "c_lever"),
                rod!(UnionLink, "extra_large/shared", "u_link"),
                rod!(ValveStem, "extra_large/shared", "v_stem"),
            ],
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
            shaft_z(0, 12, 24).mirrored(),
            shaft_x(0, 12, 30).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_4S,
            rods: &[
                rod!(Connecting, "large/l4sw", "c_rod"),
                rod!(Main, "large/l4sw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_w"),
                rod!(Radius, "large/l4sw", "r_rod"),
                rod!(ExpansionLink, "large/shared", "e_link"),
                rod!(Eccentric, "large/l4sw", "e_rod"),
                rod!(CombinationLever, "large/shared", "c_lever"),
                rod!(UnionLink, "large/shared", "u_link"),
                rod!(ValveStem, "large/shared", "v_stem"),
            ],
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
            params: EXTRA_LARGE_6S,
            rods: &[
                rod!(Connecting, "extra_large/xl6sew", "c_rod"),
                rod!(Main, "extra_large/xl6sw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_w"),
                rod!(Radius, "extra_large/xl6sw", "r_rod"),
                rod!(ExpansionLink, "extra_large/shared", "e_link"),
                rod!(Eccentric, "extra_large/xl6sw", "e_rod"),
                rod!(CombinationLever, "extra_large/shared", "c_lever"),
                rod!(UnionLink, "extra_large/shared", "u_link"),
                rod!(ValveStem, "extra_large/shared", "v_stem"),
            ],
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
            params: LARGE_6S,
            rods: &[
                rod!(Connecting, "large/l6sew", "c_rod"),
                rod!(Main, "large/l6sw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_w"),
                rod!(Radius, "large/l6sw", "r_rod"),
                rod!(ExpansionLink, "large/shared", "e_link"),
                rod!(Eccentric, "large/l6sw", "e_rod"),
                rod!(CombinationLever, "large/shared", "c_lever"),
                rod!(UnionLink, "large/shared", "u_link"),
                rod!(ValveStem, "large/shared", "v_stem"),
            ],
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
            shaft_x(0, 12, 52).mirrored(),
            shaft_z(0, 12, -45).mirrored(),
            shaft_z(0, 12, -27).mirrored(),
            shaft_z(0, 12, -9).mirrored(),
        ],
        gear: Some(Gear {
            params: EXTRA_LARGE_6S,
            rods: &[
                rod!(Connecting, "extra_large/xl6sw", "c_rod"),
                rod!(Main, "extra_large/xl6sw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_w"),
                rod!(Radius, "extra_large/xl6sw", "r_rod"),
                rod!(ExpansionLink, "extra_large/shared", "e_link"),
                rod!(Eccentric, "extra_large/xl6sw", "e_rod"),
                rod!(CombinationLever, "extra_large/shared", "c_lever"),
                rod!(UnionLink, "extra_large/shared", "u_link"),
                rod!(ValveStem, "extra_large/shared", "v_stem"),
            ],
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
            shaft_z(0, 12, 37).mirrored(),
            shaft_z(0, 12, 14).mirrored(),
            shaft_x(0, 12, 43).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_6S,
            rods: &[
                rod!(Connecting, "large/l6sw", "c_rod"),
                rod!(Main, "large/l6sw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_w"),
                rod!(Radius, "large/l6sw", "r_rod"),
                rod!(ExpansionLink, "large/shared", "e_link"),
                rod!(Eccentric, "large/l6sw", "e_rod"),
                rod!(CombinationLever, "large/shared", "c_lever"),
                rod!(UnionLink, "large/shared", "u_link"),
                rod!(ValveStem, "large/shared", "v_stem"),
            ],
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
            shaft_x(0, 12, 70).mirrored(),
            shaft_z(0, 12, -63).mirrored(),
            shaft_z(0, 12, -45).mirrored(),
            shaft_z(0, 12, -27).mirrored(),
            shaft_z(0, 12, -9).mirrored(),
        ],
        gear: Some(Gear {
            params: EXTRA_LARGE_8S,
            rods: &[
                rod!(Connecting, "extra_large/xl8sw", "c_rod"),
                rod!(Main, "extra_large/xl8sw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_w"),
                rod!(Radius, "extra_large/xl8sw", "r_rod"),
                rod!(ExpansionLink, "extra_large/shared", "e_link"),
                rod!(Eccentric, "extra_large/xl8sw", "e_rod"),
                rod!(CombinationLever, "extra_large/shared", "c_lever"),
                rod!(UnionLink, "extra_large/shared", "u_link"),
                rod!(ValveStem, "extra_large/shared", "v_stem"),
            ],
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
            shaft_z(0, 12, 28).mirrored(),
            shaft_z(0, 12, 52).mirrored(),
            shaft_x(0, 12, 58).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_8S,
            rods: &[
                rod!(Connecting, "large/l8sw", "c_rod"),
                rod!(Main, "large/l8sw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_w"),
                rod!(Radius, "large/l8sw", "r_rod"),
                rod!(ExpansionLink, "large/shared", "e_link"),
                rod!(Eccentric, "large/l8sw", "e_rod"),
                rod!(CombinationLever, "large/shared", "c_lever"),
                rod!(UnionLink, "large/shared", "u_link"),
                rod!(ValveStem, "large/shared", "v_stem"),
            ],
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
            shaft_x(0, 12, 88).mirrored(),
            shaft_z(0, 12, -81).mirrored(),
            shaft_z(0, 12, -63).mirrored(),
            shaft_z(0, 12, -45).mirrored(),
            shaft_z(0, 12, -27).mirrored(),
            shaft_z(0, 12, -9).mirrored(),
        ],
        gear: Some(Gear {
            params: EXTRA_LARGE_10S,
            rods: &[
                rod!(Connecting, "extra_large/xl10sw", "c_rod"),
                rod!(Main, "extra_large/xl10sw", "m_rod"),
                rod!(Piston, "extra_large/shared", "p_rod_w"),
                rod!(Radius, "extra_large/xl10sw", "r_rod"),
                rod!(ExpansionLink, "extra_large/shared", "e_link"),
                rod!(Eccentric, "extra_large/xl10sw", "e_rod"),
                rod!(CombinationLever, "extra_large/shared", "c_lever"),
                rod!(UnionLink, "extra_large/shared", "u_link"),
                rod!(ValveStem, "extra_large/shared", "v_stem"),
            ],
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
            shaft_z(0, 12, 64).mirrored(),
            shaft_x(0, 12, 70).mirrored(),
            shaft_z(0, 12, -41),
            shaft_z(0, 12, -14),
            shaft_z(0, 12, 13),
            shaft_z(0, 12, 40),
        ],
        gear: Some(Gear {
            params: LARGE_10S,
            rods: &[
                rod!(Connecting, "large/l10sw", "c_rod"),
                rod!(Main, "large/l10sw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_w"),
                rod!(Radius, "large/l10sw", "r_rod"),
                rod!(ExpansionLink, "large/shared", "e_link"),
                rod!(Eccentric, "large/l10sw", "e_rod"),
                rod!(CombinationLever, "large/shared", "c_lever"),
                rod!(UnionLink, "large/shared", "u_link"),
                rod!(ValveStem, "large/shared", "v_stem"),
            ],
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
            shaft_z(0, 12, 80).mirrored(),
            shaft_x(0, 12, 86).mirrored(),
            shaft_z(0, 12, 56).mirrored(),
            shaft_z(0, 12, 28).mirrored(),
        ],
        gear: Some(Gear {
            params: LARGE_12S,
            rods: &[
                rod!(Connecting, "large/l12sw", "c_rod"),
                rod!(Main, "large/l12sw", "m_rod"),
                rod!(Piston, "large/shared", "p_rod_w"),
                rod!(Radius, "large/l12sw", "r_rod"),
                rod!(ExpansionLink, "large/shared", "e_link"),
                rod!(Eccentric, "large/l12sw", "e_rod"),
                rod!(CombinationLever, "large/shared", "c_lever"),
                rod!(UnionLink, "large/shared", "u_link"),
                rod!(ValveStem, "large/shared", "v_stem"),
            ],
        }),
    },
];
