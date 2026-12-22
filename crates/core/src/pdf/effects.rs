//! Gradients and blurred shadows as PDF objects, each written once per
//! document.
//!
//! A gradient is an axial or radial shading, with a second one of its
//! alphas behind a luminosity soft mask when they vary. A shadow is an
//! image of one pixel in its colour, whose soft mask is its alpha: drawn
//! as pixels, since PDF has no blur.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::Arc;

use pdf_writer::types::{FunctionShadingType, MaskType};
use pdf_writer::{Content, Filter, Finish, Name, Rect, Ref};
use rayon::prelude::*;

use super::{content_bytes, deflate, number, EncodedPage, Profile, Writer};
use crate::paint::{FillStop, GradientFill, GradientOp, ShadowMask};
use crate::{flate, InkoxideError};

/// Most pixels of one shadow, and of those of a document together unless
/// they are so many that each has [`FEWEST_PIXELS`].
const MOST_PIXELS: usize = 1 << 19;
const ALL_PIXELS: usize = 1 << 26;
const FEWEST_PIXELS: usize = 1 << 10;

/// The alphas of a gradient over a rectangle, from its top left corner:
/// its width and height, and the gradient's matrix, in 1/1000.
///
/// They are drawn in points, not in lengths of the gradient as the shading
/// is: Quartz rounds the box of a mask to whole units of its space.
#[derive(Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Alphas {
    size: [i64; 2],
    matrix: [i64; 6],
}

pub(crate) type GradientInk = (Arc<GradientFill>, Option<Alphas>);

/// A shadow and its colour, 8 bits a channel.
pub(crate) type ShadowInk = (ShadowMask, [u8; 3]);

/// The gradients and shadows of a page, in the order it names them.
#[derive(Default)]
pub(crate) struct Effects {
    pub gradients: Vec<GradientInk>,
    pub shadows: Vec<ShadowInk>,
    gradient_index: HashMap<GradientInk, usize>,
    shadow_index: HashMap<ShadowInk, usize>,
}

impl Effects {
    pub fn gradient(&mut self, g: &GradientOp) -> usize {
        let q = |v: f32| (f64::from(v) * 1000.0).round() as i64;
        let alphas = g.fill.translucent().then(|| Alphas {
            size: [q(g.rect.w), q(g.rect.h)],
            matrix: g.matrix.map(q),
        });
        let ink = (g.fill.clone(), alphas);
        *self
            .gradient_index
            .entry(ink.clone())
            .or_insert_with(|| push(&mut self.gradients, ink))
    }

    pub fn shadow(&mut self, ink: ShadowInk) -> usize {
        *self
            .shadow_index
            .entry(ink)
            .or_insert_with(|| push(&mut self.shadows, ink))
    }
}

fn push<T>(list: &mut Vec<T>, item: T) -> usize {
    list.push(item);
    list.len() - 1
}

pub(super) fn gradient_name(n: usize) -> String {
    format!("G{n}")
}

/// The graphics state with the alphas of gradient `n`.
pub(super) fn gradient_alpha_name(n: usize) -> String {
    format!("Ga{n}")
}

pub(super) fn shadow_name(n: usize) -> String {
    format!("Sh{n}")
}

/// A gradient written: its shading, and the graphics state with its
/// alphas when they vary.
pub(super) struct GradientRefs {
    pub shading: Ref,
    pub alpha: Option<Ref>,
}

/// The gradients and shadows of a document.
#[derive(Default)]
pub(super) struct EffectRefs {
    pub gradients: BTreeMap<GradientInk, GradientRefs>,
    pub shadows: BTreeMap<ShadowInk, Ref>,
}

