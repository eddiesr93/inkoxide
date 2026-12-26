//! TrueType subsets cut down to what a PDF file needs of them (ISO
//! 32000-1, 9.9.2): the tables a reader draws glyphs with, without the
//! names, and without the instructions that fit outlines to the pixels of
//! low-resolution screens.

/// The tables of an embedded program, in the order they are written.
const KEPT: [&[u8; 4]; 9] = [
    b"cvt ", b"fpgm", b"glyf", b"head", b"hhea", b"hmtx", b"loca", b"maxp", b"prep",
];

/// The tables only instructions use.
const HINTS: [&[u8; 4]; 3] = [b"cvt ", b"fpgm", b"prep"];

/// Bits of a composite glyph's component flags.
const ARGS_ARE_WORDS: u16 = 1;
const HAS_SCALE: u16 = 1 << 3;
const MORE_COMPONENTS: u16 = 1 << 5;
const HAS_TWO_SCALES: u16 = 1 << 6;
const HAS_MATRIX: u16 = 1 << 7;
const HAS_INSTRUCTIONS: u16 = 1 << 8;

/// Parts of the names of fonts whose instructions build the glyphs, not
/// only fit them to pixels: without them their strokes are out of place.
/// These are the families `FreeType` always runs the instructions of.
const BUILT_BY_INSTRUCTIONS: [&str; 26] = [
    "cpop",
    "DFGirl-W6-WIN-BF",
    "DFGothic-EB",
    "DFGyoSho-Lt",
    "DFHei",
    "DFHSGothic-W5",
    "DFHSMincho-W3",
    "DFHSMincho-W7",
    "DFKaiSho-SB",
    "DFKaiShu",
    "DFKai-SB",
    "DFMing",
    "DLC",
    "DLCHayMedium",
    "DLCHayBold",
    "DLCKaiMedium",
    "DLCLiShu",
    "DLCRoundBold",
    "HuaTianKaiTiJian",
    "HuaTianSongTiJian",
    "Ming(for ISO10646)",
    "MingLiU",
    "MingMedium",
    "PMingLiU",
    "MingLi43",
    "MingLiHKSCS",
];

/// Whether the font named `name` (its family or `PostScript` name) needs
/// its instructions to look right at any size.
pub(super) fn needs_instructions(name: &str) -> bool {
    BUILT_BY_INSTRUCTIONS.iter().any(|n| name.contains(n))
}

fn u16_at(data: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_be_bytes(data.get(at..at + 2)?.try_into().ok()?))
}

fn u32_at(data: &[u8], at: usize) -> Option<usize> {
    let v = u32::from_be_bytes(data.get(at..at + 4)?.try_into().ok()?);
    usize::try_from(v).ok()
}

/// Table `tag` of the font `program`.
fn table(program: &[u8], tag: [u8; 4]) -> Option<&[u8]> {
    let count = usize::from(u16_at(program, 4)?);
    let record = (0..count)
        .map(|i| 12 + 16 * i)
        .find(|&r| program.get(r..r + 4) == Some(&tag[..]))?;
    let start = u32_at(program, record + 8)?;
    program.get(start..start.checked_add(u32_at(program, record + 12)?)?)
}

/// `program`, a TrueType subset, with only the tables of [`KEPT`], and
/// with its instructions when `hinted`. `None` when they cannot be read.
pub(super) fn compact(program: &[u8], hinted: bool) -> Option<Vec<u8>> {
    let mut tables: Vec<(&[u8; 4], Vec<u8>)> = Vec::new();
    for tag in KEPT {
        if let Some(data) = table(program, *tag).filter(|_| hinted || !HINTS.contains(&tag)) {
            tables.push((tag, data.to_vec()));
        }
    }
    if !hinted {
        let long = u16_at(table(program, *b"head")?, 50)? != 0;
        let (glyf, loca) = unhinted(table(program, *b"glyf")?, table(program, *b"loca")?, long)?;
        for (tag, data) in &mut tables {
            match *tag {
                b"glyf" => data.clone_from(&glyf),
                b"loca" => data.clone_from(&loca),
                b"maxp" => {
                    if let Some(limits) = data.get_mut(14..28) {
                        limits.fill(0);
                        limits[1] = 1;
                    }
                }
                _ => {}
            }
        }
    }
    let version = program.get(..4)?;
    (!tables.is_empty()).then(|| assemble(version, tables))
}

