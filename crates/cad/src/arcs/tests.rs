//! Lines and arcs: circles stay circles, round corners arcs, other curves a few arcs within the
//! tolerance, and gaps close only when they are small enough.

use kurbo::{BezPath, CubicBez, Point, Rect, Vec2};
use vectorcraft_geom::shapes;

use super::*;
use crate::scene::subpaths;

const TOL: f64 = 0.072; // a thousandth of an inch, in points

fn one(bp: &BezPath, gap: f64) -> Fitted {
    let subs = subpaths(bp);
    assert_eq!(subs.len(), 1);
    outline(&subs[0], TOL, gap).expect("an outline")
}

fn pieces(f: &Fitted) -> (&[Piece], bool) {
    match &f.outline {
        Outline::Contour { pieces, closed, .. } => (pieces, *closed),
        Outline::Circle { .. } => panic!("a contour, not a circle"),
    }
}

/// Every point of `c` lies within `tol` of the pieces, and every piece within `tol` of `c`.
fn within(c: &CubicBez, from: Point, ps: &[Piece], tol: f64) -> bool {
    deviation(c, from, ps) <= tol * 1.01
}

#[test]
fn a_circle_of_four_cubics_is_one_circle_where_it_was_drawn() {
    let f = one(&shapes::ellipse(Rect::new(100.0, 200.0, 136.0, 236.0)).to_bezpath(), 0.0);
    let Outline::Circle { centre, radius } = f.outline else { panic!("a circle: {:?}", f.outline) };
    assert!(centre.distance(Point::new(118.0, 218.0)) < TOL);
    assert!((radius - 18.0).abs() < TOL);
}

#[test]
fn a_large_circle_is_one_circle_though_its_cubics_stray_more_than_the_tolerance() {
    // 20 in across: four cubics stray from the circle by more than a thousandth of an inch.
    let r = 720.0;
    let f = one(&shapes::ellipse(Rect::new(0.0, 0.0, 2.0 * r, 2.0 * r)).to_bezpath(), 0.0);
    let Outline::Circle { centre, radius } = f.outline else { panic!("a circle: {:?}", f.outline) };
    assert!(centre.distance(Point::new(r, r)) < 1e-6 && (radius - r).abs() < 1e-6);
    // A slightly squashed one is no circle.
    let f = one(&shapes::ellipse(Rect::new(0.0, 0.0, 2.0 * r, 2.0 * r - 20.0)).to_bezpath(), 0.0);
    assert!(matches!(f.outline, Outline::Contour { .. }));
}

#[test]
fn a_rounded_rectangle_is_four_lines_and_four_arcs_of_its_corner_radius() {
    let f = one(&shapes::rounded_rectangle(Rect::new(0.0, 0.0, 200.0, 100.0), 12.0).to_bezpath(), 0.0);
    let (ps, closed) = pieces(&f);
    assert!(closed);
    let arcs: Vec<(f64, f64)> =
        ps.iter().filter_map(|p| if let Piece::Arc { radius, turn, .. } = p { Some((*radius, *turn)) } else { None }).collect();
    assert!(arcs.iter().all(|(_, t)| (t.abs() - std::f64::consts::FRAC_PI_2).abs() < 1e-3), "a quarter turn each: {arcs:?}");
    assert_eq!(arcs.len(), 4, "{ps:?}");
    assert!(arcs.iter().all(|(r, _)| (r - 12.0).abs() < TOL));
    assert_eq!(ps.iter().filter(|p| matches!(p, Piece::Line { .. })).count(), 4, "{ps:?}");
}

#[test]
fn a_free_curve_becomes_a_few_arcs_within_the_tolerance() {
    // An S curve: no circle, and an inflection in the middle.
    let c = CubicBez::new((0.0, 0.0), (200.0, -150.0), (100.0, 250.0), (300.0, 100.0));
    let mut bp = BezPath::new();
    bp.move_to(c.p0);
    bp.curve_to(c.p1, c.p2, c.p3);
    let f = one(&bp, 0.0);
    let (ps, closed) = pieces(&f);
    assert!(!closed);
    assert!(ps.iter().any(|p| matches!(p, Piece::Arc { .. })), "true arcs, not lines");
    assert!(ps.len() < 40, "a few pieces, not a pile: {}", ps.len());
    assert!(within(&c, c.p0, ps, TOL), "within the tolerance");
    assert!(f.deviation <= TOL * 1.01);
    assert!(ps.last().is_some_and(|p| p.end().distance(c.p3) < 1e-9), "ends where the curve ends");
    // A tighter tolerance takes more pieces and still holds.
    let tight = outline(&subpaths(&bp)[0], TOL / 10.0, 0.0).unwrap();
    let Outline::Contour { pieces: tp, .. } = &tight.outline else { panic!() };
    assert!(tp.len() > ps.len());
    assert!(within(&c, c.p0, tp, TOL / 10.0));
}

