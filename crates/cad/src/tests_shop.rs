//! DXF for cutting tables (the Plasma Table preset): holes are CIRCLEs, round corners ARCs, other
//! curves arcs within the tolerance, each path once, in inches from the artboard's bottom-left
//! corner, with the cut, mark and bend lines on their layers. Offset Path and Pathfinder results
//! keep their arcs all the way to the file.

use vectorcraft_color::{Color, Paint};
use vectorcraft_doc::{Appearance, Document, Node};
use vectorcraft_geom::{BezPath, FillRule, PathData, Point, Rect, shapes};
use vectorcraft_pathops::{BoolOp, Join, boolean, offset_path};

use crate::*;

const IN: f64 = 72.0;

type Pairs = Vec<(i32, String)>;

fn pairs(dxf: &[u8]) -> Pairs {
    let text = std::str::from_utf8(dxf).expect("UTF-8");
    let lines: Vec<&str> = text.lines().collect();
    lines.chunks(2).map(|p| (p[0].trim().parse().expect("a group code"), p[1].to_string())).collect()
}

fn section(p: &[(i32, String)], name: &str) -> Vec<Pairs> {
    let Some(start) = p.windows(2).position(|w| w[0] == (0, "SECTION".into()) && w[1] == (2, name.into())) else { return vec![] };
    let mut out: Vec<Pairs> = vec![];
    for pair in &p[start + 2..] {
        if *pair == (0, "ENDSEC".into()) {
            break;
        }
        if pair.0 == 0 {
            out.push(vec![]);
        }
        if let Some(o) = out.last_mut() {
            o.push(pair.clone());
        }
    }
    out
}

fn num(o: &[(i32, String)], code: i32) -> f64 {
    o.iter().find(|p| p.0 == code).map(|p| p.1.trim().parse().expect("a number")).expect("the group code")
}

fn text(o: &[(i32, String)], code: i32) -> &str {
    o.iter().find(|p| p.0 == code).map_or("", |p| p.1.as_str())
}

fn header(p: &[(i32, String)], var: &str) -> Option<String> {
    let i = p.iter().position(|x| *x == (9, var.into()))?;
    p.get(i + 1).map(|x| x.1.clone())
}

fn ents(out: &DxfOutput) -> Vec<Pairs> {
    section(&pairs(&out.bytes), "ENTITIES")
}

fn of_kind(out: &DxfOutput, k: &str) -> Vec<Pairs> {
    ents(out).into_iter().filter(|e| text(e, 0) == k).collect()
}

/// A 12 × 12 in document.
fn doc(paths: impl FnOnce(&mut Document) -> Vec<Node>) -> Document {
    let mut d = Document::new(12.0 * IN, 12.0 * IN);
    let nodes = paths(&mut d);
    let layer = d.layers[0].id;
    for n in nodes {
        d.insert(Some(layer), usize::MAX, n).unwrap();
    }
    d
}

fn node(d: &mut Document, p: PathData, fill: Paint, stroke: Paint) -> Node {
    Node::path(d.alloc_id(), p, Appearance::basic(fill, stroke, 1.0))
}

fn black() -> Paint {
    Paint::solid(Color::BLACK)
}

/// A document point `(x, y)` inches from the artboard's bottom-left corner (y up).
fn at(d: &Document, x: f64, y: f64) -> Point {
    let r = d.artboards[0].rect;
    Point::new(r.x0 + x * IN, r.y1 - y * IN)
}

fn circle(c: Point, r: f64) -> PathData {
    shapes::ellipse(Rect::new(c.x - r, c.y - r, c.x + r, c.y + r))
}

fn plasma(d: &Document) -> DxfOptions {
    DxfOptions { region: d.artboards[0].rect, ..DxfPreset::Plasma.options() }
}

fn run(d: &Document, o: &DxfOptions) -> DxfOutput {
    export(d, o).expect("written")
}

