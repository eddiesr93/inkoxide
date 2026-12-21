//! Content streams: a page's display list as PDF operators, and what the
//! writer needs to know of the page besides.

use std::collections::{BTreeMap, BTreeSet, HashSet};

use pdf_writer::types::{LineCapStyle, TextRenderingMode};
use pdf_writer::{Content, Name, Str};

use crate::fonts::{FontKey, FontSet};
use crate::geom::{apply, mul, Rect};
use crate::images::ImageKey;
use crate::paint::{
    FillRule, InvisibleGlyph, Op, PageBand, PageContent, PathSeg, TextGlyph, TextOp,
};
use crate::schema::Color;
use crate::tag::{Kind, Plan, StructId};
use crate::InkoxideError;

use super::effects::{gradient_alpha_name, gradient_name, shadow_name, Effects};
use super::{
    content_bytes, deflate, out, round_pt, round_to, EncodedPage, LinkArea, Placement, Profile,
};

/// A glyph closer than this (points) to where the previous glyph's advance
/// puts it needs no `TJ` adjustment.
pub(super) const KERN_EPS: f32 = 1e-3;

/// The largest `TJ` adjustment written, in thousandths of text space: a
/// glyph further than this from where the previous one's advance ends is
/// placed with a text matrix of its own. Under the largest real number of
/// PDF/A-1 (32767), so that a font with stray advances, or wide letter
/// spacing on small text, does not make a document fail there.
const MAX_ADJUST: f32 = 32_000.0;

/// Encodes one page: its content stream, compressed at Flate level
/// `compression`, and the resources and areas the writer needs from it.
/// With `plan` the content is tagged.
pub(super) fn encode_page(
    page: &PageContent,
    fonts: &FontSet<'_>,
    profile: Profile,
    compression: Option<u32>,
    plan: Option<&Plan>,
) -> Result<EncodedPage, InkoxideError> {
    let mut glyphs: BTreeMap<FontKey, BTreeSet<u16>> = BTreeMap::new();
    let mut opacities = BTreeSet::new();
    let mut images = BTreeSet::new();
    let mut links = Vec::new();
    let mut fields = Vec::new();
    let mut icons = Vec::new();
    let mut figures = Vec::new();
    let mut type3 = BTreeSet::new();
    let mut type3_text = BTreeMap::new();
    let mut span: Option<&str> = None;
    let mut owner: Option<StructId> = None;
    let mut ctm: Option<[f32; 6]> = None;
    let mut saved = Vec::new();
    for op in &page.ops {
        match op {
            Op::Tag(id) => owner = Some(*id),
            Op::FigureArea { owner, rect } => {
                figures.push((*owner, ctm.map_or(*rect, |m| bounds(m, *rect))));
            }
            Op::EndTag => owner = None,
            Op::Save => saved.push(ctm),
            Op::Restore => ctm = saved.pop().flatten(),
            Op::Transform(m) => ctm = Some(ctm.map_or(*m, |c| mul(c, *m))),
            Op::Text(t) => {
                debug_assert!(fonts.get(t.font).has_outlines(), "{}", fonts.get(t.font).id);
                glyphs
                    .entry(t.font)
                    .or_default()
                    .extend(t.glyphs.iter().map(|g| g.id));
            }
            Op::SetOpacity(a) => {
                opacities.insert(alpha_key(*a));
            }
            Op::Image { key, .. } => {
                images.insert(*key);
            }
            Op::InvisibleText(g) => {
                glyphs.entry(g.font).or_default().insert(g.glyph);
            }
            Op::Span { actual_text } => span = Some(actual_text),
            Op::EndSpan => span = None,
            Op::ColorGlyph(g) => {
                type3.insert(g.font);
                if let Some(text) = span {
                    type3_text
                        .entry((g.font, g.code))
                        .or_insert_with(|| text.to_owned());
                }
            }
            Op::Link {
                rect,
                target,
                label,
                owner: own,
            } => links.push(LinkArea {
                rect: ctm.map_or(*rect, |m| bounds(m, *rect)),
                target: target.clone(),
                label: label.clone(),
                owner: plan.and(own.or(owner)),
            }),
            Op::Field(f) => {
                if let Some(font) = f.font {
                    let used = glyphs.entry(font).or_default();
                    for t in &f.text {
                        used.extend(t.glyphs.iter().map(|g| g.id));
                    }
                    used.extend(&f.option_glyphs);
                }
                let mut f = (**f).clone();
                f.ctm = ctm;
                f.owner = plan.and(owner);
                fields.push(f);
            }
            Op::Icon(i) => {
                let mut i = (**i).clone();
                if let Some(m) = ctm {
                    (i.x, i.y) = apply(m, (i.x, i.y));
                }
                i.owner = plan.and(owner);
                icons.push(i);
            }
            _ => {}
        }
    }
    let (raw, mcids, placements, effects) = marked_content_stream(page, fonts, profile, plan)?;
    for key in placements.iter().map(|p| p.key).collect::<BTreeSet<_>>() {
        let placed = placements.iter().filter(|p| p.key == key).count();
        let drawn = page
            .ops
            .iter()
            .filter(|op| matches!(op, Op::Image { key: k, .. } if *k == key))
            .count();
        if placed == drawn {
            images.remove(&key);
        }
    }
    let stream = match compression {
        Some(level) => deflate(&raw, level)?,
        None => raw,
    };
    Ok(EncodedPage {
        width: page.width,
        height: page.height,
        stream,
        compressed: compression.is_some(),
        glyphs,
        opacities,
        images,
        effects,
        links,
        fields,
        icons,
        mcids: plan.map(|_| mcids),
        figures,
        placements,
        type3,
        type3_text,
    })
}

