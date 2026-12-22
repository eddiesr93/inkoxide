//! Gradients and shadows of a box: their geometry on the page. The writer
//! draws them (`pdf/effects.rs`).

use std::sync::Arc;

use super::shapes::{push_rounded_rect, rounded_rect, Radii};
use super::{with_alpha, FillRule, Op, Path};
use crate::geom::{sin_cos_degrees, Rect};
use crate::schema::{
    BoxShadow, Color, Corner, Edges, Gradient, GradientStop, LengthPercent, RadialShape,
};

/// How far past its edge a shadow of `blur` reaches, in blurs: three box
/// blurs of a deviation of half the blur end before it.
const REACH: f32 = 1.5;

/// The colours of a gradient, along a line from 0 to 1 or out to a circle
/// of radius 1: the same for boxes of any size, which share it.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct GradientFill {
    pub radial: bool,
    pub stops: Vec<FillStop>,
}

/// A stop of a [`GradientFill`], in units of 1/[`FillStop::ONE`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct FillStop {
    pub offset: u16,
    pub rgb: [u16; 3],
    pub alpha: u16,
}

impl FillStop {
    pub const ONE: u16 = 10_000;

    fn new(offset: f32, c: Color) -> Self {
        let q = |v: f32| (v.clamp(0.0, 1.0) * f32::from(Self::ONE)).round() as u16;
        Self {
            offset: q(offset),
            rgb: [q(c[0]), q(c[1]), q(c[2])],
            alpha: q(c[3]),
        }
    }
}

impl GradientFill {
    /// Whether some colour is translucent.
    pub fn translucent(&self) -> bool {
        self.stops.iter().any(|s| s.alpha < FillStop::ONE)
    }
}

/// A path filled with a gradient.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct GradientOp {
    pub path: Path,
    /// The rectangle the path is in.
    pub rect: Rect,
    pub fill: Arc<GradientFill>,
    /// Puts the gradient's line or circle on the page, from the top left
    /// corner of `rect`.
    pub matrix: [f32; 6],
}

/// The alpha of a blurred shadow over a rectangle, in 1/100 point: the
/// same for every shadow of that size, which share it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ShadowMask {
    /// Width and height of the rectangle it covers.
    pub size: [i32; 2],
    /// The shape blurred: its left, top, width and height there,
    pub shape: [i32; 4],
    /// and its corner radii.
    pub radii: [i32; 4],
    pub blur: i32,
    /// The shadow is outside the shape, not in it (an inset shadow).
    pub outside: bool,
}

impl ShadowMask {
    /// Units in a point.
    pub const UNIT: f32 = 100.0;

    fn new(area: Rect, shape: Rect, radii: &Radii, blur: f32, outside: bool) -> Self {
        let q = |v: f32| (v * Self::UNIT).round() as i32;
        Self {
            size: [q(area.w), q(area.h)],
            shape: [
                q(shape.x - area.x),
                q(shape.y - area.y),
                q(shape.w),
                q(shape.h),
            ],
            radii: radii.map(|(rx, ry)| q(rx.min(ry))),
            blur: q(blur),
            outside,
        }
    }
}

/// A blurred shadow drawn over `rect`; its alpha is in the opacity in
/// effect.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ShadowOp {
    pub mask: ShadowMask,
    pub rect: Rect,
    pub color: Color,
}

/// Where the stops are, as CSS fixes them up: the first at 0 and the last
/// at 1 when they do not say, none before the one it follows, the others
/// spread evenly.
fn offsets(stops: &[GradientStop]) -> Vec<f32> {
    let last = stops.len().saturating_sub(1);
    let mut known: Vec<Option<f32>> = stops.iter().map(|s| s.offset).collect();
    if let Some(first) = known.first_mut() {
        first.get_or_insert(0.0);
    }
    if let Some(end) = known.last_mut() {
        end.get_or_insert(1.0);
    }
    let mut most = 0.0_f32;
    for k in known.iter_mut().flatten() {
        most = most.max(*k);
        *k = most;
    }
    let mut out = vec![0.0; stops.len()];
    let mut from = 0;
    for (i, k) in known.iter().enumerate() {
        let Some(at) = *k else { continue };
        let start = out[from];
        for (n, o) in out[from..i].iter_mut().enumerate().skip(1) {
            *o = start + (at - start) * n as f32 / (i - from) as f32;
        }
        out[i] = at;
        from = i;
    }
    debug_assert!(stops.is_empty() || from == last);
    out
}

