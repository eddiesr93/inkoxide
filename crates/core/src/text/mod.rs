//! Text: shaping (harfrust), line breaking (UAX #14), hyphenation
//! (`hyphen.rs`: registered patterns, the built-in ones of `builtin.rs`
//! and the Romanian rules), and the per-render paragraph cache.
//!
//! Nothing outside this module sees shaping-library types: the rest of the
//! engine works with [`Prepared`] paragraphs and [`LineLayout`]s. Inside
//! it, only `prepare.rs` uses harfrust; it shapes with the fonts' read-fonts
//! models, and takes glyph lookups and advances from `fonts`.

mod builtin;
mod color;
mod emoji;
mod hyphen;
pub(crate) mod kept;
mod objects;
pub(crate) use hyphen::ResolvedHyphenator;
pub use hyphen::{builtin_hyphenation_file, HyphenationStore};
mod lines;
mod optimal;
mod paint;
mod plain;
mod prepare;
mod romanian;
mod svg;
mod vertical;

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::sync::{Arc, OnceLock};

use rayon::prelude::*;

pub(crate) use color::{ColorGlyphs, Type3Font};
pub(crate) use emoji::sequences as emoji_sequences;
pub(crate) use objects::{emoji_key, run_key, InlineObjects, Source as ObjectSource};
#[cfg(test)]
pub(crate) use paint::NO_REFS;
pub(crate) use paint::{PageNumbers, PageRefs, TextPainter, WAVES_PER_GLYPH};
pub(crate) use svg::{lay_out as lay_out_svg_text, LaidText, SvgGlyph};

use crate::fonts::{Ask, FontKey, FontSet};
use crate::hash::FastMap;
use crate::layout::{AvailableSpace, LeafMeasure, LineBox, LineBoxes, Size, Wrapped};
use crate::schema::{
    Direction, LengthPercent, Node, NodeKind, RunAlign, Style, TextAlign, TextRun, TextWrap,
    WhiteSpace,
};
use crate::InkoxideError;

/// What the displayed text of `doc` and of the SVGs in `images` asks of the variable
/// fonts declared in `fonts` (see [`FontSet::add_variants`]): any of them
/// may be a run's font, or a fallback, at each size of a run; SVG text
/// asks its weight and width too.
pub(crate) fn font_asks(
    doc: &crate::schema::Document,
    fonts: &FontSet<'_>,
    images: &crate::images::ImageSet,
) -> Vec<(FontKey, Ask)> {
    fn sizes(node: &Node, out: &mut std::collections::BTreeSet<u32>) {
        if node.hidden() {
            return;
        }
        if let NodeKind::Text { runs } = &node.kind {
            out.extend(runs.iter().map(|r| r.size.to_bits()));
        }
        node.shown_children()
            .chain(node.footnotes())
            .for_each(|c| sizes(c, out));
    }
    let variable: Vec<FontKey> = fonts.variable().collect();
    if variable.is_empty() {
        return Vec::new();
    }
    let mut runs = std::collections::BTreeSet::new();
    for page in &doc.pages {
        let fixed = [&page.header, &page.footer];
        for n in fixed
            .into_iter()
            .flatten()
            .map(|n| &**n)
            .chain(&page.children)
        {
            sizes(n, &mut runs);
        }
    }
    let mut asks: Vec<(FontKey, Ask)> = runs
        .into_iter()
        .flat_map(|size| {
            variable
                .iter()
                .map(move |&k| (k, Ask::sized(f32::from_bits(size))))
        })
        .collect();
    images.svg_spans(&mut |span| {
        let ask = svg::ask(span);
        asks.extend(variable.iter().map(|&k| (k, ask)));
        asks.extend(variable.iter().map(|&k| (k, Ask::sized(span.size))));
    });
    asks
}

const GLYPH_SPACE: u8 = 1;
const GLYPH_INVISIBLE: u8 = 2;
const GLYPH_TAB: u8 = 4;
/// An inline object (an image): the one glyph of its segment.
const GLYPH_OBJECT: u8 = 8;

/// Tolerance for float noise when comparing widths.
const WIDTH_EPS: f32 = 1e-3;
/// Demerits of a break at a hyphenation point, by default (TeX's
/// `\hyphenpenalty`).
const HYPHENATION_PENALTY: f32 = 50.0;
/// A `hyphenationPenalty` from which a hyphenation point is no break
/// (TeX's infinite penalty).
const NO_HYPHENATION: f32 = 10_000.0;

#[derive(Debug, Clone, Copy)]
pub(crate) struct Glyph {
    pub id: u16,
    /// Advance in points, letter spacing included.
    pub advance: f32,
    pub x_offset: f32,
    /// Points, positive up (font convention).
    pub y_offset: f32,
    /// Byte offset of the glyph's cluster in [`Prepared::text`].
    pub cluster: u32,
    pub flags: u8,
}

impl Glyph {
    /// A space (justification stretches it).
    pub fn is_space(&self) -> bool {
        self.flags & GLYPH_SPACE != 0
    }

    /// Drawn with no ink (a newline, a soft hyphen, a control character).
    pub fn is_invisible(&self) -> bool {
        self.flags & GLYPH_INVISIBLE != 0
    }

    /// A tab: invisible, as wide as the way to the next tab stop.
    pub fn is_tab(&self) -> bool {
        self.flags & GLYPH_TAB != 0
    }

    /// An inline object's place in the line: no glyph, its advance.
    pub fn is_object(&self) -> bool {
        self.flags & GLYPH_OBJECT != 0
    }
}

/// A stretch of text in one run and one font.
#[derive(Debug, Clone)]
pub(crate) struct Segment {
    pub run: u32,
    pub font: FontKey,
    /// Bidi embedding level of the whole segment.
    pub level: u8,
    pub text: Range<u32>,
    pub glyphs: Range<u32>,
    /// An inline object: its index in [`Prepared::objects`]. Its one
    /// glyph is the object's place; `font` is the run's (the strut).
    pub object: Option<u32>,
}

