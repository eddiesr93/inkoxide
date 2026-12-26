//! Pagination: slices a flow laid out in one unbounded column into pages.
//!
//! Pagination itself never lays content out again: it walks the flow in
//! document order and accumulates a vertical **shift** whenever content
//! has to move to the next page. Every node records the shift at its top
//! and at its bottom (they differ only for nodes split across pages);
//! split paragraphs record a shift per line. A node's position in *paged
//! space* is its layout position plus its shift; page `k` shows paged
//! space `[k·H, (k+1)·H)`. The pipeline may lay out and paginate a flow
//! again when the page numbers its text shows change its layout
//! (`pipeline::number_flows`).
//!
//! Rules:
//! - `break.before/after: page` and `pageBreak` nodes force a new page
//!   when in-flow content follows them, at any depth, and content placed
//!   before them is on their page (never an empty page). A break before a
//!   box's first child moves the box with it. Zero-height nodes after the
//!   last content (a trailing `pageBreak`) add no page.
//! - A node whose first unbreakable piece (its *head*) does not fit in the
//!   rest of the page moves whole to the next page, so a box never leaves
//!   just its top border/padding behind. `minPresenceAhead` raises the head,
//!   measured from the node's top; a box's head includes its first child's.
//!   A table's head is its header rows and first row group, or only the
//!   first lines of a first row that splits.
//! - `inside: avoid` nodes and row, grid, wrapping or reversed boxes move
//!   whole when they fit on a page. Taller than a page, they split like
//!   other content: a row or grid box band by band (children whose extents
//!   overlap), each child paginating from the band top like a table cell.
//!   A forced break inside an `inside: avoid` box wins (as in CSS); the
//!   part before it moves whole.
//! - What a negative margin or offset pulls above the flow's start is on
//!   the first page, over its top margin; on later pages, content starts
//!   at the page's top at the highest.
//! - Atomic nodes (images, spacers, form fields, empty boxes, and
//!   absolutely positioned, rotated, transformed, floated or fixed nodes) move whole;
//!   taller than a page, they are sliced (with a warning). A form field's
//!   widget is on the page it starts on only.
//! - A float needs room for its group (the floats beside it and the lines
//!   and boxes beside them), which moves to the next page with it; the
//!   lines of a paragraph beside a float count as its orphans. Lines
//!   carried to a later page otherwise keep their place beside the float.
//! - Column boxes split between children; text splits between lines.
//! - Tables split between row groups (rows tied by row spans). A group
//!   that does not fit moves to the next page, below room kept for the
//!   repeated header rows (and those of the tables around a nested
//!   table); header rows that would leave no room on a page are not
//!   repeated. A single row taller than a page splits inside
//!   its cells: each cell's content paginates like a column from the row
//!   top, and the row ends below the longest cell.
//! - A box with `boxDecorationBreak: clone` keeps room for its padding and
//!   borders at the end of each page and at the top of the next.
//! - The children of a box with columns are paginated on their own, into
//!   [`Frames`] that are its columns: those of a page, then those of the
//!   next. The last page's (and those of a box that fits on its page) are
//!   as low as they can be: found by trying heights.
//! - Footnotes are at the bottom of the page of the line that calls them,
//!   and take their room from it: a line goes on a page with its notes, or
//!   on the next. Only when a page of its own is too small for both do the
//!   notes go on alone. Notes called after content beside them was placed
//!   lower may end up under it: the flow is then paginated again, with
//!   that room kept from the start.

use std::collections::{BTreeMap, BTreeSet};
use std::ops::Range;

use crate::geom::Rect;
use crate::layout::{LNode, LineBoxes, NodeIdx, Tree};
use crate::schema::{Display, InsideMode, Node, NodeKind, Overflow, Position};
use crate::text::{LineLayout, TextCache, TextShaper};

mod columns;
mod frames;
mod notes;

use columns::Pages;
pub(crate) use columns::{balance, PlacedColumns};
pub(crate) use frames::{Frames, PageWindow};
pub(crate) use notes::{Call, Footnotes};
use notes::{Extra, Feet, Kept};

/// Float tolerance in paged space, points. Paged coordinates are `f32`,
/// as layout's are: one step is 0.0625 pt below 2²⁰ pt (some 1,200 A4
/// pages in one flow), where 0.1 pt is still invisible. Past that the
/// step doubles with each power of two (8 pt past 2²⁶ pt), so a longer
/// flow places its content less precisely than this tolerance; several
/// `pages` entries, each a flow of its own, keep it.
pub(crate) const PAGED_EPS: f32 = 0.1;

/// Result of paginating one flow.
#[derive(Debug, Clone)]
pub(crate) struct Placement {
    /// Page content height.
    pub page_h: f32,
    /// The pages, with the room their footnotes take.
    pub frames: Frames,
    pub pages: u32,
    pub shift_top: Vec<f32>,
    pub shift_bottom: Vec<f32>,
    /// Per-line shifts of split paragraphs (empty: use `shift_top`).
    pub line_shifts: Vec<Vec<f32>>,
    /// First and last page each node or any descendant touches; inside a
    /// box with columns, the first and last of its columns.
    pub page_range: Vec<(u32, u32)>,
    /// Nodes with `break.fixed` (outermost only): painted on every page, at
    /// their place on their first page, in paint order. Overlays are not in
    /// the flow tree.
    pub fixed: Vec<NodeIdx>,
    /// The ancestors of [`Placement::fixed`] nodes: painted on every page
    /// to paint those.
    pub holds_fixed: Vec<bool>,
    /// The nodes with many children whose children paint in the document's
    /// order, hold no fixed nodes and go from page to page in order: those
    /// on a page are next to each other ([`Placement::children_on`]).
    pub in_order: BTreeSet<NodeIdx>,
    /// Tables nested in a row split across pages, or in a box that repeats
    /// its padding: the room above their repeated header rows on a
    /// continuation page (the header rows of the tables around them, and
    /// that padding).
    pub header_above: BTreeMap<NodeIdx, f32>,
    /// The boxes split across pages whose parts each have their own
    /// padding and borders (`boxDecorationBreak: clone`).
    pub cloned: BTreeSet<NodeIdx>,
    /// Where the columns of each box with columns are.
    pub columns: BTreeMap<NodeIdx, PlacedColumns>,
    /// The footnotes of each page, in the order they are called.
    pub footnotes: BTreeMap<u32, Vec<usize>>,
}

impl Placement {
    /// Paged top and height of node `i`.
    pub fn paged_rect(&self, tree: &Tree<'_>, i: NodeIdx) -> (f32, f32) {
        let g = &tree.nodes[i as usize].geo;
        let st = self.shift_top[i as usize];
        let sb = self.shift_bottom[i as usize];
        (g.y + st, g.h + sb - st)
    }

    pub fn on_page(&self, i: NodeIdx, page: u32) -> bool {
        let (a, b) = self.page_range[i as usize];
        a <= page && page <= b
    }