/// The stops with their offsets. One with no alpha takes the colour of
/// each neighbour, as when CSS interpolates premultiplied colours: a
/// colour fades to `transparent` without passing through its black.
fn fill_stops(stops: &[GradientStop]) -> Vec<FillStop> {
    let at = offsets(stops);
    let mut out = Vec::with_capacity(stops.len());
    for (i, s) in stops.iter().enumerate() {
        if s.color[3] > 0.0 {
            out.push(FillStop::new(at[i], s.color));
            continue;
        }
        let like = |j: Option<usize>| {
            j.and_then(|j| stops.get(j))
                .map(|n| [n.color[0], n.color[1], n.color[2], 0.0])
        };
        let (before, after) = (like(i.checked_sub(1)), like(Some(i + 1)));
        let first = before.or(after).unwrap_or(s.color);
        out.push(FillStop::new(at[i], first));
        if let Some(c) = after.filter(|&c| c != first) {
            out.push(FillStop::new(at[i], c));
        }
    }
    out
}

/// The line of a linear gradient over a `w × h` box: its direction.
fn direction(angle: Option<f32>, to: Option<Corner>, w: f32, h: f32) -> (f32, f32) {
    let len = (w * w + h * h).sqrt();
    let (x, y) = (h / len, w / len);
    match to {
        Some(Corner::TopLeft) => (-x, -y),
        Some(Corner::TopRight) => (x, -y),
        Some(Corner::BottomRight) => (x, y),
        Some(Corner::BottomLeft) => (-x, y),
        None => {
            let (sin, cos) = sin_cos_degrees(angle.unwrap_or(180.0));
            (sin, -cos)
        }
    }
}

/// Fills `path` with `gradient`, laid out over `rect`.
pub(super) fn gradient(
    ops: &mut Vec<Op>,
    opacity: f32,
    (path, border_box): (Path, Rect),
    rect: Rect,
    gradient: &Gradient,
) {
    let Rect { w, h, .. } = rect;
    if !(w > 0.0 && h > 0.0) {
        return;
    }
    let (x, y) = (rect.x - border_box.x, rect.y - border_box.y);
    let (radial, stops, matrix) = match gradient {
        Gradient::Linear(g) => {
            let (dx, dy) = direction(g.angle, g.to, w, h);
            let len = (w * dx).abs() + (h * dy).abs();
            let (vx, vy) = (dx * len, dy * len);
            let start = (x + (w - vx) / 2.0, y + (h - vy) / 2.0);
            (false, &g.stops, [vx, vy, -vy, vx, start.0, start.1])
        }
        Gradient::Radial(g) => {
            let [cx, cy] = g.at.unwrap_or([LengthPercent::Percent(0.5); 2]);
            let (cx, cy) = (cx.resolve(w), cy.resolve(h));
            let (fx, fy) = (cx.abs().max((w - cx).abs()), cy.abs().max((h - cy).abs()));
            let (rx, ry) = match g.shape.unwrap_or_default() {
                RadialShape::Ellipse => {
                    (fx * std::f32::consts::SQRT_2, fy * std::f32::consts::SQRT_2)
                }
                RadialShape::Circle => {
                    let r = (fx * fx + fy * fy).sqrt();
                    (r, r)
                }
            };
            (true, &g.stops, [rx, 0.0, 0.0, ry, x + cx, y + cy])
        }
    };
    let mut stops = fill_stops(stops);
    let Some(first) = stops.first().copied() else {
        return;
    };
    let mut alpha = 1.0;
    if stops.iter().all(|s| s.alpha == first.alpha) {
        if first.alpha == 0 {
            return;
        }
        alpha = f32::from(first.alpha) / f32::from(FillStop::ONE);
        for s in &mut stops {
            s.alpha = FillStop::ONE;
        }
    }
    let fill = Arc::new(GradientFill { radial, stops });
    with_alpha(ops, opacity, alpha, |ops| {
        ops.push(Op::Gradient(Box::new(GradientOp {
            path,
            rect: border_box,
            fill,
            matrix,
        })));
    });
}

/// Whether nothing shows through `gradient`.
pub(super) fn is_opaque(gradient: &Gradient) -> bool {
    let (Gradient::Linear(crate::schema::LinearGradient { stops, .. })
    | Gradient::Radial(crate::schema::RadialGradient { stops, .. })) = gradient;
    stops.iter().all(|s| s.color[3] >= 1.0)
}

/// Radii of a shape grown by `by` on every side; a square corner stays
/// square.
fn grown_radii(radii: &Radii, by: f32) -> Radii {
    let grow = |r: f32| if r > 0.0 { (r + by).max(0.0) } else { 0.0 };
    radii.map(|(rx, ry)| (grow(rx), grow(ry)))
}

/// Everything outside a rounded rectangle, to be filled or clipped to with
/// [`FillRule::EvenOdd`], as far as `reach`.
fn outside(rect: Rect, radii: &Radii, reach: Rect) -> Path {
    let mut path = rounded_rect(
        rect.union(reach).outset(Edges::all(1.0)),
        &super::shapes::NO_RADII,
    );
    push_rounded_rect(&mut path, rect, radii);
    path
}

