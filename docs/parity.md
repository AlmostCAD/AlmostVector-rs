# Shop parity: the classic AlmostVector's shop features in this fork

The classic AlmostVector (JavaScript, inches, Y up, every path made of lines, true arcs and
cubics) was built for one shop job: drawing flat parts and sending them to the plasma table as a
DXF in which a hole is one CIRCLE and a round corner one ARC. This fork keeps every path as cubics
(points, y down), so the shop's arcs are recovered where it matters: on the way out to the DXF.

This list is every classic feature a shop user relies on, checked against the fork: **present**,
**partly** or **missing**, before and after the `parity` branch. The classic's tool specs with
their acceptance tests (`docs/tool-specs/`) were not in the classic checkout this list was made
from (only the published files are), so the list comes from its source (`src/core/io/dxf-export.js`,
`src/core/geom/offset.js`, `src/data/*.json`, the menu catalog and tool registry) and its tests.

## Counts

| | present | partly | missing |
|---|---:|---:|---:|
| Before | 20 | 12 | 12 |
| After | 41 | 1 | 2 |

## DXF export for the plasma table

| # | Feature | Before | After | Where / how |
|---|---|---|---|---|
| 1 | A hole goes out as one CIRCLE | partly: only a four-cubic circle drawn as one, not a boolean or offset result | present | `crates/cad/src/arcs.rs`: runs of cubics on one circle within the tolerance are one arc (a run drawn as arcs are drawn gives its circle exactly, from its ends and end tangents); a closed outline of arcs on one circle is a CIRCLE |
| 2 | A round corner goes out as one ARC | partly: as a polyline bulge, and only when every curve of the path is circular; R12 strokes flattened | present | LINE + ARC entities, or bulges |
| 3 | A "lines and arcs" file: LINE, ARC and CIRCLE only, R12 | missing | present | `DxfGeometry::LinesArcs` |
| 4 | R12 POLYLINE with bulges, one per outline, holes as CIRCLE | partly | present | `DxfGeometry::Polylines` with R12 |
| 5 | R2000 LWPOLYLINE with bulges | partly | present | `DxfGeometry::Polylines` with 2000 |
| 6 | Any other curve as the fewest arcs within the tolerance, never a spline or a pile of lines | missing (SPLINE) | present | biarc fitting, halved until within tolerance, arcs on one circle joined again |
| 7 | Curve tolerance option (default 0.001 in) | missing | present | `tolerance` option, dialog row Curve Tolerance |
| 8 | Close Gaps Under option (default 0.01 in) | missing | present | `closeGaps` option, dialog row |
| 9 | Inches, `$INSUNITS` 1, by default; origin at the first artboard's bottom-left corner | partly: a unit option, mm by default | present | every DXF export defaults to 1 unit = 1 in (`DxfOptions::default`); DXF Options start on Plasma Table; R12 files carry `$INSUNITS` and `$MEASUREMENT` too (the shared writer adds them from 2000 only) |
| 10 | Origin at the artboard's bottom-left corner, Y up | present | present | |
| 11 | A DXF layer per document layer, R12 name rules | present | present | |
| 12 | Hidden layers are not cut | partly: written, switched off | present | left out with lines and arcs |
| 13 | Each path written once, filled, stroked or both | missing (outline + stroke line, a double cut) | present | `Scene::shop_shape` |
| 14 | Cut, mark and bend lines on CUT, MARK, BEND layers in the shop's colours | missing | present | `SHOP_LINES`, `shopLayers` option; by stroke colour or by a layer named Cut/Mark/Bend |
| 15 | A DXF report after export (entities, closed/open outlines, gaps closed, deviation) | missing | present | `DxfOutput::report`, given as the export's note ("DXF report: …") |
| 16 | No hatches, images or type styles in the shop file | partly: options, on by default | present | Plasma Table preset |
| 17 | Export selected art only | present | present | |
| 18 | Choose the artboard, or one file per artboard | present | present | |
| 19 | The DXF choices are remembered between exports | present | present | |
| 20 | Bad numbers never crash the export; refused options keep the dialog open | present | present | tolerance and gap limit checked |