#[test]
fn an_ellipse_is_arcs_that_follow_it_but_not_a_circle() {
    let e = shapes::ellipse(Rect::new(0.0, 0.0, 300.0, 120.0)).to_bezpath();
    let f = one(&e, 0.0);
    let (ps, closed) = pieces(&f);
    assert!(closed && ps.iter().all(|p| matches!(p, Piece::Arc { .. })));
    // Every piece's points lie on the ellipse within the tolerance.
    let mut from = subpaths(&e)[0].start;
    for p in ps {
        for k in 0..=8 {
            let q = point_on(from, p, f64::from(k) / 8.0);
            let (x, y) = ((q.x - 150.0) / 150.0, (q.y - 60.0) / 60.0);
            let r = (x * x + y * y).sqrt();
            assert!((r - 1.0).abs() * 60.0 < TOL * 1.5, "{q:?} off the ellipse");
        }
        from = p.end();
    }
}

#[test]
fn a_small_gap_closes_and_a_large_one_does_not() {
    let mut bp = BezPath::new();
    bp.move_to((0.0, 0.0));
    bp.line_to((100.0, 0.0));
    bp.line_to((100.0, 100.0));
    bp.line_to((0.5, 0.3));
    let near = one(&bp, 1.0);
    assert!(near.gap_closed && pieces(&near).1, "closed");
    assert!(pieces(&near).0.last().is_some_and(|p| p.end() == Point::new(0.0, 0.0)));
    let far = one(&bp, 0.1);
    assert!(!far.gap_closed && !pieces(&far).1, "left open");
}

#[test]
fn an_arc_drawn_as_several_cubics_is_one_arc_and_the_offset_of_an_arc_is_an_arc() {
    // A 120 degree arc of radius 50 as three cubics, and the same arc offset to radius 59.
    for radius in [50.0, 59.0] {
        let mut bp = BezPath::new();
        let c = Point::new(10.0, 20.0);
        let at = |deg: f64| c + Vec2::new(radius * deg.to_radians().cos(), radius * deg.to_radians().sin());
        bp.move_to(at(0.0));
        for k in 0..3 {
            let (a0, a1) = (f64::from(k) * 40.0, f64::from(k + 1) * 40.0);
            let h = 4.0 / 3.0 * ((a1 - a0).to_radians() / 4.0).tan() * radius;
            let (p0, p1) = (at(a0), at(a1));
            let t0 = Vec2::new(-a0.to_radians().sin(), a0.to_radians().cos());
            let t1 = Vec2::new(-a1.to_radians().sin(), a1.to_radians().cos());
            bp.curve_to(p0 + t0 * h, p1 - t1 * h, p1);
        }
        let f = one(&bp, 0.0);
        let (ps, _) = pieces(&f);
        assert_eq!(ps.len(), 1, "one arc: {ps:?}");
        let Piece::Arc { centre, radius: r, turn, .. } = ps[0] else { panic!("an arc") };
        assert!(centre.distance(c) < TOL && (r - radius).abs() < TOL);
        assert!((turn.abs() - 120f64.to_radians()).abs() < 1e-3);
    }
}

#[test]
fn a_straight_cubic_is_a_line() {
    let mut bp = BezPath::new();
    bp.move_to((0.0, 0.0));
    bp.curve_to((10.0, 10.0), (20.0, 20.0), (30.0, 30.0));
    let f = one(&bp, 0.0);
    assert!(matches!(pieces(&f).0, [Piece::Line { .. }]));
}

#[test]
fn bad_numbers_and_points_give_nothing_or_finite_pieces() {
    let mut bp = BezPath::new();
    bp.move_to((5.0, 5.0));
    bp.curve_to((5.0, 5.0), (5.0, 5.0), (5.0, 5.0));
    assert!(outline(&subpaths(&bp)[0], TOL, 0.0).is_none());
    let mut bp = BezPath::new();
    bp.move_to((0.0, 0.0));
    bp.curve_to((1e9, 0.0), (-1e9, 1.0), (1.0, 1.0));
    if let Some(f) = outline(&subpaths(&bp)[0], TOL, 0.0)
        && let Outline::Contour { pieces, .. } = f.outline
    {
        assert!(pieces.iter().all(|p| p.end().x.is_finite() && p.end().y.is_finite()));
    }
}