    /// The children of node `i` that page `page` may show: all of them, or
    /// where they are in order, those on it.
    pub fn children_on(&self, tree: &Tree<'_>, i: NodeIdx, page: u32) -> Range<NodeIdx> {
        let all = tree.nodes[i as usize].children.clone();
        if !self.in_order.contains(&i) {
            return all;
        }
        let ranges = &self.page_range[all.start as usize..all.end as usize];
        let first = ranges.partition_point(|r| r.1 < page) as NodeIdx;
        let end = ranges.partition_point(|r| r.0 <= page) as NodeIdx;
        all.start + first..all.start + end.max(first)
    }

    /// Whether node `i` holds a fixed node.
    pub fn holds_fixed(&self, i: NodeIdx) -> bool {
        self.holds_fixed[i as usize]
    }

    /// First page node `i` or any descendant touches.
    pub fn first_page(&self, i: NodeIdx) -> u32 {
        self.page_range[i as usize].0
    }

    /// Shift of node `i` into paged space (at its top).
    pub fn shift(&self, i: NodeIdx) -> f32 {
        self.shift_top[i as usize]
    }

    /// Growth of node `i` from being split across pages.
    pub fn growth(&self, i: NodeIdx) -> f32 {
        self.shift_bottom[i as usize] - self.shift_top[i as usize]
    }

    /// Whether node `i` is split across pages.
    pub fn is_split(&self, i: NodeIdx) -> bool {
        self.shift_bottom[i as usize] > self.shift_top[i as usize]
    }

    /// Per-line shifts of node `i`, a split paragraph (empty: use
    /// [`Placement::shift`]).
    pub fn line_shifts(&self, i: NodeIdx) -> &[f32] {
        &self.line_shifts[i as usize]
    }

    /// Shift of line `line` of text node `i` into paged space.
    pub fn line_shift(&self, i: NodeIdx, line: usize) -> f32 {
        self.line_shifts(i)
            .get(line)
            .copied()
            .unwrap_or(self.shift(i))
    }

    /// The page that has paged `y` of node `i` (in the columns it is in),
    /// where that is on it, from its top, and how far right the column is.
    pub fn locate_paged(&self, tree: &Tree<'_>, i: NodeIdx, y: f32) -> (u32, f32, f32) {
        let (mut y, mut dx) = (y, 0.0);
        let mut a = i;
        while a != 0 && !self.columns.is_empty() {
            a = tree.nodes[a as usize].parent;
            if let Some(c) = self.columns.get(&a) {
                let (to, right) = c.locate(y);
                (y, dx) = (to, dx + right);
            }
        }
        let page = self.frames.page_of(y).min(self.pages.saturating_sub(1));
        (page, y - self.frames.top(page), dx)
    }

    /// The first page of node `i`, and where flow y `y` of the node lands
    /// on it, from the page's top; and how far right its column is.
    pub fn locate(&self, tree: &Tree<'_>, i: NodeIdx, y: f32) -> (u32, f32, f32) {
        let y = y + self.shift(i);
        if self.columns.is_empty() {
            let page = self.first_page(i);
            return (page, y - self.frames.top(page), 0.0);
        }
        self.locate_paged(tree, i, y)
    }
}

/// Supplies line layouts of text nodes at their laid-out width.
pub(crate) trait LineSource {
    fn lines(&mut self, node: &Node, boxes: &LineBoxes) -> Option<std::sync::Arc<LineLayout>>;
}

impl<S: TextShaper> LineSource for TextCache<'_, S> {
    fn lines(&mut self, node: &Node, boxes: &LineBoxes) -> Option<std::sync::Arc<LineLayout>> {
        self.layout_in(node, boxes)
    }
}

/// Room kept on the pages after `since` while a table row or a box is
/// split across them.
#[derive(Debug, Clone, Copy)]
struct Reserve {
    since: u32,
    /// At their top: repeated header rows, the padding of a box.
    top: f32,
    /// At the bottom of every page, `since` too.
    bottom: f32,
}

/// The state of a walk through content cut into one set of frames.
struct Run {
    frames: Frames,
    /// What is higher than this does not move whole: the height of a page.
    limit: f32,
    shift: f32,
    reserves: Vec<Reserve>,
    /// Paged y of a forced break taken by the next in-flow node, and the
    /// `pageBreak` nodes that go to the top of that node's page.
    pending: Option<f32>,
    pending_nodes: Vec<NodeIdx>,
    /// The parent took the break before the next node placed (its first
    /// in-flow child).
    lead_taken: bool,
    /// Paged y where the content placed so far ends (nodes with a height).
    content_end: Option<f32>,
    /// In the columns of a box, on `pages`; without them, footnotes are only
    /// recorded ([`Run::called`]).
    nested: bool,
    pages: Option<Pages>,
    /// The footnotes called in each frame.
    called: Vec<(u32, usize)>,
    /// Paged y down to which each frame is filled, for columns and
    /// footnotes.
    used: BTreeMap<u32, f32>,
}

impl Run {
    fn new(frames: Frames, limit: f32) -> Self {
        Self {
            frames,
            limit,
            shift: 0.0,
            reserves: Vec::new(),
            pending: None,
            pending_nodes: Vec::new(),
            lead_taken: false,
            content_end: None,
            nested: false,
            pages: None,
            called: Vec::new(),
            used: BTreeMap::new(),
        }
    }
}

struct Paginator<'t, 'a, 'l, 'n> {
    tree: &'t Tree<'a>,
    lines: &'l mut dyn LineSource,
    /// Nodes that hold a forced break below them, in flowing content.
    forced: Vec<bool>,
    /// Nodes whose first in-flow descendant is (or has) a forced break.
    leads: Vec<bool>,
    run: Run,
    feet: Feet<'n>,
    /// The first page with content under its footnotes.
    conflict: Option<(u32, f32)>,
    /// The flow is not paginated again: a footnote with no room beside what
    /// is on its page goes to the next.
    last_pass: bool,
    out: Placement,
}

/// Most times a flow is paginated again to keep room for footnotes called
/// beside content that is already lower on the page.
const MAX_NOTE_PASSES: usize = 100;

/// [`paginate_with`], for a flow without footnotes.
#[cfg(test)]
pub(crate) fn paginate(tree: &Tree<'_>, page_h: f32, lines: &mut dyn LineSource) -> Placement {
    paginate_with(tree, page_h, lines, &Footnotes::default())
}

/// Cuts the flow `tree` into pages `page_h` high, with its `notes` at
/// their bottom.
pub(crate) fn paginate_with(
    tree: &Tree<'_>,
    page_h: f32,
    lines: &mut dyn LineSource,
    notes: &Footnotes,
) -> Placement {
    let mut kept = Kept::default();
    for pass in 0.. {
        let mut p = Paginator::new(tree, page_h, lines, notes, kept);
        p.last_pass = pass == MAX_NOTE_PASSES;
        p.place_children(0, 0.0);
        p.out.shift_bottom[0] = p.run.shift;
        match p.conflict {
            Some((page, foot)) if !p.last_pass => {
                kept = p.feet.keep(page, foot);
            }
            _ => return p.finish(),
        }
    }
    unreachable!("the last pass returns")
}

