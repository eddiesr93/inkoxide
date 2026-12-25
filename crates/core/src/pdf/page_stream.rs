//! The operators of a page's content stream, written so that they take few
//! bytes: state that is already set is not set again, runs of text share
//! text objects, and rectangles that continue each other are one.
//!
//! Numbers are whole thousandths, written in fixed point.

use pdf_writer::{Content, Limits};

use super::{round_pt, Profile, MAX_NUMBER};
use crate::fonts::LoadedFont;
use crate::geom::Rect;
use crate::paint::{PathSeg, TextGlyph, TextOp};
use crate::InkoxideError;

/// Thousandths in one point.
const UNIT: f64 = 1000.0;

/// The largest `TJ` adjustment written, in thousandths of text space: a
/// glyph further than this from where the previous one's advance ends is
/// placed with a move of its own. Under the largest real number of
/// PDF/A-1 (32767), so that a font with stray advances, or wide letter
/// spacing on small text, does not make a document fail there.
const MAX_ADJUST: f64 = 32_000.0;

/// How far a glyph may be from its place before an adjustment puts it back,
/// in thousandths of the font size. Adjustments are rounded one by one, so
/// that a kerning pair is written the same every time.
const MAX_DRIFT: f64 = 0.2;

/// What `TJ` adjustments are rounded to, in thousandths of the font size.
const ADJUST_STEP: f64 = 0.01;

/// A font of the page: `F` and a key, or `C` and the index of a Type 3 one.
pub(super) type FontId = (u8, u16);

/// The properties of a marked-content sequence.
#[derive(Debug, Clone, Copy)]
pub(super) enum Properties<'t> {
    None,
    /// Its MCID.
    Mcid(u64),
    /// A header or a footer, as the subtype says.
    Pagination(&'static str),
    /// The text it stands for, as the bytes of a text string.
    ActualText(&'t [u8]),
}

/// Whether a text object is open.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Text {
    Closed,
    /// Without text yet.
    Empty,
    /// Its line starts here, in thousandths.
    At(i64, i64),
}

/// The graphics state set in the stream, as far as it is tracked.
#[derive(Debug, Clone, Copy)]
struct State {
    /// Fill colour, in thousandths.
    fill: Option<[i64; 3]>,
    /// Font and size, in thousandths.
    font: Option<(FontId, i64)>,
}

/// A content stream being written.
pub(super) struct PageStream {
    buf: Vec<u8>,
    state: State,
    saved: Vec<State>,
    text: Text,
    /// A rectangle of the current fill colour, not written yet: left, top,
    /// right and bottom. Each is a path of its own: readers align the edges
    /// of a lone rectangle to pixels, and thin lines stay sharp.
    rect: Option<[i64; 4]>,
    /// Marked-content sequences open, and whether each was opened inside
    /// the text object.
    marks: Vec<bool>,
    /// The largest real number written.
    real: f64,
    /// The longest string written, in bytes.
    string: usize,
    /// The most entries of an array written.
    array: usize,
    /// The limits of what pdf-writer wrote.
    limits: Limits,
}

/// `v` in thousandths, as [`round_pt`] rounds it: up to where an `f32`
/// tells them apart, without the way over the rounded number.
fn thousandths(v: f32) -> i64 {
    const EXACT: f32 = 8_192_000.0;
    let scaled = v * 1000.0;
    if scaled.abs() < EXACT {
        scaled.round() as i64
    } else {
        (f64::from(round_pt(v)) * UNIT).round() as i64
    }
}

impl PageStream {
    pub fn new() -> Self {
        Self {
            buf: Vec::with_capacity(4096),
            state: State {
                fill: None,
                font: None,
            },
            saved: Vec::new(),
            text: Text::Closed,
            rect: None,
            marks: Vec::new(),
            real: 0.0,
            string: 0,
            array: 0,
            limits: Limits::new(),
        }
    }

    /// Writes `v` thousandths, apart from what comes before.
    fn number(&mut self, v: i64) {
        if self
            .buf
            .last()
            .is_some_and(|b| !matches!(b, b'\n' | b' ' | b'[' | b')' | b'>' | b']'))
        {
            self.buf.push(b' ');
        }
        if v < 0 {
            self.buf.push(b'-');
        }
        let (whole, part) = (v.unsigned_abs() / 1000, v.unsigned_abs() % 1000);
        let long = whole > i32::MAX as u64;
        if part != 0 || long {
            self.real = self.real.max(v.unsigned_abs() as f64 / UNIT);
        }
        if whole != 0 || part == 0 {
            self.digits(whole);
        }
        if part != 0 {
            let digits = [part / 100, part / 10 % 10, part % 10].map(|d| b'0' + d as u8);
            let len = digits.iter().rposition(|&d| d != b'0').unwrap_or(0) + 1;
            self.buf.push(b'.');
            self.buf.extend_from_slice(&digits[..len]);
        } else if long {
            self.buf.extend_from_slice(b".0");
        }
    }

