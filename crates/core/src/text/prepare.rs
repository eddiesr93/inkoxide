//! Width-independent text preparation: whitespace processing, hyphenation
//! points, font itemisation and shaping.
//!
//! The only user of the shaping library (harfrust): its fonts, plans and
//! buffers stay private to this file.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::ops::Range;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};

use unicode_linebreak::{linebreaks, BreakOpportunity};
use unicode_properties::{GeneralCategoryGroup, UnicodeGeneralCategory};

use super::hyphen::Hyphenator;
use super::kept::{self, FontsId};
use super::plain::{self, Joins};
use super::{
    BreakKind, BreakPoint, Glyph, PageNumbers, Para, Prepared, Segment, GLYPH_INVISIBLE,
    GLYPH_OBJECT, GLYPH_SPACE, GLYPH_TAB,
};
use crate::fonts::{Ask, FontKey, FontSet, LoadedFont};
use crate::hash::FastMap;
use crate::schema::{Direction, FontFeature, TextRun, WhiteSpace};
use crate::InkoxideError;

/// Soft hyphen: an invisible break opportunity that shows `-` when used.
pub(crate) const SHY: char = '\u{00AD}';

/// A character with no text of its own: a soft hyphen, a zero-width space
/// (U+200B), a word joiner (U+2060, U+FEFF), or a control character such as a
/// newline. Its glyphs draw nothing.
pub(super) fn no_text(c: char) -> bool {
    matches!(c, SHY | '\u{200B}' | '\u{2060}' | '\u{FEFF}') || c.is_control()
}

/// A character whose glyph draws nothing whether or not the font has one:
/// white space, one with [no text](no_text), a joiner, a direction mark or a
/// variation selector.
fn invisible(c: char) -> bool {
    no_text(c)
        || c.is_whitespace()
        || matches!(
            c,
            '\u{034F}'
                | '\u{061C}'
                | '\u{180B}'..='\u{180F}'
                | '\u{200C}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2061}'..='\u{206F}'
                | '\u{FE00}'..='\u{FE0F}'
                | '\u{E0000}'..='\u{E0FFF}'
        )
}

/// The text glyph `k` of `glyphs` stands for, on the first glyph of its
/// cluster (each glyph's `cluster` is a byte offset in `text`, ascending):
/// the cluster's text, up to the next cluster or `end`. `None` on the
/// cluster's other glyphs and on clusters with no text ([`no_text`]).
/// Shaping records it for `ToUnicode` and painting writes it as
/// `ActualText`, so the two agree.
pub(super) fn cluster_text<'t, G>(
    text: &'t str,
    glyphs: &[G],
    cluster: impl Fn(&G) -> u32,
    k: usize,
    end: usize,
) -> Option<&'t str> {
    let start = cluster(glyphs.get(k)?) as usize;
    let c = text.get(start..)?.chars().next()?;
    if no_text(c) || (k > 0 && cluster(&glyphs[k - 1]) as usize == start) {
        return None;
    }
    let next = glyphs[k + 1..]
        .iter()
        .map(|g| cluster(g) as usize)
        .find(|&n| n != start)
        .unwrap_or(end);
    text.get(start..next.max(start + c.len_utf8()).min(text.len()))
}

/// Stand-in digits laid out in place of page-number placeholders until the
/// page count is known. Headers, footers and overlays are laid out again
/// on every page with the real numbers ([`fill_numbers`]), and flow text
/// with the numbers of its page; flow text painted on several pages
/// (fixed, or in a table's header rows) keeps this width.
pub(crate) const PLACEHOLDER_TEXT: &str = "999";

/// The text of an image run: U+FFFC OBJECT REPLACEMENT CHARACTER.
const OBJECT_TEXT: &str = "\u{FFFC}";

/// The text of a note run: U+200D ZERO WIDTH JOINER, which line breaking
/// keeps with the character before it (or, after a space, the one after
/// it), so a note never splits a word or stands alone on a line.
const NOTE_TEXT: &str = "\u{200D}";

/// The text of a leader run: U+2060 WORD JOINER, which line breaking keeps
/// with the characters on both sides, so a leader stays on the line of
/// the page number it leads to.
const LEADER_TEXT: &str = "\u{2060}";

pub(crate) struct ParagraphOptions<'a> {
    pub white_space: WhiteSpace,
    pub direction: Direction,
    /// Whether runs without their own `hyphenate` are hyphenated.
    pub hyphenate: bool,
    /// Language code to hyphenate in (only set when patterns exist).
    pub lang: Option<&'a str>,
    /// Shaped top to bottom (upright text in a vertical SVG text): the
    /// advances are vertical, and there is no bidi.
    pub vertical: bool,
    pub hyphenator: &'a dyn Hyphenator,
    pub runs: &'a [TextRun],
    /// The images of image runs.
    pub objects: &'a super::InlineObjects,
}

/// Combining marks stay in the font of their base character.
pub(super) fn is_mark(c: char) -> bool {
    matches!(c as u32, 0x0300..=0x036F | 0x1AB0..=0x1AFF | 0x1DC0..=0x1DFF | 0x20D0..=0x20FF | 0xFE20..=0xFE2F)
}

/// A character that belongs to the letter before it: a combining mark (a
/// virama, a nukta, an accent of decomposed text) or a zero-width joiner
/// or non-joiner. A word to hyphenate takes it in, and no hyphen goes
/// before it.
fn extends_letter(c: char) -> bool {
    matches!(c, '\u{200C}' | '\u{200D}') || c.general_category_group() == GeneralCategoryGroup::Mark
}

/// Tab stops of `pre` and `pre-wrap` text, in spaces (CSS `tab-size`).
const TAB_SIZE: f32 = 8.0;

/// White space that collapses in `normal`, `nowrap` and `pre-line`: the
/// space, tab and line-break characters CSS collapses, and the other
/// control and separator characters, which have no glyph of their own.
/// Other spaces (thin, em, figure, ideographic, no-break, …) keep their
/// width and their line-breaking class.
fn collapses(c: char) -> bool {
    c.is_whitespace() && (c.is_ascii() || c.is_control() || matches!(c, '\u{2028}' | '\u{2029}'))
}

/// Builds the paragraph text from the runs. Returns the text and, per run,
/// its byte range in it.
fn build_text(opts: &ParagraphOptions<'_>) -> (String, Vec<(usize, usize)>) {
    let mut text = String::new();
    let mut ranges = Vec::with_capacity(opts.runs.len());
    let mut last_was_space = true;
    for run in opts.runs {
        let start = text.len();
        if run.is_mark() {
            text.push_str(if run.is_icon() {
                NOTE_TEXT
            } else {
                LEADER_TEXT
            });
            ranges.push((start, text.len()));
            continue;
        }
        let src: &str = match (run.shows_number(), &run.image) {
            (true, _) => PLACEHOLDER_TEXT,
            (false, Some(_)) => OBJECT_TEXT,
            (false, None) => run.text.as_deref().unwrap_or(""),
        };
        match opts.white_space {
            WhiteSpace::Pre | WhiteSpace::PreWrap => {
                text.extend(src.chars().filter(|&c| c != '\r'));
            }
            WhiteSpace::Normal | WhiteSpace::NoWrap | WhiteSpace::PreLine => {
                for c in src.chars() {
                    if c == '\n' {
                        if text.ends_with(' ') && text.len() > start {
                            text.pop();
                        }
                        text.push('\n');
                        last_was_space = true;
                    } else if collapses(c) {
                        if !last_was_space {
                            text.push(' ');
                            last_was_space = true;
                        }
                    } else {
                        text.push(c);
                        last_was_space = false;
                    }
                }
            }
        }
        if let Some(lang) = opts.lang {
            if run.hyphenate.unwrap_or(opts.hyphenate)
                && !matches!(opts.white_space, WhiteSpace::Pre | WhiteSpace::NoWrap)
                && !run.shows_number()
                && run.image.is_none()
            {
                let hyphenated = insert_soft_hyphens(&text[start..], opts.hyphenator, lang);
                text.truncate(start);
                text.push_str(&hyphenated);
            }
        }
        ranges.push((start, text.len()));
    }
    (text, ranges)
}

