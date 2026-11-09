use super::{
    EXTRA_LARGE_10L, EXTRA_LARGE_4L, EXTRA_LARGE_4XL, EXTRA_LARGE_6L, EXTRA_LARGE_6S,
    EXTRA_LARGE_8L, LARGE_10L, LARGE_12L, LARGE_4L, LARGE_4XL, LARGE_6L, LARGE_6S, LARGE_8L,
};
use crate::blocks_bogies::{piece, shaft_x, shaft_z, Gear, Renderer, Rod, Size};

pub(super) const RENDERERS: &[Renderer] = &[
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
];
