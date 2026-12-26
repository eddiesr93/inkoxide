//! Images: registry, header probing, decoding into PDF-ready samples, and
//! the per-render set of unique images (deduplicated by content).
//!
//! JPEG is not decoded: its bytes go into the PDF as `DCTDecode` and only
//! its markers are read (a CMYK JPEG in PDF/A output is the exception: it
//! is converted to RGB samples). PNG, GIF (its first frame) and WebP are
//! decoded behind [`ImageDecoder`] and written as Flate-compressed samples
//! plus an optional alpha `SMask`. SVG is parsed into a `usvg` tree, with
//! limits for untrusted input (`svg/`), and written as a vector form
//! `XObject`. A page of a PDF file is copied into one (`pdf.rs`).

pub(crate) mod base64;
mod cache;
mod decode;
#[cfg(feature = "pdf-pages")]
pub(crate) mod pdf;
#[cfg(not(feature = "pdf-pages"))]
#[path = "no_pdf.rs"]
pub(crate) mod pdf;
mod png;
mod probe;
pub(crate) mod svg;
pub(crate) mod svg_text;

#[cfg(test)]
mod tests;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::{Arc, OnceLock};

pub(crate) use decode::{
    DecodedImage, ImageBody, ImageCrateDecoder, ImageDecoder, JpegColor, RawColor,
};
pub(crate) use probe::{probe, ProbeError};

use crate::geom::{Rect, CLIP_EPS};
use crate::layout::{AvailableSpace, Size};
use crate::parts::Part;
use crate::schema::{
    Document, ImageFit, ImageSource, Length, LengthPercent, Node, NodeKind, ObjectPosition,
    PageSpec, Position, Style, TextRun,
};
use crate::InkoxideError;
pub(crate) use cache::CACHE;

/// Largest accepted image, in pixels (decoded-memory guard).
pub(crate) const MAX_PIXELS: u64 = 50_000_000;

/// Points per CSS pixel: images have a 96 dpi intrinsic size.
const PT_PER_PX: f32 = 0.75;

/// Image content as a map key: equal keys hold equal bytes. Keys are
/// hashed by the content's xxh3 alone, and the bytes are compared on a
/// match (unless both keys hold the same bytes in memory), so a hash
/// collision never swaps one image for another.
#[derive(Debug, Clone)]
pub(crate) struct ContentKey<B> {
    hash: u64,
    bytes: B,
}

impl<B: Deref<Target = T>, T: AsRef<[u8]> + ?Sized> ContentKey<B> {
    pub fn new(bytes: B) -> Self {
        let hash = xxhash_rust::xxh3::xxh3_64(bytes.as_ref());
        Self::with_hash(bytes, hash)
    }

    /// A key for `bytes` whose xxh3 is `hash`, already computed.
    pub fn with_hash(bytes: B, hash: u64) -> Self {
        Self { hash, bytes }
    }
}

impl<B: Deref<Target = T>, T: AsRef<[u8]> + ?Sized> PartialEq for ContentKey<B> {
    fn eq(&self, other: &Self) -> bool {
        let (a, b) = (self.bytes.as_ref(), other.bytes.as_ref());
        self.hash == other.hash && (std::ptr::eq(a, b) || a == b)
    }
}

impl<B: Deref<Target = T>, T: AsRef<[u8]> + ?Sized> Eq for ContentKey<B> {}

impl<B> Hash for ContentKey<B> {
    fn hash<H: Hasher>(&self, state: &mut H) {
        state.write_u64(self.hash);
    }
}

/// Encoded image bytes plus lazily decoded, process-lifetime data.
#[derive(Debug)]
pub(crate) struct ImageData {
    pub bytes: Arc<[u8]>,
    pub hash: u64,
    probed: OnceLock<Result<probe::ImageInfo, ProbeError>>,
    decoded: OnceLock<Result<Arc<DecodedImage>, String>>,
    /// The page of a PDF it is, from 0.
    page: u32,
    /// The PDF the bytes are, opened once for all its pages.
    file: Arc<OnceLock<Result<Arc<pdf::PdfFile>, String>>>,
}