/// Inserts U+00AD at hyphenation points of words longer than five
/// characters: letters and the marks and joiners that extend them.
fn insert_soft_hyphens(s: &str, hyphenator: &dyn Hyphenator, lang: &str) -> String {
    let mut out = String::with_capacity(s.len() + s.len() / 4);
    let mut word_start: Option<usize> = None;
    let flush = |out: &mut String, word: &str| {
        if word.chars().count() > 5 {
            let mut last = 0;
            for at in hyphenator.hyphenate(word, lang) {
                if word[at..].starts_with(extends_letter) {
                    continue;
                }
                out.push_str(&word[last..at]);
                out.push(SHY);
                last = at;
            }
            out.push_str(&word[last..]);
        } else {
            out.push_str(word);
        }
    };
    for (i, c) in s.char_indices() {
        if c.is_alphabetic() || (word_start.is_some() && extends_letter(c)) {
            word_start.get_or_insert(i);
        } else {
            if let Some(ws) = word_start.take() {
                flush(&mut out, &s[ws..i]);
            }
            out.push(c);
        }
    }
    if let Some(ws) = word_start {
        flush(&mut out, &s[ws..]);
    }
    out
}

/// Chooses a font for every character: the run's font if it has the glyph,
/// else the first fallback that has it, else the run's font (`.notdef`).
/// An emoji sequence takes one font for all its characters
/// ([`super::emoji::font`]).
/// An image run is a segment of its own, with its object.
fn itemize(
    text: &str,
    run_ranges: &[(usize, usize)],
    runs: &[TextRun],
    fonts: &FontSet<'_>,
    levels: Option<&[u8]>,
    objects: &super::InlineObjects,
) -> (Vec<Segment>, Vec<super::objects::InlineObject>) {
    let level_at = |i: usize| levels.map_or(0, |l| l[i]);
    let mut segs: Vec<Segment> = Vec::new();
    let mut objs = Vec::new();
    for (ri, (&(start, end), run)) in run_ranges.iter().zip(runs).enumerate() {
        let Some(primary) = run.font_key.or_else(|| fonts.key(&run.font)) else {
            continue;
        };
        if run.is_mark() {
            segs.push(Segment::new(ri, primary, level_at(start), start..end));
            continue;
        }
        if let Some(object) = objects.of_run(run).filter(|_| start < end) {
            let mut seg = Segment::new(ri, primary, level_at(start), start..end);
            seg.object = Some(objs.len() as u32);
            objs.push(object);
            segs.push(seg);
            continue;
        }
        let mut current: Option<(FontKey, usize)> = None;
        let mut level = 0u8;
        let mut sequences = super::emoji::sequences(&text[start..end])
            .into_iter()
            .peekable();
        let mut emoji = objects
            .emoji_in(&text[start..end], run)
            .into_iter()
            .peekable();
        let mut skip_to = 0;
        let mut sequence: Option<(usize, FontKey)> = None;
        for (off, c) in text[start..end].char_indices() {
            let i = start + off;
            if off < skip_to {
                continue;
            }
            if let Some((r, object)) = emoji.next_if(|(r, _)| r.start == off) {
                if let Some((f, s)) = current.take() {
                    segs.push(Segment::new(ri, f, level, s..i));
                }
                let mut seg = Segment::new(ri, primary, level_at(i), i..start + r.end);
                seg.object = Some(objs.len() as u32);
                objs.push(object);
                segs.push(seg);
                skip_to = r.end;
                while sequences.next_if(|q| q.range.start < r.end).is_some() {}
                sequence = None;
                continue;
            }
            sequence = sequence.filter(|&(e, _)| i < e);
            if let Some(q) = sequences.next_if(|q| q.range.start == off) {
                sequence = Some((start + q.range.end, super::emoji::font(&q, primary, fonts)));
            }
            let neutral = c.is_whitespace() || c == SHY || c.is_control() || is_mark(c);
            let lvl = level_at(i);
            if let Some((f, s)) = current {
                if lvl != level {
                    segs.push(Segment::new(ri, f, level, s..i));
                    current = None;
                }
            }
            level = lvl;
            let font = match current {
                _ if sequence.is_some() => sequence.map_or(primary, |(_, f)| f),
                Some((f, _)) if neutral => f,
                _ if fonts.get(primary).glyph(c).is_some() || neutral => primary,
                _ if fonts.get(primary).is_deferred() => primary,
                _ => fonts
                    .fallback(primary, |f| fonts.get(f).glyph(c).is_some())
                    .unwrap_or(primary),
            };
            match current {
                Some((f, _)) if f == font => {}
                Some((f, s)) => {
                    segs.push(Segment::new(ri, f, level, s..i));
                    current = Some((font, i));
                }
                None => current = Some((font, i)),
            }
        }
        if let Some((f, s)) = current {
            segs.push(Segment::new(ri, f, level, s..end));
        }
    }
    for seg in &mut segs {
        seg.font = fonts.variant(seg.font, Ask::sized(runs[seg.run as usize].size));
    }
    (segs, objs)
}

/// A shaped glyph in font units, relative to its word.
#[derive(Debug, Clone, Copy)]
pub(super) struct UnitGlyph {
    id: u16,
    /// Along the direction shaped: down, in vertical text.
    advance: i32,
    x_offset: i32,
    y_offset: i32,
    /// Byte offset of the cluster within the word.
    cluster: u32,
    /// The [`Glyph::flags`] of its character.
    flags: u8,
    /// The last glyph of its cluster, which letter spacing goes after.
    last: bool,
}

impl UnitGlyph {
    /// The glyph at a font's `scale`, in a word that starts at byte `start`
    /// of its paragraph.
    pub fn at_size(&self, start: u32, scale: f32, letter_spacing: f32) -> Glyph {
        Glyph {
            id: self.id,
            advance: if self.flags & GLYPH_INVISIBLE != 0 {
                0.0
            } else {
                self.advance as f32 * scale + if self.last { letter_spacing } else { 0.0 }
            },
            x_offset: self.x_offset as f32 * scale,
            y_offset: self.y_offset as f32 * scale,
            cluster: start + self.cluster,
            flags: self.flags,
        }
    }
}

