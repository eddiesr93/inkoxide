//! The short way through [`prepare`](super::prepare) for plain
//! paragraphs: text runs whose words are left to right, each drawn by the
//! run's own font, without emoji or forced line breaks. That is nearly all
//! text, and its paragraphs repeat words: everything about a word that
//! does not depend on the paragraph (its hyphenation points, its glyphs,
//! where a line may break in it) is worked out once and kept in the
//! [`ShapeCache`], and a paragraph is put together from its words.
//!
//! What a word is depends only on its text, so whether it is plain does
//! too. A paragraph with anything else is left to `prepare`, which gives
//! the same answer for the plain ones, as a test checks.

use unicode_linebreak::{break_property, linebreaks, BreakClass, BreakOpportunity};

use super::emoji;
use super::prepare::{
    is_mark, line_breaks, may_be_rtl, FeatureSet, ParagraphOptions, ShapeCache, PLACEHOLDER_TEXT,
    SHY,
};
use super::{BreakKind, BreakPoint, Prepared, Segment, UnicodeMap};
use crate::fonts::{Ask, FontSet, LoadedFont};
use crate::schema::{Direction, TextRun, WhiteSpace};

/// How a plain word joins the words around it on a line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Joins {
    /// A line may break before it, after a space that follows an ordinary
    /// word.
    before: bool,
    /// It starts with an ASCII letter or digit.
    ordinary_start: bool,
    end: End,
}

/// How a word ends, for the line breaks after the space that follows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// As a letter does: what comes next decides.
    Ordinary,
    /// With a closing bracket or a quotation mark, which some characters
    /// stay with across the space, but no letter or digit.
    Closing,
    /// Otherwise: the whole text has to be looked at.
    Other,
}

impl Joins {
    /// Whether a line may break between a word that joins as `last` and
    /// this one, with a space between them; `None` when the words do not
    /// tell.
    fn break_after(self, last: Self) -> Option<bool> {
        match last.end {
            End::Ordinary => Some(self.before),
            End::Closing if self.ordinary_start => Some(self.before),
            End::Closing | End::Other => None,
        }
    }
}

/// Whether every character of `word` is plain: left to right, with a glyph
/// in `font`, and neither white space that collapses, a line break nor
/// part of an emoji.
pub(super) fn is_plain(word: &str, font: &LoadedFont<'_>) -> bool {
    word.chars().all(|c| {
        !c.is_control()
            && !matches!(c, '\u{2028}' | '\u{2029}')
            && !may_be_rtl(c)
            && !emoji::in_sequence(c)
            && (font.glyph(c).is_some() || c == SHY || (c.is_whitespace() && !is_mark(c)))
    })
}

/// How plain `word` joins its neighbours, and where a line may break inside
/// it, as byte offsets; `None` for a word with a forced break.
pub(super) fn line_breaks_of(word: &str) -> Option<(Joins, Vec<(usize, BreakKind)>)> {
    const BEFORE: &str = "a ";
    let around = format!("{BEFORE}{word} a");
    let mut before = false;
    let mut inside = Vec::new();
    for (at, kind) in linebreaks(&around) {
        let Some(at) = at.checked_sub(BEFORE.len()).filter(|&at| at < word.len()) else {
            continue;
        };
        if kind == BreakOpportunity::Mandatory {
            return None;
        }
        if at == 0 {
            before = true;
        } else if word[..at].ends_with(SHY) {
            inside.push((at, BreakKind::Hyphen));
        } else {
            inside.push((at, BreakKind::Allowed));
        }
    }
    let class = |c: char| break_property(u32::from(c));
    let end = match word.chars().next_back().map(class) {
        Some(
            BreakClass::Alphabetic
            | BreakClass::Numeric
            | BreakClass::InfixSeparator
            | BreakClass::Exclamation
            | BreakClass::Postfix
            | BreakClass::Prefix
            | BreakClass::Hyphen
            | BreakClass::After
            | BreakClass::Symbol,
        ) => End::Ordinary,
        Some(
            BreakClass::ClosePunctuation | BreakClass::CloseParenthesis | BreakClass::Quotation,
        ) => End::Closing,
        _ => End::Other,
    };
    let joins = Joins {
        before,
        ordinary_start: word.starts_with(|c: char| c.is_ascii_alphanumeric()),
        end,
    };
    Some((joins, inside))
}

