//! True arc segments (docs/arcs.md): a segment that is a circular arc carries its bulge,
//! `b = tan(sweep / 4)`, on the anchor it leaves ([`Anchor::arc`]), with the sign the DXF gives it:
//! positive when the arc turns counter-clockwise **on the page** (the document is y down, so that is
//! a clockwise turn in document coordinates).
//!
//! The anchor's handles stay the arc's cubic, so everything that draws or measures cubics keeps
//! working. The bulge is checked against them before it is used ([`SubPath::arc_at`]): an edit
//! that reshaped the segment, or a wrong bulge in a file, leaves a segment that is the cubic it is.

use kurbo::{Affine, Point, Vec2};

use crate::path::{Anchor, AnchorKind, PathData, SubPath};

/// The largest bulge a segment may have: a quarter turn (`tan(pi / 8)`), with room for rounding.
/// A quarter circle's cubic strays from it by 0.03% of the radius; a longer arc's cubic would not
/// be a faithful picture of it, so longer arcs are made of several segments ([`arc_anchors`]).
pub const MAX_BULGE: f64 = 0.414_213_6;

/// How far (relative to the chord) a handle may be from where the bulge puts it for the segment to
/// still be that arc: rounding through transforms and files, never a reshaped segment.
const AGREE: f64 = 1e-6;

/// A page point (y up) for a document point (y down), and back: the same flip.
fn page(p: Point) -> Point {
    Point::new(p.x, -p.y)
}

// The arc of a bulge is worked out with +, -, *, / and sqrt only, which every platform rounds the
// same way (unlike sin, atan2 or hypot): so a path operation's arcs, and the files and pinned
// results made from them, are the same on every system.

/// The length of `v` (sqrt, not hypot: the same on every platform).
fn norm(v: Vec2) -> f64 {
    (v.x * v.x + v.y * v.y).sqrt()
}

/// The bulge of the arc that leaves its start along `start` with the chord `chord` (page
/// vectors): `tan(-phi / 2)` for the turn `phi` from the chord to the start, as
/// `-sin(phi) / (1 + cos(phi))`. Not finite for a start pointing back along the chord.
fn bulge_from_start(chord: Vec2, start: Vec2) -> f64 {
    -chord.cross(start) / (norm(chord) * norm(start) + chord.dot(start))
}

/// The cosine and sine of half an arc's sweep (`2 · atan(b)`), the sine signed as the bulge.
fn half_sweep(b: f64) -> (f64, f64) {
    let d = 1.0 + b * b;
    ((1.0 - b * b) / d, 2.0 * b / d)
}

/// The arc from `p0` to `p3` with bulge `b`: its centre, its radius and its sweep in radians
/// (counter-clockwise on the page positive). `None` for a bulge of 0, one past [`MAX_BULGE`], a
/// chord with no length or numbers that are not finite.
pub fn arc_of(p0: Point, p3: Point, b: f64) -> Option<(Point, f64, f64)> {
    if !(b.is_finite() && b != 0.0 && b.abs() <= MAX_BULGE && p0.is_finite() && p3.is_finite()) {
        return None;
    }
    let (q0, q3) = (page(p0), page(p3));
    let chord = q3 - q0;
    let len = norm(chord);
    if len < 1e-12 {
        return None;
    }
    let sweep = 4.0 * b.atan();
    // Half the chord over the sine of half the sweep (`2b / (1 + b²)`).
    let radius = len * (1.0 + b * b) / (4.0 * b.abs());
    // The centre is off the chord's middle by the radius times the cosine of half the sweep, to
    // the left of the chord for a counter-clockwise arc under a half turn.
    let mid = q0.midpoint(q3);
    let left = Vec2::new(-chord.y, chord.x) / len;
    let off = len * (1.0 - b * b) / (4.0 * b.abs());
    let centre = mid + left * (off * b.signum());
    Some((page(centre), radius, sweep))
}

