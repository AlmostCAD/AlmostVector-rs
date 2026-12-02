//! Lines and arcs for cutting tables: a subpath as the fewest straight lines and true circular
//! arcs that stay within a tolerance of it, so a hole goes out as one CIRCLE, a rounded corner as
//! one ARC and any other curve as a few arcs, never a spline and never a pile of tiny lines.
//!
//! A run of cubics that lies on one circle (within the tolerance) becomes one arc, so a circle
//! drawn as four cubics, the arc pieces a Pathfinder or Offset Path result is made of, and a
//! rounded corner all come out as the arcs they stand for. A run drawn the way arcs are drawn
//! (its ends on the circle, its end handles along it) gives that circle exactly, from its ends and
//! end tangents; any other run is fitted with the circle through its ends that follows it best.
//! Any other cubic is fitted with biarcs (two arcs meeting tangentially), split in half until each
//! biarc is within the tolerance. Pieces that follow each other are joined again afterwards when
//! one line or one arc stays within the tolerance of the curve they both stand for (each piece
//! keeps the curve's points it covers, so joins never drift), and a closed outline that is one
//! circle all round is a circle.
//!
//! Everything here is in document space (points, y down): a turn is the signed angle a piece
//! sweeps about its centre in that space.

use std::f64::consts::TAU;

use kurbo::{CubicBez, ParamCurve, ParamCurveNearest, Point, Vec2};

use crate::scene::{Seg, Sub};

/// How deep a cubic is halved while its biarcs stray too far.
const MAX_DEPTH: u32 = 14;
/// Samples per cubic when a run of cubics is checked against a circle.
const RUN_SAMPLES: u32 = 16;
/// Samples per cubic and per arc when a biarc is checked against its cubic.
const FIT_SAMPLES: u32 = 12;
/// Points of the curve a biarc keeps (to check later joins against).
const KEEP_SAMPLES: u32 = 24;
/// The most cubics one arc is fitted to.
const MAX_RUN: usize = 64;
/// A turn this close to a whole turn counts as one.
const WHOLE_TURN_SLACK: f64 = 1e-6;
/// How far (relative to its radius) a circle found from a run's ends and end tangents may be off
/// them and still be the run's own circle: rounding, not shape.
const EXACT: f64 = 1e-8;
/// How far (relative to its radius) a run drawn as arcs are drawn may stray from its exact circle:
/// cubics are how a drawing holds arcs, and four of them stray from their circle by up to 0.03%
/// of its radius, which for a large circle is more than the tolerance. Such a run is its circle.
const DRAWN_ARC: f64 = 5e-4;

/// How far the curve may stray from a piece of `radius`: the tolerance, or for an exact circle
/// ([`EXACT`]) the most a run of cubics drawn as arcs strays from it, if that is more.
fn reach(tol: f64, radius: f64, exact: bool) -> f64 {
    if exact { tol.max(DRAWN_ARC * radius) } else { tol }
}

/// One piece of an outline, ending at `end`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Piece {
    Line {
        end: Point,
    },
    /// A circular arc about `centre` that sweeps `turn` radians (signed, document space).
    Arc {
        centre: Point,
        radius: f64,
        turn: f64,
        end: Point,
    },
}

impl Piece {
    pub(crate) fn end(&self) -> Point {
        match *self {
            Piece::Line { end } | Piece::Arc { end, .. } => end,
        }
    }
}

/// A subpath as lines and arcs.
#[derive(Clone, Debug)]
pub(crate) enum Outline {
    Circle { centre: Point, radius: f64 },
    Contour { start: Point, pieces: Vec<Piece>, closed: bool },
}

/// [`outline`]'s result: the outline, how far it strays from the subpath at most, and whether a
/// gap between the ends of an open subpath was closed.
#[derive(Clone, Debug)]
pub(crate) struct Fitted {
    pub outline: Outline,
    pub deviation: f64,
    pub gap_closed: bool,
    /// Cubics that were fitted with arcs (not on one circle).
    pub fitted_curves: usize,
}