/// The [`Glyph::flags`] of a glyph of character `c`.
fn flags_of(c: char) -> u8 {
    let mut flags = 0;
    if c == ' ' || c == '\u{00A0}' {
        flags |= GLYPH_SPACE;
    }
    if no_text(c) {
        flags |= GLYPH_INVISIBLE;
    }
    if c == '\t' {
        flags |= GLYPH_TAB;
    }
    flags
}

/// Most glyphs shaping may add, in one render, beyond one per byte of the
/// text shaped: a memory guard like `MAX_PAGES`. Text shapes to about one
/// glyph per byte or fewer (ligatures merge glyphs, and a mark is bytes of
/// its own); a font whose layout tables multiply glyphs would otherwise
/// turn a few kilobytes of text into gigabytes. About 100 MB of glyphs.
pub(crate) const MAX_EXTRA_GLYPHS: u64 = 1 << 22;

/// Why shaping stopped a render, and the id of the font being shaped.
/// Shaping has no error path (the layout engine measures text through a
/// callback), so the first failure is kept in the render's
/// [`ShapeCache`]s, the text after it is not shaped, and `render` returns
/// it as a font error once layout is done.
pub(crate) struct ShapingFailure {
    font: String,
    cause: ShapingCause,
}

impl ShapingFailure {
    pub fn error(&self) -> InkoxideError {
        let what = match self.cause {
            ShapingCause::Panicked => "the shaper panicked".to_string(),
            ShapingCause::Refused => "the shaper refused the text".to_string(),
            ShapingCause::TooManyGlyphs => format!(
                "the text shaped to more than {MAX_EXTRA_GLYPHS} glyphs beyond one per byte"
            ),
        };
        InkoxideError::Font(format!(
            "font `{}`: {what}; the font's layout tables may be malformed",
            self.font
        ))
    }
}

enum ShapingCause {
    /// The shaper panicked: a backstop, as no font is known to make it.
    Panicked,
    /// The shaper refused the text.
    Refused,
    /// The render's text shaped to more than [`MAX_EXTRA_GLYPHS`] extra
    /// glyphs.
    TooManyGlyphs,
}

/// What the words of a [`Group`] have in common: font, direction (`None`:
/// guessed from the text), feature set ([`ShapeCache::features`]) and
/// [`Kind`].
type GroupKey = (FontKey, Option<harfrust::Direction>, FeatureSet, Kind);

/// How the words of a [`Group`] are given: as shaped, plain
/// (`plain.rs`), or plain and still to hyphenate in a language of
/// [`ShapeCache::langs`].
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum Kind {
    Shaped,
    Plain,
    Hyphenated(u32),
}

/// The words seen so far in one font, direction, feature set and language:
/// each to its place in [`ShapeCache::words`].
struct Group {
    key: GroupKey,
    words: FastMap<Box<str>, u32>,
    /// The place of the space, looked up between every two words.
    space: Option<u32>,
}

/// A word of a [`Group`]: its glyphs are `glyphs` of [`ShapeCache::units`].
struct Word {
    glyphs: Range<u32>,
    /// What a plain word is besides its glyphs; `None` for a word that is
    /// not plain, which is not shaped, or one of a [`Kind::Shaped`] group.
    plain: Option<PlainWord>,
    /// The last [`Shapes::render`] it was used in.
    used: u32,
}

struct PlainWord {
    /// With its soft hyphens.
    text: Box<str>,
    joins: Joins,
    breaks: Box<[BreakPoint]>,
}

/// Index of a run's OpenType features in [`ShapeCache::features`]; 0 is
/// none. Validation bounds the different sets of a document's text, and
/// `ImageSet::lay_out_text` those of its SVGs.
pub(super) type FeatureSet = u16;

/// A render's fonts as the shaper reads them, each at its instance's
/// location, indexed by [`FontKey`]: taken once per render and shared by
/// every [`ShapeCache`] (one per shaping thread). The fonts keep the layout
/// data the shaper derives from them, so the threads share that too.
#[derive(Clone)]
pub(super) struct Faces {
    fonts: Arc<[harfrust::Font]>,
    id: Arc<FontsId>,
}

impl Faces {
    pub fn load(fonts: &FontSet<'_>) -> Self {
        let each = || fonts.fonts.iter();
        Self {
            fonts: each().map(|f| f.shaping_font().clone()).collect(),
            id: Arc::new(each().map(|f| (f.digest(), f.is_deferred())).collect()),
        }
    }
}

/// Per-thread shaping cache: its [`Shapes`], and what the render's text has
/// come to. Documents repeat words constantly (table cells, numbers, common
/// vocabulary), so shaping word by word and reusing results removes most
/// shaping work.
pub(super) struct ShapeCache {
    faces: Faces,
    shapes: Shapes,
    /// Glyphs the render's text has shaped to beyond one per byte, shared
    /// by the caches of its threads: against [`MAX_EXTRA_GLYPHS`].
    extra: Arc<AtomicU64>,
    /// The first [`ShapingFailure`] of the render, shared like `extra`.
    failure: Arc<OnceLock<ShapingFailure>>,
    /// The characters of the render's text that were shaped to `.notdef`, by
    /// the font of their text, shared like `extra`.
    missing: Arc<Mutex<BTreeMap<FontKey, BTreeSet<char>>>>,
}

/// Most of what [`Shapes`] may hold to be kept for another render: words,
/// glyphs, bytes of text, and groups or plans. A set that has grown past
/// one is dropped, and the next render starts another: at most some 3 MB
/// each, and far less for the documents of one template.
const MAX_KEPT_WORDS: usize = 1 << 13;
/// See [`MAX_KEPT_WORDS`].
const MAX_KEPT_GLYPHS: usize = 1 << 16;
/// See [`MAX_KEPT_WORDS`].
const MAX_KEPT_GROUPS: usize = 64;

/// Shape plans per (font, features, direction, script) and shaped words per
/// (font, direction, features, text), kept from one render to the next with
/// the same fonts ([`super::kept`]).
pub(super) struct Shapes {
    /// Tells the renders these were kept across apart: a word is
    /// [`Word::used`] in one.
    render: u32,
    /// Bytes of the text of `words`.
    bytes: usize,
    /// Whether a word was hyphenated with patterns of the render's own.
    own_patterns: bool,
    plans: FastMap<
        (
            FontKey,
            FeatureSet,
            harfrust::Direction,
            Option<harfrust::Script>,
        ),
        harfrust::ShapePlan,
    >,
    groups: Vec<Group>,
    /// Each group's place in `groups`.
    group_of: FastMap<GroupKey, u32>,
    /// The languages words are hyphenated in, by [`Kind::Hyphenated`]: with
    /// the built-in patterns (true), or the render's own.
    langs: Vec<(Box<str>, bool)>,
    words: Vec<Word>,
    /// The glyphs of every word.
    units: Vec<UnitGlyph>,
    /// The feature sets of the runs shaped so far, by [`FeatureSet`]; the
    /// first is empty.
    features: Vec<Box<[harfrust::Feature]>>,
    /// Each run's features, sorted by tag, to their [`FeatureSet`].
    feature_sets: HashMap<Box<[FontFeature]>, FeatureSet>,
}

impl Shapes {
    fn new() -> Self {
        Self {
            render: 0,
            bytes: 0,
            own_patterns: false,
            plans: FastMap::default(),
            groups: Vec::new(),
            group_of: FastMap::default(),
            langs: Vec::new(),
            words: Vec::new(),
            units: Vec::new(),
            features: vec![Box::default()],
            feature_sets: HashMap::new(),
        }
    }