pub(super) fn write(
    w: &mut Writer,
    pages: &[EncodedPage],
    profile: Profile,
    parallel: bool,
) -> Result<EffectRefs, InkoxideError> {
    let mut refs = EffectRefs::default();
    let gradients: BTreeSet<_> = pages.iter().flat_map(|p| &p.effects.gradients).collect();
    for ink in gradients {
        let written = write_gradient(w, ink, profile)?;
        refs.gradients.insert(ink.clone(), written);
    }
    let shadows: BTreeSet<ShadowInk> = pages
        .iter()
        .flat_map(|p| p.effects.shadows.iter().copied())
        .collect();
    if shadows.is_empty() {
        return Ok(refs);
    }
    profile.allow_transparency("a shadow with `blur`")?;
    let mut masks: Vec<ShadowMask> = shadows.iter().map(|s| s.0).collect();
    masks.dedup();
    let most = (ALL_PIXELS / masks.len()).clamp(FEWEST_PIXELS, MOST_PIXELS);
    let draw = |mask: &ShadowMask| {
        let image = blurred(mask, most);
        let data = deflate(&image.alpha, flate::LEVEL)?;
        Ok((*mask, image.width, image.height, data))
    };
    let images: Vec<_> = if parallel {
        masks
            .par_iter()
            .map(draw)
            .collect::<Result<_, InkoxideError>>()?
    } else {
        masks
            .iter()
            .map(draw)
            .collect::<Result<_, InkoxideError>>()?
    };
    let mut written = BTreeMap::new();
    for (mask, width, height, data) in images {
        let id = w.alloc.next();
        w.out.image_xobject(&mut w.pdf, id, &data, |x| {
            x.width(width as i32).height(height as i32);
            x.bits_per_component(8).filter(Filter::FlateDecode);
            if !profile.is_pdf_a() {
                x.interpolate(true);
            }
            x.color_space().device_gray();
        });
        written.insert(mask, id);
    }
    for (mask, rgb) in shadows {
        let id = w.alloc.next();
        w.out.image_xobject(&mut w.pdf, id, &rgb, |x| {
            x.width(1).height(1).bits_per_component(8);
            x.color_space().device_rgb();
            x.s_mask(written[&mask]);
        });
        refs.shadows.insert((mask, rgb), id);
    }
    Ok(refs)
}

fn write_gradient(
    w: &mut Writer,
    (fill, over): &GradientInk,
    profile: Profile,
) -> Result<GradientRefs, InkoxideError> {
    let one = f32::from(FillStop::ONE);
    let unit = |v: u16| f32::from(v) / one;
    let points = |value: fn(&FillStop) -> Vec<u16>| -> Vec<(f32, Vec<f32>)> {
        fill.stops
            .iter()
            .map(|s| (unit(s.offset), value(s).into_iter().map(unit).collect()))
            .collect()
    };
    let shading = write_shading(w, fill.radial, points(|s| s.rgb.to_vec()));
    let Some(over) = over else {
        return Ok(GradientRefs {
            shading,
            alpha: None,
        });
    };
    profile.allow_transparency("a gradient with a colour's alpha below 1")?;
    let alphas = write_shading(w, fill.radial, points(|s| vec![s.alpha]));
    let (form, gs) = (w.alloc.next(), w.alloc.next());
    let points = |v: i64| number((v as f64 / 1000.0) as f32);
    let mut c = Content::new();
    c.transform(over.matrix.map(points));
    c.shading(Name(b"G"));
    let data = content_bytes(c, profile)?;
    w.out.form_xobject(&mut w.pdf, form, &data, |f| {
        let [w, h] = over.size.map(points);
        f.bbox(Rect::new(0.0, 0.0, w, h));
        f.group().transparency().color_space().device_gray();
        f.resources().shadings().pair(Name(b"G"), alphas);
    });
    w.pdf
        .ext_graphics(gs)
        .soft_mask()
        .subtype(MaskType::Luminosity)
        .group(form);
    Ok(GradientRefs {
        shading,
        alpha: Some(gs),
    })
}

/// A shading of `points`, by offset, in gray or RGB: along the x axis from
/// 0 to 1, or out to a circle of radius 1.
fn write_shading(w: &mut Writer, radial: bool, points: Vec<(f32, Vec<f32>)>) -> Ref {
    let gray = points.first().is_some_and(|p| p.1.len() == 1);
    let function = write_stops(w, points);
    let id = w.alloc.next();
    let mut sh = w.pdf.function_shading(id);
    if radial {
        sh.shading_type(FunctionShadingType::Radial);
        sh.coords([0.0, 0.0, 0.0, 0.0, 0.0, 1.0]);
    } else {
        sh.shading_type(FunctionShadingType::Axial);
        sh.coords([0.0, 0.0, 1.0, 0.0]);
    }
    if gray {
        sh.color_space().device_gray();
    } else {
        sh.color_space().device_rgb();
    }
    sh.function(function).extend([true, true]);
    sh.finish();
    id
}