impl ImageData {
    pub fn new(bytes: Arc<[u8]>) -> Self {
        let hash = xxhash_rust::xxh3::xxh3_64(&bytes);
        Self {
            bytes,
            hash,
            probed: OnceLock::new(),
            decoded: OnceLock::new(),
            page: 0,
            file: Arc::default(),
        }
    }

    /// Whether the bytes are a PDF file.
    pub fn is_pdf(&self) -> bool {
        pdf::is_pdf(&self.bytes)
    }

    /// The PDF file the bytes are.
    pub fn file(&self) -> Result<Arc<pdf::PdfFile>, String> {
        self.file
            .get_or_init(|| pdf::PdfFile::open(&self.bytes).map(Arc::new))
            .clone()
    }

    /// Page `page` (from 1) of this PDF. Its key is another: the bytes are
    /// the same, and the hash is not.
    pub fn at_page(self: &Arc<Self>, page: u32) -> Arc<Self> {
        let page = page.saturating_sub(1);
        if page == self.page {
            return self.clone();
        }
        Arc::new(Self {
            bytes: self.bytes.clone(),
            hash: self.hash ^ u64::from(page),
            probed: OnceLock::new(),
            decoded: OnceLock::new(),
            page,
            file: self.file.clone(),
        })
    }

    /// The key of these bytes in maps of image content.
    pub fn key(&self) -> ContentKey<Arc<[u8]>> {
        ContentKey::with_hash(self.bytes.clone(), self.hash)
    }

    /// Probes once ([`probe`]); every other use of this image, in this
    /// render or a later one, reuses the result. An SVG has no header:
    /// probing it parses it.
    pub fn probed(&self) -> Result<probe::ImageInfo, ProbeError> {
        self.probed
            .get_or_init(|| {
                if self.is_pdf() {
                    let page = pdf::PdfPage::new(self.file()?, self.page)?;
                    return Ok(probe::ImageInfo::of_pdf(page.size_px()));
                }
                if self.page > 0 {
                    return Err(ProbeError::Invalid("only a PDF has pages".into()));
                }
                probe(&self.bytes)
            })
            .clone()
    }

    /// Decodes once; later renders reuse the result, as do other stores
    /// holding the same bytes (the process-wide cache).
    pub fn decoded(&self, decoder: &dyn ImageDecoder) -> Result<Arc<DecodedImage>, String> {
        self.decoded
            .get_or_init(|| {
                if self.is_pdf() {
                    let page = pdf::PdfPage::new(self.file()?, self.page)?;
                    return Ok(Arc::new(DecodedImage::of_pdf(page)));
                }
                cache::decode(&self.bytes, self.hash, decoder)
            })
            .clone()
    }
}

/// The base64 `data` of an image source (an image node, a background or
/// image run; not to be confused with the schema's `InlineImage`, an image
/// run). It is decoded once, on first
/// use: validation decodes it, and the render that follows reuses the
/// bytes and their decoded image.
#[derive(Debug, Clone)]
pub(crate) struct InlineData {
    b64: String,
    data: OnceLock<Result<Arc<ImageData>, String>>,
}

impl InlineData {
    pub fn new(b64: String) -> Self {
        Self {
            b64,
            data: OnceLock::new(),
        }
    }

    /// The payload `data` was read from, without its base64.
    pub fn of(data: Arc<ImageData>) -> Self {
        Self {
            b64: String::new(),
            data: OnceLock::from(Ok(data)),
        }
    }

    /// The decoded bytes, or why the payload is not base64.
    pub fn data(&self) -> Result<&Arc<ImageData>, &str> {
        self.data
            .get_or_init(|| {
                base64::decode(&self.b64).map(|bytes| Arc::new(ImageData::new(bytes.into())))
            })
            .as_ref()
            .map_err(String::as_str)
    }
}

