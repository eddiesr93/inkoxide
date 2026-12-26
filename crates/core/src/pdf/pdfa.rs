//! PDF/A support: an sRGB output intent, XMP metadata that mirrors the
//! document information dictionary, and a file identifier.

use std::fmt::Write as _;

use crate::date::Timestamp;
use pdf_writer::Limits;

use crate::schema::{Meta, XmpSchema};
use crate::{InkoxideError, PdfALevel, PdfUaPart};

/// Shortest page side PDF/A allows, in points, at every level: PDF/A-1
/// keeps PDF 1.4's implementation limits (ISO 19005-1, 6.1.12), PDF/A-2
/// and -3 state them (ISO 19005-2, 6.1.13). Plain PDF takes any size
/// above 0; the longest side, 14400, holds for every file here.
pub(crate) const MIN_PAGE_EDGE: f32 = 3.0;

/// What a PDF/A-1 file may hold (ISO 19005-1, 6.1.12, table 1), beyond
/// the integer limits and the largest page size every file here keeps
/// (and [`MIN_PAGE_EDGE`]).
pub(crate) mod limits {
    /// Largest magnitude of a real number.
    pub const REAL: f32 = 32_767.0;
    /// Longest string, in bytes.
    pub const STRING: usize = 65_535;
    /// Longest name, in bytes (also ISO 32000-1, Annex C, which PDF/A-2
    /// holds files to).
    pub const NAME: usize = 127;
    /// Most entries in an array.
    pub const ARRAY: usize = 8_191;
    /// Most entries in a dictionary.
    pub const DICT: usize = 4_095;
    /// Deepest nesting of `q` in a content stream.
    pub const NESTING: usize = 28;
}

/// What the output's conformance asks of the writer: plain PDF, or
/// PDF/A, and PDF/UA. Every part of the writer that differs between them asks this.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(crate) struct Profile {
    level: Option<PdfALevel>,
    ua: Option<PdfUaPart>,
    flatten_alpha: bool,
}

impl Profile {
    /// PDF/A at `level`; `None` is plain PDF.
    pub fn new(level: Option<PdfALevel>) -> Self {
        Self {
            level,
            ua: None,
            flatten_alpha: false,
        }
    }

    /// The profile, and PDF/UA of part `ua`.
    #[must_use]
    pub fn with_ua(self, ua: Option<PdfUaPart>) -> Self {
        Self { ua, ..self }
    }

    /// The profile, drawing images with partial alpha on white where
    /// transparency is forbidden with `flatten`.
    #[must_use]
    pub fn with_flatten_alpha(self, flatten: bool) -> Self {
        Self {
            flatten_alpha: flatten,
            ..self
        }
    }

    /// Whether images with partial alpha are drawn on white, without it:
    /// asked for, where transparency is forbidden.
    pub fn flattens_alpha(self) -> bool {
        self.flatten_alpha && !self.transparency()
    }

    /// Writing PDF/UA, of either part.
    pub fn ua(self) -> bool {
        self.ua.is_some()
    }

    /// The part of PDF/UA written.
    pub fn ua_part(self) -> Option<PdfUaPart> {
        self.ua
    }

    /// Writing PDF 2.0: PDF/UA-2.
    pub fn pdf_2(self) -> bool {
        self.ua == Some(PdfUaPart::Ua2)
    }

    /// Writing PDF/A: XMP metadata, an output intent, a file identifier,
    /// annotations that print, no `.notdef` glyphs, no CMYK.
    pub fn is_pdf_a(self) -> bool {
        self.level.is_some()
    }

    /// Whether `.notdef` glyphs are left out of the text drawn, the next
    /// glyph keeping its position: PDF/A and PDF/UA forbid them
    /// (ISO 19005-2, 6.2.11.8; ISO 14289-1, 7.21.8).
    pub fn skips_notdef(self) -> bool {
        self.is_pdf_a() || self.ua()
    }

    /// The PDF/A level written; `None` for plain PDF.
    pub fn level(self) -> Option<PdfALevel> {
        self.level
    }

