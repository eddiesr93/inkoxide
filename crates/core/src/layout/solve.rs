//! Taffy's flexbox and grid algorithms over one subtree, with every size
//! they ask a node for remembered.
//!
//! Taffy keeps the sizes of a node in a few slots, picked by the kind of
//! question (which sides are known, what room there is): two questions of
//! one kind with different numbers take turns in a slot. A box whose
//! parent asks it two such questions asks its own child two each time,
//! and so on down: nested boxes took time exponential in their depth,
//! though each was only ever asked a handful of different questions. The
//! answers here are kept by the whole question, so each is worked out
//! once.
//!
//! A layout is a question too (a grid lays its items out to find their
//! baselines, then again in their cells), but its answer comes with the
//! places of the node's descendants. An answer that is reused leaves
//! those as the last layout worked out put them; the node is laid out
//! once more at the end if that was another one.

use taffy::{
    compute_cached_layout, compute_flexbox_layout, compute_grid_layout, compute_hidden_layout,
    compute_root_layout, AlignItems, AvailableSpace, Cache, CacheTree, CoreStyle, Display,
    FlexWrap, Layout, LayoutFlexboxContainer, LayoutGridContainer, LayoutInput, LayoutOutput,
    LayoutPartialTree, MaybeResolve, NodeId, Position, RequestedAxis, RunMode, Size, SizingMode,
    Style, TraversePartialTree,
};

use super::NodeIdx;
use crate::hash::FastMap;

/// Answers worked out for one subtree before it is refused, besides
/// [`WORK_PER_NODE`] for each of its nodes: a backstop, for questions that
/// do differ at every level (boxes nested with percentages get a new
/// width each, and are asked more of them the deeper they are). Ordinary
/// trees take about ten per node, at any depth.
const BASE_WORK: u64 = 20_000;

/// See [`BASE_WORK`].
const WORK_PER_NODE: u64 = 256;

/// A node of the subtree: its children are the nodes `children`.
pub(super) struct SolveNode {
    pub(super) style: Style,
    pub(super) children: std::ops::Range<usize>,
    /// The tree node a childless node is measured as.
    pub(super) leaf: Option<NodeIdx>,
    /// Whether a childless node measures as wide and as high whatever
    /// height is available to it or known, as text does.
    pub(super) steady: bool,
}

/// Whether `l` is a length, not a part of another nor a keyword.
fn in_points<L: MaybeResolve<Option<f32>, Option<f32>>>(l: L) -> bool {
    l.maybe_resolve(None, |_, _| 0.0).is_some()
}

impl SolveNode {
    /// Whether the size of the node, whose children all are
    /// [steady](Slot::steady), has nothing to do with the heights around
    /// it: no length of it is a part of one, and its items neither wrap
    /// nor line up by their baselines (which takes a layout of each).
    fn keeps_steady(&self) -> bool {
        let s = &self.style;
        let baseline = |a: Option<AlignItems>| a.is_some_and(|a| a == AlignItems::BASELINE);
        s.display == Display::Flex
            && s.position == Position::Relative
            && s.flex_wrap == FlexWrap::NoWrap
            && s.aspect_ratio.is_none()
            && !baseline(s.align_items)
            && !baseline(s.align_self)
            && (s.flex_basis.is_auto() || in_points(s.flex_basis))
            && (s.size.height.is_auto() || in_points(s.size.height))
            && (s.min_size.height.is_auto() || in_points(s.min_size.height))
            && (s.max_size.height.is_auto() || in_points(s.max_size.height))
            && in_points(s.gap.height)
    }
}

struct Slot {
    node: SolveNode,
    cache: Cache,
    layout: Layout,
    /// The layout its descendants are placed by: the last worked out.
    placed: Option<Asked>,
    /// The layout it was last asked for, when the answer was reused.
    wanted: Option<LayoutInput>,
    /// The last of its answers in [`Answers::listed`], and how many of
    /// them are there.
    last: Option<u32>,
    listed: u32,
    /// Whether how wide and how high it is has nothing to do with the
    /// heights around it ([`Asked::of_steady`]). Its sizes are only kept in
    /// [`Answers`], which know more of them alike than `cache` does.
    steady: bool,
}

/// Most answers of a node that are looked through in turn. Ordinary nodes
/// are asked some ten questions; those with more have the rest hashed, so
/// that no document makes the search long.
const LISTED: u32 = 16;

/// The answers worked out for the nodes of a subtree.
#[derive(Default)]
struct Answers {
    /// The first [`LISTED`] of each node, with the one before it of the
    /// same node.
    listed: Vec<(Asked, LayoutOutput, Option<u32>)>,
    /// The others.
    hashed: FastMap<Asked, LayoutOutput>,
}

