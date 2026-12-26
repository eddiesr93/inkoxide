//! `embed.rs` in a build without pages of other PDF files.

use pdf_writer::Ref;

use super::out::Out;
use super::Writer;
use crate::images::pdf::PdfPage;
use crate::InkoxideError;

/// What was copied so far: nothing.
#[derive(Default)]
pub(super) struct Embedded {}

/// There is no such page here.
pub(super) fn write_page(_: &mut Writer, page: &PdfPage) -> Result<Ref, InkoxideError> {
    page.size_px();
    Err(InkoxideError::Internal(
        "a PDF page without its part".into(),
    ))
}

impl Embedded {
    #[allow(clippy::unused_self)]
    pub fn write_layers(&self, _: &mut pdf_writer::Dict<'_>, _: &mut Out) {}
}
