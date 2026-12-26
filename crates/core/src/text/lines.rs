//! Line breaking (greedy, first fit, or optimal with `optimal.rs`) and
//! line metrics.

use std::cell::Cell;

use super::{
    baseline_shift, optimal, BreakKind, BreakPoint, ExtraGlyph, Line, LineLayout, Para, WIDTH_EPS,
};
use crate::layout::{LineBox, LineBoxes};
use crate::schema::{RunAlign, TextWrap};

/// Shown at the end of a truncated line; three dots in fonts without it.
pub(super) const ELLIPSIS: char = '\u{2026}';
/// Shown at a hyphenation break; a hyphen-minus in fonts without it.
pub(super) const HYPHEN: char = '\u{2010}';
/// Most lines `textWrap: balance` evens out: a longer chunk is broken
/// first fit (as in Firefox; CSS lets browsers set the limit).
const MAX_BALANCED_LINES: usize = 10;
/// Steps of the search for a balanced chunk's width: each halves the
/// interval, so the width is found to within a millionth of the line.
const BALANCE_STEPS: u32 = 20;

/// Fewest break opportunities of a chunk for which first fit looks for the
/// end of each line rather than trying them in turn.
const MANY_BREAKS: usize = 16;
/// Most segments of a paragraph for it to do so: it looks at each for
/// every chunk.
const FEW_SEGMENTS: usize = 8;

/// Breaks `para` into lines in `boxes`: no wider than their box
/// (`f32::INFINITY` wide for max-content), each chunk between forced breaks
/// on its own.
pub(crate) fn break_lines(para: &Para<'_>, boxes: &LineBoxes) -> LineLayout {
    break_chunks(para, boxes, |_| {})
}

/// [`break_lines`], telling `chunk` how each chunk was broken: optimally,
/// or first fit and why.
pub(super) fn break_chunks(
    para: &Para<'_>,
    boxes: &LineBoxes,
    mut chunk: impl FnMut(Result<(), optimal::FirstFit>),
) -> LineLayout {
    let p = para.prepared;
    if p.glyphs.is_empty() {
        return LineLayout::default();
    }
    let mut b = Breaker::new(para, boxes);
    let mut budget = optimal::Budget::new();
    let n = p.glyphs.len();
    let mut start = 0usize;
    let mut first = 0usize;
    let kept;
    let breaks = match para.breaks() {
        Some(b) => {
            kept = b;
            &kept[..]
        }
        None => &p.breaks[..],
    };
    let ends = breaks
        .iter()
        .enumerate()
        .filter(|(_, br)| br.kind == BreakKind::Mandatory)
        .map(|(i, br)| (br.glyph as usize, i))
        .chain(std::iter::once((n, breaks.len())));
    for (end, last) in ends {
        if end <= start {
            continue;
        }
        let inside = &breaks[first..last];
        first = (last + 1).min(breaks.len());
        match optimal::lines(&b, start, end, inside, &mut budget) {
            Ok(lines) => {
                for (s, e, kind) in lines {
                    b.push(s, e, kind);
                }
                chunk(Ok(()));
            }
            Err(why) => {
                match b.balanced(start, end, inside) {
                    Some(cap) => {
                        b.cap = cap;
                        b.greedy(start, end, inside);
                        b.cap = f32::INFINITY;
                    }
                    None => b.greedy(start, end, inside),
                }
                chunk(Err(why));
            }
        }
        start = end;
    }
    b.finish()
}

/// Lines being broken: where the next one goes, and what measures them.
pub(super) struct Breaker<'a, 'p> {
    pub para: &'a Para<'p>,
    boxes: &'a LineBoxes,
    /// `prefix[i]` = advance of glyphs `0..i`.
    pub prefix: Vec<f32>,
    /// Height of the tallest line the paragraph can have: a line looks for
    /// its box over that height, as it is not known before its glyphs.
    tallest: f32,
    lines: Vec<Line>,
    /// Each line's box, when the boxes have bands.
    line_boxes: Vec<LineBox>,
    /// Top of the next line.
    y: f32,
    /// Widest a line may be, below its box's width: a balanced chunk's.
    cap: f32,
    /// The first line's indent, a percentage resolved against the width of
    /// the boxes.
    indent: f32,
    /// The glyphs of the segment [`Self::hyphen_width`] was last asked
    /// about, and the width of its hyphen.
    hyphen: Cell<(u32, u32, f32)>,
}