    /// Whether another render may use these: what they hold is the same in
    /// any with the same fonts, and not too much.
    fn worth_keeping(&self) -> bool {
        !self.own_patterns
            && !self.words.is_empty()
            && self.render < u32::MAX
            && self.words.len() <= MAX_KEPT_WORDS
            && self.units.len() <= MAX_KEPT_GLYPHS
            && self.bytes <= MAX_KEPT_GLYPHS
            && self.groups.len().max(self.plans.len()) <= MAX_KEPT_GROUPS
            && self.features.len() <= MAX_KEPT_GROUPS
    }
}

impl Drop for ShapeCache {
    /// Leaves the words for the next render, unless shaping failed.
    fn drop(&mut self) {
        if self.failure.get().is_none() && self.shapes.worth_keeping() && !std::thread::panicking()
        {
            let shapes = std::mem::replace(&mut self.shapes, Shapes::new());
            kept::WORDS.leave((*self.faces.id).clone(), shapes);
        }
    }
}

impl ShapeCache {
    /// A cache for a render with `faces`, with the words another left.
    pub fn new(faces: Faces) -> Self {
        let mut shapes = kept::WORDS.take(&faces.id).unwrap_or_else(Shapes::new);
        shapes.render += 1;
        Self {
            faces,
            shapes,
            extra: Arc::default(),
            failure: Arc::default(),
            missing: Arc::default(),
        }
    }

    /// The [`FeatureSet`] of `run`'s `fontFeatures`.
    pub fn feature_set(&mut self, run: &TextRun) -> FeatureSet {
        let Some(list) = run.font_features.as_deref().filter(|f| !f.is_empty()) else {
            return 0;
        };
        let mut sorted = list.to_vec();
        sorted.sort_by(|a, b| a.tag.cmp(&b.tag));
        if let Some(&set) = self.shapes.feature_sets.get(sorted.as_slice()) {
            return set;
        }
        let features = sorted
            .iter()
            .filter_map(|f| {
                let tag: [u8; 4] = f.tag.as_bytes().try_into().ok()?;
                Some(harfrust::Feature::new(
                    crate::fonts::opentype_tag(tag),
                    f.value,
                    ..,
                ))
            })
            .collect();
        let set = FeatureSet::try_from(self.shapes.features.len()).unwrap_or(FeatureSet::MAX);
        self.shapes.features.push(features);
        self.shapes.feature_sets.insert(sorted.into(), set);
        set
    }

    /// An empty cache for another thread of the same render: the same
    /// faces, and the same count of extra glyphs.
    pub fn sibling(&self) -> Self {
        let mut cache = Self::new(self.faces.clone());
        cache.extra = self.extra.clone();
        cache.failure = self.failure.clone();
        cache.missing = self.missing.clone();
        cache
    }

    /// The first failure shaping the render's text, if any.
    pub fn failure(&self) -> Option<&ShapingFailure> {
        self.failure.get()
    }

    /// The characters no font had, by the font of their text.
    pub fn missing(&self) -> BTreeMap<FontKey, BTreeSet<char>> {
        self.missing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Records the characters of `word` that `font` drew as `.notdef`.
    fn miss(&self, key: FontKey, font: &LoadedFont<'_>, word: &str, glyphs: &[UnitGlyph]) {
        if font.is_deferred() || glyphs.iter().all(|g| g.id != 0) {
            return;
        }
        let mut missing = self.missing.lock().unwrap_or_else(PoisonError::into_inner);
        for (k, _) in glyphs.iter().enumerate().filter(|(_, g)| g.id == 0) {
            let start = glyphs[k].cluster as usize;
            let next = glyphs[k..].iter().map(|g| g.cluster as usize);
            let end = next.into_iter().find(|&n| n > start).unwrap_or(word.len());
            let lacks = |c: &char| !invisible(*c) && font.glyph(*c).is_none();
            let chars: Vec<char> = word[start..end].chars().filter(lacks).collect();
            if !chars.is_empty() {
                missing.entry(key).or_default().extend(chars);
            }
        }
    }

    /// Keeps `cause` as the render's failure, unless it has one already.
    fn fail(&self, font: &LoadedFont<'_>, cause: ShapingCause) {
        let _ = self.failure.set(ShapingFailure {
            font: font.id.to_string(),
            cause,
        });
    }

    /// Counts `glyphs` shaped from `bytes` of text; false once the render's
    /// text has shaped to more than [`MAX_EXTRA_GLYPHS`] extra glyphs.
    fn spend(&self, glyphs: usize, bytes: usize) -> bool {
        let extra = glyphs.saturating_sub(bytes) as u64;
        extra == 0 || self.extra.fetch_add(extra, Ordering::Relaxed) + extra <= MAX_EXTRA_GLYPHS
    }

    /// The group of the plain words of a font, direction and feature set,
    /// hyphenated in `lang`.
    pub fn group(
        &mut self,
        font: FontKey,
        dir: Option<harfrust::Direction>,
        set: FeatureSet,
        hyphenation: Option<(&dyn Hyphenator, &str)>,
    ) -> u32 {
        let kind = match hyphenation {
            None => Kind::Plain,
            Some((h, lang)) => {
                let builtin = h.is_builtin();
                self.shapes.own_patterns |= !builtin;
                let langs = &mut self.shapes.langs;
                let known = langs
                    .iter()
                    .position(|(l, b)| **l == *lang && *b == builtin);
                let at = known.unwrap_or_else(|| {
                    langs.push((lang.into(), builtin));
                    langs.len() - 1
                });
                Kind::Hyphenated(at as u32)
            }
        };
        self.group_at((font, dir, set, kind))
    }

    fn group_at(&mut self, key: GroupKey) -> u32 {
        let next = self.shapes.groups.len() as u32;
        let at = *self.shapes.group_of.entry(key).or_insert(next);
        if at == next {
            self.shapes.groups.push(Group {
                key,
                words: FastMap::default(),
                space: None,
            });
        }
        at
    }

    /// The place of plain word `token` of group `group`, hyphenated with
    /// `hyphenation`; shaped the first time it is seen, recording glyph →
    /// text mappings. `None` when it is not plain, or the shaper refuses
    /// it, panics, or gives it more glyphs than it has bytes: the
    /// paragraph is then prepared the long way, which counts those and
    /// says what failed.
    pub fn plain_word(
        &mut self,
        group: u32,
        token: &str,
        fonts: &FontSet<'_>,
        hyphenation: Option<(&dyn Hyphenator, &str)>,
        unicode: &mut super::UnicodeMap,
    ) -> Option<u32> {
        let g = &self.shapes.groups[group as usize];
        let space = token == " ";
        let known = if space {
            g.space
        } else {
            g.words.get(token).copied()
        };
        let (key, dir, set, _) = g.key;
        if let Some(at) = known {
            self.shapes.words[at as usize].plain.as_ref()?;
            self.use_word(at, None, key, fonts, unicode);
            return Some(at);
        }
        let start = self.shapes.units.len();
        let plain = catch_unwind(AssertUnwindSafe(|| {
            let text = match hyphenation {
                Some((h, lang)) => insert_soft_hyphens(token, h, lang).into(),
                None => Box::from(token),
            };
            if !plain::is_plain(&text, fonts.get(key)) {
                return None;
            }
            let (joins, breaks) = plain::line_breaks_of(&text)?;
            let glyphs = self.shape(fonts, key, &text, dir, set, unicode)?;
            if glyphs.len() > text.len() {
                return None;
            }
            let breaks = breaks
                .into_iter()
                .filter_map(|(at, kind)| {
                    let glyph = glyphs.partition_point(|g| (g.cluster as usize) < at);
                    let found = glyphs.get(glyph).is_some_and(|g| g.cluster as usize == at);
                    found.then_some(BreakPoint {
                        glyph: glyph as u32,
                        kind,
                    })
                })
                .collect();
            self.shapes.units.extend(glyphs);
            Some(PlainWord {
                text,
                joins,
                breaks,
            })
        }))
        .unwrap_or_default();
        let at = self.shapes.words.len() as u32;
        let is_plain = plain.is_some();
        self.shapes.bytes += token.len();
        self.shapes.words.push(Word {
            glyphs: start as u32..self.shapes.units.len() as u32,
            plain,
            used: self.shapes.render,
        });
        let g = &mut self.shapes.groups[group as usize];
        if space {
            g.space = Some(at);
        } else {
            g.words.insert(token.into(), at);
        }
        is_plain.then_some(at)
    }

    /// The plain word at `at` ([`Self::plain_word`]).
    pub fn shaped(&self, at: u32) -> plain::ShapedWord<'_> {
        let word = &self.shapes.words[at as usize];
        let plain = word.plain.as_ref().expect("a plain word");
        plain::ShapedWord {
            text: &plain.text,
            glyphs: &self.shapes.units[word.glyphs.start as usize..word.glyphs.end as usize],
            breaks: &plain.breaks,
            joins: plain.joins,
        }
    }