    /// Writes `v` in decimal.
    fn digits(&mut self, mut v: u64) {
        let mut digits = [0; 20];
        let mut at = digits.len();
        loop {
            at -= 1;
            digits[at] = b'0' + (v % 10) as u8;
            v /= 10;
            if v == 0 {
                break;
            }
        }
        self.buf.extend_from_slice(&digits[at..]);
    }

    fn numbers(&mut self, numbers: impl IntoIterator<Item = i64>) {
        for v in numbers {
            self.number(v);
        }
    }

    /// Writes operator `op`, after its operands.
    fn op(&mut self, op: &str) {
        if self
            .buf
            .last()
            .is_some_and(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'*'))
        {
            self.buf.push(b' ');
        }
        self.buf.extend_from_slice(op.as_bytes());
        self.buf.push(b'\n');
    }

    /// Writes the rectangle not written yet.
    fn flush(&mut self) {
        if let Some([x0, y0, x1, y1]) = self.rect.take() {
            self.end_text();
            self.numbers([x0, y0, x1 - x0, y1 - y0]);
            self.op("re");
            self.op("f");
        }
    }

    /// Ends the text object, if one is open.
    fn end_text(&mut self) {
        if std::mem::replace(&mut self.text, Text::Closed) != Text::Closed {
            debug_assert!(!self.marks.contains(&true), "a sequence across ET");
            self.op("ET");
        }
    }

    fn fill_color(&mut self, color: &[f32; 4]) {
        let rgb = [color[0], color[1], color[2]].map(thousandths);
        if self.state.fill != Some(rgb) {
            self.flush();
            self.state.fill = Some(rgb);
            self.numbers(rgb);
            self.op("rg");
        }
    }

    /// Fills `r`.
    pub fn fill_rect(&mut self, r: Rect, color: &[f32; 4]) {
        self.fill_color(color);
        let rect = [r.x, r.y, r.x + r.w, r.y + r.h].map(thousandths);
        if let Some(last) = &mut self.rect {
            let same = |a: usize, b: usize| last[a] == rect[a] && last[b] == rect[b];
            if same(1, 3) && last[2] == rect[0] && rect[0] <= rect[2] {
                last[2] = rect[2];
                return;
            }
            if same(0, 2) && last[3] == rect[1] && rect[1] <= rect[3] {
                last[3] = rect[3];
                return;
            }
        }
        self.flush();
        self.rect = Some(rect);
    }

    /// Fills the path `segs`.
    pub fn fill_path(&mut self, segs: &[PathSeg], color: &[f32; 4], even_odd: bool) {
        if let Some(r) = rect(segs) {
            return self.fill_rect(r, color);
        }
        self.fill_color(color);
        self.outside();
        self.path(segs);
        self.op(if even_odd { "f*" } else { "f" });
    }

    fn path(&mut self, segs: &[PathSeg]) {
        use PathSeg::{Close, CubicTo, LineTo, MoveTo};
        for s in segs {
            match *s {
                MoveTo(x, y) => {
                    self.numbers([x, y].map(thousandths));
                    self.op("m");
                }
                LineTo(x, y) => {
                    self.numbers([x, y].map(thousandths));
                    self.op("l");
                }
                CubicTo(x1, y1, x2, y2, x3, y3) => {
                    self.numbers([x1, y1, x2, y2, x3, y3].map(thousandths));
                    self.op("c");
                }
                Close => self.op("h"),
            }
        }
    }

    /// Intersects the clip with `r`.
    pub fn clip_rect(&mut self, r: Rect) {
        self.outside();
        self.numbers([r.x, r.y, r.w, r.h].map(thousandths));
        self.op("re");
        self.op("W");
        self.op("n");
    }

    /// Intersects the clip with a path.
    pub fn clip_path(&mut self, segs: &[PathSeg], even_odd: bool) {
        self.outside();
        self.path(segs);
        self.op(if even_odd { "W*" } else { "W" });
        self.op("n");
    }

    pub fn save(&mut self) {
        self.outside();
        self.saved.push(self.state);
        self.op("q");
    }

    pub fn restore(&mut self) {
        self.outside();
        if let Some(state) = self.saved.pop() {
            self.state = state;
        }
        self.op("Q");
    }

    /// Sets the graphics state parameters `name` of the resources.
    pub fn set_parameters(&mut self, name: &str) {
        self.flush();
        self.buf.push(b'/');
        self.buf.extend_from_slice(name.as_bytes());
        self.op("gs");
    }

    /// Before an operator that is not written in a text object.
    fn outside(&mut self) {
        self.flush();
        self.end_text();
    }

    /// Writes what `f` writes with pdf-writer, outside text objects. It
    /// leaves the state tracked here as it was.
    pub fn other(&mut self, f: impl FnOnce(&mut Content)) {
        self.outside();
        self.write(f);
    }

    fn write(&mut self, f: impl FnOnce(&mut Content)) {
        let mut c = Content::new();
        f(&mut c);
        let buf = c.finish();
        self.limits.merge(buf.limits());
        if !buf.as_slice().is_empty() {
            self.buf.extend_from_slice(buf.as_slice());
            self.buf.push(b'\n');
        }
    }

    /// Begins a marked-content sequence tagged `tag`; inside the text object
    /// when `text`, which says that only text is drawn in it.
    pub fn begin_mark(&mut self, tag: &[u8], text: bool, properties: Properties<'_>) {
        self.flush();
        if !text {
            self.end_text();
        } else if self.text == Text::Closed {
            self.op("BT");
            self.text = Text::Empty;
        }
        self.marks.push(text);
        self.buf.push(b'/');
        self.buf.extend_from_slice(tag);
        match properties {
            Properties::None => return self.op("BMC"),
            Properties::Mcid(id) => {
                self.buf.extend_from_slice(b" <</MCID ");
                self.digits(id);
            }
            Properties::Pagination(subtype) => {
                self.buf.extend_from_slice(b" <</Type/Pagination/Subtype/");
                self.buf.extend_from_slice(subtype.as_bytes());
            }
            Properties::ActualText(text) => {
                self.buf.extend_from_slice(b" <</ActualText");
                self.literal(text);
            }
        }
        self.buf.extend_from_slice(b">> ");
        self.op("BDC");
    }

    /// Ends the innermost marked-content sequence.
    pub fn end_mark(&mut self) {
        self.flush();
        if self.marks.pop() == Some(false) {
            self.end_text();
        }
        self.op("EMC");
    }

    /// Goes to the baseline origin (`x`, `y`), in thousandths, in a text
    /// object: with a text matrix that undoes the page's flip at first,
    /// and a move from where the line before starts after it.
    fn move_to(&mut self, x: i64, y: i64) {
        if self.text == Text::Closed {
            self.op("BT");
        }
        if let Text::At(from_x, from_y) = self.text {
            self.numbers([x - from_x, from_y - y]);
            self.op("Td");
        } else {
            self.numbers([1000, 0, 0, -1000, x, y]);
            self.op("Tm");
        }
        self.text = Text::At(x, y);
    }

    fn set_font(&mut self, font: FontId, size: f32) {
        let set = (font, thousandths(size));
        if self.state.font != Some(set) {
            self.state.font = Some(set);
            self.buf.push(b'/');
            self.buf.push(font.0);
            self.digits(u64::from(font.1));
            self.number(set.1);
            self.op("Tf");
        }
    }

    /// Writes a string of `bytes` as they are, but for those a literal
    /// string escapes.
    fn literal(&mut self, bytes: &[u8]) {
        self.string = self.string.max(bytes.len());
        self.buf.push(b'(');
        for &b in bytes {
            match b {
                b'(' | b')' | b'\\' => self.buf.extend_from_slice(&[b'\\', b]),
                b'\r' => self.buf.extend_from_slice(b"\\r"),
                _ => self.buf.push(b),
            }
        }
        self.buf.push(b')');
    }

    /// One glyph of a Type 3 font, code `code` at (`x`, `y`).
    pub fn type3_glyph(&mut self, font: u16, code: u8, size: f32, (x, y): (f32, f32)) {
        self.flush();
        self.set_font((b'C', font), size);
        self.move_to(thousandths(x), thousandths(y));
        self.literal(&[code]);
        self.op("Tj");
    }

    /// Text: one `TJ` for each stretch of glyphs on the baseline, with an
    /// adjustment wherever a glyph is not where the one before it ends
    /// (kerning, letter spacing); a glyph further than [`MAX_ADJUST`] from
    /// the pen starts a new stretch. With `skip_notdef` (PDF/A, PDF/UA),
    /// `.notdef` glyphs are left out and the next glyph keeps its place.
    /// When `tagged`, a glyph without text of its own is in a span that
    /// says so.
    pub fn text(&mut self, t: &TextOp, font: &LoadedFont<'_>, skip_notdef: bool, tagged: bool) {
        self.flush();
        self.fill_color(&t.color);
        self.set_font((b'F', t.font), t.size);
        let silent = |g: &TextGlyph| tagged && g.continues;
        let mut glyphs = t.glyphs.iter().filter(|g| !(skip_notdef && g.id == 0));
        let mut next = glyphs.next();
        while let Some(first) = next {
            let (x, y) = (
                thousandths(t.x + first.x),
                thousandths(t.y - first.y_offset),
            );
            self.move_to(x, y);
            if first.y_offset != 0.0 || silent(first) {
                if silent(first) {
                    self.begin_mark(b"Span", true, Properties::ActualText(b""));
                }
                let mut code = Vec::with_capacity(2);
                font.codes().write(first.id, &mut code);
                self.literal(&code);
                self.op("Tj");
                if silent(first) {
                    self.end_mark();
                }
                next = glyphs.next();
                continue;
            }
            next = self.stretch(t, font, (first, x), || {
                glyphs.next().map(|g| (g, g.y_offset == 0.0 && !silent(g)))
            });
        }
    }

    /// Shows glyphs from `first`, at `x` thousandths, for as long as `next`
    /// gives one that goes on this stretch; returns the one that does not.
    fn stretch<'g>(
        &mut self,
        t: &TextOp,
        font: &LoadedFont<'_>,
        (first, x): (&'g TextGlyph, i64),
        mut next: impl FnMut() -> Option<(&'g TextGlyph, bool)>,
    ) -> Option<&'g TextGlyph> {
        let size = f64::from(t.size);
        let scale = f64::from(font.scale(t.size));
        let codes = font.codes();
        let mut run = Vec::with_capacity(64);
        codes.write(first.id, &mut run);
        let mut advance = f64::from(font.advance(first.id)) * scale;
        let mut end = f64::from(first.x) + advance;
        let mut pen = x as f64 / UNIT - f64::from(t.x) + advance;
        let mut entries = 1;
        self.buf.push(b'[');
        let rest = loop {
            let Some((g, goes_on)) = next() else {
                break None;
            };
            if !goes_on {
                break Some(g);
            }
            let at = f64::from(g.x);
            let units = |v: f64| {
                if size == 0.0 {
                    0.0
                } else {
                    (v * UNIT / size / ADJUST_STEP).round() * ADJUST_STEP
                }
            };
            let mut adjust = units(at - end);
            if ((at - pen) * UNIT / size - adjust).abs() > MAX_DRIFT {
                adjust = units(at - pen);
            }
            if adjust.abs() > MAX_ADJUST {
                break Some(g);
            }
            if adjust != 0.0 {
                self.literal(&run);
                run.clear();
                entries += 2;
                self.number((-adjust * UNIT).round() as i64);
            }
            codes.write(g.id, &mut run);
            advance = f64::from(font.advance(g.id)) * scale;
            end = at + advance;
            pen += adjust * size / UNIT + advance;
        };
        self.literal(&run);
        self.array = self.array.max(entries);
        self.buf.push(b']');
        self.op("TJ");
        rest
    }

    /// The stream's bytes, within the limits of `profile`.
    pub fn finish(mut self, profile: Profile) -> Result<Vec<u8>, InkoxideError> {
        self.outside();
        if self.buf.last() == Some(&b'\n') {
            self.buf.pop();
        }
        debug_assert!(self.real <= f64::from(MAX_NUMBER) && self.limits.real() <= MAX_NUMBER);
        profile.check_limits(&self.limits)?;
        profile.check_lengths(self.real as f32, self.string, self.array)?;
        profile.check_nesting(&self.buf)?;
        Ok(self.buf)
    }
}

