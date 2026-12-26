//! `pdf.rs` in a build without pages of other PDF files: there is no
//! [`PdfFile`], and a render that needs one fails before it starts
//! ([`crate::parts::lacking`]).

#![allow(clippy::unnecessary_wraps)]

use std::convert::Infallible;
use std::sync::Arc;

use crate::parts::Part;

/// An open PDF file, which this build cannot make.
#[derive(Debug)]
pub(crate) struct PdfFile(Infallible);

/// A page of a PDF file, which this build cannot make.
#[derive(Debug, Clone)]
pub(crate) struct PdfPage {
    pub file: Arc<PdfFile>,
}

/// Whether `bytes` start like a PDF file, as in a build that reads them.
pub(crate) fn is_pdf(bytes: &[u8]) -> bool {
    let head = &bytes[..bytes.len().min(1024)];
    head.windows(5).any(|w| w == b"%PDF-")
}

impl PdfFile {
    pub fn open(_: &Arc<[u8]>) -> Result<Self, String> {
        Err(Part::PdfPages.missing())
    }

    pub fn pages(&self) -> u32 {
        match self.0 {}
    }

    pub fn page_size(&self, _: u32) -> (f32, f32) {
        match self.0 {}
    }
}

impl PdfPage {
    pub fn new(file: Arc<PdfFile>, _: u32) -> Result<Self, String> {
        Ok(Self { file })
    }

    pub fn size_px(&self) -> (f32, f32) {
        match self.file.0 {}
    }
}
