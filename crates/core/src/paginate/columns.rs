//! Boxes with columns: their children paginated into frames that are the
//! columns of a page, then those of the next.

use std::collections::BTreeMap;

use super::{Extra, Footnotes, Frames, Kept, LineSource, Paginator, Run, PAGED_EPS};
use crate::layout::{NodeIdx, Tree};

/// Where a column of a box is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Column {
    /// Which one it is on its page, from 0.
    pub index: u32,
    /// Paged top, in the space of the box.
    pub y: f32,
    pub h: f32,
}

/// The columns a box with columns is cut into.
#[derive(Debug, Clone)]
pub(crate) struct PlacedColumns {
    /// The columns as the frames of its children's paged space.
    pub frames: Frames,
    /// Where each frame is.
    pub shown: Vec<Column>,
    /// From one column to the next.
    pub step: f32,
}

impl PlacedColumns {
    /// Where paged `y` of a child is in the paged space of the box, and
    /// how far right.
    pub fn locate(&self, y: f32) -> (f32, f32) {
        let last = self.shown.len().saturating_sub(1) as u32;
        let f = self.frames.page_of(y).min(last);
        match self.shown.get(f as usize) {
            Some(c) => (y - self.frames.top(f) + c.y, c.index as f32 * self.step),
            None => (y, 0.0),
        }
    }
}

/// The pages the columns of a box are on, a few to a page.
#[derive(Clone)]
pub(super) struct Pages {
    /// The page of the first column.
    first: u32,
    /// How many are on each page.
    columns: u32,
    /// The paged top of the first ones.
    y: f32,
    /// Room kept around the box at the top of the pages after the first, and
    /// at the bottom of all.
    above: f32,
    below: f32,
    frames: Frames,
    /// How far down content beside the box, or above it, fills each page
    /// ([`Run::used`]).
    used: BTreeMap<u32, f32>,
    /// The footnotes called in the box, with the flow y each is called at,
    /// from top to bottom.
    notes: Vec<(f32, usize)>,
}

impl Pages {
    /// The page of column `f`.
    pub fn page(&self, f: u32) -> u32 {
        self.first.saturating_add(f / self.columns)
    }

    /// The page column `f` is the first of.
    pub fn starting(&self, f: u32) -> Option<u32> {
        f.is_multiple_of(self.columns).then(|| self.page(f))
    }

    /// The columns of page `p`.
    fn columns(&self, p: u32) -> std::ops::Range<u32> {
        let k = p.saturating_sub(self.first);
        let start = k.saturating_mul(self.columns);
        start..start.saturating_add(self.columns)
    }

    /// The paged top of the columns of page `p`.
    pub fn top(&self, p: u32) -> f32 {
        if p == self.first {
            self.y
        } else {
            self.frames.top(p) + self.above
        }
    }

    /// Paged y where the content of page `p` ends, whatever its footnotes.
    pub fn limit(&self, p: u32) -> f32 {
        self.end(p) - self.below
    }

    /// The paged bottom of page `p`.
    pub fn end(&self, p: u32) -> f32 {
        self.frames.top(p.saturating_add(1))
    }

    /// The lowest paged y that is filled on page `p`, and kept below it, with the columns,
    /// `frames`, filled down to `used`.
    pub fn lowest(&self, p: u32, frames: &Frames, used: &BTreeMap<u32, f32>) -> f32 {
        let columns = self.columns(p);
        let mut low = self.used.get(&p).copied().unwrap_or(f32::NEG_INFINITY);
        for (f, y) in used.range(columns) {
            low = low.max(y - frames.top(*f) + self.top(p) + self.below);
        }
        low
    }
}

/// What the children of a box with columns came to in some frames.
struct Outcome {
    /// How far down each frame is filled, from its top.
    filled: Vec<f32>,
    /// The footnotes called in each frame.
    called: Vec<(u32, usize)>,
}

impl Outcome {
    /// The last frame with content.
    fn last(&self) -> u32 {
        self.filled.len().saturating_sub(1) as u32
    }

    /// How far the fullest of the frames is filled.
    fn tallest(&self) -> f32 {
        self.filled.iter().copied().fold(0.0, f32::max)
    }
}

/// Columns are made no lower once they are within this of too low, points.
const BALANCE_EPS: f32 = 0.25;