impl<'a, 'p> Breaker<'a, 'p> {
    fn new(para: &'a Para<'p>, boxes: &'a LineBoxes) -> Self {
        let p = para.prepared;
        let mut prefix = Vec::with_capacity(p.glyphs.len() + 1);
        prefix.push(0.0f32);
        for g in &p.glyphs {
            prefix.push(prefix[prefix.len() - 1] + g.advance);
        }
        let tallest = if boxes.banded() {
            let mut all = empty_line(0, p.glyphs.len());
            metrics(&mut all, para);
            all.height
        } else {
            0.0
        };
        Self {
            para,
            boxes,
            prefix,
            tallest,
            lines: Vec::new(),
            line_boxes: Vec::new(),
            y: 0.0,
            cap: f32::INFINITY,
            indent: para.style.indent_in(boxes.width),
            hyphen: Cell::new((0, 0, 0.0)),
        }
    }

    /// Width of glyphs `start..end` without their trailing spaces and
    /// invisible glyphs.
    pub fn width(&self, start: usize, end: usize) -> f32 {
        self.prefix[self.para.prepared.visible_end(start, end)] - self.prefix[start]
    }

    /// Width of the hyphen a line ending at a break of `kind` before glyph
    /// `at` shows.
    pub fn hyphen_width(&self, at: usize, kind: BreakKind) -> f32 {
        if kind != BreakKind::Hyphen || at == 0 {
            return 0.0;
        }
        let glyph = at as u32 - 1;
        let (start, end, width) = self.hyphen.get();
        if (start..end).contains(&glyph) {
            return width;
        }
        let width = hyphen_for(self.para, at).map_or(0.0, |h| h.advance);
        if let Some(seg) = self.para.prepared.segment_of(glyph as usize) {
            self.hyphen.set((seg.glyphs.start, seg.glyphs.end, width));
        }
        width
    }

    /// The widest hyphen one of `breaks` shows, at most.
    fn widest_hyphen(&self, breaks: &[BreakPoint]) -> f32 {
        let p = self.para.prepared;
        if !breaks.iter().any(|b| b.kind == BreakKind::Hyphen) {
            return 0.0;
        }
        p.segments
            .iter()
            .filter(|s| s.glyphs.start < s.glyphs.end)
            .map(|s| self.hyphen_width(s.glyphs.end as usize, BreakKind::Hyphen))
            .fold(0.0, f32::max)
    }

    /// How many of `breaks`, from the first, first fit takes at `limit`
    /// on a line of glyphs from `start` without looking at each: those up
    /// to which even all the glyphs, spaces at the end too, fit with the
    /// widest hyphen. No glyph has a negative advance.
    fn sure_to_fit(&self, start: usize, breaks: &[BreakPoint], hyphen: f32, limit: f32) -> usize {
        breaks.partition_point(|b| {
            let end = (b.glyph as usize).max(start);
            self.prefix[end] - self.prefix[start] + hyphen <= limit + WIDTH_EPS
        })
    }

    /// Whether glyphs `start..pos`, with the hyphen a break of `kind` before
    /// glyph `pos` shows, fit in `limit`: the test of first fit, which
    /// [`Self::greedy`] and [`Self::first_fit_lines`] share (balancing
    /// relies on them agreeing).
    fn fits(&self, start: usize, pos: usize, kind: BreakKind, limit: f32) -> bool {
        self.width(start, pos) + self.hyphen_width(pos, kind) <= limit + WIDTH_EPS
    }

    /// The box of a line with its top at `y`.
    fn box_at(&self, y: f32) -> LineBox {
        if self.boxes.banded() {
            self.boxes.at(y, self.tallest)
        } else {
            LineBox {
                left: 0.0,
                width: self.boxes.width,
            }
        }
    }

    /// The room for the glyphs of line `index` with its top at `y`: its
    /// box, less the indent on the first line (which a hanging indent
    /// widens).
    pub fn limit_at(&self, index: usize, y: f32) -> f32 {
        self.room(index, y, self.cap)
    }

    /// [`Self::limit_at`] in a box no wider than `cap`.
    fn room(&self, index: usize, y: f32, cap: f32) -> f32 {
        let w = self.box_at(y).width.min(cap);
        if index == 0 {
            w - self.indent
        } else {
            w
        }
    }

    /// The room for the glyphs of the next line.
    pub fn limit(&self) -> f32 {
        self.limit_at(self.lines.len(), self.y)
    }

    /// Where line widths stop depending on the line's top: below every
    /// band. Without bands, at the top.
    pub fn bands_end(&self) -> f32 {
        self.boxes.end()
    }