impl Segment {
    fn new(run: usize, font: FontKey, level: u8, text: Range<usize>) -> Self {
        Self {
            run: run as u32,
            font,
            level,
            text: text.start as u32..text.end as u32,
            glyphs: 0..0,
            object: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum BreakKind {
    Allowed,
    Mandatory,
    /// At a soft hyphen: shows a hyphen when taken.
    Hyphen,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct BreakPoint {
    /// Index of the first glyph of the next line.
    pub glyph: u32,
    pub kind: BreakKind,
}

/// A shaped paragraph, independent of the available width.
#[derive(Debug, Default)]
pub(crate) struct Prepared {
    /// The paragraph text that glyph clusters index into.
    pub text: String,
    pub segments: Vec<Segment>,
    pub glyphs: Vec<Glyph>,
    pub breaks: Vec<BreakPoint>,
    /// Resolved base direction is right to left.
    pub rtl: bool,
    /// Some glyph has an odd bidi level (lines need reordering).
    pub bidi: bool,
    /// Placeholder runs hold digits to lay out (the stand-ins of
    /// [`prepare::PLACEHOLDER_TEXT`], or the numbers of the page flow text
    /// lands on); the painter draws the page's own numbers in their place.
    pub placeholders: bool,
    /// The inline objects segments refer to.
    pub objects: Vec<objects::InlineObject>,
}

impl Prepared {
    /// The text glyph `k` of segment `seg` stands for, on the first glyph
    /// of its cluster: the cluster's text. `None` on the cluster's other
    /// glyphs and on glyphs with no text (a newline, a soft hyphen).
    pub fn glyph_text(&self, seg: &Segment, k: usize) -> Option<&str> {
        let first = seg.glyphs.start as usize;
        let glyphs = self.glyphs.get(first..seg.glyphs.end as usize)?;
        let k = k.checked_sub(first)?;
        prepare::cluster_text(&self.text, glyphs, |g| g.cluster, k, seg.text.end as usize)
    }

    /// The end of glyphs `start..end` without their trailing spaces and
    /// invisible glyphs.
    pub fn visible_end(&self, start: usize, end: usize) -> usize {
        let mut e = end;
        while e > start && (self.glyphs[e - 1].is_space() || self.glyphs[e - 1].is_invisible()) {
            e -= 1;
        }
        e
    }

    pub fn segment_of(&self, glyph: usize) -> Option<&Segment> {
        let g = glyph as u32;
        let i = self.segments.partition_point(|s| s.glyphs.end <= g);
        self.segments
            .get(i)
            .filter(|s| s.glyphs.start <= g && g < s.glyphs.end)
    }

    /// The segments with glyphs in `start..end`, in glyph order: those from
    /// the first that ends after `start`.
    pub fn segments_in(&self, start: usize, end: usize) -> impl Iterator<Item = &Segment> {
        let from = self
            .segments
            .partition_point(|seg| seg.glyphs.end as usize <= start);
        self.segments[from..]
            .iter()
            .take_while(move |seg| (seg.glyphs.start as usize) < end)
    }
}

/// An extra glyph appended to a line (hyphen or ellipsis).
#[derive(Debug, Clone, Copy)]
pub(crate) struct ExtraGlyph {
    pub font: FontKey,
    pub run: u32,
    pub glyph: u16,
    /// How many times the glyph repeats (3 for a `...` fallback).
    pub count: u8,
    pub advance: f32,
}

#[derive(Debug, Clone)]
pub(crate) struct Line {
    /// Visible glyphs `start..end` of the paragraph (trailing spaces cut).
    pub start: u32,
    pub end: u32,
    /// Natural width including any hyphen / ellipsis.
    pub width: f32,
    pub hyphen: Option<ExtraGlyph>,
    pub ellipsis: Option<ExtraGlyph>,
    /// Ends at a forced break or the end of the paragraph (not justified).
    pub forced: bool,
    /// `textIndent` of the first line (0 on the others).
    pub indent: f32,
    /// Offset of the line box from the top of the paragraph.
    pub top: f32,
    /// Baseline offset from the top of the line box.
    pub ascent: f32,
    pub height: f32,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct LineLayout {
    pub lines: Vec<Line>,
    /// Widest line, from the left of the content box.
    pub width: f32,
    pub height: f32,
    /// Each line's box, when the boxes the lines were broken in have
    /// bands; empty when every line is as wide as the content box.
    pub boxes: Vec<LineBox>,
}

impl LineLayout {
    /// How many lines, from the first, it takes to reach the last line set
    /// beside a float: one whose box is narrower than the content box,
    /// `width` wide. A float keeps those lines on its page.
    pub fn wrapped_lines(&self, width: f32) -> usize {
        self.boxes
            .iter()
            .rposition(|b| b.left > 0.0 || b.width < width - WIDTH_EPS)
            .map_or(0, |k| k + 1)
    }
}

/// Paragraph-level settings resolved from the node style.
#[derive(Debug, Clone)]
pub(crate) struct ParaStyle {
    pub align: TextAlign,
    pub line_height: Option<f32>,
    pub max_lines: Option<u32>,
    pub ellipsis: bool,
    pub white_space: WhiteSpace,
    pub text_wrap: TextWrap,
    /// Demerits of a break at a hyphenation point, for `pretty`.
    pub hyphenation_penalty: f32,
    /// The first line's indent in points, and as a fraction of the
    /// paragraph's width ([`indent_in`](Self::indent_in)).
    pub indent: f32,
    pub indent_fraction: f32,
    pub direction: Direction,
    /// Whether the paragraph's words are hyphenated; a run's own
    /// `hyphenate` overrides it.
    pub hyphenate: bool,
    /// The paragraph's language tag, normalised (`en-gb`), for hyphenation
    /// (patterns may still be missing; the hyphenator decides).
    pub lang: Option<String>,
    /// Shaped top to bottom: upright runs of vertical SVG text.
    pub vertical: bool,
}

impl ParaStyle {
    /// Whether lines wrap at soft break opportunities.
    pub fn wrap(&self) -> bool {
        !matches!(self.white_space, WhiteSpace::NoWrap | WhiteSpace::Pre)
    }

    /// The first line's indent in a paragraph `width` wide: a percentage
    /// of an indefinite width is none, as in CSS.
    pub fn indent_in(&self, width: f32) -> f32 {
        if width.is_finite() {
            self.indent + self.indent_fraction * width
        } else {
            self.indent
        }
    }

    pub fn from_style(s: &Style, doc_lang: Option<&str>) -> Self {
        let white_space = s.white_space.unwrap_or(WhiteSpace::Normal);
        Self {
            align: s.text_align.unwrap_or(TextAlign::Start),
            line_height: s.line_height,
            max_lines: s.max_lines,
            ellipsis: s.ellipsis.unwrap_or(false),
            white_space,
            text_wrap: s.text_wrap.unwrap_or(TextWrap::Wrap),
            hyphenation_penalty: s.hyphenation_penalty.unwrap_or(HYPHENATION_PENALTY),
            indent: match s.text_indent {
                Some(LengthPercent::Points(p)) => p,
                _ => 0.0,
            },
            indent_fraction: match s.text_indent {
                Some(LengthPercent::Percent(f)) => f,
                _ => 0.0,
            },
            direction: s.direction.unwrap_or(Direction::Ltr),
            hyphenate: s.hyphenate == Some(true),
            lang: s
                .lang
                .as_deref()
                .or(doc_lang)
                .and_then(hyphen::paragraph_tag),
            vertical: false,
        }
    }
}

/// A shaped paragraph with what its lines are broken and measured with.
#[derive(Clone, Copy)]
pub(crate) struct Para<'p> {
    pub prepared: &'p Prepared,
    pub runs: &'p [TextRun],
    pub style: &'p ParaStyle,
    pub fonts: &'p FontSet<'p>,
}

impl Para<'_> {
    /// The break opportunities, when they are not the prepared ones: with
    /// a `hyphenationPenalty` of 10 000 or more, those at hyphenation
    /// points are left out.
    pub fn breaks(&self) -> Option<Vec<BreakPoint>> {
        (self.style.hyphenation_penalty >= NO_HYPHENATION).then(|| {
            self.prepared
                .breaks
                .iter()
                .filter(|b| b.kind != BreakKind::Hyphen)
                .copied()
                .collect()
        })
    }
}

/// How far `run`'s baseline sits above the line's, in points (negative:
/// below): its `verticalAlign`, by its font's superscript or subscript
/// offset for text of its size.
pub(crate) fn baseline_shift(run: &TextRun, fonts: &FontSet<'_>) -> f32 {
    let align = run.vertical_align.unwrap_or_default();
    if !matches!(align, RunAlign::Super | RunAlign::Sub) {
        return 0.0;
    }
    let Some(key) = fonts.key(&run.font) else {
        return 0.0;
    };
    let m = fonts.get(key).metrics();
    if align == RunAlign::Super {
        m.superscript_shift() * run.size
    } else {
        -m.subscript_shift() * run.size
    }
}

/// Glyph → text mappings per font, for the PDF `ToUnicode` `CMaps`.
#[derive(Debug, Default)]
pub(crate) struct UnicodeMap {
    pub fonts: BTreeMap<FontKey, BTreeMap<u16, String>>,
    /// The glyphs known to be in `fonts`, a bit each, by font: text records
    /// each of its glyphs again and again.
    seen: Vec<Vec<u64>>,
}

impl UnicodeMap {
    pub fn record(&mut self, font: FontKey, gid: u16, text: &str) {
        let (key, word) = (usize::from(font), usize::from(gid) / 64);
        if self.seen.len() <= key {
            self.seen.resize_with(key + 1, Vec::new);
        }
        let seen = &mut self.seen[key];
        if seen.len() <= word {
            seen.resize(word + 1, 0);
        }
        let bit = 1 << (gid % 64);
        if seen[word] & bit != 0 {
            return;
        }
        seen[word] |= bit;
        self.fonts
            .entry(font)
            .or_default()
            .entry(gid)
            .or_insert_with(|| text.to_string());
    }

    /// The text of glyph `gid` of `font`, when one was recorded.
    pub fn text(&self, font: FontKey, gid: u16) -> Option<&str> {
        self.fonts.get(&font)?.get(&gid).map(String::as_str)
    }

    /// The mappings of `font`, with `extra`'s added for the glyphs this map
    /// has none for; borrowed when `extra` has nothing for the font.
    pub fn font_with<'a>(
        &'a self,
        font: FontKey,
        extra: &UnicodeMap,
    ) -> Option<std::borrow::Cow<'a, BTreeMap<u16, String>>> {
        let Some(more) = extra.fonts.get(&font) else {
            return self.fonts.get(&font).map(std::borrow::Cow::Borrowed);
        };
        let mut all = self.fonts.get(&font).cloned().unwrap_or_default();
        for (gid, text) in more {
            all.entry(*gid).or_insert_with(|| text.clone());
        }
        Some(std::borrow::Cow::Owned(all))
    }

    /// Adds `other`'s mappings, keeping the first mapping of each glyph.
    pub fn merge_first(&mut self, other: UnicodeMap) {
        for (font, map) in other.fonts {
            let target = self.fonts.entry(font).or_default();
            for (gid, text) in map {
                target.entry(gid).or_insert(text);
            }
        }
    }
}

/// Dependency firewall around text shaping. Line breaking and page-number
/// filling work on its [`Prepared`] paragraphs, with its fonts.
pub(crate) trait TextShaper {
    /// Shapes a paragraph once, independently of width.
    fn prepare(&mut self, runs: &[TextRun], style: &ParaStyle) -> Prepared;
    /// The fonts it shapes with.
    fn fonts(&self) -> &FontSet<'_>;
}

/// harfrust + unicode-linebreak + `hyphen.rs` implementation.
pub(crate) struct HarfRustShaper<'f, 'a> {
    fonts: &'f FontSet<'a>,
    unicode: UnicodeMap,
    hyphenator: &'f dyn hyphen::Hyphenator,
    shapes: prepare::ShapeCache,
    objects: Arc<InlineObjects>,
    /// The language asked about last, and whether `hyphenator` supports it.
    supported: Option<(String, bool)>,
}

impl<'f, 'a> HarfRustShaper<'f, 'a> {
    /// Takes the fonts' shaping models, once per render: shapers for
    /// other threads share them ([`TextCache::prepare_all`]). Hyphenates
    /// with the built-in patterns (`builtin.rs`) and the Romanian rules,
    /// unless given a [hyphenator](Self::with_hyphenator).
    pub fn new(fonts: &'f FontSet<'a>) -> Self {
        Self::with_shapes(fonts, prepare::ShapeCache::new(prepare::Faces::load(fonts)))
    }