    /// The glyphs of `word` in `font`, shaped the first time it is seen,
    /// recording glyph → text mappings; `None` when the shaper refuses it.
    fn word(
        &mut self,
        fonts: &FontSet<'_>,
        key: FontKey,
        word: &str,
        dir: Option<harfrust::Direction>,
        set: FeatureSet,
        unicode: &mut super::UnicodeMap,
    ) -> Option<&[UnitGlyph]> {
        let group = self.group_at((key, dir, set, Kind::Shaped)) as usize;
        let at = if let Some(&at) = self.shapes.groups[group].words.get(word) {
            self.use_word(at, Some(word), key, fonts, unicode);
            at
        } else {
            let glyphs = self.shape(fonts, key, word, dir, set, unicode)?;
            let start = self.shapes.units.len() as u32;
            self.shapes.units.extend(glyphs);
            let at = self.shapes.words.len() as u32;
            self.shapes.words.push(Word {
                glyphs: start..self.shapes.units.len() as u32,
                plain: None,
                used: self.shapes.render,
            });
            self.shapes.bytes += word.len();
            self.shapes.groups[group].words.insert(word.into(), at);
            at
        };
        let range = &self.shapes.words[at as usize].glyphs;
        Some(&self.shapes.units[range.start as usize..range.end as usize])
    }

    /// Shapes `word` in `font`, recording glyph → text mappings.
    /// Glyphs come back in logical order (clusters ascending) whatever
    /// the direction; painting reverses right-to-left runs. Top to bottom,
    /// the advances are the vertical ones, down.
    /// `None` when the shaper refuses it.
    fn shape(
        &mut self,
        fonts: &FontSet<'_>,
        key: FontKey,
        word: &str,
        dir: Option<harfrust::Direction>,
        set: FeatureSet,
        unicode: &mut super::UnicodeMap,
    ) -> Option<Vec<UnitGlyph>> {
        let font = &self.faces.fonts[usize::from(key)];
        let mut buf = harfrust::Buffer::new();
        buf.push_str(word);
        buf.guess_segment_properties();
        if let Some(dir) = dir {
            buf.set_direction(dir);
        }
        let reversed = buf.direction() == harfrust::Direction::RightToLeft && dir.is_some();
        let vertical = buf.direction() == harfrust::Direction::TopToBottom;
        let features = self
            .shapes
            .features
            .get(usize::from(set))
            .map_or(&[][..], |f| &f[..]);
        let plan = self
            .shapes
            .plans
            .entry((key, set, buf.direction(), buf.script()))
            .or_insert_with(|| {
                harfrust::ShapePlan::new(font, buf.direction(), buf.script(), None, features)
            });
        let options = harfrust::ShapeOptions::new()
            .plan(Some(plan))
            .features(features);
        harfrust::shape(&harfrust::ShaperFont::new(font), &mut buf, options).ok()?;
        let mut glyphs: Vec<UnitGlyph> = buf
            .glyph_infos()
            .iter()
            .zip(buf.glyph_positions())
            .map(|(i, p)| UnitGlyph {
                id: i.glyph_id as u16,
                advance: if vertical { -p.y_advance } else { p.x_advance },
                x_offset: p.x_offset,
                y_offset: p.y_offset,
                cluster: i.cluster,
                flags: flags_of(word[i.cluster as usize..].chars().next().unwrap_or(' ')),
                last: true,
            })
            .collect();
        if reversed {
            glyphs.reverse();
        }
        for k in 1..glyphs.len() {
            glyphs[k - 1].last = glyphs[k - 1].cluster != glyphs[k].cluster;
        }
        self.record(key, fonts, word, &glyphs, unicode);
        Some(glyphs)
    }

    /// Records the glyph → text mappings of `word` in the font `key`, and
    /// the characters that font does not have.
    fn record(
        &self,
        key: FontKey,
        fonts: &FontSet<'_>,
        word: &str,
        glyphs: &[UnitGlyph],
        unicode: &mut super::UnicodeMap,
    ) {
        self.miss(key, fonts.get(key), word, glyphs);
        for (k, g) in glyphs.iter().enumerate() {
            if let Some(text) = cluster_text(word, glyphs, |u| u.cluster, k, word.len()) {
                unicode.record(key, g.id, text);
            }
        }
    }

    /// Notes that the render uses the word at `at`, of text `word` (or its
    /// own, for a plain one): the first time, what it draws is
    /// [recorded](Self::record), as when it is shaped.
    fn use_word(
        &mut self,
        at: u32,
        word: Option<&str>,
        key: FontKey,
        fonts: &FontSet<'_>,
        unicode: &mut super::UnicodeMap,
    ) {
        let render = self.shapes.render;
        let known = &mut self.shapes.words[at as usize];
        if known.used == render {
            return;
        }
        known.used = render;
        let known = &self.shapes.words[at as usize];
        let glyphs = &self.shapes.units[known.glyphs.start as usize..known.glyphs.end as usize];
        let own = known.plain.as_ref().map(|p| &*p.text);
        if let Some(text) = word.or(own) {
            self.record(key, fonts, text, glyphs, unicode);
        }
    }
}

/// Splits text into shaping units: maximal runs of non-spaces, and single
/// spaces and tabs.
fn words(s: &str) -> impl Iterator<Item = (usize, &str)> {
    let b = s.as_bytes();
    let mut i = 0;
    std::iter::from_fn(move || {
        if i >= b.len() {
            return None;
        }
        let start = i;
        if matches!(b[i], b' ' | b'\t') {
            i += 1;
        } else {
            while i < b.len() && !matches!(b[i], b' ' | b'\t') {
                i += 1;
            }
        }
        Some((start, &s[start..i]))
    })
}