/// Marked content in a tagged content stream: each element's content in a
/// sequence with an MCID, and everything else, drawn outside them, in
/// artifacts. Both are opened when something is drawn, so nothing marks an
/// empty sequence, and an artifact is closed before the save level it
/// started in ends.
struct Marker<'p> {
    plan: &'p Plan,
    /// The owner of each MCID so far.
    mcids: Vec<StructId>,
    /// The element whose content is drawn now, and whether its sequence is
    /// open.
    tag: Option<(StructId, bool)>,
    /// Whether an artifact is open.
    artifact: bool,
    /// The header or footer drawn now, whose artifacts say so.
    band: Option<PageBand>,
    /// The element whose content goes on after the decoration drawn now.
    resume: Option<StructId>,
    /// Spans open: they enclose whole save levels, and what they draw is in
    /// the sequence open around them.
    spans: usize,
}

impl Marker<'_> {
    fn tag(&mut self, c: &mut Content, id: StructId) {
        self.end_tag(c);
        self.tag = Some((id, false));
    }

    fn end_tag(&mut self, c: &mut Content) {
        if let Some((_, true)) = self.tag.take() {
            c.end_marked_content();
        }
    }

    /// Before an operator that draws: in the sequence of the element drawn,
    /// else in an artifact.
    fn draw(&mut self, c: &mut Content) {
        if self.spans > 0 {
            return;
        }
        match self.tag {
            Some((id, false)) => {
                self.close_artifact(c);
                let name = self.plan.elems[id as usize].kind.name();
                c.begin_marked_content_with_properties(Name(name))
                    .properties()
                    .pair(Name(b"MCID"), self.mcids.len() as i32);
                self.mcids.push(id);
                self.tag = Some((id, true));
            }
            None if !self.artifact => {
                match self.band {
                    Some(band) => {
                        let subtype: &[u8] = match band {
                            PageBand::Header => b"Header",
                            PageBand::Footer => b"Footer",
                        };
                        c.begin_marked_content_with_properties(Name(b"Artifact"))
                            .properties()
                            .pair(Name(b"Type"), Name(b"Pagination"))
                            .pair(Name(b"Subtype"), Name(subtype));
                    }
                    None => {
                        c.begin_marked_content(Name(b"Artifact"));
                    }
                }
                self.artifact = true;
            }
            _ => {}
        }
    }

    /// Starts or ends a header or footer: its artifacts are apart from the
    /// others.
    fn band(&mut self, c: &mut Content, band: Option<PageBand>) {
        if self.band != band {
            self.close_artifact(c);
            self.band = band;
        }
    }

    /// Suspends the element's content: what is drawn next is an artifact.
    fn decoration(&mut self, c: &mut Content) {
        self.resume = self.tag.map(|(id, _)| id);
        self.end_tag(c);
    }

    /// Ends the decoration: the suspended element's content goes on, in a
    /// sequence of its own.
    fn end_decoration(&mut self, c: &mut Content) {
        self.close_artifact(c);
        if let Some(id) = self.resume.take() {
            self.tag = Some((id, false));
        }
    }

    fn close_artifact(&mut self, c: &mut Content) {
        if std::mem::take(&mut self.artifact) {
            c.end_marked_content();
        }
    }

    /// The element an SVG with parts drawn now is placed in, when its
    /// parts are tagged: its own form, whose content is all in sequences of
    /// that element and its parts, is drawn outside the page's sequences.
    fn placed(&self, key: ImageKey) -> Option<StructId> {
        if !self.figure() || !self.plan.parted.contains(&key) {
            return None;
        }
        self.tag.map(|(id, _)| id)
    }

    /// Whether what is drawn now, outside spans, is a `Figure`'s, whose
    /// `/Alt` reads for an image in it: the parts of an SVG in anything
    /// else are not tagged, as its alternative text is in a span.
    fn figure(&self) -> bool {
        self.spans == 0
            && self
                .tag
                .is_some_and(|(id, _)| self.plan.elems[id as usize].kind == Kind::Figure)
    }

    /// Before a `q` or a `Q`: a sequence never crosses one (ISO 32000-1,
    /// 14.6: marked content and save levels nest). What the element draws
    /// after it goes in a sequence of its own.
    fn save_level(&mut self, c: &mut Content) {
        if self.spans > 0 {
            return;
        }
        self.close_artifact(c);
        if let Some((id, true)) = self.tag {
            c.end_marked_content();
            self.tag = Some((id, false));
        }
    }
}

