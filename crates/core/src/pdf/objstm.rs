//! Objects packed into object streams (ISO 32000-1, 7.5.7): pages, links,
//! bookmarks, fonts, and the structure elements and parent tree of tagged
//! output, small dictionaries that compress well together and otherwise
//! cost a line of cross-reference table each. A file with object streams
//! ends in a cross-reference stream (7.5.8), which pdf-writer writes with
//! its own entries only, so the entries of the packed objects are filled
//! in here.

use std::fmt::Write as _;

use pdf_writer::{Chunk, Filter, Name, Pdf, Ref, Settings, XRefFilter};

use super::out::Out;
use super::RefAlloc;
use crate::InkoxideError;

/// Objects per stream: a reader inflates a whole stream to read one.
const PER_STREAM: usize = 128;

/// What ends an object that is not a stream. No string or name holds it:
/// pdf-writer escapes line ends.
const END: &[u8] = b"\nendobj\n";

/// The objects bound for object streams.
pub(super) struct Packed {
    /// Flate level of the streams.
    level: u32,
    /// The objects, none of them a stream.
    pub objects: Chunk,
}

impl Packed {
    pub fn new(level: u32) -> Self {
        Self {
            level,
            objects: Chunk::with_settings(Settings { pretty: false }),
        }
    }

    /// Each object and its value, without `obj` and `endobj`.
    fn values(&self) -> Option<Vec<(Ref, &[u8])>> {
        let mut rest = self.objects.as_bytes();
        let values = self
            .objects
            .refs()
            .map(|r| {
                let head = format!("{} 0 obj\n", r.get());
                let object = rest.strip_prefix(head.as_bytes())?;
                let end = object.windows(END.len()).position(|w| w == END)?;
                rest = &object[end + END.len()..];
                Some((r, &object[..end]))
            })
            .collect();
        values
    }

    /// Writes the object streams into `pdf`, then its cross-reference
    /// stream and trailer.
    pub fn finish(
        self,
        mut pdf: Pdf,
        alloc: &mut RefAlloc,
        out: &mut Out,
    ) -> Result<Vec<u8>, InkoxideError> {
        pdf.merge_limits(self.objects.limits());
        let objects = self.values().ok_or_else(|| {
            InkoxideError::Internal("an object for an object stream is malformed".into())
        })?;
        if objects.is_empty() {
            return Ok(pdf.finish());
        }
        let streams: Vec<(Vec<u8>, usize, usize)> = objects
            .chunks(PER_STREAM)
            .map(|group| {
                let mut head = String::new();
                let mut body = Vec::new();
                for (r, value) in group {
                    let _ = write!(head, "{} {} ", r.get(), body.len());
                    body.extend_from_slice(value);
                    body.push(b'\n');
                }
                let first = head.len();
                let mut data = head.into_bytes();
                data.extend(body);
                (data, first, group.len())
            })
            .collect();
        let compressed = streams
            .iter()
            .map(|(data, ..)| super::deflate(data, self.level))
            .collect::<Result<Vec<_>, _>>()?;
        let refs = streams.len() + 1;
        let largest = i64::from(alloc.0) + refs as i64;
        let long = pdf.len() + compressed.iter().map(Vec::len).sum::<usize>();
        let deflated = i64::try_from(long).unwrap_or(i64::MAX) >= largest;
        let mut entries = vec![None; usize::try_from(largest).unwrap_or(0) + 1];
        for (i, ((data, first, n), packed)) in streams.iter().zip(&compressed).enumerate() {
            let r = alloc.next();
            for (index, (o, _)) in objects[i * PER_STREAM..][..*n].iter().enumerate() {
                entries[o.get() as usize] = Some((r.get(), index as u16));
            }
            let data = if deflated { packed } else { data };
            out.stream(&mut pdf, r, data, |s| {
                s.pair(Name(b"Type"), Name(b"ObjStm"))
                    .pair(Name(b"N"), *n as i32)
                    .pair(Name(b"First"), *first as i32);
                if deflated {
                    s.filter(Filter::FlateDecode);
                }
            });
        }
        let xref = alloc.next();
        let level = self.level;
        let mut failed = None;
        let mut columns = 0;
        let file = pdf.finish_with_xref_stream_and_filter(xref, |raw| {
            let entries = &entries[..=xref.get() as usize];
            let mut raw = raw.to_vec();
            fill_entries(&mut raw, entries);
            columns = raw.len() / entries.len();
            let data = super::deflate(&up_predicted(&raw, columns), level).unwrap_or_else(|e| {
                failed = Some(e);
                Vec::new()
            });
            (data, XRefFilter::Single(Filter::FlateDecode))
        });
        match failed {
            Some(e) => Err(e),
            None => splice_predictor(file, columns)
                .ok_or_else(|| InkoxideError::Internal("no cross-reference stream".into())),
        }
    }
}