/// Shapes the paragraph. `unicode` receives glyph → text mappings for the
/// PDF `ToUnicode` `CMaps`.
pub(crate) fn prepare(
    opts: &ParagraphOptions<'_>,
    fonts: &FontSet<'_>,
    cache: &mut ShapeCache,
    unicode: &mut super::UnicodeMap,
) -> Prepared {
    plain::prepare(opts, fonts, cache, unicode)
        .unwrap_or_else(|| prepare_any(opts, fonts, cache, unicode))
}

/// [`prepare`] for any paragraph, character by character.
pub(super) fn prepare_any(
    opts: &ParagraphOptions<'_>,
    fonts: &FontSet<'_>,
    cache: &mut ShapeCache,
    unicode: &mut super::UnicodeMap,
) -> Prepared {
    let (text, run_ranges) = build_text(opts);
    let (levels, rtl) = if opts.vertical {
        (None, false)
    } else {
        bidi_levels(&text, opts.direction)
    };
    let bidi = levels
        .as_ref()
        .is_some_and(|l| l.iter().any(|v| v % 2 == 1));
    let (mut segments, objects) = itemize(
        &text,
        &run_ranges,
        opts.runs,
        fonts,
        levels.as_deref(),
        opts.objects,
    );
    let mut glyphs: Vec<Glyph> = Vec::with_capacity(text.len());

    let sets: Vec<FeatureSet> = opts.runs.iter().map(|r| cache.feature_set(r)).collect();
    for seg in &mut segments {
        if let Some(o) = seg.object {
            let first = glyphs.len() as u32;
            glyphs.push(Glyph {
                id: 0,
                advance: if opts.vertical {
                    objects[o as usize].height
                } else {
                    objects[o as usize].width
                },
                x_offset: 0.0,
                y_offset: 0.0,
                cluster: seg.text.start,
                flags: GLYPH_OBJECT,
            });
            seg.glyphs = first..first + 1;
            continue;
        }
        let run = &opts.runs[seg.run as usize];
        if run.is_mark() {
            if let Some(pattern) = &run.leader {
                let font = fonts.get(seg.font);
                let mut buf = [0; 4];
                for c in pattern.chars() {
                    if let Some(g) = font.glyph(c).filter(|_| !font.is_deferred()) {
                        unicode.record(seg.font, g, c.encode_utf8(&mut buf));
                    }
                }
            }
            let first = glyphs.len() as u32;
            glyphs.push(Glyph {
                id: 0,
                advance: 0.0,
                x_offset: 0.0,
                y_offset: 0.0,
                cluster: seg.text.start,
                flags: GLYPH_OBJECT,
            });
            seg.glyphs = first..first + 1;
            continue;
        }
        let set = sets[seg.run as usize];
        let scale = fonts.get(seg.font).scale(run.size);
        let letter_spacing = run.letter_spacing.unwrap_or(0.0);
        let seg_text = &text[seg.text.start as usize..seg.text.end as usize];

        let first = glyphs.len() as u32;
        let dir = if opts.vertical {
            Some(harfrust::Direction::TopToBottom)
        } else {
            levels.is_some().then_some(if seg.level % 2 == 1 {
                harfrust::Direction::RightToLeft
            } else {
                harfrust::Direction::LeftToRight
            })
        };
        for (off, word) in words(seg_text) {
            if cache.failure().is_some() {
                break;
            }
            let shaped = catch_unwind(AssertUnwindSafe(|| {
                let shaped = cache.word(fonts, seg.font, word, dir, set, unicode)?;
                let n = shaped.len();
                glyphs.extend(
                    shaped
                        .iter()
                        .map(|g| g.at_size(seg.text.start + off as u32, scale, letter_spacing)),
                );
                Some(n)
            }));
            match shaped {
                Ok(Some(n)) if cache.spend(n, word.len()) => {}
                Ok(Some(_)) => {
                    cache.fail(fonts.get(seg.font), ShapingCause::TooManyGlyphs);
                    break;
                }
                Ok(None) => {
                    cache.fail(fonts.get(seg.font), ShapingCause::Refused);
                    break;
                }
                Err(_) => {
                    cache.fail(fonts.get(seg.font), ShapingCause::Panicked);
                    break;
                }
            }
        }
        seg.glyphs = first..glyphs.len() as u32;
    }
    if cache.failure().is_some() {
        glyphs.clear();
        for seg in &mut segments {
            seg.glyphs = 0..0;
        }
    }

    let nowrap = matches!(opts.white_space, WhiteSpace::NoWrap | WhiteSpace::Pre);
    let breaks = line_breaks(&text, &glyphs, nowrap);
    place_tabs(&mut glyphs, &segments, &breaks, opts.runs, fonts);

    Prepared {
        text,
        segments,
        glyphs,
        breaks,
        rtl,
        bidi,
        placeholders: opts.runs.iter().any(TextRun::shows_number),
        objects,
    }
}

/// Where lines of `text`, shaped to `glyphs`, may or must break, but for
/// its end; only where they must with `nowrap`.
pub(super) fn line_breaks(text: &str, glyphs: &[Glyph], nowrap: bool) -> Vec<BreakPoint> {
    let mut breaks = Vec::new();
    let mut gi = 0usize;
    for (pos, kind) in linebreaks(text) {
        if pos == text.len() {
            break;
        }
        let prev = text[..pos].chars().next_back();
        let kind = match kind {
            BreakOpportunity::Mandatory => BreakKind::Mandatory,
            BreakOpportunity::Allowed if nowrap => continue,
            BreakOpportunity::Allowed if prev == Some(SHY) => BreakKind::Hyphen,
            BreakOpportunity::Allowed => BreakKind::Allowed,
        };
        while gi < glyphs.len() && (glyphs[gi].cluster as usize) < pos {
            gi += 1;
        }
        if gi < glyphs.len() && glyphs[gi].cluster as usize == pos {
            breaks.push(BreakPoint {
                glyph: gi as u32,
                kind,
            });
        }
    }
    breaks
}

/// Gives each tab the advance to the next tab stop, as CSS `tab-size: 8`:
/// stops are 8 spaces of the tab's run font (letter spacing included)
/// apart, from the start of the line, and a tab that would advance less
/// than half a `0` goes on to the stop after. Lines start at forced
/// breaks: a line `pre-wrap` wraps keeps the stops of the line it
/// continues.
fn place_tabs(
    glyphs: &mut [Glyph],
    segments: &[Segment],
    breaks: &[BreakPoint],
    runs: &[TextRun],
    fonts: &FontSet<'_>,
) {
    if !glyphs.iter().any(Glyph::is_tab) {
        return;
    }
    let mut line_starts = breaks
        .iter()
        .filter(|b| b.kind == BreakKind::Mandatory)
        .map(|b| b.glyph as usize)
        .peekable();
    let mut x = 0.0f32;
    for seg in segments {
        let run = &runs[seg.run as usize];
        let font = fonts.get(fonts.key(&run.font).unwrap_or(seg.font));
        let scale = font.scale(run.size);
        let advance_of = |c: char| font.glyph(c).map(|g| font.advance(g) * scale);
        let space = advance_of(' ').unwrap_or(run.size / 4.0) + run.letter_spacing.unwrap_or(0.0);
        let stop = TAB_SIZE * space;
        let half_zero = advance_of('0').unwrap_or(run.size / 2.0) / 2.0;
        for i in seg.glyphs.start as usize..seg.glyphs.end as usize {
            while line_starts.next_if(|&at| at <= i).is_some() {
                x = 0.0;
            }
            let g = &mut glyphs[i];
            if g.is_tab() {
                g.advance = 0.0;
                if stop > 0.0 {
                    let mut next = ((x / stop).floor() + 1.0) * stop;
                    if next - x < half_zero {
                        next += stop;
                    }
                    g.advance = next - x;
                }
            }
            x += g.advance;
        }
    }
}