    /// Writing PDF/A-1b, whose rules differ from the later levels'.
    fn is_1b(self) -> bool {
        self.level == Some(PdfALevel::A1b)
    }

    /// The PDF version in the header, when not pdf-writer's 1.7: PDF/A-1
    /// is based on PDF 1.4, PDF/UA-2 on PDF 2.0.
    pub fn version(self) -> Option<(u8, u8)> {
        if self.pdf_2() {
            return Some((2, 0));
        }
        self.is_1b().then_some((1, 4))
    }

    /// Whether the file may carry scripts (form field actions): not under
    /// PDF/A, at any level, which forbids JavaScript actions and `/AA`
    /// (ISO 19005-1, 6.6.1; 19005-2, 6.6.1). A format keeps its formatted
    /// text and value there.
    pub fn scripts(self) -> bool {
        self.level.is_none()
    }

    /// Font subsets list their CIDs in a `CIDSet` (PDF/A-1).
    pub fn cid_set(self) -> bool {
        self.is_1b()
    }

    /// Whether the file may have object streams, from PDF 1.5: not under
    /// PDF/A-1, based on PDF 1.4 (ISO 19005-1, 6.1.4).
    pub fn object_streams(self) -> bool {
        !self.is_1b()
    }

    /// Whether the output may use transparency: constant alpha, soft
    /// masks, blend modes and transparency groups. PDF/A-1 forbids it.
    pub fn transparency(self) -> bool {
        !self.is_1b()
    }

    /// The largest real number the output may hold.
    pub fn max_real(self) -> f32 {
        if self.is_1b() {
            limits::REAL
        } else {
            super::MAX_NUMBER
        }
    }

    /// The most entries an array may have (PDF/A-1), if limited.
    pub fn max_array(self) -> Option<usize> {
        self.is_1b().then_some(limits::ARRAY)
    }

    /// Checks what was written against the PDF/A-1 [`limits`]: numbers,
    /// strings, names, arrays and dictionaries. A file past them is not
    /// PDF/A-1, so the render fails rather than move or cut what it
    /// draws.
    pub fn check_limits(self, l: &Limits) -> Result<(), InkoxideError> {
        if !self.is_1b() {
            return Ok(());
        }
        let past = |what: String| {
            Err(InkoxideError::Pdf(format!(
                "PDF/A-1b does not allow {what}"
            )))
        };
        self.check_lengths(l.real(), l.str_len(), l.array_len())?;
        if l.name_len() > limits::NAME {
            return past(format!(
                "a name longer than {} bytes, and the document needs {}",
                limits::NAME,
                l.name_len()
            ));
        }
        if l.dict_entries() > limits::DICT {
            return past(format!(
                "a dictionary of more than {} entries, and the document needs {}",
                limits::DICT,
                l.dict_entries()
            ));
        }
        Ok(())
    }

    /// Checks the largest real number, `real`, the length of the longest
    /// string, `string`, and the most entries of an array, `array`, against
    /// the PDF/A-1 [`limits`].
    pub fn check_lengths(
        self,
        real: f32,
        string: usize,
        array: usize,
    ) -> Result<(), InkoxideError> {
        if !self.is_1b() {
            return Ok(());
        }
        if real > limits::REAL {
            return Err(InkoxideError::Pdf(format!(
                "PDF/A-1b does not allow a real number past ±{}, and the document needs {real}",
                limits::REAL
            )));
        }
        if string > limits::STRING {
            return Err(InkoxideError::Pdf(format!(
                "PDF/A-1b does not allow a string longer than {} bytes, and the document needs {string}",
                limits::STRING
            )));
        }
        if array > limits::ARRAY {
            return Err(InkoxideError::Pdf(format!(
                "PDF/A-1b does not allow an array of more than {} entries, and the document needs {array}",
                limits::ARRAY
            )));
        }
        Ok(())
    }

    /// Checks the `q` nesting of content stream `data` against the PDF/A-1
    /// limit.
    pub fn check_nesting(self, data: &[u8]) -> Result<(), InkoxideError> {
        if !self.is_1b() {
            return Ok(());
        }
        let depth = q_depth(data);
        if depth > limits::NESTING {
            return Err(InkoxideError::Pdf(format!(
                "PDF/A-1b does not allow graphics states nested more than {} deep, and the document needs {depth}",
                limits::NESTING
            )));
        }
        Ok(())
    }