/// A 6 in square plate with its bottom-left corner 1 in from the artboard's, filled and stroked,
/// and a 1/2 in hole 1.5 in from its left and 2 in from its bottom.
fn plate() -> Document {
    doc(|d| {
        let (a, b) = (at(d, 1.0, 7.0), at(d, 7.0, 1.0));
        let hole = circle(at(d, 2.5, 3.0), 0.25 * IN);
        vec![
            node(d, shapes::rectangle(Rect::from_points(a, b)), Paint::solid(Color::rgb(0.5, 0.5, 0.5)), black()),
            node(d, hole, Paint::None, black()),
        ]
    })
}

#[test]
fn a_plate_with_a_hole_is_four_lines_and_one_circle_in_inches() {
    let d = plate();
    let out = run(&d, &plasma(&d));
    let p = pairs(&out.bytes);
    assert_eq!(header(&p, "$ACADVER").as_deref(), Some("AC1009"), "R12");
    assert_eq!(header(&p, "$INSUNITS").as_deref(), Some("1"), "inches");
    let circles = of_kind(&out, "CIRCLE");
    assert_eq!(circles.len(), 1, "one hole, one circle");
    let c = &circles[0];
    assert!((num(c, 40) - 0.25).abs() < 1e-5, "radius 1/4: {}", num(c, 40));
    assert!((num(c, 10) - 2.5).abs() < 1e-5 && (num(c, 20) - 3.0).abs() < 1e-5, "at (2.5, 3) from the bottom-left");
    // The plate, filled and stroked, is cut once: four lines, not eight, and no hatch.
    let lines = of_kind(&out, "LINE");
    assert_eq!(lines.len(), 4);
    let kinds: Vec<String> = ents(&out).iter().map(|e| text(e, 0).to_string()).collect();
    assert!(kinds.iter().all(|k| k == "LINE" || k == "CIRCLE"), "{kinds:?}");
    // The lines run along the plate's edges, 1 and 7 in from the origin.
    for l in &lines {
        for v in [num(l, 10), num(l, 20), num(l, 11), num(l, 21)] {
            assert!((v - 1.0).abs() < 1e-6 || (v - 7.0).abs() < 1e-6, "{v}");
        }
    }
    assert_eq!((out.report.lines, out.report.circles, out.report.closed, out.report.open), (4, 1, 2, 0));
}

#[test]
fn round_corners_are_arcs_and_free_curves_are_arcs_too_never_splines() {
    let d = doc(|d| {
        let rr = shapes::rounded_rectangle(Rect::from_points(at(d, 1.0, 5.0), at(d, 5.0, 1.0)), 0.375 * IN);
        let mut s = BezPath::new();
        s.move_to(at(d, 6.0, 1.0));
        s.curve_to(at(d, 9.0, 2.0), at(d, 6.5, 5.0), at(d, 10.0, 6.0));
        vec![node(d, rr, Paint::None, black()), node(d, PathData::from_bezpath(&s), Paint::None, black())]
    });
    let o = plasma(&d);
    let out = run(&d, &o);
    let arcs = of_kind(&out, "ARC");
    let corners: Vec<&Pairs> = arcs.iter().filter(|a| (num(a, 40) - 0.375).abs() < 1e-4).collect();
    assert_eq!(corners.len(), 4, "one arc per round corner");
    for a in &corners {
        let sweep = (num(a, 51) - num(a, 50)).rem_euclid(360.0);
        assert!((sweep - 90.0).abs() < 0.01, "a quarter turn: {sweep}");
        // Each corner's centre is 3/8 in inside the square's corner.
        let (cx, cy) = (num(a, 10), num(a, 20));
        assert!([1.375, 4.625].iter().any(|v| (cx - v).abs() < 1e-4) && [1.375, 4.625].iter().any(|v| (cy - v).abs() < 1e-4));
    }
    assert!(arcs.len() > 4, "the free curve became arcs");
    assert!(of_kind(&out, "SPLINE").is_empty() && of_kind(&out, "POLYLINE").is_empty());
    assert!(out.report.fitted_curves >= 1 && out.report.max_deviation <= o.tolerance / IN * 1.01, "{:?}", out.report);
}