/// How much higher than their share of the content columns are tried first,
/// then twice that, and so on: about a line.
const FIRST_STEP: f32 = 8.0;

/// How high the columns of box `i` are when it is on one page `page_h`
/// high (or on none, higher than that): as low as its children fit in them.
/// Also whether they break to more columns than there are.
pub(crate) fn balance(
    tree: &Tree<'_>,
    i: NodeIdx,
    page_h: f32,
    lines: &mut dyn LineSource,
) -> (f32, bool) {
    let notes = Footnotes::default();
    let mut p = Paginator::new(tree, page_h, lines, &notes, Kept::default());
    let Some(c) = tree.columns.get(&i) else {
        return (0.0, false);
    };
    let n = c.count as usize;
    let after = page_h.max(c.content);
    let first = p.fill(i, columns_of(&[], n, c.content, after), None);
    if first.filled.len() > n {
        return (first.tallest(), true);
    }
    (
        p.lowest(i, (&[], n), (c.content, after), &first, None),
        false,
    )
}

/// Frames as high as `before`, `n` more `last` high, and `after` high from
/// there on.
fn columns_of(before: &[f32], n: usize, last: f32, after: f32) -> Frames {
    let mut heights = before.to_vec();
    heights.resize(before.len() + n, last);
    Frames::of(&heights, after)
}

impl Paginator<'_, '_, '_, '_> {
    /// Paginates the children of box with columns `i` into `frames`.
    /// `pages`: where they are on the pages, when their footnotes are placed.
    fn fill(&mut self, i: NodeIdx, frames: Frames, pages: Option<&Pages>) -> Outcome {
        let cy = self.tree.nodes[i as usize].geo.content_box().y;
        let limit = self.run.limit.min(frames.h);
        let inner = Run {
            shift: -cy,
            nested: true,
            pages: pages.cloned(),
            ..Run::new(frames, limit)
        };
        let outer = std::mem::replace(&mut self.run, inner);
        self.foresee(0, cy);
        self.place_children(i, -cy);
        let inner = std::mem::replace(&mut self.run, outer);
        let last = inner.used.keys().next_back().map_or(0, |f| f + 1);
        let filled = (0..last)
            .map(|f| inner.used.get(&f).map_or(0.0, |y| y - inner.frames.top(f)))
            .collect();
        Outcome {
            filled,
            called: inner.called,
        }
    }

    /// The lowest the last `n` columns of box `i` can be, after columns
    /// `before` high: about as high as their share of the content, up to
    /// `high`, which is enough, with columns `after` high from there on. `o`:
    /// what came of columns `high` high.
    fn lowest(
        &mut self,
        i: NodeIdx,
        (before, n): (&[f32], usize),
        (mut high, after): (f32, f32),
        o: &Outcome,
        pages: Option<&Pages>,
    ) -> f32 {
        let from = before.len();
        let mut low = o.filled.iter().skip(from).sum::<f32>() / n as f32;
        let mut step = Some(FIRST_STEP);
        while high - low > BALANCE_EPS {
            let mid = match &mut step {
                Some(by) => {
                    *by *= 2.0;
                    low + *by / 2.0
                }
                None => f32::midpoint(low, high),
            };
            if mid >= high {
                step = None;
                continue;
            }
            let frames = columns_of(before, n, mid, after);
            let start = self.feet.mark();
            let fits = self.fill(i, frames, pages).filled.len() <= from + n;
            let fits = fits && self.conflict.take().is_none();
            self.feet.rewind(&start);
            if fits {
                (high, step) = (mid, None);
            } else {
                low = mid;
            }
        }
        high
    }

    /// Keeps room for the footnotes that the content from flow `y` on calls
    /// on the page column `f` is the first of: as many as are called in the
    /// content that fits in its columns above them.
    pub(super) fn foresee(&mut self, f: u32, y: f32) {
        let Some(pages) = &self.run.pages else {
            return;
        };
        let Some(p) = pages.starting(f) else {
            return;
        };
        if pages.notes.is_empty() || self.feet.foreseen(p) {
            return;
        }
        let room = pages.limit(p) - pages.top(p);
        let mut called = Extra::default();
        let from = pages.notes.partition_point(|(at, _)| *at <= y);
        for &(at, note) in &pages.notes[from..] {
            let with = called.plus(self.feet.notes.one(note));
            let high = room - self.feet.foot_with(p, with);
            if at - y > high * pages.columns as f32 {
                break;
            }
            called = with;
        }
        self.feet.foresee(p, called);
    }

