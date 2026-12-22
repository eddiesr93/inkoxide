//! Pages of other PDF files in a document (`embed.rs`).

use hayro_syntax::object::{Dict, Stream};
use hayro_syntax::page::Page;
use hayro_syntax::Pdf;

use crate::{FontStore, ImageStore, InkoxideError, InputFormat, RenderOptions};

/// A PDF file of `objects`, numbered from 1; the first is the catalog.
fn file(objects: &[String]) -> Vec<u8> {
    let mut out = b"%PDF-1.7\n".to_vec();
    let mut at = Vec::new();
    for (i, o) in objects.iter().enumerate() {
        at.push(out.len());
        out.extend(format!("{} 0 obj\n{o}\nendobj\n", i + 1).bytes());
    }
    let xref = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", at.len() + 1).bytes());
    for a in &at {
        out.extend(format!("{a:010} 00000 n \n").bytes());
    }
    let size = at.len() + 1;
    out.extend(format!("trailer << /Size {size} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF").bytes());
    out
}

fn stream(dict: &str, data: &str) -> String {
    format!(
        "<< {dict} /Length {} >> stream\n{data}\nendstream",
        data.len()
    )
}

/// Two pages that share a form: the first in two parts, with layers and
/// annotations; the second on its side.
fn source() -> Vec<u8> {
    file(&[
        "<< /Type /Catalog /Pages 2 0 R /OCProperties << /OCGs [7 0 R 8 0 R] \
         /D << /OFF [8 0 R] >> >> /OpenAction << /S /JavaScript /JS (app.alert\\(1\\)) >> >>"
            .into(),
        "<< /Type /Pages /Kids [3 0 R 4 0 R] /Count 2 /MediaBox [10 20 110 220] \
         /Resources << /XObject << /X 9 0 R >> /Properties << /A 7 0 R /B 8 0 R >> >> >>"
            .into(),
        "<< /Type /Page /Parent 2 0 R /Contents [5 0 R 6 0 R] /Annots [\
         << /Subtype /Widget /Rect [20 30 60 50] /AP << /N << /On 10 0 R /Off 9 0 R >> >> /AS /On >> \
         << /Subtype /Stamp /F 2 /Rect [0 0 9 9] /AP << /N 9 0 R >> >> \
         << /Subtype /Link /Rect [0 0 9 9] /A << /S /URI /URI (https://example.com) >> >> ] >>"
            .into(),
        "<< /Type /Page /Parent 2 0 R /Rotate 90 /Contents 5 0 R >>".into(),
        stream("", "/OC /A BDC /X Do"),
        stream("", "EMC /OC /B BDC /X Do EMC"),
        "<< /Type /OCG /Name (Shown) >>".into(),
        "<< /Type /OCG /Name (Hidden) >>".into(),
        stream(
            "/Type /XObject /Subtype /Form /BBox [0 0 50 50] /StructParents 3 \
             /Metadata 4 0 R /Up 3 0 R /Text (a\\)b)",
            "0 0 50 50 re f",
        ),
        stream("/Subtype /Form /BBox [0 0 10 10]", "0 0 10 10 re f"),
    ])
}

fn render(pages: &str, options: &RenderOptions) -> Result<Vec<u8>, InkoxideError> {
    let mut images = ImageStore::new();
    images.insert("doc", source());
    images.insert(
        "svg",
        b"<svg xmlns=\"http://www.w3.org/2000/svg\"/>".to_vec(),
    );
    let doc = format!(r#"{{"version":2,"pages":[{pages}]}}"#);
    let fonts = FontStore::new();
    crate::render(doc.as_bytes(), InputFormat::Json, options, &fonts, &images)
}

fn open(pages: &str) -> Pdf {
    Pdf::new(render(pages, &RenderOptions::default()).unwrap()).unwrap()
}

/// The one form page `n` shows.
fn form(pdf: &Pdf, n: usize) -> Stream<'_> {
    let forms = &pdf.pages()[n].resources().x_objects;
    assert_eq!(forms.len(), 1);
    let name = forms.keys().next().unwrap();
    forms.get::<Stream<'_>>(name.as_ref()).unwrap()
}

fn forms<'a>(of: &Stream<'a>) -> Dict<'a> {
    let resources = of.dict().get::<Dict<'_>>("Resources").unwrap();
    resources.get("XObject").unwrap()
}

fn text(of: &Stream<'_>) -> String {
    String::from_utf8(of.decoded_data().unwrap().into_owned()).unwrap()
}

