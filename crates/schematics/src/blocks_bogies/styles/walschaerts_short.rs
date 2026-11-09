use super::{
    EXTRA_LARGE_10S, EXTRA_LARGE_4S, EXTRA_LARGE_6S, EXTRA_LARGE_8S, LARGE_10S, LARGE_12S,
    LARGE_4S, LARGE_6S, LARGE_8S,
};
use crate::blocks_bogies::{piece, shaft_x, shaft_z, Gear, Renderer, Rod, Size};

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