impl Answers {
    fn get(&self, slot: &Slot, asked: &Asked) -> Option<LayoutOutput> {
        let mut next = slot.last;
        while let Some(k) = next {
            let (a, out, before) = &self.listed[k as usize];
            if a == asked {
                return Some(*out);
            }
            next = *before;
        }
        if slot.listed < LISTED {
            return None;
        }
        self.hashed.get(asked).copied()
    }

    /// Keeps the answer to a question that has none.
    fn insert(&mut self, slot: &mut Slot, asked: Asked, out: LayoutOutput) {
        if slot.listed == LISTED {
            self.hashed.insert(asked, out);
            return;
        }
        let k = u32::try_from(self.listed.len()).unwrap_or(u32::MAX);
        self.listed.push((asked, out, slot.last));
        slot.last = Some(k);
        slot.listed += 1;
    }
}

/// A question about a node: every part of a [`LayoutInput`] that computes
/// a size or lays the node out. The lengths are the bits of their floats,
/// two to a word, with what tells a length that is not set apart in `kind`.
#[derive(Clone, Copy, PartialEq, Eq)]
struct Asked {
    /// The node, and a bit or two for each part that is no length.
    kind: u64,
    known: u64,
    parent: u64,
    available: u64,
}

impl std::hash::Hash for Asked {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        state.write_u64(self.kind);
        state.write_u64(self.known);
        state.write_u64(self.parent);
        state.write_u64(self.available);
    }
}

impl Asked {
    fn new(node: usize, i: &LayoutInput) -> Self {
        let mut kind = node as u64;
        let mut note = |bits: u32, v: u64| kind = (kind << bits) | v;
        note(1, u64::from(i.run_mode == RunMode::PerformLayout));
        note(1, u64::from(i.sizing_mode == SizingMode::ContentSize));
        note(
            2,
            match i.axis {
                RequestedAxis::Horizontal => 0,
                RequestedAxis::Vertical => 1,
                RequestedAxis::Both => 2,
            },
        );
        note(1, u64::from(i.known_dimensions_are_definite.width));
        note(1, u64::from(i.known_dimensions_are_definite.height));
        note(1, u64::from(i.vertical_margins_are_collapsible.start));
        note(1, u64::from(i.vertical_margins_are_collapsible.end));
        let mut lengths = |s: Size<Option<f32>>| {
            let mut bits = |v: Option<f32>| {
                note(1, u64::from(v.is_some()));
                u64::from(v.map_or(0, f32::to_bits))
            };
            bits(s.width) << 32 | bits(s.height)
        };
        let known = lengths(i.known_dimensions);
        let parent = lengths(i.parent_size);
        let mut space = |a: AvailableSpace| {
            let (mode, v) = match a {
                AvailableSpace::Definite(v) => (0, v.to_bits()),
                AvailableSpace::MinContent => (1, 0),
                AvailableSpace::MaxContent => (2, 0),
            };
            note(2, mode);
            u64::from(v)
        };
        let available = space(i.available_space.width) << 32 | space(i.available_space.height);
        Self {
            kind,
            known,
            parent,
            available,
        }
    }
}

impl Asked {
    /// The question `i` about a [steady](Slot::steady) node, without the
    /// parts that do not change the answer: Taffy asks each node for its
    /// width and height again for every height it tries around it.
    ///
    /// Its width depends on no height at all. The width of a column is
    /// that of its widest item, and the width of a row comes from those of
    /// its items; heights only go down to theirs, and a leaf's does not
    /// depend on them. Its height, for a width, depends only on whether
    /// the height available is a length: a row is as high as its highest
    /// item, but Taffy sums the heights of a column's items in one way for
    /// a length and in another for a min-content or max-content size, which
    /// may round differently. The size of a leaf is measured, without that
    /// distinction. In either case the other side of the answer is not
    /// read: Taffy itself reuses it for any height.
    fn of_steady(node: usize, leaf: bool, i: &LayoutInput) -> Self {
        let mut i = *i;
        if i.run_mode != RunMode::ComputeSize {
            return Self::new(node, &i);
        }
        match i.axis {
            RequestedAxis::Horizontal => {
                i.known_dimensions.height = None;
                i.available_space.height = AvailableSpace::MaxContent;
            }
            RequestedAxis::Vertical if i.known_dimensions.height.is_none() => {
                i.available_space.height = match i.available_space.height {
                    AvailableSpace::Definite(_) if !leaf => AvailableSpace::Definite(0.0),
                    _ => AvailableSpace::MaxContent,
                };
            }
            _ => return Self::new(node, &i),
        }
        i.parent_size.height = None;
        i.known_dimensions_are_definite.height = true;
        i.known_dimensions_are_definite.width |= leaf || i.known_dimensions.width.is_none();
        Self::new(node, &i)
    }
}

