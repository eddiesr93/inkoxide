//! Box painting: background, borders, clipping, opacity, rotation, then
//! content and children, in document order.

use std::ops::Range;

use super::debug::{DebugBox, DebugBoxes, DebugLine};
use super::shapes::{
    corner_radii, inset_radii, line, polygon, rounded_rect, uniform_radii, Radii, NO_RADII,
};
use super::{effects, with_alpha, Dash, FillRule, Op, Path};
use crate::geom::{mul, Rect};
use crate::layout::table::TableLayout;
use crate::layout::{Geometry, LineBoxes, NodeIdx, Part, Tree};
use crate::paginate::{Frames, PageWindow, PlacedColumns, Placement, PAGED_EPS};
use crate::schema::{
    BorderRadius, BorderStyle, BorderStyles, Color, Display, Edges, LengthPercent, Node, NodeKind,
    Overflow, Style, TransformOp, BLACK,
};
use crate::text::PageNumbers;

/// Row shifts closer than this (points) are equal: no page break falls
/// between the rows.
const SHIFT_EPS: f32 = 1e-3;

/// What a leaf painter needs to know about the node it paints.
pub(crate) struct ContentCtx<'p> {
    /// Translation from flow coordinates to page coordinates, horizontally.
    pub dx: f32,
    /// Translation from paged coordinates to page coordinates, vertically.
    pub dy: f32,
    /// The node's shift into paged space.
    pub shift: f32,
    /// Per-line shifts of a split paragraph (empty: use `shift`).
    pub line_shifts: &'p [f32],
    /// Paged y range shown on this page (`None`: everything).
    pub window: Option<PageWindow>,
    /// Cumulative opacity in effect; content with its own alpha multiplies it.
    pub opacity: f32,
    /// The line boxes of text laid out beside floats (`None`: its content
    /// width).
    pub line_boxes: Option<&'p LineBoxes>,
    /// Transform in effect, from the node's coordinates to the page's
    /// (`None`: identity).
    pub ctm: Option<[f32; 6]>,
    /// In tagged output, the element the node's content belongs to
    /// (`None`: decoration, or untagged).
    pub tag: Option<crate::tag::StructId>,
}

/// Paints leaf content (text, images, form fields, notes) inside a node's content box.
pub(crate) trait ContentPainter {
    fn paint(&mut self, node: &Node, geo: &Geometry, ctx: &ContentCtx<'_>, ops: &mut Vec<Op>);

    /// [`paint`](Self::paint) for a node with a `debug` outline, recording
    /// the lines of a paragraph, and the runs on them, in `lines`.
    fn paint_outlined(
        &mut self,
        node: &Node,
        geo: &Geometry,
        ctx: &ContentCtx<'_>,
        ops: &mut Vec<Op>,
        lines: &mut Vec<DebugLine>,
    ) {
        let _ = lines;
        self.paint(node, geo, ctx, ops);
    }

    /// Paints the `backgroundImage` of `node` into `padding_box` (page
    /// coordinates), clipped to it rounded by `radii`.
    fn background(&mut self, _node: &Node, _padding_box: Rect, _radii: &Radii, _ops: &mut Vec<Op>) {
    }

    /// The physical page number and the page count of the page painted:
    /// placeholders show them, and nodes shown on some pages only are
    /// painted by them.
    fn numbers(&self) -> PageNumbers<'_>;

    /// In tagged output, the structure element the content of `node`
    /// belongs to; `None` for decoration, or without tagging.
    fn owner(&self, _node: &Node) -> Option<crate::tag::StructId> {
        None
    }

    /// In tagged output, the structure element of the link annotation of
    /// box `node`.
    fn link_owner(&self, _node: &Node) -> Option<crate::tag::StructId> {
        None
    }

    /// Whether the output is tagged.
    fn tagged(&self) -> bool {
        false
    }

    /// In tagged output, whether element `id` is a figure, which says
    /// where it is on the page.
    fn is_figure(&self, _id: crate::tag::StructId) -> bool {
        false
    }
}

/// Which part of a flow to paint.
#[derive(Clone, Copy)]
pub(crate) enum FlowPart<'p> {
    /// Everything, unpaginated (headers, footers).
    All,
    /// Page `page` of a paginated flow, clipped to `band` (page
    /// coordinates), with its fixed nodes, which are not clipped.
    Page {
        placement: &'p Placement,
        page: u32,
        band: Rect,
    },
}

/// Paints part of `tree`. `dx`/`dy` translate flow (or paged) coordinates
/// to page coordinates. The boxes of elements with `debug` (of all, with
/// `debug.all`) go to `debug`.
pub(crate) fn paint_flow(
    tree: &Tree<'_>,
    part: FlowPart<'_>,
    dx: f32,
    dy: f32,
    content: &mut dyn ContentPainter,
    ops: &mut Vec<Op>,
    debug: &mut DebugBoxes,
) {
    let (mode, band) = match part {
        FlowPart::All => (Mode::Unpaged, None),
        FlowPart::Page {
            placement,
            page,
            band,
        } => {
            let frames = &placement.frames;
            let mode = Mode::Paged {
                placement,
                frames,
                page,
            };
            (mode, Some(band))
        }
    };
    let mut p = BoxPainter {
        tree,
        mode,
        dx,
        dy,
        opacity: 1.0,
        ctm: None,
        states: Vec::new(),
        band,
        window: mode.window(),
        cut: false,
        content,
        ops,
        debug,
    };
    if let Some(band) = band {
        p.save();
        p.state(Op::ClipRect(band));
    }
    p.children(0);
    if band.is_some() {
        p.restore();
    }
}