/// Fewest bytes of a text that room for line breaks is made for before one
/// is found: numbers and labels have none.
const FEW_BYTES: usize = 24;

/// The paragraph of `opts`, when it is plain. The words of one that turns
/// out not to be may have been shaped, in order, as `prepare` will shape
/// them again.
pub(super) fn prepare(
    opts: &ParagraphOptions<'_>,
    fonts: &FontSet<'_>,
    cache: &mut ShapeCache,
    unicode: &mut UnicodeMap,
) -> Option<Prepared> {
    let collapsing = matches!(
        opts.white_space,
        WhiteSpace::Normal | WhiteSpace::NoWrap | WhiteSpace::PreLine
    );
    if opts.vertical
        || opts.direction == Direction::Rtl
        || !collapsing
        || opts.runs.iter().any(|r| r.is_mark() || r.image.is_some())
        || cache.failure().is_some()
    {
        return None;
    }
    let nowrap = opts.white_space == WhiteSpace::NoWrap;
    let length: usize = opts.runs.iter().map(|r| source(r).len()).sum();
    let room = if opts.lang.is_some() {
        length + length / 4
    } else {
        length
    };
    let mut p = Prepared {
        text: String::with_capacity(room),
        segments: Vec::with_capacity(opts.runs.len()),
        glyphs: Vec::with_capacity(room),
        breaks: Vec::with_capacity(if nowrap || length < FEW_BYTES {
            0
        } else {
            room / 4
        }),
        placeholders: opts.runs.iter().any(TextRun::shows_number),
        ..Prepared::default()
    };
    let mut after_space = true;
    let mut last: Option<Joins> = None;
    let mut known_breaks = true;
    for (ri, run) in opts.runs.iter().enumerate() {
        let key = run.font_key.or_else(|| fonts.key(&run.font))?;
        if fonts.get(key).is_deferred() {
            return None;
        }
        let key = fonts.variant(key, Ask::sized(run.size));
        let font = fonts.get(key);
        let set: FeatureSet = cache.feature_set(run);
        let lang = opts
            .lang
            .filter(|_| !nowrap && !run.shows_number() && run.hyphenate.unwrap_or(opts.hyphenate));
        let hyphenation = lang.map(|l| (opts.hyphenator, l));
        let group = cache.group(key, None, set, hyphenation);
        let scale = font.scale(run.size);
        let letter_spacing = run.letter_spacing.unwrap_or(0.0);
        let (text_start, first) = (p.text.len(), p.glyphs.len());
        for (k, token) in Tokens(Some(source(run))).enumerate() {
            if k > 0 && !after_space {
                let space = cache.plain_word(group, " ", fonts, None, unicode)?;
                push(&mut p, &cache.shaped(space), scale, letter_spacing);
                after_space = true;
            }
            if token.is_empty() {
                continue;
            }
            let word = cache.plain_word(group, token, fonts, hyphenation, unicode)?;
            let word = cache.shaped(word);
            if !nowrap && known_breaks {
                let at = p.glyphs.len() as u32;
                if let Some(last) = last {
                    match word.joins.break_after(last).filter(|_| after_space) {
                        Some(true) => p.breaks.push(BreakPoint {
                            glyph: at,
                            kind: BreakKind::Allowed,
                        }),
                        Some(false) => {}
                        None => known_breaks = false,
                    }
                }
                p.breaks.extend(word.breaks.iter().map(|b| BreakPoint {
                    glyph: at + b.glyph,
                    kind: b.kind,
                }));
            }
            push(&mut p, &word, scale, letter_spacing);
            last = Some(word.joins);
            after_space = false;
        }
        if p.text.len() > text_start {
            let mut seg = Segment::new(ri, key, 0, text_start..p.text.len());
            seg.glyphs = first as u32..p.glyphs.len() as u32;
            p.segments.push(seg);
        }
    }
    if !known_breaks {
        p.breaks = line_breaks(&p.text, &p.glyphs, nowrap);
    }
    Some(p)
}