/// A piece being made, with the points of the subpath it stands for.
#[derive(Clone, Debug)]
struct Part {
    piece: Piece,
    /// Where the piece starts.
    from: Point,
    /// Points of the subpath the piece covers, in order (its ends among them where they lie on
    /// the subpath).
    samples: Vec<Point>,
    /// How far the piece and the subpath stray from each other at most.
    dev: f64,
    /// The piece's circle is exact: found from the ends and end tangents of arc-shaped cubics.
    exact: bool,
}

impl Part {
    fn line(from: Point, end: Point, samples: Vec<Point>) -> Self {
        let piece = Piece::Line { end };
        let dev = samples.iter().map(|q| distance_to(from, &piece, *q)).fold(0.0, f64::max);
        Part { piece, from, samples, dev, exact: false }
    }

    fn end(&self) -> Point {
        self.piece.end()
    }

    /// How long the piece is.
    fn length(&self) -> f64 {
        match self.piece {
            Piece::Line { end } => self.from.distance(end),
            Piece::Arc { radius, turn, .. } => radius * turn.abs(),
        }
    }
}

/// `sub` as lines and arcs within `tol` of it (document units). An open subpath whose ends are
/// `gap` or closer is closed first (its last point moves onto its first). `None` for a subpath
/// with no length.
pub(crate) fn outline(sub: &Sub, tol: f64, gap: f64) -> Option<Fitted> {
    let tol = if tol.is_finite() && tol > 0.0 { tol } else { 1e-3 };
    let (sub, gap_closed) = close_gap(sub, gap);
    let mut fit = Fit { tol, fitted_curves: 0, parts: vec![] };
    fit.segments(sub.start, &sub.segs);
    let parts = merge(std::mem::take(&mut fit.parts), tol);
    let parts = drop_tiny(sub.start, parts, sub.closed, tol);
    let parts = if sub.closed { merge_round(parts, tol) } else { parts };
    if parts.is_empty() || (sub.closed && parts.len() < 2 && !matches!(parts[0].piece, Piece::Arc { .. })) {
        return None;
    }
    let deviation = parts.iter().map(|p| p.dev).fold(0.0, f64::max);
    let outline = match whole_circle(&parts, sub.closed, tol) {
        Some((centre, radius)) => Outline::Circle { centre, radius },
        None => Outline::Contour { start: parts[0].from, pieces: parts.iter().map(|p| p.piece).collect(), closed: sub.closed },
    };
    Some(Fitted { outline, deviation, gap_closed, fitted_curves: fit.fitted_curves })
}

/// `sub` with an implicit closing edge made a real line, and an open subpath whose ends are `gap`
/// or closer closed (the last point, and a cubic's last handle with it, moved onto the start).
fn close_gap(sub: &Sub, gap: f64) -> (Sub, bool) {
    let mut segs = sub.segs.clone();
    let end = segs.last().map_or(sub.start, |s| s.end());
    let d = end.distance(sub.start);
    if sub.closed {
        if d > 1e-9 {
            segs.push(Seg::Line(sub.start));
        }
        return (Sub { start: sub.start, segs, closed: true }, false);
    }
    if !(gap.is_finite() && d <= gap) || segs.len() < 2 && !matches!(segs.first(), Some(Seg::Cubic(..))) {
        return (Sub { start: sub.start, segs, closed: false }, false);
    }
    let shift = sub.start - end;
    if let Some(last) = segs.last_mut() {
        *last = match *last {
            Seg::Line(_) => Seg::Line(sub.start),
            Seg::Cubic(a, b, _) => Seg::Cubic(a, b + shift, sub.start),
        };
    }
    (Sub { start: sub.start, segs, closed: true }, d > 1e-9)
}

/// The pieces being made.
struct Fit {
    tol: f64,
    fitted_curves: usize,
    parts: Vec<Part>,
}