    /// This shaper, hyphenating with `hyphenator`.
    pub fn with_hyphenator(self, hyphenator: &'f dyn hyphen::Hyphenator) -> Self {
        Self {
            hyphenator,
            supported: None,
            ..self
        }
    }

    /// This shaper, placing the images of `objects` in lines.
    pub fn with_objects(self, objects: Arc<InlineObjects>) -> Self {
        Self { objects, ..self }
    }

    /// A shaper with the same settings and shaping faces, and glyph
    /// mappings of its own, for another thread.
    fn worker(&self) -> Self {
        Self::with_shapes(self.fonts, self.shapes.sibling())
            .with_hyphenator(self.hyphenator)
            .with_objects(self.objects.clone())
    }

    fn with_shapes(fonts: &'f FontSet<'a>, shapes: prepare::ShapeCache) -> Self {
        let mut unicode = UnicodeMap::default();
        for key in 0..fonts.fonts.len() as FontKey {
            let f = fonts.get(key);
            if f.is_deferred() {
                continue;
            }
            let extras = [lines::HYPHEN, '-', lines::ELLIPSIS, '.'];
            for c in extras.into_iter().chain('0'..='9') {
                if let Some(g) = f.glyph(c) {
                    let mut buf = [0; 4];
                    let text = if c == lines::HYPHEN {
                        "-"
                    } else {
                        c.encode_utf8(&mut buf)
                    };
                    unicode.record(key, g, text);
                }
            }
        }
        Self {
            fonts,
            unicode,
            hyphenator: hyphen::builtin_only(),
            shapes,
            objects: Arc::default(),
            supported: None,
        }
    }
}

impl TextShaper for HarfRustShaper<'_, '_> {
    fn prepare(&mut self, runs: &[TextRun], style: &ParaStyle) -> Prepared {
        let lang = style.lang.as_deref().filter(|&l| match &self.supported {
            Some((known, supported)) if known == l => *supported,
            _ => {
                let supported = self.hyphenator.supports(l);
                self.supported = Some((l.to_owned(), supported));
                supported
            }
        });
        let opts = prepare::ParagraphOptions {
            white_space: style.white_space,
            direction: style.direction,
            hyphenate: style.hyphenate,
            lang,
            vertical: style.vertical,
            hyphenator: self.hyphenator,
            runs,
            objects: &self.objects,
        };
        prepare::prepare(&opts, self.fonts, &mut self.shapes, &mut self.unicode)
    }