/// The glyphs `glyf` without their instructions, and where they are, in
/// the format of `loca` (`long` offsets or halved ones).
fn unhinted(glyf: &[u8], loca: &[u8], long: bool) -> Option<(Vec<u8>, Vec<u8>)> {
    let size = if long { 4 } else { 2 };
    let at = |i: usize| {
        if long {
            u32_at(loca, 4 * i)
        } else {
            Some(2 * usize::from(u16_at(loca, 2 * i)?))
        }
    };
    let count = (loca.len() / size).checked_sub(1)?;
    let mut out = Vec::with_capacity(glyf.len());
    let mut offsets = Vec::with_capacity(loca.len());
    for i in 0..=count {
        if long {
            offsets.extend(u32::try_from(out.len()).ok()?.to_be_bytes());
        } else {
            offsets.extend(u16::try_from(out.len() / 2).ok()?.to_be_bytes());
        }
        if i < count {
            let glyph = glyf.get(at(i)?..at(i + 1)?)?;
            if !glyph.is_empty() {
                unhinted_glyph(glyph, &mut out)?;
                out.resize(out.len().next_multiple_of(if long { 4 } else { 2 }), 0);
            }
        }
    }
    Some((out, offsets))
}

/// Appends `glyph` to `out` without its instructions.
fn unhinted_glyph(glyph: &[u8], out: &mut Vec<u8>) -> Option<()> {
    let contours = u16_at(glyph, 0)?.cast_signed();
    if let Ok(contours) = usize::try_from(contours) {
        let ends = 10 + 2 * contours;
        out.extend(glyph.get(..ends)?);
        out.extend([0, 0]);
        if contours == 0 {
            return Some(());
        }
        let points = usize::from(u16_at(glyph, ends - 2)?) + 1;
        let start = ends + 2 + usize::from(u16_at(glyph, ends)?);
        let outline = glyph.get(start..)?;
        out.extend(outline.get(..outline_len(outline, points)?)?);
        return Some(());
    }
    let start = out.len();
    let mut at = 10;
    loop {
        let flags = u16_at(glyph, at)?;
        let kept = out.len() - start;
        if kept == 0 {
            out.extend(glyph.get(..10)?);
        }
        let args = if flags & ARGS_ARE_WORDS == 0 { 2 } else { 4 };
        let scale = if flags & HAS_SCALE != 0 {
            2
        } else if flags & HAS_TWO_SCALES != 0 {
            4
        } else if flags & HAS_MATRIX != 0 {
            8
        } else {
            0
        };
        let end = at + 4 + args + scale;
        out.extend((flags & !HAS_INSTRUCTIONS).to_be_bytes());
        out.extend(glyph.get(at + 2..end)?);
        at = end;
        if flags & MORE_COMPONENTS == 0 {
            return Some(());
        }
    }
}

/// The length of the flags and coordinates of the `points` points of a
/// simple glyph, which `outline` starts with.
fn outline_len(outline: &[u8], points: usize) -> Option<usize> {
    let (mut at, mut seen, mut coordinates) = (0, 0, 0);
    while seen < points {
        let flag = *outline.get(at)?;
        at += 1;
        let mut times = 1;
        if flag & 8 != 0 {
            times += usize::from(*outline.get(at)?);
            at += 1;
        }
        let times = times.min(points - seen);
        let size = |short: u8, same: u8| match (flag & short != 0, flag & same != 0) {
            (true, _) => 1,
            (false, true) => 0,
            (false, false) => 2,
        };
        coordinates += times * (size(2, 16) + size(4, 32));
        seen += times;
    }
    Some(at + coordinates)
}

/// The sum of `data` as big-endian 32-bit words, padded with zeros.
fn checksum(data: &[u8]) -> u32 {
    data.chunks(4).fold(0u32, |sum, word| {
        let mut bytes = [0; 4];
        bytes[..word.len()].copy_from_slice(word);
        sum.wrapping_add(u32::from_be_bytes(bytes))
    })
}

