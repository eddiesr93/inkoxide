//! The render pipeline after validation: layout → pagination → paint.

mod estimate;
mod footnotes;
mod marks;
mod numbering;
mod page;
mod pdfa;
mod titles;

use estimate::{leader_glyphs, repeated_size};
use footnotes::lay_out_footnotes;
pub(crate) use marks::{Dest, Marks, OutlineEntry};
use numbering::{number_flows, relayout};
use page::paint_page;
use pdfa::{transparent_color_glyph, transparent_svg_color_glyph};
use titles::titled_text;

use rayon::prelude::*;

use crate::fonts::FontSet;
use crate::images::ImageSet;
use crate::layout::{compute, AvailableSpace, LeafMeasure, LineBoxes, Size, Tree, Wrapped};
use crate::paginate::{balance, paginate_with, Placement, PAGED_EPS};
use crate::paint::PageContent;
use crate::pdf::Profile;
use crate::schema::{Document, Edges, Length, Node, NodeKind, PageSpec, Position};
use crate::text::{ColorGlyphs, HarfRustShaper, PageNumbers, TextCache};
use crate::InkoxideError;

/// Most pages one render may produce: a memory guard against runaway
/// sizes (a 10¹¹ pt box), checked before anything is painted. Far above
/// any real document; ~2 GB of output at typical page sizes.
pub(crate) const MAX_PAGES: u32 = 100_000;

type Cache<'s, 'f, 'a> = TextCache<'s, HarfRustShaper<'f, 'a>>;

/// Leaf measurement: text through `T` (the text cache, or one page's
/// text), images by intrinsic size.
struct Leaves<'x, T: LeafMeasure> {
    text: &'x mut T,
    images: &'x ImageSet,
}

impl<T: LeafMeasure> LeafMeasure for Leaves<'_, T> {
    fn measure(
        &mut self,
        node: &Node,
        known: Size<Option<f32>>,
        available: Size<AvailableSpace>,
    ) -> Size<f32> {
        match node.kind {
            NodeKind::Image { .. } => self.images.measure(node, known, available),
            NodeKind::Field(ref f) => crate::forms::measure(f, available),
            NodeKind::Note(_) | NodeKind::Attachment(_) => Size::ZERO,
            _ => self.text.measure(node, known, available),
        }
    }

    fn first_baseline(&mut self, node: &Node, width: f32) -> Option<f32> {
        match node.kind {
            NodeKind::Text { .. } => self.text.first_baseline(node, width),
            _ => None,
        }
    }

    fn measure_lines(&mut self, node: &Node, boxes: &LineBoxes) -> Wrapped {
        self.text.measure_lines(node, boxes)
    }
}

/// One page template after layout and pagination.
struct Laid<'a> {
    spec: &'a PageSpec,
    /// The page's margin, grown to the header and the footer it reserves
    /// room for.
    margin: Edges<f32>,
    /// The flow, without its overlays.
    flow: Tree<'a>,
    placement: Placement,
    /// The flow's footnotes, laid out as wide as its content, in the order
    /// they are called.
    footnotes: Vec<Tree<'a>>,
    header: Option<PageBand<'a>>,
    footer: Option<PageBand<'a>>,
    /// The flow's overlays, with their index in `spec.children`.
    overlays: Vec<(usize, PageBand<'a>)>,
}

/// A header, a footer or an overlay, laid out once with stand-in digits for
/// page numbers and without bookmark titles. One that shows page numbers
/// or bookmark titles is laid out again on every page, with that page's
/// numbers and titles, so its lines break and its boxes size to what is
/// painted; the first layout then only warms the text cache.
struct PageBand<'a> {
    node: &'a Node,
    tree: Tree<'a>,
    numbered: bool,
    /// The box it is laid out in: the page width for headers and footers,
    /// the page content box for overlays.
    width: f32,
    height: f32,
}

impl<'a> PageBand<'a> {
    fn new(
        node: &'a Node,
        width: f32,
        height: f32,
        leaves: &mut dyn LeafMeasure,
    ) -> Result<Self, InkoxideError> {
        let mut texts = Vec::new();
        collect_texts(node, &mut texts);
        let numbered = texts.iter().any(|n| match &n.kind {
            NodeKind::Text { runs } => runs
                .iter()
                .any(|r| r.shows_number() || r.bookmark_title.is_some()),
            _ => false,
        });
        Ok(Self {
            node,
            tree: layout_fixed(node, width, height, leaves)?,
            numbered,
            width,
            height,
        })
    }
}

/// Whether a node of a page's `children` is an overlay: fixed and
/// absolutely positioned. An overlay is laid out on its own, against the
/// page content box, and painted on every page of the flow; it takes no
/// space in the flow.
pub(crate) fn is_overlay(node: &Node) -> bool {
    node.brk.fixed && node.style.position == Some(Position::Absolute)
}

/// Lays out `node` alone in a box `width` wide and at least `height` high
/// (an absolutely positioned node is placed against that box).
fn layout_fixed<'a>(
    node: &'a Node,
    width: f32,
    height: f32,
    leaves: &mut dyn LeafMeasure,
) -> Result<Tree<'a>, InkoxideError> {
    let mut tree = Tree::build_single(node);
    compute(&mut tree, width, height, leaves)?;
    Ok(tree)
}

