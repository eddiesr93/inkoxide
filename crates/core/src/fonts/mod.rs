//! Font registry, metrics, the per-render font set and the font programs
//! PDFs embed, whole or subset.
//!
//! Fonts are registered explicitly (no system font discovery: determinism).
//! Registration decodes WOFF and WOFF2 files to the font they wrap, then
//! parses and validates the font once, keeping read-fonts' model of it,
//! which caches what is read from it; per render, the fonts a document
//! declares take that model, at their instances, for glyph lookups and
//! advances (`FontSet`).
//!
//! The font-parsing library (read-fonts) and the subsetter stay in this
//! module: the rest of the engine sees glyph ids, advances, [`FontMetrics`]
//! and font programs. Shaping belongs to `text`, which takes each font's
//! read-fonts model from [`LoadedFont::shaping_font`]: the shaper
//! (harfrust) reads fonts through it.

mod cff;
mod codes;
mod color;
mod layout;
mod truetype;
mod woff;

pub(crate) use codes::{Codes, ASCII};

use std::collections::BTreeMap;
use std::fmt;
use std::sync::{Arc, Mutex, OnceLock};

use read_fonts::model::glyph::GlyphSourceOrder;
use read_fonts::model::{self, name::NameId};
use read_fonts::types::{GlyphId, Tag};
use read_fonts::{FontRef, TableProvider};

pub(crate) use color::{ColorGlyph, TextColor, BLACK_TEXT};

use crate::schema::{Document, FontDecl, FontStyle, FontVariation, OpticalSizing};
use crate::InkoxideError;

/// Metrics read once at registration, in font units unless noted.
#[derive(Debug, Clone)]
pub(crate) struct FontMetrics {
    pub units_per_em: f32,
    pub ascender: f32,
    /// Negative (below the baseline).
    pub descender: f32,
    pub line_gap: f32,
    pub cap_height: f32,
    pub italic_angle: f32,
    pub bbox: [f32; 4],
    pub weight: u16,
    pub is_italic: bool,
    pub is_fixed_pitch: bool,
    pub is_serif: bool,
    pub post_script_name: String,
    pub underline_position: f32,
    pub underline_thickness: f32,
    pub strikeout_position: f32,
    pub strikeout_thickness: f32,
    /// Height of lowercase letters (OS/2 `sxHeight`, else the top of `x`).
    pub x_height: f32,
    /// How far subscripts sit below the baseline (OS/2 `ySubscriptYOffset`).
    pub subscript_offset: f32,
    /// Em size of subscripts (OS/2 `ySubscriptYSize`).
    pub subscript_size: f32,
    /// How far superscripts sit above the baseline (OS/2 `ySuperscriptYOffset`).
    pub superscript_offset: f32,
    /// Em size of superscripts (OS/2 `ySuperscriptYSize`).
    pub superscript_size: f32,
    /// Colour glyphs the engine draws: `COLR` layers or PNG bitmaps
    /// (`CBDT` or `sbix`). See `color.rs`.
    pub color: bool,
}

/// The outlines of a font, and so how its programs are embedded. A font
/// with several kinds is read as the subsetter reads it: TrueType, then
/// CFF, then CFF2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Outlines {
    /// TrueType (`glyf`): the font itself, as `FontFile2`.
    TrueType,
    /// CFF: a CID-keyed CFF program, as `FontFile3` (`CIDFontType0C`).
    Cff,
    /// A variable font's, TrueType or CFF2: static TrueType instances, as
    /// `FontFile2`, never the variable font itself.
    Variable,
    /// None, only colour bitmaps (`CBDT` or `sbix`): the font is never
    /// embedded, and its glyphs without colour are not drawn.
    None,
}

/// Defaults of the script metrics, in ems, for fonts without them: close
/// to what browsers use.
const SUBSCRIPT_OFFSET: f32 = 0.2;
const SUPERSCRIPT_OFFSET: f32 = 0.34;
const SCRIPT_SIZE: f32 = 0.65;

impl FontMetrics {
    /// How far a superscript's baseline is raised, as a fraction of the
    /// superscript's own size: the OS/2 offset over the OS/2 size.
    pub fn superscript_shift(&self) -> f32 {
        script_shift(
            self.superscript_offset,
            self.superscript_size,
            SUPERSCRIPT_OFFSET,
        )
    }

    /// How far a subscript's baseline is lowered, as a fraction of the
    /// subscript's own size.
    pub fn subscript_shift(&self) -> f32 {
        script_shift(self.subscript_offset, self.subscript_size, SUBSCRIPT_OFFSET)
    }
}

/// `offset` over `size`, or the defaults' ratio where that is out of
/// (0, 1] (a malformed or unusual OS/2 table).
fn script_shift(offset: f32, size: f32, default_offset: f32) -> f32 {
    Some(offset / size)
        .filter(|r| *r > 0.0 && *r <= 1.0)
        .unwrap_or(default_offset / SCRIPT_SIZE)
}

/// The OpenType tag of `bytes`, such as a feature's (`tnum`): the type
/// the shaper takes, built here so that only this module names read-fonts.
pub(crate) fn opentype_tag(bytes: [u8; 4]) -> Tag {
    Tag::new(&bytes)
}

/// `bytes` as read-fonts models a font, sharing them; `None` for bytes it
/// reads no font from.
fn model_font(bytes: &Arc<[u8]>) -> Option<model::Font> {
    let shared: Arc<dyn AsRef<[u8]> + Send + Sync> = Arc::new(bytes.clone());
    model::Font::new(model::Blob::from(shared), 0)
}

/// A registered font face.
pub struct FontData {
    /// The sfnt font (TrueType or CFF OpenType), decoded from WOFF or WOFF2
    /// when it was registered in one of them.
    pub(crate) bytes: Arc<[u8]>,
    /// `bytes` as read-fonts models them, at the default location.
    font: model::Font,
    /// SHA-256 of `bytes`: what caches that outlive the font key it by,
    /// so they need not keep its bytes to tell it from another.
    pub(crate) digest: [u8; 32],
    /// The metrics of the font, or of a variable font's default instance.
    pub(crate) metrics: FontMetrics,
    /// A variable font's axes; empty for a static font.
    pub(crate) axes: Box<[Axis]>,
    pub(crate) outlines: Outlines,
    codes: Codes,
    /// Its subsets keep their instructions: without them its glyphs are
    /// not right.
    hinted: bool,
    /// Compressed whole font program and its length (see
    /// [`FontData::compressed_program`]), computed on first use and shared
    /// by every later render.
    compressed: OnceLock<(Arc<[u8]>, usize)>,
    /// The instances made so far (see [`FontData::instance`]).
    instances: Mutex<Vec<Arc<Instance>>>,
}

impl fmt::Debug for FontData {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FontData")
            .field("metrics", &self.metrics)
            .field("axes", &self.axes)
            .field("outlines", &self.outlines)
            .finish_non_exhaustive()
    }
}

/// A variation axis of a variable font, in user space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Axis {
    pub tag: [u8; 4],
    pub min: f32,
    pub default: f32,
    pub max: f32,
}

/// Most axes a variable font may have: a bound on what each instance costs
/// to locate, shape and embed. Real fonts have a dozen at most.
const MAX_AXES: usize = 63;

/// Most instances of one font kept: each keeps its metrics and, once
/// embedded whole, its program.
const MAX_KEPT_INSTANCES: usize = 64;

/// An axis tag and a user-space value on it.
pub(crate) type Coord = ([u8; 4], f32);

/// `font` at `coords`.
fn located(font: &model::Font, coords: &[Coord]) -> model::Font {
    font.instance_builder()
        .variations(coords.iter().map(|(tag, v)| (Tag::new(tag), *v)))
        .build()
}

/// A static instance of a variable font: its location, and what differs
/// there from the default.
pub(crate) struct Instance {
    /// Each axis value that is not the default, clamped to its axis, in
    /// tag order: equal locations are equal coordinates.
    pub coords: Box<[Coord]>,
    /// The font at `coords`.
    font: model::Font,
    pub metrics: FontMetrics,
    /// SHA-256 of the font's digest and the coordinates: what the program
    /// caches key it by.
    pub digest: [u8; 32],
    /// Compressed whole program of the instance and its length, on first
    /// use.
    compressed: OnceLock<(Arc<[u8]>, usize)>,
}

impl fmt::Debug for Instance {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Instance")
            .field("coords", &self.coords)
            .field("metrics", &self.metrics)
            .finish_non_exhaustive()
    }
}

impl FontData {
    /// Whether the font has colour glyphs the engine draws: `COLR` layers,
    /// SVG documents, or PNG bitmaps (`CBDT` or `sbix`).
    pub(crate) fn has_color(&self) -> bool {
        self.metrics.color
    }

    /// Whether the font has outlines. One without (colour bitmaps only) is
    /// never embedded, and its glyphs without colour are not drawn.
    pub(crate) fn has_outlines(&self) -> bool {
        self.outlines != Outlines::None
    }

    /// The first character of `text` the font has no glyph for, control
    /// characters aside.
    pub(crate) fn lacks(&self, text: &str) -> Option<char> {
        let charmap = self.font.charmap();
        text.chars()
            .find(|&c| !c.is_control() && charmap.map_unicode(c).is_none())
    }

    fn parse(id: &str, bytes: Arc<[u8]>) -> Result<Self, InkoxideError> {
        let err = |msg: &str| InkoxideError::Font(format!("font `{id}`: {msg}"));
        let invalid = |why: &str| err(&format!("not a valid TrueType/OpenType font ({why})"));
        if !crate::parts::Part::Woff.built() && woff::is_woff(&bytes) {
            return Err(crate::parts::Part::Woff.not_loaded());
        }
        let bytes = match woff::decode(&bytes).map_err(|m| err(&m))? {
            Some(sfnt) => sfnt.into(),
            None => bytes,
        };
        if bytes.starts_with(b"ttcf") {
            return Err(err(
                "font collections (.ttc) are not supported; register each font as its own \
                 .ttf or .otf file",
            ));
        }
        let (font, outlines, color) = {
            let tables = FontRef::new(&bytes).map_err(|e| invalid(&e.to_string()))?;
            let head = tables.head().map_err(|_| invalid("no valid head table"))?;
            if tables.hhea().is_err() || tables.maxp().is_err() {
                return Err(invalid("no valid hhea or maxp table"));
            }
            if !(16..=16384).contains(&head.units_per_em()) {
                return Err(invalid("its units per em are out of range"));
            }
            let font = model_font(&bytes).ok_or_else(|| invalid("unreadable"))?;
            let bitmaps = matches!(
                font.bitmap_strikes().source(),
                Some(
                    model::glyph::bitmap::BitmapSource::Cbdt
                        | model::glyph::bitmap::BitmapSource::Sbix
                )
            );
            let colr = !font.color_glyphs().is_empty() && !font.palettes().is_empty();
            let color = bitmaps || colr || tables.svg().is_ok();
            let outlines = outlines(&font, &tables, &bytes, bitmaps).map_err(err)?;
            if outlines == Outlines::None && !bitmaps {
                return Err(err(
                    "font has neither TrueType (glyf) nor embeddable CFF outlines, nor colour \
                     bitmaps (CBDT or sbix)",
                ));
            }
            if !font.charmap().has_unicode() {
                return Err(err("font has no Unicode cmap"));
            }
            (font, outlines, color)
        };
        let axes = font
            .axes()
            .iter()
            .map(|a| Axis {
                tag: a.tag().to_be_bytes(),
                min: a.min_value(),
                default: a.default_value(),
                max: a.max_value(),
            })
            .collect();
        let metrics = read_metrics(&font, id, color);
        let codes = Codes::new(glyph_count(&font), |c| {
            u16::try_from(font.charmap().map_unicode(c)?.to_u32()).ok()
        });
        let hinted = [name(&font, NameId::FAMILY_NAME).as_deref()]
            .into_iter()
            .flatten()
            .chain([&*metrics.post_script_name])
            .any(truetype::needs_instructions);
        Ok(Self {
            codes,
            hinted,
            digest: <sha2::Sha256 as sha2::Digest>::digest(&bytes).into(),
            bytes,
            font,
            metrics,
            axes,
            outlines,
            compressed: OnceLock::new(),
            instances: Mutex::new(Vec::new()),
        })
    }