/// The rectangle that `segs` draws, when it is one whose sides are
/// horizontal and vertical.
fn rect(segs: &[PathSeg]) -> Option<Rect> {
    use PathSeg::{Close, LineTo, MoveTo};
    let &[MoveTo(x0, y0), LineTo(x1, y1), LineTo(x2, y2), LineTo(x3, y3), Close] = segs else {
        return None;
    };
    let across = y0 == y1 && x1 == x2 && y2 == y3 && x3 == x0;
    let down = x0 == x1 && y1 == y2 && x2 == x3 && y3 == y0;
    (across || down).then(|| Rect::new(x0.min(x2), y0.min(y2), (x2 - x0).abs(), (y2 - y0).abs()))
}

#[cfg(test)]
mod tests {
    use super::{thousandths, PageStream, Properties};
    use crate::geom::Rect;
    use crate::pdf::{round_pt, Profile};

    const INK: [f32; 4] = [0.0, 0.0, 0.0, 1.0];

    fn written(f: impl FnOnce(&mut PageStream)) -> String {
        let mut c = PageStream::new();
        f(&mut c);
        String::from_utf8(c.finish(Profile::default()).unwrap()).unwrap()
    }

    fn number(v: f32) -> String {
        written(|c| c.number(thousandths(v)))
    }