#[test]
fn arcs_run_counter_clockwise_in_the_drawing_and_reach_the_curve() {
    // A half circle bulging up (y up in the drawing): its arc must run from 0 to 180 degrees.
    let d = doc(|d| {
        let c = at(d, 4.0, 4.0);
        let mut bp = BezPath::new();
        let k = 0.552_284_75 * IN;
        bp.move_to(Point::new(c.x + IN, c.y));
        bp.curve_to(Point::new(c.x + IN, c.y - k), Point::new(c.x + k, c.y - IN), Point::new(c.x, c.y - IN));
        bp.curve_to(Point::new(c.x - k, c.y - IN), Point::new(c.x - IN, c.y - k), Point::new(c.x - IN, c.y));
        vec![node(d, PathData::from_bezpath(&bp), Paint::None, black())]
    });
    let out = run(&d, &plasma(&d));
    let arcs = of_kind(&out, "ARC");
    assert_eq!(arcs.len(), 1, "one arc");
    let (a0, a1) = (num(&arcs[0], 50), num(&arcs[0], 51));
    assert!(a0.min(360.0 - a0) < 0.01 && (a1 - 180.0).abs() < 0.01, "{a0} → {a1}");
    // The drawing's extents reach the top of the arc, not only its ends.
    let p = pairs(&out.bytes);
    let i = p.iter().position(|x| *x == (9, "$EXTMAX".into())).unwrap();
    let ymax: f64 = p[i + 1..].iter().find(|x| x.0 == 20).unwrap().1.trim().parse().unwrap();
    assert!((ymax - 5.0).abs() < 1e-4, "{ymax}");
}

#[test]
fn polylines_carry_their_arcs_as_bulges_and_holes_stay_circles() {
    let d = doc(|d| {
        let rr = shapes::rounded_rectangle(Rect::from_points(at(d, 1.0, 5.0), at(d, 5.0, 1.0)), 0.5 * IN);
        let hole = circle(at(d, 3.0, 3.0), 0.5 * IN);
        vec![node(d, rr, Paint::None, black()), node(d, hole, Paint::None, black())]
    });
    let out = run(&d, &DxfOptions { geometry: DxfGeometry::Polylines, ..plasma(&d) });
    assert_eq!(of_kind(&out, "CIRCLE").len(), 1);
    let poly = of_kind(&out, "POLYLINE");
    assert_eq!(poly.len(), 1, "one outline, one polyline");
    let bulges: Vec<f64> = ents(&out).iter().flatten().filter(|p| p.0 == 42).map(|p| p.1.trim().parse().unwrap()).collect();
    assert_eq!(bulges.len(), 4, "a bulge per corner");
    let quarter = (std::f64::consts::FRAC_PI_2 / 4.0).tan();
    assert!(bulges.iter().all(|b| (b.abs() - quarter).abs() < 1e-4), "{bulges:?}");
    assert!(bulges.iter().all(|b| b.signum() == bulges[0].signum()), "all corners turn the same way");
    // The R2000 kind is a lightweight polyline.
    let lw = run(&d, &DxfOptions { geometry: DxfGeometry::Polylines, version: DxfVersion::R2000, ..plasma(&d) });
    assert_eq!(of_kind(&lw, "LWPOLYLINE").len(), 1);
}

#[test]
fn the_offset_of_an_arc_is_an_arc_and_a_kerf_offset_hole_is_a_circle() {
    let kerf = 0.03 * IN;
    let d = doc(|d| {
        let hole = circle(at(d, 3.0, 3.0), 0.25 * IN);
        let grown = offset_path(&hole, kerf, Join::Round, 4.0);
        let rr = shapes::rounded_rectangle(Rect::from_points(at(d, 5.0, 9.0), at(d, 11.0, 5.0)), 0.5 * IN);
        let out_rr = offset_path(&rr, 0.0625 * IN, Join::Miter, 4.0);
        let in_rr = offset_path(&rr, -0.0625 * IN, Join::Miter, 4.0);
        vec![node(d, grown, Paint::None, black()), node(d, out_rr, Paint::None, black()), node(d, in_rr, Paint::None, black())]
    });
    let out = run(&d, &plasma(&d));
    let circles = of_kind(&out, "CIRCLE");
    assert_eq!(circles.len(), 1, "the grown hole is still one circle");
    assert!((num(&circles[0], 40) - 0.28).abs() < 1e-3, "radius 0.25 + 0.03: {}", num(&circles[0], 40));
    let radii: Vec<f64> = of_kind(&out, "ARC").iter().map(|a| num(a, 40)).collect();
    assert_eq!(radii.iter().filter(|r| (*r - 0.5625).abs() < 1e-3).count(), 4, "outward: corners of radius 1/2 + 1/16: {radii:?}");
    assert_eq!(radii.iter().filter(|r| (*r - 0.4375).abs() < 1e-3).count(), 4, "inward: corners of radius 1/2 − 1/16: {radii:?}");
    assert_eq!(radii.len(), 8, "no other arcs: {radii:?}");
    assert_eq!(of_kind(&out, "LINE").len(), 8, "the straight sides stay lines");
}