/// The table is wrong about the last object, which the page reads last,
/// and the first part of the page is in the file twice: once the reader
/// has mended the table, it takes the second.
#[test]
fn a_damaged_file_gives_the_same_page_each_time() {
    let mut bytes = source();
    let last = bytes.windows(3).rposition(|w| w == b" n ").unwrap() - 16;
    bytes[last..last + 10].copy_from_slice(b"0000000003");
    let xref = bytes.windows(6).position(|w| w == b"\nxref\n").unwrap();
    let again = format!("\n5 0 obj\n{}\nendobj", stream("", "/OC /A BDC"));
    let start = bytes
        .windows(10)
        .rposition(|w| w == b"startxref\n")
        .unwrap()
        + 10;
    let moved = (xref + 1 + again.len()).to_string();
    bytes.splice(start..bytes.len(), format!("{moved}\n%%EOF").into_bytes());
    bytes.splice(xref..xref, again.into_bytes());
    let mut images = ImageStore::new();
    images.insert("doc", bytes);
    let render = || {
        let doc = br#"{"version":2,"pages":[{"pdf":{"src":"doc","to":1}}]}"#;
        let options = RenderOptions::default();
        crate::render(doc, InputFormat::Json, &options, &FontStore::new(), &images).unwrap()
    };
    assert_eq!(render(), render());
}