    /// Whether the boxes have bands: line widths depend on where lines go.
    pub fn banded(&self) -> bool {
        self.boxes.banded()
    }

    /// Lines so far.
    pub fn count(&self) -> usize {
        self.lines.len()
    }

    /// Top of the next line.
    pub fn top(&self) -> f32 {
        self.y
    }

    /// Height of glyphs `start..end` as a line.
    pub fn height(&self, start: usize, end: usize) -> f32 {
        let mut l = empty_line(start, self.para.prepared.visible_end(start, end));
        metrics(&mut l, self.para);
        l.height
    }

    /// Moves the next line down to where the boxes change, when a band is
    /// left below it. Each move goes to a band edge below the last, and
    /// there are finitely many, so moving down ends.
    fn move_down(&mut self) -> bool {
        match self.boxes.next_change(self.y) {
            Some(y) => {
                self.y = y;
                true
            }
            None => false,
        }
    }

    /// Adds the line of glyphs `s..e`, ended by a break of `kind`.
    pub fn push(&mut self, s: usize, e: usize, kind: BreakKind) {
        let p = self.para.prepared;
        let n = p.glyphs.len();
        let hyphen = if kind == BreakKind::Hyphen && e < n {
            hyphen_for(self.para, e)
        } else {
            None
        };
        let ve = p.visible_end(s, e);
        let line_box = self.box_at(self.y);
        let mut line = Line {
            width: self.prefix[ve] - self.prefix[s] + hyphen.as_ref().map_or(0.0, |h| h.advance),
            hyphen,
            forced: kind == BreakKind::Mandatory,
            indent: if s == 0 { self.indent } else { 0.0 },
            top: self.y,
            ..empty_line(s, ve)
        };
        metrics(&mut line, self.para);
        if self.boxes.banded() {
            let room = self.boxes.at(self.y, line.height);
            debug_assert!(
                line_box.left >= room.left - 1e-3
                    && line_box.left + line_box.width <= room.left + room.width + 1e-3,
                "a line box meets a float: {line_box:?} at {} in {room:?}",
                self.y
            );
            self.line_boxes.push(line_box);
        }
        self.y += line.height;
        self.lines.push(line);
    }

    /// The width that balances glyphs `start..end` (`textWrap: balance`):
    /// the narrowest at which first fit breaks them into as many lines as
    /// in their box, so the lines are as even as first fit makes them.
    /// `None` when there is nothing to balance: one line, more than
    /// [`MAX_BALANCED_LINES`], bands (floats) beside them, or a word wider
    /// than its line.
    fn balanced(&self, start: usize, end: usize, inside: &[BreakPoint]) -> Option<f32> {
        let style = self.para.style;
        if style.text_wrap != TextWrap::Balance || !style.wrap() || self.banded() {
            return None;
        }
        let full = self.boxes.width;
        if !full.is_finite() {
            return None;
        }
        let lines = self.first_fit_lines(start, end, inside, full)?;
        if !(2..=MAX_BALANCED_LINES).contains(&lines) {
            return None;
        }
        let (mut narrow, mut wide) = (0.0f32, full);
        for _ in 0..BALANCE_STEPS {
            let mid = f32::midpoint(narrow, wide);
            if self.first_fit_lines(start, end, inside, mid) == Some(lines) {
                wide = mid;
            } else {
                narrow = mid;
            }
        }
        Some(wide)
    }

    /// How many lines first fit breaks glyphs `start..end` into, in a box
    /// no wider than `cap`, without bands; `None` past
    /// [`MAX_BALANCED_LINES`], or when a word does not fit.
    fn first_fit_lines(
        &self,
        start: usize,
        end: usize,
        inside: &[BreakPoint],
        cap: f32,
    ) -> Option<usize> {
        let mut start = start;
        let mut lines = 0usize;
        let mut last_fit: Option<usize> = None;
        let mut bi = 0usize;
        loop {
            let (pos, kind) = match inside.get(bi) {
                Some(b) => (b.glyph as usize, b.kind),
                None => (end, BreakKind::Mandatory),
            };
            if pos <= start {
                bi += 1;
                continue;
            }
            let limit = self.room(self.lines.len() + lines, self.y, cap);
            if self.fits(start, pos, kind, limit) {
                if kind == BreakKind::Mandatory {
                    return Some(lines + 1);
                }
                last_fit = Some(pos);
                bi += 1;
                continue;
            }
            start = last_fit.take()?;
            lines += 1;
            if lines >= MAX_BALANCED_LINES {
                return None;
            }
        }
    }

