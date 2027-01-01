//! Path construction: rectangles, rounded rectangles, border rings.

use super::{Path, PathSeg};
use crate::geom::Rect;
use crate::schema::Edges;

/// Bézier circle approximation constant.
pub(crate) const KAPPA: f32 = 0.552_284_8;

/// Corner radii `(rx, ry)` in order top-left, top-right, bottom-right,
/// bottom-left.
pub(crate) type Radii = [(f32, f32); 4];

pub(crate) const NO_RADII: Radii = [(0.0, 0.0); 4];

pub(crate) fn uniform_radii(r: f32, w: f32, h: f32) -> Radii {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    [(r, r); 4]
}

/// Per-corner radii (top-left, top-right, bottom-right, bottom-left),
/// scaled down together when two on one side would overlap (CSS
/// Backgrounds §5.5).
pub(crate) fn corner_radii(c: [f32; 4], w: f32, h: f32) -> Radii {
    let c = c.map(|r| r.max(0.0));
    let mut f: f32 = 1.0;
    for (sum, side) in [
        (c[0] + c[1], w),
        (c[3] + c[2], w),
        (c[0] + c[3], h),
        (c[1] + c[2], h),
    ] {
        if sum > side {
            f = f.min(side.max(0.0) / sum);
        }
    }
    c.map(|r| (r * f, r * f))
}

pub(crate) fn is_square(radii: &Radii) -> bool {
    radii.iter().all(|&(rx, ry)| rx <= 0.0 || ry <= 0.0)
}

/// Inner radii of a ring whose edges are inset by `inset`.
pub(crate) fn inset_radii(radii: &Radii, inset: Edges<f32>) -> Radii {
    let Edges {
        top: t,
        right: r,
        bottom: b,
        left: l,
    } = inset;
    let sub = |(rx, ry): (f32, f32), dx: f32, dy: f32| ((rx - dx).max(0.0), (ry - dy).max(0.0));
    [
        sub(radii[0], l, t),
        sub(radii[1], r, t),
        sub(radii[2], r, b),
        sub(radii[3], l, b),
    ]
}

/// The area of each side of a border (top, right, bottom, left): a
/// quadrilateral from the outer edge to the inner one, cut from its
/// neighbours along the line through the outer and inner corners. At a
/// rounded corner the line goes on to the chord of the inner arc, so that
/// the four areas hold the whole ring.
pub(crate) fn border_sides(rect: Rect, widths: Edges<f32>, radii: &Radii) -> [[(f32, f32); 4]; 4] {
    let inner = rect.inset(widths);
    let inner_radii = inset_radii(radii, widths);
    let corners = |q: Rect| {
        let (r, b) = (q.x + q.w, q.y + q.h);
        [(q.x, q.y), (r, q.y), (r, b), (q.x, b)]
    };
    let outer = corners(rect);
    let mut cut = corners(inner);
    for ((cut, &(ox, oy)), &(rx, ry)) in cut.iter_mut().zip(&outer).zip(&inner_radii) {
        let (dx, dy) = (cut.0 - ox, cut.1 - oy);
        if rx > 0.0 && ry > 0.0 && (dx != 0.0 || dy != 0.0) {
            let t = 1.0 / (dx.abs() / rx + dy.abs() / ry);
            *cut = (cut.0 + t * dx, cut.1 + t * dy);
        }
    }
    std::array::from_fn(|k| {
        let next = (k + 1) % 4;
        [outer[k], outer[next], cut[next], cut[k]]
    })
}

/// Appends a clockwise (in y-down space) rounded rectangle.
pub(crate) fn push_rounded_rect(p: &mut Path, rect: Rect, radii: &Radii) {
    let Rect { x, y, w, h } = rect;
    let segs = &mut p.segs;
    if is_square(radii) {
        segs.extend([
            PathSeg::MoveTo(x, y),
            PathSeg::LineTo(x + w, y),
            PathSeg::LineTo(x + w, y + h),
            PathSeg::LineTo(x, y + h),
            PathSeg::Close,
        ]);
        return;
    }
    let [(tlx, tly), (trx, try_), (brx, bry), (blx, bly)] = *radii;
    let (r, b) = (x + w, y + h);
    segs.push(PathSeg::MoveTo(x + tlx, y));
    segs.push(PathSeg::LineTo(r - trx, y));
    if trx > 0.0 && try_ > 0.0 {
        segs.push(PathSeg::CubicTo(
            r - trx + KAPPA * trx,
            y,
            r,
            y + try_ - KAPPA * try_,
            r,
            y + try_,
        ));
    }
    segs.push(PathSeg::LineTo(r, b - bry));
    if brx > 0.0 && bry > 0.0 {
        segs.push(PathSeg::CubicTo(
            r,
            b - bry + KAPPA * bry,
            r - brx + KAPPA * brx,
            b,
            r - brx,
            b,
        ));
    }
    segs.push(PathSeg::LineTo(x + blx, b));
    if blx > 0.0 && bly > 0.0 {
        segs.push(PathSeg::CubicTo(
            x + blx - KAPPA * blx,
            b,
            x,
            b - bly + KAPPA * bly,
            x,
            b - bly,
        ));
    }
    segs.push(PathSeg::LineTo(x, y + tly));
    if tlx > 0.0 && tly > 0.0 {
        segs.push(PathSeg::CubicTo(
            x,
            y + tly - KAPPA * tly,
            x + tlx - KAPPA * tlx,
            y,
            x + tlx,
            y,
        ));
    }
    segs.push(PathSeg::Close);
}