/// The subtree being laid out; `measure` lays out a childless node.
struct Solve<F> {
    slots: Vec<Slot>,
    measure: F,
    /// The answers worked out.
    answers: Answers,
    /// Answers worked out, and the most there may be.
    work: u64,
    budget: u64,
}

/// Lays `nodes` out, the first of them the root, in `available`: the
/// layout of each, in order, relative to its parent. `None` for a subtree
/// that takes more work than any real one.
pub(super) fn solve<F>(
    nodes: Vec<SolveNode>,
    available: Size<AvailableSpace>,
    measure: F,
) -> Option<Vec<Layout>>
where
    F: FnMut(LayoutInput, Option<NodeIdx>, &Style) -> LayoutOutput,
{
    let budget = BASE_WORK.saturating_add(WORK_PER_NODE.saturating_mul(nodes.len() as u64));
    let mut slots: Vec<Slot> = nodes
        .into_iter()
        .map(|node| Slot {
            node,
            cache: Cache::new(),
            layout: Layout::new(),
            placed: None,
            wanted: None,
            last: None,
            listed: 0,
            steady: false,
        })
        .collect();
    for k in (0..slots.len()).rev() {
        let node = &slots[k].node;
        let items = &slots[node.children.clone()];
        slots[k].steady = node.keeps_steady()
            && if items.is_empty() {
                node.steady
            } else {
                items.iter().all(|s| s.steady)
            };
    }
    let mut solve = Solve {
        answers: Answers {
            listed: Vec::with_capacity(slots.len() * 8),
            hashed: FastMap::default(),
        },
        slots,
        measure,
        work: 0,
        budget,
    };
    compute_root_layout(&mut solve, NodeId::from(0usize), available);
    solve.place();
    (solve.work <= solve.budget).then(|| solve.slots.into_iter().map(|s| s.layout).collect())
}

impl<F> Solve<F>
where
    F: FnMut(LayoutInput, Option<NodeIdx>, &Style) -> LayoutOutput,
{
    /// Lays node `id` out with the algorithm of its `display`, as
    /// `TaffyTree` does.
    fn compute(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        self.work += 1;
        let slot = &self.slots[usize::from(id)];
        match (slot.node.style.display, slot.node.children.is_empty()) {
            (Display::None, _) => compute_hidden_layout(self, id),
            (Display::Flex, false) => compute_flexbox_layout(self, id, inputs),
            (Display::Grid, false) => compute_grid_layout(self, id, inputs),
            (_, true) => (self.measure)(inputs, slot.node.leaf, &slot.node.style),
        }
    }

    /// Lays out again each node whose descendants another layout placed
    /// than the one it was last asked for: parents first, since that
    /// asks the children for theirs.
    fn place(&mut self) {
        for k in 0..self.slots.len() {
            let Some(inputs) = self.slots[k].wanted.take() else {
                continue;
            };
            let asked = Asked::new(k, &inputs);
            if self.slots[k].placed.as_ref() != Some(&asked) && self.work <= self.budget {
                self.compute(NodeId::from(k), inputs);
                self.slots[k].placed = Some(asked);
            }
        }
    }
}

impl<F> TraversePartialTree for Solve<F> {
    type ChildIter<'a>
        = std::iter::Map<std::ops::Range<usize>, fn(usize) -> NodeId>
    where
        Self: 'a;

    fn child_ids(&self, parent: NodeId) -> Self::ChildIter<'_> {
        let children = self.slots[usize::from(parent)].node.children.clone();
        children.map(NodeId::from as fn(usize) -> NodeId)
    }

    fn child_count(&self, parent: NodeId) -> usize {
        self.slots[usize::from(parent)].node.children.len()
    }

    fn get_child_id(&self, parent: NodeId, index: usize) -> NodeId {
        NodeId::from(self.slots[usize::from(parent)].node.children.start + index)
    }
}