/// The cubic handles of the arc from `p0` to `p3` with bulge `b` (the out handle of `p0`, the in
/// handle of `p3`): along the arc's tangents, `4/3 · b · r` long. `None` where [`arc_of`] is.
pub fn arc_handles(p0: Point, p3: Point, b: f64) -> Option<(Point, Point)> {
    arc_of(p0, p3, b)?;
    let (q0, q3) = (page(p0), page(p3));
    let chord = q3 - q0;
    let len = norm(chord);
    let u = chord / len;
    // The tangents are the chord turned back and on by half the sweep; the handles are
    // 4/3 · |b| · r = len · (1 + b²) / 3 long.
    let (c, s) = half_sweep(b);
    let start = Vec2::new(u.x * c + u.y * s, u.y * c - u.x * s);
    let end = Vec2::new(u.x * c - u.y * s, u.y * c + u.x * s);
    let k = len * (1.0 + b * b) / 3.0;
    Some((page(q0 + start * k), page(q3 - end * k)))
}

/// A corner anchor at `p` whose out segment is an arc with bulge `b` (its handles are set by
/// [`SubPath::set_arc`] or [`arc_anchors`]).
pub fn arc_anchor(p: Point, b: f64) -> Anchor {
    Anchor { arc: b, ..Anchor::corner(p) }
}

/// The anchors of an arc about `centre` of `radius` from page angle `start` sweeping `sweep`
/// radians (counter-clockwise on the page positive), as segments of at most a quarter turn: the
/// first anchor has no in handle and the last no out handle. Empty for a radius or sweep of
/// nothing.
pub fn arc_anchors(centre: Point, radius: f64, start: f64, sweep: f64) -> Vec<Anchor> {
    if !(radius.is_finite() && radius > 0.0 && sweep.is_finite() && sweep != 0.0 && centre.is_finite()) {
        return vec![];
    }
    let n = (sweep.abs() / std::f64::consts::FRAC_PI_2 - 1e-9).ceil().max(1.0) as usize;
    let step = sweep / n as f64;
    let b = (step / 4.0).tan();
    let at = |k: usize| {
        let a = start + step * k as f64;
        page(page(centre) + Vec2::from_angle(a) * radius)
    };
    let mut out: Vec<Anchor> = (0..=n).map(|k| Anchor { arc: if k < n { b } else { 0.0 }, ..Anchor::corner(at(k)) }).collect();
    for k in 0..n {
        if let Some((h0, h1)) = arc_handles(out[k].p, out[k + 1].p, b) {
            out[k].h_out = h0;
            out[k + 1].h_in = h1;
        }
    }
    for a in &mut out {
        if a.has_in() && a.has_out() {
            a.kind = AnchorKind::Smooth;
        }
    }
    out
}

/// Is `a` a similarity (turns, uniform scales, moves and reflections): what keeps a circle a
/// circle? Its scale factor's sign tells a reflection.
fn similarity(a: Affine) -> Option<f64> {
    let [m00, m10, m01, m11, ..] = a.as_coeffs();
    let (sx, sy) = (m00.hypot(m10), m01.hypot(m11));
    let size = sx.max(sy);
    if !(size.is_finite() && size > 0.0) {
        return None;
    }
    let same = (sx - sy).abs() <= 1e-9 * size && (m00 * m01 + m10 * m11).abs() <= 1e-9 * size * size;
    same.then_some(m00 * m11 - m01 * m10)
}

/// The bulge of an anchor after transform `a`: kept by a similarity, its sign turned by a
/// reflection, none after any other transform (a circle is no longer a circle).
pub(crate) fn transformed_bulge(b: f64, a: Affine) -> f64 {
    if b == 0.0 {
        return 0.0;
    }
    match similarity(a) {
        Some(det) if det > 0.0 => b,
        Some(det) if det < 0.0 => -b,
        _ => 0.0,
    }
}

/// The bulge of the arc a cubic from `p0` to `p3` with handles `h0`, `h1` is drawn as, when its
/// handles are where an arc of at most a quarter turn puts them within `tol` (relative to the
/// chord): its sweep is twice the turn from the chord to the start handle.
fn bulge_of_cubic(p0: Point, h0: Point, h1: Point, p3: Point, tol: f64) -> Option<f64> {
    let (q0, q1, q3) = (page(p0), page(h0), page(p3));
    let (chord, start) = (q3 - q0, q1 - q0);
    if norm(chord) < 1e-12 || norm(start) < 1e-12 {
        return None;
    }
    let b = bulge_from_start(chord, start);
    let (a, z) = arc_handles(p0, p3, b)?;
    let reach = tol * norm(p3 - p0);
    (norm(a - h0) <= reach && norm(z - h1) <= reach).then_some(b)
}

