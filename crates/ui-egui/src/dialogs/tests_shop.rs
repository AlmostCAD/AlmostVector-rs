//! The shop's starting values: Offset Path opens on round joins at 1/8 in, and OK grows a circle
//! by that much.

use serde_json::json;

use super::tests_export::{app, confirm, frame};
use super::tests_raster_formats::fields;

#[test]
fn offset_path_opens_on_round_joins_at_an_eighth_of_an_inch() {
    let (mut app, _) = app(1);
    app.run("shape.ellipse", json!({"x": 72, "y": 72, "width": 72, "height": 72})).unwrap();
    app.run("ui.menuDialog", json!({"command": "object.path.offsetPath"})).unwrap();
    frame(&mut app);
    let f = fields(&app);
    assert_eq!(f.text("joins"), Some("round"));
    let offset = f.number("offset").unwrap();
    assert!((offset - 9.0).abs() < 1e-9, "1/8 in: {offset} pt");
    confirm(&mut app);
    // The new outline is a circle 1/8 in larger all round.
    let st = app.session.active().unwrap();
    let grown = st.selection.objects.first().and_then(|id| st.doc.node(*id)).and_then(|n| n.geometric_bounds()).unwrap();
    assert!((grown.width() - 90.0).abs() < 0.5 && (grown.height() - 90.0).abs() < 0.5, "{grown:?}");
}