    /// Records where the columns of box `i` are: `n` to a page, the first
    /// of those of page `k` at `at(k)`, a paged top and a height.
    fn show_columns(&mut self, i: NodeIdx, frames: Frames, last: u32, at: &[(f32, f32)]) {
        let Some(c) = self.tree.columns.get(&i) else {
            return;
        };
        let shown = (0..=last)
            .map(|f| {
                let (page, index) = ((f / c.count) as usize, f % c.count);
                let (y, h) = at.get(page).copied().unwrap_or_else(|| {
                    let (y, h) = at.last().copied().unwrap_or_default();
                    (y + h * (page + 1 - at.len()) as f32, h)
                });
                Column { index, y, h }
            })
            .collect();
        let placed = PlacedColumns {
            frames,
            shown,
            step: c.x(1),
        };
        self.out.columns.insert(i, placed);
    }

    /// Places the children of box with columns `i`, which moves whole.
    pub(super) fn whole_columns(&mut self, i: NodeIdx) {
        let Some(c) = self.tree.columns.get(&i).copied() else {
            return;
        };
        let h = c.height.unwrap_or(c.content);
        let y = self.tree.nodes[i as usize].geo.content_box().y + self.run.shift;
        let after = self.run.limit.max(c.content);
        let frames = columns_of(&[], c.count as usize, h, after);
        let o = self.fill(i, frames.clone(), None);
        self.show_columns(i, frames, o.last(), &[(y, h)]);
        let page = self.run.frames.page_of(y);
        for (_, note) in o.called {
            self.call(page, note, y + h);
        }
    }

    /// Places the children of box with columns `i`, on more than one page.
    /// The columns go down to the end of each page, or to its footnotes, and
    /// on the last only as far as they need.
    pub(super) fn place_columns(&mut self, i: NodeIdx) {
        let Some(c) = self.tree.columns.get(&i).copied() else {
            return;
        };
        let n = c.count as usize;
        let cb = self.tree.nodes[i as usize].geo.content_box();
        let y = cb.y + self.run.shift;
        let first = self.run.frames.page_of(y);
        let mut notes = Vec::new();
        self.feet
            .each_call(self.tree, i, |c| notes.push((c.bottom, c.note)));
        notes.sort_by(|a, b| a.0.total_cmp(&b.0));
        let pages = Pages {
            first,
            columns: c.count,
            y,
            above: self.reserved(u32::MAX),
            below: self.kept_below(),
            frames: self.run.frames.clone(),
            used: self.run.used.clone(),
            notes,
        };
        let high = |p: u32| (pages.limit(p) - pages.top(p)).max(0.0);
        let alike = high(first + 1).max(PAGED_EPS);
        let mut before = vec![high(first); n];

        let start = self.feet.mark();
        let mut o = self.fill(i, Frames::of(&before, alike), Some(&pages));
        let on_last = o.last() as usize / n;
        let enough = if on_last == 0 { before[0] } else { alike };
        before.resize(on_last * n, alike);
        let mut h = enough;
        let mut frames = columns_of(&before, n, h, alike);
        if self.conflict.is_none() {
            self.feet.rewind(&start);
            h = self.lowest(i, (&before, n), (enough, alike), &o, Some(&pages));
            frames = columns_of(&before, n, h, alike);
            o = self.fill(i, frames.clone(), Some(&pages));
        }

        let at: Vec<(f32, f32)> = (0..=on_last)
            .map(|k| {
                let p = first + k as u32;
                let foot = self.feet.foot(p);
                let room = (high(p) - foot).max(0.0);
                (pages.top(p), if k == on_last { h.min(room) } else { room })
            })
            .collect();
        self.show_columns(i, frames, o.last(), &at);
        for (k, (y, h)) in at.iter().enumerate() {
            self.fills(first + k as u32, y + h);
        }
        let (y, h) = at[on_last];
        self.run.shift = self.run.shift.max(y + h - (cb.y + cb.h));
    }
}