    /// The instance at `variations` (user-space axis values; an axis the
    /// font lacks is left out, a value is clamped to its axis), made once
    /// and kept; `None` for the default location, a static font's only one.
    /// `unknown` is told each tag the font has no axis for.
    pub(crate) fn instance(
        &self,
        variations: &[FontVariation],
        mut unknown: impl FnMut(&str),
    ) -> Option<Arc<Instance>> {
        for v in variations {
            if !self.axes.iter().any(|a| a.tag == v.tag.as_bytes()) {
                unknown(&v.tag);
            }
        }
        let mut coords: Vec<Coord> = Vec::new();
        for axis in &self.axes {
            let Some(v) = variations
                .iter()
                .rev()
                .find(|v| v.tag.as_bytes() == axis.tag)
                .map(|v| v.value)
                .filter(|v| v.is_finite())
            else {
                continue;
            };
            let v = v.clamp(axis.min.min(axis.max), axis.max.max(axis.min));
            if v != axis.default && !coords.iter().any(|(t, _)| *t == axis.tag) {
                coords.push((axis.tag, v));
            }
        }
        if coords.is_empty() {
            return None;
        }
        coords.sort_by_key(|(t, _)| *t);
        let same = |i: &Instance| {
            i.coords.len() == coords.len()
                && i.coords
                    .iter()
                    .zip(&coords)
                    .all(|(a, b)| a.0 == b.0 && a.1.to_bits() == b.1.to_bits())
        };
        let mut kept = self
            .instances
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(i) = kept.iter().find(|i| same(i)) {
            return Some(i.clone());
        }
        let instance = Arc::new(self.make_instance(coords.into_boxed_slice()));
        if kept.len() >= MAX_KEPT_INSTANCES {
            kept.remove(0);
        }
        kept.push(instance.clone());
        Some(instance)
    }

    fn make_instance(&self, coords: Box<[Coord]>) -> Instance {
        let base = &self.metrics;
        let font = located(&self.font, &coords);
        let mut metrics = read_metrics(&font, "", base.color);
        let coord = |tag: &[u8; 4]| coords.iter().find(|(t, _)| t == tag).map(|(_, v)| *v);
        metrics.weight =
            coord(b"wght").map_or(base.weight, |w| w.round().clamp(1.0, 1000.0) as u16);
        metrics.italic_angle = coord(b"slnt").unwrap_or(base.italic_angle);
        metrics.is_italic = base.is_italic || leans(coord(b"ital"), coord(b"slnt"));
        metrics.post_script_name =
            instance_name(&name_prefix(&font, &base.post_script_name), &coords);
        let mut h = <sha2::Sha256 as sha2::Digest>::new();
        sha2::Digest::update(&mut h, self.digest);
        for (tag, v) in &coords {
            sha2::Digest::update(&mut h, tag);
            sha2::Digest::update(&mut h, v.to_bits().to_be_bytes());
        }
        Instance {
            coords,
            font,
            metrics,
            digest: sha2::Digest::finalize(h).into(),
            compressed: OnceLock::new(),
        }
    }

    /// The whole font program of `instance` (`None`: the default one),
    /// and its length before `compress`: the font itself (`FontFile2`),
    /// its CID-keyed CFF (`FontFile3`), or a variable font's instance over
    /// every glyph. Passed through `compress` on first use; later calls,
    /// in this render or another, return that first result.
    pub(crate) fn compressed_program(
        &self,
        instance: Option<&Instance>,
        compress: impl FnOnce(&[u8]) -> Result<Vec<u8>, InkoxideError>,
    ) -> Result<(Arc<[u8]>, usize), InkoxideError> {
        let cell = instance.map_or(&self.compressed, |i| &i.compressed);
        if let Some(c) = cell.get() {
            return Ok(c.clone());
        }
        let program: std::borrow::Cow<'_, [u8]> = if self.outlines == Outlines::Variable {
            let all: Vec<u16> = (0..self.glyph_count()).collect();
            let remapper = subsetter::GlyphRemapper::new_from_glyphs_sorted(&all);
            self.instance_program(instance, &remapper)
                .map_err(|e| {
                    InkoxideError::Font(format!(
                        "font `{}`: its instance cannot be made ({e})",
                        self.metrics.post_script_name
                    ))
                })?
                .into()
        } else if self.outlines == Outlines::Cff {
            cff::full_program(&self.bytes, |g| self.codes.code(g))
                .ok_or_else(|| InkoxideError::Internal("CFF conversion failed".into()))?
                .into()
        } else {
            (&self.bytes[..]).into()
        };
        let data = (compress(&program)?.into(), program.len());
        Ok(cell.get_or_init(|| data).clone())
    }

    /// Whether what is embedded is an instance of the font.
    pub(crate) fn is_variable(&self) -> bool {
        self.outlines == Outlines::Variable
    }

    /// Number of glyphs in the font.
    fn glyph_count(&self) -> u16 {
        glyph_count(&self.font)
    }
}

impl FontData {
    /// The glyphs `remapper` keeps of variable font instance `instance`
    /// (`None`: the default one), as a static TrueType program.
    #[cfg(feature = "variable-fonts")]
    fn instance_program(
        &self,
        instance: Option<&Instance>,
        remapper: &subsetter::GlyphRemapper,
    ) -> Result<Vec<u8>, subsetter::Error> {
        let coords: Vec<(subsetter::Tag, f32)> = instance
            .map_or(&[][..], |i| &i.coords)
            .iter()
            .map(|(tag, v)| (subsetter::Tag::new(tag), *v))
            .collect();
        subsetter::subset_with_variations(&self.bytes, 0, &coords, remapper)
    }

    /// A render with a variable font fails before this, in
    /// [`crate::parts::lacking`].
    #[cfg(not(feature = "variable-fonts"))]
    #[allow(clippy::unused_self)]
    fn instance_program(
        &self,
        _: Option<&Instance>,
        _: &subsetter::GlyphRemapper,
    ) -> Result<Vec<u8>, subsetter::Error> {
        Err(subsetter::Error::Unimplemented)
    }
}

/// The string of name `id` of `font`, in English where it has one.
fn name(font: &model::Font, id: NameId) -> Option<String> {
    Some(font.names().get(id)?.english_or_first()?.name().to_string())
}

/// The start of the PostScript names of `font`'s instances: its
/// variations PostScript name prefix (name ID 25), or else `name`.
fn name_prefix(font: &model::Font, base: &str) -> String {
    name(font, NameId::VARIATIONS_POSTSCRIPT_NAME_PREFIX)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| base.to_string())
}

/// Number of glyphs in `font`: its glyph ids are `0..glyph_count`.
fn glyph_count(font: &model::Font) -> u16 {
    u16::try_from(font.num_glyphs()).unwrap_or(u16::MAX)
}

/// The box of glyph `gid`'s outline in `font`, `[x_min, y_min, x_max,
/// y_max]` in font units with y up: the box of its points, curves'
/// control points included, whatever the `glyf` header says. `None` for a
/// glyph with no outline (a space).
fn outline_box(font: &model::Font, gid: u16) -> Option<[f32; 4]> {
    let e = font
        .outline_glyphs()
        .get(GlyphId::from(gid))?
        .extents()
        .ok()?;
    (e.width > 0.0 || e.height > 0.0).then_some([
        e.x_bearing,
        e.y_bearing - e.height,
        e.x_bearing + e.width,
        e.y_bearing,
    ])
}

/// The metrics of `font` at its location (read-fonts applies `MVAR`);
/// `fallback_name` is the PostScript name of a font without one.
fn read_metrics(font: &model::Font, fallback_name: &str, color: bool) -> FontMetrics {
    let m = font.metrics();
    let style = font.style_metrics();
    let os2 = font.tables().os2().ok();
    let upem = f32::from(m.units_per_em);
    let line = m.h_line().unwrap_or_default();
    let ascender = line.ascender.to_f32();
    let italic_angle = style
        .italic_angle
        .map_or(0.0, read_fonts::types::Fixed::to_f32);
    let post_script_name =
        name(font, NameId::POSTSCRIPT_NAME).unwrap_or_else(|| fallback_name.to_string());
    let x_height = m
        .x_height
        .map(read_fonts::types::F48Dot16::to_f32)
        .filter(|&h| h > 0.0)
        .or_else(|| {
            let x = font.charmap().map_unicode('x')?;
            outline_box(font, u16::try_from(x.to_u32()).ok()?).map(|b| b[3])
        })
        .filter(|&h| h > 0.0)
        .unwrap_or(upem * 0.5);
    let script = |m: Option<model::metrics::ScriptMetrics>, offset: f32| {
        m.filter(|m| m.y_size.to_f32() > 0.0)
            .map_or((upem * offset, upem * SCRIPT_SIZE), |m| {
                (m.y_offset.to_f32(), m.y_size.to_f32())
            })
    };
    let (subscript_offset, subscript_size) = script(style.subscript, SUBSCRIPT_OFFSET);
    let (superscript_offset, superscript_size) = script(style.superscript, SUPERSCRIPT_OFFSET);
    let (underline, strikeout) = (style.underline, style.strike_through);
    FontMetrics {
        units_per_em: upem,
        ascender,
        descender: line.descender.to_f32(),
        line_gap: line.line_gap.to_f32(),
        cap_height: m
            .cap_height
            .map_or(ascender * 0.7, read_fonts::types::F48Dot16::to_f32),
        italic_angle,
        bbox: [
            m.bounds.x_min.to_f32(),
            m.bounds.y_min.to_f32(),
            m.bounds.x_max.to_f32(),
            m.bounds.y_max.to_f32(),
        ],
        weight: os2
            .as_ref()
            .map_or(400, read_fonts::tables::os2::Os2::us_weight_class),
        is_italic: os2.as_ref().is_some_and(|t| {
            t.fs_selection()
                .contains(read_fonts::tables::os2::SelectionFlags::ITALIC)
        }) || italic_angle != 0.0,
        is_fixed_pitch: style.is_fixed_pitch.unwrap_or(false),
        is_serif: os2
            .as_ref()
            .is_some_and(|t| (1..=7).contains(&(t.s_family_class() as u16 >> 8))),
        post_script_name: sanitize_name(&post_script_name),
        underline_position: underline.map_or(-upem * 0.1, |d| d.position.to_f32()),
        underline_thickness: underline.map_or(upem * 0.05, |d| d.thickness.to_f32()),
        strikeout_position: strikeout.map_or(upem * 0.3, |d| d.position.to_f32()),
        strikeout_thickness: strikeout.map_or(upem * 0.05, |d| d.thickness.to_f32()),
        x_height,
        subscript_offset,
        subscript_size,
        superscript_offset,
        superscript_size,
        color,
    }
}