impl SubPath {
    /// Give each cubic segment drawn exactly as an arc (its handles where the arc's cubic puts
    /// them, as the shape tools draw circles and round corners) its bulge. Segments with a bulge
    /// already, lines and other cubics are left as they are.
    pub fn mark_arcs(&mut self) {
        let n = self.anchors.len();
        for i in 0..self.segment_count() {
            let (Some(a), Some(z)) = (self.anchors.get(i).copied(), self.anchors.get((i + 1) % n).copied()) else { continue };
            if a.arc != 0.0 || self.segment_is_line(i) {
                continue;
            }
            if let Some(b) = bulge_of_cubic(a.p, a.h_out, z.h_in, z.p, AGREE)
                && let Some(x) = self.anchors.get_mut(i)
            {
                x.arc = b;
            }
        }
    }

    /// Make each cubic segment that lies on a circle within `rel` of its radius (and within the
    /// quarter turn a segment may sweep) into that arc: its handles become the arc's and its anchor
    /// carries the bulge. For the results of path operations, whose cubics are pieces of the arcs
    /// they were made from (docs/arcs.md, step D).
    pub fn recover_arcs(&mut self, rel: f64) {
        use kurbo::ParamCurve;
        let n = self.anchors.len();
        for i in 0..self.segment_count() {
            if self.arc_at(i).is_some() || self.segment_is_line(i) {
                continue;
            }
            let c = self.segment(i);
            let (q0, q1) = (page(c.p0), page(c.p1));
            let (chord, start) = (page(c.p3) - q0, q1 - q0);
            if norm(chord) < 1e-9 || norm(start) < 1e-12 {
                continue;
            }
            let b = bulge_from_start(chord, start);
            let Some((centre, radius, _)) = arc_of(c.p0, c.p3, b) else { continue };
            let on = (1..8).all(|k| (norm(c.eval(f64::from(k) / 8.0) - centre) - radius).abs() <= rel * radius);
            // the end tangent must agree too, within a third of a degree: the cubic ends along the
            // circle (a piece of a quarter circle's cubic is off it by about a tenth of a degree)
            let Some((_, h1)) = arc_handles(c.p0, c.p3, b) else { continue };
            let (t1, want) = (c.p3 - c.p2, c.p3 - h1);
            let along = norm(t1) > 1e-12 && t1.cross(want).abs() <= 6e-3 * norm(t1) * norm(want) && t1.dot(want) > 0.0;
            if on && along && self.anchors.get((i + 1) % n).is_some() {
                self.set_arc(i, b);
            }
        }
    }

    /// The bulge of segment `i` when it is a true arc: its anchor carries one and the segment's
    /// cubic is that arc's (within rounding). `None` for a line, a cubic, a reshaped arc or a bulge
    /// that does not agree with the handles.
    pub fn arc_at(&self, i: usize) -> Option<f64> {
        if i >= self.segment_count() {
            return None;
        }
        let n = self.anchors.len();
        let (a, z) = (self.anchors.get(i)?, self.anchors.get((i + 1) % n)?);
        if a.arc == 0.0 {
            return None;
        }
        let (h0, h1) = arc_handles(a.p, z.p, a.arc)?;
        let tol = AGREE * norm(z.p - a.p).max(1e-9);
        (norm(a.h_out - h0) <= tol && norm(z.h_in - h1) <= tol).then_some(a.arc)
    }