/// Encoded image bytes (JPEG, PNG, GIF, WebP, SVG or PDF) available to a render, keyed by the id
/// that `image` nodes reference in `src`. Cloning is cheap and clones share
/// decoded data.
#[derive(Debug, Clone, Default)]
pub struct ImageStore {
    images: BTreeMap<String, Arc<ImageData>>,
}

impl ImageStore {
    /// An empty store.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Adds (or replaces) image `id`. Bytes are checked when a document
    /// uses them: [`crate::validate`] reports images that do not decode
    /// (`INVALID_IMAGE`). A JPEG is not decoded, only its structure is
    /// checked, so corrupt compressed data inside a complete JPEG is
    /// embedded as it is.
    pub fn insert(&mut self, id: impl Into<String>, bytes: impl Into<Arc<[u8]>>) {
        self.images
            .insert(id.into(), Arc::new(ImageData::new(bytes.into())));
    }

    /// Removes image `id`; returns whether it was present.
    pub fn remove(&mut self, id: &str) -> bool {
        self.images.remove(id).is_some()
    }

    /// Whether image `id` is present.
    #[must_use]
    pub fn contains(&self, id: &str) -> bool {
        self.images.contains_key(id)
    }

    /// Number of images.
    #[must_use]
    pub fn len(&self) -> usize {
        self.images.len()
    }

    /// Whether the store holds no image.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    pub(crate) fn get(&self, id: &str) -> Option<&Arc<ImageData>> {
        self.images.get(id)
    }

    /// Adds image `id` with `hash` in place of its xxh3: two different
    /// images with one hash.
    #[cfg(test)]
    pub(crate) fn insert_with_hash(&mut self, id: &str, bytes: Vec<u8>, hash: u64) {
        let data = ImageData {
            bytes: bytes.into(),
            hash,
            ..ImageData::new(Arc::from([]))
        };
        self.images.insert(id.into(), Arc::new(data));
    }
}

/// Tells `need` the parts of the engine that showing the images of
/// `document` takes, `pdf_a` when the output is PDF/A.
pub(crate) fn needed(
    document: &Document,
    pdf_a: bool,
    store: &ImageStore,
    need: &mut dyn FnMut(Part),
) {
    let mut look = |data: &ImageData| {
        if data.is_pdf() {
            return need(Part::PdfPages);
        }
        match probe::sniff(&data.bytes) {
            Some(probe::ImageFormat::Svg) => need(Part::Svg),
            Some(probe::ImageFormat::Gif) => need(Part::Gif),
            Some(probe::ImageFormat::WebP) => need(Part::Webp),
            Some(probe::ImageFormat::Jpeg)
                if pdf_a && data.probed().is_ok_and(|i| i.components == 4) =>
            {
                need(Part::CmykToRgb);
            }
            _ => {}
        }
    };
    let mut look_at = |source: &ImageSource| {
        if let Ok(data) = source_data(source, store) {
            look(&data);
        }
    };
    let pdfs = document.pages.iter().filter_map(|p| p.pdf.as_ref());
    pdfs.for_each(|pdf| look_at(&pdf.source));
    each_source(&document.pages, &mut |_, source| look_at(source));
    for id in document.emoji_images.values() {
        if let Some(data) = store.get(id) {
            look(data);
        }
    }
}