#[test]
fn pathfinder_results_keep_their_arcs() {
    let d = doc(|d| {
        let plate = shapes::rectangle(Rect::from_points(at(d, 1.0, 5.0), at(d, 5.0, 1.0)));
        let hole = circle(at(d, 3.0, 3.0), 0.75 * IN);
        let punched = boolean(&plate, FillRule::NonZero, &hole, FillRule::NonZero, BoolOp::Difference);
        // A tab: a square united with a disc whose centre lies past its right edge.
        let sq = shapes::rectangle(Rect::from_points(at(d, 6.0, 5.0), at(d, 9.0, 2.0)));
        let disc = circle(at(d, 9.5, 3.5), IN);
        let tab = boolean(&sq, FillRule::NonZero, &disc, FillRule::NonZero, BoolOp::Union);
        vec![node(d, punched, black(), Paint::None), node(d, tab, black(), Paint::None)]
    });
    let out = run(&d, &plasma(&d));
    let circles = of_kind(&out, "CIRCLE");
    assert_eq!(circles.len(), 1, "the punched hole");
    assert!((num(&circles[0], 40) - 0.75).abs() < 1e-3);
    let arcs = of_kind(&out, "ARC");
    assert!(!arcs.is_empty() && arcs.iter().all(|a| (num(a, 40) - 1.0).abs() < 1e-3), "the tab's round end is arcs of the disc: {arcs:?}");
    // The disc's part outside the square sweeps 240 degrees, as one or two arcs.
    let sweep: f64 = arcs.iter().map(|a| (num(a, 51) - num(a, 50)).rem_euclid(360.0)).sum();
    assert!((sweep - 240.0).abs() < 0.1 && arcs.len() <= 2, "{sweep} in {} arcs", arcs.len());
    assert!(of_kind(&out, "SPLINE").is_empty());
}

#[test]
fn cut_mark_and_bend_lines_go_on_their_layers_in_their_colours() {
    let mut d = doc(|d| {
        let red = Paint::solid(Color::rgb(0.83, 0.0, 0.0));
        let blue = Paint::solid(Color::rgb(0.0, 0.4, 0.8));
        let square = |d: &Document, x0: f64, y0: f64, x1: f64, y1: f64| shapes::rectangle(Rect::from_points(at(d, x0, y0), at(d, x1, y1)));
        let (a, b, c) = (square(d, 1.0, 5.0, 5.0, 1.0), square(d, 2.0, 4.0, 4.0, 2.0), square(d, 6.0, 4.0, 7.0, 3.0));
        vec![node(d, a, Paint::None, red), node(d, b, Paint::None, blue), node(d, c, Paint::None, black())]
    });
    let bend = d.add_layer(Some("Bend"));
    let r = shapes::rectangle(Rect::from_points(at(&d, 8.0, 4.0), at(&d, 9.0, 3.0)));
    let line = node(&mut d, r, Paint::None, black());
    d.insert(Some(bend), 0, line).unwrap();
    let out = run(&d, &plasma(&d));
    let on = |layer: &str| ents(&out).iter().filter(|e| text(e, 8) == layer).count();
    assert_eq!((on("CUT"), on("MARK"), on("BEND")), (4, 4, 4));
    assert_eq!(on("LAYER_1"), 4, "other colours stay on their document layer");
    let layers = section(&pairs(&out.bytes), "TABLES").into_iter().filter(|o| text(o, 0) == "LAYER").collect::<Vec<_>>();
    let colour = |name: &str| layers.iter().find(|l| text(l, 2) == name).map(|l| num(l, 62));
    assert_eq!((colour("CUT"), colour("MARK"), colour("BEND")), (Some(1.0), Some(5.0), Some(3.0)), "red, blue and green");
    assert_eq!(out.report.shop, [1, 1, 1]);
    // Without shop layers, everything stays on the document's layers.
    let plain = run(&d, &DxfOptions { shop_layers: false, ..plasma(&d) });
    assert!(ents(&plain).iter().all(|e| !["CUT", "MARK"].contains(&text(e, 8))));
}

