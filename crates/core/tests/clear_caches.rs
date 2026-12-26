//! `clear_caches` empties the caches renders share (decoded images, font
//! subsets, SVG converted with its text, CMYK JPEGs converted for PDF/A,
//! shaped words),
//! and renders after it give the same bytes as before.

use inkoxide::{FontStore, ImageStore, InputFormat, RenderOptions};

fn fixture(path: &str) -> Vec<u8> {
    std::fs::read(format!(
        "{}/../../fixtures/{path}",
        env!("CARGO_MANIFEST_DIR")
    ))
    .unwrap()
}

/// Text in a subset font, JPEGs and an SVG with text: something in each
/// cache (the CMYK JPEG in PDF/A).
const DOC: &str = r#"{"version":2,"fonts":[{"id":"Inter-Regular","family":"Inter"}],
  "pages":[{"size":{"width":300,"height":300},"children":[
    {"type":"text","runs":[{"text":"Cached and cleared","font":"Inter-Regular","size":12}]},
    {"type":"image","src":"photo","style":{"width":80,"height":60}},
    {"type":"image","src":"cmyk","style":{"width":80,"height":60}},
    {"type":"image","src":"text","style":{"width":120,"height":60}}]}]}"#;

#[test]
fn renders_the_same_after_clearing_the_caches() {
    let mut fonts = FontStore::new();
    fonts
        .register("Inter-Regular", fixture("fonts/Inter-Regular.ttf"))
        .unwrap();
    let mut images = ImageStore::new();
    images.insert("photo", fixture("images/photo.jpg"));
    images.insert("cmyk", fixture("images/photo-cmyk.jpg"));
    images.insert("text", fixture("images/text.svg"));
    let options = RenderOptions::default().with_creation_date("2026-10-08T00:00:00Z");
    for options in [options.clone(), options.with_pdf_a(true)] {
        let render = || {
            inkoxide::render(DOC.as_bytes(), InputFormat::Json, &options, &fonts, &images).unwrap()
        };
        let first = render();
        assert_eq!(render(), first, "a render from the caches");
        inkoxide::clear_caches();
        assert_eq!(render(), first, "a render after clearing them");
        inkoxide::clear_caches();
        inkoxide::clear_caches();
        assert_eq!(render(), first, "a render after clearing them twice");
    }
}

/// Documents with the same font that share words: in another order, in
/// another language, with characters the font lacks, and right to left.
const SHARING: [&str; 5] = [
    r#"{"text":"office affine documentation 12,5"}"#,
    r#"{"text":"documentation affine office hyphenation","hyphenate":true}"#,
    r#"{"text":"office \u4e2d\u6587 documentation","hyphenate":true}"#,
    r#"{"text":"\u05e9\u05dc\u05d5\u05dd office affine"}"#,
    r#"{"text":"affine fi office","fontFeatures":{"liga":0}}"#,
];

#[test]
fn words_another_render_shaped_change_nothing() {
    let mut fonts = FontStore::new();
    for id in ["Inter-Regular", "NotoSans-Regular"] {
        let bytes = fixture(&format!("fonts/{id}.ttf"));
        fonts.register(id, bytes).unwrap();
    }
    let images = ImageStore::new();
    let mut own = inkoxide::HyphenationStore::new();
    own.register("en", br"\patterns{o1f1f 1ta}").unwrap();
    let plain = RenderOptions::default().with_creation_date("2026-10-08T00:00:00Z");
    let patterns = plain.clone().with_hyphenation(own);
    let render = |k: usize| {
        let run =
            SHARING[k % SHARING.len()].replacen('{', r#"{"font":"Inter-Regular","size":12,"#, 1);
        let doc = format!(
            r#"{{"version":2,"fonts":[{{"id":"Inter-Regular","family":"Inter"}}],
              "meta":{{"lang":"en"}},"pages":[{{"size":{{"width":90,"height":300}},
              "children":[{{"type":"text","runs":[{run}]}}]}}]}}"#
        );
        let options = if k < SHARING.len() { &plain } else { &patterns };
        let doc = doc.as_bytes();
        inkoxide::render_report(doc, InputFormat::Json, options, &fonts, &images).unwrap()
    };
    let alone: Vec<_> = (0..2 * SHARING.len())
        .map(|k| {
            inkoxide::clear_caches();
            render(k)
        })
        .collect();
    for first in 0..alone.len() {
        inkoxide::clear_caches();
        for step in 0..alone.len() {
            let k = (first + step * 3) % alone.len();
            assert_eq!(render(k), alone[k], "document {k}, from {first}");
        }
    }
}