    /// Breaks glyphs `start..end`, a chunk ended by a forced break or the
    /// end of the paragraph, first fit: each line takes as much as fits,
    /// at the opportunities `inside` the chunk.
    pub fn greedy(&mut self, start: usize, end: usize, inside: &[BreakPoint]) {
        let p = self.para.prepared;
        let mut start = start;
        let mut last_fit: Option<(usize, BreakKind)> = None;
        let mut bi = 0usize;
        let skip = (inside.len() >= MANY_BREAKS
            && p.segments.len() <= FEW_SEGMENTS
            && p.glyphs[start..end].iter().all(|g| g.advance >= 0.0))
        .then(|| self.widest_hyphen(inside));
        loop {
            if let (Some(hyphen), None) = (skip, last_fit) {
                let sure = self.sure_to_fit(start, &inside[bi..], hyphen, self.limit());
                bi += sure.saturating_sub(1);
            }
            let (pos, kind) = match inside.get(bi) {
                Some(b) => (b.glyph as usize, b.kind),
                None => (end, BreakKind::Mandatory),
            };
            if pos <= start {
                bi += 1;
                continue;
            }
            let limit = self.limit();
            if self.fits(start, pos, kind, limit) {
                if kind == BreakKind::Mandatory {
                    self.push(start, pos, kind);
                    return;
                }
                last_fit = Some((pos, kind));
                bi += 1;
                continue;
            }
            match last_fit.take() {
                Some((lp, lk)) => {
                    self.push(start, lp, lk);
                    start = lp;
                }
                None if self.move_down() => {}
                None if !self.para.style.wrap() => {
                    self.push(start, pos, kind);
                    if kind == BreakKind::Mandatory {
                        return;
                    }
                    start = pos;
                    bi += 1;
                }
                None => {
                    let mut e = start + 1;
                    while e < pos
                        && (p.glyphs[e].cluster == p.glyphs[e - 1].cluster
                            || self.width(start, e + 1) <= limit + WIDTH_EPS)
                    {
                        e += 1;
                    }
                    while e < pos && p.glyphs[e].cluster == p.glyphs[e - 1].cluster {
                        e += 1;
                    }
                    if e >= pos {
                        self.push(start, pos, kind);
                        if kind == BreakKind::Mandatory {
                            return;
                        }
                        start = pos;
                        bi += 1;
                    } else {
                        self.push(start, e, BreakKind::Allowed);
                        start = e;
                    }
                }
            }
        }
    }

    /// The lines, cut to `maxLines` with an ellipsis, and their extent.
    fn finish(self) -> LineLayout {
        let Breaker {
            para,
            boxes,
            prefix,
            mut lines,
            mut line_boxes,
            ..
        } = self;
        let style = para.style;
        if let Some(max) = style.max_lines {
            let max = max as usize;
            let truncated = lines.len() > max;
            lines.truncate(max);
            line_boxes.truncate(max);
            if style.ellipsis {
                let width = line_boxes.last().map_or(boxes.width, |b| b.width);
                if let Some(last) = lines.last_mut() {
                    let limit = width - last.indent;
                    if truncated || last.width > limit + WIDTH_EPS {
                        apply_ellipsis(last, para, limit, &prefix);
                    }
                }
            }
        }
        let mut max_w = 0.0f32;
        for (i, l) in lines.iter().enumerate() {
            let w = l.width + l.indent;
            max_w = max_w.max(line_boxes.get(i).map_or(w, |b| b.left + w));
        }
        LineLayout {
            height: lines.last().map_or(0.0, |l| l.top + l.height),
            lines,
            width: max_w,
            boxes: line_boxes,
        }
    }
}

/// A line of glyphs `start..end` with nothing measured yet.
fn empty_line(start: usize, end: usize) -> Line {
    Line {
        start: start as u32,
        end: end as u32,
        width: 0.0,
        hyphen: None,
        ellipsis: None,
        forced: false,
        indent: 0.0,
        top: 0.0,
        ascent: 0.0,
        height: 0.0,
    }
}