#[test]
fn small_gaps_close_and_large_ones_stay_open() {
    let open_square = |d: &mut Document, gap: f64, x: f64| {
        let mut bp = BezPath::new();
        bp.move_to(at(d, x, 1.0));
        bp.line_to(at(d, x + 2.0, 1.0));
        bp.line_to(at(d, x + 2.0, 3.0));
        bp.line_to(at(d, x, 3.0));
        bp.line_to(at(d, x, 1.0 + gap));
        node(d, PathData::from_bezpath(&bp), Paint::None, black())
    };
    let d = doc(|d| vec![open_square(d, 0.005, 1.0), open_square(d, 0.05, 5.0)]);
    let out = run(&d, &plasma(&d));
    assert_eq!((out.report.gaps_closed, out.report.closed, out.report.open), (1, 1, 1));
    // The closed square's last line ends on its first point.
    let all_lines = of_kind(&out, "LINE");
    let first_line = &all_lines[0..4];
    let last = &first_line[3];
    assert!((num(last, 11) - num(&first_line[0], 10)).abs() < 1e-6 && (num(last, 21) - num(&first_line[0], 20)).abs() < 1e-6);
    // A gap limit of 0 leaves both open.
    let none = run(&d, &DxfOptions { close_gaps: 0.0, ..plasma(&d) });
    assert_eq!((none.report.gaps_closed, none.report.open), (0, 2));
}

#[test]
fn hidden_layers_are_left_out_and_the_report_counts_what_was_written() {
    let mut d = plate();
    let hidden = d.add_layer(Some("Old"));
    let c = circle(at(&d, 9.0, 9.0), IN);
    let n = node(&mut d, c, Paint::None, black());
    d.insert(Some(hidden), 0, n).unwrap();
    if let Some(n) = d.node_mut(hidden) {
        n.visible = false;
    }
    let out = run(&d, &plasma(&d));
    assert_eq!(of_kind(&out, "CIRCLE").len(), 1, "the hidden layer's circle is not cut");
    let summary = out.report.summary(vectorcraft_doc::Unit::Inches);
    assert!(summary.contains("4 lines") && summary.contains("1 circle"), "{summary}");
    assert_eq!(DxfPreset::of(&plasma(&d)), DxfPreset::Plasma);
    assert_eq!(DxfPreset::of(&DxfOptions { geometry: DxfGeometry::Native, ..plasma(&d) }), DxfPreset::Custom);
    assert_eq!(DxfPreset::of(&DxfOptions { tolerance: 0.01, ..plasma(&d) }), DxfPreset::Custom);
}

#[test]
fn bad_tolerances_are_refused() {
    let d = plate();
    for o in
        [DxfOptions { tolerance: 0.0, ..plasma(&d) }, DxfOptions { tolerance: f64::NAN, ..plasma(&d) }, DxfOptions { close_gaps: -1.0, ..plasma(&d) }]
    {
        assert!(export(&d, &o).is_err());
    }
}