/// The top and bottom of what `shadows` cover around a border box.
pub(super) fn shadow_extent(shadows: &[BoxShadow], border_box: Rect) -> (f32, f32) {
    let (top, bottom) = (border_box.y, border_box.y + border_box.h);
    shadows
        .iter()
        .filter(|s| !s.inset)
        .fold((top, bottom), |(t, b), s| {
            let far = s.spread + s.blur * REACH;
            (t.min(top + s.y - far), b.max(bottom + s.y + far))
        })
}

/// The shadows around a border box, under it. They are cut out of the box
/// unless it is `opaque`: then it covers them, with no seam at its edge.
pub(super) fn outer_shadows(
    ops: &mut Vec<Op>,
    opacity: f32,
    shadows: &[BoxShadow],
    border_box: Rect,
    radii: &Radii,
    opaque: bool,
) {
    for s in shadows.iter().rev().filter(|s| !s.inset) {
        let shape = Rect::new(
            border_box.x + s.x,
            border_box.y + s.y,
            border_box.w,
            border_box.h,
        )
        .outset(Edges::all(s.spread));
        if !(shape.w > 0.0 && shape.h > 0.0) || s.color[3] <= 0.0 {
            continue;
        }
        let radii_here = grown_radii(radii, s.spread);
        let area = shape.outset(Edges::all(s.blur * REACH));
        if !opaque {
            ops.push(Op::Save);
            ops.push(Op::ClipPath {
                path: outside(border_box, radii, area),
                rule: FillRule::EvenOdd,
            });
        }
        with_alpha(ops, opacity, s.color[3], |ops| {
            ops.push(if s.blur > 0.0 {
                Op::Shadow(Box::new(ShadowOp {
                    mask: ShadowMask::new(area, shape, &radii_here, s.blur, false),
                    rect: area,
                    color: s.color,
                }))
            } else {
                Op::FillPath {
                    path: rounded_rect(shape, &radii_here),
                    color: s.color,
                    rule: FillRule::NonZero,
                }
            });
        });
        if !opaque {
            ops.push(Op::Restore);
        }
    }
}