/// Fewest children for which finding those on a page is worth more than
/// looking at each.
const MANY_CHILDREN: usize = 16;

/// Whether node `i` belongs in [`Placement::in_order`].
fn in_order(tree: &Tree<'_>, placed: &Placement, i: NodeIdx) -> bool {
    let children = tree.nodes[i as usize].children.clone();
    children.len() >= MANY_CHILDREN
        && placed.page_range[children.start as usize..children.end as usize]
            .windows(2)
            .all(|w| w[0].0 <= w[1].0 && w[0].1 <= w[1].1)
        && children.into_iter().all(|c| {
            !placed.holds_fixed(c)
                && tree.nodes[c as usize].node().is_none_or(|n| {
                    !n.brk.fixed && n.style.z_index.unwrap_or(0) == 0 && n.style.floats().is_none()
                })
        })
}

/// Whether a node lays its children out side by side (row, grid, wrapping)
/// or in reverse: as a box taller than a page, it splits band by band.
pub(crate) fn banded(node: &Node) -> bool {
    !node.style.column()
}

/// Whether node `node` always moves to another page whole, wherever it
/// is: fixed, floated, absolutely positioned, rotated or transformed.
/// Forced breaks inside it do nothing.
pub(crate) fn moves_whole(node: &Node) -> bool {
    let s = &node.style;
    node.brk.fixed
        || s.floats().is_some()
        || s.position == Some(Position::Absolute)
        || s.is_transformed()
}

/// Whether node `c` takes part in pagination (not absolutely positioned,
/// not hidden).
fn in_flow(tree: &Tree<'_>, c: NodeIdx) -> bool {
    tree.nodes[c as usize].node().is_some_and(|n| {
        n.style.position != Some(Position::Absolute) && n.style.display != Some(Display::None)
    })
}

/// Per node: whether a forced break (`pageBreak`, `break.before/after:
/// page`) sits below it in flowing content, and whether its first in-flow
/// child is or starts with one that in-flow content inside the node
/// follows (a break with nothing after it is never taken). The breaks
/// inside a box with columns are its own.
fn forced_breaks(tree: &Tree<'_>) -> (Vec<bool>, Vec<bool>) {
    let n = tree.nodes.len();
    let (mut forced, mut leads) = (vec![false; n], vec![false; n]);
    for i in (0..n).rev() {
        let kids: Vec<(NodeIdx, &Node)> = tree
            .children(i as NodeIdx)
            .filter(|&c| in_flow(tree, c))
            .filter_map(|c| tree.nodes[c as usize].node().map(|nd| (c, nd)))
            .collect();
        let page_break = |nd: &Node| matches!(nd.kind, NodeKind::PageBreak);
        let columns = |c: NodeIdx| tree.columns.contains_key(&c);
        for &(c, node) in &kids {
            forced[i] |= page_break(node)
                || node.brk.before.forced()
                || node.brk.after.forced()
                || (forced[c as usize] && !columns(c));
        }
        if let Some(&(c, node)) = kids.first() {
            let followed = kids[1..].iter().any(|&(_, nd)| !page_break(nd));
            leads[i] = (page_break(node) && followed)
                || node.brk.before.forced()
                || (leads[c as usize] && !columns(c));
        }
    }
    (forced, leads)
}

/// Per node: the paged y below which the boxes around it with `overflow:
/// hidden` cut it, so that what they hide adds no page. Empty when no box
/// has it.
fn shown_to(tree: &Tree<'_>, placed: &Placement) -> Vec<f32> {
    let clips = |i: usize| {
        tree.nodes[i]
            .node()
            .is_some_and(|nd| nd.style.overflow == Some(Overflow::Hidden))
    };
    let n = tree.nodes.len();
    if !(1..n).any(clips) {
        return Vec::new();
    }
    let mut cut = vec![f32::INFINITY; n];
    for i in 1..n {
        let p = tree.nodes[i].parent as usize;
        cut[i] = cut[p];
        if p != 0 && clips(p) {
            let (top, h) = placed.paged_rect(tree, p as NodeIdx);
            cut[i] = cut[i].min(top + h);
        }
    }
    cut
}

impl<'t, 'a, 'l, 'n> Paginator<'t, 'a, 'l, 'n> {
    fn new(
        tree: &'t Tree<'a>,
        page_h: f32,
        lines: &'l mut dyn LineSource,
        notes: &'n Footnotes,
        kept: Kept,
    ) -> Self {
        let n = tree.nodes.len();
        let (forced, leads) = forced_breaks(tree);
        let frames = Frames::uniform(page_h);
        Paginator {
            tree,
            lines,
            forced,
            leads,
            run: Run::new(frames.clone(), page_h),
            feet: Feet::new(notes, tree, kept),
            conflict: None,
            last_pass: false,
            out: Placement {
                page_h,
                frames,
                pages: 1,
                shift_top: vec![0.0; n],
                shift_bottom: vec![0.0; n],
                line_shifts: vec![Vec::new(); n],
                page_range: vec![(0, 0); n],
                fixed: Vec::new(),
                holds_fixed: vec![false; n],
                in_order: BTreeSet::new(),
                header_above: BTreeMap::new(),
                cloned: BTreeSet::new(),
                columns: BTreeMap::new(),
                footnotes: BTreeMap::new(),
            },
        }
    }

