//! Columns, footnotes and boxes that repeat their edges: whatever is in a
//! document is painted once, inside the pages, in random documents too.

use std::collections::BTreeMap;

use super::tests::render_with;
use crate::paint::Op;

const W: f32 = 200.0;
const H: f32 = 160.0;
/// How many random documents are checked, and on how many threads.
const DOCUMENTS: u64 = 400;
const THREADS: u64 = 4;

const MARGIN: f32 = 10.0;

/// A small generator of repeatable random numbers.
struct Random(u32);

impl Random {
    fn below(&mut self, n: u32) -> u32 {
        self.0 = self.0.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (self.0 >> 16) % n
    }
}

/// A document in the making: every text has a colour of its own.
struct Maker {
    random: Random,
    texts: u32,
    /// The colours of the marks and of their footnotes.
    notes: Vec<(u32, u32)>,
}

const SIZE: u32 = 8;

impl Maker {
    fn color(&mut self) -> u32 {
        self.texts += 1;
        self.texts
    }

    fn run(color: u32, text: &str, more: &str) -> String {
        format!(r##"{{"text":"{text}","color":"#{color:06x}"{more}}}"##)
    }

    fn text(&mut self, words: u32, notes: bool, style: &str) -> String {
        let mut runs = Vec::new();
        for w in 0..words {
            let c = self.color();
            runs.push(Self::run(c, &format!("w{w} "), ""));
            if notes && self.random.below(12) == 0 {
                let (mark, body) = (self.color(), self.color());
                self.notes.push((mark, body));
                let words = "note ".repeat(1 + self.random.below(20) as usize);
                let body = Self::run(body, &words, "");
                let body = format!(
                    r#","footnote":{{"type":"text","font":"Inter-Regular","size":6,"runs":[{body}]}}"#
                );
                runs.push(Self::run(mark, "m ", &body));
            }
        }
        format!(
            r#"{{"type":"text","font":"Inter-Regular","size":{SIZE},"style":{{"orphans":{},"widows":{}{style}}},"runs":[{}]}}"#,
            1 + self.random.below(3),
            1 + self.random.below(3),
            runs.join(",")
        )
    }

    fn node(&mut self, depth: u32, columns: bool) -> String {
        let kind = if depth == 0 { 0 } else { self.random.below(7) };
        let words = 1 + self.random.below(50);
        let brk = match (self.random.below(8), columns) {
            (0, false) => r#","break":{"before":"page"}"#,
            (0, true) => r#","break":{"before":"column"}"#,
            (1, _) => r#","break":{"inside":"avoid"}"#,
            _ => "",
        };
        match kind {
            1 | 2 => {
                let clone = if self.random.below(2) == 0 {
                    r#","boxDecorationBreak":"clone""#
                } else {
                    ""
                };
                let children = self.nodes(depth - 1, columns);
                format!(
                    r#"{{"type":"box"{brk},"style":{{"padding":4,"borderWidth":1,"margin":{{"bottom":3}}{clone}}},"children":[{children}]}}"#
                )
            }
            3 if !columns => {
                let count = 1 + self.random.below(3);
                let children = self.nodes(depth - 1, true);
                format!(
                    r#"{{"type":"box"{brk},"style":{{"columnCount":{count},"columnGap":6,"columnRule":{{"width":1}}}},"children":[{children}]}}"#
                )
            }
            4 => {
                let (a, b) = (
                    self.text(words, true, r#","flexGrow":1,"flexBasis":0"#),
                    self.text(words / 2, true, r#","flexGrow":1,"flexBasis":0"#),
                );
                format!(
                    r#"{{"type":"box","style":{{"flexDirection":"row","columnGap":4}},"children":[{a},{b}]}}"#
                )
            }
            5 => {
                let rows: Vec<String> = (0..=self.random.below(8))
                    .map(|_| {
                        let words = 1 + self.random.below(12);
                        let (a, b) = (self.text(words, true, ""), self.text(3, true, ""));
                        format!(r#"{{"cells":[{{"children":[{a}]}},{{"children":[{b}]}}]}}"#)
                    })
                    .collect();
                format!(
                    r#"{{"type":"table","columns":[{{"width":"1fr"}},{{"width":"1fr"}}],"rows":[{}]}}"#,
                    rows.join(",")
                )
            }
            _ => {
                let text = self.text(words, true, "");
                format!(r#"{{"type":"box"{brk},"children":[{text}]}}"#)
            }
        }
    }

    fn nodes(&mut self, depth: u32, columns: bool) -> String {
        let n = 1 + self.random.below(4);
        let nodes: Vec<String> = (0..n).map(|_| self.node(depth, columns)).collect();
        nodes.join(",")
    }
}

fn document(height: f32, children: &str) -> String {
    format!(
        r#"{{"version":2,"fonts":[{{"id":"Inter-Regular","family":"Inter"}}],"pages":[{{"size":{{"width":{W},"height":{height}}},"margin":{MARGIN},"children":[{children}]}}]}}"#
    )
}

/// The glyphs of each colour: the page, the baseline and the left of each.
type Glyphs = BTreeMap<u32, Vec<(usize, f32, f32)>>;

fn painted(json: &str) -> Glyphs {
    let store = crate::test_fixtures::fonts(&["Inter-Regular"]);
    render_with(&store, json, |pages, _, fonts| {
        let mut out = Glyphs::new();
        for (k, page) in pages.iter().enumerate() {
            for op in &page.ops {
                let Op::Text(t) = op else { continue };
                let hex = |v: f32| (v * 255.0).round() as u32;
                let color = hex(t.color[0]) << 16 | hex(t.color[1]) << 8 | hex(t.color[2]);
                let of = out.entry(color).or_default();
                let space = fonts.get(t.font).glyph(' ');
                let drawn = t.glyphs.iter().filter(|g| Some(g.id) != space);
                of.extend(drawn.map(|g| (k, t.y, t.x + g.x)));
            }
        }
        out
    })
}

/// How many glyphs each colour has.
fn counts(glyphs: &Glyphs) -> BTreeMap<u32, usize> {
    glyphs.iter().map(|(c, g)| (*c, g.len())).collect()
}

/// What is wrong when glyphs are outside the page's content box, or
/// footnotes over something else, or before their marks.
fn misplaced(glyphs: &Glyphs, notes: &[(u32, u32)]) -> Option<String> {
    let bodies: BTreeMap<u32, u32> = notes.iter().map(|(m, b)| (*b, *m)).collect();
    let mut lowest: BTreeMap<usize, f32> = BTreeMap::new();
    for (color, of) in glyphs {
        for &(page, y, x) in of {
            let across = MARGIN - 0.1..W - MARGIN + 0.1;
            if !(MARGIN..H - MARGIN + 0.1).contains(&y) || !across.contains(&x) {
                return Some(format!("{color} is at {x}, {y} of page {page}"));
            }
            if !bodies.contains_key(color) {
                let low = lowest.entry(page).or_insert(0.0);
                *low = low.max(y);
            }
        }
    }
    let used: Vec<usize> = lowest.keys().copied().collect();
    if let Some(p) = used.windows(2).find(|p| p[1] > p[0] + 3) {
        return Some(format!("pages {} to {} have no text", p[0] + 1, p[1] - 1));
    }
    bodies.into_iter().find_map(|(body, mark)| {
        let (page, y, _) = glyphs[&body][0];
        if glyphs[&body].iter().any(|g| g.0 != page) {
            return Some(format!("footnote {body} is on two pages"));
        }
        if page < glyphs[&mark][0].0 {
            return Some(format!("footnote {body} is before its mark"));
        }
        let over = lowest.get(&page).is_some_and(|low| *low >= y);
        over.then(|| format!("footnote {body} is over the text of page {page}"))
    })
}

/// What is wrong with random document `seed`, and its JSON.
fn broken(seed: u64) -> Option<(String, String)> {
    let mut maker = Maker {
        random: Random(seed as u32 * 7919 + 1),
        texts: 0,
        notes: Vec::new(),
    };
    let children = maker.nodes(3, false);
    let json = document(H, &children);
    let paged = painted(&json);
    let missing: Vec<u32> = (1..=maker.texts)
        .filter(|c| !paged.contains_key(c))
        .collect();
    if !missing.is_empty() {
        return Some((format!("{missing:?} are missing"), json));
    }
    let (got, want) = (
        counts(&paged),
        counts(&painted(&document(20_000.0, &children))),
    );
    if got != want {
        let wrong: Vec<_> = got.iter().filter(|(c, n)| want.get(c) != Some(n)).collect();
        return Some((format!("{wrong:?} are not whole"), json));
    }
    misplaced(&paged, &maker.notes).map(|wrong| (wrong, json))
}

#[test]
fn random_documents_are_painted_whole() {
    let failed: Vec<(u64, String, String)> = std::thread::scope(|threads| {
        let parts: Vec<_> = (0..THREADS)
            .map(|part| {
                threads.spawn(move || {
                    let seeds = (part..DOCUMENTS).step_by(THREADS as usize);
                    let wrong = seeds.filter_map(|s| broken(s).map(|(what, json)| (s, what, json)));
                    wrong.collect::<Vec<_>>()
                })
            })
            .collect();
        let found = parts.into_iter().flat_map(|p| p.join().expect("no panic"));
        found.collect()
    });
    let list: Vec<String> = failed
        .iter()
        .map(|(seed, what, json)| format!("seed {seed}, {} bytes: {what}", json.len()))
        .collect();
    let smallest = failed.iter().min_by_key(|(_, _, json)| json.len());
    if let Some((seed, _, json)) = smallest {
        panic!("{}\nseed {seed}:\n{json}", list.join("\n"));
    }
}

/// A text of `n` lines, `color` and one word to a line.
fn lines(n: usize, color: &str, more: &str) -> String {
    let words = vec!["x"; n].join("\\n");
    format!(
        r#"{{"type":"text","font":"Inter-Regular","size":8,"style":{{"lineHeight":1.25}}{more},"runs":[{{"text":"{words}","color":"{color}"}}]}}"#
    )
}

/// The page and the line (10 points high) of each glyph of colour `color`,
/// and how far it is from the left of the content.
fn places(glyphs: &Glyphs, color: u32) -> Vec<(usize, u32, f32)> {
    let line = |y: f32| ((y - MARGIN) / 10.0) as u32;
    let of = glyphs[&color].iter();
    of.map(|&(page, y, x)| (page, line(y), x - MARGIN))
        .collect()
}

fn columns(style: &str, children: &str) -> String {
    format!(
        r#"{{"type":"box","style":{{"columnCount":2,"columnGap":20{style}}},"children":[{children}]}}"#
    )
}

/// Columns are filled one after the other: down to the end of the page
/// when there is more, and as high as each other on the last.
#[test]
fn columns_are_even_on_their_last_page() {
    let at = |n: usize| {
        let json = document(H, &columns("", &lines(n, "#000001", "")));
        let mut at = places(&painted(&json), 1);
        for p in &mut at {
            p.2 = (p.2 / 100.0).floor();
        }
        at
    };
    let column = |page: usize, x: f32, n: u32| (0..n).map(move |line| (page, line, x));
    let want: Vec<_> = column(0, 0.0, 4).chain(column(0, 1.0, 3)).collect();
    assert_eq!(at(7), want);
    let full = column(0, 0.0, 14).chain(column(0, 1.0, 14));
    let want: Vec<_> = full
        .chain(column(1, 0.0, 3))
        .chain(column(1, 1.0, 3))
        .collect();
    assert_eq!(at(34), want);
}

/// What follows the box is below its highest column, and a forced break
/// starts the next one.
#[test]
fn a_column_break_starts_the_next_column() {
    let second = lines(5, "#000002", r#","break":{"before":"column"}"#);
    let children = [lines(2, "#000001", ""), second].join(",");
    let json = document(
        H,
        &[columns("", &children), lines(1, "#000003", "")].join(","),
    );
    let glyphs = painted(&json);
    assert_eq!(places(&glyphs, 1).len(), 2);
    let second = places(&glyphs, 2);
    assert_eq!((second[0].0, second[0].1), (0, 0));
    assert!(second.iter().all(|p| p.2 >= 100.0), "{second:?}");
    assert_eq!(places(&glyphs, 3)[0].1, 5);
}

/// As many columns as fit, at least `columnWidth` wide, and at most
/// `columnCount`.
#[test]
fn a_column_width_sets_how_many_there_are() {
    for (style, want) in [
        (r#""columnWidth":50,"columnGap":10"#, 3),
        (r#""columnWidth":50,"columnGap":10,"columnCount":2"#, 2),
        (r#""columnWidth":500"#, 1),
    ] {
        let child = lines(12, "#000001", "");
        let json = document(
            H,
            &format!(r#"{{"type":"box","style":{{{style}}},"children":[{child}]}}"#),
        );
        let mut left: Vec<u32> = places(&painted(&json), 1)
            .iter()
            .map(|p| p.2 as u32)
            .collect();
        left.dedup();
        assert_eq!(left.len(), want, "{style}");
    }
}

/// A box with `boxDecorationBreak: clone` has its padding on every page;
/// without it, only at its ends.
#[test]
fn a_cloned_box_keeps_its_padding_on_every_page() {
    let first_lines = |clone: &str| {
        let child = lines(30, "#000001", "");
        let json = document(
            H,
            &format!(r#"{{"type":"box","style":{{"padding":10{clone}}},"children":[{child}]}}"#),
        );
        let mut on_page: BTreeMap<usize, (u32, usize)> = BTreeMap::new();
        for (page, line, _) in places(&painted(&json), 1) {
            on_page.entry(page).or_insert((line, 0)).1 += 1;
        }
        on_page.into_values().collect::<Vec<_>>()
    };
    assert_eq!(first_lines(""), [(1, 13), (0, 14), (0, 3)]);
    assert_eq!(
        first_lines(r#","boxDecorationBreak":"clone""#),
        [(1, 12), (1, 12), (1, 6)]
    );
}

/// A text of one line that marks a footnote of `n` lines.
fn noted(mark: &str, n: usize, color: &str) -> String {
    format!(
        r#"{{"type":"text","font":"Inter-Regular","size":8,"style":{{"lineHeight":1.25}},"runs":[{{"text":"x","color":"{mark}","footnote":{}}}]}}"#,
        lines(n, color, "")
    )
}

/// Footnotes end at the bottom of the page's content, in the order of their
/// marks, and the text above stops before them.
#[test]
fn footnotes_are_at_the_bottom_of_the_page_of_their_mark() {
    let children = [
        noted("#000001", 2, "#000002"),
        noted("#000003", 1, "#000004"),
        lines(20, "#000005", ""),
    ]
    .join(",");
    let glyphs = painted(&document(H, &children));
    let bottom = |c: u32| glyphs[&c].iter().map(|g| g.1).fold(0.0, f32::max);
    assert!(H - MARGIN - bottom(4) < 10.0);
    assert!(bottom(2) < bottom(4));
    let first = |c: u32| glyphs[&c].iter().filter(|g| g.0 == 0).count();
    assert_eq!((first(2), first(4)), (2, 1));
    let feet = 3.0 * 10.0 + 3.0 + 16.5;
    let room = (H - 2.0 * MARGIN - feet) / 10.0;
    assert_eq!(first(5), room as usize - 2);
}

/// A mark moves to the next page with its footnote, and a footnote that has
/// no room beside its mark there is on the page after.
#[test]
fn a_line_moves_with_its_footnote() {
    let page = |before: usize, note: usize| {
        let children = [
            lines(before, "#000001", ""),
            noted("#000002", note, "#000003"),
        ];
        let glyphs = painted(&document(H, &children.join(",")));
        (glyphs[&2][0].0, glyphs[&3][0].0)
    };
    assert_eq!(page(5, 3), (0, 0));
    assert_eq!(page(12, 3), (1, 1));
    assert_eq!(page(12, 12), (1, 2));
}

/// The line above the footnotes is the page's `footnoteRule`.
#[test]
fn the_line_above_footnotes_can_be_changed() {
    let store = crate::test_fixtures::fonts(&["Inter-Regular"]);
    let heights = |rule: &str| {
        let json = document(H, &noted("#000001", 1, "#000002"));
        let json = json.replacen(r#""margin""#, &format!(r#"{rule}"margin""#), 1);
        render_with(&store, &json, |pages, _, _| {
            let of = pages[0].ops.iter().filter_map(|op| match op {
                Op::FillRect { rect, .. } => Some(rect.h),
                _ => None,
            });
            of.collect::<Vec<_>>()
        })
    };
    assert_eq!(heights(""), [0.5]);
    assert_eq!(heights(r#""footnoteRule":{"width":2},"#), [2.0]);
    assert_eq!(heights(r#""footnoteRule":{"width":0},"#), [] as [f32; 0]);
}

/// Under `headerReserve` and `footerReserve` the content of every page is
/// between the header and the footer, however high they are, and margins
/// higher than they are stay.
#[test]
fn a_page_reserves_room_for_its_header_and_footer() {
    let band = |n: usize, color: &str| lines(n, color, "");
    let bands = |header: usize, more: &str| {
        let json = document(H, &lines(20, "#000001", ""));
        let (header, footer) = (band(header, "#000002"), band(2, "#000003"));
        json.replacen(
            r#""margin""#,
            &format!(r#""header":{header},"footer":{footer},{more}"margin""#),
            1,
        )
    };
    let both = r#""headerReserve":true,"footerReserve":true,"#;
    let tops = |json: &str, color: u32| {
        let mut first: BTreeMap<usize, (f32, f32)> = BTreeMap::new();
        for g in &painted(json)[&color] {
            let e = first.entry(g.0).or_insert((f32::MAX, 0.0));
            *e = (e.0.min(g.1), e.1.max(g.1));
        }
        first.into_values().collect::<Vec<_>>()
    };
    let grown = tops(&bands(4, both), 1);
    let plain = tops(&bands(4, ""), 1);
    assert_eq!((grown.len(), plain.len()), (2, 2));
    for (page, at) in grown.iter().enumerate() {
        assert_eq!(at.0, plain[page].0 + 30.0, "page {page}");
    }
    assert_eq!(grown[0].1, plain[0].0 + 30.0 + 90.0);
    assert_eq!(tops(&bands(1, r#""headerReserve":true,"#), 1), plain);

    let doc = bands(15, both);
    let store = crate::test_fixtures::fonts(&["Inter-Regular"]);
    let failed = crate::render(
        doc.as_bytes(),
        crate::InputFormat::Json,
        &crate::RenderOptions::default(),
        &store,
        &crate::ImageStore::default(),
    );
    let message = failed.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(message.contains("leave no room for content"), "{message}");
}
