//! The place of a signature: a signature dictionary whose `Contents` are
//! zeros, to be replaced with a CMS signature of the bytes its `ByteRange`
//! covers, all of the file but the `Contents`. The engine holds no keys and
//! signs nothing.

use pdf_writer::{Name, Ref, Str};

use super::Writer;
use crate::error::ValidationError;
use crate::signature::{invalid, Params};
use crate::InkoxideError;

/// Stands in the `ByteRange` for the numbers known once the file is whole:
/// as long as the longest of them.
const UNKNOWN: i32 = i32::MAX;

/// Writes the signature dictionary `r`, never into an object stream and
/// its `Contents` never encrypted (ISO 32000-2, 7.6.2), and keeps where it
/// is for [`reserve`].
pub(super) fn write(w: &mut Writer, r: Ref, p: &Params) {
    let text = |w: &mut Writer, s: &Option<String>| s.as_ref().map(|s| w.out.text(s));
    let entries = [
        (&b"Name"[..], text(w, &p.name)),
        (b"Reason", text(w, &p.reason)),
        (b"Location", text(w, &p.location)),
        (b"ContactInfo", text(w, &p.contact)),
        (
            b"M",
            p.date
                .map(|d| w.out.bytes(super::document::pdf_date(d).as_bytes())),
        ),
    ];
    w.signature = Some(w.pdf.len());
    let mut d = w.pdf.indirect(r).dict();
    d.pair(Name(b"Type"), Name(b"Sig"))
        .pair(Name(b"Filter"), Name(b"Adobe.PPKLite"))
        .pair(Name(b"SubFilter"), Name(b"ETSI.CAdES.detached"));
    d.insert(Name(b"ByteRange"))
        .array()
        .items([0, UNKNOWN, UNKNOWN, UNKNOWN]);
    d.pair(Name(b"Contents"), Str(&vec![0xFF; p.reserve]));
    for (key, value) in &entries {
        if let Some(v) = value {
            d.pair(Name(key), Str(v));
        }
    }
}

/// Puts zeros in the `Contents` of the signature dictionary, the first
/// after `from` in the whole file `pdf`, and in its `ByteRange` where they
/// are.
pub(super) fn reserve(pdf: &mut [u8], from: usize) -> Option<()> {
    let after = |pdf: &[u8], from: usize, what: &[u8]| {
        let i = pdf[from..].windows(what.len()).position(|w| w == what)?;
        Some(from + i + what.len())
    };
    let range = after(pdf, from, b"/ByteRange [")?;
    let range_end = range + pdf[range..].iter().position(|b| *b == b']')?;
    let start = after(pdf, range_end, b"/Contents ")?;
    let end = after(pdf, start, b">")?;
    pdf[start + 1..end - 1].fill(b'0');
    let numbers = format!("0 {start} {end} {}", pdf.len() - end);
    let place = &mut pdf[range..range_end];
    if numbers.len() > place.len() {
        return None;
    }
    place.fill(b' ');
    place[..numbers.len()].copy_from_slice(numbers.as_bytes());
    Some(())
}

/// The error of a `field` option that names no signature field.
pub(super) fn no_field(name: &str) -> InkoxideError {
    let e: ValidationError = invalid(
        ".field",
        format!("the document has no signature field `{name}`"),
    );
    e.into()
}