/// The glyphs of number `n` in run `run` of font `font`, left to right,
/// each with its advance (letter spacing included): each digit's glyph
/// from the font's `cmap`, without shaping. What the painter draws for a
/// placeholder, and what [`fill_numbers`] lays out.
pub(super) fn number_glyphs(font: &LoadedFont<'_>, run: &TextRun, n: u32) -> Vec<(u16, f32)> {
    let scale = font.scale(run.size);
    let letter_spacing = run.letter_spacing.unwrap_or(0.0);
    n.to_string()
        .chars()
        .map(|c| {
            let id = font.glyph(c).unwrap_or(0);
            (id, font.advance(id) * scale + letter_spacing)
        })
        .collect()
}

/// The paragraph with the page numbers in place of the stand-in digits of
/// its placeholder runs, so its lines break and align at the width the
/// numbers take.
pub(crate) fn fill_numbers(para: &Para<'_>, numbers: PageNumbers<'_>) -> Prepared {
    let Para {
        prepared: p,
        runs,
        fonts,
        ..
    } = *para;
    let mut glyphs = Vec::with_capacity(p.glyphs.len() + 4);
    let mut segments: Vec<Segment> = Vec::with_capacity(p.segments.len());
    let mut starts: Vec<(u32, u32)> = Vec::with_capacity(p.segments.len());
    let mut text = String::with_capacity(p.text.len() + 4);
    let mut copied = 0usize;
    let mut grown = 0i64;
    let shift = |at: u32, grown: i64| (i64::from(at) + grown) as u32;
    for seg in &p.segments {
        let run = &runs[seg.run as usize];
        let first = glyphs.len() as u32;
        let text_start = shift(seg.text.start, grown);
        starts.push((seg.glyphs.start, first));
        let Some(n) = numbers.of(run) else {
            glyphs.extend(
                p.glyphs[seg.glyphs.start as usize..seg.glyphs.end as usize]
                    .iter()
                    .map(|g| Glyph {
                        cluster: shift(g.cluster, grown),
                        ..*g
                    }),
            );
            segments.push(Segment {
                text: text_start..shift(seg.text.end, grown),
                glyphs: first..glyphs.len() as u32,
                ..seg.clone()
            });
            continue;
        };
        if segments.last().is_some_and(|s| s.run == seg.run) {
            grown -= i64::from(seg.text.end - seg.text.start);
            copied = seg.text.end as usize;
            continue;
        }
        let digits = n.to_string();
        let at = glyphs.len();
        for (i, (id, advance)) in number_glyphs(fonts.get(seg.font), run, n)
            .into_iter()
            .enumerate()
        {
            glyphs.push(Glyph {
                id,
                advance,
                x_offset: 0.0,
                y_offset: 0.0,
                cluster: text_start + i as u32,
                flags: 0,
            });
        }
        if seg.level % 2 == 1 {
            glyphs[at..].reverse();
        }
        text.push_str(&p.text[copied..seg.text.start as usize]);
        text.push_str(&digits);
        copied = seg.text.end as usize;
        grown += digits.len() as i64 - i64::from(seg.text.end - seg.text.start);
        segments.push(Segment {
            text: text_start..text_start + digits.len() as u32,
            glyphs: first..glyphs.len() as u32,
            ..seg.clone()
        });
    }
    text.push_str(&p.text[copied..]);

    let breaks = p
        .breaks
        .iter()
        .map(|b| {
            let k = starts.partition_point(|&(old, _)| old <= b.glyph).max(1) - 1;
            let (old, new) = starts.get(k).copied().unwrap_or((0, 0));
            BreakPoint {
                glyph: new + (b.glyph - old),
                kind: b.kind,
            }
        })
        .collect::<Vec<_>>();
    place_tabs(&mut glyphs, &segments, &breaks, runs, fonts);

    Prepared {
        text,
        segments,
        glyphs,
        breaks,
        rtl: p.rtl,
        bidi: p.bidi,
        placeholders: false,
        objects: p.objects.clone(),
    }
}

/// Whether `c` may put text right to left: a character of a right-to-left
/// script or a number of one, a mark or an embedding, override or isolate
/// that changes direction. Text without any, in a left-to-right paragraph,
/// is left to right throughout.
pub(super) fn may_be_rtl(c: char) -> bool {
    matches!(c,
        '\u{0590}'..='\u{08FF}'
        | '\u{200E}' | '\u{200F}'
        | '\u{202A}'..='\u{202E}'
        | '\u{2066}'..='\u{2069}'
        | '\u{FB1D}'..='\u{FDFF}'
        | '\u{FE70}'..='\u{FEFE}'
        | '\u{10800}'..='\u{10FFF}'
        | '\u{1E800}'..='\u{1EFFF}')
}

/// Bidi embedding levels per byte of `text`, or `None` when the text is
/// left to right throughout (the common case, skipped cheaply). Also the
/// resolved base direction: for `auto`, that of the first strong
/// character, for every line (a newline starts no direction of its own).
fn bidi_levels(text: &str, direction: Direction) -> (Option<Vec<u8>>, bool) {
    if direction != Direction::Rtl && !text.chars().any(may_be_rtl) {
        return (None, false);
    }
    let level = match direction {
        Direction::Ltr => unicode_bidi::Level::ltr(),
        Direction::Rtl => unicode_bidi::Level::rtl(),
        Direction::Auto => match unicode_bidi::get_base_direction_full(text) {
            unicode_bidi::Direction::Rtl => unicode_bidi::Level::rtl(),
            _ => unicode_bidi::Level::ltr(),
        },
    };
    let info = unicode_bidi::BidiInfo::new(text, Some(level));
    let rtl = level.is_rtl();
    let levels: Vec<u8> = info
        .levels
        .iter()
        .map(unicode_bidi::Level::number)
        .collect();
    if !rtl && levels.iter().all(|l| *l == 0) {
        return (None, false);
    }
    (Some(levels), rtl)
}

#[cfg(test)]
mod tests {
    use super::super::hyphen::{builtin_only, NoHyphenation};
    use super::*;

    fn run(text: &str) -> TextRun {
        TextRun {
            image: None,
            note: None,
            attachment: None,
            footnote: None,
            text: Some(text.into()),
            font: "f".into(),
            size: 10.0,
            color: None,
            letter_spacing: None,
            decoration: None,
            decoration_color: None,
            decoration_thickness: None,
            decoration_style: None,
            placeholder: None,
            page_of: None,
            bookmark_title: None,
            leader: None,
            link: None,
            link_slop: None,
            hyphenate: None,
            font_key: None,
            vertical_align: None,
            font_features: None,
        }
    }