/// What shows an image.
#[derive(Clone, Copy)]
enum Shown<'d> {
    Image(&'d Node, u32),
    Background(&'d Node),
    Run(&'d TextRun),
}

/// Calls `f` on each image `pages` show, the PDFs whose pages they are
/// apart.
fn each_source<'d>(pages: &'d [PageSpec], f: &mut dyn FnMut(Shown<'d>, &'d ImageSource)) {
    let mut stack: Vec<&Node> = Vec::new();
    for p in pages {
        stack.extend(p.children.iter());
        stack.extend(p.header.as_deref());
        stack.extend(p.footer.as_deref());
    }
    while let Some(n) = stack.pop() {
        if let Some(bg) = &n.background_image {
            f(Shown::Background(n), &bg.source);
        }
        match &n.kind {
            NodeKind::Image { source, page, .. } => f(Shown::Image(n, *page), source),
            NodeKind::Text { runs } => {
                for r in runs {
                    if let Some(image) = &r.image {
                        f(Shown::Run(r), &image.source);
                    }
                }
                stack.extend(n.footnotes());
            }
            _ => stack.extend(n.children()),
        }
    }
}

/// Puts the pages of each PDF the document asks for in the place of the
/// page that does: each as large as the page is, with it as its content.
/// Assumes the document validated.
pub(crate) fn expand_pdf_pages(
    pages: Vec<PageSpec>,
    store: &ImageStore,
) -> Result<Vec<PageSpec>, InkoxideError> {
    if pages.iter().all(|p| p.pdf.is_none()) {
        return Ok(pages);
    }
    let mut out = Vec::with_capacity(pages.len());
    for page in pages {
        let Some(pdf) = &page.pdf else {
            out.push(page);
            continue;
        };
        let data = source_data(&pdf.source, store)?;
        let file = data.file().map_err(InkoxideError::Image)?;
        let last = pdf.to.unwrap_or(file.pages()).min(file.pages());
        for n in pdf.from.unwrap_or(1)..=last {
            let (width, height) = file.page_size(n - 1);
            let style = Style {
                width: Some(Length::Points(width)),
                height: Some(Length::Points(height)),
                position: Some(Position::Absolute),
                ..Style::default()
            };
            let image = NodeKind::Image {
                source: ImageSource::Inline(InlineData::of(data.clone())),
                page: n,
                fit: ImageFit::Fill,
                object_position: ObjectPosition::CENTER,
                alt: pdf.alt.clone(),
            };
            out.push(PageSpec {
                size: crate::schema::Size { width, height },
                pdf: None,
                children: vec![Node::new(image, style)],
                ..page.clone()
            });
        }
    }
    Ok(out)
}

fn source_data(source: &ImageSource, store: &ImageStore) -> Result<Arc<ImageData>, InkoxideError> {
    match source {
        ImageSource::Ref(id) => store
            .get(id)
            .cloned()
            .ok_or_else(|| InkoxideError::Image(format!("image `{id}` is not registered"))),
        ImageSource::Inline(inline) => inline
            .data()
            .map_err(|e| InkoxideError::Image(format!("inline image: {e}")))
            .cloned(),
    }
}

/// Index of a unique image within one render.
pub(crate) type ImageKey = u32;

/// How an image fills its box: its `fit`, and its `objectPosition` there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ImagePlacement {
    pub fit: ImageFit,
    pub position: ObjectPosition,
}

impl ImagePlacement {
    /// Stretched over the box.
    pub const FILL: Self = Self {
        fit: ImageFit::Fill,
        position: ObjectPosition::CENTER,
    };

    pub fn new(fit: ImageFit, position: ObjectPosition) -> Self {
        Self { fit, position }
    }
}

/// The unique images of one document, decoded, with the image each node
/// shows and the background image each box paints.
pub(crate) struct ImageSet {
    pub images: Vec<Arc<DecodedImage>>,
    /// Image node address → image.
    by_node: HashMap<usize, ImageKey>,
    /// Box address → its background image.
    by_background: HashMap<usize, ImageKey>,
    /// Image run address → its image.
    by_run: HashMap<usize, ImageKey>,
    /// Emoji sequence (without U+FE0F) → its image.
    by_emoji: BTreeMap<String, ImageKey>,
    /// The content of each image of the document → its key.
    by_content: HashMap<ContentKey<Arc<[u8]>>, ImageKey>,
}

fn node_key(n: &Node) -> usize {
    std::ptr::from_ref::<Node>(n) as usize
}

