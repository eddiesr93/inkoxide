//! An edge property written as one value renders as the same value on
//! every side.

use inkoxide::{FontStore, ImageStore, InputFormat, RenderOptions, ValidationCode};

fn render(doc: &str) -> Vec<u8> {
    let fonts = FontStore::new();
    let images = ImageStore::new();
    let errors = inkoxide::validate(doc.as_bytes(), InputFormat::Json, &fonts, &images);
    assert!(errors.is_empty(), "{errors:#?}");
    inkoxide::render(
        doc.as_bytes(),
        InputFormat::Json,
        &RenderOptions::default(),
        &fonts,
        &images,
    )
    .unwrap()
}

fn doc(margin: &str, style: &str) -> String {
    format!(
        r##"{{"version":2,"pages":[{{"size":{{"width":300,"height":300}},"margin":{margin},"children":[
             {{"type":"box","style":{{"width":"50%","height":60,"backgroundColor":"#eee",{style}}},"children":[
               {{"type":"box","style":{{"position":"absolute","width":10,"height":10,"backgroundColor":"#f00","inset":{{"top":5,"left":5}}}}}}]}}]}}]}}"##
    )
}

fn sides(v: &str) -> String {
    format!(r#"{{"top":{v},"right":{v},"bottom":{v},"left":{v}}}"#)
}

#[test]
fn one_value_is_every_side() {
    let style = |p: &str, m: &str, w: &str, c: &str| {
        format!(
            r#""padding":{p},"margin":{m},"borderWidth":{w},"borderColor":{c},"borderStyle":"dashed""#
        )
    };
    let objects = render(&doc(
        &sides("20"),
        &style(
            &sides(r#""10%""#),
            &sides("4"),
            &sides("2"),
            &sides(r##""#1e40af""##),
        ),
    ));
    let values = render(&doc("20", &style(r#""10%""#, "4", "2", r##""#1e40af""##)));
    assert_eq!(values, objects);
    let colors = render(&doc(
        "20",
        &style(r#""10%""#, "4", "2", "[0.1176,0.251,0.6863,1]"),
    ));
    let color_objects = render(&doc(
        "20",
        &style(r#""10%""#, "4", "2", &sides("[0.1176,0.251,0.6863,1]")),
    ));
    assert_eq!(colors, color_objects);
}

#[test]
fn one_value_is_checked_as_each_side() {
    let fonts = FontStore::new();
    let images = ImageStore::new();
    for (margin, style, path, code) in [
        ("-1", "", "pages[0].margin.top", ValidationCode::OutOfRange),
        (
            "0",
            r#""padding":-1,"#,
            "pages[0].children[0].style.padding",
            ValidationCode::OutOfRange,
        ),
        (
            "0",
            r#""borderColor":"blue","#,
            "pages[0].children[0].style.borderColor",
            ValidationCode::InvalidValue,
        ),
    ] {
        let d = doc(margin, &format!(r#"{style}"opacity":1"#));
        let errors = inkoxide::validate(d.as_bytes(), InputFormat::Json, &fonts, &images);
        assert!(
            errors
                .iter()
                .any(|e| e.code == code && e.path.starts_with(path)),
            "{margin} {style}: {errors:#?}"
        );
    }
}

#[test]
fn auto_is_one_margin_for_every_side() {
    render(&doc("0", r#""margin":"auto""#));
}