/// The text run `run` shows.
fn source(run: &TextRun) -> &str {
    if run.shows_number() {
        PLACEHOLDER_TEXT
    } else {
        run.text.as_deref().unwrap_or("")
    }
}

/// A plain word as [`ShapeCache`] keeps it.
pub(super) struct ShapedWord<'c> {
    /// With its soft hyphens.
    pub text: &'c str,
    pub glyphs: &'c [super::prepare::UnitGlyph],
    /// Where a line may break inside it: glyphs from its first.
    pub breaks: &'c [BreakPoint],
    pub joins: Joins,
}

/// Adds `word` to `p`, in a run at `scale`.
fn push(p: &mut Prepared, word: &ShapedWord<'_>, scale: f32, letter_spacing: f32) {
    let start = p.text.len() as u32;
    p.text.push_str(word.text);
    p.glyphs.extend(
        word.glyphs
            .iter()
            .map(|g| g.at_size(start, scale, letter_spacing)),
    );
}

/// The parts of a text between its spaces, empty ones too.
struct Tokens<'t>(Option<&'t str>);

impl<'t> Iterator for Tokens<'t> {
    type Item = &'t str;

    fn next(&mut self) -> Option<&'t str> {
        let text = self.0?;
        let Some(at) = text.bytes().position(|b| b == b' ') else {
            self.0 = None;
            return Some(text);
        };
        self.0 = Some(&text[at + 1..]);
        Some(&text[..at])
    }
}

#[cfg(test)]
mod tests {
    use super::super::prepare::{prepare_any, Faces};
    use super::*;
    use crate::schema::Document;
    use crate::text::hyphen::builtin_only;
    use crate::text::InlineObjects;

    /// Words that meet every rule of the short way, and some it leaves.
    const WORDS: &[&str] = &[
        "documentation",
        "hyphenation",
        "fi",
        "a",
        "AV",
        "Total:",
        "1,234.56",
        "50%",
        "$5",
        "\u{20ac}9",
        "(see",
        "below)",
        "(all)",
        "\"quoted\"",
        "\"open",
        "close\"",
        "\u{201c}curly\u{201d}",
        "\u{ab}fr\u{bb}",
        "l\u{2019}\u{e9}t\u{e9}",
        "well-known",
        "\u{2013}",
        "\u{2014}",
        "a\u{2014}b",
        "and/or",
        "x\u{a0}y",
        "\u{2026}",
        "!",
        "?",
        "...",
        "e.g.",
        "[1]",
        "{b}",
        "-1",
        "+",
        "=",
        "<tag>",
        "http://a.b/c?d=e",
        "\u{a9}",
        "\u{2122}",
        "soft\u{ad}hyphen",
        "zero\u{200b}width",
        "wj\u{2060}x",
        "Wo\u{308}rter",
        "\u{308}",
        "\u{421}\u{43b}\u{43e}\u{432}\u{43e}",
        "\u{3a9}",
        "\u{5e9}\u{5dc}",
        "\u{1f600}",
        "1\u{fe0f}\u{20e3}",
        "\u{4e2d}\u{6587}",
        "\u{300c}x\u{300d}",
        "tab\tbed",
        "line\nbreak",
        "\r\n",
        "",
        "\u{2009}",
        "\u{2028}",
        "\u{202e}x",
        "\u{e000}",
        "#1",
        "*",
        "\u{203c}",
        "\u{17d6}",
        "\u{2044}",
        "\u{2025}",
    ];