    /// What pdf-writer writes for `v`, without the zero before the point.
    fn shortest(v: f32) -> String {
        let mut c = pdf_writer::Content::new();
        c.op("w").operand(round_pt(v));
        let text = String::from_utf8(c.finish().into_vec()).unwrap();
        let text = text.strip_suffix(" w").unwrap();
        match text.strip_prefix('-').unwrap_or(text) {
            zero if zero.starts_with("0.") => text.replacen("0.", ".", 1),
            _ => text.to_owned(),
        }
    }

    /// Numbers have the digits of the shortest text of the rounded value up
    /// to where an `f32` tells thousandths apart, and past it are the same
    /// value.
    #[test]
    fn numbers_are_written_as_their_shortest_text() {
        for i in -2_000_000..2_000_000i32 {
            let v = i as f32 * 0.000_37;
            assert_eq!(number(v), shortest(v), "{v}");
        }
        for i in 0..200_000i32 {
            let v = 2.0 + i as f32 * 0.040_9;
            assert_eq!(number(v), shortest(v), "{v}");
        }
        for v in [8192.001, 14_400.123, 99_999.99, 1e6 + 0.5, 1.234_567e9] {
            assert_eq!(number(v).parse::<f32>().unwrap(), round_pt(v), "{v}");
        }
        assert_eq!(number(3e9), "3000000000.0");
        assert_eq!(number(f32::NAN), "0");
    }

