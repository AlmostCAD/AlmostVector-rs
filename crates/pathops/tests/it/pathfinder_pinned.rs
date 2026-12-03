//! The exact output of every Pathfinder operation, pinned so that work on the windings and the
//! coverage tests can't change it: overlapping ellipses, rectangles and stars (even-odd and
//! non-zero, repeated keys for Merge) at a few counts.

use vectorcraft_geom::{FillRule, PathData, Point, Rect, SubPath, shapes};
use vectorcraft_pathops::{PathfinderOp, Shape, pathfinder};

fn shapes_of(n: usize, seed: u64) -> Vec<Shape> {
    let mut r = seed | 1;
    let mut next = || {
        r ^= r << 13;
        r ^= r >> 7;
        r ^= r << 17;
        (r % 1_000_000) as f64 / 1_000_000.0
    };
    (0..n)
        .map(|i| {
            let (x, y, s) = (next() * 200.0, next() * 150.0, 15.0 + next() * 40.0);
            let path = match i % 3 {
                0 => shapes::ellipse(Rect::from_center_size(Point::new(x, y), (2.0 * s, 1.4 * s))),
                1 => shapes::rectangle(Rect::new(x, y, x + 1.5 * s, y + s)),
                _ => star(Point::new(x, y), s, s / 2.0),
            };
            let rule = if i % 4 == 3 { FillRule::EvenOdd } else { FillRule::NonZero };
            Shape::new(path, rule, (i % 5) as u64)
        })
        .collect()
}

/// Builds a star as `shapes::star(center, r1, r2, 5, 0.3)` does, with the cosines and sines read
/// from `STAR_UNIT_VECTORS`.
fn star(center: Point, r1: f64, r2: f64) -> PathData {
    let pts: Vec<Point> = STAR_UNIT_VECTORS
        .iter()
        .enumerate()
        .map(|(i, &(cos, sin))| {
            let r = if i % 2 == 0 { r1 } else { r2 };
            Point::new(center.x + r * f64::from_bits(cos), center.y + r * f64::from_bits(sin))
        })
        .collect();
    PathData::single(SubPath::polyline(&pts, true))
}

/// Each row holds the correctly rounded cosine and sine, as bits, of one of the 10 angles that
/// `shapes::star` computes for 5 points and a rotation of 0.3°. A platform's libm can differ from
/// them in the last bit.
const STAR_UNIT_VECTORS: [(u64, u64); 10] = [
    (0x3f75_724e_56b4_2a6c, 0xbfef_ffe3_40b4_d4f6),
    (0x3fe2_f1c5_9f37_cbf7, 0xbfe9_ca2a_1be5_b900),
    (0x3fee_7c33_ee44_9408, 0xbfd3_7547_1564_f9f7),
    (0x3fee_61b1_8a0e_c1cb, 0x3fd4_1873_d064_86bd),
    (0x3fe2_ac5e_9e54_9166, 0x3fe9_fc96_97b3_dc51),
    (0xbf75_724e_56b4_29df, 0x3fef_ffe3_40b4_d4f6),
    (0xbfe2_f1c5_9f37_cbf5, 0x3fe9_ca2a_1be5_b901),
    (0xbfee_7c33_ee44_9407, 0x3fd3_7547_1564_f9fd),
    (0xbfee_61b1_8a0e_c1cc, 0xbfd4_1873_d064_86b7),
    (0xbfe2_ac5e_9e54_9169, 0xbfe9_fc96_97b3_dc4f),
];

fn fnv(s: &str) -> u64 {
    s.bytes().fold(0xcbf2_9ce4_8422_2325, |h, b| (h ^ u64::from(b)).wrapping_mul(0x100_0000_01b3))
}

#[test]
fn every_pathfinder_operation_is_pinned() {
    use PathfinderOp::*;
    let ops = [Unite, MinusFront, MinusBack, Intersect, Exclude, Divide, Trim, Merge, Crop, Outline];
    let mut got = vec![];
    for (n, seed) in [(2, 3), (5, 7), (12, 11), (30, 13)] {
        let input = shapes_of(n, seed);
        for op in ops {
            let out = pathfinder(op, &input);
            let text: String = out.iter().map(|s| format!("{}|{:?}|{:?};", s.key, s.rule, s.path)).collect();
            got.push(fnv(&text));
        }
    }
    assert_eq!(got.len(), PINNED.len());
    assert_eq!(got, PINNED);
}

/// Computed with the dense windings (main at b08482d6), then again when results took their true
/// arcs (docs/arcs.md, step D): an arc's bulge and handles are worked out without sin, atan2 or
/// hypot, so these are the same on every platform.
const PINNED: [u64; 40] = [
    0x9c2c_5999_b200_ff21,
    0x2639_e18e_0f3c_e6a4,
    0xa0e6_2769_424c_62e0,
    0x4067_2cfa_2f1f_64b8,
    0x477e_a764_980f_4e30,
    0x7801_c590_ae71_f360,
    0x76d6_b650_572a_e367,
    0x76d6_b650_572a_e367,
    0x12f4_c89b_0e01_8efd,
    0xbf6d_bcb3_fd24_40e7,
    0xd3ed_c7ce_43fe_556e,
    0xfd47_8e84_9fcf_ee38,
    0x25d5_f4b2_9518_57fb,
    0xcbf2_9ce4_8422_2325,
    0x1842_b411_4091_40c0,
    0xbd7d_023b_5b69_854c,
    0x001f_52b7_9f37_bffe,
    0x001f_52b7_9f37_bffe,
    0xcbf2_9ce4_8422_2325,
    0xc541_69a3_45b6_f436,
    0x00ea_a763_3436_7535,
    0xb61a_923e_b37e_1b3d,
    0x32ca_e0b4_416d_a8c0,
    0xcbf2_9ce4_8422_2325,
    0xd05e_42df_29c9_9a38,
    0x9bd3_1d3f_988b_5b27,
    0x86ad_6f6b_d135_9333,
    0x879e_86e9_f359_e1eb,
    0xaca9_a556_2684_675f,
    0xab51_c125_2d77_cd87,
    0x19cc_b83f_5f02_d19e,
    0xcbf2_9ce4_8422_2325,
    0xb287_3fe5_3ba5_f7a4,
    0xcbf2_9ce4_8422_2325,
    0x0c68_f93e_1153_1a7c,
    0x460d_449a_bff6_0de2,
    0xb042_dd7b_6cf7_65e0,
    0x7cff_e0d8_0c02_5fd9,
    0x0b73_e9d6_94e8_6daa,
    0x8adf_3780_28da_e74e,
];