#[test]
fn the_shop_lines_swatches_are_the_colours_that_sort_onto_the_layers() {
    let lib = vectorcraft_color::libraries::builtin_library("shop-lines").expect("the Shop Lines library");
    for line in SHOP_LINES {
        let swatch = lib.groups.iter().flat_map(|g| &g.swatches).find(|s| s.name == line.name).expect("a swatch per shop line");
        let Paint::Solid { color, .. } = &swatch.paint else { panic!("a solid colour") };
        let [r, g, b, _] = color.to_rgba8(1.0);
        assert_eq!(shop_line_of_color([r, g, b]), Some(&line), "{}", line.name);
    }
    // Black and white are no shop line.
    assert!(shop_line_of_color([0, 0, 0]).is_none() && shop_line_of_color([255, 255, 255]).is_none());
    assert_eq!(shop_line_of_layer(" cut lines ").map(|l| l.layer), Some("CUT"));
    assert!(shop_line_of_layer("Cutouts").is_none());
}

#[test]
fn shape_builder_faces_and_merges_keep_their_arcs() {
    use vectorcraft_pathops::{Shape, merge_regions, regions};
    let d0 = doc(|_| vec![]);
    let square = shapes::rectangle(Rect::from_points(at(&d0, 1.0, 5.0), at(&d0, 5.0, 1.0)));
    let disc = circle(at(&d0, 5.0, 3.0), IN);
    let faces = regions(&[Shape::new(square, FillRule::NonZero, 0), Shape::new(disc, FillRule::NonZero, 1)]);
    let both = faces.iter().find(|r| r.sources == [0, 1]).expect("the face both cover").path.clone();
    let all: Vec<&vectorcraft_pathops::Region> = faces.iter().collect();
    let merged = merge_regions(&all);
    let d = doc(|d| vec![node(d, both, Paint::None, black()), node(d, merged, Paint::None, black())]);
    let out = run(&d, &plasma(&d));
    let arcs = of_kind(&out, "ARC");
    assert!(arcs.len() >= 2 && arcs.iter().all(|a| (num(a, 40) - 1.0).abs() < 1e-3), "half discs of the disc's radius: {arcs:?}");
    let sweeps: f64 = arcs.iter().map(|a| (num(a, 51) - num(a, 50)).rem_euclid(360.0)).sum();
    assert!((sweeps - 360.0).abs() < 0.1, "the face's half and the merge's half make the whole disc: {sweeps}");
    assert!(of_kind(&out, "SPLINE").is_empty());
}

/// docs/arcs.md, step C: a circle drawn with true arcs is one CIRCLE of its exact radius, and a
/// wrong bulge planted on a segment (a hand-edited file) never reaches the cut: the segment is the
/// cubic it is, and the file is the same as without the bulge.
#[test]
fn true_arcs_go_out_exact_and_a_planted_wrong_bulge_never_reaches_the_cut() {
    let d = plate();
    let hole = d.layers[0].children().into_iter().flatten().filter_map(|n| n.path_data()).find(|p| p.arc_count() == 4);
    assert!(hole.is_some(), "the hole is drawn as four true arcs");
    let clean = run(&d, &plasma(&d));
    let circles = of_kind(&clean, "CIRCLE");
    assert_eq!(circles.len(), 1);
    assert!((num(&circles[0], 40) - 0.25).abs() < 1e-9, "the arcs give the exact radius: {}", num(&circles[0], 40));
    // A bulge of a near half turn planted on one quarter of the hole: no longer an arc of the path
    let planted = doc(|d| {
        let mut hole = circle(at(d, 2.5, 3.0), 0.25 * IN);
        if let Some(a) = hole.subpaths[0].anchors.get_mut(1) {
            a.arc = 0.4;
        }
        assert_eq!(hole.arc_count(), 3, "the wrong bulge is not an arc");
        let (a, b) = (at(d, 1.0, 7.0), at(d, 7.0, 1.0));
        vec![
            node(d, shapes::rectangle(Rect::from_points(a, b)), Paint::solid(Color::rgb(0.5, 0.5, 0.5)), black()),
            node(d, hole, Paint::None, black()),
        ]
    });
    let out = run(&planted, &plasma(&planted));
    assert_eq!(out.bytes, clean.bytes, "the cut is the same as the drawing's cubics say");
}

