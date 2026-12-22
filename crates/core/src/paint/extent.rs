//! Where the operations of a page draw.

use super::{Op, Path, PathSeg, TextOp};
use crate::fonts::{FontKey, FontSet};
use crate::geom::{bounds, mul, Rect};
use crate::icons::ICON;

/// The rectangle each operation of `ops` draws in, or makes clickable, in page
/// coordinates and cut to the rectangles that clip it. It holds all the
/// operation draws, and can be larger.
pub(crate) fn areas(ops: &[Op], fonts: &FontSet<'_>, mut area: impl FnMut(Rect)) {
    let mut ctm: Option<[f32; 6]> = None;
    let mut clip: Option<Rect> = None;
    let mut saved = Vec::new();
    for op in ops {
        let drawn = match op {
            Op::Save => {
                saved.push((ctm, clip));
                continue;
            }
            Op::Restore => {
                (ctm, clip) = saved.pop().unwrap_or_default();
                continue;
            }
            Op::Transform(m) => {
                ctm = Some(ctm.map_or(*m, |c| mul(c, *m)));
                continue;
            }
            Op::ClipRect(rect) => {
                let rect = ctm.map_or(*rect, |m| bounds(m, *rect));
                clip = Some(clip.map_or(rect, |c| c.clipped(rect)));
                continue;
            }
            Op::FillRect { rect, .. } | Op::Link { rect, .. } => Some(*rect),
            Op::FillPath { path, .. } => of_path(path),
            Op::StrokePath { path, width, .. } => of_path(path).map(|r| grown(r, *width)),
            Op::Gradient(g) => Some(g.rect),
            Op::Shadow(s) => Some(s.rect),
            Op::Text(t) => of_text(t, fonts),
            Op::Image { matrix, .. } => Some(bounds(*matrix, Rect::new(0.0, 0.0, 1.0, 1.0))),
            Op::Field(f) => Some(f.rect),
            Op::Icon(i) => Some(Rect::new(i.x, i.y, ICON, ICON)),
            Op::ColorGlyph(g) => Some(grown(Rect::new(g.x, g.y, 0.0, 0.0), 2.0 * g.size)),
            Op::ClipPath { .. }
            | Op::SetOpacity(_)
            | Op::Span { .. }
            | Op::EndSpan
            | Op::InvisibleText(_)
            | Op::Tag(_)
            | Op::FigureArea { .. }
            | Op::EndTag
            | Op::Decoration
            | Op::EndDecoration
            | Op::Band(_) => None,
        };
        if let Some(rect) = drawn {
            let rect = ctm.map_or(rect, |m| bounds(m, rect));
            area(clip.map_or(rect, |c| rect.clipped(c)));
        }
    }
}

/// Whether something of `below` draws where something of `above` does.
pub(crate) fn meet(below: &[Op], above: &[Op], fonts: &FontSet<'_>) -> bool {
    let mut whole: Option<Rect> = None;
    areas(above, fonts, |r| {
        whole = Some(whole.map_or(r, |w| w.union(r)));
    });
    let Some(whole) = whole else {
        return false;
    };
    let mut found = false;
    areas(below, fonts, |r| found |= r.overlaps(whole));
    found
}

fn grown(r: Rect, by: f32) -> Rect {
    Rect::new(r.x - by, r.y - by, r.w + 2.0 * by, r.h + 2.0 * by)
}

fn of_path(path: &Path) -> Option<Rect> {
    let mut whole: Option<Rect> = None;
    let mut point = |x: f32, y: f32| {
        let at = Rect::new(x, y, 0.0, 0.0);
        whole = Some(whole.map_or(at, |w| w.union(at)));
    };
    for seg in &path.segs {
        match *seg {
            PathSeg::MoveTo(x, y) | PathSeg::LineTo(x, y) => point(x, y),
            PathSeg::CubicTo(x1, y1, x2, y2, x, y) => {
                point(x1, y1);
                point(x2, y2);
                point(x, y);
            }
            PathSeg::Close => {}
        }
    }
    whole
}

fn of_text(t: &TextOp, fonts: &FontSet<'_>) -> Option<Rect> {
    let (first, last) = (t.glyphs.first()?, t.glyphs.last()?);
    let (ascent, descent) = line_of(t.font, t.size, fonts);
    let (x0, x1) = (first.x.min(last.x), first.x.max(last.x) + t.size);
    Some(Rect::new(t.x + x0, t.y - ascent, x1 - x0, ascent - descent))
}

fn line_of(font: FontKey, size: f32, fonts: &FontSet<'_>) -> (f32, f32) {
    let font = fonts.get(font);
    let (metrics, scale) = (font.metrics(), font.scale(size));
    (metrics.ascender * scale, metrics.descender * scale)
}