/// The font file of `version` that holds `tables`, sorted by tag.
fn assemble(version: &[u8], mut tables: Vec<(&[u8; 4], Vec<u8>)>) -> Vec<u8> {
    let count = tables.len();
    let log = count.ilog2();
    let range = 16 << log;
    let mut out = version.to_vec();
    for field in [count, range, log as usize, 16 * count - range] {
        out.extend((field as u16).to_be_bytes());
    }
    let mut offset = 12 + 16 * count;
    let mut adjustment = None;
    for (tag, data) in &mut tables {
        if *tag == b"head" && data.len() >= 12 {
            data[8..12].fill(0);
            adjustment = Some(offset + 8);
        }
        out.extend(*tag);
        for field in [checksum(data), offset as u32, data.len() as u32] {
            out.extend(field.to_be_bytes());
        }
        offset += data.len().next_multiple_of(4);
    }
    for (_, data) in &tables {
        out.extend(data);
        out.resize(out.len().next_multiple_of(4), 0);
    }
    if let Some(at) = adjustment {
        let sum = 0xB1B0_AFBAu32.wrapping_sub(checksum(&out));
        out[at..at + 4].copy_from_slice(&sum.to_be_bytes());
    }
    out
}

#[cfg(test)]
mod tests {
    use super::{checksum, compact, table, KEPT};

    /// The glyphs of Inter for `text`, as the subsetter gives them.
    pub(super) fn subset(text: &str) -> Vec<u8> {
        use read_fonts::TableProvider as _;
        let font = crate::test_fixtures::fixture("fonts/Inter-Regular.ttf");
        let cmap = read_fonts::FontRef::new(&font).unwrap();
        let cmap = cmap.cmap().unwrap();
        let mut glyphs: Vec<u16> = text
            .chars()
            .map(|c| cmap.map_codepoint(c).unwrap().to_u32() as u16)
            .collect();
        glyphs.sort_unstable();
        let remapper = subsetter::GlyphRemapper::new_from_glyphs_sorted(&glyphs);
        subsetter::subset(&font, 0, &remapper).unwrap()
    }

    #[test]
    fn only_the_tables_drawn_with_are_kept() {
        let whole = subset("Hxé");
        let compact = compact(&whole, true).unwrap();
        assert!(compact.len() < whole.len());
        assert_eq!(checksum(&compact), 0xB1B0_AFBA);
        for tag in KEPT.into_iter().filter(|t| *t != b"head") {
            assert_eq!(table(&compact, *tag), table(&whole, *tag), "{tag:?}");
        }
        assert!(table(&whole, *b"name").is_some() && table(&compact, *b"name").is_none());
        read_fonts::FontRef::new(&compact).unwrap();
    }

    #[test]
    fn a_broken_program_is_left_alone() {
        let whole = subset("Hx");
        for len in [0, 3, 5] {
            assert_eq!(compact(&whole[..len], false), None);
        }
    }

    /// Without instructions, outlines and advances are the same, of simple
    /// glyphs and composite ones.
    #[test]
    fn outlines_do_not_need_the_instructions() {
        use crate::test_fixtures::fixture;
        let fonts = [
            "Inter-Regular",
            "Inter-Bold",
            "NotoSans-Regular",
            "NotoSansArabic-Regular",
            "RobotoMono-Regular",
        ];
        let mut lighter = 0;
        for name in fonts {
            let font = fixture(&format!("fonts/{name}.ttf"));
            let whole = compact(&font, true).unwrap();
            let light = compact(&font, false).unwrap();
            lighter += usize::from(light.len() < whole.len());
            assert_eq!(checksum(&light), 0xB1B0_AFBA, "{name}");
            for tag in super::HINTS {
                assert_eq!(table(&light, *tag), None, "{name}");
            }
            let glyphs = crate::fonts::tests::glyphs;
            assert!(glyphs(&light.into()) == glyphs(&whole.into()), "{name}");
        }
        assert!(lighter > 0);
    }

    #[test]
    fn fonts_built_by_instructions_are_known() {
        assert!(super::needs_instructions("PMingLiU"));
        assert!(super::needs_instructions("DFKaiShu-SB-Estd-BF"));
        assert!(!super::needs_instructions("Inter-Regular"));
    }
}