    fn fonts(&self) -> &FontSet<'_> {
        self.fonts
    }
}

struct Entry {
    style: ParaStyle,
    prepared: Prepared,
    /// Widest unbreakable piece (min-content width), once asked for.
    min_content: OnceLock<f32>,
    /// Whether no glyph has a negative advance, once asked for.
    only_forward: OnceLock<bool>,
    /// Line layouts by the boxes they were broken in.
    layouts: Vec<(LineBoxes, Arc<LineLayout>)>,
}

impl Entry {
    fn new(style: ParaStyle, prepared: Prepared) -> Self {
        Self {
            min_content: OnceLock::new(),
            only_forward: OnceLock::new(),
            style,
            prepared,
            layouts: Vec::new(),
        }
    }

    /// Shapes a text node into a cache entry.
    fn shape<S: TextShaper>(
        shaper: &mut S,
        node: &Node,
        runs: &[TextRun],
        lang: Option<&str>,
    ) -> Self {
        let hyphenates =
            node.style.hyphenate == Some(true) || runs.iter().any(|r| r.hyphenate == Some(true));
        let lang = lang.filter(|_| hyphenates);
        let style = ParaStyle::from_style(&node.style, lang);
        if style.lang.is_none() && hyphenates {
            tracing::warn!(
                node = node.id.as_deref().unwrap_or(""),
                "`hyphenate` is on but the text has no language, so its words are not \
                 hyphenated: set `lang` on the node or `meta.lang`"
            );
        }
        let prepared = shaper.prepare(runs, &style);
        Self::new(style, prepared)
    }

    /// The entry with `numbers` in place of its placeholders' stand-in
    /// digits.
    fn with_numbers(
        &self,
        fonts: &FontSet<'_>,
        runs: &[TextRun],
        numbers: PageNumbers<'_>,
    ) -> Self {
        let prepared = prepare::fill_numbers(&self.para(fonts, runs), numbers);
        Self::new(self.style.clone(), prepared)
    }

    fn para<'p>(&'p self, fonts: &'p FontSet<'_>, runs: &'p [TextRun]) -> Para<'p> {
        Para {
            prepared: &self.prepared,
            runs,
            style: &self.style,
            fonts,
        }
    }

    fn cached(&self, boxes: &LineBoxes) -> Option<Arc<LineLayout>> {
        self.layouts
            .iter()
            .find(|(k, l)| k.same(boxes) || self.fits_alike(k, l, boxes))
            .map(|(_, l)| l.clone())
    }

    /// Whether the lines in `boxes` are `l`, those in `broken`: one line of
    /// the whole text, which fits in `boxes` too. With a negative advance,
    /// a part of the line could be wider than all of it; with an indent in
    /// percent, the line starts elsewhere.
    fn fits_alike(&self, broken: &LineBoxes, l: &LineLayout, boxes: &LineBoxes) -> bool {
        let [line] = &l.lines[..] else {
            return false;
        };
        line.forced
            && line.ellipsis.is_none()
            && self.style.max_lines.is_none()
            && self.style.indent_fraction == 0.0
            && !broken.banded()
            && !boxes.banded()
            && line.width <= boxes.width.max(0.0) - line.indent + WIDTH_EPS
            && *self
                .only_forward
                .get_or_init(|| self.prepared.glyphs.iter().all(|g| g.advance >= 0.0))
    }

    fn break_lines(&self, fonts: &FontSet<'_>, runs: &[TextRun], boxes: &LineBoxes) -> LineLayout {
        let boxes = LineBoxes {
            width: boxes.width.max(0.0),
            ..boxes.clone()
        };
        lines::break_lines(&self.para(fonts, runs), &boxes)
    }

    /// The lines in `boxes`, cached.
    fn layout(
        &mut self,
        fonts: &FontSet<'_>,
        runs: &[TextRun],
        boxes: &LineBoxes,
    ) -> Arc<LineLayout> {
        if let Some(l) = self.cached(boxes) {
            return l;
        }
        let layout = Arc::new(self.break_lines(fonts, runs, boxes));
        self.layouts.push((boxes.clone(), layout.clone()));
        layout
    }