#[test]
fn the_pages_of_a_pdf_become_pages_of_their_size() {
    let pdf = open(r#"{"pdf":{"src":"doc"}},{"pdf":{"src":"doc","from":2}}"#);
    let sizes: Vec<_> = pdf.pages().iter().map(Page::render_dimensions).collect();
    assert_eq!(sizes, [(100.0, 200.0), (200.0, 100.0), (200.0, 100.0)]);
    assert_eq!(
        form(&pdf, 1).obj_id(),
        form(&pdf, 2).obj_id(),
        "a page is copied once"
    );
    let turned = form(&pdf, 1);
    assert_eq!(text(&turned), "/OC /A BDC /X Do");
    let matrix: [f32; 6] = turned.dict().get("Matrix").unwrap();
    assert_eq!(matrix, [0.0, -0.01, 0.005, 0.0, -0.1, 1.1]);
}

#[test]
fn what_the_annotations_of_a_page_show_is_drawn_into_it() {
    let pdf = open(r#"{"pdf":{"src":"doc","to":1}}"#);
    assert_eq!(pdf.pages().len(), 1);
    let page = form(&pdf, 0);
    assert_eq!(text(&page), "/P Do\nq\n4 0 0 2 20 30 cm\n/A0 Do\nQ");
    let all = forms(&page);
    assert_eq!(all.len(), 2, "a hidden annotation is not shown");
    let content: Stream<'_> = all.get("P").unwrap();
    assert_eq!(
        text(&content),
        "/OC /A BDC /X Do\nEMC /OC /B BDC /X Do EMC\n"
    );
}

/// The objects two pages share are copied once, without what ties them
/// to their file: its structure, metadata, page tree and actions.
#[test]
fn only_what_a_page_shows_is_copied() {
    let bytes = render(r#"{"pdf":{"src":"doc"}}"#, &RenderOptions::default()).unwrap();
    let pdf = Pdf::new(bytes.clone()).unwrap();
    let first = forms(&form(&pdf, 0)).get::<Stream<'_>>("P").unwrap();
    let shared: Stream<'_> = forms(&first).get("X").unwrap();
    let again: Stream<'_> = forms(&form(&pdf, 1)).get("X").unwrap();
    assert_eq!(shared.obj_id(), again.obj_id());
    let keys: Vec<_> = shared
        .dict()
        .entries()
        .map(|(k, _)| k.as_str().to_string())
        .collect();
    assert_eq!(keys, ["BBox", "Length", "Subtype", "Text", "Type", "Up"]);
    assert!(shared.dict().get::<Dict<'_>>("Up").is_none());
    let raw = String::from_utf8_lossy(&bytes);
    for left in ["JavaScript", "example.com", "/Annots", "/StructParents"] {
        assert!(!raw.contains(left), "{left}");
    }
}

#[test]
fn layers_are_as_the_file_opens() {
    let pdf = open(r#"{"pdf":{"src":"doc"}}"#);
    let root: Dict<'_> = pdf.xref().get(pdf.xref().root_id()).unwrap();
    let layers: Dict<'_> = root.get("OCProperties").unwrap();
    let config: Dict<'_> = layers.get("D").unwrap();
    let names = |d: &Dict<'_>, list: &str| -> Vec<Vec<u8>> {
        let list: hayro_syntax::object::Array<'_> = d.get(list).unwrap();
        let of = |g: Dict<'_>| {
            let name: hayro_syntax::object::String<'_> = g.get("Name").unwrap();
            name.to_vec()
        };
        list.iter::<Dict<'_>>().map(of).collect()
    };
    let mut all = names(&layers, "OCGs");
    all.sort();
    assert_eq!(all, [b"Hidden".to_vec(), b"Shown".to_vec()]);
    assert_eq!(names(&config, "OFF"), [b"Hidden".to_vec()]);
}

#[test]
fn a_page_is_an_image() {
    let image = |more: &str| {
        format!(
            r#"{{"size":{{"width":300,"height":300}},"children":[{{"type":"image","src":"doc","style":{{"width":50}}{more}}}]}}"#
        )
    };
    let pdf = open(&format!("{},{}", image(""), image(r#","page":2"#)));
    assert_ne!(form(&pdf, 0).obj_id(), form(&pdf, 1).obj_id());
    let drawn = |n: usize| {
        let page = &pdf.pages()[n];
        String::from_utf8(page.page_stream().unwrap().to_vec()).unwrap()
    };
    assert!(drawn(0).contains("50 0 0 -100 "), "{}", drawn(0));
    assert!(drawn(1).contains("50 0 0 -25 "), "{}", drawn(1));
}

#[test]
fn an_encrypted_document_encrypts_the_copy() {
    let encryption = crate::Encryption::new()
        .with_owner_password("o")
        .with_entropy([7; 32]);
    let options = RenderOptions::default().with_encryption(encryption);
    let bytes = render(r#"{"pdf":{"src":"doc"}}"#, &options).unwrap();
    assert!(!bytes.windows(3).any(|w| w == b"a)b"));
    let pdf = Pdf::new(bytes).unwrap();
    let shared: Stream<'_> = forms(&form(&pdf, 1)).get("X").unwrap();
    assert_eq!(text(&shared), "0 0 50 50 re f");
    let string: hayro_syntax::object::String<'_> = shared.dict().get("Text").unwrap();
    assert_eq!(string.as_bytes(), b"a)b");
}

#[test]
fn what_cannot_be_shown_is_an_error() {
    let size = r#""size":{"width":9,"height":9}"#;
    let error =
        |pages: &str, options: &RenderOptions| render(pages, options).unwrap_err().to_string();
    let plain = RenderOptions::default();
    for (page, want) in [
        ("{}".to_string(), "MISSING_FIELD at pages[0].size"),
        (r#"{"pdf":{}}"#.into(), "MISSING_FIELD at pages[0].pdf"),
        (
            r#"{"pdf":{"src":"svg"}}"#.into(),
            "INVALID_IMAGE at pages[0].pdf.src",
        ),
        (
            r#"{"pdf":{"src":"doc","to":3}}"#.into(),
            "INVALID_IMAGE at pages[0].pdf.src",
        ),
        (
            r#"{"pdf":{"src":"doc","from":0}}"#.into(),
            "OUT_OF_RANGE at pages[0].pdf.from",
        ),
        (
            r#"{"pdf":{"src":"doc","from":2,"to":1}}"#.into(),
            "OUT_OF_RANGE at pages[0].pdf.to",
        ),
        (
            format!(r#"{{"pdf":{{"src":"doc"}},{size}}}"#),
            "INVALID_VALUE at pages[0].size",
        ),
        (
            format!(r#"{{{size},"children":[{{"type":"image","src":"svg","page":2}}]}}"#),
            "INVALID_IMAGE at pages[0].children[0].src",
        ),
        (
            format!(r#"{{{size},"children":[{{"type":"spacer","page":2}}]}}"#),
            "UNKNOWN_FIELD at pages[0].children[0].page",
        ),
    ] {
        let e = error(&page, &plain);
        assert!(e.contains(want), "{page}: {e}");
    }
    let pdf_a = RenderOptions::default().with_pdf_a(true);
    let e = error(r#"{"pdf":{"src":"doc"}}"#, &pdf_a);
    assert!(e.contains("PDFA_CONFLICT at pages[0].pdf.src"), "{e}");
    let ua = RenderOptions::default().with_pdf_ua(true);
    let e = error(r#"{"pdf":{"src":"doc"}}"#, &ua);
    assert!(e.contains("UA_CONFLICT"), "{e}");
}
