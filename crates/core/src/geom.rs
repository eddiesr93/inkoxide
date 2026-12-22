//! Plane geometry shared by layout, pagination, fonts and painting:
//! rectangles and 2×3 affine matrices, in points with y growing downwards.

use crate::schema::Edges;

/// Overflow below this (points) is rounding, not worth a clip.
pub(crate) const CLIP_EPS: f32 = 1e-3;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub(crate) struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    /// Shrunk by `e` on each side, to no less than nothing.
    pub fn inset(self, e: Edges<f32>) -> Self {
        Self::new(
            self.x + e.left,
            self.y + e.top,
            (self.w - e.left - e.right).max(0.0),
            (self.h - e.top - e.bottom).max(0.0),
        )
    }

    /// Whether this sticks out of `outer` on some side by more than
    /// [`CLIP_EPS`]: content drawn here needs a clip to `outer`.
    pub fn overflows(self, outer: Rect) -> bool {
        self.x < outer.x - CLIP_EPS
            || self.y < outer.y - CLIP_EPS
            || self.x + self.w > outer.x + outer.w + CLIP_EPS
            || self.y + self.h > outer.y + outer.h + CLIP_EPS
    }

    /// Whether this and `o` have an area in common, by more than
    /// [`CLIP_EPS`].
    pub fn overlaps(self, o: Rect) -> bool {
        self.x + CLIP_EPS < o.x + o.w
            && o.x + CLIP_EPS < self.x + self.w
            && self.y + CLIP_EPS < o.y + o.h
            && o.y + CLIP_EPS < self.y + self.h
    }

    /// What of this is in `o`: nothing of it leaves an empty rectangle.
    pub fn clipped(self, o: Rect) -> Self {
        let (x0, y0) = (self.x.max(o.x), self.y.max(o.y));
        let x1 = (self.x + self.w).min(o.x + o.w);
        let y1 = (self.y + self.h).min(o.y + o.h);
        Self::new(x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
    }

    /// Grown by `e` on each side (shrunk where negative, to no less than
    /// nothing).
    pub fn outset(self, e: Edges<f32>) -> Self {
        Self::new(
            self.x - e.left,
            self.y - e.top,
            (self.w + e.left + e.right).max(0.0),
            (self.h + e.top + e.bottom).max(0.0),
        )
    }

    /// The smallest rectangle that covers both.
    pub fn union(self, o: Rect) -> Self {
        let (x0, y0) = (self.x.min(o.x), self.y.min(o.y));
        let x1 = (self.x + self.w).max(o.x + o.w);
        let y1 = (self.y + self.h).max(o.y + o.h);
        Self::new(x0, y0, x1 - x0, y1 - y0)
    }
}

/// `a · b`: applies `b` first, then `a` (PDF matrix order `[a b c d e f]`).
pub(crate) fn mul(a: [f32; 6], b: [f32; 6]) -> [f32; 6] {
    [
        a[0] * b[0] + a[2] * b[1],
        a[1] * b[0] + a[3] * b[1],
        a[0] * b[2] + a[2] * b[3],
        a[1] * b[2] + a[3] * b[3],
        a[0] * b[4] + a[2] * b[5] + a[4],
        a[1] * b[4] + a[3] * b[5] + a[5],
    ]
}

/// The inverse of `m`, when it has one.
pub(crate) fn invert(m: [f32; 6]) -> Option<[f32; 6]> {
    let [a, b, c, d, e, f] = m;
    let det = a * d - b * c;
    if det == 0.0 || !det.is_finite() {
        return None;
    }
    let inv = [d / det, -b / det, -c / det, a / det, 0.0, 0.0];
    let r = [
        inv[0],
        inv[1],
        inv[2],
        inv[3],
        -(inv[0] * e + inv[2] * f),
        -(inv[1] * e + inv[3] * f),
    ];
    r.iter().all(|v| v.is_finite()).then_some(r)
}

/// Point `(x, y)` transformed by `m`.
pub(crate) fn apply(m: [f32; 6], (x, y): (f32, f32)) -> (f32, f32) {
    (m[0] * x + m[2] * y + m[4], m[1] * x + m[3] * y + m[5])
}

/// The upright rectangle that `rect` covers once transformed by `m`.
pub(crate) fn bounds(m: [f32; 6], rect: Rect) -> Rect {
    let Rect { x, y, w, h } = rect;
    let corners = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)].map(|p| apply(m, p));
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (px, py) in corners {
        (x0, y0, x1, y1) = (x0.min(px), y0.min(py), x1.max(px), y1.max(py));
    }
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

/// The sine and cosine of `degrees`, exact for quarter turns (sideways
/// glyphs in vertical text), where `sin_cos` leaves a trace of rounding.
pub(crate) fn sin_cos_degrees(degrees: f32) -> (f32, f32) {
    match degrees.rem_euclid(360.0) {
        0.0 => (0.0, 1.0),
        90.0 => (1.0, 0.0),
        180.0 => (0.0, -1.0),
        270.0 => (-1.0, 0.0),
        d => d.to_radians().sin_cos(),
    }
}

/// Point `(x, y)` rotated by `degrees` (clockwise, y down) about the
/// origin.
pub(crate) fn rotate((x, y): (f32, f32), degrees: f32) -> (f32, f32) {
    let (sin, cos) = sin_cos_degrees(degrees);
    (x * cos - y * sin, x * sin + y * cos)
}

#[cfg(test)]
mod tests {
    #[test]
    fn quarter_turns_are_exact() {
        use super::{rotate, sin_cos_degrees};
        assert_eq!(sin_cos_degrees(0.0), (0.0, 1.0));
        assert_eq!(sin_cos_degrees(90.0), (1.0, 0.0));
        assert_eq!(sin_cos_degrees(-90.0), (-1.0, 0.0));
        assert_eq!(sin_cos_degrees(450.0), (1.0, 0.0));
        let (sin, cos) = sin_cos_degrees(30.0);
        assert!((sin - 0.5).abs() < 1e-6 && (cos - 0.75f32.sqrt()).abs() < 1e-6);
        assert_eq!(rotate((2.0, 1.0), 90.0), (-1.0, 2.0));
        assert_eq!(rotate((2.0, 1.0), -90.0), (1.0, -2.0));
    }
}