/// The outlines of `font` (`tables`, `bytes`), or why they cannot be
/// used. A variable font's are read twice, by read-fonts for layout and
/// by the subsetter's own copy of the fontations crates for the outlines
/// embedded, which must agree on it. CFF outlines that cannot be embedded
/// are none: a font with colour `bitmaps` draws those, and
/// `FontData::parse` refuses one without.
fn outlines(
    font: &model::Font,
    tables: &FontRef<'_>,
    bytes: &[u8],
    bitmaps: bool,
) -> Result<Outlines, &'static str> {
    let raw = |tag: &[u8; 4]| tables.table_data(Tag::new(tag));
    let has = |tag: &[u8; 4]| raw(tag).is_some();
    let axes = font.axes();
    if axes.is_empty() && !has(b"CFF2") {
        if has(b"glyf") {
            return Ok(Outlines::TrueType);
        }
        if !has(b"CFF ") {
            return Ok(Outlines::None);
        }
        if cff::full_program(bytes, |g| g).is_some() {
            return Ok(Outlines::Cff);
        }
        if !bitmaps && cff::reals_fit(bytes) == Some(false) {
            return Err("the CFF table is malformed (a number in a DICT is out of range)");
        }
        return Ok(Outlines::None);
    }
    if !has(b"glyf") && (has(b"CFF ") || !has(b"CFF2")) {
        return Err("variable fonts need TrueType (glyf) or CFF2 outlines");
    }
    if has(b"glyf") && !has(b"gvar") {
        return Err("a variable font with TrueType outlines needs a gvar table");
    }
    let gvar_reads = tables.gvar().is_ok_and(|gvar| {
        (0..gvar.glyph_count()).all(|g| gvar.data_for_gid(GlyphId::from(g)).is_ok())
    });
    if has(b"gvar") && !gvar_reads {
        return Err("the gvar table is malformed");
    }
    if axes.len() as usize > MAX_AXES {
        return Err("variable fonts with more than 63 axes are not supported");
    }
    if raw(b"avar").is_some_and(|t| t.as_bytes().get(..2) != Some(&[0, 1])) {
        return Err("only version 1.0 of the avar table is supported (this font has another)");
    }
    if !instances_read(&axes, bytes) {
        return Err("the outlines of the variable font cannot be read");
    }
    Ok(Outlines::Variable)
}

/// Whether the instancer reads the variable font `bytes`, at the far end
/// of each of its `axes`.
#[cfg(feature = "variable-fonts")]
fn instances_read(axes: &model::variation::Axes<'_>, bytes: &[u8]) -> bool {
    let coords: Vec<(subsetter::Tag, f32)> = axes
        .iter()
        .filter_map(|a| {
            let (min, default, max) = (a.min_value(), a.default_value(), a.max_value());
            let v = if max == default { min } else { max };
            (v != default).then(|| (subsetter::Tag::new(&a.tag().to_be_bytes()), v))
        })
        .collect();
    let remapper = subsetter::GlyphRemapper::new_from_glyphs_sorted(&[0]);
    subsetter::subset_with_variations(bytes, 0, &coords, &remapper).is_ok()
}

/// Told at the render, which such a font fails in this build
/// ([`crate::parts::lacking`]).
#[cfg(not(feature = "variable-fonts"))]
fn instances_read(_: &model::variation::Axes<'_>, _: &[u8]) -> bool {
    true
}

/// Whether an instance at `ital` and `slnt` is italic: from `ital` 0.5,
/// or at any slant, either way, as italics lean.
fn leans(ital: Option<f32>, slnt: Option<f32>) -> bool {
    ital.is_some_and(|v| v >= 0.5) || slnt.is_some_and(|v| v != 0.0)
}

/// The PostScript name of an instance: `base`, the font's prefix (see
/// [`name_prefix`]), and each coordinate with its axis (`Inter_650wght`,
/// after Adobe Technical Note #5902), cut to 63 characters with a hash in
/// place of the rest.
fn instance_name(base: &str, coords: &[Coord]) -> String {
    let mut name = base.to_string();
    for (tag, v) in coords {
        let v = (f64::from(*v) * 1000.0).round() / 1000.0;
        name.push('_');
        name.push_str(&v.to_string());
        name.extend(tag.iter().map(|&b| char::from(b)));
    }
    let name = sanitize_name(&name);
    if name.len() <= 63 {
        return name;
    }
    let hash = xxhash_rust::xxh3::xxh3_64(name.as_bytes());
    format!("{}-{hash:016X}", &name[..46])
}

/// A font program cut down to some glyphs, uncompressed. Its CIDs are
/// those of [`Codes::code`].
pub(crate) struct Subset {
    /// The `FontFile2` program, or the CID-keyed CFF for `FontFile3`.
    pub program: Vec<u8>,
    /// TrueType: the `CIDToGIDMap`, the new glyph id of each CID up to the
    /// largest used (two bytes each, big-endian). `None` for CFF,
    /// whose charset maps the CIDs.
    pub cid_to_gid: Option<Vec<u8>>,
}

impl FontData {
    /// The program of `instance` (`None`: the default one) with only
    /// `glyphs` (sorted); `None` when the subsetter rejects the font. A
    /// variable font's is a static TrueType instance.
    pub(crate) fn subset(&self, instance: Option<&Instance>, glyphs: &[u16]) -> Option<Subset> {
        let mut order = glyphs.to_vec();
        order.sort_by_key(|&g| self.codes.code(g));
        if self.outlines == Outlines::Cff {
            return Some(Subset {
                program: cff::subset_program(&self.bytes, &order, |g| self.codes.code(g))?,
                cid_to_gid: None,
            });
        }
        let remapper = subsetter::GlyphRemapper::new_from_glyphs(&order);
        let program = if self.outlines == Outlines::Variable {
            self.instance_program(instance, &remapper)
        } else {
            subsetter::subset(&self.bytes, 0, &remapper)
        }
        .ok()?;
        let program = truetype::compact(&program, self.hinted).unwrap_or(program);
        let map = self.cid_to_gid(glyphs.iter().map(|&g| (g, remapper.get(g).unwrap_or(0))));
        Some(Subset {
            program,
            cid_to_gid: Some(map),
        })
    }

    /// A `CIDToGIDMap` for `glyphs`: each and its glyph id in the embedded
    /// program.
    fn cid_to_gid(&self, glyphs: impl Iterator<Item = (u16, u16)>) -> Vec<u8> {
        let mut map = Vec::new();
        for (glyph, new) in glyphs {
            let at = 2 * usize::from(self.codes.code(glyph));
            if map.len() < at + 2 {
                map.resize(at + 2, 0);
            }
            map[at..at + 2].copy_from_slice(&new.to_be_bytes());
        }
        map
    }

    /// The `CIDToGIDMap` of the whole font (see
    /// [`FontData::compressed_program`]); `None` when it needs none.
    pub(crate) fn whole_cid_to_gid(&self) -> Option<Vec<u8>> {
        (self.outlines != Outlines::Cff && self.codes.compact())
            .then(|| self.cid_to_gid((0..self.glyph_count()).map(|g| (g, g))))
    }
}

/// PDF names may not contain whitespace or delimiters.
fn sanitize_name(name: &str) -> String {
    let s: String = name
        .chars()
        .filter(|c| c.is_ascii_graphic() && !"()<>[]{}/%#".contains(*c))
        .collect();
    if s.is_empty() {
        "Font".into()
    } else {
        s
    }
}

/// Fonts available to a render, keyed by the id documents reference.
///
/// Cheap to clone: faces are shared behind `Arc`.
#[derive(Debug, Clone, Default)]
pub struct FontStore {
    fonts: BTreeMap<String, Arc<FontData>>,
}

impl FontStore {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers (or replaces) font `id` from TrueType or CFF OpenType bytes,
    /// plain or in a WOFF or WOFF2 file.
    ///
    /// # Errors
    ///
    /// Fails for bytes that are not a font, for WOFF and WOFF2 files that
    /// cannot be decoded, and for fonts that cannot be used:
    ///
    /// - font collections (`.ttc`): register each font on its own;
    /// - variable fonts whose outlines are neither TrueType (`glyf`) nor
    ///   CFF2, that have more than 63 axes or an `avar` table other than
    ///   version 1.0, or whose outlines the instancer cannot read (others
    ///   are accepted: a declaration's `variations` picks the instance);
    /// - fonts with neither TrueType (`glyf`) nor CFF outlines that can be
    ///   embedded, nor colour bitmaps (`CBDT` or `sbix`): a font with
    ///   colour bitmaps and no outlines that can be embedded is accepted,
    ///   never embedded, and draws only its colour glyphs;
    /// - fonts without a Unicode `cmap` (text is mapped to glyphs through
    ///   it). As in browsers, a symbol or Mac Roman `cmap` stands in for
    ///   one.
    pub fn register(
        &mut self,
        id: impl Into<String>,
        bytes: impl Into<Arc<[u8]>>,
    ) -> Result<(), InkoxideError> {
        let id = id.into();
        let data = FontData::parse(&id, bytes.into())?;
        self.fonts.insert(id, Arc::new(data));
        Ok(())
    }

    /// Removes font `id`; returns whether it was registered.
    pub fn unregister(&mut self, id: &str) -> bool {
        self.fonts.remove(id).is_some()
    }

    /// Whether font `id` is registered.
    #[must_use]
    pub fn contains(&self, id: &str) -> bool {
        self.fonts.contains_key(id)
    }

    /// Number of registered fonts.
    #[must_use]
    pub fn len(&self) -> usize {
        self.fonts.len()
    }

    /// Whether no font is registered.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.fonts.is_empty()
    }

    pub(crate) fn get(&self, id: &str) -> Option<&Arc<FontData>> {
        self.fonts.get(id)
    }
}

/// Index of a font within a render's [`FontSet`] (document declaration
/// order); also its PDF resource number.
pub(crate) type FontKey = u16;

/// The deferred fonts ([`crate::RenderOptions::deferred_fonts`]) a render
/// drew with, or tried.
type Needed = Arc<crate::error::Missing>;

/// A registered font as one render reads it: its `cmap` and advances.
pub(crate) struct LoadedFont<'a> {
    /// The id the document declares it under.
    pub id: &'a str,
    /// The id of the registered font it draws with.
    source: &'a str,
    pub data: &'a FontData,
    /// A variable font's instance, when not the default one.
    pub instance: Option<Arc<Instance>>,
    /// The font at the instance's location.
    font: model::Font,
    /// Its tables, for what the model does not read (`GSUB` lookups, the
    /// raw `COLR` and `SVG ` tables).
    tables: FontRef<'a>,
    /// For a deferred font that is not registered: another font's data
    /// stands in, it has no glyph, and asking for one notes it here.
    deferred: Option<Needed>,
}

