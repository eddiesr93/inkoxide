//! The checks of images: their sources, ids, data and placement.

use super::{Checker, MAX_ALT, MAX_NUMBER, MAX_PERCENT};
use crate::error::{ValidationCode as Code, ValidationError};
use crate::images::{ImageBody, ImageCrateDecoder, ImageData};
use crate::schema::{ImageSource, LengthPercent, ObjectPosition, PageSpec, PdfPages};

impl Checker<'_> {
    /// An image's source: an id of the images given (when they are), or
    /// inline `data`; and the page of it, from 1, when it is a PDF.
    pub(super) fn image_source(&mut self, source: &ImageSource, page: u32) {
        if page == 0 {
            self.err(Code::OutOfRange, Some("page"), "pages are numbered from 1");
        }
        match source {
            ImageSource::Ref(id) => self.image_page("src", id, page),
            ImageSource::Inline(inline) => match inline.data() {
                Ok(data) => self.image_data("data", &data.at_page(page), None),
                Err(e) => self.err(Code::InvalidImage, Some("data"), e),
            },
        }
    }

    /// The pages of a PDF in place of `page`, which takes nothing else but
    /// a header, a footer and `debug`.
    pub(super) fn pdf_pages(&mut self, page: &PageSpec, pdf: &PdfPages) {
        let m = page.margin;
        let given = [
            ("size", !page.size.is_missing()),
            ("margin", [m.top, m.right, m.bottom, m.left] != [0.0; 4]),
            ("backgroundColor", page.background_color.is_some()),
            ("headerReserve", page.header_reserve),
            ("footerReserve", page.footer_reserve),
            ("footnoteRule", page.footnote_rule.is_some()),
            ("children", !page.children.is_empty()),
        ];
        for (field, _) in given.iter().filter(|g| g.1) {
            self.err(
                Code::InvalidValue,
                Some(field),
                format!(
                    "`{field}` does not apply to the pages of a PDF: they are as the file has them"
                ),
            );
        }
        self.at("pdf", |c| {
            c.alt(pdf.alt.as_deref());
            if c.profile.ua() && pdf.alt.is_none() {
                c.lacks(
                    "alt",
                    "PDF/UA requires alternative text on the pages of a PDF".into(),
                );
            }
            let (first, last) = (pdf.from.unwrap_or(1), pdf.to.or(pdf.from).unwrap_or(1));
            if first == 0 {
                c.err(Code::OutOfRange, Some("from"), "pages are numbered from 1");
            }
            if pdf.to.is_some_and(|to| to < first) {
                c.err(
                    Code::OutOfRange,
                    Some("to"),
                    "the last page is before the first",
                );
                return;
            }
            c.image_source(&pdf.source, last.max(1));
            let data = match &pdf.source {
                ImageSource::Ref(id) => c.images.and_then(|i| i.get(id)).map(|d| ("src", d)),
                ImageSource::Inline(inline) => inline.data().ok().map(|d| ("data", d)),
            };
            if let Some((field, _)) = data.filter(|(_, d)| !d.is_pdf()) {
                c.err(Code::InvalidImage, Some(field), "the file is not a PDF");
            }
        });
        self.debug(page.debug);
        self.bands(page);
    }

    /// An image's alternative text, at `alt`: at most [`MAX_ALT`]
    /// characters.
    pub(super) fn alt(&mut self, alt: Option<&str>) {
        if alt.is_some_and(|a| a.chars().count() > MAX_ALT) {
            self.err(
                Code::InvalidValue,
                Some("alt"),
                format!("alternative text is at most {MAX_ALT} characters"),
            );
        }
    }

    /// Image `id` at `field`: an id of an image given, when they are.
    pub(super) fn image_ref(&mut self, field: &str, id: &str) {
        self.image_page(field, id, 1);
    }

    /// Page `page` of image `id` at `field`.
    fn image_page(&mut self, field: &str, id: &str, page: u32) {
        if !self.id(Some(field), id) {
            return;
        }
        let Some(images) = self.images else { return };
        let Some(data) = images.get(id) else {
            self.err(
                Code::UnknownImage,
                Some(field),
                format!("image `{id}` was not provided in the render options"),
            );
            return;
        };
        self.image_data(field, &data.at_page(page), Some(id));
    }

    /// An image's bytes must decode: its header first, which is cheap and
    /// tells a too large image apart, then the image itself. The decode is
    /// cached, so the render that follows reuses it.
    pub(super) fn image_data(&mut self, field: &str, data: &ImageData, id: Option<&str>) {
        let message = |e: &dyn std::fmt::Display| match id {
            Some(id) => format!("image `{id}`: {e}"),
            None => e.to_string(),
        };
        if let Err(e) = data.probed() {
            self.err(probe_code(&e), Some(field), message(&e));
            return;
        }
        match data.decoded(&ImageCrateDecoder) {
            Err(e) => self.err(Code::InvalidImage, Some(field), message(&e)),
            Ok(img) if self.doc.fonts.is_empty() && img.has_text() => self.err(
                Code::InvalidImage,
                Some(field),
                message(
                    &"the SVG has text, and the document declares no fonts to draw it with; \
                      declare one in `fonts`",
                ),
            ),
            Ok(img) if self.profile.is_pdf_a() && matches!(img.body, ImageBody::Pdf(_)) => {
                if self.conflict.is_none() {
                    let mut path = self.path.clone();
                    super::push_key(&mut path, field);
                    self.conflict = Some(ValidationError {
                        code: Code::PdfaConflict,
                        path,
                        message: "PDF/A does not allow a page of another PDF, which may not be PDF/A itself".into(),
                    });
                }
            }
            Ok(img) if !self.profile.transparency() && self.conflict.is_none() => {
                let what = *self
                    .image_transparency
                    .entry(data.key())
                    .or_insert_with(|| crate::pdf::image_transparency(&img, self.profile));
                if let Some(what) = what {
                    let image = id.map_or("the image".into(), |id| format!("image `{id}`"));
                    self.transparent(Some(field), &format!("{image} ({what})"));
                }
            }
            Ok(_) => {}
        }
    }

    /// Bounds both axes of an image's `objectPosition` (untrusted input: a
    /// huge percentage times the free space would overflow `f32`).
    pub(super) fn object_position(&mut self, p: &ObjectPosition) {
        self.at("objectPosition", |c| {
            for (i, v) in [p.x, p.y].into_iter().enumerate() {
                c.at_index(i, |c| match v {
                    LengthPercent::Points(v) if !(v.abs() <= MAX_NUMBER) => c.err(
                        Code::OutOfRange,
                        None,
                        format!("points must be within [-{MAX_NUMBER}, {MAX_NUMBER}]"),
                    ),
                    LengthPercent::Percent(f) if !(f.abs() <= MAX_PERCENT) => {
                        let max = MAX_PERCENT * 100.0;
                        c.err(
                            Code::OutOfRange,
                            None,
                            format!("percentages must be within [-{max}%, {max}%]"),
                        );
                    }
                    _ => {}
                });
            }
        });
    }
}

/// The code for an image that failed its header probe.
fn probe_code(e: &crate::images::ProbeError) -> Code {
    match e {
        crate::images::ProbeError::Invalid(_) => Code::InvalidImage,
        crate::images::ProbeError::TooLarge(_) => Code::ImageTooLarge,
    }
}