/// Lays out and paginates every page template, then paints the pages,
/// handing each to `encode` as soon as it is painted. With `parallel`,
/// shaping and painting run on the current rayon pool; without it, on the
/// calling thread alone. When `profile` forbids transparency (PDF/A-1b),
/// a colour glyph that needs it fails the render, at the path of its run
/// or SVG image. Returns the pages, the marks and the colour glyphs, which
/// SVG text draws too.
pub(crate) fn run<'d, T: Send>(
    doc: &'d Document,
    fonts: &FontSet<'_>,
    text: &mut Cache<'_, '_, '_>,
    images: &mut ImageSet,
    parallel: bool,
    (profile, plan): (Profile, Option<&crate::tag::Plan>),
    encode: impl Fn(PageContent) -> Result<T, InkoxideError> + Sync,
) -> Result<(Vec<T>, Marks<'d>, ColorGlyphs), InkoxideError> {
    let mut texts = Vec::new();
    for spec in &doc.pages {
        let fixed = spec.header.iter().chain(&spec.footer).map(|b| &**b);
        for n in fixed.chain(&spec.children) {
            collect_texts(n, &mut texts);
        }
    }
    text.prepare_all(&texts, parallel);
    if let Some(e) = text.shaping_error() {
        return Err(e);
    }

    if parallel {
        text.break_ahead(&full_width_texts(doc));
    }

    let mut laid = Vec::with_capacity(doc.pages.len());
    for spec in &doc.pages {
        let _span = tracing::debug_span!("layout+paginate").entered();
        let mut leaves = Leaves { text, images };
        let header = spec
            .header
            .as_deref()
            .map(|n| PageBand::new(n, spec.size.width, 0.0, &mut leaves))
            .transpose()?;
        let footer = spec
            .footer
            .as_deref()
            .map(|n| PageBand::new(n, spec.size.width, 0.0, &mut leaves))
            .transpose()?;
        let margin = reserved_margin(spec, header.as_ref(), footer.as_ref())?;
        let (content_w, content_h) = spec.content_size(margin);
        let (flow, placement, footnotes) = lay_out_flow(spec, margin, text, images)?;
        let mut leaves = Leaves { text, images };
        let overlays = spec
            .children
            .iter()
            .enumerate()
            .filter(|(_, n)| is_overlay(n))
            .map(|(k, n)| Ok((k, PageBand::new(n, content_w, content_h, &mut leaves)?)))
            .collect::<Result<_, InkoxideError>>()?;
        laid.push(Laid {
            spec,
            margin,
            flow,
            placement,
            footnotes,
            header,
            footer,
            overlays,
        });
    }
    page_count(&laid)?;
    number_flows(&mut laid, text, images)?;

    let total = page_count(&laid)?;
    let marks = Marks::of(&laid);
    let longest_title = marks.outline.iter().map(|e| e.title.len()).max();
    repeated_size(&laid, text, plan.is_some(), longest_title.unwrap_or(0))?;
    leader_glyphs(&laid, text)?;
    let refs = marks.page_refs();
    let titled = titled_text(&laid, &marks);
    texts.extend(titled.nodes());
    text.prepare_all(&texts, parallel);
    if let Some(e) = text.shaping_error() {
        return Err(e);
    }
    let color = |k| fonts.get(k).has_color();
    let mut used = text.glyph_colors(&texts, color);
    drop(texts);
    for (k, glyphs) in images.svg_text_glyphs(color) {
        for g in glyphs {
            used.entry((k, g))
                .or_default()
                .insert(crate::fonts::BLACK_TEXT);
        }
    }
    let colors = ColorGlyphs::load(fonts, &used, images, parallel);
    if !profile.transparency() {
        let conflict =
            transparent_color_glyph(doc, fonts, (text, &titled), images, &colors, profile)
                .or_else(|| transparent_svg_color_glyph(doc, fonts, images, &colors, profile));
        if let Some(conflict) = conflict {
            return Err(conflict.into());
        }
    }
    let images: &ImageSet = images;
    let jobs: Vec<(&Laid<'_>, u32)> = laid
        .iter()
        .flat_map(|l| (0..l.placement.pages).map(move |k| (l, k)))
        .collect();
    let text: &Cache<'_, '_, '_> = text;
    let page = |(i, &(l, k)): (usize, &(&Laid<'_>, u32))| {
        let numbers = PageNumbers {
            current: i as u32 + 1,
            total,
            refs: &refs,
        };
        encode(paint_page(
            l,
            k,
            numbers,
            fonts,
            (text, &titled),
            (images, &colors),
            plan,
        )?)
    };
    let pages = if parallel {
        jobs.par_iter()
            .enumerate()
            .map(page)
            .collect::<Result<_, _>>()?
    } else {
        jobs.iter()
            .enumerate()
            .map(page)
            .collect::<Result<_, _>>()?
    };
    Ok((pages, marks, colors))
}

/// The margin of `spec`, grown to the height of the header and the footer it
/// reserves room for.
fn reserved_margin(
    spec: &PageSpec,
    header: Option<&PageBand<'_>>,
    footer: Option<&PageBand<'_>>,
) -> Result<Edges<f32>, InkoxideError> {
    let mut margin = spec.margin;
    let height = |band: &PageBand<'_>| band.tree.nodes[0].geo.h;
    if let Some(band) = header.filter(|_| spec.header_reserve) {
        margin.top = margin.top.max(height(band));
    }
    if let Some(band) = footer.filter(|_| spec.footer_reserve) {
        margin.bottom = margin.bottom.max(height(band));
    }
    if margin != spec.margin && spec.content_size(margin).1 <= 0.0 {
        return Err(InkoxideError::Layout(format!(
            "a header {} points high and a footer {} points high leave no room for content on a page {} points high",
            margin.top, margin.bottom, spec.size.height
        )));
    }
    Ok(margin)
}

/// Lays out and paginates the flow of page template `spec`, inside `margin`:
/// its children other than overlays, and their footnotes.
fn lay_out_flow<'a>(
    spec: &'a PageSpec,
    margin: Edges<f32>,
    text: &mut Cache<'_, '_, '_>,
    images: &ImageSet,
) -> Result<(Tree<'a>, Placement, Vec<Tree<'a>>), InkoxideError> {
    let (content_w, content_h) = spec.content_size(margin);
    let mut flow = Tree::build(spec.children.iter().filter(|n| !is_overlay(n)));
    let mut leaves = Leaves { text, images };
    compute(&mut flow, content_w, content_h, &mut leaves)?;
    for _ in 0..COLUMN_PASSES {
        if !even_columns(&mut flow, content_h, text) {
            break;
        }
        let mut leaves = Leaves { text, images };
        compute(&mut flow, content_w, content_h, &mut leaves)?;
    }
    let (notes, trees) = lay_out_footnotes(spec, &flow, text, images)?;
    let placement = paginate_with(&flow, content_h, text, &notes);
    Ok((flow, placement, trees))
}

/// Most times a flow is laid out again for the height of its columns: once
/// they are known, unless that changes how wide they are.
const COLUMN_PASSES: usize = 4;

/// Finds how high the columns of each box with columns are. Whether some
/// are higher or lower than they were laid out.
fn even_columns(flow: &mut Tree<'_>, page_h: f32, text: &mut Cache<'_, '_, '_>) -> bool {
    let boxes: Vec<_> = flow.columns.keys().copied().collect();
    let mut changed = false;
    for i in boxes {
        let (h, more) = balance(flow, i, page_h, text);
        if let Some(c) = flow.columns.get_mut(&i) {
            changed |= c.height.is_none_or(|was| (was - h).abs() > PAGED_EPS);
            changed |= c.more != more;
            (c.height, c.more) = (Some(h), more);
        }
    }
    changed
}

/// The document's page count, within [`MAX_PAGES`].
fn page_count(laid: &[Laid<'_>]) -> Result<u32, InkoxideError> {
    let total: u64 = laid.iter().map(|l| u64::from(l.placement.pages)).sum();
    if total > u64::from(MAX_PAGES) {
        return Err(InkoxideError::Layout(format!(
            "the document needs {total} pages; the limit is {MAX_PAGES}"
        )));
    }
    Ok(total as u32)
}

/// The paragraphs of the flows that are as wide as their page's content,
/// with that width, unless there are too few to break at once.
fn full_width_texts(doc: &Document) -> Vec<(&Node, f32)> {
    let full = |n: &&Node| {
        let s = &n.style;
        matches!(n.kind, NodeKind::Text { .. })
            && !n.hidden()
            && !is_overlay(n)
            && s.position != Some(Position::Absolute)
            && s.align_self.is_none()
            && s.padding.is_none()
            && s.border_width.is_none()
            && (s.width, s.min_width, s.max_width) == (None, None, None)
    };
    let points = |l: Option<Length>| match l {
        None => Some(0.0),
        Some(Length::Points(v)) => Some(v),
        Some(_) => None,
    };
    let widths = doc.pages.iter().flat_map(|spec| {
        let width = spec.content_size(spec.margin).0;
        spec.children.iter().filter(full).filter_map(move |n| {
            let (left, right) = n.style.margin.map_or((None, None), |m| (m.left, m.right));
            Some((n, width - (points(left)? + points(right)?)))
        })
    });
    let texts: Vec<_> = widths.collect();
    if texts.len() < MIN_AHEAD {
        return Vec::new();
    }
    texts
}

/// See [`full_width_texts`].
const MIN_AHEAD: usize = 32;

/// Text nodes under `node`, in document order.
fn collect_texts<'a>(node: &'a Node, out: &mut Vec<&'a Node>) {
    if node.hidden() {
        return;
    }
    if let NodeKind::Text { .. } = node.kind {
        out.push(node);
    }
    for c in node.shown_children().chain(node.footnotes()) {
        collect_texts(c, out);
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod debug_tests;

#[cfg(test)]
mod fragment_tests;
