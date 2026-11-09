//! Every Blocks & Bogies renderer at rest, transcribed from its 1.21.1 source: positions in sixteenths of a block, `turns` for a part its renderer turns round when the bogey runs backwards, `scaled` for one drawn at 511/512 so it does not flicker against another, `mirrored` for a pair at `z` and `-z`, `back` for a part that moves when the bogey runs backwards.

use super::{Params, Renderer, Size};

mod long;
mod pistonless;
mod rodless;
mod scotch_yoke;
mod short;
mod small;
mod walschaerts_long;
mod walschaerts_short;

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
pub(super) const RENDERERS: [&[Renderer]; 8] = [
    small::RENDERERS,
    pistonless::RENDERERS,
    rodless::RENDERERS,
    scotch_yoke::RENDERERS,
    long::RENDERERS,
    short::RENDERERS,
    walschaerts_long::RENDERERS,
    walschaerts_short::RENDERERS,
];