impl Fit {
    fn segments(&mut self, start: Point, segs: &[Seg]) {
        let mut from = start;
        let mut i = 0;
        while let Some(seg) = segs.get(i) {
            match *seg {
                Seg::Line(p) => {
                    self.parts.push(Part::line(from, p, vec![from, p]));
                    from = p;
                    i += 1;
                }
                Seg::Cubic(a, b, p) if straight(&CubicBez::new(from, a, b, p), self.tol) => {
                    self.parts.push(Part::line(from, p, cubic_samples(&CubicBez::new(from, a, b, p), RUN_SAMPLES)));
                    from = p;
                    i += 1;
                }
                Seg::Cubic(..) => {
                    let (j, part) = self.longest_arc(from, segs, i);
                    match part {
                        Some(part) => self.parts.push(part),
                        None => {
                            if let Seg::Cubic(a, b, p) = segs[i] {
                                self.fitted_curves += 1;
                                self.biarcs(CubicBez::new(from, a, b, p), 0);
                            }
                        }
                    }
                    from = segs[j].end();
                    i = j + 1;
                }
            }
        }
    }

    /// The longest run of cubics from `segs[i]` that is one arc: the index of its last cubic and
    /// the arc, or `(i, None)` when the cubic at `i` is not an arc.
    fn longest_arc(&self, from: Point, segs: &[Seg], i: usize) -> (usize, Option<Part>) {
        let mut best = (i, None);
        let mut cubics = vec![];
        let mut at = from;
        for (j, seg) in segs.iter().enumerate().skip(i).take(MAX_RUN) {
            let Seg::Cubic(a, b, p) = *seg else { break };
            cubics.push(CubicBez::new(at, a, b, p));
            at = p;
            match arc_of_run(&cubics, self.tol) {
                Some(part) => best = (j, Some(part)),
                None => break,
            }
        }
        best
    }

    /// `c` as biarcs within the tolerance, halving it while they stray too far.
    fn biarcs(&mut self, c: CubicBez, depth: u32) {
        if c.p0.distance(c.p3) < 1e-12 && c.p0.distance(c.p1) < 1e-12 && c.p0.distance(c.p2) < 1e-12 {
            return;
        }
        // A curve shorter than the tolerance is within it of its chord.
        if hull_length(&c) <= self.tol && c.p0.distance(c.p3) > 1e-12 {
            self.parts.push(Part::line(c.p0, c.p3, cubic_samples(&c, FIT_SAMPLES)));
            return;
        }
        if let Some(pieces) = biarc(&c) {
            let dev = deviation(&c, c.p0, &pieces);
            if dev <= self.tol || depth >= MAX_DEPTH {
                self.keep_biarc(&c, &pieces, dev);
                return;
            }
        } else if depth >= MAX_DEPTH {
            self.parts.push(Part::line(c.p0, c.p3, cubic_samples(&c, FIT_SAMPLES)));
            return;
        }
        let (l, r) = c.subdivide();
        self.biarcs(l, depth + 1);
        self.biarcs(r, depth + 1);
    }

    /// The pieces of a biarc of `c`, each with the points of `c` nearest it.
    fn keep_biarc(&mut self, c: &CubicBez, pieces: &[Piece], dev: f64) {
        let mut froms = vec![c.p0];
        froms.extend(pieces.iter().take(pieces.len().saturating_sub(1)).map(Piece::end));
        let mut kept: Vec<Vec<Point>> = vec![vec![]; pieces.len()];
        for q in cubic_samples(c, KEEP_SAMPLES) {
            let nearest =
                pieces.iter().zip(&froms).map(|(p, f)| distance_to(*f, p, q)).enumerate().min_by(|a, b| a.1.total_cmp(&b.1)).map_or(0, |(k, _)| k);
            // Samples run in order: a later sample never goes back to an earlier piece.
            let k = nearest.max(kept.iter().rposition(|v| !v.is_empty()).unwrap_or(0));
            if let Some(v) = kept.get_mut(k) {
                v.push(q);
            }
        }
        for ((p, f), samples) in pieces.iter().zip(froms).zip(kept) {
            self.parts.push(Part { piece: *p, from: f, samples, dev, exact: false });
        }
    }
}

/// `n + 1` points along `c`, its ends among them.
fn cubic_samples(c: &CubicBez, n: u32) -> Vec<Point> {
    (0..=n)
        .map(|k| {
            if k == 0 {
                c.p0
            } else if k == n {
                c.p3
            } else {
                c.eval(f64::from(k) / f64::from(n))
            }
        })
        .collect()
}