/// The upright rectangle that `rect` covers once transformed by `m`.
pub(super) fn bounds(m: [f32; 6], rect: Rect) -> Rect {
    let Rect { x, y, w, h } = rect;
    let corners = [(x, y), (x + w, y), (x, y + h), (x + w, y + h)].map(|p| apply(m, p));
    let (mut x0, mut y0, mut x1, mut y1) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
    for (px, py) in corners {
        (x0, y0, x1, y1) = (x0.min(px), y0.min(py), x1.max(px), y1.max(py));
    }
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

/// Opacity quantised to 1/1000: the key of its shared graphics state.
pub(super) fn alpha_key(a: f32) -> u16 {
    (a.clamp(0.0, 1.0) * 1000.0).round() as u16
}

/// The opacity [`alpha_key`] quantised to `key`.
pub(super) fn key_alpha(key: u16) -> f32 {
    f32::from(key) / 1000.0
}

pub(super) fn gs_name(key: u16) -> String {
    format!("A{key}")
}

pub(super) fn image_name(key: ImageKey) -> String {
    format!("Im{key}")
}

/// The name of the `n`th SVG placed with its parts tagged on a page.
pub(super) fn placement_name(n: usize) -> String {
    format!("Ip{n}")
}

pub(super) fn font_name(key: FontKey) -> String {
    format!("F{key}")
}

/// The resource name of Type 3 font `index` (of colour glyphs).
pub(super) fn type3_name(index: u16) -> String {
    format!("C{index}")
}

/// Text ops: one `TJ` per stretch of glyphs on the baseline, with kerning
/// adjustments wherever our positions differ from the font's advances; a
/// glyph further than [`MAX_ADJUST`] from the pen starts a new stretch.
/// With `skip_notdef` (PDF/A, PDF/UA), `.notdef` glyphs are left out and the next
/// glyph keeps its position.
pub(super) fn show_text(
    c: &mut Content,
    t: &TextOp,
    fonts: &FontSet<'_>,
    skip_notdef: bool,
    tagged: bool,
) {
    let font = fonts.get(t.font);
    let scale = font.scale(t.size);
    let size = round_pt(t.size);
    set_fill(c, &t.color);
    c.begin_text();
    c.set_font(Name(font_name(t.font).as_bytes()), size);
    let glyphs = &t.glyphs;
    let silent = |g: &TextGlyph| tagged && g.continues;
    let mut i = 0;
    while i < glyphs.len() {
        let g0 = glyphs[i];
        if skip_notdef && g0.id == 0 {
            i += 1;
            continue;
        }
        c.set_text_matrix([
            1.0,
            0.0,
            0.0,
            -1.0,
            round_pt(t.x + g0.x),
            round_pt(t.y - g0.y_offset),
        ]);
        if g0.y_offset != 0.0 || silent(&g0) {
            if silent(&g0) {
                c.begin_marked_content_with_properties(Name(b"Span"))
                    .properties()
                    .pair(Name(b"ActualText"), Str(b""));
            }
            c.show(Str(&g0.id.to_be_bytes()));
            if silent(&g0) {
                c.end_marked_content();
            }
            i += 1;
            continue;
        }
        let end = glyphs[i..]
            .iter()
            .position(|g| g.y_offset != 0.0 || silent(g))
            .map_or(glyphs.len(), |n| i + n);
        let mut pen = g0.x;
        let mut far = None;
        for (n, g) in glyphs[i..end].iter().enumerate() {
            if skip_notdef && g.id == 0 {
                continue;
            }
            if n > 0 && t.size != 0.0 && ((g.x - pen) * 1000.0 / t.size).abs() > MAX_ADJUST {
                far = Some(i + n);
                break;
            }
            pen = g.x + font.advance(g.id) * scale;
        }
        let end = far.unwrap_or(end);
        let run = glyphs[i..end]
            .iter()
            .filter(|g| !(skip_notdef && g.id == 0));
        let run = run.map(|g| (g.id, g.x, font.advance(g.id) * scale));
        show_kerned(c, g0.x, t.size, round_pt, run);
        i = end;
    }
    c.end_text();
}

/// Shows `glyphs` (id, x, advance, in points) as one `TJ` array, the pen
/// starting at `x`, with an adjustment wherever a glyph is not where the
/// previous one's advance ends (kerning, letter spacing). `em` is the
/// text space unit in points, and `round` rounds the adjustments.
pub(super) fn show_kerned(
    c: &mut Content,
    x: f32,
    em: f32,
    round: fn(f32) -> f32,
    glyphs: impl IntoIterator<Item = (u16, f32, f32)>,
) {
    let mut shown = c.show_positioned();
    let mut items = shown.items();
    let mut buf: Vec<u8> = Vec::new();
    let mut pen = x;
    for (id, x, advance) in glyphs {
        let delta = x - pen;
        if delta.abs() > KERN_EPS && em != 0.0 {
            if !buf.is_empty() {
                items.show(Str(&buf));
                buf.clear();
            }
            items.adjust(round(-delta * 1000.0 / em));
        }
        buf.extend_from_slice(&id.to_be_bytes());
        pen = x + advance;
    }
    if !buf.is_empty() {
        items.show(Str(&buf));
    }
}

/// Fills the current path with `rule`.
pub(super) fn fill(c: &mut Content, rule: FillRule) {
    match rule {
        FillRule::NonZero => c.fill_nonzero(),
        FillRule::EvenOdd => c.fill_even_odd(),
    };
}

/// Intersects the clip with the current path, with `rule`.
pub(super) fn clip(c: &mut Content, rule: FillRule) {
    match rule {
        FillRule::NonZero => c.clip_nonzero(),
        FillRule::EvenOdd => c.clip_even_odd(),
    };
}

pub(super) fn set_fill(c: &mut Content, color: &Color) {
    c.set_fill_rgb(round_pt(color[0]), round_pt(color[1]), round_pt(color[2]));
}

pub(super) fn path(c: &mut Content, segs: &[PathSeg]) {
    for s in segs {
        match *s {
            PathSeg::MoveTo(x, y) => {
                c.move_to(round_pt(x), round_pt(y));
            }
            PathSeg::LineTo(x, y) => {
                c.line_to(round_pt(x), round_pt(y));
            }
            PathSeg::CubicTo(x1, y1, x2, y2, x3, y3) => {
                c.cubic_to(
                    round_pt(x1),
                    round_pt(y1),
                    round_pt(x2),
                    round_pt(y2),
                    round_pt(x3),
                    round_pt(y3),
                );
            }
            PathSeg::Close => {
                c.close_path();
            }
        }
    }
}

/// Serialises one page's display list. Pure function of the page: safe to
/// run per page in parallel.
#[cfg(test)]
pub(crate) fn content_stream(
    page: &PageContent,
    fonts: &FontSet<'_>,
    profile: Profile,
) -> Result<Vec<u8>, InkoxideError> {
    marked_content_stream(page, fonts, profile, None).map(|(bytes, ..)| bytes)
}

/// Whether the span that starts at `ops[start]` holds an SVG with parts
/// tagged: then the span is left out, and so is what it holds besides the
/// image (its alternative text as invisible text), by index in `skip`.
/// The image's parts are read in its own form, which a span around it
/// would hide, and its `Figure` has the text as `/Alt`.
fn unspan(ops: &[Op], start: usize, plan: &Plan, skip: &mut HashSet<usize>) -> bool {
    let mut depth = 0usize;
    let mut parted = false;
    let mut texts = Vec::new();
    for (i, op) in ops.iter().enumerate().skip(start) {
        match op {
            Op::Span { .. } => depth += 1,
            Op::EndSpan => {
                depth -= 1;
                if depth == 0 {
                    if parted {
                        skip.extend(texts);
                        skip.insert(i);
                    }
                    return parted;
                }
            }
            Op::Image { key, .. } if depth == 1 && plan.parted.contains(key) => parted = true,
            Op::InvisibleText(_) if depth == 1 => texts.push(i),
            _ => {}
        }
    }
    false
}

/// A page's content stream, the owner of each MCID, the SVGs placed with
/// their parts tagged, and its gradients and shadows.
type MarkedContent = (Vec<u8>, Vec<StructId>, Vec<Placement>, Effects);

/// [`content_stream`], tagged with `plan`, with the owner of each MCID and
/// the SVGs placed with their parts tagged ([`EncodedPage::placements`]).
pub(crate) fn marked_content_stream(
    page: &PageContent,
    fonts: &FontSet<'_>,
    profile: Profile,
    plan: Option<&Plan>,
) -> Result<MarkedContent, InkoxideError> {
    let mut placements = Vec::new();
    let mut effects = Effects::default();
    let mut c = Content::new();
    let mut marker = plan.map(|plan| Marker {
        plan,
        mcids: Vec::new(),
        tag: None,
        artifact: false,
        band: None,
        resume: None,
        spans: 0,
    });
    c.transform([1.0, 0.0, 0.0, -1.0, 0.0, round_pt(page.height)]);
    let mut unspanned = HashSet::new();
    for (i, op) in page.ops.iter().enumerate() {
        if unspanned.contains(&i) {
            continue;
        }
        if let (Op::Span { .. }, Some(m)) = (op, &marker) {
            if m.figure() && unspan(&page.ops, i, m.plan, &mut unspanned) {
                continue;
            }
        }
        let placed = match (op, &marker) {
            (Op::Image { key, .. }, Some(m)) => m.placed(*key).map(|owner| Placement {
                key: *key,
                owner,
                after: m.mcids.len() as i32,
            }),
            _ => None,
        };
        if let Some(m) = &mut marker {
            match op {
                Op::Image { .. } if placed.is_some() => m.save_level(&mut c),
                Op::Tag(id) => m.tag(&mut c, *id),
                Op::EndTag => m.end_tag(&mut c),
                Op::Decoration => m.decoration(&mut c),
                Op::EndDecoration => m.end_decoration(&mut c),
                Op::Save | Op::Restore => m.save_level(&mut c),
                Op::Span { .. } => {
                    m.draw(&mut c);
                    m.spans += 1;
                }
                Op::EndSpan => m.spans = m.spans.saturating_sub(1),
                Op::Band(band) => m.band(&mut c, *band),
                Op::FillRect { .. }
                | Op::FillPath { .. }
                | Op::StrokePath { .. }
                | Op::Gradient(_)
                | Op::Shadow(_)
                | Op::Text(_)
                | Op::Image { .. }
                | Op::InvisibleText(_)
                | Op::ColorGlyph(_) => m.draw(&mut c),
                Op::Transform(_)
                | Op::ClipRect(_)
                | Op::ClipPath { .. }
                | Op::SetOpacity(_)
                | Op::Link { .. }
                | Op::Field(_)
                | Op::Icon(_)
                | Op::FigureArea { .. } => {}
            }
        }
        match op {
            Op::Save => {
                c.save_state();
            }
            Op::Restore => {
                c.restore_state();
            }
            Op::Transform(m) => {
                c.transform(m.map(|v| round_to(v, 1e5)));
            }
            Op::ClipRect(r) => {
                c.rect(round_pt(r.x), round_pt(r.y), round_pt(r.w), round_pt(r.h));
                c.clip_nonzero();
                c.end_path();
            }
            Op::ClipPath { path: p, rule } => {
                path(&mut c, &p.segs);
                clip(&mut c, *rule);
                c.end_path();
            }
            Op::FillRect { rect, color } => {
                set_fill(&mut c, color);
                c.rect(
                    round_pt(rect.x),
                    round_pt(rect.y),
                    round_pt(rect.w),
                    round_pt(rect.h),
                );
                c.fill_nonzero();
            }
            Op::FillPath {
                path: p,
                color,
                rule,
            } => {
                set_fill(&mut c, color);
                path(&mut c, &p.segs);
                fill(&mut c, *rule);
            }
            Op::StrokePath {
                path: p,
                color,
                width,
                dash,
            } => {
                c.save_state();
                c.set_stroke_rgb(round_pt(color[0]), round_pt(color[1]), round_pt(color[2]));
                c.set_line_width(round_pt(*width));
                if let Some(d) = dash {
                    c.set_dash_pattern(d.pattern.map(round_pt), 0.0);
                    if d.round_cap {
                        c.set_line_cap(LineCapStyle::RoundCap);
                    }
                }
                path(&mut c, &p.segs);
                c.stroke();
                c.restore_state();
            }
            Op::Gradient(g) => {
                let n = effects.gradient(g);
                c.save_state();
                path(&mut c, &g.path.segs);
                c.clip_nonzero();
                c.end_path();
                c.transform([1.0, 0.0, 0.0, 1.0, round_pt(g.rect.x), round_pt(g.rect.y)]);
                if g.fill.translucent() {
                    c.set_parameters(Name(gradient_alpha_name(n).as_bytes()));
                }
                c.transform(g.matrix.map(round_pt));
                c.shading(Name(gradient_name(n).as_bytes()));
                c.restore_state();
            }
            Op::Shadow(s) => {
                let rgb = [0, 1, 2].map(|k| (s.color[k].clamp(0.0, 1.0) * 255.0).round() as u8);
                let n = effects.shadow((s.mask, rgb));
                let r = s.rect;
                c.save_state();
                c.transform([r.w, 0.0, 0.0, -r.h, r.x, r.y + r.h].map(round_pt));
                c.x_object(Name(shadow_name(n).as_bytes()));
                c.restore_state();
            }
            Op::Link { .. }
            | Op::Field(_)
            | Op::Icon(_)
            | Op::Tag(_)
            | Op::EndTag
            | Op::Decoration
            | Op::EndDecoration
            | Op::Band(_)
            | Op::FigureArea { .. } => {}
            Op::SetOpacity(a) => {
                c.set_parameters(Name(gs_name(alpha_key(*a)).as_bytes()));
            }
            Op::Text(t) => show_text(&mut c, t, fonts, profile.skips_notdef(), plan.is_some()),
            Op::Image { key, matrix } => {
                let name = match placed {
                    Some(p) => {
                        placements.push(p);
                        placement_name(placements.len() - 1)
                    }
                    None => image_name(*key),
                };
                c.save_state();
                c.transform(matrix.map(round_pt));
                c.x_object(Name(name.as_bytes()));
                c.restore_state();
            }
            Op::Span { actual_text } => {
                c.begin_marked_content_with_properties(Name(b"Span"))
                    .properties()
                    .pair(Name(b"ActualText"), Str(&out::text_bytes(actual_text)));
            }
            Op::EndSpan => {
                c.end_marked_content();
            }
            Op::InvisibleText(g) => {
                invisible_glyph(&mut c, g, font_name(g.font).as_bytes(), fonts, profile);
            }
            Op::ColorGlyph(g) => {
                c.begin_text();
                c.set_font(Name(type3_name(g.font).as_bytes()), round_pt(g.size));
                c.set_text_matrix([1.0, 0.0, 0.0, -1.0, round_pt(g.x), round_pt(g.y)]);
                c.show(Str(&[g.code]));
                c.end_text();
            }
        }
    }
    let mcids = match marker {
        Some(mut m) => {
            m.close_artifact(&mut c);
            m.end_tag(&mut c);
            m.mcids
        }
        None => Vec::new(),
    };
    Ok((content_bytes(c, profile)?, mcids, placements, effects))
}

/// An invisible glyph (`3 Tr`) in the font named `name`, horizontally
/// scaled (`Tz`) to its width, in its own save level: text state outlives
/// `ET`. Where `profile` bounds real numbers (PDF/A-1), a scaling past the
/// bound is moved into the font size, which draws the same width.
pub(super) fn invisible_glyph(
    c: &mut Content,
    g: &InvisibleGlyph,
    name: &[u8],
    fonts: &FontSet<'_>,
    profile: Profile,
) {
    let font = fonts.get(g.font);
    let advance = font.advance(g.glyph) * font.scale(g.size);
    let mut scaling = 100.0 * g.width / advance;
    if !(scaling.is_finite() && scaling > 0.0) {
        return;
    }
    let mut size = g.size;
    let max = profile.max_real();
    if scaling > max {
        size *= scaling / max;
        scaling = max;
    }
    c.save_state();
    c.begin_text();
    c.set_font(Name(name), round_pt(size));
    c.set_text_rendering_mode(TextRenderingMode::Invisible);
    c.set_horizontal_scaling(round_pt(scaling));
    c.set_text_matrix([1.0, 0.0, 0.0, -1.0, round_pt(g.x), round_pt(g.y)]);
    c.show(Str(&g.glyph.to_be_bytes()));
    c.end_text();
    c.restore_state();
}