impl ImageSet {
    /// Resolves and decodes every image of the document. Assumes the
    /// document validated (sources exist, headers are sane).
    pub fn load(
        pages: &[PageSpec],
        store: &ImageStore,
        decoder: &dyn ImageDecoder,
    ) -> Result<Self, InkoxideError> {
        let mut found: Vec<(usize, Arc<ImageData>)> = Vec::new();
        let mut backgrounds: Vec<(usize, Arc<ImageData>)> = Vec::new();
        let mut runs: Vec<(usize, Arc<ImageData>)> = Vec::new();
        let mut failed = None;
        each_source(
            pages,
            &mut |shown, source| match source_data(source, store) {
                Ok(data) => match shown {
                    Shown::Image(n, page) => found.push((node_key(n), data.at_page(page))),
                    Shown::Background(n) => backgrounds.push((node_key(n), data)),
                    Shown::Run(r) => runs.push((crate::text::run_key(r), data)),
                },
                Err(e) => failed = Some(failed.take().unwrap_or(e)),
            },
        );
        if let Some(e) = failed {
            return Err(e);
        }

        let mut seen = HashSet::new();
        let mut unique: Vec<&Arc<ImageData>> = Vec::new();
        for (_, d) in found.iter().chain(&backgrounds).chain(&runs) {
            if seen.insert(d.key()) {
                unique.push(d);
            }
        }
        unique.sort_by_key(|d| d.hash);
        let mut key_of: HashMap<ContentKey<Arc<[u8]>>, ImageKey> = HashMap::new();
        let mut images = Vec::with_capacity(unique.len());
        for (i, d) in unique.iter().enumerate() {
            let img = d
                .decoded(decoder)
                .map_err(|e| InkoxideError::Image(e.clone()))?;
            images.push(img);
            key_of.insert(d.key(), i as ImageKey);
        }
        let keys = |found: Vec<(usize, Arc<ImageData>)>| {
            found
                .into_iter()
                .map(|(n, d)| (n, key_of[&d.key()]))
                .collect()
        };
        Ok(Self {
            images,
            by_node: keys(found),
            by_background: keys(backgrounds),
            by_run: keys(runs),
            by_emoji: BTreeMap::new(),
            by_content: key_of,
        })
    }

    /// Adds the images of the document's `emojiImages` (sequence → image
    /// id), each distinct image once, an image the document shows already
    /// included. Assumes the document validated.
    pub fn load_emoji(
        &mut self,
        emoji: &BTreeMap<String, String>,
        store: &ImageStore,
        decoder: &dyn ImageDecoder,
    ) -> Result<(), InkoxideError> {
        for (sequence, id) in emoji {
            let data = store
                .get(id)
                .ok_or_else(|| InkoxideError::Image(format!("image `{id}` is not registered")))?;
            let key = if let Some(&k) = self.by_content.get(&data.key()) {
                k
            } else {
                let img = data
                    .decoded(decoder)
                    .map_err(|e| InkoxideError::Image(e.clone()))?;
                let k = self.add(img);
                self.by_content.insert(data.key(), k);
                k
            };
            self.by_emoji.insert(crate::text::emoji_key(sequence), key);
        }
        Ok(())
    }

    /// Calls `f` on each span of the text of the SVGs, before it is laid
    /// out.
    pub fn svg_spans(&self, f: &mut dyn FnMut(&svg_text::SvgSpan)) {
        for image in &self.images {
            if let ImageBody::Svg {
                text: Some(source), ..
            } = &image.body
            {
                source.spans(f);
            }
        }
    }