/// How the nodes of a flow map onto the page being painted.
#[derive(Clone, Copy)]
enum Mode<'p> {
    /// Unpaginated (headers, footers, overlays): every node, unshifted.
    Unpaged,
    /// Page `page` of a paginated flow: the nodes on it, shifted into paged
    /// space, and its fixed nodes (in [`Mode::Fixed`]) where they are in
    /// paint order.
    /// Inside a box with columns, `page` is one of them, and `frames` are
    /// its columns.
    Paged {
        placement: &'p Placement,
        frames: &'p Frames,
        page: u32,
    },
    /// A fixed node of a paginated flow, repeated on page `page`: shifted
    /// as on its first page, and not cut to the page.
    Fixed { placement: &'p Placement, page: u32 },
    /// The header rows of a table, repeated at `shift` (paged space),
    /// ignoring pagination.
    Header {
        placement: &'p Placement,
        shift: f32,
    },
}

impl<'p> Mode<'p> {
    /// The placement and page of a paginated flow.
    fn paged(self) -> Option<(&'p Placement, u32)> {
        match self {
            Mode::Paged {
                placement, page, ..
            }
            | Mode::Fixed { placement, page } => Some((placement, page)),
            Mode::Unpaged | Mode::Header { .. } => None,
        }
    }

    /// Whether node `i` is on this page (fixed nodes aside).
    fn shows(self, i: NodeIdx) -> bool {
        match self {
            Mode::Paged {
                placement, page, ..
            } => placement.on_page(i, page),
            _ => true,
        }
    }

    /// Whether node `i` holds a fixed node painted on this page even when
    /// `i` is not on it.
    fn holds_fixed(self, i: NodeIdx) -> bool {
        match self {
            Mode::Paged { placement, .. } => placement.holds_fixed(i),
            _ => false,
        }
    }

    /// Paged y range shown on this page (`None`: everything).
    fn window(self) -> Option<PageWindow> {
        match self {
            Mode::Paged { frames, page, .. } => Some(frames.window(page)),
            _ => None,
        }
    }

    /// Shift of node `i` into paged space, and its growth from being split
    /// across pages.
    fn shifts(self, i: NodeIdx) -> (f32, f32) {
        match self {
            Mode::Unpaged => (0.0, 0.0),
            Mode::Paged { placement, .. } | Mode::Fixed { placement, .. } => {
                (placement.shift(i), placement.growth(i))
            }
            Mode::Header { shift, .. } => (shift, 0.0),
        }
    }

    /// Per-line shifts of a split paragraph `i` (empty: use its shift).
    fn line_shifts(self, i: NodeIdx) -> &'p [f32] {
        match self.paged() {
            Some((pl, _)) => pl.line_shifts(i),
            None => &[],
        }
    }
}

/// A part of a box split across pages, with its own padding and border.
struct ClonedPart {
    /// Page top, and height.
    y: f32,
    h: f32,
    /// The paged y range its content is in.
    inner: PageWindow,
}

struct BoxPainter<'t, 'a, 'c, 'p> {
    tree: &'t Tree<'a>,
    mode: Mode<'p>,
    dx: f32,
    dy: f32,
    /// Cumulative opacity of the ancestors.
    opacity: f32,
    /// Transform in effect (`None`: identity), for `debug` outlines.
    ctm: Option<[f32; 6]>,
    /// Per graphics state saved and not yet restored, the ops that set it
    /// up (the band clip, the opacity, transform and clip of the
    /// ancestors): a fixed node of a paged flow is painted without them.
    states: Vec<Vec<Op>>,
    /// The band clip set up in the first of `states`.
    band: Option<Rect>,
    /// The paged y range shown, inside the boxes around that repeat their
    /// padding and the columns (`None` in an unpaged mode).
    window: Option<PageWindow>,
    /// `window` is narrower than what the page is clipped to: a box that
    /// goes past it is clipped to it.
    cut: bool,
    content: &'c mut dyn ContentPainter,
    ops: &'c mut Vec<Op>,
    debug: &'c mut DebugBoxes,
}