    /// `Ok` where transparency is allowed; otherwise the error for `what`,
    /// which needs it. Validation rejects such a document first, with
    /// `PDFA_CONFLICT` and its path; this is the writer's backstop.
    pub fn allow_transparency(self, what: &str) -> Result<(), InkoxideError> {
        if self.transparency() {
            Ok(())
        } else {
            Err(InkoxideError::Pdf(format!(
                "PDF/A-1b does not allow transparency, which {what} needs"
            )))
        }
    }
}

/// The deepest nesting of `q` operators in content stream `data`. Strings,
/// names and comments are skipped: their bytes are not operators.
fn q_depth(data: &[u8]) -> usize {
    let delimiter = |b: u8| b.is_ascii_whitespace() || b"()<>[]{}/%".contains(&b);
    let (mut depth, mut max, mut i) = (0usize, 0usize, 0usize);
    while i < data.len() {
        match data[i] {
            b'(' => {
                let mut open = 0;
                while i < data.len() {
                    match data[i] {
                        b'\\' => i += 1,
                        b'(' => open += 1,
                        b')' => {
                            open -= 1;
                            if open == 0 {
                                break;
                            }
                        }
                        _ => {}
                    }
                    i += 1;
                }
                i += 1;
            }
            b'<' if data.get(i + 1) != Some(&b'<') => {
                while i < data.len() && data[i] != b'>' {
                    i += 1;
                }
                i += 1;
            }
            b'%' => {
                while i < data.len() && data[i] != b'\n' && data[i] != b'\r' {
                    i += 1;
                }
            }
            b'/' => {
                i += 1;
                while i < data.len() && !delimiter(data[i]) {
                    i += 1;
                }
            }
            b if delimiter(b) => i += 1,
            _ => {
                let start = i;
                while i < data.len() && !delimiter(data[i]) {
                    i += 1;
                }
                match &data[start..i] {
                    b"q" => {
                        depth += 1;
                        max = max.max(depth);
                    }
                    b"Q" => depth = depth.saturating_sub(1),
                    _ => {}
                }
            }
        }
    }
    max
}

/// An ICC v2 display profile for sRGB (D50-adapted primaries, the sRGB
/// tone curve sampled at 1024 points). Built here rather than shipped as a
/// binary so its contents are plain to review.
pub(crate) fn srgb_icc() -> Vec<u8> {
    const CURVE_POINTS: usize = 1024;
    let s15 = |v: f64| ((v * 65536.0).round() as i32).to_be_bytes();
    let xyz = |x: f64, y: f64, z: f64| {
        let mut t = b"XYZ \0\0\0\0".to_vec();
        for v in [x, y, z] {
            t.extend(s15(v));
        }
        t
    };
    let mut desc = b"desc\0\0\0\0".to_vec();
    let name = b"sRGB (Inkoxide)\0";
    desc.extend((name.len() as u32).to_be_bytes());
    desc.extend(name);
    desc.extend([0u8; 8]);
    desc.extend([0u8; 3 + 67]);
    let mut cprt = b"text\0\0\0\0".to_vec();
    cprt.extend(b"No copyright, use freely\0");
    let mut curve = b"curv\0\0\0\0".to_vec();
    curve.extend((CURVE_POINTS as u32).to_be_bytes());
    for i in 0..CURVE_POINTS {
        let v = i as f64 / (CURVE_POINTS - 1) as f64;
        let lin = if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        };
        curve.extend(((lin * 65535.0).round() as u16).to_be_bytes());
    }

    let data: [(&[u8; 4], Vec<u8>); 7] = [
        (b"desc", desc),
        (b"cprt", cprt),
        (b"wtpt", xyz(0.9642, 1.0, 0.8249)),
        (b"rXYZ", xyz(0.4361, 0.2225, 0.0139)),
        (b"gXYZ", xyz(0.3851, 0.7169, 0.0971)),
        (b"bXYZ", xyz(0.1431, 0.0606, 0.7141)),
        (b"rTRC", curve),
    ];
    let tag_count = data.len() + 2;
    let mut offset = 128 + 4 + 12 * tag_count;
    let mut table = Vec::new();
    let mut body = Vec::new();
    let mut curve_entry = (0, 0);
    for (sig, d) in &data {
        table.extend(*sig);
        table.extend((offset as u32).to_be_bytes());
        table.extend((d.len() as u32).to_be_bytes());
        if *sig == b"rTRC" {
            curve_entry = (offset, d.len());
        }
        body.extend(d);
        while !body.len().is_multiple_of(4) {
            body.push(0);
        }
        offset = 128 + 4 + 12 * tag_count + body.len();
    }
    for sig in [b"gTRC", b"bTRC"] {
        table.extend(sig);
        table.extend((curve_entry.0 as u32).to_be_bytes());
        table.extend((curve_entry.1 as u32).to_be_bytes());
    }

    let size = 128 + 4 + table.len() + body.len();
    let mut p = Vec::with_capacity(size);
    p.extend((size as u32).to_be_bytes());
    p.extend([0u8; 4]);
    p.extend([2, 0x10, 0, 0]);
    p.extend(b"mntrRGB XYZ ");
    p.extend([0x07, 0xEA, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0]);
    p.extend(b"acsp");
    p.extend([0u8; 4 + 4 + 4 + 4 + 8 + 4]);
    for v in [0.9642, 1.0, 0.8249] {
        p.extend(s15(v));
    }
    p.extend([0u8; 4 + 16 + 28]);
    debug_assert_eq!(p.len(), 128);
    p.extend((tag_count as u32).to_be_bytes());
    p.extend(table);
    p.extend(body);
    p
}

