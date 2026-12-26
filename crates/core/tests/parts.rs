//! What a document needs that a small build leaves out
//! (`cargo test --no-default-features --test parts`): the render fails
//! with `NotLoaded` and names the part, and with the part it succeeds.

use inkoxide::{
    Encryption, FontStore, ImageStore, InkoxideError, InputFormat, PdfALevel, RenderOptions,
};

fn file(path: &str) -> Vec<u8> {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../../fixtures/");
    std::fs::read(format!("{root}{path}")).unwrap()
}

/// Asserts that `result` is a success with `part` built, and a
/// [`InkoxideError::NotLoaded`] that names only it without.
fn assert_needs<T: std::fmt::Debug>(part: &str, built: bool, result: Result<T, InkoxideError>) {
    match result {
        Ok(_) => assert!(built, "`{part}` is not in this build"),
        Err(InkoxideError::NotLoaded(missing)) => {
            assert!(!built, "`{part}` is in this build");
            assert_eq!(missing.parts, [part]);
            assert!(missing.to_string().contains(part), "{missing}");
        }
        Err(e) => panic!("`{part}`: {e}"),
    }
}

fn render(
    font: &str,
    image: Option<&[u8]>,
    options: &RenderOptions,
) -> Result<Vec<u8>, InkoxideError> {
    let mut fonts = FontStore::new();
    fonts.register("f", file(font))?;
    let mut images = ImageStore::new();
    let mut shown = String::new();
    if let Some(bytes) = image {
        images.insert("i", bytes.to_vec());
        shown = r#",{"type":"image","src":"i","style":{"width":20,"height":20}}"#.into();
    }
    let doc = format!(
        r#"{{"version":2,"meta":{{"title":"Parts"}},"fonts":[{{"id":"f","family":"F"}}],"pages":[{{"size":{{"width":200,"height":200}},"children":[
            {{"type":"text","runs":[{{"text":"A","font":"f","size":12}}]}}{shown}]}}]}}"#
    );
    inkoxide::render(doc.as_bytes(), InputFormat::Json, options, &fonts, &images)
}

const INTER: &str = "fonts/Inter-Regular.ttf";

#[test]
fn a_plain_document_needs_no_part() {
    let options = RenderOptions::default();
    for image in [
        "images/logo.png",
        "images/photo.jpg",
        "images/photo-cmyk.jpg",
    ] {
        render(INTER, Some(&file(image)), &options).unwrap();
    }
}

#[test]
fn an_image_names_the_part_that_draws_it() {
    let options = RenderOptions::default();
    for (part, built, image) in [
        ("svg", cfg!(feature = "svg"), "chart.svg"),
        ("pdf-pages", cfg!(feature = "pdf-pages"), "terms.pdf"),
        ("gif", cfg!(feature = "gif"), "anim.gif"),
        ("webp", cfg!(feature = "webp"), "photo-lossy.webp"),
    ] {
        let image = file(&format!("images/{image}"));
        assert_needs(part, built, render(INTER, Some(&image), &options));
    }
}

#[test]
fn a_font_names_the_part_that_reads_it() {
    let options = RenderOptions::default();
    for (part, built, font) in [
        (
            "woff",
            cfg!(feature = "woff"),
            "woff/RobotoMono-Regular.woff",
        ),
        (
            "woff",
            cfg!(feature = "woff"),
            "woff/RobotoMono-Regular.woff2",
        ),
        (
            "color-glyphs",
            cfg!(feature = "color-glyphs"),
            "EmojiTest-COLR.ttf",
        ),
        (
            "variable-fonts",
            cfg!(feature = "variable-fonts"),
            "VarTest-glyf.ttf",
        ),
    ] {
        let font = format!("fonts/{font}");
        assert_needs(part, built, render(&font, None, &options));
    }
}

#[test]
fn an_option_names_the_part_it_needs() {
    let cmyk = file("images/photo-cmyk.jpg");
    let pdf_a = RenderOptions::default().with_pdf_a_level(PdfALevel::A2b);
    let converted = render(INTER, Some(&cmyk), &pdf_a);
    assert_needs("cmyk-to-rgb", cfg!(feature = "cmyk-to-rgb"), converted);

    let secret = Encryption::new().with_user_password("test");
    let encrypted = RenderOptions::default().with_encryption(secret);
    let encrypted = render(INTER, None, &encrypted);
    assert_needs("encryption", cfg!(feature = "encryption"), encrypted);
}