/// Widest unbreakable piece of a paragraph, first-line indent included. A
/// piece that ends at a hyphenation point includes the hyphen shown there.
pub(crate) fn min_content(para: &Para<'_>) -> f32 {
    let Para {
        prepared: p, style, ..
    } = *para;
    let mut min_content = 0.0f32;
    let mut start = 0usize;
    let kept = para.breaks();
    let ends = kept
        .as_deref()
        .unwrap_or(&p.breaks)
        .iter()
        .map(|b| (b.glyph as usize, b.kind))
        .chain(std::iter::once((p.glyphs.len(), BreakKind::Mandatory)));
    for (end, kind) in ends {
        let e = p.visible_end(start, end);
        let mut w: f32 = p.glyphs[start..e].iter().map(|g| g.advance).sum();
        if kind == BreakKind::Hyphen && e > start {
            w += hyphen_for(para, end).map_or(0.0, |h| h.advance);
        }
        min_content = min_content.max(w);
        start = end;
    }
    min_content + style.indent.max(0.0)
}

/// The hyphen shown when breaking before glyph `at`, in the font of the
/// glyph before it.
fn hyphen_for(para: &Para<'_>, at: usize) -> Option<ExtraGlyph> {
    let seg = para.prepared.segment_of(at.checked_sub(1)?)?;
    let font = para.fonts.get(seg.font);
    let size = para.runs[seg.run as usize].size;
    let gid = font.glyph(HYPHEN).or_else(|| font.glyph('-'))?;
    Some(ExtraGlyph {
        font: seg.font,
        run: seg.run,
        glyph: gid,
        count: 1,
        advance: font.advance(gid) * font.scale(size),
    })
}

fn apply_ellipsis(line: &mut Line, para: &Para<'_>, max_width: f32, prefix: &[f32]) {
    let Para {
        prepared: p,
        runs,
        fonts,
        ..
    } = *para;
    let s = line.start as usize;
    let last = (line.end as usize).max(s + 1) - 1;
    let Some(seg) = p.segment_of(last) else {
        return;
    };
    let font = fonts.get(seg.font);
    let size = runs[seg.run as usize].size;
    let (gid, count) = match font.glyph(ELLIPSIS) {
        Some(g) => (g, 1),
        None => match font.glyph('.') {
            Some(g) => (g, 3),
            None => return,
        },
    };
    let ell_w = font.advance(gid) * font.scale(size) * f32::from(count);
    let mut e = line.end as usize;
    while e > s
        && (prefix[e] - prefix[s] + ell_w > max_width + WIDTH_EPS || p.glyphs[e - 1].is_space())
    {
        e -= 1;
        while e > s && p.glyphs[e].cluster == p.glyphs[e - 1].cluster {
            e -= 1;
        }
    }
    line.end = e as u32;
    line.hyphen = None;
    line.width = prefix[e] - prefix[s] + ell_w;
    line.ellipsis = Some(ExtraGlyph {
        font: seg.font,
        run: seg.run,
        glyph: gid,
        count,
        advance: ell_w / f32::from(count),
    });
}

/// Line box height and baseline from the fonts, sizes and baseline shifts
/// on the line (CSS inline formatting with half-leading).
fn metrics(line: &mut Line, para: &Para<'_>) {
    let Para {
        prepared: p,
        runs,
        style,
        fonts,
    } = *para;
    let (mut above, mut below) = (0.0f32, 0.0f32);
    let mut ends: Vec<(f32, bool)> = Vec::new();
    let mut add = |seg: &super::Segment| {
        let run = &runs[seg.run as usize];
        if let Some(o) = seg.object {
            let object = &p.objects[o as usize];
            match object.extent(run, fonts) {
                Some((a, b)) => {
                    above = above.max(a);
                    below = below.max(b);
                }
                None => ends.push((object.height, object.align == RunAlign::Top)),
            }
        }
        let font = fonts.get(seg.font);
        let m = font.metrics();
        let scale = font.scale(run.size);
        let asc = m.ascender * scale;
        let desc = -m.descender * scale;
        let (a, b) = if let Some(lh) = style.line_height {
            let half_leading = (lh * run.size - (asc + desc)) / 2.0;
            (asc + half_leading, desc + half_leading)
        } else {
            let gap = m.line_gap * scale / 2.0;
            (asc + gap, desc + gap)
        };
        let shift = baseline_shift(run, fonts);
        above = above.max(a + shift);
        below = below.max(b - shift);
    };
    let s = line.start as usize;
    let e = (line.end as usize).max(s);
    let mut any = false;
    for seg in p.segments_in(s, e) {
        if seg.glyphs.end as usize > s {
            add(seg);
            any = true;
        }
    }
    if !any {
        if let Some(seg) = p.segment_of(s).or(p.segments.first()) {
            add(seg);
        }
    }
    for (h, top) in ends {
        if above + below < h {
            if top {
                below = h - above;
            } else {
                above = h - below;
            }
        }
    }
    line.ascent = above;
    line.height = above + below;
}