impl LoadedFont<'_> {
    /// Its metrics: the instance's, or the font's.
    pub fn metrics(&self) -> &FontMetrics {
        self.instance
            .as_ref()
            .map_or(&self.data.metrics, |i| &i.metrics)
    }

    /// What tells its programs from those of other fonts and instances.
    pub fn digest(&self) -> [u8; 32] {
        self.instance
            .as_ref()
            .map_or(self.data.digest, |i| i.digest)
    }

    /// See [`FontData::subset`].
    pub fn subset(&self, glyphs: &[u16]) -> Option<Subset> {
        self.data.subset(self.instance.as_deref(), glyphs)
    }

    /// See [`FontData::compressed_program`].
    pub fn compressed_program(
        &self,
        compress: impl FnOnce(&[u8]) -> Result<Vec<u8>, InkoxideError>,
    ) -> Result<(Arc<[u8]>, usize), InkoxideError> {
        self.data
            .compressed_program(self.instance.as_deref(), compress)
    }

    /// Whether it stands in for a deferred font that is not registered.
    pub fn is_deferred(&self) -> bool {
        self.deferred.is_some()
    }

    /// Notes that the render needs the deferred font this stands in for.
    fn note_needed(&self) {
        if let Some(needed) = &self.deferred {
            needed.note(self.source);
        }
    }

    /// The character codes of its glyphs.
    pub fn codes(&self) -> &Codes {
        &self.data.codes
    }

    /// See [`FontData::has_color`].
    pub fn has_color(&self) -> bool {
        self.data.has_color()
    }

    /// See [`FontData::has_outlines`].
    pub fn has_outlines(&self) -> bool {
        self.data.has_outlines()
    }

    /// Scale from font units to points at `size`.
    pub fn scale(&self, size: f32) -> f32 {
        size / self.metrics().units_per_em
    }

    pub fn glyph(&self, c: char) -> Option<u16> {
        if self.is_deferred() {
            self.note_needed();
            return None;
        }
        let g = self.font.charmap().map_unicode(c)?;
        u16::try_from(g.to_u32()).ok()
    }

    /// Whether `c` has a vertical form in this font, which its `vert`
    /// feature substitutes (see `fonts/layout.rs`).
    pub fn has_vertical_form(&self, c: char) -> bool {
        self.glyph(c)
            .is_some_and(|g| layout::vertical_form(&self.tables, GlyphId::from(g)))
    }

    /// Number of glyphs in the font: its glyph ids are `0..glyph_count()`.
    pub fn glyph_count(&self) -> u16 {
        glyph_count(&self.font)
    }

    /// Horizontal advance of glyph `gid` in font units, rounded to a whole
    /// unit as the shaper and the instancer round a varied one.
    pub fn advance(&self, gid: u16) -> f32 {
        self.font
            .glyph_metrics()
            .h_advance(GlyphId::from(gid))
            .round()
    }

    /// The box of glyph `gid`'s outline, `[x_min, y_min, x_max, y_max]` in
    /// font units with y up; `None` for a glyph with no outline (a space).
    pub fn glyph_bbox(&self, gid: u16) -> Option<[f32; 4]> {
        outline_box(&self.font, gid)
    }

    /// The font, at its instance's location, for the shaper: harfrust reads
    /// fonts through read-fonts' model.
    pub fn shaping_font(&self) -> &model::Font {
        &self.font
    }

    /// The vertical metrics most of the font's glyphs are shaped upright
    /// with, in font units: how far below its point in a column a glyph's
    /// baseline is, and how far down the next point is. Each glyph's are
    /// read as the shaper reads them: from `VORG` and `vmtx`, or else from
    /// its box and the line height; the box of its outline, though, where
    /// the shaper would measure a colour glyph's colour (painting each
    /// glyph of a hostile font could take billions of steps, and this is
    /// only the common case).
    pub fn vertical_metrics(&self) -> (f32, f32) {
        let glyphs = self
            .font
            .glyph_metrics()
            .with_extents_source_order(GlyphSourceOrder::BASE_OUTLINES);
        let mut origins: BTreeMap<i32, usize> = BTreeMap::new();
        let mut advances: BTreeMap<i32, usize> = BTreeMap::new();
        for g in 0..self.font.num_glyphs() {
            let id = GlyphId::new(g);
            *advances
                .entry(glyphs.v_advance(id).round() as i32)
                .or_default() += 1;
            *origins
                .entry(glyphs.v_origin_y(id).round() as i32)
                .or_default() += 1;
        }
        let m = self.metrics();
        let most = |counts: BTreeMap<i32, usize>, or: f32| {
            counts
                .into_iter()
                .max_by_key(|&(v, n)| (n, std::cmp::Reverse(v)))
                .map_or(or, |(v, _)| v as f32)
        };
        (
            most(origins, m.ascender),
            most(advances, m.ascender - m.descender),
        )
    }
}

/// A declared face as CSS matching sees it: its family, the weights and
/// widths (percentages) it draws, lowest first (one value twice for a
/// static face), and its style.
#[derive(Debug, Clone, Copy)]
struct Face<'f> {
    family: &'f str,
    weights: [f32; 2],
    stretches: [f32; 2],
    style: FontStyle,
}

/// CSS font matching (CSS Fonts 4 §5.2) over `faces`, in order: the first
/// family of `families` that has a face (else the first face's family),
/// then the faces nearest width `stretch`, then those of `style` (else
/// every face left), then the nearest weight. Family names match ignoring
/// ASCII case, as in CSS. The same algorithm as `FontRegistry` in
/// `@inkoxide/react`; `fixtures/fonts/matching.json` holds the cases both
/// are tested with. Returns the index of the face.
fn match_face(
    faces: &[Face<'_>],
    families: &[&str],
    weight: f32,
    style: FontStyle,
    stretch: f32,
) -> Option<usize> {
    let first = faces.first()?;
    let family = families
        .iter()
        .find(|f| faces.iter().any(|x| x.family.eq_ignore_ascii_case(f)))
        .map_or(first.family, |f| *f);
    let in_family: Vec<usize> = (0..faces.len())
        .filter(|&i| faces[i].family.eq_ignore_ascii_case(family))
        .collect();
    let widest = nearest_stretch(&in_family, |i| faces[i].stretches, stretch);
    let same_style: Vec<usize> = widest
        .iter()
        .copied()
        .filter(|&i| faces[i].style == style)
        .collect();
    let pool = if same_style.is_empty() {
        widest
    } else {
        same_style
    };
    nearest_weight(&pool, |i| faces[i].weights, weight)
}

/// Where a face of values `range` stands for `want`: `want` within it,
/// else the end nearer.
fn stands(range: [f32; 2], want: f32) -> f32 {
    want.clamp(range[0], range[1].max(range[0]))
}

/// CSS Fonts 4 §5.2 width matching: the faces of `pool` whose widths hold
/// `want`, else those nearest it, for 100% or less the narrower first,
/// above it the wider first.
fn nearest_stretch(pool: &[usize], range_of: impl Fn(usize) -> [f32; 2], want: f32) -> Vec<usize> {
    let at = |i: usize| stands(range_of(i), want);
    let narrower = pool
        .iter()
        .map(|&i| at(i))
        .filter(|&a| a < want)
        .reduce(f32::max);
    let wider = pool
        .iter()
        .map(|&i| at(i))
        .filter(|&a| a > want)
        .reduce(f32::min);
    let best = if pool.iter().any(|&i| at(i) == want) {
        Some(want)
    } else if want <= 100.0 {
        narrower.or(wider)
    } else {
        wider.or(narrower)
    };
    pool.iter()
        .copied()
        .filter(|&i| Some(at(i)) == best)
        .collect()
}

/// CSS Fonts 4 §5.2 weight matching: the face of `pool` whose weights hold
/// `w`, else, nearest first, each face standing at the end of its weights
/// nearer `w`: for 400 to 500 the heavier ones up to 500, then the lighter
/// ones, then the heavier ones; below 400 the lighter, then the heavier;
/// above 500 the heavier, then the lighter. Of faces that stand alike, the
/// first in `pool` wins when exact or heavier, and the last when lighter,
/// as in `FontRegistry`.
fn nearest_weight(pool: &[usize], range_of: impl Fn(usize) -> [f32; 2], w: f32) -> Option<usize> {
    let at = |i: usize| stands(range_of(i), w);
    if let Some(&exact) = pool.iter().find(|&&i| at(i) == w) {
        return Some(exact);
    }
    let mut asc = pool.to_vec();
    asc.sort_by(|&a, &b| at(a).total_cmp(&at(b)));
    let mut above = asc.iter().copied().filter(|&i| at(i) > w);
    let mut below = asc.iter().copied().rev().filter(|&i| at(i) < w);
    if (400.0..=500.0).contains(&w) {
        let up_to_500 = asc.iter().copied().find(|&i| at(i) > w && at(i) <= 500.0);
        up_to_500.or_else(|| below.next()).or_else(|| above.next())
    } else if w < 400.0 {
        below.next().or_else(|| above.next())
    } else {
        above.next().or_else(|| below.next())
    }
}

/// What text asks of a font beyond its declaration: its size, which a
/// font with an `opsz` axis draws at, and in SVG text the weight and width
/// (a percentage) it was matched by, which a declaration's `weightRange`
/// and `stretchRange` draw at.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Ask {
    pub size: f32,
    pub weight: Option<f32>,
    pub stretch: Option<f32>,
}

impl Ask {
    /// Text of `size`, matched by nothing else.
    pub fn sized(size: f32) -> Self {
        Self {
            size,
            weight: None,
            stretch: None,
        }
    }
}

/// Most instances one declaration draws besides its own (its sizes, its
/// weights and widths): each is a font program of its own in the PDF.
/// Text that asks for more draws with the declaration's instance.
const MAX_VARIANTS: usize = 64;

/// Most instances the declarations of a document draw besides their own,
/// in all: the shaper loads a face for each, and text asks one of every
/// variable declaration at every size, drawn with or not.
const MAX_ALL_VARIANTS: usize = 1024;

/// Axis values, by tag, as the bits of their values: what tells variants
/// apart.
type AxisKey = Vec<([u8; 4], u32)>;

/// The fonts of one document, parsed once per render: the declarations',
/// by key, then the instances text asks for besides theirs (see
/// [`FontSet::add_variants`]).
pub(crate) struct FontSet<'a> {
    pub fonts: Vec<LoadedFont<'a>>,
    by_id: BTreeMap<&'a str, FontKey>,
    fallbacks: Vec<FontKey>,
    /// By key, the fallbacks of a declaration's own, which come first.
    own_fallbacks: Vec<Vec<FontKey>>,
    /// The declarations, by key: family, weight and style for `select`.
    decls: &'a [FontDecl],
    /// The variants: a declaration's key and the axis values asked of it.
    variants: BTreeMap<(FontKey, AxisKey), FontKey>,
    /// By key, whether a declaration's font is deferred, registered or not.
    late: Vec<bool>,
    needed: Needed,
}

impl<'a> FontSet<'a> {
    /// Assumes the document passed validation (every font is registered).
    #[cfg(test)]
    pub fn load(doc: &'a Document, store: &'a FontStore) -> Result<Self, InkoxideError> {
        Self::load_with(doc, store, &[])
    }

    /// The fonts of `doc`, where those of `deferred` that are not
    /// registered stand in ([`LoadedFont::is_deferred`]) with another font's
    /// data, so that keys, and the PDF resource names they give, stay those
    /// of the declarations. Assumes the document passed validation (every
    /// other font is registered).
    pub fn load_with(
        doc: &'a Document,
        store: &'a FontStore,
        deferred: &[String],
    ) -> Result<Self, InkoxideError> {
        let needed = Needed::default();
        let missing = |id: &str| store.get(id).is_none() && deferred.iter().any(|d| d == id);
        let stand_in = doc.fonts.iter().find_map(|d| store.get(d.source()));
        let mut fonts = Vec::with_capacity(doc.fonts.len());
        let mut by_id = BTreeMap::new();
        let mut late = Vec::with_capacity(doc.fonts.len());
        for decl in &doc.fonts {
            let source = decl.source();
            let is_deferred = missing(source);
            late.push(deferred.iter().any(|d| d == source));
            let data = if is_deferred {
                stand_in.ok_or_else(|| {
                    let mut fonts: Vec<String> = Vec::new();
                    for d in &doc.fonts {
                        if missing(d.source()) && !fonts.iter().any(|f| f == d.source()) {
                            fonts.push(d.source().to_string());
                        }
                    }
                    InkoxideError::NotLoaded(crate::NotLoaded {
                        fonts,
                        ..crate::NotLoaded::default()
                    })
                })?
            } else {
                store.get(source).ok_or_else(|| {
                    InkoxideError::Internal(format!("font `{source}` vanished after validation"))
                })?
            };
            let tables = FontRef::new(&data.bytes)
                .map_err(|_| InkoxideError::Font(format!("font `{}` cannot be loaded", decl.id)))?;
            let instance = match &decl.variations {
                Some(v) if !is_deferred => data.instance(v, |tag| {
                    tracing::warn!(
                        "font `{}`: `{source}` has no `{tag}` axis; the value is ignored",
                        decl.id
                    );
                }),
                _ => None,
            };
            let font = instance.as_ref().map_or(&data.font, |i| &i.font).clone();
            by_id.insert(decl.id.as_str(), fonts.len() as FontKey);
            fonts.push(LoadedFont {
                id: &decl.id,
                source,
                data,
                instance,
                font,
                tables,
                deferred: is_deferred.then(|| needed.clone()),
            });
        }
        let keys = |ids: &[String]| {
            let mut keys: Vec<FontKey> = Vec::new();
            for id in ids {
                if let Some(&key) = by_id.get(id.as_str()) {
                    if !keys.contains(&key) {
                        keys.push(key);
                    }
                }
            }
            keys
        };
        let fallbacks = keys(&doc.fallback_fonts);
        let own = |d: &FontDecl| keys(&d.fallback_fonts);
        let own_fallbacks = doc.fonts.iter().map(own).collect();
        Ok(Self {
            fonts,
            by_id,
            fallbacks,
            own_fallbacks,
            decls: &doc.fonts,
            variants: BTreeMap::new(),
            late,
            needed,
        })
    }