    /// Converts the SVGs with text again, each text laid out with this
    /// render's fonts through `shaper` (in image order, so glyph mappings
    /// do not depend on threads). Each becomes this render's own copy, of
    /// the size it has without its text. The SVGs of a render use at most
    /// [`MAX_FEATURE_SETS`] different sets of OpenType features in all, as
    /// the document's text does: each is shaped with plans of its own.
    ///
    /// [`MAX_FEATURE_SETS`]: crate::validate::rules::MAX_FEATURE_SETS
    pub fn lay_out_text<S: crate::text::TextShaper>(
        &mut self,
        shaper: &mut S,
    ) -> Result<(), InkoxideError> {
        use crate::validate::rules::MAX_FEATURE_SETS;
        let mut sets = HashSet::new();
        for image in &self.images {
            if let ImageBody::Svg {
                text: Some(source), ..
            } = &image.body
            {
                source.feature_sets(&mut sets);
            }
        }
        if sets.len() > MAX_FEATURE_SETS {
            return Err(InkoxideError::Image(format!(
                "the text of the document's SVGs uses more than {MAX_FEATURE_SETS} different sets of font features"
            )));
        }
        for image in &mut self.images {
            let ImageBody::Svg {
                built,
                tree,
                text: Some(source),
                view_box,
                parts,
                ..
            } = &image.body
            else {
                continue;
            };
            let (tree, probed) = svg::parse_with_text(source, tree.size(), &mut |t| {
                crate::text::lay_out_svg_text(t, shaper)
            })
            .map_err(InkoxideError::Image)?;
            *image = Arc::new(DecodedImage {
                width: image.width,
                height: image.height,
                orientation: 1,
                body: ImageBody::Svg {
                    built: *built,
                    tree,
                    view_box: *view_box,
                    text: None,
                    probed: Some(Arc::new(probed)),
                    parts: parts.clone(),
                },
            });
        }
        Ok(())
    }

    /// The glyphs the text of this render's SVGs uses, of the fonts
    /// `wanted` picks.
    pub fn svg_text_glyphs(
        &self,
        wanted: impl Fn(crate::fonts::FontKey) -> bool,
    ) -> BTreeMap<crate::fonts::FontKey, BTreeSet<u16>> {
        let mut out: BTreeMap<_, BTreeSet<u16>> = BTreeMap::new();
        for image in &self.images {
            let ImageBody::Svg {
                probed: Some(probed),
                ..
            } = &image.body
            else {
                continue;
            };
            for g in probed.texts.iter().flat_map(|t| &t.glyphs) {
                if wanted(g.font) {
                    out.entry(g.font).or_default().insert(g.id);
                }
            }
        }
        out
    }

    /// The images of the document's image runs, for the shaper.
    pub fn inline_objects(&self) -> crate::text::InlineObjects {
        let source = |&key: &ImageKey| crate::text::ObjectSource {
            key,
            intrinsic: self.intrinsic_of(key),
        };
        let runs = self.by_run.iter().map(|(&r, k)| (r, source(k))).collect();
        let emoji = self
            .by_emoji
            .iter()
            .map(|(s, k)| (s.clone(), source(k)))
            .collect();
        crate::text::InlineObjects::new(runs, emoji)
    }

    /// Adds an image the engine draws of its own accord (a colour
    /// glyph); returns its key.
    pub fn add(&mut self, image: Arc<DecodedImage>) -> ImageKey {
        self.images.push(image);
        (self.images.len() - 1) as ImageKey
    }

    pub fn key(&self, node: &Node) -> Option<ImageKey> {
        self.by_node.get(&node_key(node)).copied()
    }

    /// The image of image run `run`.
    pub fn run_image_key(&self, run: &crate::schema::TextRun) -> Option<ImageKey> {
        self.by_run.get(&crate::text::run_key(run)).copied()
    }

    /// The images of the document's `emojiImages`, each once.
    pub fn emoji_image_keys(&self) -> BTreeSet<ImageKey> {
        self.by_emoji.values().copied().collect()
    }

    /// The background image of box `node`.
    pub fn background_key(&self, node: &Node) -> Option<ImageKey> {
        self.by_background.get(&node_key(node)).copied()
    }

    /// The SVGs with parts tagged output tags on their own.
    pub fn parted(&self) -> BTreeSet<ImageKey> {
        (0..)
            .zip(&self.images)
            .filter(|(_, i)| matches!(&i.body, ImageBody::Svg { parts: Some(_), .. }))
            .map(|(k, _)| k)
            .collect()
    }

    pub fn get(&self, key: ImageKey) -> &DecodedImage {
        &self.images[key as usize]
    }