    /// Make segment `i` the arc of bulge `b` from its anchor to the next: the handles become the
    /// arc's and the anchor carries the bulge. False, with no change, where there is no such segment
    /// or no such arc ([`arc_of`]).
    pub fn set_arc(&mut self, i: usize, b: f64) -> bool {
        if i >= self.segment_count() {
            return false;
        }
        let n = self.anchors.len();
        let j = (i + 1) % n;
        let (Some(a), Some(z)) = (self.anchors.get(i).copied(), self.anchors.get(j).copied()) else { return false };
        let Some((h0, h1)) = arc_handles(a.p, z.p, b) else { return false };
        if let Some(a) = self.anchors.get_mut(i) {
            a.h_out = h0;
            a.arc = b;
        }
        if let Some(z) = self.anchors.get_mut(j) {
            z.h_in = h1;
        }
        true
    }

    /// Drop every bulge that does not stand for its segment ([`Self::arc_at`]). True when one was
    /// dropped.
    pub fn settle_arcs(&mut self) -> bool {
        let wrong: Vec<usize> =
            (0..self.anchors.len()).filter(|&i| self.anchors.get(i).is_some_and(|a| a.arc != 0.0) && self.arc_at(i).is_none()).collect();
        for &i in &wrong {
            if let Some(a) = self.anchors.get_mut(i) {
                a.arc = 0.0;
            }
        }
        !wrong.is_empty()
    }

    /// The bulges of the segments as they will be once the anchors are reversed: segment `i`'s
    /// bulge moves to the anchor it ended on, with its sign turned.
    pub(crate) fn reversed_bulges(&self) -> Vec<f64> {
        let n = self.anchors.len();
        let arcs: Vec<f64> = (0..n).map(|i| self.arc_at(i).unwrap_or(0.0)).collect();
        (0..n)
            .map(|k| {
                let j = n - 1 - k;
                match (j, self.closed) {
                    (0, true) => -arcs[n - 1],
                    (0, false) => 0.0,
                    _ => -arcs[j - 1],
                }
            })
            .collect()
    }

    /// Split arc segment `seg` (bulge `b`) at the point of the arc nearest `near`: two arcs, the new
    /// anchor on the circle. The index of the new anchor, or `None` (no change) when the point is at
    /// an end.
    pub(crate) fn split_arc(&mut self, seg: usize, b: f64, near: Point) -> Option<usize> {
        let n = self.anchors.len();
        let (a, z) = (*self.anchors.get(seg)?, *self.anchors.get((seg + 1) % n)?);
        let (centre, radius, sweep) = arc_of(a.p, z.p, b)?;
        let c = page(centre);
        let start = (page(a.p) - c).atan2();
        let at = (page(near) - c).atan2();
        // The part of the sweep from the start to the point, in the sweep's direction.
        let mut part = (at - start) * sweep.signum();
        part = part.rem_euclid(std::f64::consts::TAU) * sweep.signum();
        let first = part;
        if first.abs() < 1e-9 || (sweep - first).abs() < 1e-9 || first.abs() > sweep.abs() {
            return None;
        }
        let mid = page(c + Vec2::from_angle(start + first) * radius);
        let (b1, b2) = ((first / 4.0).tan(), ((sweep - first) / 4.0).tan());
        let mut anchor = Anchor { arc: b2, kind: AnchorKind::Smooth, ..Anchor::corner(mid) };
        let (h0, h1) = arc_handles(a.p, mid, b1)?;
        let (h2, h3) = arc_handles(mid, z.p, b2)?;
        anchor.h_in = h1;
        anchor.h_out = h2;
        if let Some(x) = self.anchors.get_mut(seg) {
            x.h_out = h0;
            x.arc = b1;
        }
        let j = (seg + 1) % n;
        if let Some(x) = self.anchors.get_mut(j) {
            x.h_in = h3;
        }
        self.anchors.insert(seg + 1, anchor);
        Some(seg + 1)
    }
}

impl PathData {
    /// [`SubPath::mark_arcs`] on every subpath.
    pub fn mark_arcs(&mut self) {
        for sp in &mut self.subpaths {
            sp.mark_arcs();
        }
    }

    /// [`SubPath::recover_arcs`] on every subpath.
    pub fn recover_arcs(&mut self, rel: f64) {
        for sp in &mut self.subpaths {
            sp.recover_arcs(rel);
        }
    }