    /// The lines in `boxes`: cached, or computed without caching.
    fn layout_at(
        &self,
        fonts: &FontSet<'_>,
        runs: &[TextRun],
        boxes: &LineBoxes,
    ) -> Arc<LineLayout> {
        self.cached(boxes)
            .unwrap_or_else(|| Arc::new(self.break_lines(fonts, runs, boxes)))
    }

    /// [`layout_at`](Self::layout_at), with the text and style the lines
    /// were broken from.
    fn paragraph(
        &self,
        fonts: &FontSet<'_>,
        runs: &[TextRun],
        boxes: &LineBoxes,
    ) -> (Arc<LineLayout>, &Prepared, &ParaStyle) {
        (
            self.layout_at(fonts, runs, boxes),
            &self.prepared,
            &self.style,
        )
    }

    /// The width to break lines at in the available space.
    fn width_in(&self, fonts: &FontSet<'_>, runs: &[TextRun], available: AvailableSpace) -> f32 {
        match available {
            AvailableSpace::Definite(w) => w,
            AvailableSpace::MaxContent => f32::INFINITY,
            AvailableSpace::MinContent if self.style.ellipsis => 0.0,
            AvailableSpace::MinContent => *self
                .min_content
                .get_or_init(|| lines::min_content(&self.para(fonts, runs))),
        }
    }

    /// The paragraph's size as a layout leaf, its lines cached.
    fn measure(
        &mut self,
        fonts: &FontSet<'_>,
        runs: &[TextRun],
        known: Size<Option<f32>>,
        available: Size<AvailableSpace>,
    ) -> Size<f32> {
        let width = self.width_in(fonts, runs, available.width);
        leaf_size(
            &self.layout(fonts, runs, &LineBoxes::plain(width)),
            known,
            width,
        )
    }
}

/// A text leaf's size from its lines at `width`. The layout engine's
/// `known` is the border box; the width it makes available is already the
/// content box (the known width minus padding and border).
fn leaf_size(l: &LineLayout, known: Size<Option<f32>>, width: f32) -> Size<f32> {
    Size {
        width: known.width.unwrap_or(l.width.min(width.max(0.0))),
        height: known.height.unwrap_or(l.height),
    }
}

/// Most glyphs of a text that [`TextCache::prepare_all`] sets on one line
/// ahead of layout: a label, a number, a table cell. Longer ones are more
/// likely to take several.
const SHORT_TEXT: usize = 48;

/// Fewest entries [`TextCache::into_unicode`] frees in parallel.
const MANY_ENTRIES: usize = 2048;

/// Per-render cache of shaped paragraphs, keyed by node identity. Also
/// the layout engine's measure function for text leaves.
pub(crate) struct TextCache<'s, S: TextShaper> {
    shaper: S,
    doc_lang: Option<&'s str>,
    entries: FastMap<usize, Entry>,
    /// Flow paragraphs laid out with page numbers ([`TextCache::set_numbers`]):
    /// their entries with the stand-in digits, and the numbers in place of
    /// them, one per run that shows one.
    numbered: FastMap<usize, (Entry, Vec<u32>)>,
}

fn node_key(n: &Node) -> usize {
    std::ptr::from_ref::<Node>(n) as usize
}

/// The paragraphs of headers, footers and overlays that show bookmark
/// titles (`bookmarkTitle` runs), as they read on each page: a copy of the
/// text node for each set of titles its runs show, the titles as the
/// runs' text. A copy is shaped like any text node, so a title takes the
/// fallback fonts, the direction and the emoji its characters need.
#[derive(Default)]
pub(crate) struct TitledText {
    /// The copies. Shaped paragraphs are keyed by where their node is:
    /// nothing is added once one is shaped.
    nodes: Vec<Node>,
    /// The copy of a text node (by key) on a document page (from 0).
    on_page: HashMap<(usize, u32), usize>,
    /// The copies of a text node (by key).
    of_node: HashMap<usize, Vec<usize>>,
}

impl TitledText {
    /// The copy of text node `node` with `titles` as the text of its
    /// `bookmarkTitle` runs, in order: made the first time.
    pub fn copy(&mut self, node: &Node, titles: &[&str]) -> usize {
        let NodeKind::Text { runs } = &node.kind else {
            unreachable!("only text shows bookmark titles");
        };
        let shown = |n: &Node| match &n.kind {
            NodeKind::Text { runs: copy } => copy
                .iter()
                .zip(runs)
                .filter(|(_, r)| r.bookmark_title.is_some())
                .map(|(c, _)| c.text.as_deref().unwrap_or(""))
                .eq(titles.iter().copied()),
            _ => false,
        };
        let copies = self.of_node.entry(node_key(node)).or_default();
        if let Some(&k) = copies.iter().find(|&&k| shown(&self.nodes[k])) {
            return k;
        }
        let mut titles = titles.iter();
        let runs = runs
            .iter()
            .map(|r| match r.bookmark_title {
                Some(_) => TextRun {
                    text: titles.next().map(|&t| t.to_owned()),
                    bookmark_title: None,
                    ..r.clone()
                },
                None => r.clone(),
            })
            .collect();
        self.nodes.push(Node {
            kind: NodeKind::Text { runs },
            ..node.clone()
        });
        copies.push(self.nodes.len() - 1);
        self.nodes.len() - 1
    }

    /// Shows copy `copy` of text node `node` on document page `page`.
    pub fn show(&mut self, node: &Node, page: u32, copy: usize) {
        self.on_page.insert((node_key(node), page), copy);
    }

    /// Every copy, in the order they were made.
    pub fn nodes(&self) -> impl Iterator<Item = &Node> {
        self.nodes.iter()
    }

    /// The copies of text node `node`.
    pub fn of(&self, node: &Node) -> impl Iterator<Item = &Node> {
        let copies = self.of_node.get(&node_key(node));
        copies.into_iter().flatten().map(|&k| &self.nodes[k])
    }

    /// What text node `node` reads as on document page `page`: its copy
    /// there, or itself.
    fn on<'n>(&'n self, node: &'n Node, page: u32) -> &'n Node {
        match self.on_page.get(&(node_key(node), page)) {
            Some(&k) => &self.nodes[k],
            None => node,
        }
    }
}