    /// Intrinsic size in points (96 dpi, after EXIF orientation).
    pub fn intrinsic(&self, node: &Node) -> Option<(f32, f32)> {
        Some(self.intrinsic_of(self.key(node)?))
    }

    /// Intrinsic size of image `key` in points (96 dpi, after EXIF
    /// orientation).
    pub fn intrinsic_of(&self, key: ImageKey) -> (f32, f32) {
        let (w, h) = self.get(key).display_size();
        (w * PT_PER_PX, h * PT_PER_PX)
    }

    /// Size of an image leaf: an explicit dimension wins and the other
    /// follows the aspect ratio; with neither, the intrinsic size scaled
    /// down to fit a definite available width.
    pub fn measure(
        &self,
        node: &Node,
        known: Size<Option<f32>>,
        available: Size<AvailableSpace>,
    ) -> Size<f32> {
        let Some((iw, ih)) = self.intrinsic(node) else {
            return Size::ZERO;
        };
        let ratio = if ih > 0.0 { iw / ih } else { 1.0 };
        let (w, h) = match (known.width, known.height) {
            (Some(w), Some(h)) => (w, h),
            (Some(w), None) => (w, if ratio > 0.0 { w / ratio } else { 0.0 }),
            (None, Some(h)) => (h * ratio, h),
            (None, None) => match available.width {
                AvailableSpace::Definite(aw) if aw < iw && ratio > 0.0 => {
                    let aw = aw.max(0.0);
                    (aw, aw / ratio)
                }
                _ => (iw, ih),
            },
        };
        Size {
            width: w,
            height: h,
        }
    }
}

impl ImageSet {
    /// Paints an image node into its content box according to `fit` and
    /// `objectPosition`, in a span with its alternative text when it has
    /// one (with a space of `fonts` over the box, as an inline image's).
    pub fn paint(
        &self,
        node: &Node,
        geo: &crate::layout::Geometry,
        ctx: &crate::paint::ContentCtx<'_>,
        fonts: &crate::fonts::FontSet<'_>,
        ops: &mut Vec<crate::paint::Op>,
    ) {
        let NodeKind::Image {
            fit,
            object_position,
            alt,
            ..
        } = &node.kind
        else {
            return;
        };
        let Some(key) = self.key(node) else {
            return;
        };
        let Rect {
            x: cx,
            y: cy,
            w: cw,
            h: ch,
        } = geo.content_box();
        let bx = Rect::new(cx + ctx.dx, cy + ctx.shift + ctx.dy, cw, ch);
        let radii = crate::paint::content_radii(&node.style, geo);
        let placement = ImagePlacement::new(*fit, *object_position);
        let draw = |ops: &mut Vec<crate::paint::Op>| self.paint_in(key, bx, placement, &radii, ops);
        let first = ctx.window.is_none_or(|w| w.starts(cy + ctx.shift));
        let alt = alt.as_deref().filter(|_| first && bx.w > 0.0 && bx.h > 0.0);
        let space = crate::paint::SpaceAt {
            font: None,
            size: bx.h,
            at: (bx.x, bx.y + bx.h),
            width: bx.w,
        };
        crate::paint::alt_span(ops, fonts, alt, space, draw);
    }

    /// Paints image `key` into `bx` (page coordinates) as `placement`
    /// says, clipped to `bx` rounded by `radii`.
    pub fn paint_in(
        &self,
        key: ImageKey,
        bx: Rect,
        placement: ImagePlacement,
        radii: &crate::paint::Radii,
        ops: &mut Vec<crate::paint::Op>,
    ) {
        use crate::paint::Op;
        if bx.w <= 0.0 || bx.h <= 0.0 {
            return;
        }
        let img = self.get(key);
        let intrinsic = self.intrinsic_of(key);
        let ImagePlacement { fit, position } = placement;
        let (rect, clip) = match (&img.body, fit) {
            (
                ImageBody::Svg {
                    view_box: Some(vb), ..
                },
                ImageFit::Fill,
            ) => vb.place(intrinsic, bx),
            _ => fit_rect(fit, position, bx, intrinsic),
        };
        ops.push(Op::Save);
        if !crate::paint::is_square(radii) {
            ops.push(Op::ClipPath {
                path: crate::paint::rounded_rect(bx, radii),
                rule: crate::paint::FillRule::NonZero,
            });
        } else if clip {
            ops.push(Op::ClipRect(bx));
        }
        ops.push(Op::Image {
            key,
            matrix: image_matrix(img.orientation, rect),
        });
        ops.push(Op::Restore);
    }
}

