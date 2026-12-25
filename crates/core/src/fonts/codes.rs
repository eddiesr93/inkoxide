//! The character codes text is written in, each its glyph's CID too. The
//! glyphs of printable ASCII have the code of their character, one byte
//! long, and the others a code of two bytes, which starts with none of
//! those: a code depends on the font and the glyph only, so pages are
//! written without knowing what glyphs the others use. Codes are CIDs
//! because some readers (Quartz) look the text of a glyph up in `ToUnicode`
//! by its CID.

/// The characters whose glyphs have codes of one byte.
pub(crate) const ASCII: std::ops::RangeInclusive<u8> = b' '..=b'~';

/// How far the codes of the other glyphs are past their glyph ids: past
/// the CIDs of ASCII.
const OFFSET: u16 = *ASCII.end() as u16 + 1;

/// The first code of two bytes that would start with a character of ASCII.
const GAP: u16 = u16::from_be_bytes([*ASCII.start(), 0]);

/// How many codes start with one.
const GAP_LEN: u16 = u16::from_be_bytes([*ASCII.end() + 1, 0]) - GAP;

/// The most glyphs a font with such codes has.
const MOST_GLYPHS: u16 = u16::MAX - GAP_LEN - OFFSET;

/// The codes of a font's glyphs.
#[derive(Debug)]
pub(crate) struct Codes {
    /// By glyph id, up to the last one of ASCII, its character; 0 for a
    /// glyph of none.
    characters: Box<[u8]>,
    /// The glyph of each character of ASCII; 0 for none, or when it is
    /// that of an earlier one.
    glyphs: [u16; 95],
    /// Codes are one or two bytes long as above. In a font with more
    /// glyphs than such codes, every code is the glyph id, in two bytes.
    compact: bool,
}

impl Codes {
    /// The codes of a font with `count` glyphs, where `glyph` gives a
    /// character's.
    pub(super) fn new(count: u16, glyph: impl Fn(char) -> Option<u16>) -> Self {
        let mut codes = Self {
            characters: Box::default(),
            glyphs: [0; 95],
            compact: count <= MOST_GLYPHS,
        };
        if codes.compact {
            let mut characters = Vec::new();
            for (c, slot) in ASCII.zip(&mut codes.glyphs) {
                let Some(g) = glyph(char::from(c)).filter(|&g| g != 0 && g < count) else {
                    continue;
                };
                let at = usize::from(g);
                if characters.len() <= at {
                    characters.resize(at + 1, 0);
                }
                if characters[at] == 0 {
                    characters[at] = c;
                    *slot = g;
                }
            }
            codes.characters = characters.into();
        }
        codes
    }

    /// Whether codes are one or two bytes long, or else always two, the
    /// glyph id.
    pub fn compact(&self) -> bool {
        self.compact
    }

    fn character(&self, glyph: u16) -> Option<u8> {
        let c = self.characters.get(usize::from(glyph)).copied();
        c.filter(|&c| c != 0)
    }

    /// The code of `glyph`, and its CID.
    pub fn code(&self, glyph: u16) -> u16 {
        match self.character(glyph) {
            Some(c) => u16::from(c),
            None if self.compact => {
                let code = glyph + OFFSET;
                code + if code < GAP { 0 } else { GAP_LEN }
            }
            None => glyph,
        }
    }

    /// Appends the code of `glyph` to `text`.
    pub fn write(&self, glyph: u16, text: &mut Vec<u8>) {
        match self.character(glyph) {
            Some(c) => text.push(c),
            None => text.extend_from_slice(&self.code(glyph).to_be_bytes()),
        }
    }

    /// The glyph with `code`, if a glyph has it.
    pub fn glyph(&self, code: u16) -> Option<u16> {
        if !self.compact {
            return Some(code);
        }
        if let Some(place) = code.checked_sub(OFFSET) {
            let gap = if place < GAP - OFFSET { 0 } else { GAP_LEN };
            let glyph = place.checked_sub(gap)?;
            return (self.code(glyph) == code).then_some(glyph);
        }
        let at = code.checked_sub(u16::from(*ASCII.start()))?;
        Some(self.glyphs[usize::from(at)]).filter(|&g| g != 0)
    }
}

#[cfg(test)]
mod tests {
    use super::{Codes, ASCII, MOST_GLYPHS};

    /// Each glyph has a code of its own, as long as its first byte says.
    #[test]
    fn codes_tell_glyphs_apart() {
        let glyph = |c: char| match c {
            'A'..='Z' => Some(200 - c as u16),
            'a' => Some(199 - 65),
            '-' => Some(40),
            '!' => Some(9000),
            _ => None,
        };
        for count in [300, MOST_GLYPHS, MOST_GLYPHS + 1] {
            let codes = Codes::new(count, glyph);
            assert_eq!(codes.compact(), count <= MOST_GLYPHS);
            let mut seen = std::collections::BTreeSet::new();
            for g in 0..count {
                let mut text = Vec::new();
                codes.write(g, &mut text);
                let one = codes.compact() && ASCII.contains(&text[0]);
                assert_eq!(text.len(), if one { 1 } else { 2 }, "{g}");
                assert!(seen.insert(codes.code(g)), "{g}");
                assert_eq!(codes.glyph(codes.code(g)), Some(g));
            }
        }
        let codes = Codes::new(300, glyph);
        assert_eq!((codes.code(200 - 65), codes.code(40)), (65, 45));
        assert_eq!((codes.code(134), codes.code(0)), (66, 127));
        assert_eq!((codes.glyph(33), codes.glyph(127 + 40)), (None, None));
    }
}
