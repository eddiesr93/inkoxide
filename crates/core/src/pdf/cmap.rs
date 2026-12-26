//! `CMap`s: the text of each character code of a font (`ToUnicode`, ISO
//! 32000-1, 9.10.3), and the CIDs of its codes (9.7.5).

use std::collections::BTreeSet;
use std::fmt::Write as _;

use crate::fonts::ASCII;

/// Most entries of one `beginbfchar` or `beginbfrange` section.
const PER_SECTION: usize = 100;

/// What comes before the entries, but for the writing mode and the code
/// space.
const HEAD: &str = "/CIDInit/ProcSet findresource begin\n\
    12 dict begin\n\
    begincmap\n\
    /CIDSystemInfo<</Registry(Adobe)/Ordering(Identity)/Supplement 0>>def\n\
    /CMapName/Custom def\n\
    /CMapType 2 def\n";

/// What comes after the entries.
const TAIL: &str = "endcmap\n\
    CMapName currentdict/CMap defineresource pop\n\
    end\n\
    end";

/// The codes of a font.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CodeSpace {
    /// One byte each.
    One,
    /// Two bytes each.
    Two,
    /// Those of [`crate::fonts::Codes`]: ASCII in one byte, the others in
    /// two.
    Compact,
}

impl CodeSpace {
    fn ranges(self) -> &'static str {
        match self {
            Self::One => "1 begincodespacerange\n<00><FF>\nendcodespacerange\n",
            Self::Two => "1 begincodespacerange\n<0000><FFFF>\nendcodespacerange\n",
            Self::Compact => {
                "3 begincodespacerange\n<20><7E>\n<0000><1FFF>\n<7F00><FFFF>\nendcodespacerange\n"
            }
        }
    }

    /// The bytes of `code`.
    pub fn width(self, code: u16) -> usize {
        match self {
            Self::One => 1,
            Self::Compact if u8::try_from(code).is_ok_and(|c| ASCII.contains(&c)) => 1,
            Self::Two | Self::Compact => 2,
        }
    }

    /// Writes `code`.
    fn write(self, out: &mut String, code: u16) {
        let _ = write!(out, "<{code:0digits$X}>", digits = 2 * self.width(code));
    }
}

/// The `CMap` of [`CodeSpace::Compact`], where each code is its CID: those
/// of one byte, and those of two that start with one of `leads`, for text
/// that goes down when `vertical`.
pub(super) fn to_cids(leads: &BTreeSet<u8>, vertical: bool) -> Vec<u8> {
    let mut out = String::from(HEAD);
    if vertical {
        out.push_str("/WMode 1 def\n");
    }
    out.push_str(CodeSpace::Compact.ranges());
    let mut ranges = vec![(u16::from(*ASCII.start()), u16::from(*ASCII.end()))];
    ranges.extend(leads.iter().map(|&lead| {
        (
            u16::from_be_bytes([lead, 0]),
            u16::from_be_bytes([lead, 0xFF]),
        )
    }));
    for section in ranges.chunks(PER_SECTION) {
        let _ = writeln!(out, "{} begincidrange", section.len());
        for &(first, last) in section {
            let digits = if first < 0x100 && last < 0xFF { 2 } else { 4 };
            let _ = writeln!(out, "<{first:0digits$X}><{last:0digits$X}>{first}");
        }
        out.push_str("endcidrange\n");
    }
    out.push_str(TAIL);
    out.into_bytes()
}

/// Consecutive codes whose texts are single characters that go up with
/// them, or one code and its text.
struct Entry {
    first: u16,
    last: u16,
    /// The text of `first`, as UTF-16.
    text: Vec<u16>,
}

impl Entry {
    /// Whether `code`, whose text is `text`, goes on this range. The codes
    /// of a range differ in their last byte only, and so do the
    /// characters.
    fn takes(&self, code: u16, text: &[u16]) -> bool {
        let ([from], [to]) = (&self.text[..], text) else {
            return false;
        };
        let n = code - self.first;
        self.last.checked_add(1) == Some(code)
            && self.first >> 8 == code >> 8
            && from.checked_add(n) == Some(*to)
            && from >> 8 == to >> 8
            && !(0xD800..0xE000).contains(to)
    }
}