    /// The placement, once every node has its shifts: the pages each is on,
    /// and the nodes painted on all of them.
    fn finish(mut self) -> Placement {
        let tree = self.tree;
        let n = tree.nodes.len();
        let out = &mut self.out;
        (out.frames.feet, out.footnotes) = self.feet.finish();

        let mut inside: Vec<NodeIdx> = Vec::new();
        if !out.columns.is_empty() {
            inside = vec![0; n];
            for i in 1..n {
                let p = tree.nodes[i].parent;
                inside[i] = if out.columns.contains_key(&p) {
                    p
                } else {
                    inside[p as usize]
                };
            }
        }
        let inside = |i: usize| inside.get(i).copied().unwrap_or(0);
        let shown_to = shown_to(tree, out);
        let mut last_page = self.feet.last_page().unwrap_or(0);
        let mut above = 0.0f32;
        for i in (0..n).rev() {
            let (top, h) = out.paged_rect(tree, i as NodeIdx);
            let within = inside(i);
            if within == 0 && h > 0.0 && top < -PAGED_EPS {
                above = above.max(-top);
            }
            let frames = match out.columns.get(&within) {
                Some(c) if within != 0 => &c.frames,
                _ => &out.frames,
            };
            let first = frames.page_of(top);
            let last = frames.page_of_bottom(top + h).max(first);
            if i != 0 && within == 0 && h > 0.0 {
                let shown = match shown_to.get(i) {
                    Some(y) if y.is_finite() => last.min(frames.page_of_bottom(*y)),
                    _ => last,
                };
                last_page = last_page.max(shown);
            }
            let mut range = (first, last);
            if !out.columns.contains_key(&(i as NodeIdx)) {
                for c in tree.nodes[i].children.clone() {
                    let r = out.page_range[c as usize];
                    range = (range.0.min(r.0), range.1.max(r.1));
                }
            }
            out.page_range[i] = range;
        }
        out.frames.above = above;
        let (rt, rh) = out.paged_rect(tree, 0);
        last_page = last_page.max(out.frames.page_of_bottom(rt + rh));
        out.pages = last_page.saturating_add(1);
        for (i, r) in out.page_range.iter_mut().enumerate() {
            if inside(i) == 0 {
                *r = (r.0.min(last_page), r.1.min(last_page));
            }
        }
        out.page_range[0] = (0, last_page);

        let is_fixed = |ln: &LNode<'_>| ln.node().is_some_and(|nd| nd.brk.fixed);
        let mut stack = Vec::new();
        if tree.nodes.iter().any(is_fixed) {
            stack.push(0);
        }
        while let Some(i) = stack.pop() {
            if i != 0 && tree.nodes[i as usize].node().is_some_and(|nd| nd.brk.fixed) {
                out.fixed.push(i);
                continue;
            }
            let mut kids: Vec<NodeIdx> = tree.children(i).collect();
            kids.sort_by_key(|&c| {
                tree.nodes[c as usize]
                    .node()
                    .and_then(|nd| nd.style.z_index)
                    .unwrap_or(0)
            });
            stack.extend(kids.into_iter().rev());
        }
        for &f in &out.fixed {
            let mut a = tree.nodes[f as usize].parent;
            while !out.holds_fixed[a as usize] {
                out.holds_fixed[a as usize] = true;
                if a == 0 {
                    break;
                }
                a = tree.nodes[a as usize].parent;
            }
        }
        out.in_order = (0..n as NodeIdx)
            .filter(|&i| in_order(tree, out, i))
            .collect();
        self.out
    }

    /// Room kept at the top of frame `f`.
    fn reserved(&self, f: u32) -> f32 {
        let after = self.run.reserves.iter().filter(|r| r.since < f);
        after.map(|r| r.top).sum()
    }

    /// Room kept at the bottom of every frame.
    fn kept_below(&self) -> f32 {
        self.run.reserves.iter().map(|r| r.bottom).sum()
    }

    /// Paged y where content starts on frame `f`.
    fn page_start(&self, f: u32) -> f32 {
        self.run.frames.top(f) + self.reserved(f)
    }

    /// Paged y where content on frame `f` ends, whatever its footnotes.
    fn page_limit(&self, f: u32) -> f32 {
        self.run.frames.top(f.saturating_add(1)) - self.kept_below()
    }

    /// Paged y where content on frame `f` ends.
    fn frame_end(&self, f: u32) -> f32 {
        self.end_with(f, Extra::default())
    }

    /// Paged y where content on frame `f` ends when its page has the
    /// footnotes `more` too.
    fn end_with(&self, f: u32, more: Extra) -> f32 {
        let limit = self.page_limit(f);
        if self.feet.none() {
            return limit;
        }
        match &self.run.pages {
            Some(pages) => {
                let p = pages.page(f);
                let foot = self.feet.foot_with(p, more);
                let high = pages.limit(p) - foot - pages.top(p);
                limit.min(self.run.frames.top(f) + high - self.kept_below())
            }
            None if self.run.nested => limit,
            None => limit - self.feet.foot_with(f, more),
        }
    }

    /// Whether some frame after `f` has more room for content than `f`: the
    /// ones after the first few, all alike and without footnotes, have the
    /// most.
    fn grows(&self, f: u32) -> bool {
        self.grows_from(f, self.reserved(f))
    }

    /// Whether some frame after `f` has more room for content than `f` from
    /// `y` below its top on.
    fn grows_from(&self, f: u32, y: f32) -> bool {
        let foot = match &self.run.pages {
            Some(pages) => self.feet.foot(pages.page(f)),
            None if self.run.nested => 0.0,
            None => self.feet.foot(f),
        };
        let room = self.run.frames.height(f) - foot - y;
        room + PAGED_EPS < self.run.frames.h - self.reserved(u32::MAX)
    }

    fn at_page_top(&self, y: f32) -> bool {
        y - self.page_start(self.run.frames.page_of(y)) < PAGED_EPS
    }

    /// Whether content from paged `top`, `h` high, stays on its frame with
    /// the footnotes `notes` that it calls.
    fn fits(&self, top: f32, h: f32, notes: Extra) -> bool {
        let f = self.run.frames.page_of(top);
        top + h <= self.end_with(f, notes) + PAGED_EPS
    }

    /// Whether content placed so far reaches below the top of the page
    /// holding paged `y`.
    fn content_above(&self, y: f32) -> bool {
        let top = self.run.frames.top(self.run.frames.page_of(y));
        self.run.content_end.is_some_and(|e| e > top + PAGED_EPS)
    }

    /// How far what is at paged `y` moves to go to the next frame; `None`
    /// with nothing above it on its frame, unless the next has more room.
    fn to_next(&self, y: f32) -> Option<f32> {
        let f = self.run.frames.page_of(y);
        let below = if self.at_page_top(y) {
            Some(self.reserved(f))
        } else {
            (!self.content_above(y)).then(|| y - self.run.frames.top(f))
        };
        if below.is_some_and(|below| !self.grows_from(f, below)) {
            return None;
        }
        let next = f.saturating_add(1);
        Some(self.run.frames.top(next) - y + self.reserved(next))
    }

    /// Moves everything from paged `y` on to the next frame. Whether it
    /// moved.
    fn push(&mut self, y: f32) -> bool {
        let Some(by) = self.to_next(y) else {
            return false;
        };
        let flow = y - self.run.shift;
        self.run.shift += by;
        self.arrive(flow);
        true
    }

    /// Keeps room for the footnotes of the columns that content from flow `y`
    /// on now starts at the top of.
    fn arrive(&mut self, y: f32) {
        if self.run.pages.is_some() {
            let f = self.run.frames.page_of(y + self.run.shift);
            self.foresee(f, y);
        }
    }

    /// Moves everything from flow `y` on below the room kept at the top of
    /// the frame it is on, if any, and not over its edge: a page holds what
    /// starts a hair above it. What a negative margin pulls above the first
    /// page's content stays there ([`Frames::above`]).
    fn settle(&mut self, y: f32) {
        let top = y + self.run.shift;
        if top < 0.0 && !self.run.nested {
            return;
        }
        let start = self.page_start(self.run.frames.page_of(top));
        if top < start - PAGED_EPS {
            self.run.shift += start - top;
        }
    }