/// The XMP packet for the catalog `/Metadata` stream, at PDF/A `level`
/// and, with `ua`, PDF/UA of that part. Every entry mirrors the information
/// dictionary, as PDF/A requires. The properties of `meta.xmpExtensions`
/// follow, with the PDF/A extension schema that declares them (ISO
/// 19005-2, 6.6.2.3), and that of PDF/UA's identification under PDF/A.
pub(crate) fn xmp(
    meta: &Meta,
    producer: &str,
    created: Option<Timestamp>,
    level: Option<PdfALevel>,
    ua: Option<PdfUaPart>,
) -> Vec<u8> {
    let mut d = String::new();
    let mut prop = |name: &str, value: &str| {
        let _ = writeln!(d, "<{name}>{}</{name}>", escape(value));
    };
    if let Some(level) = level {
        prop("pdfaid:part", &level.part().to_string());
        prop(
            "pdfaid:conformance",
            if level.accessible() { "A" } else { "B" },
        );
    }
    match ua {
        Some(PdfUaPart::Ua1) => prop("pdfuaid:part", "1"),
        Some(PdfUaPart::Ua2) => {
            prop("pdfuaid:part", "2");
            prop("pdfuaid:rev", "2024");
        }
        None => {}
    }
    prop("dc:format", "application/pdf");
    prop("pdf:Producer", producer);
    if let Some(v) = &meta.keywords {
        prop("pdf:Keywords", v);
    }
    if let Some(v) = &meta.creator {
        prop("xmp:CreatorTool", v);
    }
    if let Some(t) = created {
        prop("xmp:CreateDate", &xmp_date(t));
    }
    let alt = |v: &str| {
        format!(
            "<rdf:Alt><rdf:li xml:lang=\"x-default\">{}</rdf:li></rdf:Alt>",
            escape(v)
        )
    };
    if let Some(v) = &meta.title {
        let _ = writeln!(d, "<dc:title>{}</dc:title>", alt(v));
    }
    if let Some(v) = &meta.subject {
        let _ = writeln!(d, "<dc:description>{}</dc:description>", alt(v));
    }
    if let Some(v) = &meta.author {
        let _ = writeln!(
            d,
            "<dc:creator><rdf:Seq><rdf:li>{}</rdf:li></rdf:Seq></dc:creator>",
            escape(v)
        );
    }
    format!(
        "<?xpacket begin=\"\u{FEFF}\" id=\"W5M0MpCehiHzreSzNTczkc9d\"?>\n\
         <x:xmpmeta xmlns:x=\"adobe:ns:meta/\">\n\
         <rdf:RDF xmlns:rdf=\"http://www.w3.org/1999/02/22-rdf-syntax-ns#\">\n\
         <rdf:Description rdf:about=\"\" \
         xmlns:pdfaid=\"http://www.aiim.org/pdfa/ns/id/\" \
         {}xmlns:dc=\"http://purl.org/dc/elements/1.1/\" \
         xmlns:xmp=\"http://ns.adobe.com/xap/1.0/\" \
         xmlns:pdf=\"http://ns.adobe.com/pdf/1.3/\">\n\
         {d}</rdf:Description>\n\
         {}\
         </rdf:RDF>\n\
         </x:xmpmeta>\n\
         <?xpacket end=\"w\"?>",
        if ua.is_some() {
            "xmlns:pdfuaid=\"http://www.aiim.org/pdfua/ns/id/\" "
        } else {
            ""
        },
        extension_descriptions(
            meta.xmp_extensions.as_deref().unwrap_or(&[]),
            ua.is_some() && level.is_some()
        )
    )
    .into_bytes()
}

