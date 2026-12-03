//! How positions read to a person: from which point, and which way Y counts.
//!
//! The document is in points with Y down. With CAD readouts (Preferences › Units › Origin at
//! Bottom Left, Y Up, the shop's default) positions count from the artboard's bottom-left corner
//! and Y counts up, as on a drawing; without, from the ruler origin with Y down. Rulers, the Info
//! and Transform panels, the status bar, the fields that take a position and the automation answers
//! that report one all read through a [`Readout`], so they agree.

use super::guides::RulerMode;
use super::{Document, Point, Vec2};
use crate::limits::MAX_COORD;

/// Where positions count from and which way Y counts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Readout {
    /// The zero point, in document points.
    pub origin: Point,
    /// Y counts up the page (CAD style); else down.
    pub y_up: bool,
}

impl Readout {
    /// Positions counted from `origin`, Y down: how the program read before CAD readouts.
    pub fn down(origin: Point) -> Self {
        Self { origin, y_up: false }
    }

    /// A document point as it reads: its distance right of the origin and above it (Y up) or
    /// below it (Y down).
    pub fn shown(self, p: Point) -> Point {
        Point::new(p.x - self.origin.x, self.shown_y(p.y))
    }

    /// The document point that reads as `shown` (the inverse of [`Self::shown`]).
    pub fn placed(self, shown: Point) -> Point {
        Point::new(shown.x + self.origin.x, self.placed_y(shown.y))
    }

    /// A document x as it reads.
    pub fn shown_x(self, x: f64) -> f64 {
        x - self.origin.x
    }

    /// A document y as it reads.
    pub fn shown_y(self, y: f64) -> f64 {
        if self.y_up { self.origin.y - y } else { y - self.origin.y }
    }

    /// The document y that reads as `shown`.
    pub fn placed_y(self, shown: f64) -> f64 {
        if self.y_up { self.origin.y - shown } else { self.origin.y + shown }
    }

    /// A move or a distance between two points as it reads: up is a positive dY with Y up.
    pub fn delta(self, v: Vec2) -> Vec2 {
        if self.y_up { Vec2::new(v.x, -v.y) } else { v }
    }

    /// The document move that reads as `shown` (the inverse of [`Self::delta`], the same flip).
    pub fn placed_delta(self, shown: Vec2) -> Vec2 {
        self.delta(shown)
    }
}

impl Document {
    /// How positions read with artboard `index` active: from [`Self::ruler_origin_for`] with Y
    /// down; with `y_up`, from the artboard's bottom-left corner (the first artboard's with global
    /// rulers) with Y up, unless the person moved the ruler origin, which then stays where they put
    /// it.
    pub fn readout_for(&self, index: usize, y_up: bool) -> Readout {
        if !y_up {
            return Readout::down(self.ruler_origin_for(index));
        }
        let moved = match self.rulers {
            RulerMode::Global => self.ruler_origin_or_zero() != Point::ZERO,
            RulerMode::Artboard => self
                .artboards
                .get(index)
                .or_else(|| self.artboards.first())
                .is_some_and(|ab| self.artboard_ruler_origins.get(&ab.id).is_some_and(|o| *o != Vec2::ZERO)),
        };
        let board = match self.rulers {
            RulerMode::Global => self.artboards.first(),
            RulerMode::Artboard => self.artboards.get(index).or_else(|| self.artboards.first()),
        };
        let origin = match board {
            Some(ab) if !moved => Point::new(ab.rect.x0, ab.rect.y1),
            _ => self.ruler_origin_for(index),
        };
        let fine = origin.is_finite() && origin.x.abs() <= MAX_COORD && origin.y.abs() <= MAX_COORD;
        Readout { origin: if fine { origin } else { self.ruler_origin_for(index) }, y_up: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cad_readouts_count_up_from_the_artboards_bottom_left_corner() {
        let d = Document::new(612.0, 792.0);
        let r = d.readout_for(0, true);
        let ab = d.artboards[0].rect;
        // the bottom-left corner reads 0, 0 and a point an inch above and right of it reads 72, 72
        assert_eq!(r.shown(Point::new(ab.x0, ab.y1)), Point::ZERO);
        let p = r.shown(Point::new(ab.x0 + 72.0, ab.y1 - 72.0));
        assert!(p.x > 0.0 && p.y > 0.0, "up and right are positive: {p:?}");
        // the top edge reads higher than the bottom, unlike the Y-down reading
        let down = d.readout_for(0, false);
        assert!(r.shown_y(ab.y0) > r.shown_y(ab.y1) && down.shown_y(ab.y0) < down.shown_y(ab.y1));
        // typed back, a reading is the same point
        let q = Point::new(100.0, 250.0);
        assert!((r.placed(r.shown(q)) - q).hypot() < 1e-9 && (down.placed(down.shown(q)) - q).hypot() < 1e-9);
        // moving up is a positive dY
        assert!(r.delta(Vec2::new(0.0, -10.0)).y > 0.0 && down.delta(Vec2::new(0.0, -10.0)).y < 0.0);
    }

    #[test]
    fn a_moved_ruler_origin_stays_where_the_person_put_it() {
        let mut d = Document::new(612.0, 792.0);
        let id = d.artboards[0].id;
        d.artboard_ruler_origins.insert(id, Vec2::new(36.0, 100.0));
        let r = d.readout_for(0, true);
        assert_eq!(r.origin, d.ruler_origin_for(0));
        assert!(r.y_up);
    }
}