/// The length of a cubic's control polygon (at least its length).
fn hull_length(c: &CubicBez) -> f64 {
    c.p0.distance(c.p1) + c.p1.distance(c.p2) + c.p2.distance(c.p3)
}

/// A cubic whose handles lie on its chord, between its ends (to a hundredth of `tol`): a line.
fn straight(c: &CubicBez, tol: f64) -> bool {
    let d = c.p3 - c.p0;
    let len = d.hypot();
    if len < 1e-12 {
        return false;
    }
    [c.p1, c.p2].iter().all(|q| {
        let v = *q - c.p0;
        let along = v.dot(d) / len;
        (v.cross(d) / len).abs() <= tol * 1e-2 && (-1e-9..=len + 1e-9).contains(&along)
    })
}

/// The circle a run is drawn on, from its ends `p0`, `pn` and its unit end tangents `t0`, `tn`: the
/// point where the normals at both ends meet the ends' perpendicular bisector. `None` unless
/// all three meet in one point (to rounding): the run's ends are on that circle and its end
/// tangents along it, as when an arc is drawn as cubics.
fn exact_circle(p0: Point, t0: Vec2, pn: Point, tn: Vec2) -> Option<(Point, f64)> {
    let d = pn - p0;
    let l = d.hypot();
    // Rows `n · x = v` about `p0`: x is the centre less `p0`.
    let mut rows = vec![(t0, 0.0), (tn, tn.dot(d))];
    if l > 1e-12 {
        rows.push((d / l, l / 2.0));
    }
    let (mut a11, mut a12, mut a22, mut b1, mut b2) = (0.0, 0.0, 0.0, 0.0, 0.0);
    for (n, v) in &rows {
        a11 += n.x * n.x;
        a12 += n.x * n.y;
        a22 += n.y * n.y;
        b1 += n.x * v;
        b2 += n.y * v;
    }
    let det = a11 * a22 - a12 * a12;
    if !det.is_finite() || det.abs() <= 1e-12 {
        return None;
    }
    let x = Vec2::new((b1 * a22 - b2 * a12) / det, (a11 * b2 - a12 * b1) / det);
    let centre = p0 + x;
    let radius = (x.hypot() + centre.distance(pn)) / 2.0;
    let off = rows.iter().map(|(n, v)| (n.dot(x) - v).abs()).fold(0.0, f64::max);
    (radius.is_finite() && radius > 1e-12 && off <= EXACT * radius).then_some((centre, radius))
}

/// The circle through the first and last of `samples` that follows the rest best (least squares
/// of the squared distances), or the circle that follows them all best when the ends meet.
fn circle_through_ends(samples: &[Point]) -> Option<(Point, f64)> {
    let (p0, pn) = (*samples.first()?, *samples.last()?);
    let d = pn - p0;
    let l = d.hypot();
    let size = samples.iter().map(|q| q.distance(p0)).fold(0.0, f64::max);
    if l <= size * 1e-6 {
        return best_circle(samples);
    }
    let m = p0.midpoint(pn);
    let n = Vec2::new(-d.y, d.x) / l;
    let h2 = (p0 - m).hypot2();
    let (mut ab, mut bb) = (0.0, 0.0);
    for q in samples {
        let a = (*q - m).hypot2() - h2;
        let b = 2.0 * n.dot(*q - m);
        ab += a * b;
        bb += b * b;
    }
    if bb <= (size * size) * 1e-18 {
        return None;
    }
    let centre = m + n * (ab / bb);
    let radius = centre.distance(p0);
    (centre.x.is_finite() && centre.y.is_finite() && radius.is_finite() && radius > 1e-12).then_some((centre, radius))
}