    /// [`fits`](Self::fits), after giving up the room kept for footnotes
    /// when the first content of a page, or of its columns, at paged `start`
    /// has too little left.
    fn fits_from(&mut self, start: f32, top: f32, h: f32, notes: Extra) -> bool {
        if self.fits(top, h, notes) {
            return true;
        }
        let f = self.run.frames.page_of(start);
        let page = match &self.run.pages {
            Some(pages) => pages.starting(f),
            None => (!self.run.nested).then_some(f),
        };
        let first = self.at_page_top(start) || !self.run.used.contains_key(&f);
        match page {
            Some(p) if first && self.feet.forget(p) => self.fits(top, h, notes),
            _ => false,
        }
    }

    /// Moves everything from flow `y` on to a frame with room for `h`
    /// points and the footnotes `notes`, or to one as high as any.
    fn make_room(&mut self, y: f32, h: f32, notes: Extra) {
        self.settle(y);
        loop {
            let top = y + self.run.shift;
            if self.fits_from(top, top, h, notes) || !self.push(top) {
                return;
            }
            if !self.grows(self.run.frames.page_of(y + self.run.shift)) {
                return;
            }
        }
    }

    /// Whether [`Run::used`] is kept.
    fn counts(&self) -> bool {
        self.run.nested || !self.feet.none()
    }

    /// Records that content fills frame `f` down to paged `bottom`, and what
    /// is kept below it.
    fn fills(&mut self, f: u32, bottom: f32) {
        if self.counts() {
            let bottom = bottom + self.kept_below();
            let y = self.run.used.entry(f).or_insert(bottom);
            *y = y.max(bottom);
        }
    }

    /// Records content from paged `top` to `bottom`.
    fn filled(&mut self, top: f32, bottom: f32) {
        if !self.counts() || bottom <= top {
            return;
        }
        let f = self.run.frames.page_of(top);
        let last = self.run.frames.page_of_bottom(bottom);
        if last > f {
            let end = self.frame_end(f);
            self.fills(f, end);
        }
        self.fills(last.max(f), bottom);
    }

    /// Places footnote `note`, called on frame `f` on a line that ends at
    /// paged `bottom`: at the foot of the page, or of the next ones when
    /// that has no room for both.
    fn call(&mut self, f: u32, note: usize, bottom: f32) {
        if self.run.nested && self.run.pages.is_none() {
            self.run.called.push((f, note));
            return;
        }
        let one = self.feet.notes.one(note);
        if self.feet.notes.foot(one) > self.run.limit {
            tracing::warn!("a footnote is taller than a page and is cut");
        }
        let over = |me: &Self, p: u32| {
            let foot = me.feet.foot_with(p, one);
            let Run { frames, used, .. } = &me.run;
            let (low, end) = if let Some(pages) = &me.run.pages {
                (pages.lowest(p, frames, used), pages.end(p))
            } else {
                let low = used.get(&p).copied().unwrap_or(0.0);
                (low, frames.top(p.saturating_add(1)))
            };
            low > end - foot + PAGED_EPS
        };
        let (mut p, bottom, end) = match &self.run.pages {
            Some(pages) => {
                let p = pages.page(f);
                let bottom = bottom - self.run.frames.top(f) + pages.top(p);
                (p, bottom, pages.limit(p) - self.kept_below())
            }
            None => (f, bottom, self.page_limit(f)),
        };
        if bottom > end - self.feet.foot_with(p, one) + PAGED_EPS {
            p = p.saturating_add(1);
            while self.feet.has(p) && self.feet.foot_with(p, one) > self.run.limit {
                p = p.saturating_add(1);
            }
        }
        if self.last_pass || self.feet.defers(p) {
            while over(self, p) && p < u32::MAX {
                p += 1;
            }
        } else if over(self, p) {
            let foot = self.feet.foot_with(p, one);
            if self.conflict.is_none_or(|(first, _)| p < first) {
                self.conflict = Some((p, foot));
            }
        }
        self.feet.place(p, note);
    }

    /// Gives node `i` and all inside it the current shift, whatever they had
    /// when columns were tried at other heights.
    fn set_subtree(&mut self, i: NodeIdx) {
        let s = self.run.shift;
        let g = self.tree.nodes[i as usize].geo;
        self.filled(g.y + s, g.y + g.h + s);
        let mut stack = vec![i];
        while let Some(j) = stack.pop() {
            self.out.shift_top[j as usize] = s;
            self.out.shift_bottom[j as usize] = s;
            self.out.line_shifts[j as usize].clear();
            self.out.cloned.remove(&j);
            self.out.header_above.remove(&j);
            if self.tree.columns.contains_key(&j) {
                self.whole_columns(j);
                continue;
            }
            for c in self.feet.calls(j) {
                let bottom = c.bottom + s;
                let f = self.run.frames.page_of_bottom(bottom);
                self.call(f, c.note, bottom);
            }
            stack.extend(self.tree.children(j).rev());
        }
    }

    /// Whether node `i`, with its footnotes, is taller than the room a page
    /// has for it.
    fn tall(&self, i: NodeIdx) -> bool {
        self.tree.nodes[i as usize].geo.h > self.room(i) + PAGED_EPS
    }

    /// The room for content on a page that has the footnotes of node `i`.
    fn room(&self, i: NodeIdx) -> f32 {
        let foot = self.feet.notes.foot(self.notes_in(i, f32::INFINITY));
        let kept: f32 = (self.run.reserves.iter()).map(|r| r.top + r.bottom).sum();
        self.run.limit - kept - foot
    }

    /// Whether node `i` must move as one piece.
    fn atomic(&self, i: NodeIdx, node: &Node) -> bool {
        if moves_whole(node) {
            return true;
        }
        let tall = self.tall(i);
        if node.brk.inside == InsideMode::Avoid && !tall && !self.forced[i as usize] {
            return true;
        }
        match &node.kind {
            NodeKind::Text { .. } | NodeKind::Table(_) => false,
            NodeKind::Box { children, .. } => children.is_empty() || (banded(node) && !tall),
            _ => true,
        }
    }

    /// The in-flow children of `i` from top to bottom, grouped into bands:
    /// children whose laid-out extents overlap (a flex line, a grid row and
    /// the rows its items span).
    fn bands(&self, i: NodeIdx) -> Vec<Vec<NodeIdx>> {
        let geo = |c: NodeIdx| self.tree.nodes[c as usize].geo;
        let mut kids: Vec<NodeIdx> = self.tree.children(i).filter(|&c| self.in_flow(c)).collect();
        kids.sort_by(|&a, &b| geo(a).y.total_cmp(&geo(b).y));
        let mut bands: Vec<Vec<NodeIdx>> = Vec::new();
        let mut bottom = f32::NEG_INFINITY;
        for c in kids {
            let g = geo(c);
            match bands.last_mut() {
                Some(band) if g.y < bottom - PAGED_EPS => {
                    band.push(c);
                    bottom = bottom.max(g.y + g.h);
                }
                _ => {
                    bands.push(vec![c]);
                    bottom = g.y + g.h;
                }
            }
        }
        bands
    }