    /// The axis values `ask` sets on declared font `key` over its
    /// declaration's, each clamped to its axis, by tag: `opsz` from the
    /// size, unless the declaration sets it or `opticalSizing: none`;
    /// `wght` and `wdth` from the weight and width, within the
    /// declaration's `weightRange` and `stretchRange`.
    fn asked(&self, key: FontKey, ask: Ask) -> Vec<Coord> {
        let (Some(decl), Some(font)) = (self.decls.get(key as usize), self.fonts.get(key as usize))
        else {
            return Vec::new();
        };
        if font.is_deferred() || font.data.axes.is_empty() {
            return Vec::new();
        }
        let set = |tag: &str| {
            decl.variations
                .as_deref()
                .is_some_and(|v| v.iter().any(|v| v.tag == tag))
        };
        let mut out = Vec::new();
        let mut put = |tag: &[u8; 4], v: f32| {
            if let Some(a) = font.data.axes.iter().find(|a| a.tag == *tag) {
                if v.is_finite() {
                    out.push((*tag, v.clamp(a.min.min(a.max), a.max.max(a.min))));
                }
            }
        };
        if decl.optical_sizing != Some(OpticalSizing::None) && !set("opsz") && ask.size > 0.0 {
            put(b"opsz", ask.size);
        }
        if let (Some(range), Some(w)) = (decl.weight_range, ask.weight) {
            put(b"wght", stands(range, w));
        }
        if let (Some(range), Some(s)) = (decl.stretch_range, ask.stretch) {
            put(b"wdth", stands(range, s));
        }
        out.sort_by_key(|(t, _)| *t);
        out
    }

    /// The font text that asks `ask` of font `key` draws with: the variant
    /// made for it ([`Self::add_variants`]), else `key`.
    pub fn variant(&self, key: FontKey, ask: Ask) -> FontKey {
        let asked = self.asked(key, ask);
        if asked.is_empty() {
            return key;
        }
        let bits = asked.iter().map(|(t, v)| (*t, v.to_bits())).collect();
        self.variants.get(&(key, bits)).copied().unwrap_or(key)
    }

    /// Makes the instances `asks` ask of the declared fonts besides
    /// theirs, in order of key and axis values (so that their keys do not
    /// depend on the order of `asks`), those of deferred fonts last (so
    /// that whether one is registered moves no other key), at most
    /// [`MAX_VARIANTS`] per declaration and [`MAX_ALL_VARIANTS`] in all.
    /// Before shaping: the shaper loads a face per key.
    pub fn add_variants(&mut self, asks: impl IntoIterator<Item = (FontKey, Ask)>) {
        let mut wanted: std::collections::BTreeSet<(bool, FontKey, AxisKey)> =
            std::collections::BTreeSet::new();
        for (key, ask) in asks {
            let asked = self.asked(key, ask);
            if !asked.is_empty() {
                let bits = asked.iter().map(|(t, v)| (*t, v.to_bits())).collect();
                wanted.insert((self.late[key as usize], key, bits));
            }
        }
        let mut made: BTreeMap<FontKey, usize> = BTreeMap::new();
        for (_, key, bits) in wanted {
            if self.variants.len() >= MAX_ALL_VARIANTS {
                break;
            }
            let n = made.entry(key).or_default();
            if *n >= MAX_VARIANTS {
                continue;
            }
            let base = &self.fonts[key as usize];
            let decl = &self.decls[key as usize];
            let mut variations: Vec<FontVariation> =
                decl.variations.as_deref().unwrap_or(&[]).to_vec();
            variations.extend(bits.iter().map(|(t, v)| FontVariation {
                tag: String::from_utf8_lossy(t).into_owned(),
                value: f32::from_bits(*v),
            }));
            let instance = base.data.instance(&variations, |_| {});
            if instance.as_ref().map(|i| &i.coords) == base.instance.as_ref().map(|i| &i.coords) {
                continue;
            }
            let font = instance
                .as_ref()
                .map_or(&base.data.font, |i| &i.font)
                .clone();
            let variant = LoadedFont {
                id: base.id,
                source: base.source,
                data: base.data,
                instance,
                font,
                tables: base.tables.clone(),
                deferred: None,
            };
            *n += 1;
            self.variants
                .insert((key, bits), self.fonts.len() as FontKey);
            self.fonts.push(variant);
            self.own_fallbacks
                .push(self.own_fallbacks[key as usize].clone());
        }
    }

    /// The first fallback font of text in `primary` that `want` accepts, its
    /// own before the document's, each in the listed order. A deferred one on the way is noted as needed and passed over: with it
    /// registered, the render tries it.
    pub fn fallback(&self, primary: FontKey, want: impl Fn(FontKey) -> bool) -> Option<FontKey> {
        let own = &self.own_fallbacks[primary as usize];
        own.iter().chain(&self.fallbacks).copied().find(|&f| {
            let font = self.get(f);
            if font.is_deferred() {
                font.note_needed();
                return false;
            }
            want(f)
        })
    }

    /// The deferred fonts the render drew with, or tried.
    pub fn not_loaded(&self) -> Vec<String> {
        self.needed.names()
    }

    pub fn key(&self, id: &str) -> Option<FontKey> {
        self.by_id.get(id).copied()
    }

    /// The declared font CSS matching picks for `families` (in order of
    /// preference), `weight`, `style` and width `stretch` (a percentage),
    /// by the family, weights, style and widths the document declares for
    /// each font; `None` when it declares none.
    pub fn select(
        &self,
        families: &[&str],
        weight: f32,
        style: FontStyle,
        stretch: f32,
    ) -> Option<FontKey> {
        let faces: Vec<_> = self
            .decls
            .iter()
            .map(|d| Face {
                family: d.family.as_str(),
                weights: d.weights(),
                stretches: d.stretches(),
                style: d.style,
            })
            .collect();
        FontKey::try_from(match_face(&faces, families, weight, style, stretch)?).ok()
    }