/// The function of the colours of `points` over [0, 1]: `points`, by
/// offset in [0, 1], has one at least.
pub(super) fn write_stops(w: &mut Writer, mut points: Vec<(f32, Vec<f32>)>) -> Ref {
    if points[0].0 > 0.0 {
        points.insert(0, (0.0, points[0].1.clone()));
    }
    let last = points.len() - 1;
    if points[last].0 < 1.0 {
        points.push((1.0, points[last].1.clone()));
    }
    let mut parts = Vec::with_capacity(points.len() - 1);
    for p in points.windows(2) {
        let r = w.alloc.next();
        w.pdf
            .exponential_function(r)
            .domain([0.0, 1.0])
            .c0(p[0].1.iter().copied())
            .c1(p[1].1.iter().copied())
            .n(1.0);
        parts.push(r);
    }
    if let [only] = parts[..] {
        return only;
    }
    let r = w.alloc.next();
    w.pdf
        .stitching_function(r)
        .domain([0.0, 1.0])
        .functions(parts.iter().copied())
        .bounds(points[1..points.len() - 1].iter().map(|p| p.0))
        .encode(parts.iter().flat_map(|_| [0.0, 1.0]));
    r
}

/// The alpha of a shadow, a byte a pixel.
struct Alpha {
    width: usize,
    height: usize,
    alpha: Vec<u8>,
}

/// Coverage of a pixel in full.
const FULL: u32 = 255 << 8;

/// Draws `mask` in at most about `most` pixels: its shape, blurred by three
/// box blurs, which come within 3% of CSS's Gaussian. In integers past the
/// edges of the shape, so every platform draws the same bytes.
fn blurred(mask: &ShadowMask, most: usize) -> Alpha {
    let unit = |v: i32| v as f32 / ShadowMask::UNIT;
    let [w, h] = mask.size.map(|v| unit(v.max(1)));
    let blur = unit(mask.blur);
    let mut pixel = (blur / 5.0).clamp(0.25, 1.0);
    let count = (w / pixel) * (h / pixel);
    if count > most as f32 {
        pixel *= (count / most as f32).sqrt();
    }
    let size = |v: f32| ((v / pixel).round() as usize).clamp(1, most);
    let (width, height) = (size(w), size(h));
    let window = |side: f32, n: usize| {
        let sigma = blur / 2.0 * n as f32 / side;
        (sigma * 1.879_971_2 + 0.5) as usize
    };
    let (dx, dy) = (window(w, width), window(h, height));
    let margin = |d: usize| if mask.outside { 3 * d / 2 + 2 } else { 0 };
    let (mx, my) = (margin(dx), margin(dy));
    let (full_w, full_h) = (width + 2 * mx, height + 2 * my);

    let shape = Shape {
        rect: mask.shape.map(unit),
        radii: mask.radii.map(unit),
        pixel: [w / width as f32, h / height as f32],
    };
    let mut rows = Rows::draw(&shape, (full_w, full_h), (mx, my));
    for d in passes(dx) {
        rows.blur_across(d);
    }
    let mut plane = rows.expand();
    for d in passes(dy) {
        blur_down(&mut plane, full_w, d);
    }

    let mut alpha = Vec::with_capacity(width * height);
    for row in plane.chunks_exact(full_w).skip(my).take(height) {
        alpha.extend(row[mx..mx + width].iter().map(|&v| {
            let v = if mask.outside { FULL - v } else { v };
            ((v + 128) >> 8) as u8
        }));
    }
    Alpha {
        width,
        height,
        alpha,
    }
}

/// The three box blurs of width about `d`: how many pixels each reaches
/// before and after. For an even `d` two of them lean, one each way.
fn passes(d: usize) -> impl Iterator<Item = (usize, usize)> {
    let half = d / 2;
    let all = if d % 2 == 1 {
        [(half, half); 3]
    } else {
        [
            (half, half.saturating_sub(1)),
            (half.saturating_sub(1), half),
            (half, half),
        ]
    };
    all.into_iter().filter(move |_| d > 1)
}