    /// Height from the node's top to the end of its first unbreakable
    /// piece, and the padding it repeats below it.
    fn head(&mut self, i: NodeIdx) -> f32 {
        let head = self.head_of(i);
        let ln = &self.tree.nodes[i as usize];
        let clones = ln.node().and_then(|n| self.cloned_edges(n, i));
        head + clones.map_or(0.0, |(_, bottom)| bottom)
    }

    fn head_of(&mut self, i: NodeIdx) -> f32 {
        let ln = &self.tree.nodes[i as usize];
        let Some(node) = ln.node() else { return 0.0 };
        let g = ln.geo;
        if self.atomic(i, node) {
            return g.h;
        }
        match &node.kind {
            NodeKind::Text { .. } => {
                let Rect { y: cy, h: ch, .. } = g.content_box();
                let Some(l) = self.lines.lines(node, &self.tree.line_boxes(i)) else {
                    return g.h;
                };
                let (orphans, widows) = self.orphans_widows_of(i, node, &l);
                if orphans > 0 && l.lines.len() >= orphans + widows {
                    let last = &l.lines[orphans - 1];
                    return (cy - g.y) + last.top + last.height;
                }
                let end = l.lines.last().map_or(ch, |last| last.top + last.height);
                g.h - (ch - end).max(0.0)
            }
            NodeKind::Table(_) => {
                let Some(t) = self.tree.tables.get(&i).cloned() else {
                    return g.h;
                };
                let Rect { y: cy, .. } = g.content_box();
                let first_body = t.groups.iter().find(|r| r.start >= t.header_rows);
                if let Some(r) = first_body.filter(|r| r.len() == 1) {
                    let row = self.tree.children(i).nth(r.start);
                    let h = t.row_h[r.start];
                    if let Some(row) = row.filter(|&row| self.row_splits(row, h, t.header_height()))
                    {
                        let ry = self.tree.nodes[row as usize].geo.y;
                        return (ry - g.y) + self.row_head(row);
                    }
                }
                let end = first_body.map_or(t.row_y.len(), |r| r.end);
                let bottom = if end == 0 {
                    0.0
                } else {
                    t.row_y[end - 1] + t.row_h[end - 1]
                };
                (cy - g.y) + bottom
            }
            NodeKind::Box { .. } if banded(node) => {
                let Some(band) = self.bands(i).into_iter().next() else {
                    return g.h;
                };
                let mut need = 0.0f32;
                for c in band {
                    let cy = self.tree.nodes[c as usize].geo.y;
                    need = need.max((cy - g.y) + self.head(c));
                }
                need
            }
            NodeKind::Box { .. }
                if node.brk.inside == InsideMode::Avoid && self.forced[i as usize] =>
            {
                self.head_to_break(i)
            }
            NodeKind::Box { .. } => match self.first_in_flow(i) {
                Some(c) => {
                    let cy = self.tree.nodes[c as usize].geo.y;
                    (cy - g.y) + self.need(c)
                }
                None => g.h,
            },
            _ => g.h,
        }
    }

    /// Height from the top of column box `i` to its first forced break.
    fn head_to_break(&self, i: NodeIdx) -> f32 {
        let g = self.tree.nodes[i as usize].geo;
        for c in self.tree.children(i).filter(|&c| self.in_flow(c)) {
            let ln = &self.tree.nodes[c as usize];
            let Some(node) = ln.node() else { continue };
            if matches!(node.kind, NodeKind::PageBreak) || node.brk.before.forced() {
                return ln.geo.y - g.y;
            }
            if self.forced[c as usize] && !self.tree.columns.contains_key(&c) {
                return (ln.geo.y - g.y) + self.head_to_break(c);
            }
            if node.brk.after.forced() {
                return ln.geo.y + ln.geo.h - g.y;
            }
        }
        g.h
    }

    /// Room node `i` needs from its top to stay on the page: its head,
    /// or its `minPresenceAhead` when taller; for a float, its group (the
    /// floats beside it and what wraps beside them), which moves with it.
    fn need(&mut self, i: NodeIdx) -> f32 {
        let mpa = self.tree.nodes[i as usize]
            .node()
            .and_then(|n| n.brk.min_presence_ahead);
        let group = self
            .tree
            .float_groups
            .get(&i)
            .map_or(0.0, |end| end - self.tree.nodes[i as usize].geo.y);
        self.head(i).max(mpa.unwrap_or(0.0)).max(group)
    }

    /// The footnotes called in node `i` within `h` points of its top.
    fn notes_in(&self, i: NodeIdx, h: f32) -> Extra {
        let g = self.tree.nodes[i as usize].geo;
        let until = if h + PAGED_EPS >= g.h {
            f32::INFINITY
        } else {
            g.y + h + PAGED_EPS
        };
        self.feet.called(self.tree, i, until)
    }

    /// `(orphans, widows)` of text node `i` laid out in `l`: lines beside
    /// a float count as orphans, so they stay on the float's page.
    fn orphans_widows_of(&self, i: NodeIdx, node: &Node, l: &LineLayout) -> (usize, usize) {
        let (orphans, widows) = Self::orphans_widows(node);
        let Some(boxes) = self.tree.wraps.get(&i) else {
            return (orphans, widows);
        };
        let wrapped = l.wrapped_lines(boxes.width);
        (orphans.max(wrapped).min(l.lines.len()), widows)
    }

    fn in_flow(&self, c: NodeIdx) -> bool {
        in_flow(self.tree, c)
    }

    /// The first child of `i` that takes part in pagination.
    fn first_in_flow(&self, i: NodeIdx) -> Option<NodeIdx> {
        self.tree.children(i).find(|&c| self.in_flow(c))
    }

    /// Places the children of column box `i` one by one. Out-of-flow
    /// children stay with the box top, at shift `top`.
    fn place_children(&mut self, i: NodeIdx, top: f32) {
        let kids: Vec<NodeIdx> = self.tree.children(i).collect();
        for c in kids {
            if self.conflict.is_some() {
                return;
            }
            if self.in_flow(c) {
                self.place(c);
            } else {
                self.place_out_of_flow(c, top);
            }
        }
    }

    fn place_out_of_flow(&mut self, c: NodeIdx, top: f32) {
        let s = std::mem::replace(&mut self.run.shift, top);
        let used = std::mem::take(&mut self.run.used);
        self.set_subtree(c);
        self.run.used = used;
        self.run.shift = s;
    }