/// The circle that follows `samples` best (least squares of the squared distances).
fn best_circle(samples: &[Point]) -> Option<(Point, f64)> {
    let o = *samples.first()?;
    // Normal equations of 2 c · q + k = |q|², about the first sample.
    let mut m = [[0.0f64; 3]; 3];
    let mut v = [0.0f64; 3];
    for q in samples {
        let q = *q - o;
        let row = [2.0 * q.x, 2.0 * q.y, 1.0];
        let rhs = q.hypot2();
        for i in 0..3 {
            for j in 0..3 {
                m[i][j] += row[i] * row[j];
            }
            v[i] += row[i] * rhs;
        }
    }
    let x = solve3(m, v)?;
    let c = Vec2::new(x[0], x[1]);
    let r2 = x[2] + c.hypot2();
    (r2.is_finite() && r2 > 1e-24).then(|| (o + c, r2.sqrt()))
}

/// `m x = v` by Cramer's rule, `None` when `m` is (nearly) singular.
fn solve3(m: [[f64; 3]; 3], v: [f64; 3]) -> Option<[f64; 3]> {
    let det = |a: [[f64; 3]; 3]| {
        a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1]) - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
            + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0])
    };
    let d = det(m);
    let scale = m.iter().flatten().fold(0.0f64, |s, x| s.max(x.abs()));
    if !d.is_finite() || d.abs() <= scale.powi(3) * 1e-15 {
        return None;
    }
    let mut out = [0.0; 3];
    for (k, o) in out.iter_mut().enumerate() {
        let mut a = m;
        for (row, value) in a.iter_mut().zip(v) {
            row[k] = value;
        }
        *o = det(a) / d;
    }
    out.iter().all(|x| x.is_finite()).then_some(out)
}

/// The signed angle from `a` to `b` about `c`, in (-π, π].
fn step(c: Point, a: Point, b: Point) -> f64 {
    let (u, v) = (a - c, b - c);
    u.cross(v).atan2(u.dot(v))
}

/// How far `samples` turn about `centre` walking from one to the next, when they all turn one
/// way: `None` when they turn back.
fn winding(centre: Point, samples: &[Point]) -> Option<f64> {
    let mut turn = 0.0;
    for w in samples.windows(2) {
        let s = step(centre, w[0], w[1]);
        if s.abs() <= 1e-12 {
            continue;
        }
        if turn != 0.0 && s.signum() != f64::signum(turn) {
            return None;
        }
        turn += s;
    }
    Some(turn)
}

/// How far `samples` lie from the circle at most.
fn radial(centre: Point, radius: f64, samples: &[Point]) -> f64 {
    samples.iter().map(|p| (p.distance(centre) - radius).abs()).fold(0.0, f64::max)
}

/// A run of cubics as one arc when every sample of it lies within `tol` of one circle and it
/// turns one way through less than a whole turn.
fn arc_of_run(cubics: &[CubicBez], tol: f64) -> Option<Part> {
    let mut samples = vec![cubics.first()?.p0];
    for c in cubics {
        samples.extend((1..=RUN_SAMPLES).map(|k| if k == RUN_SAMPLES { c.p3 } else { c.eval(f64::from(k) / f64::from(RUN_SAMPLES)) }));
    }
    let (first, last) = (cubics.first()?, cubics.last()?);
    let exact = match (tangent_out(first), tangent_in(last)) {
        (Some(t0), Some(tn)) => exact_circle(first.p0, t0, last.p3, tn),
        _ => None,
    };
    let ((centre, radius), is_exact) = match exact {
        Some(c) if radial(c.0, c.1, &samples) <= reach(tol, c.1, true) => (c, true),
        _ => (circle_through_ends(&samples)?, false),
    };
    let dev = radial(centre, radius, &samples);
    if dev > reach(tol, radius, is_exact) {
        return None;
    }
    let turn = winding(centre, &samples)?;
    if turn.abs() < 1e-9 || turn.abs() >= TAU - WHOLE_TURN_SLACK {
        return None;
    }
    // Each cubic's tangent at its ends must run along the circle (no cusp hides in a sample gap).
    for c in cubics {
        for (p, d) in [(c.p0, tangent_out(c)), (c.p3, tangent_in(c))] {
            let Some(d) = d else { continue };
            let radial = (p - centre).normalize();
            if radial.dot(d).abs() > 0.05 || (p - centre).cross(d) * turn < 0.0 {
                return None;
            }
        }
    }
    Some(Part { piece: Piece::Arc { centre, radius, turn, end: last.p3 }, from: first.p0, samples, dev, exact: is_exact })
}