/// Makes the entries of `raw`, a cross-reference stream as pdf-writer
/// wrote it (fields 1, n and 2 bytes wide, one entry per object number),
/// those of the packed objects in `packed`: type 2, the stream and the
/// index in it. pdf-writer had them free, so the list of free entries is
/// linked again without them.
fn fill_entries(raw: &mut [u8], packed: &[Option<(i32, u16)>]) {
    let size = raw.len() / packed.len();
    let width = size - 3;
    let put = |entry: &mut [u8], kind: u8, field: u64, last: u16| {
        entry[0] = kind;
        entry[1..=width].copy_from_slice(&field.to_be_bytes()[8 - width..]);
        entry[size - 2..].copy_from_slice(&last.to_be_bytes());
    };
    for (entry, p) in raw.chunks_exact_mut(size).zip(packed) {
        if let &Some((stream, index)) = p {
            put(entry, 2, stream as u64, index);
        }
    }
    let free: Vec<usize> = (0..packed.len()).filter(|&i| raw[i * size] == 0).collect();
    for (k, &i) in free.iter().enumerate() {
        let next = free.get(k + 1).copied().unwrap_or(0);
        let generation = if i == 0 { u16::MAX } else { 0 };
        put(&mut raw[i * size..][..size], 0, next as u64, generation);
    }
}

/// The rows of `raw`, `columns` bytes each, as the PNG predictor Up has
/// them: a byte that names it, then the differences from the row above.
/// Entries go up slowly, so most differences repeat.
fn up_predicted(raw: &[u8], columns: usize) -> Vec<u8> {
    let mut rows = Vec::with_capacity(raw.len() + raw.len() / columns);
    let mut above = vec![0; columns];
    for row in raw.chunks_exact(columns) {
        rows.push(2);
        rows.extend(row.iter().zip(&above).map(|(b, a)| b.wrapping_sub(*a)));
        above.copy_from_slice(row);
    }
    rows
}

/// Tells of [`up_predicted`] in the cross-reference stream of `pdf`, as
/// pdf-writer finished it (pdf-writer 0.15 writes no `DecodeParms` there).
/// It comes last, so no offset moves.
fn splice_predictor(mut pdf: Vec<u8>, columns: usize) -> Option<Vec<u8>> {
    const TYPE: &[u8] = b"/Type /XRef";
    let at = pdf.windows(TYPE.len()).rposition(|w| w == TYPE)? + TYPE.len();
    let parms = format!("\n  /DecodeParms <</Predictor 12/Columns {columns}>>");
    pdf.splice(at..at, parms.into_bytes());
    Some(pdf)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pdf_writer::Str;

    #[test]
    fn predicted_rows_are_differences() {
        let rows = up_predicted(&[1, 0, 15, 1, 0, 40, 1, 1, 2], 3);
        assert_eq!(rows, [2, 1, 0, 15, 2, 0, 0, 25, 2, 0, 1, 218]);
    }

    #[test]
    fn objects_are_split_where_they_end() {
        let mut packed = Packed::new(6);
        packed
            .objects
            .indirect(Ref::new(7))
            .dict()
            .pair(Name(b"A"), Str(b"\nendobj\n\n8 0 obj\n"));
        packed.objects.indirect(Ref::new(9)).primitive(3);
        let values = packed.values().unwrap();
        let value = br"<</A(\nendobj\n\n8 0 obj\n)>>";
        assert_eq!(values, [(Ref::new(7), &value[..]), (Ref::new(9), b"3")]);
    }

    #[test]
    fn packed_entries_point_into_their_stream() {
        let mut raw = vec![
            0, 0, 3, 0xFF, 0xFF, 1, 0, 10, 0, 0, 0, 0, 3, 0, 0, 0, 0, 0, 0, 0, 1, 0, 99, 0, 0,
        ];
        fill_entries(&mut raw, &[None, None, Some((4, 7)), None, None]);
        assert_eq!(
            raw,
            [0, 0, 3, 0xFF, 0xFF, 1, 0, 10, 0, 0, 2, 0, 4, 0, 7, 0, 0, 0, 0, 0, 1, 0, 99, 0, 0,]
        );
    }
}