/// The inset shadows of a box, over its background: in its padding box.
pub(super) fn inset_shadows(
    ops: &mut Vec<Op>,
    opacity: f32,
    shadows: &[BoxShadow],
    padding_box: Rect,
    radii: &Radii,
) {
    if !(padding_box.w > 0.0 && padding_box.h > 0.0) {
        return;
    }
    for s in shadows.iter().rev().filter(|s| s.inset) {
        if s.color[3] <= 0.0 {
            continue;
        }
        let hole = Rect::new(
            padding_box.x + s.x,
            padding_box.y + s.y,
            padding_box.w,
            padding_box.h,
        )
        .outset(Edges::all(-s.spread));
        let hole_radii = grown_radii(radii, -s.spread);
        ops.push(Op::Save);
        ops.push(Op::ClipPath {
            path: rounded_rect(padding_box, radii),
            rule: FillRule::NonZero,
        });
        with_alpha(ops, opacity, s.color[3], |ops| {
            ops.push(if !(hole.w > 0.0 && hole.h > 0.0) {
                Op::FillRect {
                    rect: padding_box,
                    color: s.color,
                }
            } else if s.blur > 0.0 {
                Op::Shadow(Box::new(ShadowOp {
                    mask: ShadowMask::new(padding_box, hole, &hole_radii, s.blur, true),
                    rect: padding_box,
                    color: s.color,
                }))
            } else {
                Op::FillPath {
                    path: outside(hole, &hole_radii, padding_box),
                    color: s.color,
                    rule: FillRule::EvenOdd,
                }
            });
        });
        ops.push(Op::Restore);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::apply;
    use crate::paint::NO_RADII;

    fn gradient_of(json: &str) -> Gradient {
        serde_json::from_str(json).unwrap()
    }

    /// The op of `json` over a 200 × 100 box at (10, 20).
    fn painted(json: &str) -> Vec<Op> {
        let mut ops = Vec::new();
        let rect = Rect::new(10.0, 20.0, 200.0, 100.0);
        let path = rounded_rect(rect, &NO_RADII);
        gradient(&mut ops, 1.0, (path, rect), rect, &gradient_of(json));
        ops
    }

    fn only(ops: &[Op]) -> &GradientOp {
        match ops {
            [Op::Gradient(g)] => g,
            _ => panic!("{ops:?}"),
        }
    }

    const STOPS: &str = r##""stops":[{"color":"#f00"},{"color":"#00f"}]"##;

    fn near(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
    }

    #[test]
    fn a_line_runs_through_the_middle_from_edge_to_edge() {
        for (angle, from, to) in [
            (90.0, (0.0, 50.0), (200.0, 50.0)),
            (180.0, (100.0, 0.0), (100.0, 100.0)),
            (0.0, (100.0, 100.0), (100.0, 0.0)),
        ] {
            let ops = painted(&format!(r#"{{"linear":{{"angle":{angle},{STOPS}}}}}"#));
            let m = only(&ops).matrix;
            assert!(near(apply(m, (0.0, 0.0)), from), "{angle}");
            assert!(near(apply(m, (1.0, 0.0)), to), "{angle}");
        }
    }

    #[test]
    fn to_a_corner_the_other_two_have_the_middle_colour() {
        let ops = painted(&format!(r#"{{"linear":{{"to":"bottom-right",{STOPS}}}}}"#));
        let back = crate::geom::invert(only(&ops).matrix).unwrap();
        for (corner, t) in [
            ((0.0, 0.0), 0.0),
            ((200.0, 0.0), 0.5),
            ((0.0, 100.0), 0.5),
            ((200.0, 100.0), 1.0),
        ] {
            assert!((apply(back, corner).0 - t).abs() < 1e-4, "{corner:?}");
        }
    }

    #[test]
    fn a_radial_gradient_ends_at_the_farthest_corner() {
        for (shape, at) in [("ellipse", "[\"50%\",\"50%\"]"), ("circle", "[0,0]")] {
            let ops = painted(&format!(
                r#"{{"radial":{{"shape":"{shape}","at":{at},{STOPS}}}}}"#
            ));
            let back = crate::geom::invert(only(&ops).matrix).unwrap();
            let (x, y) = apply(back, (200.0, 100.0));
            assert!(((x * x + y * y).sqrt() - 1.0).abs() < 1e-4, "{shape}");
        }
    }

    #[test]
    fn stops_without_an_offset_spread_evenly() {
        let stops = |json: &str| -> Vec<GradientStop> { serde_json::from_str(json).unwrap() };
        let at = |json: &str| offsets(&stops(json));
        let c = r##""color":"#fff""##;
        assert_eq!(at(&format!("[{{{c}}},{{{c}}},{{{c}}}]")), [0.0, 0.5, 1.0]);
        assert_eq!(
            at(&format!(
                r#"[{{{c}}},{{{c},"offset":0.6}},{{{c}}},{{{c},"offset":0.2}}]"#
            )),
            [0.0, 0.6, 0.6, 0.6]
        );
    }

    #[test]
    fn a_colour_fades_out_without_darkening() {
        let ops = painted(
            r##"{"linear":{"stops":[{"color":"#f00"},{"color":[0,0,0,0]},{"color":"#00f"}]}}"##,
        );
        let red = [FillStop::ONE, 0, 0];
        let blue = [0, 0, FillStop::ONE];
        let half = FillStop::ONE / 2;
        let stops: Vec<_> = only(&ops)
            .fill
            .stops
            .iter()
            .map(|s| (s.offset, s.rgb, s.alpha))
            .collect();
        assert_eq!(
            stops,
            [
                (0, red, FillStop::ONE),
                (half, red, 0),
                (half, blue, 0),
                (FillStop::ONE, blue, FillStop::ONE),
            ]
        );
    }

    #[test]
    fn one_alpha_for_every_stop_is_an_opacity() {
        let ops = painted(r#"{"linear":{"stops":[{"color":[1,0,0,0.5]},{"color":[0,0,1,0.5]}]}}"#);
        assert!(matches!(ops[1], Op::SetOpacity(a) if (a - 0.5).abs() < 1e-6));
        let Op::Gradient(g) = &ops[2] else {
            panic!("{ops:?}")
        };
        assert!(!g.fill.translucent());
    }

    #[test]
    fn boxes_of_the_same_size_share_a_shadow() {
        let shadow: BoxShadow =
            serde_json::from_str(r##"{"y":4,"blur":6,"color":"#000"}"##).unwrap();
        let mask = |x: f32| {
            let mut ops = Vec::new();
            let rect = Rect::new(x, 7.0, 50.0, 20.0);
            outer_shadows(&mut ops, 1.0, &[shadow], rect, &NO_RADII, true);
            match &ops[..] {
                [Op::Shadow(s)] => s.mask,
                _ => panic!("{ops:?}"),
            }
        };
        assert_eq!(mask(0.0), mask(123.4));
    }

    #[test]
    fn a_spread_that_eats_the_box_leaves_no_shadow() {
        let shadow: BoxShadow = serde_json::from_str(r##"{"spread":-30,"color":"#000"}"##).unwrap();
        let mut ops = Vec::new();
        let rect = Rect::new(0.0, 0.0, 50.0, 20.0);
        outer_shadows(&mut ops, 1.0, &[shadow], rect, &NO_RADII, true);
        assert!(ops.is_empty());
    }
}