impl<'p> BoxPainter<'_, '_, '_, 'p> {
    fn node(&mut self, i: NodeIdx) {
        let ln = &self.tree.nodes[i as usize];
        let Some(node) = ln.node() else {
            if !self.mode.shows(i) {
                self.fixed_inside(i);
                return;
            }
            let debug = match ln.part {
                Part::Row(r) => r.debug,
                Part::Cell(c) => c.debug,
                _ => false,
            };
            if debug || self.debug.all {
                let (shift, extra) = self.mode.shifts(i);
                self.outline(&ln.geo, shift, extra, self.window, None);
            }
            for c in self.children_shown(i) {
                self.node(c);
            }
            return;
        };
        if node.brk.fixed && matches!(self.mode, Mode::Paged { .. }) {
            self.fixed(i);
            return;
        }
        let s = &node.style;
        if self.hidden(node) {
            return;
        }
        if !self.mode.shows(i) {
            self.fixed_inside(i);
            return;
        }
        let window = self.window;
        let g = ln.geo;
        let (shift, extra) = self.mode.shifts(i);
        let (x, y, w, h) = (g.x + self.dx, g.y + shift + self.dy, g.w, g.h + extra);
        let own = s.is_transformed().then(|| box_transform(s, x, y, w, h));
        let (outer_window, outer_cut) = (self.window, self.cut);
        let cloned = match (self.mode, window) {
            (Mode::Paged { placement, .. }, Some(win)) if placement.cloned.contains(&i) => {
                Some(self.cloned_part(win, &g, y, h))
            }
            _ => None,
        };
        let past_window = window.filter(|win| {
            let (first, last) = (win.top + self.dy, win.bottom + self.dy);
            self.cut && cloned.is_none() && (y < first - PAGED_EPS || y + h > last + PAGED_EPS)
        });
        let outlined = (node.debug || self.debug.all).then_some(self.debug.boxes.len());
        if outlined.is_some() {
            self.outline(&g, shift, extra, window, own);
        }
        let (top, bottom) = match window {
            Some(win) => win.clip(y, y + h, self.dy),
            None => (y, y + h),
        };
        if let Some(target) = &node.link {
            if bottom > top && w > 0.0 {
                let link = Op::Link {
                    rect: super::grown(
                        Rect::new(x, top, w, bottom - top),
                        node.link_slop.as_deref(),
                    ),
                    target: target.clone(),
                    label: self
                        .content
                        .tagged()
                        .then(|| crate::tag::LinkText::of(node).finish())
                        .flatten(),
                    owner: self.content.link_owner(node),
                };
                match own {
                    Some(m) => {
                        self.ops
                            .extend([Op::Save, Op::Transform(m), link, Op::Restore]);
                    }
                    None => self.ops.push(link),
                }
            }
        }

        let opacity = s.opacity.unwrap_or(1.0);
        if opacity <= 0.0 {
            return;
        }
        let clip = s.overflow == Some(Overflow::Hidden);
        let saved = opacity < 1.0 || own.is_some() || clip || past_window.is_some();
        let outer_opacity = self.opacity;
        let outer_ctm = self.ctm;
        if saved {
            self.save();
        }
        if let Some(win) = past_window {
            let (x, w) = self.band.map_or((x, w), |b| (b.x, b.w));
            let rect = Rect::new(x, win.top + self.dy, w, win.bottom - win.top);
            self.state(Op::ClipRect(rect));
            self.cut = false;
        }
        if opacity < 1.0 {
            self.opacity *= opacity;
            self.state(Op::SetOpacity(self.opacity));
        }
        if let Some(m) = own {
            self.state(Op::Transform(m));
            self.ctm = Some(self.ctm.map_or(m, |c| mul(c, m)));
        }

        let tag = match self.mode {
            Mode::Header { .. } => None,
            _ => self.content.owner(node),
        };
        let own_tag = tag.filter(|_| matches!(node.kind, NodeKind::Box { .. }));
        if let Some(id) = own_tag {
            self.ops.push(Op::Tag(id));
        }
        if let Some(id) = tag.filter(|&id| self.content.is_figure(id)) {
            if bottom > top {
                self.ops.push(Op::FigureArea {
                    owner: id,
                    rect: Rect::new(x, top, w, bottom - top),
                });
            }
        }
        let (y, h) = cloned.as_ref().map_or((y, h), |part| (part.y, part.h));
        let border_box = Rect::new(x, y, w, h);
        let radii = radii(s, w, h);
        let padding_box = border_box.inset(g.border);
        let inner = inset_radii(&radii, g.border);
        let shadows = s.box_shadow.as_deref().unwrap_or_default();
        let gradient = s.background_gradient.as_deref();
        if !shadows.is_empty() {
            let opaque = self.opacity >= 1.0
                && (s.background_color.is_some_and(|c| c[3] >= 1.0)
                    || gradient.is_some_and(effects::is_opaque));
            let (from, to) = effects::shadow_extent(shadows, border_box);
            let past = self.band.is_some_and(|band| {
                let (first, last) = (band.y, band.y + band.h);
                let within = y >= first - PAGED_EPS && y + h <= last + PAGED_EPS;
                within && (self.ctm.is_some() || from < first || to > last)
            });
            if past {
                self.reopen(1);
            }
            effects::outer_shadows(self.ops, self.opacity, shadows, border_box, &radii, opaque);
            if past {
                self.reopen(0);
            }
        }
        if let Some(bg) = s.background_color.filter(|c| c[3] > 0.0) {
            self.fill(rounded_rect(border_box, &radii), bg);
        }
        if let Some(gradient) = gradient {
            let path = rounded_rect(border_box, &radii);
            effects::gradient(
                self.ops,
                self.opacity,
                (path, border_box),
                padding_box,
                gradient,
            );
        }
        if node.background_image.is_some() {
            self.content.background(node, padding_box, &inner, self.ops);
        }
        effects::inset_shadows(self.ops, self.opacity, shadows, padding_box, &inner);
        self.borders(s, g.border, border_box, &radii);
        if own_tag.is_some() {
            self.ops.push(Op::EndTag);
        }

        if clip {
            self.state(Op::ClipPath {
                path: rounded_rect(padding_box, &inner),
                rule: FillRule::NonZero,
            });
        }

        if let Some(part) = &cloned {
            self.window = Some(part.inner);
            self.cut = true;
        }
        let table = self.tree.tables.get(&i).cloned();
        if let Some(t) = &table {
            self.table_body(i, &g, t);
        }

        let ctx = ContentCtx {
            dx: self.dx,
            dy: self.dy,
            shift,
            line_shifts: self.mode.line_shifts(i),
            window: self.window,
            opacity: self.opacity,
            line_boxes: self.tree.wraps.get(&i).map(|b| &**b),
            ctm: self.ctm,
            tag,
        };
        if let Some(id) = tag {
            self.ops.push(Op::Tag(id));
        }
        match outlined.and_then(|k| self.debug.boxes.get_mut(k)) {
            Some(b) => self
                .content
                .paint_outlined(node, &g, &ctx, self.ops, &mut b.lines),
            None => self.content.paint(node, &g, &ctx, self.ops),
        }
        if tag.is_some() {
            self.ops.push(Op::EndTag);
        }
        if let Some((columns, down)) = self.placed_columns(i) {
            self.columns(i, columns, down);
        } else {
            self.children(i);
        }
        if let Some(t) = &table {
            self.repeat_header(i, &g, t);
        }
        (self.window, self.cut) = (outer_window, outer_cut);

        if saved {
            self.restore();
        }
        self.opacity = outer_opacity;
        self.ctm = outer_ctm;
    }

    /// Paints the children of box `i`.
    fn children(&mut self, i: NodeIdx) {
        let shown = self.children_shown(i);
        let tree = self.tree;
        if shown == tree.nodes[i as usize].children && reordered(tree, i) {
            for c in paint_order(tree, i) {
                self.node(c);
            }
        } else {
            for c in shown {
                self.node(c);
            }
        }
    }

    /// The children of node `i` to look for what this page shows in: those
    /// left out show nothing.
    fn children_shown(&self, i: NodeIdx) -> Range<NodeIdx> {
        match self.mode {
            Mode::Paged {
                placement, page, ..
            } => placement.children_on(self.tree, i, page),
            _ => self.tree.nodes[i as usize].children.clone(),
        }
    }

    /// The part of box `i` shown in `win`, of a box split across pages whose
    /// parts each have their own padding and border. The box is `g`, and
    /// `h` high from page `y`.
    fn cloned_part(&self, win: PageWindow, g: &Geometry, y: f32, h: f32) -> ClonedPart {
        let (first, last) = (win.top + self.dy, win.bottom + self.dy);
        let (above, below) = (y < first - PAGED_EPS, y + h > last + PAGED_EPS);
        let top = if above { first } else { y };
        let bottom = if below { last } else { y + h };
        let mut inner = win;
        if above {
            inner.top += g.border.top + g.padding.top;
        }
        if below {
            inner.bottom -= g.border.bottom + g.padding.bottom;
        }
        ClonedPart {
            y: top,
            h: (bottom - top).max(0.0),
            inner,
        }
    }

    /// Where the columns of box `i` are, when it has columns, and how much
    /// lower than there it is painted.
    fn placed_columns(&self, i: NodeIdx) -> Option<(&'p PlacedColumns, f32)> {
        let (pl, down) = match self.mode {
            Mode::Unpaged => return None,
            Mode::Paged { placement, .. } | Mode::Fixed { placement, .. } => (placement, 0.0),
            Mode::Header { placement, shift } => (placement, shift - placement.shift(i)),
        };
        Some((pl.columns.get(&i)?, down))
    }

    /// Paints the children of box `i` in its `columns`, `down` lower than
    /// they are, and the lines between them.
    fn columns(&mut self, i: NodeIdx, columns: &'p PlacedColumns, down: f32) {
        let (Mode::Paged { placement, .. }
        | Mode::Fixed { placement, .. }
        | Mode::Header { placement, .. }) = self.mode
        else {
            return;
        };
        let tree = self.tree;
        let ln = &tree.nodes[i as usize];
        let gap = tree.columns.get(&i).map_or(0.0, |c| c.gap);
        let left = ln.geo.content_box().x;
        let outer = (self.mode, self.dx, self.dy, self.window, self.cut);
        let children = paint_order(tree, i);
        for (f, column) in columns.shown.iter().enumerate() {
            let y = column.y + down;
            if outer.3.is_some_and(|win| win.hides(y, column.h)) {
                continue;
            }
            let right = column.index as f32 * columns.step;
            if let Some(rule) = ln.style().column_rule.as_deref() {
                if column.index > 0 && rule.width > 0.0 {
                    let x = left + self.dx + right - f32::midpoint(gap, rule.width);
                    let band = Rect::new(x, y + self.dy, rule.width, column.h);
                    let color = rule.color.unwrap_or(BLACK);
                    match rule.style.unwrap_or(BorderStyle::Solid) {
                        BorderStyle::Solid => self.fill(rounded_rect(band, &NO_RADII), color),
                        style => self.dashed_edge(band, color, style, false),
                    }
                }
            }
            let f = f as u32;
            let top = columns.frames.top(f);
            let mut window = columns.frames.window(f);
            if let Some(win) = outer.3 {
                window.top = window.top.max(win.top - y + top);
                window.bottom = window.bottom.min(win.bottom - y + top);
            }
            self.mode = Mode::Paged {
                placement,
                frames: &columns.frames,
                page: f,
            };
            self.dx += right;
            self.dy += y - top;
            (self.window, self.cut) = (Some(window), true);
            for &c in &children {
                self.node(c);
            }
            (self.mode, self.dx, self.dy, self.window, self.cut) = outer;
        }
    }

    /// Saves the graphics state, for [`BoxPainter::state`] ops.
    fn save(&mut self) {
        self.ops.push(Op::Save);
        self.states.push(Vec::new());
    }

    /// Sets up part of the graphics state saved last.
    fn state(&mut self, op: Op) {
        if let Some(s) = self.states.last_mut() {
            s.push(op.clone());
        }
        self.ops.push(op);
    }

    fn restore(&mut self) {
        self.ops.push(Op::Restore);
        self.states.pop();
    }

    /// Closes the graphics states saved and opens them again without the
    /// first `skip`, which stay open but empty: the first of a paged flow
    /// is its band clip, past which the shadow of a box on the page goes.
    fn reopen(&mut self, skip: usize) {
        self.ops.extend(self.states.iter().map(|_| Op::Restore));
        for (k, s) in self.states.iter().enumerate() {
            self.ops.push(Op::Save);
            if k >= skip {
                self.ops.extend(s.iter().cloned());
            }
        }
    }

    /// Paints fixed node `i` of a paged flow, where it is in paint order:
    /// at its place on its first page, without the band clip and the
    /// opacity, transform and clip of its ancestors, which are set up
    /// again after it.
    fn fixed(&mut self, i: NodeIdx) {
        let Mode::Paged {
            placement, page, ..
        } = self.mode
        else {
            return;
        };
        let states = std::mem::take(&mut self.states);
        let band = self.band.take();
        self.ops.extend(states.iter().map(|_| Op::Restore));
        let outer = (self.mode, self.dy, self.opacity, self.ctm);
        let (window, cut) = (self.window.take(), std::mem::take(&mut self.cut));
        self.mode = Mode::Fixed { placement, page };
        let first = placement.first_page(i);
        self.dy += (page as f32 - first as f32) * placement.page_h;
        (self.opacity, self.ctm) = (1.0, None);
        let k = self.debug.boxes.len();
        self.node(i);
        let fixed: Vec<DebugBox> = self.debug.boxes.drain(k..).collect();
        self.debug.fixed.extend(fixed);
        (self.mode, self.dy, self.opacity, self.ctm) = outer;
        (self.window, self.cut) = (window, cut);
        for s in &states {
            self.ops.push(Op::Save);
            self.ops.extend(s.iter().cloned());
        }
        self.states = states;
        self.band = band;
    }

    /// Paints the fixed nodes inside node `i` of a paged flow, which is not
    /// on this page (they are on every page), unless `i` or a node between
    /// them leaves them out: `display: none`, `opacity: 0`, or `pages`
    /// without this page.
    fn fixed_inside(&mut self, i: NodeIdx) {
        if !self.mode.holds_fixed(i) {
            return;
        }
        let tree = self.tree;
        let left_out = tree.nodes[i as usize]
            .node()
            .is_some_and(|n| self.hidden(n) || n.style.opacity.unwrap_or(1.0) <= 0.0);
        if left_out {
            return;
        }
        for c in paint_order(tree, i) {
            let fixed = tree.nodes[c as usize].node().is_some_and(|n| n.brk.fixed);
            if fixed {
                self.node(c);
            } else {
                self.fixed_inside(c);
            }
        }
    }

    /// Whether node `n` is left out of this page with everything inside
    /// it, its fixed nodes too: `display: none`, or `pages` without this
    /// page.
    fn hidden(&self, n: &Node) -> bool {
        n.style.display == Some(Display::None)
            || n.pages.as_ref().is_some_and(|f| {
                let p = self.content.numbers();
                !f.shows(p.current, p.total)
            })
    }

    /// Records the boxes of a node for its `debug` outline. `window` is the
    /// paged range shown on this page; `own` the node's own transform.
    fn outline(
        &mut self,
        g: &Geometry,
        shift: f32,
        extra: f32,
        window: Option<PageWindow>,
        own: Option<[f32; 6]>,
    ) {
        let y = g.y + shift + self.dy;
        let bottom = y + g.h + extra;
        let ctm = match (self.ctm, own) {
            (Some(c), Some(m)) => Some(mul(c, m)),
            (c, m) => c.or(m),
        };
        self.debug.boxes.push(DebugBox {
            rect: Rect::new(g.x + self.dx, y, g.w, g.h + extra),
            border: g.border,
            padding: g.padding,
            margin: g.margin,
            size: [g.w, g.h],
            shown: match window {
                Some(win) => win.clip(y, bottom, self.dy),
                None => (y, bottom),
            },
            ctm,
            lines: Vec::new(),
        });
    }

    /// Row and cell backgrounds and collapsed borders of the rows on this
    /// page (or of the header rows, when repeating them).
    fn table_body(&mut self, i: NodeIdx, g: &Geometry, t: &TableLayout) {
        let rows = self.tree.nodes[i as usize].children.clone();
        let n = rows.len();
        let row = |r: usize| rows.start + r as NodeIdx;
        let mode = self.mode;
        let header_pass = matches!(mode, Mode::Header { .. });
        let range = if header_pass {
            0..t.header_rows
        } else {
            let on = self.children_shown(i);
            (on.start - rows.start) as usize..(on.end - rows.start) as usize
        };
        let in_page = |r: usize| range.contains(&r) && mode.shows(row(r));
        let lo = range.clone().find(|&r| in_page(r)).unwrap_or(n);
        let hi = range
            .clone()
            .rev()
            .find(|&r| in_page(r))
            .map_or(lo, |r| r + 1);
        let visible = |r: usize| r >= lo && r < hi && in_page(r);
        let shift = |r: usize| mode.shifts(row(r)).0;
        let extra = |r: usize| mode.shifts(row(r)).1;
        let bshift = |r: usize| shift(r) + extra(r);
        let Rect { x: cx, y: cy, .. } = g.content_box();
        let (ox, oy) = (cx + self.dx, cy + self.dy);

        let mut fills: Vec<(Rect, Color, BorderStyle, bool)> = Vec::new();
        let first_cell = t.cells.partition_point(|c| c.row < lo);
        if t.separate {
            let cells: Vec<usize> = (first_cell..t.cells.len())
                .take_while(|&k| t.cells[k].row < hi)
                .filter(|&k| visible(t.cells[k].row))
                .collect();
            self.separate_cells(t, rows.start, &cells, ox, oy);
            return;
        }
        for r in lo..hi {
            if !visible(r) {
                continue;
            }
            if let Part::Row(row) = self.tree.nodes[row(r) as usize].part {
                if let Some(bg) = row.style.background_color.filter(|c| c[3] > 0.0) {
                    let y = oy + t.row_y[r] + shift(r);
                    let rect = Rect::new(ox, y, t.width, t.row_h[r] + extra(r));
                    fills.push((rect, bg, BorderStyle::Solid, true));
                }
            }
        }
        for cell in t.cells[first_cell..].iter().take_while(|c| c.row < hi) {
            if !visible(cell.row) {
                continue;
            }
            let style = self.tree.nodes[cell.idx as usize].style();
            if let Some(bg) = style.background_color.filter(|c| c[3] > 0.0) {
                let rect = Rect::new(
                    ox + cell.x,
                    oy + cell.y + shift(cell.row),
                    cell.w,
                    cell.h + extra(cell.row),
                );
                fills.push((rect, bg, BorderStyle::Solid, true));
            }
        }

        let repeating_header = t.header_rows > 0 && !header_pass;
        let first_h = t.h_edges.partition_point(|e| e.line < lo);
        for e in t.h_edges[first_h..].iter().take_while(|e| e.line <= hi) {
            let (x, w) = (ox + t.col_x[e.col], t.col_w[e.col]);
            let band = |y: f32| (Rect::new(x, y, w, e.width), e.color, e.style, true);
            let l = e.line;
            if l == 0 {
                if visible(0) {
                    fills.push(band(oy + shift(0)));
                }
            } else if l == n {
                if visible(n - 1) {
                    let bottom = oy + t.row_y[n - 1] + t.row_h[n - 1];
                    fills.push(band(bottom - e.width + bshift(n - 1)));
                }
            } else if (bshift(l - 1) - shift(l)).abs() < SHIFT_EPS {
                if visible(l - 1) || visible(l) {
                    fills.push(band(oy + t.row_y[l] - e.width / 2.0 + shift(l)));
                }
            } else {
                if visible(l - 1) {
                    fills.push(band(oy + t.row_y[l] - e.width + bshift(l - 1)));
                }
                if visible(l) && !(repeating_header && l > t.header_rows) {
                    fills.push(band(oy + t.row_y[l] + shift(l)));
                }
            }
        }
        let first_v = t.v_edges.partition_point(|e| e.row < lo);
        for e in t.v_edges[first_v..].iter().take_while(|e| e.row < hi) {
            if !visible(e.row) {
                continue;
            }
            let lx = if e.line < t.col_x.len() {
                t.col_x[e.line]
            } else {
                t.width
            };
            let x = if e.line == 0 {
                lx
            } else if e.line == t.col_x.len() {
                lx - e.width
            } else {
                lx - e.width / 2.0
            };
            let h: f32 = t.row_h[e.row..e.row + e.rows].iter().sum::<f32>()
                + (e.row..e.row + e.rows).map(extra).sum::<f32>();
            let y = oy + t.row_y[e.row] + shift(e.row);
            fills.push((Rect::new(ox + x, y, e.width, h), e.color, e.style, false));
        }
        for (rect, color, style, horizontal) in fills {
            if style == BorderStyle::Solid {
                self.fill(rounded_rect(rect, &NO_RADII), color);
            } else {
                self.dashed_edge(rect, color, style, horizontal);
            }
        }
    }

    /// A dashed or dotted collapsed edge: stroked along the middle of its
    /// band, clipped to the band so dots do not poke out of the table.
    fn dashed_edge(&mut self, band: Rect, color: Color, style: BorderStyle, horizontal: bool) {
        let Rect { x, y, w, h } = band;
        let (path, width) = if horizontal {
            (line(x, y + h / 2.0, x + w, y + h / 2.0), h)
        } else {
            (line(x + w / 2.0, y, x + w / 2.0, y + h), w)
        };
        self.ops.push(Op::Save);
        self.ops.push(Op::ClipPath {
            path: rounded_rect(band, &NO_RADII),
            rule: FillRule::NonZero,
        });
        self.stroke(path, color, width, style);
        self.ops.push(Op::Restore);
    }

    /// Separate borders: each visible cell paints the row background, its
    /// own background and its own borders, with its `borderRadius`.
    /// `cells`: the visible cells, as indices into `t.cells`, in the rows
    /// from node `first_row` on.
    fn separate_cells(
        &mut self,
        t: &TableLayout,
        first_row: NodeIdx,
        cells: &[usize],
        ox: f32,
        oy: f32,
    ) {
        for &k in cells {
            let cell = &t.cells[k];
            let row = first_row + cell.row as NodeIdx;
            let (shift, extra) = self.mode.shifts(row);
            let style = self.tree.nodes[cell.idx as usize].style();
            let rect = Rect::new(ox + cell.x, oy + cell.y + shift, cell.w, cell.h + extra);
            let radii = radii(style, rect.w, rect.h);
            let row_bg = match self.tree.nodes[row as usize].part {
                Part::Row(row) => row.style.background_color,
                _ => None,
            };
            for bg in [row_bg, style.background_color].into_iter().flatten() {
                if bg[3] > 0.0 {
                    self.fill(rounded_rect(rect, &radii), bg);
                }
            }
            self.borders(style, cell.insets, rect, &radii);
        }
    }

    /// On continuation pages, repaints the header rows at the top of the
    /// page (below those of the tables around it), above the first body row
    /// (which pagination pushed down).
    fn repeat_header(&mut self, i: NodeIdx, g: &Geometry, t: &TableLayout) {
        let (pl, frames, page) = match self.mode {
            Mode::Paged {
                placement,
                frames,
                page,
            } => (placement, frames, page),
            Mode::Fixed { placement, page } => (placement, &placement.frames, page),
            Mode::Unpaged | Mode::Header { .. } => return,
        };
        let above = pl.header_above.get(&i).copied().unwrap_or(0.0);
        if !t.repeats_header(above, pl.page_h) {
            return;
        }
        let rows = self.tree.nodes[i as usize].children.clone();
        if pl.on_page(rows.start, page) {
            return;
        }
        let page_top = frames.top(page) + above;
        let body = rows.start + t.header_rows as NodeIdx;
        let on = pl.children_on(self.tree, i, page);
        let Some(fr) = (body.max(on.start)..on.end).find(|&r| pl.on_page(r, page)) else {
            return;
        };
        let Rect { y: cy, .. } = g.content_box();
        let first_top = cy + t.row_y[(fr - rows.start) as usize] + pl.shift(fr);
        let continued = pl.first_page(fr) < page && pl.is_split(fr);
        if !continued && (first_top - (page_top + t.header_height())).abs() > PAGED_EPS {
            return;
        }
        let shift = page_top - (cy + t.row_y[0]);
        let header = Mode::Header {
            placement: pl,
            shift,
        };
        let outer = std::mem::replace(&mut self.mode, header);
        let window = self.window.take();
        self.table_body(i, g, t);
        for r in rows.start..body {
            self.node(r);
        }
        self.mode = outer;
        self.window = window;
    }

    fn fill(&mut self, path: Path, color: Color) {
        self.fill_with(path, color, FillRule::NonZero);
    }

    fn fill_with(&mut self, path: Path, color: Color, rule: FillRule) {
        with_alpha(self.ops, self.opacity, color[3], |ops| {
            ops.push(Op::FillPath { path, color, rule });
        });
    }

    /// Borders of `widths` around the border box `rect`, whose height is
    /// the painted (paged) one: it can exceed the laid-out height when the
    /// box is split across pages.
    fn borders(&mut self, s: &Style, widths: Edges<f32>, rect: Rect, radii: &Radii) {
        let Rect { x, y, w, h } = rect;
        let side_w = widths.to_array();
        if side_w.iter().all(|w| *w <= 0.0) {
            return;
        }
        let colors: [Color; 4] = s.border_color.map_or([BLACK; 4], |c| c.get(BLACK));
        let [bt, br, bb, bl] = side_w;
        let inner_radii = inset_radii(radii, widths);
        let inner = rect.inset(widths);
        let Rect {
            x: ix,
            y: iy,
            w: iw,
            h: ih,
        } = inner;

        let mut ring = rounded_rect(rect, radii);
        ring.segs.extend(rounded_rect(inner, &inner_radii).segs);

        let active: Vec<usize> = (0..4).filter(|&k| side_w[k] > 0.0).collect();
        let same_color = active.windows(2).all(|p| colors[p[0]] == colors[p[1]]);
        let styles = s
            .border_style
            .map_or([BorderStyle::Solid; 4], BorderStyles::sides);
        let mixed = active.windows(2).any(|p| styles[p[0]] != styles[p[1]]);
        let style = styles[active[0]];

        let (r, b) = (x + w, y + h);
        let (ir, ib) = (ix + iw, iy + ih);
        let sides = [
            [(x, y), (r, y), (ir, iy), (ix, iy)],
            [(r, y), (r, b), (ir, ib), (ir, iy)],
            [(r, b), (x, b), (ix, ib), (ir, ib)],
            [(x, b), (x, y), (ix, iy), (ix, ib)],
        ];
        let mid = |k: usize| match k {
            0 => line(x, y + bt / 2.0, r, y + bt / 2.0),
            1 => line(r - br / 2.0, y, r - br / 2.0, b),
            2 => line(r, b - bb / 2.0, x, b - bb / 2.0),
            _ => line(x + bl / 2.0, b, x + bl / 2.0, y),
        };
        let square = crate::paint::shapes::is_square(radii);

        if mixed {
            self.ops.push(Op::Save);
            self.ops.push(Op::ClipPath {
                path: ring,
                rule: FillRule::EvenOdd,
            });
            for &k in &active {
                if styles[k] == BorderStyle::Solid {
                    self.fill(polygon(&sides[k]), colors[k]);
                } else {
                    self.stroke(mid(k), colors[k], side_w[k], styles[k]);
                }
            }
            self.ops.push(Op::Restore);
            return;
        }
        if style == BorderStyle::Solid && same_color && (active.len() == 4 || !square) {
            self.fill_with(ring, colors[active[0]], FillRule::EvenOdd);
            return;
        }
        if style == BorderStyle::Solid && square {
            for &k in &active {
                self.fill(polygon(&sides[k]), colors[k]);
            }
            return;
        }

        self.ops.push(Op::Save);
        self.ops.push(Op::ClipPath {
            path: ring,
            rule: FillRule::EvenOdd,
        });
        if style == BorderStyle::Solid {
            for &k in &active {
                self.fill(polygon(&sides[k]), colors[k]);
            }
        } else {
            let uniform =
                active.len() == 4 && side_w.windows(2).all(|p| p[0] == p[1]) && same_color;
            if uniform && !square {
                let half = bt / 2.0;
                let mid_radii = inset_radii(radii, Edges::all(half));
                let middle = Rect::new(x + half, y + half, w - bt, h - bt);
                let path = rounded_rect(middle, &mid_radii);
                self.stroke(path, colors[0], bt, style);
            } else {
                for &k in &active {
                    self.stroke(mid(k), colors[k], side_w[k], style);
                }
            }
        }
        self.ops.push(Op::Restore);
    }

    fn stroke(&mut self, path: Path, color: Color, width: f32, style: BorderStyle) {
        let dash = match style {
            BorderStyle::Solid => None,
            BorderStyle::Dashed => Some(Dash {
                pattern: [3.0 * width, 3.0 * width],
                round_cap: false,
            }),
            BorderStyle::Dotted => Some(Dash {
                pattern: [0.0, 2.0 * width],
                round_cap: true,
            }),
        };
        with_alpha(self.ops, self.opacity, color[3], |ops| {
            ops.push(Op::StrokePath {
                path,
                color,
                width,
                dash,
            });
        });
    }
}