    /// The padding and border above and below the content of node `i` that
    /// each of its parts has, when it is split across pages with
    /// `boxDecorationBreak: clone`: only when they leave half a page for
    /// the content.
    fn cloned_edges(&self, node: &Node, i: NodeIdx) -> Option<(f32, f32)> {
        if !node.style.clones() {
            return None;
        }
        let g = self.tree.nodes[i as usize].geo;
        let top = g.border.top + g.padding.top;
        let bottom = g.border.bottom + g.padding.bottom;
        let kept: f32 = (self.run.reserves.iter()).map(|r| r.top + r.bottom).sum();
        (kept + top + bottom <= self.run.limit / 2.0).then_some((top, bottom))
    }

    /// Places an in-flow node.
    fn place(&mut self, i: NodeIdx) {
        let ln = &self.tree.nodes[i as usize];
        let Some(node) = ln.node() else { return };
        let g = ln.geo;
        let atomic = self.atomic(i, node);
        let taken = std::mem::take(&mut self.run.lead_taken);

        if matches!(node.kind, NodeKind::PageBreak) {
            self.set_subtree(i);
            if !taken {
                self.run.pending.get_or_insert(g.y + self.run.shift);
                self.run.pending_nodes.push(i);
            }
            return;
        }
        let columns = self.tree.columns.contains_key(&i);
        let more = self.tree.columns.get(&i).is_some_and(|c| c.more);
        let leads = !atomic && !columns && self.leads[i as usize];
        let lead = !taken && (node.brk.before.forced() || leads);
        let broke = match self.run.pending.take() {
            Some(y) => Some(y),
            None => lead.then_some(g.y + self.run.shift),
        };
        if let Some(y) = broke {
            if self.content_above(y) {
                self.push(y);
            }
            for b in std::mem::take(&mut self.run.pending_nodes) {
                self.set_subtree(b);
            }
        }

        let need = self.need(i);
        self.make_room(g.y, need, self.notes_in(i, need));
        let top = g.y + self.run.shift;
        let fits = self.fits(top, g.h, self.notes_in(i, f32::INFINITY));
        let forced = if columns {
            more
        } else {
            self.forced[i as usize]
        };
        self.out.cloned.remove(&i);

        if atomic || (fits && !forced) {
            if !fits {
                tracing::warn!(
                    node = node.id.as_deref().unwrap_or(""),
                    height = g.h,
                    page = self.run.limit,
                    "unsplittable content is taller than a page and is sliced"
                );
            }
            self.set_subtree(i);
        } else {
            self.out.shift_top[i as usize] = self.run.shift;
            let clones = self.cloned_edges(node, i);
            if let Some((above, below)) = clones {
                self.out.cloned.insert(i);
                self.run.reserves.push(Reserve {
                    since: self.run.frames.page_of(top),
                    top: above,
                    bottom: below,
                });
            }
            match &node.kind {
                NodeKind::Text { .. } => self.split_text(i, node),
                NodeKind::Table(_) => self.split_table(i),
                NodeKind::Box { .. } if banded(node) => self.place_bands(i),
                NodeKind::Box { .. } if columns => self.place_columns(i),
                NodeKind::Box { .. } => {
                    self.run.lead_taken = taken || broke.is_some();
                    self.place_children(i, self.run.shift);
                    self.run.lead_taken = false;
                }
                _ => {}
            }
            if clones.is_some() {
                self.run.reserves.pop();
            }
            self.out.shift_bottom[i as usize] = self.run.shift;
            let bottom = g.y + g.h + self.run.shift;
            if self.counts() && g.h > 0.0 {
                let f = self.run.frames.page_of_bottom(bottom);
                self.fills(f, bottom);
            }
        }

        if node.brk.after.forced() {
            self.run.pending.get_or_insert(g.y + g.h + self.run.shift);
        }
        if g.h > 0.0 {
            let bottom = g.y + g.h + self.out.shift_bottom[i as usize];
            self.run.content_end = Some(self.run.content_end.map_or(bottom, |e| e.max(bottom)));
        }
    }

    /// Places a row, grid, wrapping or reversed box taller than a page band
    /// by band. A band moves to the next page when the head of one of its
    /// children does not fit; each child then paginates from the band top,
    /// like a table cell, and the band ends below the longest. Boxes that
    /// reach the band bottom (stretched) end with it.
    fn place_bands(&mut self, i: NodeIdx) {
        let box_shift = self.run.shift;
        let out_of_flow: Vec<NodeIdx> = self
            .tree
            .children(i)
            .filter(|&c| !self.in_flow(c))
            .collect();
        for c in out_of_flow {
            self.place_out_of_flow(c, box_shift);
        }
        let tree = self.tree;
        let geo = |c: NodeIdx| tree.nodes[c as usize].geo;
        for band in self.bands(i) {
            let top = geo(band[0]).y;
            let bottom = band
                .iter()
                .map(|&c| geo(c).y + geo(c).h)
                .fold(top, f32::max);
            let mut need = 0.0f32;
            let mut notes = Extra::default();
            for &c in &band {
                let head = self.head(c);
                need = need.max(geo(c).y - top + head);
                notes = notes.max(self.notes_in(c, head));
            }
            self.make_room(top, need, notes);
            let start = self.run.shift;
            let mut end = start;
            for &c in &band {
                self.run.shift = start;
                self.place(c);
                end = end.max(self.run.shift);
            }
            for &c in &band {
                let g = geo(c);
                let is_box = tree.nodes[c as usize]
                    .node()
                    .is_some_and(|n| matches!(n.kind, NodeKind::Box { .. }));
                if is_box && g.y + g.h >= bottom - PAGED_EPS {
                    self.out.shift_bottom[c as usize] = end;
                }
            }
            self.run.shift = end;
        }
    }