/// A rounded rectangle on a grid of pixels.
struct Shape {
    /// Left, top, width and height, in points.
    rect: [f32; 4],
    radii: [f32; 4],
    /// The size of a pixel, in points.
    pixel: [f32; 2],
}

impl Shape {
    /// How much of the pixel around (`x`, `y`), in points, it covers.
    fn coverage(&self, x: f32, y: f32) -> u32 {
        let [left, top, w, h] = self.rect;
        let (cx, cy) = (x - left - w / 2.0, y - top - h / 2.0);
        let r = match (cx < 0.0, cy < 0.0) {
            (true, true) => self.radii[0],
            (false, true) => self.radii[1],
            (false, false) => self.radii[2],
            (true, false) => self.radii[3],
        };
        let [px, py] = self.pixel;
        let (qx, qy) = (cx.abs() - w / 2.0 + r, cy.abs() - h / 2.0 + r);
        let share = if qx > 0.0 && qy > 0.0 && r > 0.0 {
            (0.5 - ((qx * qx + qy * qy).sqrt() - r) / px.max(py)).clamp(0.0, 1.0)
        } else {
            let along = |q: f32, p: f32| (0.5 - (q - r) / p).clamp(0.0, 1.0);
            along(qx, px) * along(qy, py)
        };
        (share * FULL as f32).round() as u32
    }
}

/// The rows of a plane, those alike held once: all but the few that cross
/// a corner or an edge.
struct Rows {
    width: usize,
    distinct: Vec<u32>,
    /// For each row of the plane, which of `distinct` it is.
    index: Vec<usize>,
}

impl Rows {
    fn draw(shape: &Shape, (width, height): (usize, usize), (mx, my): (usize, usize)) -> Self {
        let [px, py] = shape.pixel;
        let mut distinct: Vec<u32> = Vec::new();
        let mut index = Vec::with_capacity(height);
        let mut row = vec![0; width];
        let [_, top, _, h] = shape.rect;
        let [tl, tr, br, bl] = shape.radii;
        let (above, below) = (tl.max(tr) + py, br.max(bl) + py);
        let mut middle = None;
        for j in 0..height {
            let y = (j as f32 - my as f32 + 0.5) * py;
            let inside = y > top + above && y < top + h - below;
            if let Some(k) = middle.filter(|_| inside) {
                index.push(k);
                continue;
            }
            for (i, v) in row.iter_mut().enumerate() {
                *v = shape.coverage((i as f32 - mx as f32 + 0.5) * px, y);
            }
            let k = distinct.len() / width;
            distinct.extend_from_slice(&row);
            index.push(k);
            if inside {
                middle = Some(k);
            }
        }
        Self {
            width,
            distinct,
            index,
        }
    }

    fn blur_across(&mut self, (before, after): (usize, usize)) {
        let n = (before + after + 1) as u32;
        let mut source = vec![0; self.width];
        for row in self.distinct.chunks_exact_mut(self.width) {
            source.copy_from_slice(row);
            let mut sum: u32 = source.iter().take(after).sum();
            for (i, v) in row.iter_mut().enumerate() {
                sum += source.get(i + after).copied().unwrap_or(0);
                *v = (sum + n / 2) / n;
                if i >= before {
                    sum -= source[i - before];
                }
            }
        }
    }

    fn expand(self) -> Vec<u32> {
        let mut plane = Vec::with_capacity(self.width * self.index.len());
        for &k in &self.index {
            plane.extend_from_slice(&self.distinct[k * self.width..][..self.width]);
        }
        plane
    }
}