/// The unit direction a cubic leaves its start in, or `None` for a point.
fn tangent_out(c: &CubicBez) -> Option<Vec2> {
    [c.p1, c.p2, c.p3].into_iter().map(|p| p - c.p0).find(|v| v.hypot() > 1e-9).map(Vec2::normalize)
}

/// The unit direction a cubic arrives at its end in, or `None` for a point.
fn tangent_in(c: &CubicBez) -> Option<Vec2> {
    [c.p2, c.p1, c.p0].into_iter().map(|p| c.p3 - p).find(|v| v.hypot() > 1e-9).map(Vec2::normalize)
}

/// The arc that leaves `a` in direction `ta` and ends at `b`, or a line when `b` is straight ahead.
fn arc_from(a: Point, ta: Vec2, b: Point) -> Piece {
    let chord = b - a;
    let n = Vec2::new(-ta.y, ta.x);
    let along = n.dot(chord);
    let len2 = chord.hypot2();
    if along.abs() <= len2.sqrt() * 1e-9 {
        return Piece::Line { end: b };
    }
    let s = len2 / (2.0 * along);
    let centre = a + n * s;
    let radius = s.abs();
    let mut turn = step(centre, a, b);
    // The arc runs the way `ta` points: left of the tangent (s > 0) turns positively.
    if s > 0.0 && turn < 0.0 {
        turn += TAU;
    } else if s < 0.0 && turn > 0.0 {
        turn -= TAU;
    }
    Piece::Arc { centre, radius, turn, end: b }
}

/// The biarc of a cubic: two pieces through its ends with its end tangents, meeting tangentially
/// where their tangent lengths are equal. `None` when a tangent is missing.
fn biarc(c: &CubicBez) -> Option<Vec<Piece>> {
    let (t0, t1) = (tangent_out(c)?, tangent_in(c)?);
    let (p0, p3) = (c.p0, c.p3);
    let v = p3 - p0;
    if v.hypot() < 1e-12 {
        return None;
    }
    let t = t0 + t1;
    let denom = 2.0 * (1.0 - t0.dot(t1));
    let d = if denom.abs() < 1e-12 {
        let vt1 = v.dot(t1);
        if vt1.abs() < 1e-12 {
            return None;
        }
        v.hypot2() / (4.0 * vt1)
    } else {
        let vt = v.dot(t);
        (-vt + (vt * vt + denom * v.hypot2()).sqrt()) / denom
    };
    if !d.is_finite() || d <= 0.0 {
        return None;
    }
    let joint = (p0 + t0 * d).midpoint(p3 - t1 * d);
    let first = arc_from(p0, t0, joint);
    // The second arc, walked backwards from the end, turned round.
    let second = match arc_from(p3, -t1, joint) {
        Piece::Arc { centre, radius, turn, .. } => Piece::Arc { centre, radius, turn: -turn, end: p3 },
        Piece::Line { .. } => Piece::Line { end: p3 },
    };
    Some(vec![first, second])
}

/// A point `u` (0..1) of the way along `piece` from `from`.
fn point_on(from: Point, piece: &Piece, u: f64) -> Point {
    match *piece {
        Piece::Line { end } => from.lerp(end, u),
        Piece::Arc { centre, turn, .. } => {
            let (s, c) = (turn * u).sin_cos();
            let r = from - centre;
            centre + Vec2::new(r.x * c - r.y * s, r.x * s + r.y * c)
        }
    }
}

/// The distance from `p` to `piece` (starting at `from`).
fn distance_to(from: Point, piece: &Piece, p: Point) -> f64 {
    match *piece {
        Piece::Line { end } => {
            let d = end - from;
            let l2 = d.hypot2();
            let t = if l2 > 0.0 { ((p - from).dot(d) / l2).clamp(0.0, 1.0) } else { 0.0 };
            p.distance(from + d * t)
        }
        Piece::Arc { centre, radius, turn, end } => {
            let a = step(centre, from, p);
            let a = if turn > 0.0 { a.rem_euclid(TAU) } else { -(-a).rem_euclid(TAU) };
            if a.abs() <= turn.abs() && a * turn >= 0.0 { (p.distance(centre) - radius).abs() } else { p.distance(from).min(p.distance(end)) }
        }
    }
}