    /// The declared fonts that some text could ask for an instance of
    /// besides theirs ([`Self::asked`]): those of variable fonts.
    pub fn variable(&self) -> impl Iterator<Item = FontKey> + '_ {
        (0..self.decls.len().min(self.fonts.len()))
            .filter(|&k| !self.fonts[k].data.axes.is_empty() && !self.fonts[k].is_deferred())
            .map(|k| k as FontKey)
    }

    pub fn get(&self, key: FontKey) -> &LoadedFont<'a> {
        &self.fonts[key as usize]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(name: &str) -> Vec<u8> {
        crate::test_fixtures::fixture(&format!("fonts/{name}"))
    }

    /// `sfnt` with its tables as `edit` leaves them, by tag.
    fn edit_tables(sfnt: &[u8], edit: impl FnOnce(&mut BTreeMap<[u8; 4], Vec<u8>>)) -> Vec<u8> {
        let font = FontRef::new(sfnt).unwrap();
        let mut tables: BTreeMap<[u8; 4], Vec<u8>> = font
            .table_directory()
            .table_records()
            .iter()
            .map(|t| {
                let start = t.offset() as usize;
                let range = start..start + t.length() as usize;
                (t.tag().to_be_bytes(), sfnt[range].to_vec())
            })
            .collect();
        edit(&mut tables);
        let start = 12 + 16 * tables.len();
        let mut out = sfnt[..4].to_vec();
        out.extend_from_slice(&(tables.len() as u16).to_be_bytes());
        out.extend_from_slice(&[0; 6]);
        let mut data = Vec::new();
        for (tag, table) in &tables {
            out.extend_from_slice(tag);
            out.extend_from_slice(&[0; 4]);
            out.extend_from_slice(&((start + data.len()) as u32).to_be_bytes());
            out.extend_from_slice(&(table.len() as u32).to_be_bytes());
            data.extend_from_slice(table);
            data.resize(data.len().next_multiple_of(4), 0);
        }
        out.extend_from_slice(&data);
        out
    }

    #[test]
    fn registers_truetype_and_reads_metrics() {
        let mut s = FontStore::new();
        s.register("Inter", fixture("Inter-Regular.ttf")).unwrap();
        let m = &s.get("Inter").unwrap().metrics;
        assert_eq!(m.units_per_em, 2048.0);
        assert!(m.ascender > 0.0 && m.descender < 0.0);
        assert_eq!(m.post_script_name, "Inter-Regular");
        assert_eq!(m.weight, 400);
    }

    #[test]
    fn fallback_fonts_are_tried_once_each_in_listed_order() {
        let store = crate::test_fixtures::fonts(&["Inter-Regular", "NotoSans-Regular"]);
        let json = r#"{"version":2,
            "fonts":[{"id":"Inter-Regular","family":"Inter"},{"id":"NotoSans-Regular","family":"Noto Sans"}],
            "fallbackFonts":["NotoSans-Regular","Inter-Regular","NotoSans-Regular","Inter-Regular"],
            "pages":[{"size":{"width":10,"height":10}}]}"#;
        let doc = crate::validate::parse(json.as_bytes(), crate::InputFormat::Json).unwrap();
        let set = FontSet::load(&doc, &store).unwrap();
        let ids: Vec<_> = set.fallbacks.iter().map(|&k| set.get(k).id).collect();
        assert_eq!(ids, ["NotoSans-Regular", "Inter-Regular"]);
    }

    /// A font's own `fallbackFonts` come before the document's, for text in
    /// that font alone, and an instance of it has them too.
    #[test]
    fn a_font_tries_its_own_fallback_fonts_first() {
        let store =
            crate::test_fixtures::fonts(&["Inter-Regular", "Inter-Bold", "NotoSans-Regular"]);
        let json = r#"{"version":2,
            "fonts":[
                {"id":"Inter-Regular","family":"Inter"},
                {"id":"bold","family":"Inter","weight":700,"source":"Inter-Bold","fallbackFonts":["NotoSans-Regular"]},
                {"id":"NotoSans-Regular","family":"Noto Sans"}],
            "fallbackFonts":["Inter-Regular"],
            "pages":[{"size":{"width":10,"height":10}}]}"#;
        let doc = crate::validate::parse(json.as_bytes(), crate::InputFormat::Json).unwrap();
        let set = FontSet::load(&doc, &store).unwrap();
        let first = |id: &str| {
            let found = set.fallback(set.key(id).unwrap(), |_| true).unwrap();
            set.get(found).id
        };
        assert_eq!(first("bold"), "NotoSans-Regular");
        assert_eq!(first("NotoSans-Regular"), "Inter-Regular");

        let unknown = json.replace(r#"["NotoSans-Regular"]"#, r#"["Nowhere"]"#);
        let errors = crate::validate(
            unknown.as_bytes(),
            crate::InputFormat::Json,
            &store,
            &crate::ImageStore::new(),
        );
        assert_eq!(errors[0].path, "fonts[1].fallbackFonts[0]");
    }

    /// A `COLR` glyph's colours are in `CPAL`: without the table, the font
    /// has no colour; with a colour missing from it, the glyphs that ask for
    /// that colour have none, and draw as their outlines.
    #[test]
    fn colr_glyphs_need_their_palette() {
        let colr = fixture("EmojiTest-COLR.ttf");
        let mut s = FontStore::new();
        s.register("none", edit_tables(&colr, |t| drop(t.remove(b"CPAL"))))
            .unwrap();
        let none = s.get("none").unwrap();
        assert!(!none.has_color() && none.has_outlines());
        let short = edit_tables(&colr, |t| {
            t.get_mut(b"CPAL").unwrap()[2..4].copy_from_slice(&1u16.to_be_bytes());
        });
        s.register("short", short).unwrap();
        s.register("whole", colr).unwrap();
        let json = r#"{"version":2,"fonts":[{"id":"short","family":"a"},{"id":"whole","family":"b"}],"pages":[]}"#;
        let doc: Document = serde_json::from_str(json).unwrap();
        let set = FontSet::load(&doc, &s).unwrap();
        let smile = |key: FontKey| {
            let font = set.get(key);
            font.color_glyph(font.glyph('😀').unwrap())
        };
        assert!(set.get(0).has_color());
        assert!(smile(0).is_none() && smile(1).is_some());
    }

    #[test]
    fn refuses_fonts_without_outlines_or_a_unicode_cmap() {
        let otf = fixture("InterDisplay-Bold.otf");
        let sbix = fixture("EmojiTest-sbix.ttf");
        let refused = |bytes: Vec<u8>| {
            FontStore::new()
                .register("x", bytes)
                .unwrap_err()
                .to_string()
        };
        let with_cff = |font: &[u8], cff: &[u8]| {
            edit_tables(font, |t| {
                t.insert(*b"CFF ", cff.to_vec());
            })
        };
        let none = "neither TrueType (glyf) nor embeddable CFF outlines, nor colour bitmaps";
        let cut = vec![1, 0, 4, 1];
        let mut huge = vec![1, 0, 4, 1, 0, 1, 1, 1, 2, b'A', 0, 1, 1, 1, 7];
        huge.extend([30, 0x1b, 0x99, 0x9f, 12, 7]);
        let e = refused(with_cff(&otf, &cut));
        assert!(e.contains(none), "{e}");
        let e = refused(edit_tables(&otf, |t| {
            t.remove(b"CFF ");
        }));
        assert!(e.contains(none), "{e}");
        let e = refused(with_cff(&otf, &huge));
        assert!(e.contains("a number in a DICT is out of range"), "{e}");
        for cff in [&cut, &huge] {
            let mut s = FontStore::new();
            s.register("x", with_cff(&sbix, cff)).unwrap();
            let data = s.get("x").unwrap();
            assert!(!data.has_outlines() && data.has_color());
        }
        let e = refused(edit_tables(&otf, |t| {
            t.remove(b"cmap");
        }));
        assert!(e.contains("no Unicode cmap"), "{e}");
        let symbol = edit_tables(&otf, |t| {
            let cmap = t.get_mut(b"cmap").unwrap();
            let u16_at = |c: &[u8], at: usize| usize::from(u16::from_be_bytes([c[at], c[at + 1]]));
            for i in 0..u16_at(cmap, 2) {
                let record = 4 + 8 * i;
                let offset =
                    u32::from_be_bytes(cmap[record + 4..record + 8].try_into().unwrap()) as usize;
                if u16_at(cmap, offset) != 14 {
                    cmap[record..record + 4].copy_from_slice(&[0, 3, 0, 0]);
                }
            }
        });
        let mut s = FontStore::new();
        s.register("symbol", symbol).unwrap();
        assert_eq!(s.get("symbol").unwrap().lacks("Ink 42"), None);
    }

    fn variations(pairs: &[(&str, f32)]) -> Vec<FontVariation> {
        pairs
            .iter()
            .map(|(tag, value)| FontVariation {
                tag: (*tag).to_string(),
                value: *value,
            })
            .collect()
    }

    #[test]
    fn registers_variable_fonts_the_two_parsers_agree_on() {
        let mut s = FontStore::new();
        s.register("glyf", fixture("VarTest-glyf.ttf")).unwrap();
        s.register("cff2", fixture("VarTest-CFF2.otf")).unwrap();
        for id in ["glyf", "cff2"] {
            let data = s.get(id).unwrap();
            assert_eq!(data.outlines, Outlines::Variable, "{id}");
            let tags: Vec<[u8; 4]> = data.axes.iter().map(|a| a.tag).collect();
            assert_eq!(tags, [*b"wght", *b"wdth"], "{id}");
        }
        for (file, why) in [
            ("limits/var-avar2.ttf", "version 1.0 of the avar table"),
            ("limits/var-64-axes.ttf", "more than 63 axes"),
            ("limits/var-no-gvar.ttf", "needs a gvar table"),
            ("limits/var-gvar-cut.ttf", "the gvar table is malformed"),
            (
                "limits/var-cff-and-cff2.otf",
                "TrueType (glyf) or CFF2 outlines",
            ),
        ] {
            let e = s.register("x", fixture(file)).expect_err(file).to_string();
            assert!(e.contains(why), "{file}: {e}");
        }
        let unreadable = edit_tables(&fixture("VarTest-CFF2.otf"), |t| {
            t.get_mut(b"CFF2").unwrap().fill(0);
        });
        let e = s.register("x", unreadable).unwrap_err().to_string();
        assert!(
            e.contains("the outlines of the variable font cannot be read"),
            "{e}"
        );
    }

    #[test]
    fn text_draws_at_its_optical_size_and_svg_text_within_the_ranges() {
        let mut store = FontStore::new();
        store.register("opsz", fixture("VarTest-opsz.ttf")).unwrap();
        store.register("glyf", fixture("VarTest-glyf.ttf")).unwrap();
        let json = r#"{"version":2,"fonts":[
            {"id":"o","family":"O","source":"opsz"},
            {"id":"fixed","family":"O","source":"opsz","opticalSizing":"none"},
            {"id":"set","family":"O","source":"opsz","variations":{"opsz":20}},
            {"id":"r","family":"R","source":"glyf","weightRange":[100,900],"stretchRange":[50,100]}],
            "pages":[{"size":{"width":10,"height":10}}]}"#;
        let doc = crate::validate::parse(json.as_bytes(), crate::InputFormat::Json).unwrap();
        let mut set = FontSet::load(&doc, &store).unwrap();
        let [o, fixed, opsz_set, r] = ["o", "fixed", "set", "r"].map(|id| set.key(id).unwrap());
        assert_eq!(set.variable().collect::<Vec<_>>(), [o, fixed, opsz_set, r]);
        let svg = |weight, stretch| Ask {
            size: 10.0,
            weight: Some(weight),
            stretch: Some(stretch),
        };
        let asks = [
            (o, Ask::sized(8.0)),
            (o, Ask::sized(1000.0)),
            (o, Ask::sized(12.0)),
            (fixed, Ask::sized(8.0)),
            (opsz_set, Ask::sized(8.0)),
            (r, svg(300.0, 75.0)),
            (r, svg(1000.0, 10.0)),
        ];
        set.add_variants(asks);
        let coords = |k: FontKey| {
            set.get(k)
                .instance
                .as_ref()
                .map(|i| i.coords.to_vec())
                .unwrap_or_default()
        };
        let small = set.variant(o, Ask::sized(8.0));
        assert_ne!(small, o);
        assert_eq!(coords(small), [(*b"opsz", 8.0)]);
        assert_eq!(
            coords(set.variant(o, Ask::sized(1000.0))),
            [(*b"opsz", 72.0)]
        );
        assert_eq!(set.variant(o, Ask::sized(12.0)), o);
        assert_eq!(set.variant(o, Ask::sized(30.0)), o);
        assert_eq!(set.variant(fixed, Ask::sized(8.0)), fixed);
        assert_eq!(set.variant(opsz_set, Ask::sized(8.0)), opsz_set);
        assert_eq!(coords(opsz_set), [(*b"opsz", 20.0)]);
        let light = set.variant(r, svg(300.0, 75.0));
        assert_eq!(coords(light), [(*b"wdth", 75.0), (*b"wght", 300.0)]);
        let heavy = set.variant(r, svg(1000.0, 10.0));
        assert_eq!(coords(heavy), [(*b"wdth", 50.0), (*b"wght", 900.0)]);
        assert_eq!(set.variant(r, Ask::sized(10.0)), r);
        assert_eq!(set.get(light).id, "r");
    }

    #[test]
    fn a_declaration_has_at_most_64_variants() {
        let mut store = FontStore::new();
        store.register("opsz", fixture("VarTest-opsz.ttf")).unwrap();
        let json = r#"{"version":2,"fonts":[{"id":"o","family":"O","source":"opsz"}],
            "pages":[{"size":{"width":10,"height":10}}]}"#;
        let doc = crate::validate::parse(json.as_bytes(), crate::InputFormat::Json).unwrap();
        let mut set = FontSet::load(&doc, &store).unwrap();
        let o = set.key("o").unwrap();
        let sizes: Vec<f32> = (0..100).map(|i| 72.0 - 0.5 * i as f32).collect();
        set.add_variants(sizes.iter().map(|&s| (o, Ask::sized(s))));
        let made = sizes
            .iter()
            .filter(|&&s| set.variant(o, Ask::sized(s)) != o)
            .count();
        assert_eq!(made, MAX_VARIANTS);
        assert_ne!(set.variant(o, Ask::sized(22.5)), o);
        assert_eq!(set.variant(o, Ask::sized(72.0)), o);
    }

    #[test]
    fn a_document_has_at_most_1024_variants() {
        let mut store = FontStore::new();
        store.register("opsz", fixture("VarTest-opsz.ttf")).unwrap();
        let decls: Vec<String> = (0..20)
            .map(|i| format!(r#"{{"id":"o{i}","family":"O","source":"opsz"}}"#))
            .collect();
        let json = format!(
            r#"{{"version":2,"fonts":[{}],"pages":[{{"size":{{"width":10,"height":10}}}}]}}"#,
            decls.join(",")
        );
        let doc = crate::validate::parse(json.as_bytes(), crate::InputFormat::Json).unwrap();
        let mut set = FontSet::load(&doc, &store).unwrap();
        let keys: Vec<FontKey> = set.variable().collect();
        let asks: Vec<(FontKey, Ask)> = keys
            .iter()
            .flat_map(|&k| (0..64).map(move |i| (k, Ask::sized(72.0 - 0.5 * i as f32))))
            .collect();
        set.add_variants(asks);
        assert_eq!(set.fonts.len(), keys.len() + MAX_ALL_VARIANTS);
        assert_ne!(set.variant(keys[15], Ask::sized(72.0)), keys[15]);
        assert_eq!(set.variant(keys[16], Ask::sized(72.0)), keys[16]);
    }

    #[test]
    fn a_missing_deferred_font_moves_no_variant() {
        let json = r#"{"version":2,"fonts":[
            {"id":"d","family":"D","source":"D"},{"id":"v","family":"V","source":"V"}],
            "pages":[{"size":{"width":10,"height":10}}]}"#;
        let doc = crate::validate::parse(json.as_bytes(), crate::InputFormat::Json).unwrap();
        let deferred = ["D".to_string()];
        let mut missing = FontStore::new();
        missing.register("V", fixture("VarTest-opsz.ttf")).unwrap();
        let mut registered = missing.clone();
        registered
            .register("D", fixture("VarTest-opsz.ttf"))
            .unwrap();
        let small = |store: &FontStore| {
            let mut set = FontSet::load_with(&doc, store, &deferred).unwrap();
            let (d, v) = (set.key("d").unwrap(), set.key("v").unwrap());
            set.add_variants([(d, Ask::sized(8.0)), (v, Ask::sized(8.0))]);
            (
                set.variant(v, Ask::sized(8.0)),
                set.variant(d, Ask::sized(8.0)),
            )
        };
        assert_eq!(small(&missing), (2, 0));
        assert_eq!(small(&registered), (2, 3));
    }

    #[test]
    fn an_instance_is_italic_at_ital_or_any_slant() {
        assert!(!leans(None, None));
        assert!(!leans(Some(0.4), Some(0.0)));
        assert!(leans(Some(0.5), None));
        assert!(leans(None, Some(-12.0)));
        assert!(leans(None, Some(8.0)));
    }

    #[test]
    fn instance_names_are_cut_to_63_characters() {
        let at = |base: &str| instance_name(base, &[(*b"wght", 900.0)]);
        assert_eq!(at(&"A".repeat(55)), format!("{}_900wght", "A".repeat(55)));
        let cut = at(&"A".repeat(56));
        assert_eq!(cut.len(), 63);
        assert!(cut.starts_with(&format!("{}-", "A".repeat(46))), "{cut}");
        let other = instance_name(&"A".repeat(56), &[(*b"wght", 800.0)]);
        assert_eq!(other.len(), 63);
        assert_ne!(cut, other);
    }

    #[test]
    fn a_font_keeps_its_latest_instances() {
        let mut s = FontStore::new();
        s.register("v", fixture("VarTest-glyf.ttf")).unwrap();
        let data = s.get("v").unwrap();
        let at = |w: f32| data.instance(&variations(&[("wght", w)]), |_| {}).unwrap();
        let first = at(100.0);
        for i in 1..MAX_KEPT_INSTANCES {
            at(100.0 + i as f32);
        }
        assert!(Arc::ptr_eq(&first, &at(100.0)));
        at(500.0);
        let again = at(100.0);
        assert!(!Arc::ptr_eq(&first, &again));
        assert_eq!(again.coords, first.coords);
    }

    #[test]
    fn instances_are_canonical_and_have_their_own_metrics() {
        let mut s = FontStore::new();
        s.register("v", fixture("VarTest-glyf.ttf")).unwrap();
        let data = s.get("v").unwrap();
        assert!(data
            .instance(&variations(&[("wght", 400.0)]), |_| {})
            .is_none());
        assert!(data
            .instance(&variations(&[("ZZZZ", 3.0)]), |_| {})
            .is_none());
        assert!(data.instance(&[], |_| {}).is_none());
        let a = data
            .instance(
                &variations(&[("wght", 100.0), ("wdth", 100.0), ("wght", 2000.0)]),
                |_| {},
            )
            .unwrap();
        let b = data
            .instance(&variations(&[("wght", 900.0)]), |_| {})
            .unwrap();
        assert!(Arc::ptr_eq(&a, &b));
        assert_eq!(&*a.coords, &[(*b"wght", 900.0)]);
        assert_eq!(a.metrics.weight, 900);
        assert_eq!((a.metrics.x_height, a.metrics.cap_height), (520.0, 710.0));
        assert_eq!(data.metrics.x_height, 500.0);
        assert_eq!(a.metrics.post_script_name, "VarTest_900wght");
        assert_ne!(a.digest, data.digest);
        let c = data
            .instance(&variations(&[("wdth", 75.0), ("wght", 700.0)]), |_| {})
            .unwrap();
        assert_eq!(&*c.coords, &[(*b"wdth", 75.0), (*b"wght", 700.0)]);
        assert_eq!(c.metrics.post_script_name, "VarTest_75wdth_700wght");
    }

    #[test]
    fn instances_embed_static_truetype_with_the_advances_layout_used() {
        let mut store = FontStore::new();
        store.register("glyf", fixture("VarTest-glyf.ttf")).unwrap();
        store.register("cff2", fixture("VarTest-CFF2.otf")).unwrap();
        let mut decls = Vec::new();
        for source in ["glyf", "cff2"] {
            for (i, v) in [
                "",
                r#""wght":100"#,
                r#""wght":650,"wdth":60"#,
                r#""wght":900"#,
            ]
            .iter()
            .enumerate()
            {
                decls.push(format!(
                    r#"{{"id":"{source}{i}","family":"V","source":"{source}","variations":{{{v}}}}}"#
                ));
            }
        }
        let json = format!(
            r#"{{"version":2,"fonts":[{}],"pages":[{{"size":{{"width":10,"height":10}}}}]}}"#,
            decls.join(",")
        );
        let doc = crate::validate::parse(json.as_bytes(), crate::InputFormat::Json).unwrap();
        let set = FontSet::load(&doc, &store).unwrap();
        for font in &set.fonts {
            let glyphs: Vec<u16> = (0..font.glyph_count()).collect();
            let sub = font.subset(&glyphs).unwrap();
            let map = sub.cid_to_gid.as_deref().unwrap();
            let program = model_font(&sub.program.clone().into()).unwrap();
            assert!(
                program.axes().is_empty() && program.tables().glyf().is_ok(),
                "{}",
                font.id
            );
            for g in glyphs {
                let at = 2 * usize::from(font.codes().code(g));
                let new = u16::from_be_bytes([map[at], map[at + 1]]);
                let embedded = program.glyph_metrics().h_advance(GlyphId::from(new));
                assert_eq!(embedded, font.advance(g).round(), "{} glyph {g}", font.id);
            }
            let (whole, length) = font.compressed_program(|p| Ok(p.to_vec())).unwrap();
            let program = model_font(&whole).unwrap();
            assert!(program.axes().is_empty() && glyph_count(&program) == font.glyph_count());
            assert_eq!(length, whole.len());
        }
        let stem = |key: FontKey| {
            let font = set.get(key);
            font.glyph_bbox(font.glyph('I').unwrap()).unwrap()[2]
        };
        assert!(stem(1) < stem(0) && stem(0) < stem(3));
        assert_eq!(stem(5), stem(1));
    }

    #[test]
    fn registers_cff() {
        let mut s = FontStore::new();
        s.register("Bold", fixture("InterDisplay-Bold.otf"))
            .unwrap();
        let bold = s.get("Bold").unwrap();
        assert_eq!(bold.outlines, Outlines::Cff);
        assert_eq!(bold.metrics.weight, 700);
        let (program, _) = bold.compressed_program(None, |p| Ok(p.to_vec())).unwrap();
        assert!(!program.is_empty());
    }

    #[test]
    fn registers_colour_fonts_with_and_without_outlines() {
        let mut s = FontStore::new();
        for (id, file, outlines) in [
            ("colr", "EmojiTest-COLR.ttf", Outlines::TrueType),
            ("cbdt", "EmojiTest-CBDT.ttf", Outlines::None),
            ("sbix", "EmojiTest-sbix.ttf", Outlines::None),
            ("svg", "EmojiTest-SVG.ttf", Outlines::TrueType),
        ] {
            s.register(id, fixture(file)).unwrap();
            let data = s.get(id).unwrap();
            assert!(data.metrics.color, "{id}");
            assert_eq!(data.outlines, outlines, "{id}");
        }
        s.register("inter", fixture("Inter-Regular.ttf")).unwrap();
        assert!(!s.get("inter").unwrap().metrics.color);
    }

    /// Drawing commands with their coordinates.
    type Outline = Vec<(char, Vec<f32>)>;

    /// Every glyph's advance and outline.
    pub(super) fn glyphs(bytes: &Arc<[u8]>) -> Vec<(f32, Outline)> {
        use read_fonts::model::glyph::outline::{DrawMemory, DrawOptions, PathSink};
        struct Path(Outline);
        impl PathSink for Path {
            fn move_to(&mut self, x: f32, y: f32) {
                self.0.push(('M', vec![x, y]));
            }
            fn line_to(&mut self, x: f32, y: f32) {
                self.0.push(('L', vec![x, y]));
            }
            fn quad_to(&mut self, x1: f32, y1: f32, x: f32, y: f32) {
                self.0.push(('Q', vec![x1, y1, x, y]));
            }
            fn curve_to(&mut self, x1: f32, y1: f32, x2: f32, y2: f32, x: f32, y: f32) {
                self.0.push(('C', vec![x1, y1, x2, y2, x, y]));
            }
            fn close(&mut self) {
                self.0.push(('Z', vec![]));
            }
        }
        let font = model_font(bytes).unwrap();
        let outlines = font.outline_glyphs();
        (0..font.num_glyphs())
            .map(|g| {
                let gid = GlyphId::new(g);
                let mut path = Path(Vec::new());
                if let Some(outline) = outlines.get(gid) {
                    outline
                        .draw(&DrawOptions::default(), DrawMemory::Scratch, &mut path)
                        .unwrap();
                }
                (font.glyph_metrics().h_advance(gid), path.0)
            })
            .collect()
    }

    /// Registers `plain` and its web font `web`; they must be the same font.
    fn assert_same_font(plain: &[u8], web: Vec<u8>) {
        let mut s = FontStore::new();
        s.register("plain", plain.to_vec()).unwrap();
        s.register("web", web).unwrap();
        let (a, b) = (s.get("plain").unwrap(), s.get("web").unwrap());
        assert_eq!(format!("{:?}", a.metrics), format!("{:?}", b.metrics));
        assert_eq!(glyphs(&a.bytes), glyphs(&b.bytes));
        assert!(!b
            .compressed_program(None, |p| Ok(p.to_vec()))
            .unwrap()
            .0
            .is_empty());
    }

    #[test]
    fn registers_woff() {
        let ttf = fixture("RobotoMono-Regular.ttf");
        assert_same_font(&ttf, fixture("woff/RobotoMono-Regular.woff"));
        let mut s = FontStore::new();
        s.register("web", fixture("woff/RobotoMono-Regular.woff"))
            .unwrap();
        let (plain, web) = (
            FontRef::new(&ttf).unwrap(),
            FontRef::new(&s.get("web").unwrap().bytes).unwrap(),
        );
        let records = plain.table_directory().table_records();
        assert_eq!(records.len(), web.table_directory().table_records().len());
        for t in records {
            let table = |f: &FontRef<'_>| f.table_data(t.tag()).map(|d| d.as_bytes().to_vec());
            assert_eq!(table(&plain), table(&web), "{}", t.tag());
        }
    }

    #[test]
    fn registers_woff2() {
        assert_same_font(
            &fixture("RobotoMono-Regular.ttf"),
            fixture("woff/RobotoMono-Regular.woff2"),
        );
    }

    #[test]
    fn registers_cff_in_woff() {
        let otf = fixture("InterDisplay-Bold.otf");
        let web = woff::woff_from_sfnt(&otf, true, None);
        assert_same_font(&otf, web.clone());
        let mut s = FontStore::new();
        s.register("Bold", web).unwrap();
        assert_eq!(s.get("Bold").unwrap().outlines, Outlines::Cff);
    }

    #[test]
    fn renders_woff2_deterministically() {
        let mut fonts = FontStore::new();
        fonts
            .register("Mono", fixture("woff/RobotoMono-Regular.woff2"))
            .unwrap();
        let doc = br#"{"version":2,"fonts":[{"id":"Mono","family":"Roboto Mono"}],
            "pages":[{"size":{"width":300,"height":200},"children":[
              {"type":"text","runs":[{"text":"WOFF2 fonts, decoded.","font":"Mono","size":14}]}]}]}"#;
        let images = crate::ImageStore::new();
        for subset in [true, false] {
            let opts = crate::RenderOptions::default().with_subset_fonts(subset);
            let render = || crate::render(doc, crate::InputFormat::Json, &opts, &fonts, &images);
            let pdf = render().unwrap();
            assert!(pdf.starts_with(b"%PDF-"));
            assert_eq!(pdf, render().unwrap());
        }
    }

    #[test]
    fn embeds_the_glyphs_used_of_an_instance_not_every_glyph_has() {
        let mut bytes = fixture("VarTest-glyf.ttf");
        bytes[1354..1358].copy_from_slice(&[0xff, 0xff, 0xff, 0x1f]);
        let mut fonts = FontStore::new();
        fonts.register("Var", bytes).unwrap();
        let doc = br#"{"version":2,"fonts":[{"id":"Var","family":"Var","weight":900,"variations":{"wght":900}}],
            "pages":[{"size":{"width":300,"height":200},"children":[
              {"type":"text","runs":[{"text":"Hello","font":"Var","size":12}]}]}]}"#;
        let images = crate::ImageStore::new();
        for subset in [true, false] {
            let opts = crate::RenderOptions::default().with_subset_fonts(subset);
            crate::render(doc, crate::InputFormat::Json, &opts, &fonts, &images).unwrap();
        }
    }

    #[test]
    fn rejects_garbage() {
        let mut s = FontStore::new();
        let e = s.register("x", vec![0u8; 100]).unwrap_err();
        assert_eq!(e.code(), "FONT_ERROR");
        let mut woff2 = fixture("woff/RobotoMono-Regular.woff2");
        woff2.truncate(woff2.len() / 2);
        let e = s.register("x", woff2).unwrap_err();
        assert_eq!(e.code(), "FONT_ERROR");
        assert_eq!(
            e.to_string(),
            "font error: font `x`: not a valid WOFF2 font"
        );
    }

    /// `font` wrapped in a TrueType collection of one face.
    fn collection(font: &[u8]) -> Vec<u8> {
        const HEADER: u32 = 16;
        let mut out = b"ttcf".to_vec();
        out.extend([0, 1, 0, 0]);
        out.extend(1u32.to_be_bytes());
        out.extend(HEADER.to_be_bytes());
        let mut face = font.to_vec();
        let tables = u16::from_be_bytes([face[4], face[5]]) as usize;
        for i in 0..tables {
            let at = 12 + 16 * i + 8;
            let offset = u32::from_be_bytes(face[at..at + 4].try_into().unwrap());
            face[at..at + 4].copy_from_slice(&(offset + HEADER).to_be_bytes());
        }
        out.extend(face);
        out
    }

    #[test]
    fn rejects_font_collections() {
        let inter = fixture("Inter-Regular.ttf");
        let ttc = collection(&inter);
        assert!(model::Font::new(model::Blob::from(ttc.clone()), 0).is_some());
        let e = FontStore::new().register("x", ttc).unwrap_err();
        assert_eq!(e.code(), "FONT_ERROR");
        assert!(e.to_string().contains("font collections (.ttc)"), "{e}");
    }

    /// A fuzz finding, reduced: a CFF font whose Top DICT `FontMatrix`
    /// holds a real that overflows `f32`. Embedding it panicked subsetter
    /// 0.2.6, which writes the real back as `inf`.
    #[test]
    fn rejects_cff_numbers_out_of_range() {
        let matrix_real = [0x1e, 0xa0, 0x00, 0x48, 0x82, 0x8f];
        let font = fixture("InterDisplay-Bold.otf");
        let at = font
            .windows(matrix_real.len())
            .position(|w| w == matrix_real)
            .unwrap();
        for (nibbles, ok) in [
            ([0x1b, 0x99, 0x99, 0x99, 0x9f], false),
            ([0x1b, 0x00, 0x00, 0x03, 0x1f], false),
            ([0x1b, 0x00, 0x00, 0x00, 0x3f], true),
        ] {
            let mut bad = font.clone();
            bad[at + 1..at + 6].copy_from_slice(&nibbles);
            let r = FontStore::new().register("x", bad);
            if ok {
                r.unwrap();
            } else {
                let e = r.unwrap_err();
                assert_eq!(e.code(), "FONT_ERROR");
                assert!(e.to_string().contains("CFF table is malformed"), "{e}");
            }
        }
    }

    /// A fuzz finding, minimised: Noto Sans Hebrew with the lookahead
    /// coverage of a chained context lookup pointing to bytes that are not
    /// a coverage table. It panicked the engine's earlier shaper; harfrust
    /// reads such a coverage as matching nothing, as harfbuzz does.
    const BAD_COVERAGE: &str = "malformed/gsub-lookahead-coverage.ttf";

    #[test]
    fn shapes_with_coverage_offsets_that_do_not_resolve() {
        let hebrew = fixture("NotoSansHebrew-Regular.ttf");
        let mut fonts = vec![fixture(BAD_COVERAGE)];
        for (table, lookup) in [(b"GSUB", 3), (b"GPOS", 0)] {
            let mut font = hebrew.clone();
            let at = chain_format3(&font, table, lookup);
            let back = usize::from(u16::from_be_bytes([font[at + 2], font[at + 3]]));
            let input_at = at + 4 + 2 * back;
            let input = usize::from(u16::from_be_bytes([font[input_at], font[input_at + 1]]));
            let ahead_at = input_at + 2 + 2 * input;
            assert_eq!(u16::from_be_bytes([font[ahead_at], font[ahead_at + 1]]), 1);
            font[ahead_at + 2..ahead_at + 4].fill(0);
            fonts.push(font);
        }
        let para = r#"{"type":"text","runs":[{"text":"i\u00ad \u05e9\u05dc\u05d5\u05dd","font":"bad","size":12}]}"#;
        let doc = format!(
            r#"{{"version":2,"fonts":[{{"id":"bad","family":"Bad"}}],
              "pages":[{{"size":{{"width":300,"height":200}},"children":[{}]}}]}}"#,
            [para; 200].join(",")
        );
        let images = crate::ImageStore::new();
        for font in fonts {
            let mut store = FontStore::new();
            store.register("bad", font).unwrap();
            for threads in [1, 4] {
                let opts = crate::RenderOptions::default().with_threads(threads);
                crate::render(
                    doc.as_bytes(),
                    crate::InputFormat::Json,
                    &opts,
                    &store,
                    &images,
                )
                .unwrap();
            }
        }
    }

    /// The offset in `font` of the first subtable of lookup `lookup` in
    /// GSUB or GPOS, which must be a chained context format 3 subtable.
    fn chain_format3(font: &[u8], table: &[u8; 4], lookup: usize) -> usize {
        let data = FontRef::new(font)
            .unwrap()
            .table_data(Tag::new(table))
            .unwrap();
        let start = data.as_bytes().as_ptr() as usize - font.as_ptr() as usize;
        let u16_at = |at: usize| usize::from(u16::from_be_bytes([font[at], font[at + 1]]));
        let lookups = start + u16_at(start + 8);
        let at = lookups + u16_at(lookups + 2 + 2 * lookup);
        let subtable = at + u16_at(at + 6);
        assert_eq!(u16_at(subtable), 3, "not format 3");
        subtable
    }

    /// `fixtures/fonts/matching.json`, the cases `FontRegistry` in
    /// `@inkoxide/react` is tested with too.
    #[test]
    fn selects_fonts_like_the_react_registry() {
        let table: serde_json::Value = serde_json::from_slice(&fixture("matching.json")).unwrap();
        let inter = fixture("Inter-Regular.ttf");
        let mut store = FontStore::new();
        for faces in table["faces"].as_object().unwrap().values() {
            for face in faces.as_array().unwrap() {
                store
                    .register(face["id"].as_str().unwrap(), inter.clone())
                    .unwrap();
            }
        }
        let cases = table["cases"].as_array().unwrap();
        assert!(cases.len() > 20);
        for case in cases {
            let name = case["name"].as_str().unwrap();
            let faces = &table["faces"][case["faces"].as_str().unwrap()];
            let json = format!(
                r#"{{"version":2,"fonts":{faces},"pages":[{{"size":{{"width":10,"height":10}}}}]}}"#
            );
            let doc = crate::validate::parse(json.as_bytes(), crate::InputFormat::Json).unwrap();
            let set = FontSet::load(&doc, &store).unwrap();
            let families: Vec<&str> = case["families"]
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f.as_str().unwrap())
                .collect();
            let style = match case["style"].as_str().unwrap() {
                "italic" => FontStyle::Italic,
                _ => FontStyle::Normal,
            };
            let weight = case["weight"].as_f64().unwrap() as f32;
            let stretch = case["stretch"].as_f64().unwrap_or(100.0) as f32;
            let key = set.select(&families, weight, style, stretch).unwrap();
            assert_eq!(set.get(key).id, case["id"].as_str().unwrap(), "{name}");
        }

        let doc = crate::validate::parse(
            br#"{"version":2,"pages":[{"size":{"width":10,"height":10}}]}"#,
            crate::InputFormat::Json,
        )
        .unwrap();
        let none = FontSet::load(&doc, &store).unwrap();
        assert_eq!(
            none.select(&["Inter"], 400.0, FontStyle::Normal, 100.0),
            None
        );
    }

    #[test]
    fn reads_x_height_and_script_metrics() {
        let mut s = FontStore::new();
        s.register("Inter", fixture("Inter-Regular.ttf")).unwrap();
        s.register("Bold", fixture("InterDisplay-Bold.otf"))
            .unwrap();
        s.register("Mono", fixture("RobotoMono-Regular.ttf"))
            .unwrap();
        for id in ["Inter", "Bold", "Mono"] {
            let m = &s.get(id).unwrap().metrics;
            let em = m.units_per_em;
            assert!((0.4..0.6).contains(&(m.x_height / em)), "{id} {m:?}");
            assert!(m.x_height < m.cap_height, "{id}");
            for size in [m.subscript_size, m.superscript_size] {
                assert!((0.4..0.9).contains(&(size / em)), "{id} {m:?}");
            }
            assert!(
                (0.0..0.5).contains(&(m.subscript_offset / em)),
                "{id} {m:?}"
            );
            assert!(
                (0.2..0.6).contains(&(m.superscript_offset / em)),
                "{id} {m:?}"
            );
        }
        let inter = &s.get("Inter").unwrap().metrics;
        assert_eq!(
            [
                inter.x_height,
                inter.subscript_offset,
                inter.subscript_size,
                inter.superscript_offset,
                inter.superscript_size,
            ],
            INTER_OS2
        );
    }

    /// Inter Regular's `sxHeight`, `ySubscriptYOffset`, `ySubscriptYSize`,
    /// `ySuperscriptYOffset` and `ySuperscriptYSize`.
    const INTER_OS2: [f32; 5] = [1118.0, 154.0, 1229.0, 717.0, 1229.0];

    #[test]
    fn falls_back_without_an_os2_table() {
        let mut font = fixture("Inter-Regular.ttf");
        let tables = usize::from(u16::from_be_bytes([font[4], font[5]]));
        let at = (0..tables)
            .map(|i| 12 + 16 * i)
            .find(|&at| &font[at..at + 4] == b"OS/2")
            .unwrap();
        font[at..at + 4].copy_from_slice(b"OS/x");
        let mut s = FontStore::new();
        s.register("x", font).unwrap();
        let m = &s.get("x").unwrap().metrics;
        assert_eq!(m.x_height, INTER_OS2[0]);
        assert_eq!(
            [
                m.subscript_offset,
                m.subscript_size,
                m.superscript_offset,
                m.superscript_size
            ],
            [2048.0 * 0.2, 2048.0 * 0.65, 2048.0 * 0.34, 2048.0 * 0.65]
        );
        assert!((m.superscript_shift() - 0.34 / 0.65).abs() < 1e-6);
        assert!((m.subscript_shift() - 0.2 / 0.65).abs() < 1e-6);
        assert!((m.superscript_shift() - 0.523).abs() < 1e-3);
        assert!((m.subscript_shift() - 0.308).abs() < 1e-3);
        let odd = FontMetrics {
            superscript_size: 100.0,
            superscript_offset: 300.0,
            subscript_size: 100.0,
            subscript_offset: -5.0,
            ..m.clone()
        };
        assert_eq!(odd.superscript_shift(), m.superscript_shift());
        assert_eq!(odd.subscript_shift(), m.subscript_shift());
        let inter = fixture("Inter-Regular.ttf");
        s.register("Inter", inter).unwrap();
        let inter = &s.get("Inter").unwrap().metrics;
        assert_eq!(inter.superscript_shift(), 717.0 / 1229.0);
        assert_eq!(inter.subscript_shift(), 154.0 / 1229.0);
    }

    #[test]
    fn measures_glyph_boxes() {
        let mut s = FontStore::new();
        s.register("Inter", fixture("Inter-Regular.ttf")).unwrap();
        s.register("Bold", fixture("InterDisplay-Bold.otf"))
            .unwrap();
        let doc = crate::validate::parse(
            br#"{"version":2,"fonts":[{"id":"Inter","family":"Inter"},{"id":"Bold","family":"Inter Display","weight":700}],
                "pages":[{"size":{"width":10,"height":10}}]}"#,
            crate::InputFormat::Json,
        )
        .unwrap();
        let set = FontSet::load(&doc, &s).unwrap();
        for font in &set.fonts {
            let x = font.glyph('x').unwrap();
            let [x0, y0, x1, y1] = font.glyph_bbox(x).unwrap();
            assert!(x0 < x1 && y0 <= 0.0 && y0 > -10.0, "{}", font.id);
            assert!(
                (y1 - font.data.metrics.x_height).abs() < 0.02 * font.data.metrics.units_per_em
            );
            assert!(x1 <= font.advance(x) + 1.0, "{}", font.id);
            assert!(font.glyph_bbox(font.glyph('p').unwrap()).unwrap()[1] < -100.0);
            assert_eq!(
                font.glyph_bbox(font.glyph(' ').unwrap()),
                None,
                "{}",
                font.id
            );
        }
    }

    #[test]
    fn sanitizes_names() {
        assert_eq!(sanitize_name("My Font (Bold)"), "MyFontBold");
        assert_eq!(sanitize_name("   "), "Font");
    }
}