/// The `CMap` that gives each code of `texts`, in ascending order, its
/// text, in a font whose codes are `space`.
pub(super) fn to_unicode<'t>(
    texts: impl IntoIterator<Item = (u16, &'t str)>,
    space: CodeSpace,
) -> Vec<u8> {
    let mut entries: Vec<Entry> = Vec::new();
    for (code, text) in texts {
        let text: Vec<u16> = text.encode_utf16().collect();
        match entries.last_mut() {
            Some(e) if e.takes(code, &text) => e.last = code,
            _ => entries.push(Entry {
                first: code,
                last: code,
                text,
            }),
        }
    }
    let mut out = String::from(HEAD);
    out.push_str(space.ranges());
    let (single, ranges): (Vec<&Entry>, Vec<&Entry>) =
        entries.iter().partition(|e| e.first == e.last);
    for (name, entries) in [("bfchar", single), ("bfrange", ranges)] {
        for section in entries.chunks(PER_SECTION) {
            let _ = writeln!(out, "{} begin{name}", section.len());
            for e in section {
                space.write(&mut out, e.first);
                if e.last > e.first {
                    space.write(&mut out, e.last);
                }
                out.push('<');
                for unit in &e.text {
                    let _ = write!(out, "{unit:04X}");
                }
                out.push_str(">\n");
            }
            let _ = writeln!(out, "end{name}");
        }
    }
    out.push_str(TAIL);
    out.into_bytes()
}

#[cfg(test)]
mod tests {
    use super::{to_cids, to_unicode, CodeSpace};

    fn body(texts: &[(u16, &str)], space: CodeSpace) -> String {
        let cmap = String::from_utf8(to_unicode(texts.iter().copied(), space)).unwrap();
        let start = cmap.find("begincodespacerange\n").unwrap() + 20;
        cmap[start..cmap.find("endcmap").unwrap()].to_owned()
    }

    #[test]
    fn consecutive_characters_share_a_range() {
        assert_eq!(
            body(
                &[(3, "a"), (4, "b"), (5, "c"), (7, "fi"), (8, "😀")],
                CodeSpace::Two
            ),
            "<0000><FFFF>\nendcodespacerange\n\
             2 beginbfchar\n<0007><00660069>\n<0008><D83DDE00>\nendbfchar\n\
             1 beginbfrange\n<0003><0005><0061>\nendbfrange\n"
        );
        assert_eq!(
            body(&[(1, "x"), (2, "y")], CodeSpace::One),
            "<00><FF>\nendcodespacerange\n1 beginbfrange\n<01><02><0078>\nendbfrange\n"
        );
    }

    /// Only the last byte of the codes, and of the characters, goes up in
    /// a range, and a section has at most 100 entries.
    #[test]
    fn ranges_keep_within_the_last_byte() {
        let split = body(&[(0xFF, "a"), (0x100, "b")], CodeSpace::Two);
        assert!(split.contains("2 beginbfchar\n<00FF><0061>\n<0100><0062>\n"));
        let split = body(&[(1, "\u{FF}"), (2, "\u{100}")], CodeSpace::Two);
        assert!(split.contains("2 beginbfchar\n"), "{split}");
        let many: Vec<(u16, &str)> = (0..150).map(|c| (c * 2, "z")).collect();
        let split = body(&many, CodeSpace::Two);
        assert!(split.contains("100 beginbfchar\n") && split.contains("50 beginbfchar\n"));
    }

    /// Compact codes are as long as they are written in text.
    #[test]
    fn compact_codes_have_one_byte_or_two() {
        let texts = body(&[(65, "A"), (66, "B"), (0x141, "fi")], CodeSpace::Compact);
        assert_eq!(
            texts,
            "<20><7E>\n<0000><1FFF>\n<7F00><FFFF>\nendcodespacerange\n\
             1 beginbfchar\n<0141><00660069>\nendbfchar\n\
             1 beginbfrange\n<41><42><0041>\nendbfrange\n"
        );
        let cids = to_cids(&[0, 0x81].into(), true);
        let cids = String::from_utf8(cids).unwrap();
        assert!(cids.contains("/WMode 1 def\n"));
        assert!(cids.contains(
            "3 begincidrange\n<20><7E>32\n<0000><00FF>0\n<8100><81FF>33024\nendcidrange\n"
        ));
    }
}