impl<F> LayoutPartialTree for Solve<F>
where
    F: FnMut(LayoutInput, Option<NodeIdx>, &Style) -> LayoutOutput,
{
    type CoreContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;

    type CustomIdent = <Style as CoreStyle>::CustomIdent;

    fn get_core_container_style(&self, id: NodeId) -> Self::CoreContainerStyle<'_> {
        &self.slots[usize::from(id)].node.style
    }

    fn set_unrounded_layout(&mut self, id: NodeId, layout: &Layout) {
        self.slots[usize::from(id)].layout = *layout;
    }

    fn compute_child_layout(&mut self, id: NodeId, inputs: LayoutInput) -> LayoutOutput {
        if self.work > self.budget {
            return LayoutOutput::HIDDEN;
        }
        let k = usize::from(id);
        let layout = inputs.run_mode == RunMode::PerformLayout;
        if inputs.run_mode == RunMode::PerformHiddenLayout {
            return compute_hidden_layout(self, id);
        }
        let slot = &self.slots[k];
        let asked = if slot.steady {
            Asked::of_steady(k, slot.node.children.is_empty(), &inputs)
        } else {
            Asked::new(k, &inputs)
        };
        if let Some(answer) = self.answers.get(slot, &asked) {
            if layout {
                self.slots[k].wanted = Some(inputs);
            }
            return answer;
        }
        let before = self.work;
        let out = if slot.steady && inputs.run_mode == RunMode::ComputeSize {
            self.compute(id, inputs)
        } else {
            compute_cached_layout(self, id, inputs, Self::compute)
        };
        if layout {
            self.slots[k].placed = Some(asked);
            self.slots[k].wanted = None;
        }
        if self.work != before && self.work <= self.budget {
            self.answers.insert(&mut self.slots[k], asked, out);
        }
        out
    }
}

impl<F> CacheTree for Solve<F> {
    fn cache_get(&mut self, id: NodeId, input: &LayoutInput) -> Option<LayoutOutput> {
        self.slots[usize::from(id)].cache.get(input)
    }

    fn cache_store(&mut self, id: NodeId, input: &LayoutInput, output: LayoutOutput) {
        self.slots[usize::from(id)].cache.store(input, output);
    }

    fn cache_clear(&mut self, id: NodeId) {
        self.slots[usize::from(id)].cache.clear();
    }
}

impl<F> LayoutFlexboxContainer for Solve<F>
where
    F: FnMut(LayoutInput, Option<NodeIdx>, &Style) -> LayoutOutput,
{
    type FlexboxContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;

    type FlexboxItemStyle<'a>
        = &'a Style
    where
        Self: 'a;

    fn get_flexbox_container_style(&self, id: NodeId) -> Self::FlexboxContainerStyle<'_> {
        &self.slots[usize::from(id)].node.style
    }

    fn get_flexbox_child_style(&self, child: NodeId) -> Self::FlexboxItemStyle<'_> {
        &self.slots[usize::from(child)].node.style
    }
}

impl<F> LayoutGridContainer for Solve<F>
where
    F: FnMut(LayoutInput, Option<NodeIdx>, &Style) -> LayoutOutput,
{
    type GridContainerStyle<'a>
        = &'a Style
    where
        Self: 'a;

    type GridItemStyle<'a>
        = &'a Style
    where
        Self: 'a;

    fn get_grid_container_style(&self, id: NodeId) -> Self::GridContainerStyle<'_> {
        &self.slots[usize::from(id)].node.style
    }

    fn get_grid_child_style(&self, child: NodeId) -> Self::GridItemStyle<'_> {
        &self.slots[usize::from(child)].node.style
    }
}

#[cfg(test)]
mod tests {
    use taffy::{Dimension, FlexDirection, LengthPercentage, LengthPercentageAuto, Rect};

    use super::*;

    /// A generator of the same numbers every run.
    struct Dice(u64);

    impl Dice {
        /// A number below `n`.
        fn below(&mut self, n: u64) -> u64 {
            self.0 = self
                .0
                .wrapping_mul(0x5851_f42d_4c95_7f2d)
                .wrapping_add(0x1405_7b7e_f767_814f);
            (self.0 >> 33) % n
        }

        /// Whether something one in `n` does happens.
        fn one_in(&mut self, n: u64) -> bool {
            self.below(n) == 0
        }

        /// A length with a fraction that sums round.
        fn length(&mut self, max: u64) -> f32 {
            self.below(max * 7) as f32 / 7.0
        }

