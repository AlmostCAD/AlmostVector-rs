# True arcs inside the drawing (parity row 44)

The classic AlmostVector keeps a circle or a rounded corner as arcs from the moment it is drawn to
the DXF: a path segment is a line, a cubic or an **arc** with a bulge `b = tan(sweep / 4)` (the
DXF's sign). This fork's paths are anchors with cubic handles, and until this work the shop's arcs
were recovered only on the way out (`crates/cad/src/arcs.rs`). This note is the plan for an arc
segment kind in the path model, landed in steps, each with tests.

## The model

- An anchor carries `arc`: the bulge of the segment that **leaves** it (to the next anchor, or for
  the last anchor of a closed subpath, back to the first). `0` is no arc (a bulge of 0 would be a
  straight line, which is a line, not an arc).
- The bulge is in **document space** (points, y down) with the DXF's sign as the drawing reads it:
  positive turns counter-clockwise **on the page** (the DXF is y up), so a flip of y in the DXF
  writer keeps the number as it is.
- The anchor's cubic handles stay, and for an arc segment they are the arc's cubic (handles along
  the tangents, `4/3 · tan(sweep / 4) · r` long). Everything that does not know about arcs (the
  renderer, hit testing, snapping, booleans, SVG/PDF writers) keeps drawing the cubic, which for a
  quarter circle is within 0.03% of the radius.
- **The arc is checked, never trusted**: a segment is an arc only when its bulge and its cubic
  agree (`SubPath::arc_at`): the cubic's handles must be where the bulge puts them, within a
  small tolerance relative to the chord. An edit that does not know about arcs (moving one
  anchor, pulling a handle) leaves a cubic that no longer agrees, and the segment simply reads as
  the cubic it now is. A planted wrong bulge (a file edited by hand, a bug) is caught the same
  way: it is ignored, and `PathData::settle_arcs` drops it. So a stale bulge can never send a
  wrong arc to the plasma table.
- A segment's sweep is at most a quarter turn (`|b| <= tan(pi / 8)`, with slack for rounding),
  so its cubic stays a faithful picture of it. Bigger arcs are split at creation: a circle is
  four quarter arcs (the classic used two halves; the DXF out is the same CIRCLE).
- The arc of a bulge (centre, radius, handles) and the bulge of a cubic are worked out with
  `+ - * /` and `sqrt` only, never `sin`, `atan2` or `hypot`, which round differently from one
  platform's maths library to another: a path operation's result, and so a file or a pinned test,
  is the same on every system.
- Files: the anchor writes `"arc": b` only when it is not 0. Files written before have no such
  key and read as cubics, as they always did (the DXF writer still recovers their arcs as before).
  Older builds ignore the key, and a save down to file version 1 keeps it too.

## What keeps the arcs

| Step | What | Tests |
|---|---|---|
| A | The model: `Anchor::arc`, the cubic of a bulge, `SubPath::arc_at` (checked), `PathData::settle_arcs`, serde, transforms (a similarity keeps the arc and a reflection flips its sign; any other drops it), reverse (the bulges move to the other end of their segments and change sign), `insert_anchor` on an arc splits it into two arcs | round trip through JSON, old file without arcs, rotate/scale/reflect keep it, a non-uniform scale drops it, reverse, split, a planted wrong bulge ignored and dropped |
| B | The shop's shapes draw arcs: circles (Ellipse tool with equal sides, `shape.ellipse`), rounded rectangle corners (round corners only, not inverted or chamfer), the live shapes' expanded paths | a circle is four arcs; a rounded rectangle has four corner arcs; an ellipse has none |
| C | The DXF writer emits an arc segment as one ARC (or, all round, one CIRCLE) of its exact circle: an arc segment's cubic is the arc's own, and the writer takes the circle from its ends and end tangents exactly (`crates/cad/src/arcs.rs`), not from a fit, and never from the bulge number alone | a circle with arcs is a CIRCLE whose radius is exact; a wrong bulge planted on a segment leaves the DXF byte for byte as the drawing's cubics say |
| D | Pathfinder, Shape Builder and Offset Path mark the arcs of their results: each result cubic that lies on a circle (the recovery the DXF writer does today, per segment) gets its bulge | a punched hole keeps arcs; the offset of a circle is arcs of r + d |
| E | Save and open keep the arcs (native file, also when Path Precision rounds the anchors: an arc's handles are drawn again from its rounded ends); copy and paste keep them (same JSON) | a circle keeps its arcs through a move, Copy and Paste, Save, Close and Open (engine); the native file round trip with compression and rounding, a file without bulges reads as its cubics, a bulge edited into a file is no arc (format) |
| F | DXF import marks the arcs it reads: CIRCLE, ARC and polyline bulges are drawn as exact arc cubics, which become arc segments (a stretched arc, an ellipse, stays cubics) | a plasma DXF (lines and arcs, or polylines with bulges) opened again has true arcs of the hole's and the corners' radii, each a whole turn |
| G | `path.create` (what the agent tools and scripts draw paths with) marks the arcs of its path data (`A` commands) and of anchors whose handles draw an arc exactly | a slot's two half circles are true arcs of its radius making a whole turn; a free curve is no arc |

Editing that the model handles by itself: moving, rotating, scaling uniformly and reflecting a
whole path (A), reversing (A), Add Anchor Point and the Scissors on an arc (A: the split), Join
(the anchors carry their bulges). Editing that ends an arc by design: dragging one anchor of an
arc segment or one of its handles (the segment becomes the cubic the person shaped).

## Later

- The DXF writer could read the bulges themselves; the scene hands it outlines as cubics today.

- Direct Selection dragging an arc segment could keep it an arc (move the bulge), as the classic's
  arc segments do; today it becomes a cubic.
- The SVG writer could write an `A` command for an arc segment.
- SVG import could mark the arcs of `A` commands and `<circle>` elements as `path.create` and
  the DXF import do.
- A transform that is not a similarity drops the bulges, so a shear and back leaves cubics on the
  circle (the DXF still recovers them); the result of a transform could be marked again.
- Offset Path could offset arc segments directly (radius ± d) instead of marking its cubic result.