/// How far `pieces` (from `from`) and the cubic `c` stray from each other at most, both ways.
fn deviation(c: &CubicBez, from: Point, pieces: &[Piece]) -> f64 {
    let mut dev: f64 = 0.0;
    for k in 0..=FIT_SAMPLES {
        let q = c.eval(f64::from(k) / f64::from(FIT_SAMPLES));
        let mut best = f64::INFINITY;
        let mut at = from;
        for p in pieces {
            best = best.min(distance_to(at, p, q));
            at = p.end();
        }
        dev = dev.max(best);
    }
    let mut at = from;
    for p in pieces {
        for k in 1..FIT_SAMPLES {
            let q = point_on(at, p, f64::from(k) / f64::from(FIT_SAMPLES));
            dev = dev.max(c.nearest(q, 1e-9).distance_sq.sqrt());
        }
        at = p.end();
    }
    dev
}

/// Joins pieces that follow each other when one line or one arc stays within `tol` of the curve
/// both stand for ([`join`]).
fn merge(parts: Vec<Part>, tol: f64) -> Vec<Part> {
    let mut out: Vec<Part> = Vec::with_capacity(parts.len());
    for p in parts {
        if let Some(prev) = out.last()
            && let Some(joined) = join(prev, &p, tol)
        {
            if let Some(slot) = out.last_mut() {
                *slot = joined;
            }
            continue;
        }
        out.push(p);
    }
    out
}

/// A closed outline whose last and first pieces are one (its start lies part way along a side
/// or an arc) started at the last piece's start instead, the two joined.
fn merge_round(mut parts: Vec<Part>, tol: f64) -> Vec<Part> {
    let n = parts.len();
    if n < 3 {
        return parts;
    }
    match join(&parts[n - 1], &parts[0], tol) {
        Some(joined) => {
            parts.pop();
            parts[0] = joined;
            parts
        }
        None => parts,
    }
}

/// `a` and `b` (which starts where `a` ends) as one piece, when they are one: lines on one line,
/// or arcs turning the same way that one arc under a whole turn follows within `tol` of every
/// point of the curve they stand for.
fn join(a: &Part, b: &Part, tol: f64) -> Option<Part> {
    let samples: Vec<Point> = a.samples.iter().chain(b.samples.iter().skip(usize::from(b.samples.first() == a.samples.last()))).copied().collect();
    match (a.piece, b.piece) {
        (Piece::Line { .. }, Piece::Line { end }) => {
            let d = end - a.from;
            let len = d.hypot();
            let joint = b.from;
            let on = len > 1e-12 && (joint - a.from).cross(d).abs() / len <= tol * 1e-3 && (joint - a.from).dot(d) > 0.0;
            let joined = on.then(|| Part::line(a.from, end, samples))?;
            let dev = joined.dev.max(a.dev).max(b.dev);
            (dev <= tol).then_some(Part { dev, ..joined })
        }
        (Piece::Arc { centre: c0, radius: r0, turn: t0, .. }, Piece::Arc { centre: c1, radius: r1, turn: t1, end }) => {
            let near = t0 + t1;
            if t0 * t1 <= 0.0 || near.abs() >= TAU - WHOLE_TURN_SLACK {
                return None;
            }
            // Two arcs of one exact circle are that circle; any others are fitted again.
            let same = a.exact && b.exact && c0.distance(c1) <= EXACT * r0.max(r1) && (r0 - r1).abs() <= EXACT * r0.max(r1);
            let (centre, radius) = if same { (c0.midpoint(c1), (r0 + r1) / 2.0) } else { circle_through_ends(&samples)? };
            let turn = winding(centre, &samples)?;
            if turn * near <= 0.0 || turn.abs() >= TAU - WHOLE_TURN_SLACK {
                return None;
            }
            let piece = Piece::Arc { centre, radius, turn, end };
            // Both ways: the curve's points near the joined arc, and the joined arc near the curve
            // (as near as it lies to the two pieces, which lie within their own deviation of it).
            let to_curve = samples.iter().map(|q| distance_to(a.from, &piece, *q)).fold(0.0, f64::max);
            let to_pieces = (0..=FIT_SAMPLES)
                .map(|k| point_on(a.from, &piece, f64::from(k) / f64::from(FIT_SAMPLES)))
                .map(|q| distance_to(a.from, &a.piece, q).min(distance_to(b.from, &b.piece, q)))
                .fold(0.0, f64::max);
            let dev = to_curve.max(to_pieces + a.dev.max(b.dev));
            if dev > reach(tol, radius, same) {
                return None;
            }
            Some(Part { piece, from: a.from, samples, dev, exact: same })
        }
        _ => None,
    }
}