impl TextCache<'_, HarfRustShaper<'_, '_>> {
    /// The texts of the images text node `node` draws, once it is shaped:
    /// each image is in a span with its text, the `alt` of an inline object
    /// or the text of a colour glyph.
    pub fn image_texts(&self, node: &Node) -> impl Iterator<Item = &str> + '_ {
        let fonts = self.shaper.fonts();
        let p = self.entries.get(&node_key(node)).map(|e| &e.prepared);
        p.into_iter().flat_map(move |p| {
            p.segments.iter().flat_map(move |s| {
                let alt = s
                    .object
                    .and_then(|o| p.objects.get(o as usize)?.alt.as_deref());
                let colour = s.object.is_none() && fonts.get(s.font).has_color();
                let glyphs = if colour {
                    s.glyphs.start as usize..s.glyphs.end as usize
                } else {
                    0..0
                };
                let texts = glyphs.filter_map(move |k| p.glyph_text(s, k));
                alt.into_iter().chain(texts)
            })
        })
    }

    /// Shapes `nodes` (text nodes in document order) ahead of layout, in
    /// parallel on the current rayon pool unless `parallel` is false. Each
    /// worker has its own shaper; glyph-to-Unicode maps are merged in
    /// document order, keeping the first mapping of each glyph, so the
    /// result does not depend on the thread count. In parallel, text of
    /// [`SHORT_TEXT`] is also set on one line, which layout, on a single
    /// thread, takes for every width it fits in.
    pub fn prepare_all(&mut self, nodes: &[&Node], parallel: bool) {
        const MIN_CHUNK: usize = 64;
        let todo: Vec<&Node> = nodes
            .iter()
            .copied()
            .filter(|n| matches!(n.kind, NodeKind::Text { .. }))
            .filter(|n| !self.entries.contains_key(&node_key(n)))
            .collect();
        self.entries.reserve(todo.len());
        let threads = if parallel {
            rayon::current_num_threads()
        } else {
            1
        };
        if threads <= 1 || todo.len() < 2 * MIN_CHUNK {
            for n in todo {
                if let NodeKind::Text { runs } = &n.kind {
                    self.entry(n, runs);
                }
            }
            return;
        }
        let chunk = todo.len().div_ceil(threads * 4).max(MIN_CHUNK);
        let (shaper, lang) = (&self.shaper, self.doc_lang);
        let parts: Vec<(Vec<(usize, Entry)>, UnicodeMap)> = todo
            .par_chunks(chunk)
            .map(|nodes| {
                let mut shaper = shaper.worker();
                let entries = nodes
                    .iter()
                    .filter_map(|n| match &n.kind {
                        NodeKind::Text { runs } => {
                            let mut entry = Entry::shape(&mut shaper, n, runs, lang);
                            if entry.prepared.glyphs.len() <= SHORT_TEXT {
                                let line = LineBoxes::plain(f32::INFINITY);
                                entry.layout(shaper.fonts, runs, &line);
                            }
                            Some((node_key(n), entry))
                        }
                        _ => None,
                    })
                    .collect();
                (entries, shaper.unicode)
            })
            .collect();
        for (entries, unicode) in parts {
            self.entries.extend(entries);
            self.shaper.unicode.merge_first(unicode);
        }
    }

    /// Breaks the lines of shaped text nodes `nodes` at the widths layout
    /// is expected to give them, in parallel. A width that turns out to be
    /// another costs only the time.
    pub fn break_ahead(&mut self, nodes: &[(&Node, f32)]) {
        let mut ahead: Vec<_> = nodes
            .iter()
            .filter_map(|&(n, width)| match &n.kind {
                NodeKind::Text { runs } => {
                    let entry = self.entries.remove(&node_key(n))?;
                    Some((n, runs, width, entry))
                }
                _ => None,
            })
            .collect();
        let fonts = self.shaper.fonts;
        ahead.par_iter_mut().for_each(|(_, runs, width, entry)| {
            entry.layout(fonts, runs, &LineBoxes::plain(*width));
        });
        let done = ahead.into_iter().map(|(n, _, _, e)| (node_key(n), e));
        self.entries.extend(done);
    }

    /// The error the render fails with when shaping its text failed.
    pub fn shaping_error(&self) -> Option<InkoxideError> {
        self.shaper
            .shapes
            .failure()
            .map(prepare::ShapingFailure::error)
    }

    /// The characters no font had, by the font of their text.
    pub fn missing(&self) -> BTreeMap<FontKey, BTreeSet<char>> {
        self.shaper.shapes.missing()
    }

    /// The glyph → text mappings of every paragraph shaped, for the PDF.
    /// Large documents have hundreds of thousands of allocations to free:
    /// with `parallel`, that is shared out too.
    pub fn into_unicode(self, parallel: bool) -> UnicodeMap {
        if parallel && self.entries.len() >= MANY_ENTRIES {
            self.entries.into_par_iter().for_each(drop);
        }
        self.shaper.unicode
    }

    /// The glyph → text mappings of the paragraphs shaped so far.
    pub fn unicode(&self) -> &UnicodeMap {
        &self.shaper.unicode
    }
}

impl<'s, S: TextShaper> TextCache<'s, S> {
    pub fn new(shaper: S, doc_lang: Option<&'s str>) -> Self {
        Self {
            shaper,
            doc_lang,
            entries: FastMap::default(),
            numbered: FastMap::default(),
        }
    }

    /// First glyph of a page-number placeholder in text node `node`, if it
    /// shows one.
    pub fn placeholder_glyph(&self, node: &Node) -> Option<u32> {
        let NodeKind::Text { runs } = &node.kind else {
            return None;
        };
        let e = self.entries.get(&node_key(node))?;
        e.prepared
            .segments
            .iter()
            .find(|s| runs[s.run as usize].shows_number())
            .map(|s| s.glyphs.start)
    }

    /// The line of text node `node`, broken in `boxes`, where run `run`
    /// starts, and how far below the node's content top the line ends;
    /// `None` when it is on none.
    pub fn line_of_run(
        &mut self,
        node: &Node,
        run: u32,
        boxes: &LineBoxes,
    ) -> Option<(usize, f32)> {
        let lines = self.layout_in(node, boxes)?;
        let e = self.entries.get(&node_key(node))?;
        let glyph = (e.prepared.segments.iter())
            .find(|s| s.run == run)?
            .glyphs
            .start;
        let i = lines.lines.iter().position(|l| glyph < l.end)?;
        Some((i, lines.lines[i].top + lines.lines[i].height))
    }