## Geometry

| # | Feature | Before | After | Where / how |
|---|---|---|---|---|
| 21 | Offset Path with round, miter and bevel joins and a miter limit | present | present | `object.path.offsetPath` |
| 22 | The offset of an arc is an arc (a kerf offset keeps a hole a circle) | partly: cubic approximations, written as splines | present | the offset's arcs come out as ARC/CIRCLE of radius r ± d (tests) |
| 23 | Offset Path starts on round joins, 1/8 in | partly: miter, 10 pt | present | the Offset Path dialog opens on round, 1/8 in (the automation command's own defaults stay) |
| 24 | Pathfinder, all ten operations | present | present | |
| 25 | Pathfinder results keep their arcs | partly: refit cubics, often written as splines | present | test: a punched hole is a CIRCLE, a tab's round end one ARC |
| 26 | Shape Builder tool | present | present | |
| 27 | Shape Builder faces and merges keep their arcs | partly | present | test: a face and a merge are ARCs of the disc |
| 28 | Outline Stroke, Expand, Expand Shape | present | present | |
| 29 | Join, Close, Reverse Path Direction, Average | present | present | |
| 30 | Join and Average (one step) | present | present | `path.averageJoin`, Object › Path › Average & Join… |
| 31 | Move, Rotate, Reflect, Scale, Shear dialogs, Transform Again, Transform Each | present | present | |
| 32 | Compound paths and their fill rules | present | present | |

## Document and shop setup

| # | Feature | Before | After | Where / how |
|---|---|---|---|---|
| 33 | Sheet sizes in New Document (3 × 8, 4 × 8, 4 × 10, 5 × 10, 5 × 20 ft) | missing | present | New Document › Sheet Metal |
| 34 | ARCH C and ARCH D paper | missing | present | New Document › Print, after the paper sizes |
| 35 | Shop swatches: cut, mark and bend lines, note, mild steel, stainless, aluminum | missing | present | Window › Swatch Libraries › Shop Lines; the colours are the DXF's shop layers' |
| 36 | Inches (and feet-inches) as the units a shop user sees first | partly: a preference, points by default | partly | the general-units default is shared by many tests and the automation interface; not changed here |
| 37 | CAD-style readouts: origin bottom-left, Y up | missing | missing | not built |
| 38 | DXF import: ARC, CIRCLE and bulges read as true circles | present | present | |
| 39 | SVG, PDF and PNG export | present | present | |
| 40 | Tools: pen, pencil, shapes, select, direct select, group select, lasso, scissors, add/delete anchor, measure, rotate, reflect, scale, shear, eyedropper, zoom, hand | present | present | |
| 41 | Guides, snapping, smart guides, outline view, isolation mode | present | present | |
| 42 | Select same fill / stroke / weight, next object above / below | present | present | |
| 43 | Several drawings in tabs, autosave and recovery | present | present | |
| 44 | Arcs stay true arcs inside the drawing (an arc segment kind in the path model) | missing | missing | the fork's paths are cubics; arcs are recovered on the way out (rows 1–6, 22, 25, 27) |

## Notes

- The shop colours (cut #d40000, mark #0066cc, bend #009933) are the classic's swatches, which
  were placeholders there too until the shop gives its own. They live in `vectorcraft_cad::SHOP_LINES`
  and the Shop Lines swatch library; a test keeps the two equal.
- The automation command `document.exportDxf` defaults to the Custom preset (DXF 2018, lines,
  polylines and splines) in inches, one drawing unit per inch, from the first artboard's
  bottom-left corner; `dxfPreset: "plasma"` gives the shop file. The DXF Options dialog (File ›
  Export As › DXF) starts on Plasma Table.