/// Pieces shorter than a thousandth of the tolerance dropped: the piece before takes over their
/// end (a closed outline keeps ending on its start).
fn drop_tiny(start: Point, parts: Vec<Part>, closed: bool, tol: f64) -> Vec<Part> {
    let tiny = tol * 1e-3;
    let mut out: Vec<Part> = vec![];
    for p in parts {
        if p.length() < tiny {
            if let Some(last) = out.last_mut() {
                set_end(&mut last.piece, p.end());
                last.samples.extend(p.samples.iter().skip(1));
            }
            continue;
        }
        out.push(p);
    }
    if let Some(first) = out.first_mut() {
        // Tiny pieces before the first long one: it starts at the start.
        first.from = start;
    }
    if closed && let Some(last) = out.last_mut() {
        set_end(&mut last.piece, start);
    }
    out
}

fn set_end(p: &mut Piece, to: Point) {
    match p {
        Piece::Line { end } | Piece::Arc { end, .. } => *end = to,
    }
}

/// The circle a closed outline of arcs is, when every arc turns the same way, the curve they stand
/// for lies within `tol` of one circle and goes round it once.
fn whole_circle(parts: &[Part], closed: bool, tol: f64) -> Option<(Point, f64)> {
    if !closed {
        return None;
    }
    let mut arcs = vec![];
    for p in parts {
        let Piece::Arc { centre, radius, turn, .. } = p.piece else { return None };
        arcs.push((centre, radius, turn));
    }
    let (c0, r0, t0) = *arcs.first()?;
    if arcs.iter().any(|a| a.2 * t0 <= 0.0) {
        return None;
    }
    let samples: Vec<Point> = parts.iter().flat_map(|p| p.samples.iter().copied()).chain(parts.first().map(|p| p.from)).collect();
    let n = arcs.len() as f64;
    let exact = parts.iter().all(|p| p.exact) && arcs.iter().all(|(c, r, _)| c.distance(c0) <= EXACT * r0 && (r - r0).abs() <= EXACT * r0);
    let (centre, radius) = if exact {
        let centre = Point::new(arcs.iter().map(|a| a.0.x).sum::<f64>() / n, arcs.iter().map(|a| a.0.y).sum::<f64>() / n);
        (centre, arcs.iter().map(|a| a.1).sum::<f64>() / n)
    } else {
        best_circle(&samples)?
    };
    if radial(centre, radius, &samples) > reach(tol, radius, exact) {
        return None;
    }
    let turn = winding(centre, &samples)?;
    ((turn.abs() - TAU).abs() < 0.1).then_some((centre, radius))
}

/// The points of an arc from `from` that bound it: its ends and the points of its circle furthest
/// left, right, up and down that lie on it.
pub(crate) fn arc_bounds(from: Point, centre: Point, radius: f64, turn: f64, end: Point) -> Vec<Point> {
    let start = (from.y - centre.y).atan2(from.x - centre.x);
    let mut out = vec![from, end];
    out.extend(
        (0..4)
            .map(|k| f64::from(k) * std::f64::consts::FRAC_PI_2)
            .filter(|a| ((a - start) * turn.signum()).rem_euclid(std::f64::consts::TAU) <= turn.abs())
            .map(|a| Point::new(centre.x + radius * a.cos(), centre.y + radius * a.sin())),
    );
    out
}

#[cfg(test)]
mod tests;
