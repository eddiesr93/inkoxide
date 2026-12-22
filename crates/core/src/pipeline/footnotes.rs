//! The footnotes of a flow: laid out on their own, then placed at the
//! bottom of the pages whose lines call them.

use super::{layout_fixed, Cache, Laid, Leaves};
use crate::geom::Rect;
use crate::images::ImageSet;
use crate::layout::{NodeIdx, Tree};
use crate::paginate::{Call, Footnotes};
use crate::schema::{Color, NodeKind, PageSpec};
use crate::InkoxideError;

/// Room above the line over the footnotes of a page, points.
const ABOVE: f32 = 10.0;

/// Room between that line and the first footnote.
const BELOW: f32 = 6.0;

/// Room between two footnotes.
const GAP: f32 = 3.0;

/// Thickness of the line when the page sets no `footnoteRule`.
const RULE: f32 = 0.5;

/// How much of the content's width the line takes.
const RULE_LENGTH: f32 = 0.3;

/// The line above the footnotes of a page of `spec`: its thickness and
/// colour.
fn rule(spec: &PageSpec) -> (f32, Color) {
    match &spec.footnote_rule {
        Some(r) => (r.width, r.color.unwrap_or(crate::schema::BLACK)),
        None => (RULE, crate::schema::BLACK),
    }
}

/// Lays out the footnotes called in `flow`, in the order they are called:
/// where each is, how high, and its tree.
pub(super) fn lay_out_footnotes<'a>(
    spec: &PageSpec,
    flow: &Tree<'a>,
    text: &mut Cache<'_, '_, '_>,
    images: &ImageSet,
) -> Result<(Footnotes, Vec<Tree<'a>>), InkoxideError> {
    let mut notes = Footnotes {
        before: ABOVE + rule(spec).0 + BELOW,
        gap: GAP,
        ..Footnotes::default()
    };
    let mut trees = Vec::new();
    let mut called = Vec::new();
    let mut stack = vec![0];
    while let Some(i) = stack.pop() {
        let ln = &flow.nodes[i as usize];
        if ln.style().display == Some(crate::schema::Display::None) {
            continue;
        }
        if let Some(node) = ln.node().filter(|n| n.footnotes().next().is_some()) {
            called.push((i, node));
        }
        stack.extend(flow.children(i).rev());
    }
    for (i, node) in called {
        let NodeKind::Text { runs } = &node.kind else {
            continue;
        };
        let top = flow.nodes[i as usize].geo.content_box().y;
        let boxes = flow.line_boxes(i);
        for (r, run) in runs.iter().enumerate() {
            let Some(body) = run.footnote.as_deref().filter(|b| !b.hidden()) else {
                continue;
            };
            let Some(line) = text.line_of_run(node, r as u32, &boxes) else {
                continue;
            };
            let mut leaves = Leaves { text, images };
            let tree = layout_fixed(body, spec.content_size(spec.margin).0, 0.0, &mut leaves)?;
            notes.calls.entry(i).or_default().push(Call {
                line: line.0,
                bottom: top + line.1,
                note: trees.len(),
            });
            notes.heights.push(tree.nodes[0].geo.h);
            trees.push(tree);
        }
    }
    Ok((notes, trees))
}

/// The footnotes of a page.
pub(super) struct Foot {
    /// The line above them, in the page's content box.
    pub rule: Option<(Rect, Color)>,
    /// Each one: its index, and its top in the page's content box.
    pub notes: Vec<(usize, f32)>,
}

/// The footnotes at the bottom of page `page` of `l`.
pub(super) fn foot(l: &Laid<'_>, page: u32) -> Option<Foot> {
    let of = l.placement.footnotes.get(&page)?;
    let height = |&n: &usize| l.footnotes[n].nodes[0].geo.h;
    let (width, color) = rule(l.spec);
    let gaps = GAP * of.len().saturating_sub(1) as f32;
    let mut y = l.placement.page_h - of.iter().map(height).sum::<f32>() - gaps;
    let length = l.spec.content_size(l.margin).0 * RULE_LENGTH;
    let rule = Rect::new(0.0, y - BELOW - width, length, width);
    let notes = of
        .iter()
        .map(|n| {
            let top = y;
            y += height(n) + GAP;
            (*n, top)
        })
        .collect();
    Some(Foot {
        rule: (width > 0.0).then_some((rule, color)),
        notes,
    })
}

/// The node index of the footnote in its tree, under the root.
pub(super) const BODY: NodeIdx = 1;