pub(crate) fn rounded_rect(rect: Rect, radii: &Radii) -> Path {
    let mut p = Path::default();
    push_rounded_rect(&mut p, rect, radii);
    p
}

pub(crate) fn polygon(points: &[(f32, f32)]) -> Path {
    let mut segs = Vec::with_capacity(points.len() + 1);
    for (i, &(x, y)) in points.iter().enumerate() {
        segs.push(if i == 0 {
            PathSeg::MoveTo(x, y)
        } else {
            PathSeg::LineTo(x, y)
        });
    }
    segs.push(PathSeg::Close);
    Path { segs }
}

pub(crate) fn line(x1: f32, y1: f32, x2: f32, y2: f32) -> Path {
    Path {
        segs: vec![PathSeg::MoveTo(x1, y1), PathSeg::LineTo(x2, y2)],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_rect_has_four_lines() {
        let p = rounded_rect(Rect::new(0.0, 0.0, 10.0, 5.0), &NO_RADII);
        assert_eq!(p.segs.len(), 5);
    }

    #[test]
    fn rounded_rect_has_four_arcs() {
        let p = rounded_rect(
            Rect::new(0.0, 0.0, 10.0, 10.0),
            &uniform_radii(3.0, 10.0, 10.0),
        );
        let arcs = p
            .segs
            .iter()
            .filter(|s| matches!(s, PathSeg::CubicTo(..)))
            .count();
        assert_eq!(arcs, 4);
    }

    fn inside(quad: &[(f32, f32); 4], (px, py): (f32, f32)) -> bool {
        let mut odd = false;
        for i in 0..4 {
            let ((ax, ay), (bx, by)) = (quad[i], quad[(i + 1) % 4]);
            let (dx, dy) = (bx - ax, by - ay);
            let along = ((px - ax) * dx + (py - ay) * dy) / (dx * dx + dy * dy).max(1e-9);
            let t = along.clamp(0.0, 1.0);
            if (ax + t * dx - px).hypot(ay + t * dy - py) < 1e-3 {
                return true;
            }
            if (ay > py) != (by > py) && px < ax + (py - ay) / dy * dx {
                odd = !odd;
            }
        }
        odd
    }

    #[test]
    fn border_sides_hold_the_whole_ring_of_a_rounded_box() {
        let rect = Rect::new(10.0, 20.0, 100.0, 50.0);
        let all = [
            [1.0, 1.0, 1.0, 1.0],
            [1.0, 1.0, 1.0, 4.0],
            [0.0, 2.0, 6.0, 1.0],
            [12.0, 1.0, 3.0, 8.0],
        ];
        for sides in all {
            let widths = Edges::from(sides);
            for radius in [0.0, 2.0, 8.0, 25.0] {
                let radii = uniform_radii(radius, rect.w, rect.h);
                let sides = border_sides(rect, widths, &radii);
                let edges = [
                    rounded_rect(rect, &radii),
                    rounded_rect(rect.inset(widths), &inset_radii(&radii, widths)),
                ];
                for seg in edges.iter().flat_map(|p| p.segs.windows(2)) {
                    let (from, to) = (&seg[0], &seg[1]);
                    let (PathSeg::LineTo(ax, ay), PathSeg::CubicTo(bx, by, cx, cy, dx, dy)) =
                        (from, to)
                    else {
                        continue;
                    };
                    for i in 0..=20u8 {
                        let t = f32::from(i) / 20.0;
                        let u = 1.0 - t;
                        let at = |a: f32, b: f32, c: f32, d: f32| {
                            u * u * u * a
                                + 3.0 * u * u * t * b
                                + 3.0 * u * t * t * c
                                + t * t * t * d
                        };
                        let p = (at(*ax, *bx, *cx, *dx), at(*ay, *by, *cy, *dy));
                        assert!(
                            sides.iter().any(|q| inside(q, p)),
                            "{p:?} of radius {radius} and widths {widths:?}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn border_sides_of_a_square_box_meet_at_the_inner_corners() {
        let sides = border_sides(Rect::new(0.0, 0.0, 10.0, 10.0), Edges::all(1.0), &NO_RADII);
        assert_eq!(sides[0], [(0.0, 0.0), (10.0, 0.0), (9.0, 1.0), (1.0, 1.0)]);
    }

    #[test]
    fn radii_are_clamped_to_half_the_box() {
        assert_eq!(uniform_radii(50.0, 10.0, 20.0)[0], (5.0, 5.0));
    }

    #[test]
    fn corner_radii_scale_together() {
        let r = corner_radii([20.0, 20.0, 0.0, 5.0], 20.0, 100.0);
        assert_eq!(r[0], (10.0, 10.0));
        assert_eq!(r[1], (10.0, 10.0));
        assert_eq!(r[3], (2.5, 2.5));
        assert_eq!(
            corner_radii([4.0, 0.0, 0.0, 0.0], 100.0, 100.0)[0],
            (4.0, 4.0)
        );
    }

    #[test]
    fn inset_radii_never_negative() {
        let inset = Edges::from([10.0, 1.0, 1.0, 1.0]);
        let r = inset_radii(&uniform_radii(4.0, 100.0, 100.0), inset);
        assert_eq!(r[0], (3.0, 0.0));
        assert_eq!(r[2], (3.0, 3.0));
    }
}