    fn text_of(runs: &[TextRun], ws: WhiteSpace) -> String {
        build_text(&ParagraphOptions {
            white_space: ws,
            direction: Direction::Ltr,
            hyphenate: false,
            lang: None,
            vertical: false,
            hyphenator: &NoHyphenation,
            objects: &super::super::InlineObjects::default(),
            runs,
        })
        .0
    }

    #[test]
    fn collapses_whitespace_across_runs() {
        let runs = [run("  Hello \t "), run("  world  "), run("!")];
        assert_eq!(text_of(&runs, WhiteSpace::Normal), "Hello world !");
        let (text, ranges) = build_text(&ParagraphOptions {
            white_space: WhiteSpace::Normal,
            direction: Direction::Ltr,
            hyphenate: false,
            lang: None,
            vertical: false,
            hyphenator: &NoHyphenation,
            objects: &super::super::InlineObjects::default(),
            runs: &[run("a "), run(" b")],
        });
        assert_eq!(text, "a b");
        assert_eq!(ranges, vec![(0, 2), (2, 3)]);
    }

    #[test]
    fn newlines_force_breaks_and_eat_spaces() {
        let runs = [run("a  \n  b")];
        assert_eq!(text_of(&runs, WhiteSpace::Normal), "a\nb");
    }

    #[test]
    fn pre_keeps_spaces() {
        let runs = [run(" a\tb\r\n")];
        assert_eq!(text_of(&runs, WhiteSpace::Pre), " a\tb\n");
    }

    #[test]
    fn pre_wrap_keeps_spaces_and_pre_line_collapses() {
        let runs = [run("a  b\tc\n d")];
        assert_eq!(text_of(&runs, WhiteSpace::PreWrap), "a  b\tc\n d");
        assert_eq!(text_of(&runs, WhiteSpace::PreLine), "a b c\nd");
    }

    #[test]
    fn only_spaces_tabs_and_breaks_collapse() {
        let runs = [run("A\u{2009}B\u{2003}C\u{2007}D\u{3000}E \t\r F\u{000C}G")];
        assert_eq!(
            text_of(&runs, WhiteSpace::Normal),
            "A\u{2009}B\u{2003}C\u{2007}D\u{3000}E F G"
        );
    }

    #[test]
    fn bidi_levels_only_when_needed() {
        assert_eq!(bidi_levels("plain text", Direction::Ltr), (None, false));
        let (levels, rtl) = bidi_levels("ab \u{05E9}\u{05DC}", Direction::Ltr);
        assert!(!rtl);
        assert_eq!(levels.unwrap().last(), Some(&1));
        let (_, rtl) = bidi_levels("\u{05E9}\u{05DC} ab", Direction::Auto);
        assert!(rtl);
        let (levels, rtl) = bidi_levels("ab", Direction::Rtl);
        assert!(rtl);
        assert_eq!(levels.unwrap(), vec![2, 2]);
    }

    #[test]
    fn auto_direction_is_the_first_strong_characters_for_every_line() {
        let (levels, rtl) = bidi_levels("2024\n\u{05E9}\u{05DC}", Direction::Auto);
        assert!(rtl);
        assert_eq!(levels.unwrap()[..4], [2, 2, 2, 2]);
        let (levels, rtl) = bidi_levels("ab\n\u{05E9}\u{05DC} cd", Direction::Auto);
        assert!(!rtl);
        assert_eq!(levels.unwrap().last(), Some(&0));
    }

    #[test]
    fn a_clusters_text_is_on_its_first_glyph() {
        let text = "fie\u{301}\u{AD}x";
        let clusters = [0u32, 2, 2, 5, 7];
        let texts: Vec<Option<&str>> = (0..clusters.len())
            .map(|k| cluster_text(text, &clusters, |&c| c, k, text.len()))
            .collect();
        assert_eq!(texts, [Some("fi"), Some("e\u{301}"), None, None, Some("x")]);
    }

    #[test]
    fn nbsp_is_not_collapsed() {
        let runs = [run("1\u{00A0}000")];
        assert_eq!(text_of(&runs, WhiteSpace::Normal), "1\u{00A0}000");
    }

    #[test]
    fn soft_hyphens_in_long_words_only() {
        let out = insert_soft_hyphens("a documentation hyphenation", builtin_only(), "en");
        assert!(out.starts_with("a "));
        assert!(
            out.contains("doc\u{AD}u\u{AD}men\u{AD}ta\u{AD}tion"),
            "{out:?}"
        );
        assert_eq!(out.replace('\u{AD}', ""), "a documentation hyphenation");
    }

    #[test]
    fn words_to_hyphenate_keep_their_marks() {
        let h = builtin_only();
        let word = "\u{0909}\u{0924}\u{094D}\u{0924}\u{0930}\u{092A}\u{094D}\u{0930}\u{0926}\u{0947}\u{0936}";
        let points = h.hyphenate(word, "hi");
        assert!(!points.is_empty());
        let mut whole = word.to_string();
        for &at in points.iter().rev() {
            whole.insert(at, SHY);
        }
        assert_eq!(insert_soft_hyphens(word, h, "hi"), whole);
    }

    #[test]
    fn no_hyphen_goes_before_a_mark() {
        /// Hyphenates between every two characters.
        struct Everywhere;
        impl Hyphenator for Everywhere {
            fn is_builtin(&self) -> bool {
                false
            }

            fn supports(&self, _: &str) -> bool {
                true
            }
            fn hyphenate(&self, word: &str, _: &str) -> Vec<usize> {
                word.char_indices().skip(1).map(|(i, _)| i).collect()
            }
        }
        assert_eq!(
            insert_soft_hyphens("Wo\u{0308}rter", &Everywhere, "de"),
            "W\u{AD}o\u{0308}\u{AD}r\u{AD}t\u{AD}e\u{AD}r"
        );
    }

    #[test]
    fn a_run_overrides_the_paragraph_hyphenation() {
        let text = |hyphenate: bool, runs: &[TextRun]| {
            build_text(&ParagraphOptions {
                white_space: WhiteSpace::Normal,
                direction: Direction::Ltr,
                hyphenate,
                lang: Some("en"),
                vertical: false,
                hyphenator: builtin_only(),
                objects: &super::super::InlineObjects::default(),
                runs,
            })
            .0
        };
        let mut kept = run("documentation");
        kept.hyphenate = Some(false);
        let runs = [run("documentation "), kept];
        assert_eq!(
            text(true, &runs),
            "doc\u{AD}u\u{AD}men\u{AD}ta\u{AD}tion documentation"
        );
        let mut on = run("documentation");
        on.hyphenate = Some(true);
        let runs = [run("documentation "), on];
        assert_eq!(
            text(false, &runs),
            "documentation doc\u{AD}u\u{AD}men\u{AD}ta\u{AD}tion"
        );
    }

    #[test]
    fn built_in_languages() {
        assert!(builtin_only().supports("de"));
        assert!(builtin_only().supports("ro"));
        assert!(!builtin_only().supports("ja"));
    }
}