/// The `rdf:Description`s of `extensions`: the PDF/A extension schema
/// that declares their properties (all Text, external), with PDF/UA's
/// identification schema when `ua`, and each schema's values.
fn extension_descriptions(extensions: &[XmpSchema], ua: bool) -> String {
    if extensions.is_empty() && !ua {
        return String::new();
    }
    let mut d = String::from(
        "<rdf:Description rdf:about=\"\" \
         xmlns:pdfaExtension=\"http://www.aiim.org/pdfa/ns/extension/\" \
         xmlns:pdfaSchema=\"http://www.aiim.org/pdfa/ns/schema#\" \
         xmlns:pdfaProperty=\"http://www.aiim.org/pdfa/ns/property#\">\n\
         <pdfaExtension:schemas><rdf:Bag>\n",
    );
    if ua {
        d.push_str(
            "<rdf:li rdf:parseType=\"Resource\">\n\
             <pdfaSchema:schema>PDF/UA identification schema</pdfaSchema:schema>\n\
             <pdfaSchema:namespaceURI>http://www.aiim.org/pdfua/ns/id/</pdfaSchema:namespaceURI>\n\
             <pdfaSchema:prefix>pdfuaid</pdfaSchema:prefix>\n\
             <pdfaSchema:property><rdf:Seq>\n\
             <rdf:li rdf:parseType=\"Resource\">\n\
             <pdfaProperty:name>part</pdfaProperty:name>\n\
             <pdfaProperty:valueType>Integer</pdfaProperty:valueType>\n\
             <pdfaProperty:category>internal</pdfaProperty:category>\n\
             <pdfaProperty:description>The part of ISO 14289 the file conforms to</pdfaProperty:description>\n\
             </rdf:li>\n\
             </rdf:Seq></pdfaSchema:property>\n\
             </rdf:li>\n",
        );
    }
    for s in extensions {
        let _ = write!(
            d,
            "<rdf:li rdf:parseType=\"Resource\">\n\
             <pdfaSchema:schema>{}</pdfaSchema:schema>\n\
             <pdfaSchema:namespaceURI>{}</pdfaSchema:namespaceURI>\n\
             <pdfaSchema:prefix>{}</pdfaSchema:prefix>\n\
             <pdfaSchema:property><rdf:Seq>\n",
            escape(&s.schema),
            escape(&s.namespace),
            escape(&s.prefix)
        );
        for p in &s.properties {
            let _ = write!(
                d,
                "<rdf:li rdf:parseType=\"Resource\">\n\
                 <pdfaProperty:name>{}</pdfaProperty:name>\n\
                 <pdfaProperty:valueType>Text</pdfaProperty:valueType>\n\
                 <pdfaProperty:category>external</pdfaProperty:category>\n\
                 <pdfaProperty:description>{}</pdfaProperty:description>\n\
                 </rdf:li>\n",
                escape(&p.name),
                escape(&p.description)
            );
        }
        d.push_str("</rdf:Seq></pdfaSchema:property>\n</rdf:li>\n");
    }
    d.push_str("</rdf:Bag></pdfaExtension:schemas>\n</rdf:Description>\n");
    for s in extensions {
        let _ = writeln!(
            d,
            "<rdf:Description rdf:about=\"\" xmlns:{}=\"{}\">",
            escape(&s.prefix),
            escape(&s.namespace)
        );
        for p in &s.properties {
            let (prefix, name) = (escape(&s.prefix), escape(&p.name));
            let _ = writeln!(d, "<{prefix}:{name}>{}</{prefix}:{name}>", escape(&p.value));
        }
        d.push_str("</rdf:Description>\n");
    }
    d
}