    /// Lays out flow paragraph `node` with `numbers` in place of its
    /// placeholders' stand-in digits, so its lines break, align and size at
    /// the width they take. Returns whether its numbers changed.
    pub fn set_numbers(&mut self, node: &Node, numbers: PageNumbers<'_>) -> bool {
        let NodeKind::Text { runs } = &node.kind else {
            return false;
        };
        let key = node_key(node);
        let shown: Vec<u32> = runs.iter().filter_map(|r| numbers.of(r)).collect();
        if self.numbered.get(&key).is_some_and(|(_, n)| *n == shown) {
            return false;
        }
        let Some(current) = self.entries.remove(&key) else {
            return false;
        };
        let (stand_in, used) = self
            .numbered
            .entry(key)
            .or_insert_with(|| (current, Vec::new()));
        *used = shown;
        let mut entry = stand_in.with_numbers(self.shaper.fonts(), runs, numbers);
        entry.prepared.placeholders = true;
        self.entries.insert(key, entry);
        true
    }

    /// The entry of text node `node`, shaped if it is not yet, and the
    /// fonts to lay it out with.
    fn entry(&mut self, node: &Node, runs: &[TextRun]) -> (&mut Entry, &FontSet<'_>) {
        let lang = self.doc_lang;
        let shaper = &mut self.shaper;
        let entry = self
            .entries
            .entry(node_key(node))
            .or_insert_with(|| Entry::shape(shaper, node, runs, lang));
        (entry, self.shaper.fonts())
    }

    /// The shaper, for text laid out outside paragraphs (SVG text).
    pub fn shaper(&mut self) -> &mut S {
        &mut self.shaper
    }

    /// The lines of text node `node` at `width`, cached.
    #[cfg(test)]
    pub fn layout(&mut self, node: &Node, width: f32) -> Option<Arc<LineLayout>> {
        self.layout_in(node, &LineBoxes::plain(width))
    }

    /// The lines of text node `node` in `boxes`, cached.
    pub fn layout_in(&mut self, node: &Node, boxes: &LineBoxes) -> Option<Arc<LineLayout>> {
        let NodeKind::Text { runs } = &node.kind else {
            return None;
        };
        let (entry, fonts) = self.entry(node, runs);
        Some(entry.layout(fonts, runs, boxes))
    }

    /// Read-only [`layout_in`](Self::layout_in) for painting (which runs
    /// in parallel): the cached layout in `boxes`, or one computed without
    /// caching, with the text and style it was broken from. Layout has
    /// already measured every painted text in its final boxes, so the
    /// fallback is rare.
    pub fn paragraph(
        &self,
        node: &Node,
        boxes: &LineBoxes,
    ) -> Option<(Arc<LineLayout>, &Prepared, &ParaStyle)> {
        let NodeKind::Text { runs } = &node.kind else {
            return None;
        };
        let e = self.entries.get(&node_key(node))?;
        Some(e.paragraph(self.shaper.fonts(), runs, boxes))
    }

    /// The glyphs of the fonts `wanted` that text nodes `nodes` use, once
    /// shaped, each with the text colours of the runs that draw it.
    pub fn glyph_colors(
        &self,
        nodes: &[&Node],
        wanted: impl Fn(FontKey) -> bool,
    ) -> color::UsedGlyphs {
        let mut out = color::UsedGlyphs::new();
        for node in nodes {
            let NodeKind::Text { runs } = &node.kind else {
                continue;
            };
            let Some(e) = self.entries.get(&node_key(node)) else {
                continue;
            };
            let p = &e.prepared;
            for seg in p.segments.iter().filter(|s| wanted(s.font)) {
                let Some(run) = runs.get(seg.run as usize) else {
                    continue;
                };
                let color = color::text_color(run.color.unwrap_or(crate::schema::BLACK));
                let glyphs = &p.glyphs[seg.glyphs.start as usize..seg.glyphs.end as usize];
                for g in glyphs {
                    out.entry((seg.font, g.id)).or_default().insert(color);
                }
            }
        }
        out
    }

    /// How many glyphs text node `node` draws as images, once it is
    /// shaped (at most): its inline objects and its glyphs of colour fonts.
    pub fn image_glyph_count(&self, node: &Node) -> usize {
        let fonts = self.shaper.fonts();
        self.entries.get(&node_key(node)).map_or(0, |e| {
            let p = &e.prepared;
            p.segments
                .iter()
                .filter(|s| s.object.is_some() || fonts.get(s.font).has_color())
                .map(|s| (s.glyphs.end - s.glyphs.start) as usize)
                .sum()
        })
    }

    /// At most the glyphs each run of text node `node` draws as a leader
    /// in `boxes`, by run, once it is shaped: they are made when a line is
    /// painted, so [`glyph_count`](Self::glyph_count) has none of them.
    /// Empty for a text without leaders.
    pub fn leader_glyphs(&self, node: &Node, boxes: &LineBoxes) -> Vec<u64> {
        let NodeKind::Text { runs } = &node.kind else {
            return Vec::new();
        };
        if runs.iter().all(|r| r.leader.is_none()) {
            return Vec::new();
        }
        let Some((_, p, style)) = self.paragraph(node, boxes) else {
            return Vec::new();
        };
        let fonts = self.shaper.fonts();
        let width = boxes.width + (-style.indent_in(boxes.width)).max(0.0);
        let mut most = vec![0u64; runs.len()];
        for seg in &p.segments {
            let run = &runs[seg.run as usize];
            if let Some(pattern) = &run.leader {
                let glyphs = paint::most_leader_glyphs(pattern, run, fonts.get(seg.font), width);
                most[seg.run as usize] = most[seg.run as usize].saturating_add(glyphs);
            }
        }
        most
    }

    /// How many glyphs text node `node` shaped to, once it is shaped.
    pub fn glyph_count(&self, node: &Node) -> Option<usize> {
        let e = self.entries.get(&node_key(node))?;
        Some(e.prepared.glyphs.len())
    }