    /// Places a table row group by row group. A group that does not fit
    /// moves to the next page, leaving room for the repeated header rows.
    fn split_table(&mut self, i: NodeIdx) {
        let Some(t) = self.tree.tables.get(&i).cloned() else {
            self.set_subtree(i);
            return;
        };
        let rows: Vec<NodeIdx> = self.tree.children(i).collect();
        let above: f32 = self.run.reserves.iter().map(|r| r.top).sum();
        let own = if t.repeats_header(above, self.run.limit) {
            t.header_height()
        } else {
            0.0
        };
        let header_h = above + own;
        self.out.header_above.remove(&i);
        if above > 0.0 && t.header_rows > 0 {
            self.out.header_above.insert(i, above);
        }
        let mut fresh_start = f32::NEG_INFINITY;
        let table_page = {
            let top = self.tree.nodes[i as usize].geo.y + self.run.shift;
            self.run.frames.page_of(top)
        };
        for group in &t.groups {
            let first = rows[group.start];
            let g_top = self.tree.nodes[first as usize].geo.y;
            let g_h: f32 = t.row_h[group.clone()].iter().sum();
            let top = g_top + self.run.shift;
            let is_header = group.end <= t.header_rows;
            let limit = self.run.limit;
            let splits = !is_header && group.len() == 1 && self.row_splits(first, g_h, own);
            if !is_header && (top - fresh_start).abs() > PAGED_EPS {
                let (mut need, mut notes) = (g_h, Extra::default());
                for r in group.clone() {
                    notes = notes.plus(self.notes_in(rows[r], f32::INFINITY));
                }
                if splits {
                    need = self.row_head(first);
                    notes = self.notes_in(first, need);
                }
                let mut moved = if self.fits_from(top, top, need, notes) {
                    None
                } else {
                    self.to_next(top)
                };
                if moved.is_none()
                    && self.at_page_top(top)
                    && self.run.frames.page_of(top) > table_page
                {
                    let start = self.page_start(self.run.frames.page_of(top));
                    let below = start - top;
                    moved = Some(if below > PAGED_EPS { below } else { 0.0 });
                }
                if let Some(by) = moved {
                    self.run.shift += by + own;
                    self.arrive(g_top);
                    loop {
                        let top = g_top + self.run.shift;
                        let f = self.run.frames.page_of(top);
                        if self.fits_from(top - own, top, need, notes) || !self.grows(f) {
                            break;
                        }
                        self.run.shift += self.page_start(f.saturating_add(1)) - top + own;
                        self.arrive(g_top);
                    }
                    fresh_start = g_top + self.run.shift;
                }
            }
            if splits {
                self.split_row(first, own);
                continue;
            }
            if !is_header && g_h + header_h > limit + PAGED_EPS {
                tracing::warn!(
                    height = g_h,
                    "rows tied by a row span taller than a page are sliced"
                );
            }
            for r in group.clone() {
                self.set_subtree(rows[r]);
            }
        }
    }

    /// Whether row `row`, `h` high, is split inside its cells: with its
    /// footnotes it is taller than a page has room for, below the `header`
    /// points of the repeated header rows of its table.
    fn row_splits(&self, row: NodeIdx, h: f32, header: f32) -> bool {
        h + header > self.room(row) + PAGED_EPS
    }

    /// Height from a row's top to the end of the first unbreakable piece
    /// of its tallest cell start.
    fn row_head(&mut self, row: NodeIdx) -> f32 {
        let row_y = self.tree.nodes[row as usize].geo.y;
        let cells: Vec<NodeIdx> = self.tree.children(row).collect();
        let mut need = 0.0f32;
        for cell in cells {
            if let Some(c) = self.first_in_flow(cell) {
                let cy = self.tree.nodes[c as usize].geo.y;
                need = need.max(cy - row_y + self.head(c));
            }
        }
        need
    }

    /// Splits a row taller than a page inside its cells: each cell's
    /// content paginates like a column from the row top, keeping `header_h`
    /// for the repeated header rows of the table; the row ends below the
    /// longest cell.
    fn split_row(&mut self, row: NodeIdx, header_h: f32) {
        let start = self.run.shift;
        let mut end = start;
        let top = self.tree.nodes[row as usize].geo.y + start;
        self.run.reserves.push(Reserve {
            since: self.run.frames.page_of(top),
            top: header_h,
            bottom: 0.0,
        });
        let cells: Vec<NodeIdx> = self.tree.children(row).collect();
        for &cell in &cells {
            self.run.shift = start;
            self.out.shift_top[cell as usize] = start;
            self.place_children(cell, start);
            end = end.max(self.run.shift);
        }
        self.run.reserves.pop();
        for &cell in &cells {
            self.out.shift_bottom[cell as usize] = end;
        }
        self.out.shift_top[row as usize] = start;
        self.out.shift_bottom[row as usize] = end;
        self.run.shift = end;
    }

    /// `(orphans, widows)` of a text node, at least 1 each.
    fn orphans_widows(node: &Node) -> (usize, usize) {
        let get = |v: Option<u32>| v.unwrap_or(1).max(1) as usize;
        (get(node.style.orphans), get(node.style.widows))
    }

    /// Places a paragraph line by line. A break before line `k` moves up
    /// when fewer than `widows` lines would follow it, as long as the page
    /// keeps `orphans` lines (CSS Fragmentation §4.4).
    fn split_text(&mut self, i: NodeIdx, node: &Node) {
        let g = self.tree.nodes[i as usize].geo;
        let Rect { y: cy, .. } = g.content_box();
        let Some(layout) = self.lines.lines(node, &self.tree.line_boxes(i)) else {
            return;
        };
        let (orphans, widows) = self.orphans_widows_of(i, node, &layout);
        let lines = &layout.lines;
        let calls = self.feet.calls(i);
        let on_line = |k: usize| calls.iter().filter(move |c| c.line == k);
        let n = lines.len();
        let mut shifts: Vec<f32> = Vec::with_capacity(n);
        let mut placed: Vec<(usize, usize)> = Vec::new();
        let mut filled: Vec<(u32, Option<f32>)> = Vec::new();
        let mut chunk = 0usize;
        let mut k = 0usize;
        while k < n {
            let top = cy + lines[k].top + self.run.shift;
            let notes_of = |p: &Self, k: usize| {
                on_line(k).fold(Extra::default(), |sum, c| {
                    sum.plus(p.feet.notes.one(c.note))
                })
            };
            let notes = notes_of(self, k);
            let overflows =
                !self.fits_from(top, top, lines[k].height, notes) && self.to_next(top).is_some();
            let new_page = k > chunk
                && self.run.frames.page_of(top)
                    > self
                        .run
                        .frames
                        .page_of(cy + lines[k - 1].top + shifts[k - 1]);
            if overflows || new_page {
                let wanted = n.saturating_sub(widows);
                if wanted < k && wanted >= chunk + orphans {
                    self.run.shift = shifts[wanted];
                    shifts.truncate(wanted);
                    if let Some(&(feet, called)) = placed.get(wanted) {
                        self.feet.take_back(feet);
                        self.run.called.truncate(called);
                        placed.truncate(wanted);
                    }
                    for (f, before) in filled.drain(wanted.min(filled.len())..).rev() {
                        match before {
                            Some(y) => self.run.used.insert(f, y),
                            None => self.run.used.remove(&f),
                        };
                    }
                    k = wanted;
                    self.push(cy + lines[k].top + self.run.shift);
                } else if overflows {
                    self.push(top);
                }
                self.make_room(cy + lines[k].top, lines[k].height, notes_of(self, k));
                chunk = k;
            }
            if !calls.is_empty() {
                placed.push((self.feet.len(), self.run.called.len()));
                let bottom = cy + lines[k].top + lines[k].height + self.run.shift;
                for c in on_line(k) {
                    let f = self.run.frames.page_of_bottom(bottom);
                    self.call(f, c.note, bottom);
                }
            }
            if self.counts() {
                let bottom = cy + lines[k].top + lines[k].height + self.run.shift;
                let f = self.run.frames.page_of(bottom - lines[k].height);
                filled.push((f, self.run.used.get(&f).copied()));
                self.fills(f, bottom);
            }
            shifts.push(self.run.shift);
            k += 1;
        }
        self.out.line_shifts[i as usize] = shifts;
    }
}

#[cfg(test)]
mod tests;