/// Blurs the columns of `plane`, a row at a time.
fn blur_down(plane: &mut [u32], width: usize, (before, after): (usize, usize)) {
    let n = (before + after + 1) as u32;
    let source = plane.to_vec();
    let row = |j: usize| source.get(j * width..(j + 1) * width);
    let mut sums = vec![0_u32; width];
    for j in 0..after {
        for (s, v) in sums.iter_mut().zip(row(j).unwrap_or_default()) {
            *s += v;
        }
    }
    for (j, out) in plane.chunks_exact_mut(width).enumerate() {
        for (s, v) in sums.iter_mut().zip(row(j + after).unwrap_or_default()) {
            *s += v;
        }
        for (o, s) in out.iter_mut().zip(&sums) {
            *o = (s + n / 2) / n;
        }
        if j >= before {
            for (s, v) in sums.iter_mut().zip(row(j - before).unwrap_or_default()) {
                *s -= v;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn mask(size: [i32; 2], shape: [i32; 4], blur: i32, outside: bool) -> ShadowMask {
        ShadowMask {
            size,
            shape,
            radii: [0; 4],
            blur,
            outside,
        }
    }

    /// The alpha at (`x`, `y`), in fractions of the image.
    fn at(a: &Alpha, x: f32, y: f32) -> u8 {
        let (i, j) = (x * a.width as f32, y * a.height as f32);
        a.alpha[(j as usize).min(a.height - 1) * a.width + (i as usize).min(a.width - 1)]
    }

    #[test]
    fn a_shadow_is_full_inside_half_at_its_edge_and_gone_at_its_reach() {
        let a = blurred(
            &mask([13_000, 13_000], [1500, 1500, 10_000, 10_000], 1000, false),
            MOST_PIXELS,
        );
        assert_eq!(at(&a, 0.5, 0.5), 255);
        assert!(at(&a, 0.0, 0.5) <= 1);
        let edge = i32::from(at(&a, 1500.0 / 13_000.0, 0.5));
        assert!((edge - 128).abs() < 16, "{edge}");
        let corner = i32::from(at(&a, 1500.0 / 13_000.0, 1500.0 / 13_000.0));
        assert!((corner - 64).abs() < 16, "{corner}");
    }

    #[test]
    fn a_blur_is_close_to_a_gaussian() {
        let a = blurred(
            &mask([52_000, 52_000], [6000, 6000, 40_000, 40_000], 4000, false),
            MOST_PIXELS,
        );
        for (deviations, share) in [(-2.0, 0.0228), (-1.0, 0.1587), (0.0, 0.5), (1.0, 0.8413)] {
            let x = (6000.0 + deviations * 2000.0) / 52_000.0;
            let got = f32::from(at(&a, x, 0.5)) / 255.0;
            assert!((got - share).abs() < 0.03, "{deviations}: {got}");
        }
    }

    #[test]
    fn an_inset_shadow_is_darkest_at_the_edges() {
        let a = blurred(
            &mask([10_000, 10_000], [0, 0, 10_000, 10_000], 1000, true),
            MOST_PIXELS,
        );
        assert_eq!(at(&a, 0.5, 0.5), 0);
        assert!(at(&a, 0.0, 0.5) > 100);
        assert!(at(&a, 0.0, 0.0) > at(&a, 0.0, 0.5));
    }

    #[test]
    fn rows_drawn_once_are_those_drawn_each() {
        let mut m = mask([6000, 9000], [900, 900, 4200, 7200], 600, false);
        m.radii = [800, 0, 300, 1200];
        let a = blurred(&m, MOST_PIXELS);
        m.shape[1] += 1;
        let b = blurred(&m, MOST_PIXELS);
        let most = a
            .alpha
            .iter()
            .zip(&b.alpha)
            .map(|(x, y)| x.abs_diff(*y))
            .max();
        assert!(most <= Some(3), "{most:?}");
    }

    #[test]
    fn many_shadows_stay_within_the_pixels_of_a_document() {
        let large = mask(
            [50_000_000, 50_000_000],
            [0, 0, 50_000_000, 50_000_000],
            25,
            false,
        );
        for most in [FEWEST_PIXELS, MOST_PIXELS] {
            let a = blurred(&large, most);
            assert!(a.alpha.len() <= most + most / 8, "{}", a.alpha.len());
        }
        let long = mask([100_000_000, 1], [0, 0, 100_000_000, 1], 25, false);
        assert!(blurred(&long, FEWEST_PIXELS).alpha.len() <= 2 * FEWEST_PIXELS);
    }
}