fn z_index(tree: &Tree<'_>, j: NodeIdx) -> i32 {
    tree.nodes[j as usize]
        .node()
        .and_then(|n| n.style.z_index)
        .unwrap_or(0)
}

/// Whether the children of `i` paint in another order than the
/// document's: one sets a non-zero `zIndex`, or `i` holds floats, which
/// paint after their siblings (see [`paint_order`]).
fn reordered(tree: &Tree<'_>, i: NodeIdx) -> bool {
    tree.holds_floats(i) || tree.children(i).any(|j| z_index(tree, j) != 0)
}

/// The children of `i` in paint order: by `zIndex`, floats after the
/// other children of their `zIndex` (so that a paragraph's background does
/// not cover the float it wraps around), then document order.
fn paint_order(tree: &Tree<'_>, i: NodeIdx) -> Vec<NodeIdx> {
    let mut c: Vec<NodeIdx> = tree.children(i).collect();
    let floats = |j: NodeIdx| {
        tree.nodes[j as usize]
            .node()
            .is_some_and(|n| n.style.floats().is_some())
    };
    c.sort_by_key(|&j| (z_index(tree, j), floats(j)));
    c
}

/// Corner radii of a box from its `borderRadius`.
fn radii(s: &Style, w: f32, h: f32) -> Radii {
    match s.border_radius {
        Some(BorderRadius::Uniform(r)) if r > 0.0 => uniform_radii(r, w, h),
        Some(BorderRadius::Corners(c)) => corner_radii(c.get(), w, h),
        _ => NO_RADII,
    }
}