/// docs/arcs.md, step D: a hole punched with Minus Front and the offset of a circle (a kerf) are
/// true arcs inside the drawing, on the circle they come from, not cubics recovered at export.
#[test]
fn a_punched_hole_and_an_offset_circle_are_true_arcs_in_the_drawing() {
    let plate = shapes::rectangle(Rect::new(0.0, 0.0, 6.0 * IN, 4.0 * IN));
    let centre = Point::new(3.0 * IN, 2.0 * IN);
    let hole = circle(centre, 0.5 * IN);
    let shapes_in =
        [vectorcraft_pathops::Shape::new(plate, FillRule::NonZero, 1), vectorcraft_pathops::Shape::new(hole.clone(), FillRule::NonZero, 2)];
    let punched = vectorcraft_pathops::pathfinder(vectorcraft_pathops::PathfinderOp::MinusFront, &shapes_in);
    let arcs: usize = punched.iter().map(|s| s.path.arc_count()).sum();
    assert!(arcs >= 2, "the hole keeps its arcs: {arcs}");
    let kerf = offset_path(&hole, 0.03 * IN, Join::Round, 4.0);
    assert!(kerf.arc_count() >= 2, "the offset of a circle is arcs: {}", kerf.arc_count());
    for sp in &kerf.subpaths {
        for i in 0..sp.segment_count() {
            if let Some(b) = sp.arc_at(i) {
                let n = sp.anchors.len();
                let (c, r, _) = vectorcraft_geom::bulge::arc_of(sp.anchors[i].p, sp.anchors[(i + 1) % n].p, b).unwrap();
                assert!(c.distance(centre) < 0.01 * IN && (r - 0.53 * IN).abs() < 0.001 * IN, "{c:?} {r}");
            }
        }
    }
}

/// docs/arcs.md: a part sent to the plasma table and opened again is drawn with true arcs, on the
/// circles the file gives, whether the file holds lines and arcs or polylines with bulges.
#[test]
fn a_plasma_dxf_opened_again_has_true_arcs_on_its_circles() {
    let d = doc(|d| {
        let (a, b) = (at(d, 1.0, 7.0), at(d, 7.0, 1.0));
        vec![
            node(d, shapes::rounded_rectangle(Rect::from_points(a, b), 0.5 * IN), Paint::None, black()),
            node(d, circle(at(d, 2.5, 3.0), 0.25 * IN), Paint::None, black()),
        ]
    });
    for geometry in [DxfGeometry::LinesArcs, DxfGeometry::Polylines] {
        let out = run(&d, &DxfOptions { geometry, ..plasma(&d) });
        let back = import(&out.bytes, &ImportOptions::default()).expect("read back").document;
        // Every true arc's radius and the sweep each radius adds up to, in inches.
        let mut radii: Vec<(f64, f64)> = vec![];
        back.walk(|n| {
            for sp in n.path_data().map(|p| p.subpaths.as_slice()).unwrap_or_default() {
                let k = sp.anchors.len();
                for i in 0..sp.segment_count() {
                    let Some(b) = sp.arc_at(i) else { continue };
                    let (_, r, sweep) = vectorcraft_geom::bulge::arc_of(sp.anchors[i].p, sp.anchors[(i + 1) % k].p, b).expect("an arc");
                    match radii.iter_mut().find(|(x, _)| (x - r / IN).abs() < 1e-4) {
                        Some((_, s)) => *s += sweep.abs().to_degrees(),
                        None => radii.push((r / IN, sweep.abs().to_degrees())),
                    }
                }
            }
        });
        radii.sort_by(|a, b| a.0.total_cmp(&b.0));
        assert_eq!(radii.len(), 2, "{geometry:?}: the hole's and the corners' radii: {radii:?}");
        for ((r, sweep), want) in radii.iter().zip([0.25, 0.5]) {
            assert!((r - want).abs() < 1e-5, "{geometry:?}: radius {r} in, not {want}");
            assert!((sweep - 360.0).abs() < 1e-3, "{geometry:?}: the arcs of radius {r} sweep {sweep}°, a whole turn");
        }
    }
}
