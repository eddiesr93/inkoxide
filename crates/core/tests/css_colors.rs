//! Colours given as CSS strings render as the `[r, g, b, a]` arrays they
//! stand for, everywhere the schema takes a colour.

use inkoxide::{FontStore, ImageStore, InputFormat, RenderOptions, ValidationCode};

fn fonts() -> FontStore {
    let mut fonts = FontStore::new();
    fonts
        .register(
            "Inter-Regular",
            std::fs::read(format!(
                "{}/../../fixtures/fonts/Inter-Regular.ttf",
                env!("CARGO_MANIFEST_DIR")
            ))
            .unwrap(),
        )
        .unwrap();
    fonts
}

fn doc(background: &str, box_style: &str, run: &str) -> String {
    let run = if run.is_empty() {
        String::new()
    } else {
        format!(",{run}")
    };
    format!(
        r#"{{"version":2,"fonts":[{{"id":"Inter-Regular","family":"Inter"}}],
           "pages":[{{"size":{{"width":200,"height":200}},"backgroundColor":{background},"children":[
             {{"type":"box","style":{{"width":100,"height":50,"borderWidth":{{"top":2,"right":2,"bottom":2,"left":2}},{box_style}}}}},
             {{"type":"text","runs":[{{"text":"Colour","font":"Inter-Regular","size":12{run}}}]}}]}}]}}"#
    )
}

fn render(doc: &str) -> Vec<u8> {
    let fonts = fonts();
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

#[test]
fn css_strings_render_as_their_arrays() {
    let arrays = render(&doc(
        "[1,1,0.8,1]",
        r#""backgroundColor":[0.2,0.4,0.6,1],"borderColor":{"top":[1,0,0,1],"left":[0,0,1,0.5]}"#,
        r#""color":[0,0.5,0,1],"decoration":"underline","decorationColor":[0.5,0,0.5,1]"#,
    ));
    for (background, bg, top, left, color, decoration) in [
        (
            "#ffc",
            "#336699",
            "#f00",
            "rgb(0 0 255 / 50%)",
            "rgb(0 127.5 0)",
            "rgb(127.5, 0, 127.5)",
        ),
        (
            "\"rgb(100% 100% 80%)\"",
            "rgba(51, 102, 153, 1)",
            "rgb(255 0 0 / 100%)",
            "rgba(0 0 255 / 0.5)",
            "rgb(0% 50% 0%)",
            "rgb(50% 0% 50%)",
        ),
    ] {
        let background = if background.starts_with('"') {
            background.to_string()
        } else {
            format!("\"{background}\"")
        };
        let css = render(&doc(
            &background,
            &format!(r#""backgroundColor":"{bg}","borderColor":{{"top":"{top}","left":"{left}"}}"#),
            &format!(
                r#""color":"{color}","decoration":"underline","decorationColor":"{decoration}""#
            ),
        ));
        assert_eq!(css, arrays, "{bg} {top} {left} {color} {decoration}");
    }
}

#[test]
fn css_values_past_their_range_are_clamped() {
    let clamped = render(&doc("[1,1,1,1]", r#""backgroundColor":[1,0,0,1]"#, ""));
    let past = render(&doc(
        "\"rgb(300 255 1e3)\"",
        r#""backgroundColor":"rgb(400, -20, -1e5, 2)""#,
        "",
    ));
    assert_eq!(past, clamped);
}

#[test]
fn other_strings_are_invalid_values() {
    let fonts = fonts();
    let images = ImageStore::new();
    for bad in [
        "red",
        "#ff",
        "#fffff",
        "#gggggg",
        "rgb(1, 2)",
        "rgb(1 2 3 4)",
        "rgb(1, 2 3)",
        "rgb(1, 2, 3, 4, 5)",
        "RGB(1, 2, 3)",
        "rgb (1, 2, 3)",
        "rgb(inf, 0, 0)",
        "rgb(1e, 0, 0)",
        "hsl(0 100% 50%)",
        "",
    ] {
        let d = doc("[1,1,1,1]", &format!(r#""backgroundColor":"{bad}""#), "");
        let errors = inkoxide::validate(d.as_bytes(), InputFormat::Json, &fonts, &images);
        assert_eq!(
            errors
                .iter()
                .map(|e| (e.code, e.path.as_str()))
                .collect::<Vec<_>>(),
            [(
                ValidationCode::InvalidValue,
                "pages[0].children[0].style.backgroundColor"
            )],
            "{bad}: {errors:#?}"
        );
    }
}