/// Placement of an image inside a content box: the drawn rectangle and
/// whether it must be clipped to the box. `fit` sizes the image and
/// `objectPosition` places it; `fill` covers the box and ignores the
/// position.
pub(crate) fn fit_rect(
    fit: ImageFit,
    position: ObjectPosition,
    bx: Rect,
    (iw, ih): (f32, f32),
) -> (Rect, bool) {
    let Rect { x, y, w, h } = bx;
    if iw <= 0.0 || ih <= 0.0 {
        return (bx, false);
    }
    let (dw, dh) = match fit {
        ImageFit::Fill => return (bx, false),
        ImageFit::Contain => {
            let s = (w / iw).min(h / ih);
            (iw * s, ih * s)
        }
        ImageFit::Cover => {
            let s = (w / iw).max(h / ih);
            (iw * s, ih * s)
        }
        ImageFit::None => (iw, ih),
    };
    let (rx, ry) = (place(x, position.x, w - dw), place(y, position.y, h - dh));
    let rect = Rect::new(rx, ry, dw, dh);
    let clip = dw > w + CLIP_EPS || dh > h + CLIP_EPS || rect.overflows(bx);
    (rect, clip)
}

/// Start of an image along one axis: the box's start plus the offset `p`
/// within the free space (box minus image; negative when the image is
/// larger), where a percentage lines up that point of the image with that
/// point of the box. Validation bounds `objectPosition`, so this stays
/// finite for a validated document; should a placement still overflow
/// `f32` (a caller that skipped validation), the image is centred instead, so that `inf` or `NaN` never
/// reaches the content stream, where it would make the PDF invalid.
fn place(start: f32, p: LengthPercent, free: f32) -> f32 {
    [start + p.resolve(free), start + free / 2.0]
        .into_iter()
        .find(|v| v.is_finite())
        .unwrap_or(start)
}

/// Transform mapping the image unit square onto `rect` in layout space
/// (y down), honouring the EXIF orientation (1–8).
pub(crate) fn image_matrix(orientation: u8, rect: Rect) -> [f32; 6] {
    let Rect { x, y, w, h } = rect;
    let (sa, sb, s0, ta, tb, t0) = match orientation {
        2 => (-1.0, 0.0, 1.0, 0.0, 1.0, 0.0),
        3 => (-1.0, 0.0, 1.0, 0.0, -1.0, 1.0),
        4 => (1.0, 0.0, 0.0, 0.0, -1.0, 1.0),
        5 => (0.0, 1.0, 0.0, 1.0, 0.0, 0.0),
        6 => (0.0, -1.0, 1.0, 1.0, 0.0, 0.0),
        7 => (0.0, -1.0, 1.0, -1.0, 0.0, 1.0),
        8 => (0.0, 1.0, 0.0, -1.0, 0.0, 1.0),
        _ => (1.0, 0.0, 0.0, 0.0, 1.0, 0.0),
    };
    [
        w * sa,
        h * ta,
        -w * sb,
        -h * tb,
        x + w * (sb + s0),
        y + h * (tb + t0),
    ]
}

/// Decodes a JPEG, PNG, GIF or WebP embedded in an SVG, through the
/// process-wide cache.
pub(crate) fn decode_embedded(bytes: &[u8]) -> Result<Arc<DecodedImage>, String> {
    ImageData::new(bytes.into()).decoded(&ImageCrateDecoder)
}
