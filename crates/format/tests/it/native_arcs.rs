//! True arc segments in the native file (docs/arcs.md, step E): a circle's bulges are written and
//! read back, also with rounded geometry and in the older versions; a file written before arcs (no
//! bulges) opens as the cubics it always was; a wrong bulge planted in a file is no arc.

use serde_json::Value;
use vectorcraft_doc::Document;
use vectorcraft_format::{SaveOptions, load, save_with};
use vectorcraft_geom::PathData;
use vectorcraft_geom::Rect;
use vectorcraft_geom::shapes;
use vectorcraft_testkit::fixtures::DocBuilder;

/// A document holding one 1/2 in circle (four quarter arcs).
fn circle_doc() -> Document {
    let mut b = DocBuilder::new(720.0, 720.0);
    let node = b.path_node(shapes::ellipse(Rect::new(100.37, 100.71, 136.37, 136.71)), Default::default());
    b.add(node);
    b.doc
}

fn paths(d: &Document) -> Vec<PathData> {
    let mut v = vec![];
    d.walk(|n| v.extend(n.path_data().cloned()));
    v
}

/// Every anchor object of the file's JSON, in order.
fn anchors_mut(v: &mut Value, f: &mut impl FnMut(&mut serde_json::Map<String, Value>)) {
    match v {
        Value::Object(o) => {
            for (k, x) in o.iter_mut() {
                match x {
                    Value::Array(a) if k == "anchors" => a.iter_mut().filter_map(Value::as_object_mut).for_each(&mut *f),
                    _ => anchors_mut(x, f),
                }
            }
        }
        Value::Array(a) => a.iter_mut().for_each(|x| anchors_mut(x, f)),
        _ => {}
    }
}

#[test]
fn a_circles_arcs_are_saved_and_read_back() {
    let d = circle_doc();
    assert_eq!(paths(&d)[0].arc_count(), 4);
    for o in [
        SaveOptions::default(),
        SaveOptions { compress: true, ..SaveOptions::default() },
        SaveOptions { precision: Some(3), ..SaveOptions::default() },
        SaveOptions { precision: Some(0), ..SaveOptions::default() },
        SaveOptions { version: 1, ..SaveOptions::default() },
        SaveOptions { version: 2, ..SaveOptions::default() },
    ] {
        let back = load(&save_with(&d, &o).unwrap()).unwrap();
        let p = paths(&back);
        assert_eq!(p.len(), 1);
        assert_eq!(p[0].arc_count(), 4, "version {} compress {} precision {:?}", o.version, o.compress, o.precision);
    }
}

#[test]
fn a_file_without_bulges_opens_as_cubics_and_a_planted_wrong_bulge_is_no_arc() {
    let d = circle_doc();
    let mut v: Value = serde_json::from_slice(&save_with(&d, &SaveOptions::default()).unwrap()).unwrap();
    // A file from before arcs: the same anchors, no bulges.
    let mut old = v.clone();
    let mut had = 0;
    anchors_mut(&mut old, &mut |a| had += usize::from(a.remove("arc").is_some()));
    assert_eq!(had, 4, "each quarter arc's anchor writes its bulge");
    let read = paths(&load(&serde_json::to_vec(&old).unwrap()).unwrap());
    assert_eq!(read[0].arc_count(), 0, "no bulges, no arcs");
    for (a, b) in read[0].subpaths[0].anchors.iter().zip(&paths(&d)[0].subpaths[0].anchors) {
        assert_eq!((a.p, a.h_in, a.h_out), (b.p, b.h_in, b.h_out), "the cubics are the same");
    }
    // A bulge edited by hand into a near half turn on the second anchor.
    let mut i = 0;
    anchors_mut(&mut v, &mut |a| {
        if i == 1 {
            a.insert("arc".into(), Value::from(0.4));
        }
        i += 1;
    });
    let mut planted = paths(&load(&serde_json::to_vec(&v).unwrap()).unwrap()).remove(0);
    assert_eq!(planted.arc_count(), 3, "the wrong bulge does not agree with its handles");
    assert!(planted.settle_arcs(), "settling drops it");
    assert_eq!((planted.subpaths[0].anchors[1].arc, planted.arc_count()), (0.0, 3));
}