    /// [`SubPath::settle_arcs`] on every subpath: true when a bulge was dropped.
    pub fn settle_arcs(&mut self) -> bool {
        self.subpaths.iter_mut().fold(false, |any, sp| sp.settle_arcs() | any)
    }

    /// How many segments are true arcs ([`SubPath::arc_at`]).
    pub fn arc_count(&self) -> usize {
        self.subpaths.iter().map(|sp| (0..sp.segment_count()).filter(|&i| sp.arc_at(i).is_some()).count()).sum()
    }
}

#[cfg(test)]
mod tests {
    use kurbo::ParamCurve;

    use super::*;
    use crate::path::PathData;

    fn circle() -> PathData {
        let mut anchors = arc_anchors(Point::new(100.0, 100.0), 50.0, 0.0, std::f64::consts::TAU);
        anchors.pop();
        let mut sp = SubPath::new(anchors, true);
        // the closing segment, from the last anchor round to the first
        let last = sp.anchors.len() - 1;
        let b = sp.anchors.get(0).map_or(0.0, |a| a.arc);
        sp.set_arc(last, b);
        PathData::single(sp)
    }

    #[test]
    fn a_circle_is_four_quarter_arcs_on_its_circle() {
        let c = circle();
        assert_eq!(c.arc_count(), 4);
        let sp = &c.subpaths[0];
        for i in 0..4 {
            let (centre, r, sweep) = arc_of(sp.anchors[i].p, sp.anchors[(i + 1) % 4].p, sp.arc_at(i).unwrap()).unwrap();
            assert!(centre.distance(Point::new(100.0, 100.0)) < 1e-9 && (r - 50.0).abs() < 1e-9 && sweep > 0.0, "{centre:?} {r} {sweep}");
        }
        // counter-clockwise on the page: the shoelace area in y-down document space is negative
        assert!(sp.signed_area() < 0.0);
    }

    #[test]
    fn the_arcs_survive_turns_uniform_scales_and_reflections_and_not_a_stretch() {
        let c = circle();
        let turned = c.transformed(Affine::rotate(0.7).then_scale(2.5).then_translate(Vec2::new(30.0, -8.0)));
        assert_eq!(turned.arc_count(), 4);
        let mirrored = c.transformed(Affine::FLIP_X);
        assert_eq!(mirrored.arc_count(), 4);
        assert!(mirrored.subpaths[0].arc_at(0).unwrap() < 0.0, "a reflection turns the arcs the other way");
        let stretched = c.transformed(Affine::scale_non_uniform(2.0, 1.0));
        assert_eq!(stretched.arc_count(), 0, "an ellipse has no arcs");
    }

    #[test]
    fn a_reversed_path_keeps_its_arcs_turning_the_other_way() {
        let mut c = circle();
        c.reverse();
        assert_eq!(c.arc_count(), 4);
        assert!(c.subpaths[0].arc_at(0).unwrap() < 0.0);
        let mut open = SubPath::new(arc_anchors(Point::ZERO, 10.0, 0.0, 2.0), false);
        let before = open.arc_at(0).unwrap();
        open.reverse();
        assert_eq!(PathData::single(open.clone()).arc_count(), 2);
        assert!((open.arc_at(0).unwrap() + before).abs() < 1e-12);
    }

    #[test]
    fn a_point_added_on_an_arc_makes_two_arcs_on_the_same_circle() {
        let mut c = circle();
        let sp = &mut c.subpaths[0];
        let t = sp.segment(0).eval(0.3);
        let i = sp.insert_anchor(0, 0.3);
        assert_eq!(i, 1);
        assert!(sp.anchors[1].p.distance(t) < 0.05);
        assert!((sp.anchors[1].p.distance(Point::new(100.0, 100.0)) - 50.0).abs() < 1e-9);
        assert_eq!(c.arc_count(), 5);
    }

