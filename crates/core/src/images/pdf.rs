//! PDF files as images: a page is drawn as it is, its text and shapes
//! still text and shapes. This module opens a file and measures its pages;
//! `pdf/embed.rs` copies them.
//!
//! Only `hayro-syntax` reads the file, so an encrypted one is refused (its
//! permissions are the author's to lift), and so is one whose object
//! streams inflate past [`MAX_OBJECTS`], which would fill the memory
//! before a page is read.

use std::io::Read as _;
use std::sync::Arc;

use flate2::read::ZlibDecoder;
use hayro_syntax::page::Rotation;
use hayro_syntax::Pdf;

use super::PT_PER_PX;

/// Most bytes the object and cross-reference streams of a file inflate to.
const MAX_OBJECTS: u64 = 256 << 20;

/// An open PDF file.
pub(crate) struct PdfFile(Pdf);

impl std::fmt::Debug for PdfFile {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "PdfFile({} pages)", self.pages())
    }
}

/// A page of a PDF file.
#[derive(Debug, Clone)]
pub(crate) struct PdfPage {
    pub file: Arc<PdfFile>,
    /// From 0.
    pub index: u32,
}

/// Whether `bytes` start like a PDF file: its header may be after some
/// bytes of something else.
pub(crate) fn is_pdf(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(1024)];
    find(head, b"%PDF-").is_some()
}

impl PdfFile {
    pub fn open(bytes: &Arc<[u8]>) -> Result<Self, String> {
        check_streams(bytes)?;
        match Pdf::new(Arc::new(bytes.clone())) {
            Ok(pdf) if pdf.pages().is_empty() => Err("the PDF has no pages".into()),
            Ok(pdf) => {
                settle(&pdf);
                Ok(Self(pdf))
            }
            Err(hayro_syntax::LoadPdfError::Decryption(_)) => Err(ENCRYPTED.into()),
            Err(hayro_syntax::LoadPdfError::Invalid) => Err("the PDF could not be read".into()),
        }
    }

    pub fn pages(&self) -> u32 {
        self.0.pages().len() as u32
    }

    pub fn pdf(&self) -> &Pdf {
        &self.0
    }

    /// The width and height of page `index` in points, as a viewer shows
    /// it: its crop box, turned by its rotation.
    pub fn page_size(&self, index: u32) -> (f32, f32) {
        let page = &self.0.pages()[index as usize];
        let (w, h) = page.base_dimensions();
        let unit = page.raw().get::<f32>("UserUnit");
        let unit = unit.filter(|u| *u > 0.0 && u.is_finite()).unwrap_or(1.0);
        let edge = |v: f32| (v * unit).clamp(1.0, MAX_EDGE);
        match page.rotation() {
            Rotation::None | Rotation::Flipped => (edge(w), edge(h)),
            Rotation::Horizontal | Rotation::FlippedHorizontal => (edge(h), edge(w)),
        }
    }
}

/// The largest page edge a document may have.
const MAX_EDGE: f32 = crate::validate::rules::MAX_PAGE_EDGE;

impl PdfPage {
    pub fn new(file: Arc<PdfFile>, index: u32) -> Result<Self, String> {
        let pages = file.pages();
        if index >= pages {
            let s = if pages == 1 { "" } else { "s" };
            return Err(format!(
                "the PDF has {pages} page{s}, and page {} is asked for",
                index + 1
            ));
        }
        Ok(Self { file, index })
    }

    /// Its size in CSS pixels, as other images have theirs.
    pub fn size_px(&self) -> (f32, f32) {
        let (w, h) = self.file.page_size(self.index);
        (w / PT_PER_PX, h / PT_PER_PX)
    }
}

/// Reads every object of `pdf` once. The reader mends the object table of a
/// damaged file when it meets the damage, so what a page copies would
/// otherwise depend on what was read before it.
fn settle(pdf: &Pdf) {
    pdf.objects().into_iter().for_each(drop);
}

const ENCRYPTED: &str = "the PDF is encrypted; remove its password first";

fn find(data: &[u8], what: &[u8]) -> Option<usize> {
    let first = what[0];
    let mut from = 0;
    while let Some(i) = data[from..].iter().position(|b| *b == first) {
        if data[from + i..].starts_with(what) {
            return Some(from + i);
        }
        from += i + 1;
    }
    None
}