    fn random(state: &mut u64, below: usize) -> usize {
        *state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        ((*state >> 33) as usize) % below
    }

    /// The short way gives what the long one does, whatever words meet, in
    /// one run or several.
    #[test]
    fn plain_paragraphs_are_prepared_as_any() {
        let store = crate::test_fixtures::fonts(&["Inter-Regular", "NotoSans-Regular"]);
        let doc = r#"{"version":2,"fonts":[{"id":"Inter-Regular","family":"Inter"},
            {"id":"NotoSans-Regular","family":"Noto"}],"fallbackFonts":["NotoSans-Regular"],
            "pages":[{"size":{"width":9,"height":9},"children":[{"type":"text","runs":[
            {"text":"","font":"Inter-Regular","size":10},
            {"text":"","font":"NotoSans-Regular","size":7.5,"letterSpacing":0.3},
            {"text":"","font":"Inter-Regular","size":11,"hyphenate":false,"fontFeatures":{"tnum":1}}]}]}]}"#;
        let doc: Document = serde_json::from_str(doc).unwrap();
        let fonts = FontSet::load(&doc, &store).unwrap();
        let crate::schema::NodeKind::Text { runs: styles } = &doc.pages[0].children[0].kind else {
            panic!()
        };
        let mut short = ShapeCache::new(Faces::load(&fonts));
        let mut long = ShapeCache::new(Faces::load(&fonts));
        let mut unicode = (UnicodeMap::default(), UnicodeMap::default());
        let objects = InlineObjects::default();
        let mut state = 7u64;
        let (mut plain, mut known) = (0, 0);
        for round in 0..6000 {
            let common = if round % 2 == 0 { 38 } else { WORDS.len() };
            let runs: Vec<TextRun> = (0..=random(&mut state, 3))
                .map(|_| {
                    let mut run = styles[random(&mut state, styles.len())].clone();
                    let mut text = String::new();
                    for _ in 0..random(&mut state, 6) {
                        text.push_str(["", " ", " ", " ", "  "][random(&mut state, 5)]);
                        text.push_str(WORDS[random(&mut state, common)]);
                    }
                    text.push_str(["", " "][random(&mut state, 2)]);
                    run.text = Some(text);
                    run
                })
                .collect();
            let opts = ParagraphOptions {
                white_space: [
                    WhiteSpace::Normal,
                    WhiteSpace::PreLine,
                    WhiteSpace::NoWrap,
                    WhiteSpace::Pre,
                ][random(&mut state, 8).saturating_sub(4)],
                direction: [Direction::Ltr, Direction::Auto, Direction::Rtl]
                    [random(&mut state, 9) / 4],
                hyphenate: true,
                lang: [Some("en"), None, Some("de")][random(&mut state, 3)],
                vertical: false,
                hyphenator: builtin_only(),
                objects: &objects,
                runs: &runs,
            };
            let any = prepare_any(&opts, &fonts, &mut long, &mut unicode.1);
            let Some(p) = prepare(&opts, &fonts, &mut short, &mut unicode.0) else {
                continue;
            };
            plain += 1;
            known += usize::from(!p.breaks.is_empty());
            let shown = |p: &Prepared| {
                format!(
                    "{:?} {:?} {:?} {:?} {} {}",
                    p.text, p.segments, p.glyphs, p.breaks, p.rtl, p.bidi
                )
            };
            assert_eq!(shown(&p), shown(&any));
        }
        assert!(plain > 2000 && known > 1000, "{plain} {known}");
    }

    /// The characters that can turn text right to left are all known.
    #[test]
    fn right_to_left_characters_are_found() {
        use unicode_bidi::BidiClass as B;
        for c in '\0'..=char::MAX {
            let ltr = matches!(
                unicode_bidi::bidi_class(c),
                B::L | B::EN | B::ES | B::ET | B::CS | B::NSM | B::BN | B::B | B::S | B::WS | B::ON
            );
            assert!(ltr || may_be_rtl(c), "{c:?}");
        }
    }
}