/// `2026-01-31T12:00:00+02:00`, the same instant as the info dictionary's
/// `CreationDate`.
fn xmp_date(t: Timestamp) -> String {
    let (d, zone) = (t.local, t.zone(':'));
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{zone}",
        d.year, d.month, d.day, d.hour, d.minute, d.second
    )
}

/// A metadata value as written to both the information dictionary and
/// XMP: control characters (which XML cannot carry, or normalises) become
/// spaces, so the two stay equal.
pub(crate) fn clean(s: &str) -> String {
    s.chars()
        .map(|c| {
            if c.is_control() || c == '\u{FFFE}' || c == '\u{FFFF}' {
                ' '
            } else {
                c
            }
        })
        .collect()
}

/// XML character data of a [`clean`]ed value.
fn escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in clean(s).chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn q_depth_counts_operators_only() {
        assert_eq!(q_depth(b""), 0);
        assert_eq!(q_depth(b"q q Q q\nQ Q"), 2);
        assert_eq!(q_depth(b"q\n1 0 0 1 0 0 cm\nq\nQ\nQ\nq\nQ"), 2);
        assert_eq!(q_depth(b"q (q q \\) q) Tj /q gs <71> Tj % q q\nQ"), 1);
        assert_eq!(q_depth(b"q [(a(q)b) 10 (q)] TJ << /q 1 >> BDC Q"), 1);
        assert_eq!(q_depth(b"Q Q q"), 1);
    }

    #[test]
    fn pdf_a_1_limits() {
        let one_b = Profile::new(Some(PdfALevel::A1b));
        let two_b = Profile::new(Some(PdfALevel::A2b));
        let deep = b"q ".repeat(limits::NESTING + 1);
        assert!(one_b.check_nesting(&deep).is_err());
        assert!(one_b.check_nesting(&deep[2..]).is_ok());
        assert!(two_b.check_nesting(&deep).is_ok());

        let written = |f: &dyn Fn(&mut pdf_writer::Pdf)| {
            let mut pdf = pdf_writer::Pdf::new();
            f(&mut pdf);
            pdf.limits().clone()
        };
        let r = pdf_writer::Ref::new(1);
        let real = written(&|p| {
            p.indirect(r).primitive(32_767.5_f32);
        });
        let string = written(&|p| {
            p.indirect(r)
                .primitive(pdf_writer::Str(&vec![b'a'; limits::STRING + 1]));
        });
        let name = written(&|p| {
            p.indirect(r)
                .primitive(pdf_writer::Name(&[b'a'; limits::NAME + 1]));
        });
        let array = written(&|p| {
            p.indirect(r).array().items(0..=limits::ARRAY as i32);
        });
        let dict = written(&|p| {
            let mut d = p.indirect(r).dict();
            for i in 0..=limits::DICT {
                d.pair(pdf_writer::Name(format!("K{i}").as_bytes()), 0);
            }
        });
        for (what, l) in [
            ("real number", real),
            ("string", string),
            ("name", name),
            ("array", array),
            ("dictionary", dict),
        ] {
            let e = one_b.check_limits(&l).unwrap_err().to_string();
            assert!(
                e.contains(&format!(
                    "does not allow a{} {what}",
                    if what == "array" { "n" } else { "" }
                )),
                "{e}"
            );
            assert!(two_b.check_limits(&l).is_ok());
        }
        let within = written(&|p| {
            p.indirect(r).array().items([32_767.0_f32, -32_767.0]);
        });
        assert!(one_b.check_limits(&within).is_ok());
    }

    #[test]
    fn each_level_asks_its_own_of_the_writer() {
        let plain = Profile::default();
        let [one_b, two_b, three_b] =
            [PdfALevel::A1b, PdfALevel::A2b, PdfALevel::A3b].map(|l| Profile::new(Some(l)));
        assert_eq!(plain.level(), None);
        assert_eq!(three_b.level(), Some(PdfALevel::A3b));
        assert!(!plain.is_pdf_a());
        assert!(plain.scripts());
        for p in [one_b, two_b, three_b] {
            assert!(p.is_pdf_a());
            assert!(!p.scripts());
        }
        assert_eq!(one_b.version(), Some((1, 4)));
        assert!(one_b.cid_set() && !one_b.transparency());
        assert_eq!(one_b.max_real(), limits::REAL);
        assert_eq!(one_b.max_array(), Some(limits::ARRAY));
        for p in [plain, two_b, three_b] {
            assert_eq!(p.version(), None);
            assert!(!p.cid_set() && p.transparency());
            assert_eq!(p.max_real(), super::super::MAX_NUMBER);
            assert_eq!(p.max_array(), None);
        }
    }

    #[test]
    fn pdf_a_and_pdf_ua_leave_notdef_out() {
        assert!(!Profile::default().skips_notdef());
        assert!(Profile::default()
            .with_ua(Some(crate::PdfUaPart::Ua1))
            .skips_notdef());
        assert!(Profile::new(Some(PdfALevel::A2b)).skips_notdef());
    }

    #[test]
    fn xmp_names_the_part() {
        for (level, part) in [
            (PdfALevel::A1b, 1),
            (PdfALevel::A2b, 2),
            (PdfALevel::A3b, 3),
        ] {
            let x = String::from_utf8(xmp(&Meta::default(), "P", None, Some(level), None)).unwrap();
            assert!(
                x.contains(&format!("<pdfaid:part>{part}</pdfaid:part>")),
                "{x}"
            );
            assert!(x.contains("<pdfaid:conformance>B</pdfaid:conformance>"));
        }
    }

    #[test]
    fn icc_layout() {
        let p = srgb_icc();
        assert_eq!(
            u32::from_be_bytes(p[0..4].try_into().unwrap()) as usize,
            p.len()
        );
        assert_eq!(&p[12..24], b"mntrRGB XYZ ");
        assert_eq!(&p[36..40], b"acsp");
        let n = u32::from_be_bytes(p[128..132].try_into().unwrap()) as usize;
        assert_eq!(n, 9);
        for i in 0..n {
            let e = &p[132 + 12 * i..144 + 12 * i];
            let off = u32::from_be_bytes(e[4..8].try_into().unwrap()) as usize;
            let len = u32::from_be_bytes(e[8..12].try_into().unwrap()) as usize;
            assert!(off.is_multiple_of(4) && off + len <= p.len());
        }
    }

    #[test]
    fn xmp_escapes_and_dates() {
        let meta = Meta {
            title: Some("A & <B>".into()),
            ..Default::default()
        };
        let t = Timestamp {
            local: crate::date::LocalDateTime {
                year: 2026,
                month: 3,
                day: 4,
                hour: 5,
                minute: 6,
                second: 7,
            },
            offset_minutes: -150,
        };
        let x = String::from_utf8(xmp(&meta, "P", Some(t), Some(PdfALevel::A2b), None)).unwrap();
        assert!(x.contains(">A &amp; &lt;B&gt;</rdf:li>"), "{x}");
        assert!(x.contains("<xmp:CreateDate>2026-03-04T05:06:07-02:30</xmp:CreateDate>"));
        assert_eq!(
            xmp_date(Timestamp {
                offset_minutes: 0,
                ..t
            }),
            "2026-03-04T05:06:07Z"
        );
        assert_eq!(escape("a\u{1}b\n&"), "a b &amp;");
    }
}