    /// Colours are set once, and rectangles that continue one another are
    /// one.
    #[test]
    fn rectangles_that_continue_are_joined() {
        let out = written(|c| {
            c.fill_rect(Rect::new(10.0, 5.0, 20.0, 0.5), &INK);
            c.fill_rect(Rect::new(30.0, 5.0, 12.25, 0.5), &INK);
            c.fill_rect(Rect::new(50.0, 5.0, 1.0, 1.0), &INK);
            c.fill_rect(Rect::new(50.0, 6.0, 1.0, 1.0), &[1.0, 0.0, 0.0, 1.0]);
        });
        assert_eq!(
            out,
            "0 0 0 rg\n10 5 32.25 .5 re\nf\n50 5 1 1 re\nf\n1 0 0 rg\n50 6 1 1 re\nf"
        );
    }

    /// `Q` brings back the state its `q` saved.
    #[test]
    fn restoring_forgets_what_was_set_inside() {
        let red = [1.0, 0.0, 0.0, 1.0];
        let out = written(|c| {
            let r = Rect::new(0.0, 0.0, 1.0, 1.0);
            c.fill_rect(r, &INK);
            c.save();
            c.fill_rect(r, &red);
            c.restore();
            c.fill_rect(r, &INK);
            c.fill_rect(r, &red);
        });
        let colours: Vec<&str> = out.lines().filter(|l| l.ends_with("rg")).collect();
        assert_eq!(colours, ["0 0 0 rg", "1 0 0 rg", "1 0 0 rg"]);
    }

    /// Text objects go on over sequences that hold only text, and end
    /// before the others.
    #[test]
    fn sequences_and_text_objects_nest() {
        let out = written(|c| {
            c.begin_mark(b"P", true, Properties::Mcid(0));
            c.type3_glyph(0, 1, 10.0, (5.0, 6.0));
            c.end_mark();
            c.begin_mark(b"P", true, Properties::Mcid(1));
            c.type3_glyph(0, b'(', 10.0, (7.5, 4.0));
            c.end_mark();
            c.begin_mark(b"Artifact", false, Properties::None);
            c.fill_rect(Rect::new(0.0, 0.0, 1.0, 1.0), &INK);
            c.end_mark();
        });
        assert_eq!(
            out,
            "BT\n/P <</MCID 0>> BDC\n/C0 10 Tf\n1 0 0 -1 5 6 Tm\n(\u{1})Tj\nEMC\n\
             /P <</MCID 1>> BDC\n2.5 2 Td\n(\\()Tj\nEMC\nET\n\
             /Artifact BMC\n0 0 0 rg\n0 0 1 1 re\nf\nEMC"
        );
    }
}
