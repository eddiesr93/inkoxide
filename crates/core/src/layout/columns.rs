//! Boxes that set their children in columns (`columnCount`,
//! `columnWidth`).
//!
//! The children are laid out as a float container's are (`flow.rs`): one
//! under the other, as wide as a column. Pagination cuts them into columns
//! (`paginate::Paginator::place_columns`), and finds how high the columns
//! are when they are all of the same height ([`Columns::height`]): the
//! layout is then done again with that height. Until then a box is as
//! high as its share of the children.

use super::flow::{self, FlowLayout};
use super::{AvailableSpace, LayoutCtx, NodeIdx, Size, Tree};
use crate::schema::{Display, Style};
use crate::InkoxideError;

/// The columns of a box.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Columns {
    pub count: u32,
    /// Width of a column.
    pub width: f32,
    pub gap: f32,
    /// How high the children are, one under the other.
    pub content: f32,
    /// How high the columns are, when known.
    pub height: Option<f32>,
    /// The children break to more columns than there are, so the box goes
    /// on to the next page.
    pub more: bool,
}

impl Columns {
    /// The columns of a box with style `s` and `w` of room.
    fn of(s: &Style, w: f32) -> Self {
        let gap = s.column_gap.or(s.gap).map_or(0.0, |g| g.resolve(w));
        let fit = s
            .column_width
            .map(|c| ((w + gap) / (c + gap).max(1.0)).floor().max(1.0) as u32);
        let count = match (s.column_count, fit) {
            (Some(n), Some(fit)) => n.min(fit),
            (Some(n), None) | (None, Some(n)) => n,
            (None, None) => 1,
        }
        .clamp(1, MAX_COLUMNS);
        let gaps = gap * (count - 1) as f32;
        Self {
            count,
            width: ((w - gaps) / count as f32).max(0.0),
            gap,
            content: 0.0,
            height: None,
            more: false,
        }
    }

    /// How high the box is: its columns, or before they are known an even
    /// share of the children.
    fn box_height(&self) -> f32 {
        self.height.unwrap_or(self.content / self.count as f32)
    }

    /// How far right of the first column column `k` is.
    pub fn x(&self, k: u32) -> f32 {
        k as f32 * (self.width + self.gap)
    }
}

/// Most columns of a box.
pub(crate) const MAX_COLUMNS: u32 = 100;

/// Whether node `idx` sets its children in columns.
pub(super) fn holds(tree: &Tree<'_>, idx: NodeIdx) -> bool {
    let ln = &tree.nodes[idx as usize];
    let s = ln.style();
    s.columns() && ln.holds_children() && s.display != Some(Display::None)
}

/// Content size of box with columns `idx` in `available` room.
pub(super) fn size(
    ctx: &mut LayoutCtx<'_>,
    tree: &Tree<'_>,
    idx: NodeIdx,
    available: AvailableSpace,
    parent_h: Option<f32>,
) -> Result<Size<f32>, InkoxideError> {
    let s = tree.nodes[idx as usize].style();
    let width = match available {
        AvailableSpace::Definite(w) => w.max(0.0),
        mode => {
            let one = flow::intrinsic_width(ctx, tree, idx, mode, parent_h)?;
            let one = s.column_width.map_or(one, |w| one.max(w));
            let count = s.column_count.unwrap_or(1).clamp(1, MAX_COLUMNS);
            let gap = s.column_gap.or(s.gap).map_or(0.0, |g| g.resolve(0.0));
            one * count as f32 + gap * (count - 1) as f32
        }
    };
    let mut c = Columns::of(s, width);
    c.content = flow::layout(ctx, tree, idx, c.width, None, parent_h, false)?
        .size
        .height;
    know_height(tree, idx, &mut c);
    Ok(Size {
        width,
        height: c.box_height(),
    })
}

/// Gives the columns `c` of box `idx` the height found for them, if they
/// were as many and as wide.
fn know_height(tree: &Tree<'_>, idx: NodeIdx, c: &mut Columns) {
    let Some(known) = tree.columns.get(&idx) else {
        return;
    };
    if known.width.to_bits() == c.width.to_bits() && known.count == c.count {
        (c.height, c.more) = (known.height, known.more);
    }
}

/// Lays out the children of box with columns `idx`, `w` wide inside, one
/// under the other.
pub(super) fn lay_out(
    ctx: &mut LayoutCtx<'_>,
    tree: &mut Tree<'_>,
    idx: NodeIdx,
    w: f32,
    parent_h: Option<f32>,
) -> Result<FlowLayout, InkoxideError> {
    let mut c = Columns::of(tree.nodes[idx as usize].style(), w);
    let fl = flow::layout(ctx, tree, idx, c.width, None, parent_h, true)?;
    c.content = fl.size.height;
    know_height(tree, idx, &mut c);
    tree.columns.insert(idx, c);
    Ok(fl)
}