/// `dict` with the `#xx` of its names decoded.
fn unescaped(dict: &[u8]) -> Vec<u8> {
    let hex = |b: &u8| (*b as char).to_digit(16);
    let mut out = Vec::with_capacity(dict.len());
    let mut i = 0;
    while i < dict.len() {
        let code = (dict[i] == b'#')
            .then(|| Some(dict.get(i + 1).and_then(hex)? * 16 + dict.get(i + 2).and_then(hex)?))
            .flatten();
        out.push(code.map_or(dict[i], |c| c as u8));
        i += if code.is_some() { 3 } else { 1 };
    }
    out
}

/// Refuses an encrypted file, and one whose object and cross-reference
/// streams, which reading it inflates, are too large or not in the form
/// PDF writers give them: deflated once, or not at all.
fn check_streams(data: &[u8]) -> Result<(), String> {
    const KEYWORD: &[u8] = b"stream";
    let mut left = MAX_OBJECTS;
    let mut from = 0;
    loop {
        let at = find(&data[from..], KEYWORD).map(|i| from + i);
        let between = &data[from..at.unwrap_or(data.len())];
        if find(between, b"/").is_some() {
            let dict = unescaped(between);
            if find(&dict, b"/Encrypt").is_some_and(|i| {
                let next = dict.get(i + b"/Encrypt".len());
                next.is_none_or(|b| !b.is_ascii_alphanumeric())
            }) {
                return Err(ENCRYPTED.into());
            }
            let objects = find(&dict, b"/ObjStm").or_else(|| find(&dict, b"/XRef"));
            if let (Some(at), Some(_)) = (at, objects) {
                left = inflated(&dict, &data[at + KEYWORD.len()..], left)?;
            }
        }
        match at {
            Some(at) => from = at + KEYWORD.len(),
            None => return Ok(()),
        }
    }
}

/// What is left of `left` bytes once the stream with dictionary `dict` that
/// `data` starts with is inflated.
fn inflated(dict: &[u8], data: &[u8], left: u64) -> Result<u64, String> {
    let filters = dict.windows(6).filter(|w| w == b"Decode");
    let filters = filters.count() - dict.windows(11).filter(|w| w == b"DecodeParms").count();
    if filters == 0 {
        return Ok(left);
    }
    if filters > 1 || find(dict, b"/FlateDecode").is_none() {
        return Err("the PDF stores its objects in a way that is not supported".into());
    }
    let start = data.iter().take(2).filter(|b| b"\r\n".contains(b)).count();
    let mut plain = ZlibDecoder::new(&data[start..]).take(left + 1);
    let mut buf = [0; 16 << 10];
    let mut read = 0;
    while let Ok(n @ 1..) = plain.read(&mut buf) {
        read += n as u64;
    }
    left.checked_sub(read).ok_or_else(|| {
        format!(
            "the PDF holds more than {} MB of objects",
            MAX_OBJECTS >> 20
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flate::deflate;

    fn error(bytes: &[u8]) -> String {
        PdfFile::open(&bytes.into()).unwrap_err()
    }

    #[test]
    fn what_is_not_a_readable_pdf_is_refused() {
        assert_eq!(error(b"%PDF-1.7\nnothing"), "the PDF could not be read");
        assert_eq!(error(b"%PDF-1.7\ntrailer << /Encrypt 5 0 R >>"), ENCRYPTED);
        assert_eq!(
            error(b"%PDF-1.7\ntrailer << /Encr#79pt 5 0 R >>"),
            ENCRYPTED
        );
    }

    #[test]
    fn object_streams_that_inflate_without_end_are_refused() {
        let mut data = vec![0u8; 1 << 20];
        for _ in 0..2 {
            data = deflate(&data, 9).unwrap();
        }
        let once = deflate(&vec![0u8; (MAX_OBJECTS + 1) as usize], 9).unwrap();
        let file = |filter: &str, data: &[u8]| {
            let mut f =
                format!("%PDF-1.7\n1 0 obj << /Type /Obj#53tm /Filter {filter} >> stream\n")
                    .into_bytes();
            f.extend_from_slice(data);
            f.extend_from_slice(b"\nendstream endobj");
            f
        };
        assert_eq!(
            error(&file("/FlateDecode", &once)),
            "the PDF holds more than 256 MB of objects"
        );
        for filter in ["[/FlateDecode /FlateDecode]", "/LZWDecode"] {
            assert_eq!(
                error(&file(filter, &data)),
                "the PDF stores its objects in a way that is not supported"
            );
        }
    }
}