    /// The glyphs text node `node` draws from its runs' fonts (not its
    /// inline objects), once it is shaped: each as its run, its font and
    /// its id, in order.
    pub fn run_glyphs(&self, node: &Node) -> impl Iterator<Item = (u32, FontKey, u16)> + '_ {
        let p = self.entries.get(&node_key(node)).map(|e| &e.prepared);
        p.into_iter().flat_map(|p| {
            let segments = p.segments.iter().filter(|s| s.object.is_none());
            segments.flat_map(move |s| {
                let glyphs = &p.glyphs[s.glyphs.start as usize..s.glyphs.end as usize];
                glyphs.iter().map(move |g| (s.run, s.font, g.id))
            })
        })
    }

    /// Text node `node` shaped, once it is.
    #[cfg(test)]
    pub fn prepared(&self, node: &Node) -> Option<(&Prepared, &ParaStyle)> {
        self.entries
            .get(&node_key(node))
            .map(|e| (&e.prepared, &e.style))
    }
}

impl<S: TextShaper> LeafMeasure for TextCache<'_, S> {
    fn measure(
        &mut self,
        node: &Node,
        known: Size<Option<f32>>,
        available: Size<AvailableSpace>,
    ) -> Size<f32> {
        let NodeKind::Text { runs } = &node.kind else {
            return Size::ZERO;
        };
        let (entry, fonts) = self.entry(node, runs);
        entry.measure(fonts, runs, known, available)
    }

    fn first_baseline(&mut self, node: &Node, width: f32) -> Option<f32> {
        first_baseline(&*self.layout_in(node, &LineBoxes::plain(width))?)
    }

    fn measure_lines(&mut self, node: &Node, boxes: &LineBoxes) -> Wrapped {
        self.layout_in(node, boxes)
            .map_or_else(Wrapped::default, |l| wrapped(&l, boxes))
    }
}

/// The baseline of the first of lines `l`, from the top of the content box.
fn first_baseline(l: &LineLayout) -> Option<f32> {
    l.lines.first().map(|line| line.top + line.ascent)
}

/// What text laid out in `boxes` reports to a float container: its height,
/// and the bottom of its last line set beside a float.
fn wrapped(l: &LineLayout, boxes: &LineBoxes) -> Wrapped {
    let wrapped = match l.wrapped_lines(boxes.width) {
        0 => 0.0,
        n => l.lines[n - 1].top + l.lines[n - 1].height,
    };
    Wrapped {
        height: l.height,
        wrapped,
    }
}

/// The text of one page's headers, footers and overlays, for laying them
/// out again with that page's numbers. Paragraphs with placeholders get the
/// numbers in place of their stand-in digits, and line layouts of their
/// own; the rest comes from the shared cache, which pages only read, so
/// they can be laid out in parallel.
pub(crate) struct PageText<'c, 's, S: TextShaper> {
    cache: &'c TextCache<'s, S>,
    numbers: PageNumbers<'c>,
    /// The paragraphs that show bookmark titles, as they read on each page.
    titled: &'c TitledText,
    /// Paragraphs with placeholders, by node.
    entries: FastMap<usize, Entry>,
}

impl<'c, 's, S: TextShaper> PageText<'c, 's, S> {
    pub fn new(
        cache: &'c TextCache<'s, S>,
        numbers: PageNumbers<'c>,
        titled: &'c TitledText,
    ) -> Self {
        Self {
            cache,
            numbers,
            titled,
            entries: FastMap::default(),
        }
    }

    /// The lines of text node `node` on this page, in the boxes `boxes`
    /// gives for the entry they are broken from: the shared one, or for a
    /// paragraph with placeholders, one with this page's numbers, whose
    /// lines it caches. Also returns those boxes.
    fn lines(
        &mut self,
        node: &Node,
        boxes: impl FnOnce(&Entry, &FontSet<'_>, &[TextRun]) -> LineBoxes,
    ) -> Option<(Arc<LineLayout>, LineBoxes)> {
        let titled = self.titled;
        let node = titled.on(node, self.numbers.current - 1);
        let NodeKind::Text { runs } = &node.kind else {
            return None;
        };
        let key = node_key(node);
        let shared = self.cache.entries.get(&key)?;
        let fonts = self.cache.shaper.fonts();
        if !shared.prepared.placeholders {
            let boxes = boxes(shared, fonts, runs);
            return Some((shared.layout_at(fonts, runs, &boxes), boxes));
        }
        let numbers = self.numbers;
        let own = self
            .entries
            .entry(key)
            .or_insert_with(|| shared.with_numbers(fonts, runs, numbers));
        let boxes = boxes(own, fonts, runs);
        Some((own.layout(fonts, runs, &boxes), boxes))
    }

    /// For a paragraph with placeholders measured on this page, or one
    /// that shows bookmark titles: its lines in `boxes`, and the text and
    /// style they were broken from.
    pub fn paragraph(
        &self,
        node: &Node,
        boxes: &LineBoxes,
    ) -> Option<(Arc<LineLayout>, &Prepared, &ParaStyle)> {
        let titled = self.titled;
        let shown = titled.on(node, self.numbers.current - 1);
        let NodeKind::Text { runs } = &shown.kind else {
            return None;
        };
        match self.entries.get(&node_key(shown)) {
            Some(e) => Some(e.paragraph(self.cache.shaper.fonts(), runs, boxes)),
            None if std::ptr::eq(shown, node) => None,
            None => self.cache.paragraph(shown, boxes),
        }
    }
}

impl<S: TextShaper> LeafMeasure for PageText<'_, '_, S> {
    fn measure(
        &mut self,
        node: &Node,
        known: Size<Option<f32>>,
        available: Size<AvailableSpace>,
    ) -> Size<f32> {
        self.lines(node, |e, fonts, runs| {
            LineBoxes::plain(e.width_in(fonts, runs, available.width))
        })
        .map_or(Size::ZERO, |(l, boxes)| leaf_size(&l, known, boxes.width))
    }

    fn first_baseline(&mut self, node: &Node, width: f32) -> Option<f32> {
        let (l, _) = self.lines(node, |_, _, _| LineBoxes::plain(width))?;
        first_baseline(&l)
    }

    fn measure_lines(&mut self, node: &Node, boxes: &LineBoxes) -> Wrapped {
        self.lines(node, |_, _, _| boxes.clone())
            .map_or_else(Wrapped::default, |(l, _)| wrapped(&l, boxes))
    }
}

#[cfg(test)]
mod tests;