/// Corner radii of a node's content box: its `borderRadius` inset by the
/// border and padding. Replaced content (images) is clipped to them, as in
/// CSS.
pub(crate) fn content_radii(s: &Style, g: &Geometry) -> Radii {
    let (b, p) = (g.border, g.padding);
    let inset = Edges {
        top: b.top + p.top,
        right: b.right + p.right,
        bottom: b.bottom + p.bottom,
        left: b.left + p.left,
    };
    inset_radii(&radii(s, g.w, g.h), inset)
}

fn rotation(deg: f32) -> [f32; 6] {
    let (sin, cos) = deg.to_radians().sin_cos();
    [cos, sin, -sin, cos, 0.0, 0.0]
}

/// The matrix of `transform` and `transformOrigin` for a border
/// box at `(x, y)` of size `w × h`, in page coordinates.
pub(crate) fn box_transform(s: &Style, x: f32, y: f32, w: f32, h: f32) -> [f32; 6] {
    let [ox, oy] = s
        .transform_origin
        .unwrap_or([LengthPercent::Percent(0.5); 2]);
    let (ox, oy) = (x + ox.resolve(w), y + oy.resolve(h));
    let mut m = [1.0, 0.0, 0.0, 1.0, ox, oy];
    for op in s.transform.iter().flat_map(|t| t.iter()) {
        let t = match *op {
            TransformOp::Translate([tx, ty]) => [1.0, 0.0, 0.0, 1.0, tx.resolve(w), ty.resolve(h)],
            TransformOp::Scale([sx, sy]) => [sx, 0.0, 0.0, sy, 0.0, 0.0],
            TransformOp::Rotate(deg) => rotation(deg),
            TransformOp::Skew([ax, ay]) => [
                1.0,
                ay.to_radians().tan(),
                ax.to_radians().tan(),
                1.0,
                0.0,
                0.0,
            ],
            TransformOp::Matrix(m) => m,
        };
        m = mul(m, t);
    }
    mul(m, [1.0, 0.0, 0.0, 1.0, -ox, -oy])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::apply;

    fn style(json: &str) -> Style {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn scale_keeps_the_centre_fixed() {
        let m = box_transform(
            &style(r#"{"transform":[{"scale":[2,2]}]}"#),
            10.0,
            10.0,
            20.0,
            20.0,
        );
        assert_eq!(apply(m, (20.0, 20.0)), (20.0, 20.0));
        assert_eq!(apply(m, (10.0, 10.0)), (0.0, 0.0));
    }

    #[test]
    fn translate_percent_is_of_the_own_box() {
        let m = box_transform(
            &style(r#"{"transform":[{"translate":["50%",4]}]}"#),
            0.0,
            0.0,
            20.0,
            10.0,
        );
        assert_eq!(apply(m, (0.0, 0.0)), (10.0, 4.0));
    }

    #[test]
    fn functions_apply_right_to_left_like_css() {
        let m = box_transform(
            &style(
                r#"{"transform":[{"translate":[10,0]},{"scale":[2,1]}],"transformOrigin":[0,0]}"#,
            ),
            0.0,
            0.0,
            10.0,
            10.0,
        );
        assert_eq!(apply(m, (1.0, 0.0)), (12.0, 0.0));
    }

    #[test]
    fn rotate_around_top_left_origin() {
        let m = box_transform(
            &style(r#"{"transform":[{"rotate":90}],"transformOrigin":[0,0]}"#),
            0.0,
            0.0,
            10.0,
            10.0,
        );
        let (x, y) = apply(m, (10.0, 0.0));
        assert!(x.abs() < 1e-5 && (y - 10.0).abs() < 1e-5);
    }
}