    #[test]
    fn a_wrong_bulge_is_not_an_arc_and_settling_drops_it() {
        let mut c = circle();
        // a bulge for a half turn where the handles draw a quarter, as a hand-edited file might have
        c.subpaths[0].anchors.get_mut(1).unwrap().arc = 0.3;
        assert_eq!(c.arc_count(), 3);
        assert!(c.settle_arcs());
        assert_eq!(c.subpaths[0].anchors[1].arc, 0.0);
        // one dragged anchor makes the segments into it cubics
        let mut d = circle();
        d.subpaths[0].anchors.get_mut(2).unwrap().translate(Vec2::new(5.0, 0.0));
        assert_eq!(d.arc_count(), 2);
    }

    #[test]
    fn exact_arc_cubics_are_marked_and_pieces_of_arcs_recovered() {
        let mut c = circle();
        for sp in &mut c.subpaths {
            for a in sp.anchors.iter_mut() {
                a.arc = 0.0;
            }
        }
        let mut marked = c.clone();
        marked.mark_arcs();
        assert_eq!(marked.arc_count(), 4);
        // a piece of an arc's cubic is near the circle but not drawn as an arc: recovered, not marked
        let piece = c.subpaths[0].segment(0).subsegment(0.2..0.7);
        let mut sp =
            SubPath::new(vec![Anchor { h_out: piece.p1, ..Anchor::corner(piece.p0) }, Anchor { h_in: piece.p2, ..Anchor::corner(piece.p3) }], false);
        sp.mark_arcs();
        assert_eq!(sp.arc_at(0), None);
        sp.recover_arcs(5e-4);
        assert!(sp.arc_at(0).is_some());
        let (centre, r, _) = arc_of(sp.anchors[0].p, sp.anchors[1].p, sp.arc_at(0).unwrap()).unwrap();
        assert!(centre.distance(Point::new(100.0, 100.0)) < 0.05 && (r - 50.0).abs() < 0.05, "{centre:?} {r}");
        // a curve that is no arc stays a cubic
        let mut s = SubPath::new(
            vec![
                Anchor { h_out: Point::new(30.0, 0.0), ..Anchor::corner(Point::ZERO) },
                Anchor { h_in: Point::new(30.0, 0.0), ..Anchor::corner(Point::new(40.0, 40.0)) },
            ],
            false,
        );
        s.recover_arcs(5e-4);
        s.mark_arcs();
        assert_eq!(s.arc_at(0), None);
    }

    #[test]
    fn the_shape_tools_draw_circles_and_round_corners_as_arcs_and_ellipses_as_cubics() {
        use kurbo::Rect;
        assert_eq!(crate::shapes::ellipse(Rect::new(0.0, 0.0, 72.0, 72.0)).arc_count(), 4);
        assert_eq!(crate::shapes::ellipse(Rect::new(0.0, 0.0, 72.0, 36.0)).arc_count(), 0);
        assert_eq!(crate::shapes::rounded_rectangle(Rect::new(0.0, 0.0, 300.0, 200.0), 18.0).arc_count(), 4);
        let pie = crate::shapes::ellipse_arc(Rect::new(0.0, 0.0, 72.0, 72.0), 0.0, 135.0, crate::shapes::EllipseMode::Slice);
        assert_eq!(pie.arc_count(), 2);
        // a circle drawn clockwise on the screen (as the Ellipse tool runs) turns clockwise: negative bulges
        let c = crate::shapes::ellipse(Rect::new(0.0, 0.0, 72.0, 72.0));
        assert!(c.subpaths[0].arc_at(0).unwrap() < 0.0);
    }

    #[test]
    fn the_bulge_goes_through_a_file_and_older_files_read_as_before() {
        let c = circle();
        let json = serde_json::to_string(&c).unwrap();
        assert!(json.contains("\"arc\""));
        let back: PathData = serde_json::from_str(&json).unwrap();
        assert_eq!(back.arc_count(), 4);
        let old = r#"{"subpaths":[{"anchors":[{"p":[0,0]},{"p":[10,0]}],"closed":false}]}"#;
        let read: PathData = serde_json::from_str(old).unwrap();
        assert_eq!((read.arc_count(), read.subpaths[0].anchors[0].arc), (0, 0.0));
        let line = serde_json::to_string(&read).unwrap();
        assert!(!line.contains("arc"), "a path without arcs is written as before: {line}");
    }
}