        fn style(&mut self) -> Style {
            let auto = LengthPercentageAuto::auto();
            let mut s = Style {
                display: Display::Flex,
                flex_direction: match self.below(8) {
                    0..=3 => FlexDirection::Column,
                    4..=6 => FlexDirection::Row,
                    _ => FlexDirection::RowReverse,
                },
                flex_grow: if self.one_in(4) { self.length(3) } else { 0.0 },
                flex_shrink: if self.one_in(4) { self.length(2) } else { 1.0 },
                ..Style::default()
            };
            if self.one_in(3) {
                s.gap = Size {
                    width: LengthPercentage::length(self.length(9)),
                    height: LengthPercentage::length(self.length(9)),
                };
            }
            if self.one_in(3) {
                let side = LengthPercentage::length(self.length(12));
                let part = LengthPercentage::percent(0.07);
                s.padding = Rect {
                    left: side,
                    right: if self.one_in(5) { part } else { side },
                    top: LengthPercentage::length(self.length(8)),
                    bottom: side,
                };
            }
            if self.one_in(5) {
                s.margin.top = LengthPercentageAuto::length(self.length(8));
                s.margin.left = if self.one_in(2) { auto } else { s.margin.top };
            }
            match self.below(9) {
                0 => s.size.width = Dimension::percent(0.4),
                1 => s.size.width = Dimension::length(self.length(150)),
                2 => s.size.height = Dimension::length(self.length(60)),
                3 => s.min_size.height = LengthPercentageAuto::length(self.length(60)),
                4 => s.max_size.height = LengthPercentageAuto::length(self.length(40)),
                5 => s.max_size.width = LengthPercentageAuto::percent(0.6),
                6 => s.flex_basis = Dimension::length(self.length(80)),
                _ => {}
            }
            match self.below(14) {
                0 => s.size.height = Dimension::percent(0.5),
                1 => s.flex_basis = Dimension::percent(0.3),
                2 => s.flex_wrap = FlexWrap::Wrap,
                3 => s.align_items = Some(AlignItems::BASELINE),
                4 => s.align_items = Some(AlignItems::CENTER),
                5 => s.align_self = Some(AlignItems::FLEX_END),
                6 => s.gap.height = LengthPercentage::percent(0.05),
                7 => s.aspect_ratio = Some(1.7),
                8 => s.position = Position::Absolute,
                _ => {}
            }
            s
        }

        /// A tree of random boxes, its nodes level by level, whose leaves
        /// are `steady`.
        fn tree(&mut self, steady: bool) -> Vec<SolveNode> {
            let size = 2 + self.below(24) as usize;
            let mut nodes: Vec<SolveNode> = Vec::new();
            let mut wanted = 1;
            while nodes.len() < wanted {
                let k = nodes.len();
                let items = if k == 0 || self.one_in(2) {
                    1 + self.below(4) as usize
                } else {
                    0
                };
                let items = items.min(size.saturating_sub(wanted));
                nodes.push(SolveNode {
                    style: self.style(),
                    children: wanted..wanted + items,
                    leaf: Some(k as NodeIdx),
                    steady,
                });
                wanted += items;
            }
            nodes
        }
    }

    /// Lays `nodes` out with text in the leaves: words of widths that
    /// depend on the leaf, in lines as many as it takes. Also returns how
    /// many sizes were measured.
    fn lay_out(nodes: Vec<SolveNode>) -> (Vec<Layout>, usize) {
        let mut measured = 0;
        let available = Size {
            width: AvailableSpace::Definite(311.3),
            height: AvailableSpace::MaxContent,
        };
        let layouts = solve(nodes, available, |inputs, leaf, style| {
            let k = leaf.unwrap_or(0);
            let (word, words) = (9.7 + (k * 7 % 31) as f32, (k * 5 % 11) as f32);
            taffy::compute_leaf_layout(
                inputs,
                style,
                |_, _| 0.0,
                |known, available| {
                    measured += 1;
                    let room = match available.width {
                        AvailableSpace::Definite(w) => w,
                        AvailableSpace::MinContent => word,
                        AvailableSpace::MaxContent => word * words,
                    };
                    let on_line = (room / word).floor().clamp(1.0, words.max(1.0));
                    Size {
                        width: known.width.unwrap_or(on_line * word),
                        height: known.height.unwrap_or((words / on_line).ceil() * 11.3),
                    }
                },
            )
        });
        (layouts.expect("within the budget"), measured)
    }

    #[test]
    fn sizes_reused_for_other_heights_change_nothing() {
        let (mut fewer, mut all) = (0, 0);
        for seed in 0..5_000 {
            let (steady, few) = lay_out(Dice(seed).tree(true));
            let (asked, each) = lay_out(Dice(seed).tree(false));
            assert_eq!(steady, asked, "tree {seed}");
            fewer += few;
            all += each;
        }
        assert!(fewer < all, "{fewer} sizes measured of {all}");
    }
}
