use crate::{validate, FontStore, ImageStore, InputFormat, ValidationCode as C, ValidationError};

use crate::test_fixtures::{fixture, inter as fonts};

fn run(doc: &str) -> Vec<ValidationError> {
    let mut images = ImageStore::new();
    images.insert("logo", fixture("images/logo.png"));
    validate(doc.as_bytes(), InputFormat::Json, &fonts(), &images)
}

/// Wraps `children` into a minimal valid document.
fn doc(children: &str) -> String {
    format!(
        r#"{{"version":2,
            "fonts":[{{"id":"Inter-Regular","family":"Inter"}}],
            "pages":[{{"size":{{"width":595,"height":842}},"children":[{children}]}}]}}"#
    )
}

fn one(doc: &str) -> (C, String) {
    let errs = run(doc);
    assert_eq!(errs.len(), 1, "expected exactly one error, got {errs:#?}");
    (errs[0].code, errs[0].path.clone())
}

/// A style reads the same the first time and again, however it is written,
/// and one that is wrong fails at its own path after others were read.
#[test]
fn styles_written_again_read_the_same() {
    let boxes = |style: &str| format!(r#"{{"type":"box","style":{style}}}"#);
    let written = [
        r#"{"padding":{"top":4},"backgroundColor":[1,0,0,1]}"#,
        r##"{ "backgroundColor": "#f00", "padding": {"top": 4.0} }"##,
        r#"{"padding":{"top":5},"backgroundColor":[1,0,0,1]}"#,
    ];
    let children: Vec<_> = written.iter().chain(&written).map(|s| boxes(s)).collect();
    let d = super::parse(doc(&children.join(",")).as_bytes(), InputFormat::Json).unwrap();
    let nodes = &d.pages[0].children;
    assert_eq!(*nodes[0].style, *nodes[1].style);
    assert_ne!(*nodes[0].style, *nodes[2].style);
    for k in 0..3 {
        assert_eq!(*nodes[k].style, *nodes[k + 3].style);
    }

    let wrong = boxes(r#"{"padding":{"top":"x"},"backgroundColor":[1,0,0,1]}"#);
    let (_, path) = one(&doc(&format!("{},{},{wrong}", children[0], children[0])));
    assert_eq!(path, "pages[0].children[2].style.padding.top");
}

#[test]
fn valid_document_has_no_errors() {
    let d = doc(
        r#"{"type":"box","style":{"width":"50%","padding":{"top":4,"left":"10%"},"margin":{"left":"auto"},
             "backgroundColor":[1,0,0,1],"gridTemplateColumns":[100,"1fr","auto"],"gridColumn":{"start":1,"span":2}},
            "children":[
              {"type":"text","style":{"textAlign":"justify","lineHeight":1.4},"runs":[
                 {"text":"Hello","font":"Inter-Regular","size":11},
                 {"kind":"pageNumber","font":"Inter-Regular","size":11}]},
              {"type":"image","src":"logo","objectFit":"contain"},
              {"type":"spacer","style":{"height":10}},
              {"type":"pageBreak"},
              {"type":"table","columns":[{"width":100},{"width":"1fr"},{"width":"auto"}],"headerRows":0,"rows":[
                 {"cells":[{"colSpan":2},{"rowSpan":2}]},
                 {"cells":[{},{"verticalAlign":"middle"}]}]}
            ]}"#,
    );
    assert_eq!(run(&d), vec![]);
}

#[test]
fn parse_error() {
    assert_eq!(one("{\"version\":1,"), (C::ParseError, String::new()));
    assert_eq!(
        one(r#"{"version":2,"pages":[{"size":{"width":1,"height":1}}]} trailing"#),
        (C::ParseError, String::new())
    );
}

#[test]
fn version_1_points_to_the_upgrade_guide() {
    let e = run(r#"{"version":1,"pages":[{"size":{"width":1,"height":1}}]}"#);
    assert_eq!(
        (e[0].code, e[0].path.as_str()),
        (C::UnsupportedVersion, "version")
    );
    assert!(
        e[0].message
            .starts_with("document version 1 needs Inkoxide 1.x")
            && e[0].message.contains("UPGRADING.md#from-1x-to-20"),
        "{}",
        e[0].message
    );
}

#[test]
fn unsupported_version_wins_over_structure() {
    assert_eq!(
        one(r#"{"version":3,"pages":[{"sizes":1}]}"#),
        (C::UnsupportedVersion, "version".into())
    );
    assert_eq!(
        one(r#"{"version":3,"pages":[{"size":{"width":1,"height":1}}]}"#),
        (C::UnsupportedVersion, "version".into())
    );
    let e = run(r#"{"version":2.5,"pages":[]}"#);
    assert_eq!(
        (e[0].code, e[0].path.as_str()),
        (C::UnsupportedVersion, "version")
    );
    assert!(
        e[0].message.starts_with("document version 2.5 is not"),
        "{}",
        e[0].message
    );
    for v in [r#""1""#, "true", "null"] {
        let d = format!(r#"{{"version":{v},"pages":[{{"size":{{"width":1,"height":1}}}}]}}"#);
        assert_eq!(one(&d), (C::InvalidType, "version".into()), "{v}");
    }
}

#[test]
fn unknown_and_missing_fields_have_paths() {
    let (code, path) = one(&doc(r#"{"type":"box","style":{"colour":[0,0,0,1]}}"#));
    assert_eq!(code, C::UnknownField);
    assert_eq!(path, "pages[0].children[0].style.colour");

    let (code, path) = one(&doc(r#"{"type":"box","runs":[]}"#));
    assert_eq!(
        (code, path.as_str()),
        (C::UnknownField, "pages[0].children[0].runs")
    );

    let (code, path) = one(&doc(r#"{"type":"text"}"#));
    assert_eq!(
        (code, path.as_str()),
        (C::MissingField, "pages[0].children[0]")
    );

    let (code, path) = one(r#"{"version":2,"pages":[{}]}"#);
    assert_eq!((code, path.as_str()), (C::MissingField, "pages[0].size"));
}

#[test]
fn invalid_values() {
    let (code, path) = one(&doc(r#"{"type":"box","style":{"width":"50px"}}"#));
    assert_eq!(
        (code, path.as_str()),
        (C::InvalidValue, "pages[0].children[0].style.width")
    );

    let (code, _) = one(&doc(r#"{"type":"box","style":{"display":"inline"}}"#));
    assert_eq!(code, C::InvalidValue);

    let (code, _) = one(&doc(
        r#"{"type":"box","style":{"backgroundColor":[1,0,0]}}"#,
    ));
    assert_eq!(code, C::InvalidValue);

    let (code, path) = one(&doc(r#"{"type":"box","style":{"opacity":"high"}}"#));
    assert_eq!(
        (code, path.as_str()),
        (C::InvalidType, "pages[0].children[0].style.opacity")
    );

    for (node, path) in [
        (
            r#"{"type":"text","runs":[{"text":"x","font":"Inter-Regular","size":9,"verticalAlign":true}]}"#,
            "pages[0].children[0].runs[0].verticalAlign",
        ),
        (
            r#"{"type":"table","columns":[{"width":true}],"rows":[]}"#,
            "pages[0].children[0].columns[0].width",
        ),
    ] {
        let errs = run(&doc(node));
        assert_eq!(errs.len(), 1, "{errs:#?}");
        assert_eq!(
            (errs[0].code, errs[0].path.as_str()),
            (C::InvalidType, path)
        );
        assert!(errs[0].message.contains("expected"), "{}", errs[0].message);
        assert!(!errs[0].message.contains("untagged"), "{}", errs[0].message);
    }

    let (code, path) = one(&doc(r#"{"type":"wat"}"#));
    assert_eq!(
        (code, path.as_str()),
        (C::InvalidValue, "pages[0].children[0].type")
    );

    assert_eq!(
        one(r#"{"version":2,"pages":[]}"#),
        (C::InvalidValue, "pages".into())
    );
}

#[test]
fn semantic_ranges() {
    let (code, path) = one(&doc(
        r#"{"type":"box","style":{"backgroundColor":[1,0,2,1]}}"#,
    ));
    assert_eq!(
        (code, path.as_str()),
        (C::OutOfRange, "pages[0].children[0].style.backgroundColor")
    );

    let (code, path) = one(&doc(r#"{"type":"box","style":{"padding":{"left":-1}}}"#));
    assert_eq!(
        (code, path.as_str()),
        (C::OutOfRange, "pages[0].children[0].style.padding.left")
    );

    let (code, path) = one(
        r#"{"version":2,"pages":[{"size":{"width":100,"height":100},"margin":{"left":60,"right":60}}]}"#,
    );
    assert_eq!((code, path.as_str()), (C::OutOfRange, "pages[0].margin"));
}

#[test]
fn fonts_must_be_declared_and_registered() {
    let (code, path) = one(&doc(
        r#"{"type":"text","runs":[{"text":"x","font":"Nope","size":10}]}"#,
    ));
    assert_eq!(
        (code, path.as_str()),
        (C::UnknownFont, "pages[0].children[0].runs[0].font")
    );

    let d = r#"{"version":2,"fonts":[{"id":"Ghost","family":"G"}],"fallbackFonts":["Missing"],
               "pages":[{"size":{"width":10,"height":10}}]}"#;
    let codes: Vec<_> = run(d).into_iter().map(|e| (e.code, e.path)).collect();
    assert_eq!(
        codes,
        vec![
            (C::FontNotRegistered, "fonts[0].id".to_string()),
            (C::UnknownFont, "fallbackFonts[0]".to_string())
        ]
    );
}

#[test]
fn font_sources_and_variations_are_checked() {
    let fonts = |decls: &str| {
        format!(
            r#"{{"version":2,"fonts":[{decls}],"pages":[{{"size":{{"width":10,"height":10}}}}]}}"#
        )
    };
    let codes =
        |d: &str| -> Vec<(C, String)> { run(d).into_iter().map(|e| (e.code, e.path)).collect() };
    let ok = fonts(
        r#"{"id":"Heavy","family":"Inter","source":"Inter-Regular","variations":{"wght":900}}"#,
    );
    assert_eq!(codes(&ok), []);
    let ghost = fonts(r#"{"id":"Inter-Regular","family":"Inter","source":"Ghost"}"#);
    assert_eq!(
        codes(&ghost),
        [(C::FontNotRegistered, "fonts[0].source".to_string())]
    );
    for (variations, code) in [
        (r#"{"wgh":1}"#, C::InvalidValue),
        (r#"{"wght":1,"wght":2}"#, C::InvalidValue),
        (r#"{"wght":40000}"#, C::OutOfRange),
    ] {
        let d = fonts(&format!(
            r#"{{"id":"Inter-Regular","family":"Inter","variations":{variations}}}"#
        ));
        assert_eq!(
            codes(&d),
            [(code, "fonts[0].variations".to_string())],
            "{variations}"
        );
    }
    let many = (0..=crate::validate::rules::MAX_FONT_INSTANCES)
        .map(|i| format!(r#"{{"id":"f{i}","family":"F","source":"Inter-Regular","variations":{{"wght":{i}}}}}"#))
        .collect::<Vec<_>>()
        .join(",");
    assert_eq!(codes(&fonts(&many)), [(C::OutOfRange, "fonts".to_string())]);
}

#[test]
fn font_weight_and_width_ranges_are_checked() {
    let codes = |decl: &str| -> Vec<(C, String)> {
        let d = format!(
            r#"{{"version":2,"fonts":[{{"id":"Inter-Regular","family":"Inter",{decl}}}],"pages":[{{"size":{{"width":10,"height":10}}}}]}}"#
        );
        run(&d).into_iter().map(|e| (e.code, e.path)).collect()
    };
    let ok =
        r#""weightRange":[100,900],"stretch":75,"stretchRange":[50,100],"opticalSizing":"none""#;
    assert_eq!(codes(ok), []);
    for (decl, path) in [
        (r#""weightRange":[900,100]"#, "weightRange"),
        (r#""weightRange":[0,900]"#, "weightRange"),
        (r#""weightRange":[100,1001]"#, "weightRange"),
        (r#""stretch":0.5"#, "stretch"),
        (r#""stretch":1001"#, "stretch"),
        (r#""stretchRange":[100,50]"#, "stretchRange"),
        (r#""stretchRange":[50,2000]"#, "stretchRange"),
    ] {
        assert_eq!(
            codes(decl),
            [(C::OutOfRange, format!("fonts[0].{path}"))],
            "{decl}"
        );
    }
    let bad = codes(r#""opticalSizing":"auto-ish""#);
    assert_eq!(bad.len(), 1, "{bad:?}");
}

#[test]
fn a_cell_aligns_its_content_with_its_own_vertical_align() {
    let table = |cell: &str| {
        doc(&format!(
            r#"{{"type":"table","columns":[{{"width":10}}],"rows":[{{"cells":[{cell}]}}]}}"#
        ))
    };
    assert_eq!(
        one(&table(r#"{"style":{"verticalAlign":"middle"}}"#)),
        (
            C::UnknownField,
            "pages[0].children[0].rows[0].cells[0].style.verticalAlign".into()
        )
    );
    assert_eq!(
        one(&table(r#"{"verticalAlign":"super"}"#)).1,
        "pages[0].children[0].rows[0].cells[0].verticalAlign"
    );
    for v in ["top", "middle", "bottom"] {
        assert_eq!(
            run(&table(&format!(r#"{{"verticalAlign":"{v}"}}"#))),
            vec![],
            "{v}"
        );
    }
}

#[test]
fn a_row_styles_itself_with_style() {
    let table = |row: &str| {
        doc(&format!(
            r#"{{"type":"table","columns":[{{"width":10}}],"rows":[{{{row},"cells":[{{}}]}}]}}"#
        ))
    };
    assert_eq!(
        one(&table(r#""minHeight":20"#)),
        (
            C::UnknownField,
            "pages[0].children[0].rows[0].minHeight".into()
        )
    );
    assert_eq!(
        one(&table(r#""style":{"minHeight":20,"padding":{"top":1}}"#)),
        (
            C::UnknownField,
            "pages[0].children[0].rows[0].style.padding".into()
        )
    );
    assert_eq!(
        one(&table(r#""style":{"minHeight":-1}"#)),
        (
            C::OutOfRange,
            "pages[0].children[0].rows[0].style.minHeight".into()
        )
    );
    assert_eq!(
        run(&table(
            r##""style":{"minHeight":20,"backgroundColor":"#eee"}"##
        )),
        vec![]
    );
}

#[test]
fn a_page_fills_with_background_color() {
    let page = |key: &str| {
        format!(
            r##"{{"version":2,"pages":[{{"size":{{"width":10,"height":10}},"{key}":"#336699"}}]}}"##
        )
    };
    assert_eq!(
        one(&page("background")),
        (C::UnknownField, "pages[0].background".into())
    );
    assert_eq!(run(&page("backgroundColor")), vec![]);
}

#[test]
fn a_box_rotates_with_transform_only() {
    assert_eq!(
        one(&doc(r#"{"type":"box","style":{"rotate":90}}"#)),
        (C::UnknownField, "pages[0].children[0].style.rotate".into())
    );
    assert_eq!(
        run(&doc(
            r#"{"type":"box","style":{"transform":[{"rotate":90}]}}"#
        )),
        vec![]
    );
}

#[test]
fn keywords_are_spelt_as_in_css() {
    for prop in [
        r#""decoration":"lineThrough""#,
        r#""verticalAlign":"textTop""#,
        r#""verticalAlign":"textBottom""#,
    ] {
        let d = doc(&format!(
            r#"{{"type":"text","runs":[{{"font":"Inter-Regular","size":9,"kind":"image","src":"logo",{prop}}}]}}"#
        ));
        assert_eq!(
            one(&d).1,
            format!(
                "pages[0].children[0].runs[0].{}",
                if prop.contains("decoration") {
                    "decoration"
                } else {
                    "verticalAlign"
                }
            ),
            "{prop}"
        );
    }
    for prop in [
        r#""decoration":"line-through""#,
        r#""verticalAlign":"text-top""#,
        r#""verticalAlign":"text-bottom""#,
    ] {
        let d = doc(&format!(
            r#"{{"type":"text","runs":[{{"font":"Inter-Regular","size":9,"kind":"image","src":"logo",{prop}}}]}}"#
        ));
        assert_eq!(run(&d), vec![], "{prop}");
    }
}

#[test]
fn runs_take_what_their_kind_takes() {
    let text = |runs: &str| doc(&format!(r#"{{"type":"text","runs":[{runs}]}}"#));
    let f = r#""font":"Inter-Regular","size":10"#;
    let ok = text(&format!(
        r#"{{"text":"a",{f}}},{{"kind":"text","text":"b",{f}}},{{"kind":"pageNumber",{f}}},
           {{"kind":"totalPages",{f}}},
           {{"kind":"leader","pattern":". ",{f}}},{{"kind":"image","src":"logo",{f}}},
           {{"kind":"note","contents":"n","color":[0,0,1,1],{f}}},
           {{"kind":"attachment","file":"a.txt",{f}}}"#
    ));
    assert_eq!(
        run(&ok),
        vec![ValidationError {
            code: C::UnknownAttachment,
            path: "pages[0].children[0].runs[7].file".into(),
            message: "attachment `a.txt` is not declared in `attachments`".into(),
        }]
    );
    let r = "pages[0].children[0].runs[0]";
    for (runs, code, path) in [
        (format!("{{{f}}}"), C::MissingField, String::new()),
        (
            format!(r#"{{"kind":"pageNumber","text":"1",{f}}}"#),
            C::UnknownField,
            ".text".into(),
        ),
        (
            format!(r#"{{"text":"a","of":"x",{f}}}"#),
            C::UnknownField,
            ".of".into(),
        ),
        (
            format!(r#"{{"text":"a","contents":"x",{f}}}"#),
            C::UnknownField,
            ".contents".into(),
        ),
        (
            format!(r#"{{"kind":"note","src":"logo",{f}}}"#),
            C::UnknownField,
            ".src".into(),
        ),
        (
            format!(r#"{{"kind":"bookmarkTitle",{f}}}"#),
            C::MissingField,
            String::new(),
        ),
        (
            format!(r#"{{"kind":"leader",{f}}}"#),
            C::MissingField,
            String::new(),
        ),
        (
            format!(r#"{{"kind":"note",{f}}}"#),
            C::MissingField,
            ".contents".into(),
        ),
        (
            format!(r#"{{"kind":"page",{f}}}"#),
            C::InvalidValue,
            ".kind".into(),
        ),
        (
            r#"{"text":"a","size":10}"#.into(),
            C::MissingField,
            String::new(),
        ),
    ] {
        let (got, at) = one(&text(&runs));
        assert_eq!((got, at), (code, format!("{r}{path}")), "{runs}");
    }
}

#[test]
fn runs_take_their_font_size_and_colour_from_their_text_node() {
    let node = |own: &str, runs: &str| doc(&format!(r#"{{"type":"text"{own},"runs":[{runs}]}}"#));
    let d = node(
        r##","font":"Inter-Regular","size":12,"color":"#1e40af""##,
        r#"{"text":"a"},{"text":"b","size":8,"color":[1,0,0,1]},{"kind":"note","contents":"n"}"#,
    );
    assert_eq!(run(&d), vec![]);
    let doc = crate::validate::parse(d.as_bytes(), InputFormat::Json).unwrap();
    let crate::schema::NodeKind::Text { runs } = &doc.pages[0].children[0].kind else {
        panic!("a text node")
    };
    let blue = Some([30.0 / 255.0, 64.0 / 255.0, 175.0 / 255.0, 1.0]);
    assert_eq!(
        runs.iter()
            .map(|r| (r.font.as_str(), r.size, r.color))
            .collect::<Vec<_>>(),
        [
            ("Inter-Regular", 12.0, blue),
            ("Inter-Regular", 8.0, Some([1.0, 0.0, 0.0, 1.0])),
            ("Inter-Regular", 12.0, None),
        ]
    );
    assert_eq!(runs[2].note.as_ref().unwrap().color, None);
    for (own, runs, code, path) in [
        (
            r#","size":12"#,
            r#"{"text":"a"}"#,
            C::MissingField,
            "pages[0].children[0].runs[0]",
        ),
        (
            r#","font":"Inter-Regular","size":0"#,
            r#"{"text":"a"}"#,
            C::OutOfRange,
            "pages[0].children[0].size",
        ),
        (
            r#","font":"Inter-Regular","size":10,"name":"x""#,
            r#"{"text":"a"}"#,
            C::UnknownField,
            "pages[0].children[0].name",
        ),
    ] {
        assert_eq!(one(&node(own, runs)), (code, path.into()), "{own} {runs}");
    }
}

#[test]
fn style_applicability() {
    let (code, path) = one(&doc(r#"{"type":"box","style":{"lineHeight":1.2}}"#));
    assert_eq!(
        (code, path.as_str()),
        (
            C::StyleNotApplicable,
            "pages[0].children[0].style.lineHeight"
        )
    );
    let (code, _) = one(&doc(r#"{"type":"box","style":{"verticalAlign":"top"}}"#));
    assert_eq!(code, C::UnknownField);
}

#[test]
fn images_must_exist() {
    let (code, path) = one(&doc(r#"{"type":"image","src":"nope"}"#));
    assert_eq!(
        (code, path.as_str()),
        (C::UnknownImage, "pages[0].children[0].src")
    );
    let (code, _) = one(&doc(r#"{"type":"image","src":"logo","data":"AAAA"}"#));
    assert_eq!(code, C::InvalidValue);
}

#[test]
fn table_structure() {
    let t = |rows: &str| {
        doc(&format!(
            r#"{{"type":"table","columns":[{{"width":10}},{{"width":"1fr"}}],"rows":[{rows}]}}"#
        ))
    };
    assert_eq!(one(&t(r#"{"cells":[{}]}"#)).0, C::InvalidTable);
    assert_eq!(one(&t(r#"{"cells":[{},{},{}]}"#)).0, C::InvalidTable);
    assert_eq!(
        one(&t(r#"{"cells":[{"rowSpan":2},{}]}"#)).0,
        C::InvalidTable
    );
    assert_eq!(
        run(&t(r#"{"cells":[{"rowSpan":2},{}]},{"cells":[{}]}"#)),
        vec![]
    );
    let (code, path) = one(&doc(
        r#"{"type":"table","columns":[{"width":"2px"}],"rows":[]}"#,
    ));
    assert_eq!(
        (code, path.as_str()),
        (C::InvalidValue, "pages[0].children[0].columns[0].width")
    );
}

#[test]
fn page_breaks_only_in_flow() {
    let d = r#"{"version":2,"pages":[{"size":{"width":100,"height":100},"header":{"type":"pageBreak"}}]}"#;
    assert_eq!(one(d), (C::InvalidNode, "pages[0].header".into()));
}

#[test]
fn pagination_controls_only_apply_in_the_flow() {
    let page = |fixed: &str, children: &str| {
        format!(
            r#"{{"version":2,"pages":[{{"size":{{"width":100,"height":100}}{fixed},"children":[{children}]}}]}}"#
        )
    };
    let brk = r#""break":{"inside":"avoid"}"#;
    let deep = format!(r#"{{"type":"box","children":[{{"type":"box",{brk}}}]}}"#);
    let cell = |child: &str| {
        format!(
            r#"{{"type":"table","columns":[{{"width":10}}],"rows":[{{"cells":[{{"children":[{child}]}}]}}]}}"#
        )
    };
    for (d, path) in [
        (
            page(&format!(r#","header":{{"type":"box",{brk}}}"#), ""),
            "pages[0].header.break",
        ),
        (
            page(&format!(r#","footer":{deep}"#), ""),
            "pages[0].footer.children[0].break",
        ),
        (
            page("", &cell(&deep)),
            "pages[0].children[0].rows[0].cells[0].children[0].children[0].break",
        ),
    ] {
        assert_eq!(one(&d), (C::InvalidValue, path.into()), "{d}");
    }
    let defaults = r#"{"type":"box","break":{"before":"auto","inside":"auto","fixed":false}}"#;
    assert_eq!(run(&page("", &cell(defaults))), vec![]);
}

/// A header or footer is placed as a page child is: no grid holds it, and
/// it floats in a column.
#[test]
fn headers_and_footers_are_placed_as_page_children() {
    let page = |fixed: &str| {
        format!(r#"{{"version":2,"pages":[{{"size":{{"width":100,"height":100}},{fixed}}}]}}"#)
    };
    for (fixed, path) in [
        (
            r#""header":{"type":"box","style":{"gridArea":"x"}}"#,
            "pages[0].header.style.gridArea",
        ),
        (
            r#""footer":{"type":"box","style":{"float":"left","position":"absolute"}}"#,
            "pages[0].footer.style.float",
        ),
    ] {
        assert_eq!(one(&page(fixed)), (C::InvalidValue, path.into()), "{fixed}");
    }
    assert_eq!(
        run(&page(r#""header":{"type":"box","style":{"float":"left"}}"#)),
        vec![]
    );
}

#[test]
fn pagination_controls_do_not_apply_in_overlays() {
    let overlay = |brk: &str, children: &str| {
        doc(&format!(
            r#"{{"type":"box","break":{{"fixed":true{brk}}},"style":{{"position":"absolute"}},
                "children":[{children}]}}"#
        ))
    };
    assert_eq!(run(&overlay("", r#"{"type":"box"}"#)), vec![]);
    for brk in [
        r#","before":"page""#,
        r#","after":"page""#,
        r#","inside":"avoid""#,
        r#","minPresenceAhead":20"#,
    ] {
        let (code, path) = one(&overlay(brk, ""));
        assert_eq!(
            (code, path.as_str()),
            (C::InvalidValue, "pages[0].children[0].break"),
            "{brk}"
        );
    }
    let inside = "pages[0].children[0].children[0]";
    for (child, at) in [
        (
            r#"{"type":"box","break":{"before":"page"}}"#,
            inside.to_owned(),
        ),
        (
            r#"{"type":"box","break":{"inside":"avoid"}}"#,
            inside.to_owned(),
        ),
        (
            r#"{"type":"box","break":{"fixed":true}}"#,
            inside.to_owned(),
        ),
        (
            r#"{"type":"box","children":[{"type":"box","break":{"minPresenceAhead":20}}]}"#,
            format!("{inside}.children[0]"),
        ),
    ] {
        let (code, path) = one(&overlay("", child));
        assert_eq!(
            (code, path),
            (C::InvalidValue, format!("{at}.break")),
            "{child}"
        );
    }
    let (code, path) = one(&overlay("", r#"{"type":"pageBreak"}"#));
    assert_eq!(
        (code, path.as_str()),
        (C::InvalidNode, "pages[0].children[0].children[0]")
    );
    for flowing in [
        r#"{"type":"box","break":{"fixed":true,"before":"page"}}"#,
        r#"{"type":"box","break":{"inside":"avoid"},"style":{"position":"absolute"}}"#,
        r#"{"type":"box","children":[{"type":"box","break":{"fixed":true,"inside":"avoid"},
            "style":{"position":"absolute"}}]}"#,
    ] {
        assert_eq!(run(&doc(flowing)), vec![], "{flowing}");
    }
}

#[test]
fn forced_breaks_are_refused_where_they_would_do_nothing() {
    let at = "pages[0].children[0].children[0]";
    let in_box = |style: &str, brk: &str| {
        doc(&format!(
            r#"{{"type":"box"{brk},"style":{{{style}}},"children":[{{"type":"box","children":[{{"type":"pageBreak"}}]}}]}}"#
        ))
    };
    for (style, brk) in [
        (r#""flexDirection":"row""#, ""),
        (r#""flexDirection":"column-reverse""#, ""),
        (r#""flexWrap":"wrap""#, ""),
        (r#""display":"grid""#, ""),
        (r#""position":"absolute""#, ""),
        (r#""transform":[{"rotate":90}]"#, ""),
        (r#""transform":[{"scale":[2,2]}]"#, ""),
        ("", r#","break":{"fixed":true}"#),
    ] {
        let (code, path) = one(&in_box(style, brk));
        assert_eq!(
            (code, path),
            (C::InvalidNode, format!("{at}.children[0]")),
            "{style}{brk}"
        );
    }
    for (d, path) in [
        (
            doc(
                r#"{"type":"box","style":{"flexDirection":"row"},"children":[{"type":"text","break":{"before":"page"},"runs":[]}]}"#,
            ),
            format!("{at}.break"),
        ),
        (
            doc(
                r#"{"type":"box","style":{"display":"grid"},"children":[{"type":"box","break":{"after":"page"}}]}"#,
            ),
            format!("{at}.break"),
        ),
        (
            doc(r#"{"type":"box","break":{"before":"page"},"style":{"position":"absolute"}}"#),
            "pages[0].children[0].break".to_owned(),
        ),
    ] {
        assert_eq!(one(&d), (C::InvalidValue, path), "{d}");
    }
    for ok in [
        in_box("", r#","break":{"inside":"avoid"}"#),
        doc(
            r#"{"type":"box","break":{"before":"page","after":"page"},"style":{"transform":[{"rotate":90}]}}"#,
        ),
        doc(r#"{"type":"box","break":{"fixed":true,"after":"page"}}"#),
    ] {
        assert_eq!(run(&ok), vec![], "{ok}");
    }
}

#[test]
fn render_refuses_invalid_documents() {
    let err = crate::render(
        doc(r#"{"type":"box","style":{"lineHeight":1}}"#).as_bytes(),
        InputFormat::Json,
        &crate::RenderOptions::default(),
        &fonts(),
        &ImageStore::new(),
    )
    .unwrap_err();
    assert_eq!(err.code(), "STYLE_NOT_APPLICABLE");
}

#[test]
fn rejects_corrupt_and_unknown_images() {
    let doc = r#"{"version":2,"fonts":[],"pages":[{"size":{"width":100,"height":100},
      "children":[{"type":"image","src":"nope"},{"type":"image","data":"!!"},
      {"type":"image","data":"R0lGODlh"},
      {"type":"image","data":"PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnIHdpZHRoPSc5JyBoZWlnaHQ9JzknPjx0ZXh0Png8L3RleHQ+PC9zdmc+"}]}]}"#;
    let e = validate(
        doc.as_bytes(),
        InputFormat::Json,
        &FontStore::new(),
        &ImageStore::new(),
    );
    let got: Vec<(&str, &str)> = e
        .iter()
        .map(|e| (e.code.as_str(), e.path.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("UNKNOWN_IMAGE", "pages[0].children[0].src"),
            ("INVALID_IMAGE", "pages[0].children[1].data"),
            ("INVALID_IMAGE", "pages[0].children[2].data"),
            ("INVALID_IMAGE", "pages[0].children[3].data"),
        ]
    );
    assert!(
        e[3].message.contains("declares no fonts"),
        "{}",
        e[3].message
    );
    let with_font = doc.replace(
        r#""fonts":[]"#,
        r#""fonts":[{"id":"Inter-Regular","family":"Inter"}]"#,
    );
    let e = validate(
        with_font.as_bytes(),
        InputFormat::Json,
        &crate::test_fixtures::inter(),
        &ImageStore::new(),
    );
    assert_eq!(e.len(), 3, "{e:?}");
}

#[test]
fn images_over_the_pixel_limit_are_too_large() {
    let mut huge = b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR".to_vec();
    huge.extend_from_slice(&100_000u32.to_be_bytes());
    huge.extend_from_slice(&100_000u32.to_be_bytes());
    let mut images = ImageStore::new();
    images.insert("huge", huge);
    let doc = r#"{"version":2,"fonts":[],"pages":[{"size":{"width":100,"height":100},
      "children":[{"type":"image","src":"huge"},{"type":"image","data":"iVBORw0KGgoAAAANSUhEUgABhqAAAYag"}]}]}"#;
    let e = validate(
        doc.as_bytes(),
        InputFormat::Json,
        &FontStore::new(),
        &images,
    );
    let got: Vec<(&str, &str)> = e
        .iter()
        .map(|e| (e.code.as_str(), e.path.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("IMAGE_TOO_LARGE", "pages[0].children[0].src"),
            ("IMAGE_TOO_LARGE", "pages[0].children[1].data"),
        ]
    );
    assert!(e[0].message.contains("megapixels"), "{}", e[0].message);
}

/// A PNG with a valid header and an `IDAT` that is not zlib data.
const CORRUPT_PNG: &str = "iVBORw0KGgoAAAANSUhEUgAAAAQAAAAECAIAAAAmkwkpAAAAEElEQVRnYXJiYWdlLW5vdC16bGlinTtYuwAAAABJRU5ErkJggg==";

#[test]
fn images_that_do_not_decode_are_invalid() {
    let fixture = crate::test_fixtures::fixture;
    let photo = fixture("images/photo.jpg");
    let sos = photo.windows(2).position(|w| w == [0xFF, 0xDA]).unwrap();
    let mut cut_jpeg = photo[..sos + 20].to_vec();
    cut_jpeg.extend_from_slice(&[0x5A; 64]);
    let mut lossless = photo.clone();
    let sof = lossless.windows(2).position(|w| w == [0xFF, 0xC0]).unwrap();
    lossless[sof + 1] = 0xC3;
    let mut images = ImageStore::new();
    images.insert(
        "corrupt",
        crate::images::base64::decode(CORRUPT_PNG).unwrap(),
    );
    images.insert("cut-png", fixture("images/logo.png")[..60].to_vec());
    images.insert("cut-jpeg", cut_jpeg);
    images.insert("lossless", lossless);
    images.insert("photo", photo);
    let doc = format!(
        r#"{{"version":2,"pages":[{{"size":{{"width":100,"height":100}},"children":[
          {{"type":"image","src":"corrupt"}},{{"type":"image","data":"{CORRUPT_PNG}"}},
          {{"type":"image","src":"cut-png"}},{{"type":"image","src":"cut-jpeg"}},
          {{"type":"image","src":"lossless"}},{{"type":"image","src":"photo"}}]}}]}}"#
    );
    let e = validate(
        doc.as_bytes(),
        InputFormat::Json,
        &FontStore::new(),
        &images,
    );
    let got: Vec<(&str, &str)> = e
        .iter()
        .map(|e| (e.code.as_str(), e.path.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("INVALID_IMAGE", "pages[0].children[0].src"),
            ("INVALID_IMAGE", "pages[0].children[1].data"),
            ("INVALID_IMAGE", "pages[0].children[2].src"),
            ("INVALID_IMAGE", "pages[0].children[3].src"),
            ("INVALID_IMAGE", "pages[0].children[4].src"),
        ]
    );
    assert!(
        e[0].message
            .starts_with("image `corrupt`: PNG could not be decoded"),
        "{}",
        e[0].message
    );
    assert!(e[3].message.contains("truncated"), "{}", e[3].message);
    assert!(e[4].message.contains("lossless"), "{}", e[4].message);

    let err = crate::render(
        doc.as_bytes(),
        InputFormat::Json,
        &crate::RenderOptions::default(),
        &FontStore::new(),
        &images,
    )
    .unwrap_err();
    assert_eq!(
        (
            err.code(),
            err.to_string().contains("pages[0].children[0].src")
        ),
        ("INVALID_IMAGE", true)
    );
}

#[test]
fn validate_without_images_checks_everything_else() {
    let images = vec![r#"{"type":"image","src":"logo"}"#; 100].join(",");
    let d = doc(&format!(
        r#"{images},{{"type":"image","data":"!!"}},
        {{"type":"text","runs":[{{"text":"x","font":"nope","size":9}}]}}"#
    ));
    let e: Vec<_> = crate::validate_without_images(d.as_bytes(), InputFormat::Json, &fonts())
        .into_iter()
        .map(|e| (e.code, e.path))
        .collect();
    assert_eq!(
        e,
        [
            (C::InvalidImage, "pages[0].children[100].data".into()),
            (C::UnknownFont, "pages[0].children[101].runs[0].font".into()),
        ]
    );
}

/// Validation returns at most `MAX_ERRORS` problems, whichever rule finds
/// the last ones: here the fonts fill the cap before the XMP extensions,
/// which only validation for a render checks.
#[test]
fn validation_returns_at_most_max_errors() {
    use crate::validate::MAX_ERRORS;
    let decls: Vec<String> = (0..MAX_ERRORS)
        .map(|i| format!(r#"{{"id":"f{i}","family":"","source":"Inter-Regular"}}"#))
        .collect();
    let d = format!(
        r#"{{"version":2,"meta":{{"xmpExtensions":[{{"schema":"S","namespace":"urn:x#","prefix":"fx","properties":[]}}]}},
            "fonts":[{}],"pages":[{{"size":{{"width":100,"height":100}}}}]}}"#,
        decls.join(",")
    );
    let errors = crate::validate_with_options(
        d.as_bytes(),
        InputFormat::Json,
        &crate::RenderOptions::default(),
        &fonts(),
        None,
    );
    assert_eq!(errors.len(), MAX_ERRORS);
    assert!(
        errors.iter().all(|e| e.path.ends_with(".family")),
        "{:?}",
        errors.last()
    );
}

#[test]
fn links_and_bookmarks() {
    let ok = doc(
        r##"{"type":"text","id":"a","bookmark":{"title":"A"},"runs":[{"text":"x","font":"Inter-Regular","size":9}]},
            {"type":"box","link":"#a","linkSlop":{"top":4,"left":4},"bookmark":{"title":"B","level":3}},
            {"type":"text","runs":[{"text":"y","font":"Inter-Regular","size":9,"link":"mailto:x@example.com"}]},
            {"type":"image","src":"logo","link":"https://example.com/ä b"},
            {"type":"text","runs":[{"kind":"pageNumber","of":"a","font":"Inter-Regular","size":9,"link":"#a"}]}"##,
    );
    assert_eq!(run(&ok), vec![]);

    let t = r#"{"type":"text","id":"t","runs":[{"text":"x","font":"Inter-Regular","size":9}]}"#;
    for (child, code, path) in [
        (
            r##"{"type":"box","link":"#nope"}"##,
            C::UnknownAnchor,
            "pages[0].children[1].link",
        ),
        (
            r#"{"type":"box","link":"example.com"}"#,
            C::InvalidValue,
            "pages[0].children[1].link",
        ),
        (
            r#"{"type":"box","link":"JavaScript:alert(1)"}"#,
            C::InvalidValue,
            "pages[0].children[1].link",
        ),
        (
            r#"{"type":"box","link":""}"#,
            C::InvalidValue,
            "pages[0].children[1].link",
        ),
        (
            r#"{"type":"box","linkSlop":{"top":2}}"#,
            C::InvalidValue,
            "pages[0].children[1].linkSlop",
        ),
        (
            r##"{"type":"box","link":"#t","linkSlop":{"left":-1}}"##,
            C::OutOfRange,
            "pages[0].children[1].linkSlop.left",
        ),
        (
            r#"{"type":"text","runs":[{"text":"x","font":"Inter-Regular","size":9,"linkSlop":{}}]}"#,
            C::InvalidValue,
            "pages[0].children[1].runs[0].linkSlop",
        ),
        (
            r#"{"type":"text","runs":[{"text":"x","font":"Inter-Regular","size":9,"link":"1http:x"}]}"#,
            C::InvalidValue,
            "pages[0].children[1].runs[0].link",
        ),
        (
            r#"{"type":"box","bookmark":{"title":""}}"#,
            C::InvalidValue,
            "pages[0].children[1].bookmark.title",
        ),
        (
            r#"{"type":"box","bookmark":{"title":"x","level":0}}"#,
            C::OutOfRange,
            "pages[0].children[1].bookmark.level",
        ),
        (
            r#"{"type":"box","bookmark":{"level":1}}"#,
            C::MissingField,
            "pages[0].children[1].bookmark.title",
        ),
        (
            r#"{"type":"pageBreak","link":"https://x"}"#,
            C::UnknownField,
            "pages[0].children[1].link",
        ),
        (
            r#"{"type":"text","runs":[{"kind":"pageNumber","of":"nope","font":"Inter-Regular","size":9}]}"#,
            C::UnknownAnchor,
            "pages[0].children[1].runs[0].of",
        ),
        (
            r#"{"type":"text","runs":[{"kind":"pageNumber","of":"t","text":"1","font":"Inter-Regular","size":9}]}"#,
            C::UnknownField,
            "pages[0].children[1].runs[0].text",
        ),
        (
            r#"{"type":"text","runs":[{"kind":"totalPages","of":"t","font":"Inter-Regular","size":9}]}"#,
            C::UnknownField,
            "pages[0].children[1].runs[0].of",
        ),
        (
            r#"{"type":"text","runs":[{"kind":"pageNumber","of":"t","contents":"x","font":"Inter-Regular","size":9}]}"#,
            C::UnknownField,
            "pages[0].children[1].runs[0].contents",
        ),
        (
            r##"{"type":"box","style":{"display":"none"},"children":[{"type":"box","id":"h"}]},{"type":"box","link":"#h"}"##,
            C::UnknownAnchor,
            "pages[0].children[2].link",
        ),
    ] {
        let d = doc(&format!("{t},{child}"));
        assert_eq!(one(&d), (code, path.to_string()), "{child}");
    }

    let d = r#"{"version":2,"fonts":[{"id":"Inter-Regular","family":"Inter"}],
        "pages":[{"size":{"width":100,"height":100},
        "header":{"type":"text","runs":[{"kind":"pageNumber","of":"b","font":"Inter-Regular","size":9}]},
        "children":[{"type":"box","id":"b"}]}]}"#;
    assert_eq!(run(d), vec![]);

    let titled = |header: &str, child: &str| {
        format!(
            r#"{{"version":2,"fonts":[{{"id":"Inter-Regular","family":"Inter"}}],
            "pages":[{{"size":{{"width":100,"height":100}},
            "header":{{"type":"box","children":[{{"type":"text","runs":[{header}]}}]}},
            "footer":{{"type":"text","runs":[{{"kind":"bookmarkTitle","level":2,"font":"Inter-Regular","size":9}}]}},
            "children":[{{"type":"box","bookmark":{{"title":"B"}}}},{child}]}}]}}"#
        )
    };
    let title = r#"{"kind":"bookmarkTitle","level":1,"font":"Inter-Regular","size":9}"#;
    let overlay = format!(
        r#"{{"type":"box","break":{{"fixed":true}},"style":{{"position":"absolute"}},
            "children":[{{"type":"text","runs":[{title}]}}]}}"#
    );
    assert_eq!(run(&titled(title, &overlay)), vec![]);
    for (header, child, code, path) in [
        (
            title,
            format!(r#"{{"type":"text","runs":[{title}]}}"#),
            C::InvalidValue,
            "pages[0].children[1].runs[0].kind",
        ),
        (
            title,
            format!(r#"{{"type":"text","break":{{"fixed":true}},"runs":[{title}]}}"#),
            C::InvalidValue,
            "pages[0].children[1].runs[0].kind",
        ),
        (
            r#"{"kind":"bookmarkTitle","level":1,"text":"x","font":"Inter-Regular","size":9}"#,
            r#"{"type":"box"}"#.to_string(),
            C::UnknownField,
            "pages[0].header.children[0].runs[0].text",
        ),
        (
            r#"{"kind":"bookmarkTitle","level":1,"of":"b","font":"Inter-Regular","size":9}"#,
            r#"{"type":"box","id":"b"}"#.to_string(),
            C::UnknownField,
            "pages[0].header.children[0].runs[0].of",
        ),
        (
            r#"{"kind":"bookmarkTitle","level":0,"font":"Inter-Regular","size":9}"#,
            r#"{"type":"box"}"#.to_string(),
            C::OutOfRange,
            "pages[0].header.children[0].runs[0].level",
        ),
        (
            r#"{"kind":"bookmarkTitle","level":33,"font":"Inter-Regular","size":9}"#,
            r#"{"type":"box"}"#.to_string(),
            C::OutOfRange,
            "pages[0].header.children[0].runs[0].level",
        ),
    ] {
        let d = titled(header, &child);
        assert_eq!(one(&d), (code, path.to_string()), "{header} {child}");
    }

    let led = |run: &str| doc(&format!(r#"{{"type":"text","runs":[{run}]}}"#));
    assert_eq!(
        run(&led(
            r#"{"text":"A","font":"Inter-Regular","size":9},{"kind":"leader","pattern":". ","font":"Inter-Regular","size":9}"#
        )),
        vec![]
    );
    for bad in [
        r#"{"kind":"leader","pattern":"","font":"Inter-Regular","size":9}"#,
        r#"{"kind":"leader","pattern":".........","font":"Inter-Regular","size":9}"#,
        r#"{"kind":"leader","pattern":".\n","font":"Inter-Regular","size":9}"#,
    ] {
        assert_eq!(
            one(&led(bad)),
            (
                C::InvalidValue,
                "pages[0].children[0].runs[0].pattern".to_string()
            ),
            "{bad}"
        );
    }
    assert_eq!(
        one(&led(
            r#"{"kind":"leader","pattern":".","text":"x","font":"Inter-Regular","size":9}"#
        )),
        (
            C::UnknownField,
            "pages[0].children[0].runs[0].text".to_string()
        )
    );

    let d = r##"{"version":2,"fonts":[],"pages":[{"size":{"width":100,"height":100},
        "header":{"type":"box","id":"h","bookmark":{"title":"H"}},
        "children":[{"type":"box","link":"#h"}]}]}"##;
    let errs: Vec<_> = run(d).into_iter().map(|e| (e.code, e.path)).collect();
    assert_eq!(
        errs,
        vec![
            (C::InvalidValue, "pages[0].header.bookmark".to_string()),
            (C::UnknownAnchor, "pages[0].children[0].link".to_string()),
        ]
    );
}

#[test]
fn border_collapse() {
    let cell = r#"{"children":[]}"#;
    for spacing in ["3", "[3, 0]"] {
        let ok = doc(&format!(
            r#"{{"type":"table","style":{{"borderCollapse":"separate","borderSpacing":{spacing}}},"columns":[{{"width":"1fr"}}],"rows":[{{"cells":[{cell}]}}]}}"#
        ));
        assert_eq!(run(&ok), vec![]);
    }

    for (child, code, path) in [
        (
            r#"{"type":"box","style":{"borderCollapse":"separate"}}"#,
            C::StyleNotApplicable,
            "pages[0].children[0].style.borderCollapse",
        ),
        (
            r#"{"type":"box","style":{"borderSpacing":2}}"#,
            C::StyleNotApplicable,
            "pages[0].children[0].style.borderSpacing",
        ),
        (
            r#"{"type":"table","style":{"borderSpacing":2},"columns":[{"width":"1fr"}],"rows":[{"cells":[{"children":[]}]}]}"#,
            C::InvalidValue,
            "pages[0].children[0].style.borderSpacing",
        ),
        (
            r#"{"type":"table","style":{"borderCollapse":"separate","borderSpacing":-1},"columns":[{"width":"1fr"}],"rows":[{"cells":[{"children":[]}]}]}"#,
            C::OutOfRange,
            "pages[0].children[0].style.borderSpacing",
        ),
        (
            r#"{"type":"table","style":{"borderCollapse":"separate","borderSpacing":[2, -1]},"columns":[{"width":"1fr"}],"rows":[{"cells":[{"children":[]}]}]}"#,
            C::OutOfRange,
            "pages[0].children[0].style.borderSpacing[1]",
        ),
        (
            r#"{"type":"table","style":{"borderCollapse":"separate","borderSpacing":[2, 3, 4]},"columns":[{"width":"1fr"}],"rows":[{"cells":[{"children":[]}]}]}"#,
            C::InvalidValue,
            "pages[0].children[0].style.borderSpacing",
        ),
        (
            r#"{"type":"table","columns":[{"width":"1fr"}],"rows":[{"cells":[{"style":{"borderCollapse":"separate"},"children":[]}]}]}"#,
            C::StyleNotApplicable,
            "pages[0].children[0].rows[0].cells[0].style.borderCollapse",
        ),
    ] {
        assert_eq!(one(&doc(child)), (code, path.to_string()), "{child}");
    }
}

#[test]
fn grid_parity() {
    let ok = doc(r#"{"type":"box","style":{"display":"grid",
            "gridTemplateColumns":[{"repeat":"auto-fill","tracks":[{"min":60,"max":"1fr"}]}],
            "gridTemplateRows":[{"fitContent":40},{"repeat":2,"tracks":["auto",{"min":"min-content","max":"max-content"}]}],
            "gridAutoRows":[20,{"min":10,"max":"auto"}],
            "gridAutoColumns":["1fr"],
            "gridTemplateAreas":["head head","side main",". main"],
            "justifyItems":"center"},
          "children":[{"type":"box","style":{"gridArea":"main","justifySelf":"end"}},{"type":"spacer","style":{"gridArea":"head"}}]}"#);
    assert_eq!(run(&ok), vec![]);

    let p = "pages[0].children[0].style";
    for (style, code, path) in [
        (
            r#""gridTemplateColumns":[{"min":"1fr","max":10}]"#,
            C::InvalidValue,
            "gridTemplateColumns[0]",
        ),
        (
            r#""gridTemplateColumns":[{"min":10}]"#,
            C::InvalidValue,
            "gridTemplateColumns[0]",
        ),
        (
            r#""gridTemplateColumns":[{"repeat":0,"tracks":[10]}]"#,
            C::OutOfRange,
            "gridTemplateColumns[0].repeat",
        ),
        (
            r#""gridTemplateColumns":[{"repeat":2,"tracks":[]}]"#,
            C::InvalidValue,
            "gridTemplateColumns[0]",
        ),
        (
            r#""gridTemplateColumns":[{"repeat":2,"tracks":[10],"min":5}]"#,
            C::InvalidValue,
            "gridTemplateColumns[0]",
        ),
        (
            r#""gridTemplateColumns":[{"repeat":"auto-fit","tracks":[10]},{"repeat":"auto-fill","tracks":[10]}]"#,
            C::InvalidValue,
            "gridTemplateColumns[1].repeat",
        ),
        (
            r#""gridTemplateColumns":[{"repeat":"auto-fill","tracks":[0,"0%"]}]"#,
            C::InvalidValue,
            "gridTemplateColumns[0].tracks",
        ),
        (
            r#""gridTemplateColumns":[{"repeat":"auto-fill","tracks":["auto"]}]"#,
            C::InvalidValue,
            "gridTemplateColumns",
        ),
        (
            r#""gridTemplateColumns":[{"repeat":"auto-fill","tracks":[10]},"1fr"]"#,
            C::InvalidValue,
            "gridTemplateColumns",
        ),
        (
            r#""gridTemplateRows":[{"min":-1,"max":5}]"#,
            C::OutOfRange,
            "gridTemplateRows[0].min",
        ),
        (
            r#""gridAutoRows":[{"repeat":2,"tracks":[10]}]"#,
            C::UnknownField,
            "gridAutoRows[0].repeat",
        ),
        (
            r#""gridAutoRows":[{"fitContent":-3}]"#,
            C::OutOfRange,
            "gridAutoRows[0].fitContent",
        ),
        (
            r#""gridTemplateAreas":["a b","b b"]"#,
            C::InvalidValue,
            "gridTemplateAreas",
        ),
        (r#""gridArea":"9x""#, C::InvalidValue, "gridArea"),
        (
            r#""gridArea":"a","gridRow":{"start":1}"#,
            C::InvalidValue,
            "gridArea",
        ),
        (r#""gridArea":"a""#, C::InvalidValue, "gridArea"),
    ] {
        let d = doc(&format!(r#"{{"type":"box","style":{{{style}}}}}"#));
        assert_eq!(one(&d), (code, format!("{p}.{path}")), "{style}");
    }
}

#[test]
fn transforms_radii_border_styles_and_z_index() {
    let ok = doc(
        r#"{"type":"box","style":{"borderRadius":{"topLeft":4,"bottomRight":8},
             "borderStyle":{"top":"dashed","left":"dotted"},"zIndex":-3,
             "transform":[{"translate":["50%",4]},{"scale":[2,1]},{"rotate":10},{"skew":[10,0]},{"matrix":[1,0,0,1,0,0]}],
             "transformOrigin":[0,"100%"]}}"#,
    );
    assert_eq!(run(&ok), vec![]);
    let cases = [
        (
            r#"{"type":"box","style":{"borderRadius":{"topLeft":-1}}}"#,
            C::OutOfRange,
            "pages[0].children[0].style.borderRadius.topLeft",
        ),
        (
            r#"{"type":"box","style":{"transform":[{"skew":[90,0]}]}}"#,
            C::OutOfRange,
            "pages[0].children[0].style.transform[0].skew[0]",
        ),
        (
            r#"{"type":"table","columns":[{"width":10}],"rows":[{"cells":[{"style":{"zIndex":1}}]}]}"#,
            C::StyleNotApplicable,
            "pages[0].children[0].rows[0].cells[0].style.zIndex",
        ),
    ];
    for (node, code, path) in cases {
        assert_eq!(one(&doc(node)), (code, path.to_string()), "{node}");
    }
    let (code, _) = one(&doc(r#"{"type":"box","style":{"borderStyle":"wavy"}}"#));
    assert_eq!(code, C::InvalidValue);
    let (code, _) = one(&doc(r#"{"type":"box","style":{"transform":[{"spin":1}]}}"#));
    assert!(
        matches!(code, C::InvalidValue | C::UnknownField),
        "{code:?}"
    );
}

/// A transform function with two keys or none, and an array with too many
/// items, are well-formed input: `INVALID_VALUE` at their path, not
/// `PARSE_ERROR`.
#[test]
fn malformed_transforms_and_arrays_have_paths() {
    let style = "pages[0].children[0].style";
    for (s, path) in [
        (
            r#""transform":[{"translate":[1,2],"rotate":5}]"#,
            "transform[0]",
        ),
        (r#""transform":[{"rotate":5},{}]"#, "transform[1]"),
        (r#""transform":[{"spin":5}]"#, "transform[0]"),
        (
            r#""transform":[{"translate":[1,2,3]}]"#,
            "transform[0].translate",
        ),
        (
            r#""transform":[{"matrix":[1,0,0,1,0]}]"#,
            "transform[0].matrix",
        ),
        (r#""backgroundColor":[0,0,0,1,1]"#, "backgroundColor"),
        (r#""borderColor":{"top":[0,0,0,1,0]}"#, "borderColor.top"),
        (r#""transformOrigin":[1,2,3]"#, "transformOrigin"),
    ] {
        let d = doc(&format!(r#"{{"type":"box","style":{{{s}}}}}"#));
        assert_eq!(one(&d), (C::InvalidValue, format!("{style}.{path}")), "{s}");
    }
}

#[test]
fn box_placement_and_effects_do_not_apply_to_cells() {
    let cell = |style: &str| {
        doc(&format!(
            r#"{{"type":"table","columns":[{{"width":100}}],"rows":[{{"cells":[{{"style":{{{style}}}}}]}}]}}"#
        ))
    };
    let ok = cell(
        r#""height":10,"minHeight":5,"padding":{"top":2},"backgroundColor":[1,0,0,1],"borderWidth":{"top":1},"borderStyle":"dashed","alignItems":"center""#,
    );
    assert_eq!(run(&ok), vec![]);
    for (prop, value) in [
        ("opacity", "0.2"),
        ("overflow", r#""hidden""#),
        ("margin", r#"{"top":20}"#),
        ("position", r#""absolute""#),
        ("inset", r#"{"top":5}"#),
        ("width", "20"),
        ("minWidth", "200"),
        ("maxWidth", "20"),
        ("maxHeight", "10"),
        ("alignSelf", r#""center""#),
        ("justifySelf", r#""center""#),
        ("flexGrow", "1"),
        ("flexShrink", "0"),
        ("flexBasis", "10"),
        ("gridColumn", r#"{"start":1}"#),
        ("gridRow", r#"{"start":1}"#),
        ("gridArea", r#""a""#),
    ] {
        assert_eq!(
            one(&cell(&format!(r#""{prop}":{value}"#))),
            (
                C::StyleNotApplicable,
                format!("pages[0].children[0].rows[0].cells[0].style.{prop}")
            ),
            "{prop}"
        );
    }
}

#[test]
fn widows_orphans_and_page_filters() {
    let ok = doc(
        r#"{"type":"text","pages":"notFirst","style":{"widows":2,"orphans":3},"runs":[{"text":"x","font":"Inter-Regular","size":10}]},
           {"type":"box","pages":[1,-1]}"#,
    );
    assert_eq!(run(&ok), vec![]);
    let cases = [
        (
            r#"{"type":"text","style":{"widows":0},"runs":[{"text":"x","font":"Inter-Regular","size":10}]}"#,
            C::OutOfRange,
            "pages[0].children[0].style.widows",
        ),
        (
            r#"{"type":"box","style":{"orphans":2}}"#,
            C::StyleNotApplicable,
            "pages[0].children[0].style.orphans",
        ),
        (
            r#"{"type":"box","pages":[0]}"#,
            C::OutOfRange,
            "pages[0].children[0].pages",
        ),
    ];
    for (node, code, path) in cases {
        assert_eq!(one(&doc(node)), (code, path.to_string()), "{node}");
    }
    let (code, _) = one(&doc(r#"{"type":"box","pages":"sometimes"}"#));
    assert_eq!(code, C::InvalidValue);
}

#[test]
fn form_fields() {
    let ok = doc(
        r#"{"type":"field","name":"a","kind":"text","font":"Inter-Regular","value":"x","maxLength":3},
           {"type":"field","name":"r","kind":"radio","value":"1","checked":true},
           {"type":"field","name":"r","kind":"radio","value":"2"},
           {"type":"field","name":"s","kind":"select","font":"Inter-Regular","options":["x","y"],"value":"y"},
           {"type":"field","name":"c","kind":"checkbox","checked":true}"#,
    );
    assert_eq!(run(&ok), vec![]);
    let two = doc(
        r#"{"type":"field","name":"r","kind":"radio","value":"1","checked":true},
           {"type":"field","name":"q","kind":"radio","value":"1","checked":true},
           {"type":"field","name":"r","kind":"radio","value":"2","checked":true}"#,
    );
    assert_eq!(
        one(&two),
        (C::InvalidValue, "pages[0].children[2].checked".to_string())
    );
    let f = "pages[0].children[0]";
    let cases = [
        (
            r#"{"type":"field","name":"a..b","kind":"checkbox"}"#,
            C::InvalidValue,
            "name",
        ),
        (
            r#"{"type":"field","name":"a","kind":"text"}"#,
            C::MissingField,
            "font",
        ),
        (
            r#"{"type":"field","name":"a","kind":"text","font":"Nope"}"#,
            C::UnknownFont,
            "font",
        ),
        (
            r#"{"type":"field","name":"a","kind":"radio"}"#,
            C::MissingField,
            "value",
        ),
        (
            r#"{"type":"field","name":"a","kind":"select","font":"Inter-Regular","options":["x"],"value":"z"}"#,
            C::InvalidValue,
            "value",
        ),
        (
            r#"{"type":"field","name":"a","kind":"checkbox","multiline":true}"#,
            C::InvalidValue,
            "multiline",
        ),
        (
            r#"{"type":"field","name":"a","kind":"checkbox","value":""}"#,
            C::InvalidValue,
            "value",
        ),
        (
            r#"{"type":"field","name":"a","kind":"signature","value":"x"}"#,
            C::InvalidValue,
            "value",
        ),
        (
            r#"{"type":"field","name":"a","kind":"signature","multiline":true}"#,
            C::InvalidValue,
            "multiline",
        ),
        (
            r#"{"type":"field","name":"a","kind":"radio","value":"x","mark":"cross"}"#,
            C::InvalidValue,
            "mark",
        ),
        (
            r#"{"type":"field","name":"a","kind":"text","font":"Inter-Regular","value":"long","maxLength":2}"#,
            C::OutOfRange,
            "value",
        ),
    ];
    for (node, code, field) in cases {
        assert_eq!(one(&doc(node)), (code, format!("{f}.{field}")), "{node}");
    }
    let list = |extra: &str| {
        doc(&format!(
            r#"{{"type":"field","name":"l","kind":"list","font":"Inter-Regular","options":["x","y","z"]{extra}}}"#
        ))
    };
    for ok in [
        "",
        r#","value":"y""#,
        r#","multiSelect":true"#,
        r#","multiSelect":true,"value":"y""#,
        r#","multiSelect":true,"value":["z","x"]"#,
        r#","multiSelect":true,"value":[]"#,
    ] {
        assert_eq!(run(&list(ok)), vec![], "{ok}");
    }
    for (extra, code, path) in [
        (r#","value":"w""#, C::InvalidValue, "value"),
        (r#","value":["x"]"#, C::InvalidValue, "value"),
        (
            r#","multiSelect":true,"value":["x","w"]"#,
            C::InvalidValue,
            "value[1]",
        ),
        (
            r#","multiSelect":true,"value":["x","x"]"#,
            C::InvalidValue,
            "value[1]",
        ),
        (
            r#","multiSelect":true,"multiline":true"#,
            C::InvalidValue,
            "multiline",
        ),
    ] {
        assert_eq!(one(&list(extra)), (code, format!("{f}.{path}")), "{extra}");
    }
    for (node, code, path) in [
        (
            r#"{"type":"field","name":"l","kind":"list","font":"Inter-Regular"}"#,
            C::MissingField,
            "options",
        ),
        (
            r#"{"type":"field","name":"l","kind":"list","options":["x"]}"#,
            C::MissingField,
            "font",
        ),
        (
            r#"{"type":"field","name":"s","kind":"select","font":"Inter-Regular","options":["x"],"multiSelect":true}"#,
            C::InvalidValue,
            "multiSelect",
        ),
        (
            r#"{"type":"field","name":"s","kind":"select","font":"Inter-Regular","options":["x"],"value":["x"]}"#,
            C::InvalidValue,
            "value",
        ),
        (
            r#"{"type":"field","name":"t","kind":"text","font":"Inter-Regular","value":["x"]}"#,
            C::InvalidValue,
            "value",
        ),
        (
            r#"{"type":"field","name":"r","kind":"radio","value":["x"]}"#,
            C::InvalidValue,
            "value",
        ),
        (
            r#"{"type":"field","name":"t","kind":"text","font":"Inter-Regular","value":[1]}"#,
            C::InvalidType,
            "value[0]",
        ),
    ] {
        assert_eq!(one(&doc(node)), (code, format!("{f}.{path}")), "{node}");
    }
    let text = |format: &str, value: &str| {
        doc(&format!(
            r#"{{"type":"field","name":"t","kind":"text","font":"Inter-Regular","format":{format}{value}}}"#
        ))
    };
    for (format, value) in [
        (
            r#"{"type":"number","decimals":0,"separators":"1.234,56","negative":"parensRed","currency":"€","currencyBefore":false}"#,
            r#","value":"-1234.5""#,
        ),
        (r#"{"type":"percent","decimals":1}"#, r#","value":"0.125""#),
        (
            r#"{"type":"date","pattern":"dd/mm/yyyy"}"#,
            r#","value":"2026-10-14""#,
        ),
        (
            r#"{"type":"time","pattern":"hh:MM tt"}"#,
            r#","value":"18:30""#,
        ),
        (r#"{"type":"zip"}"#, r#","value":"02134""#),
        (r#"{"type":"ssn"}"#, ""),
        (
            r#"{"type":"time","pattern":"HH:MM:ss"}"#,
            r#","value":"2026-10-14T18:30:05""#,
        ),
    ] {
        assert_eq!(run(&text(format, value)), vec![], "{format}");
    }
    let pattern = |n: usize| format!(r#"{{"type":"date","pattern":"{}"}}"#, "d/".repeat(n / 2));
    assert_eq!(run(&text(&pattern(64), "")), vec![]);
    assert_eq!(
        one(&text(&pattern(66), "")),
        (C::InvalidValue, format!("{f}.format.pattern"))
    );
    assert_eq!(
        one(&text(
            r#"{"type":"date","pattern":"dd"}"#,
            r#","value":"18:30""#
        )),
        (C::InvalidValue, format!("{f}.value"))
    );
    for (format, value, code, path) in [
        (
            r#"{"type":"number"}"#,
            r#","value":"1,000""#,
            C::InvalidValue,
            "value",
        ),
        (
            r#"{"type":"date","pattern":"dd"}"#,
            r#","value":"2026-02-30""#,
            C::InvalidValue,
            "value",
        ),
        (
            r#"{"type":"zip"}"#,
            r#","value":"1234""#,
            C::InvalidValue,
            "value",
        ),
        (r#"{"type":"date"}"#, "", C::MissingField, "format.pattern"),
        (
            r#"{"type":"date","pattern":"dd\");app.alert(1);//"}"#,
            "",
            C::InvalidValue,
            "format.pattern",
        ),
        (
            r#"{"type":"time","pattern":"dd HH"}"#,
            "",
            C::InvalidValue,
            "format.pattern",
        ),
        (
            r#"{"type":"number","currency":"\""}"#,
            "",
            C::InvalidValue,
            "format.currency",
        ),
        (
            r#"{"type":"number","currency":"\n"}"#,
            "",
            C::InvalidValue,
            "format.currency",
        ),
        (
            r#"{"type":"number","pattern":"dd"}"#,
            "",
            C::InvalidValue,
            "format.pattern",
        ),
        (
            r#"{"type":"percent","currency":"$"}"#,
            "",
            C::InvalidValue,
            "format.currency",
        ),
        (
            r#"{"type":"zip","decimals":2}"#,
            "",
            C::InvalidValue,
            "format.decimals",
        ),
        (
            r#"{"type":"number","decimals":11}"#,
            "",
            C::OutOfRange,
            "format.decimals",
        ),
        (
            r#"{"type":"number","decimals":-1}"#,
            "",
            C::OutOfRange,
            "format.decimals",
        ),
        (
            r#"{"type":"phone"}"#,
            r#","multiline":true"#,
            C::InvalidValue,
            "format",
        ),
        (
            r#"{"type":"phone"}"#,
            r#","password":true"#,
            C::InvalidValue,
            "format",
        ),
        (r#"{"type":"money"}"#, "", C::InvalidValue, "format.type"),
    ] {
        assert_eq!(
            one(&text(format, value)),
            (code, format!("{f}.{path}")),
            "{format}"
        );
    }
    assert_eq!(
        one(&doc(
            r#"{"type":"field","name":"s","kind":"select","font":"Inter-Regular","options":["1"],"format":{"type":"zip"}}"#
        )),
        (C::InvalidValue, format!("{f}.format"))
    );
    let select = |options: &[String]| {
        doc(&format!(
            r#"{{"type":"field","name":"s","kind":"select","font":"Inter-Regular","options":{}}}"#,
            serde_json::to_string(options).unwrap()
        ))
    };
    assert_eq!(
        one(&select(&vec!["o".into(); 1001])),
        (C::InvalidValue, format!("{f}.options"))
    );
    assert_eq!(
        one(&select(&["o".into(), "x".repeat(1001)])),
        (C::InvalidValue, format!("{f}.options[1]"))
    );
    let text = |n: usize| {
        doc(&format!(
            r#"{{"type":"field","name":"t","kind":"text","font":"Inter-Regular","value":"{}"}}"#,
            "é".repeat(n)
        ))
    };
    assert_eq!(run(&text(8000)), vec![]);
    assert_eq!(one(&text(8001)), (C::InvalidValue, format!("{f}.value")));
    let dup = doc(
        r#"{"type":"field","name":"a","kind":"checkbox"},{"type":"field","name":"a","kind":"checkbox"}"#,
    );
    assert_eq!(
        one(&dup),
        (C::DuplicateId, "pages[0].children[1].name".to_string())
    );
    let ok = doc(r#"{"type":"field","name":"a.b","kind":"checkbox"},
           {"type":"field","name":"a.c.d","kind":"checkbox"},
           {"type":"field","name":"a.r","kind":"radio","value":"1"},
           {"type":"field","name":"a.r","kind":"radio","value":"2"},
           {"type":"field","name":"b","kind":"checkbox"}"#);
    assert_eq!(run(&ok), vec![]);
    for pair in [
        r#""a","a.b""#,
        r#""a.b","a""#,
        r#""a.b","a.b.c""#,
        r#""a.b.c","a.b""#,
    ] {
        let (first, second) = pair.split_once(',').unwrap();
        let dup = doc(&format!(
            r#"{{"type":"field","name":{first},"kind":"checkbox"}},{{"type":"field","name":{second},"kind":"checkbox"}}"#
        ));
        assert_eq!(
            one(&dup),
            (C::DuplicateId, "pages[0].children[1].name".to_string()),
            "{pair}"
        );
    }
    let bad = format!("a.{}", "b".repeat(129));
    let errs = run(&doc(&format!(
        r#"{{"type":"field","name":"{bad}","kind":"checkbox"}},{{"type":"field","name":"a","kind":"checkbox"}},{{"type":"field","name":"{bad}","kind":"checkbox"}}"#
    )));
    assert_eq!(
        errs.iter()
            .map(|e| (e.code, e.path.as_str()))
            .collect::<Vec<_>>(),
        [
            (C::InvalidValue, "pages[0].children[0].name"),
            (C::InvalidValue, "pages[0].children[2].name"),
        ]
    );
    let (code, path) = one(&doc(
        r#"{"type":"field","link":"https://x.ro","name":"a","kind":"checkbox"}"#,
    ));
    assert_eq!(
        (code, path.as_str()),
        (C::UnknownField, "pages[0].children[0].link")
    );
}

#[test]
fn payloads_sit_on_their_nodes() {
    let ok = doc(
        r#"{"type":"note","contents":"x","id":"n","style":{"margin":{"top":4}}},
           {"type":"field","kind":"checkbox","name":"c","checked":true,"style":{"width":20}},
           {"type":"note","style":{"width":10},"open":true,"contents":"y"}"#,
    );
    assert_eq!(run(&ok), vec![]);
    let n = "pages[0].children[0]";
    for (node, code, path) in [
        (
            r#"{"type":"box","contents":"x"}"#,
            C::UnknownField,
            "contents",
        ),
        (
            r#"{"type":"text","runs":[],"name":"a"}"#,
            C::UnknownField,
            "name",
        ),
        (
            r#"{"type":"note","contents":"x","file":"a.txt"}"#,
            C::UnknownField,
            "file",
        ),
        (
            r#"{"type":"note","contents":"x","zz":1}"#,
            C::UnknownField,
            "",
        ),
        (
            r#"{"type":"field","name":"c","kind":"checkbox","checked":"yes"}"#,
            C::InvalidType,
            "checked",
        ),
        (
            r#"{"type":"field","name":"f","kind":"text","font":"Inter-Regular","format":{"type":"number","decimals":"x"}}"#,
            C::InvalidType,
            "format.decimals",
        ),
        (r#"{"type":"field","kind":"text"}"#, C::MissingField, "name"),
        (
            r#"{"type":"note","field":{"contents":"x"}}"#,
            C::UnknownField,
            "",
        ),
        (
            r#"{"type":"note","contents":"x","contents":"y"}"#,
            C::ParseError,
            "",
        ),
    ] {
        let (got, at) = one(&doc(node));
        let want = match path {
            "" => n.to_string(),
            _ => format!("{n}.{path}"),
        };
        assert_eq!((got, at), (code, want), "{node}");
    }
}

#[test]
fn notes() {
    let ok = doc(r#"{"type":"note","contents":"x"},
           {"type":"note","id":"n","style":{"position":"absolute"},"pages":"first","debug":true,
            "contents":"y","author":"Ana","color":[0,0.5,1,1],"open":true},
           {"type":"table","columns":[{"width":"auto"}],"headerRows":0,"rows":[
              {"cells":[{"children":[{"type":"note","contents":"z"}]}]}]}"#);
    assert_eq!(run(&ok), vec![]);
    let n = "pages[0].children[0]";
    for (node, code, path) in [
        (
            r#"{"type":"note","contents":""}"#,
            C::InvalidValue,
            "contents",
        ),
        (
            r#"{"type":"note","contents":"x","color":[2,0,0,1]}"#,
            C::OutOfRange,
            "color",
        ),
        (r#"{"type":"note"}"#, C::MissingField, "contents"),
        (
            r#"{"type":"note","link":"https://x.ro","contents":"x"}"#,
            C::UnknownField,
            "link",
        ),
        (
            r#"{"type":"note","contents":"x","icon":"Key"}"#,
            C::InvalidValue,
            "icon",
        ),
    ] {
        let want = if path.is_empty() {
            n.to_string()
        } else {
            format!("{n}.{path}")
        };
        assert_eq!(one(&doc(node)), (code, want), "{node}");
    }
}

#[test]
fn note_runs_are_checked() {
    let with_run = |r: &str| {
        doc(&format!(
            r#"{{"type":"text","runs":[{{"text":"a","font":"Inter-Regular","size":10}},{{"font":"Inter-Regular","size":10{r}}}]}}"#
        ))
    };
    let p = "pages[0].children[0].runs[1]";
    for ok in [
        r#","kind":"note","contents":"x""#,
        r#","kind":"note","contents":"x","author":"Ana","color":[0,0,1,1],"open":true,"link":"https://x.ro""#,
        r#","kind":"note","contents":"x","verticalAlign":"super""#,
    ] {
        assert_eq!(run(&with_run(ok)), vec![], "{ok}");
    }
    for (bad, code, path) in [
        (
            r#","text":"x","kind":"note","contents":"x""#,
            C::UnknownField,
            "text",
        ),
        (
            r#","kind":"note","contents":"x","src":"logo""#,
            C::UnknownField,
            "src",
        ),
        (
            r#","kind":"note","contents":"x","file":"a.txt""#,
            C::UnknownField,
            "file",
        ),
        (
            r#","kind":"note","contents":"""#,
            C::InvalidValue,
            "contents",
        ),
        (r#","kind":"note""#, C::MissingField, "contents"),
        (
            r#","kind":"note","contents":"x","icon":"Key""#,
            C::InvalidValue,
            "icon",
        ),
        (
            r#","kind":"note","contents":"x","verticalAlign":"middle""#,
            C::InvalidValue,
            "verticalAlign",
        ),
    ] {
        let (c, got) = one(&with_run(bad));
        assert_eq!((c, got), (code, format!("{p}.{path}")), "{bad}");
    }
}

#[test]
fn decoration_thickness_and_colour_are_checked() {
    let (code, path) = one(&doc(
        r#"{"type":"text","runs":[{"text":"x","font":"Inter-Regular","size":10,"decorationThickness":0}]}"#,
    ));
    assert_eq!(
        (code, path.as_str()),
        (
            C::OutOfRange,
            "pages[0].children[0].runs[0].decorationThickness"
        )
    );
    let (code, path) = one(&doc(
        r#"{"type":"text","runs":[{"text":"x","font":"Inter-Regular","size":10,"decorationColor":[2,0,0,1]}]}"#,
    ));
    assert_eq!(
        (code, path.as_str()),
        (
            C::OutOfRange,
            "pages[0].children[0].runs[0].decorationColor"
        )
    );
}

#[test]
fn image_object_position_is_checked() {
    let image = |position: &str| {
        doc(&format!(
            r#"{{"type":"image","src":"logo","objectPosition":{position}}}"#
        ))
    };
    for ok in [
        r#"["left","top"]"#,
        r#"["center","center"]"#,
        r#"["right","bottom"]"#,
        r#"["25%","-10.5%"]"#,
        r"[10,-4.5]",
        r#"["center","bottom"]"#,
    ] {
        assert_eq!(run(&image(ok)), vec![], "{ok}");
    }
    for (bad, field) in [
        (r#"["top","center"]"#, "[0]"),
        (r#"["center","left"]"#, "[1]"),
        (r#"["middle","center"]"#, "[0]"),
        (r#"["10pt","center"]"#, "[0]"),
        (r#"["center","+5%"]"#, "[1]"),
    ] {
        let (code, path) = one(&image(bad));
        let want = format!("pages[0].children[0].objectPosition{field}");
        assert_eq!(
            (code, path.as_str()),
            (C::InvalidValue, want.as_str()),
            "{bad}"
        );
    }
    for (bad, want) in [
        (r#"["left"]"#, C::InvalidValue),
        (r#"["left","top","center"]"#, C::InvalidValue),
        (r#"{"x":"left"}"#, C::InvalidType),
    ] {
        let (code, path) = one(&image(bad));
        assert_eq!(
            (code, path.as_str()),
            (want, "pages[0].children[0].objectPosition"),
            "{bad}"
        );
    }
    let (code, path) = one(&image(r#"[true,"center"]"#));
    assert_eq!(
        (code, path.as_str()),
        (C::InvalidType, "pages[0].children[0].objectPosition[0]")
    );
    let (code, path) = one(&doc(r#"{"type":"box","objectPosition":["left","center"]}"#));
    assert_eq!(
        (code, path.as_str()),
        (C::UnknownField, "pages[0].children[0].objectPosition")
    );
}

#[test]
fn image_object_position_is_bounded() {
    let image = |position: &str| {
        doc(&format!(
            r#"{{"type":"image","src":"logo","objectPosition":{position}}}"#
        ))
    };
    for ok in [
        r"[1000000,-1000000]",
        r"[-1000000,1000000]",
        r#"["10000%","-10000%"]"#,
        r#"["-10000%","10000%"]"#,
        r#"["9999.99%",0]"#,
    ] {
        assert_eq!(run(&image(ok)), vec![], "{ok}");
    }
    for (bad, field) in [
        (r#"[1000000.5,"center"]"#, "[0]"),
        (r#"["center",-2000000]"#, "[1]"),
        (r#"[1e30,"center"]"#, "[0]"),
        (r#"["10000.5%","center"]"#, "[0]"),
        (r#"["center","-99999%"]"#, "[1]"),
        (
            r#"["9999999999999999999999999999999999999%","center"]"#,
            "[0]",
        ),
        (
            r#"["center","9999999999999999999999999999999999999%"]"#,
            "[1]",
        ),
    ] {
        let (code, path) = one(&image(bad));
        let want = format!("pages[0].children[0].objectPosition{field}");
        assert_eq!(
            (code, path.as_str()),
            (C::OutOfRange, want.as_str()),
            "{bad}"
        );
    }
    let errs = run(&image(r#"["-20000%",2000000]"#));
    let paths: Vec<_> = errs.iter().map(|e| (e.code, e.path.as_str())).collect();
    assert_eq!(
        paths,
        [
            (C::OutOfRange, "pages[0].children[0].objectPosition[0]"),
            (C::OutOfRange, "pages[0].children[0].objectPosition[1]"),
        ]
    );
}

#[test]
fn debug_is_a_boolean_on_nodes_with_a_box() {
    let ok = doc(r#"{"type":"box","debug":true,"children":[
            {"type":"text","debug":true,"runs":[{"text":"x","font":"Inter-Regular","size":10}]},
            {"type":"image","debug":false,"src":"logo"},
            {"type":"spacer","debug":true},
            {"type":"field","debug":true,"name":"a","kind":"checkbox"},
            {"type":"table","debug":true,"columns":[{"width":10}],
             "rows":[{"debug":true,"cells":[{"debug":true}]}]}]}"#);
    assert_eq!(run(&ok), []);
    let (code, path) = one(&doc(r#"{"type":"pageBreak","debug":true}"#));
    assert_eq!(
        (code, path.as_str()),
        (C::UnknownField, "pages[0].children[0].debug")
    );
    let (code, path) = one(&doc(r#"{"type":"box","debug":"yes"}"#));
    assert_eq!(
        (code, path.as_str()),
        (C::InvalidType, "pages[0].children[0].debug")
    );
}

/// Far past the ±10000 % bound: resolved, it overflowed f32.
const HUGE_PERCENT: &str = r#""9999999999999999999999999999999999999%""#;

#[test]
fn lengths_and_numbers_at_their_bounds_are_valid() {
    let box_ = |style: &str| format!(r#"{{"type":"box","style":{{{style}}}}}"#);
    let nodes = [
        box_(r#""width":"10000%","height":1000000,"minWidth":"10000%","maxHeight":1000000,"flexBasis":"10000%""#),
        box_(r#""margin":{"top":-1000000,"left":"-10000%","right":"10000%"},"padding":{"top":1000000,"left":"10000%"}"#),
        box_(r#""position":"absolute","inset":{"top":"-10000%","left":-1000000,"bottom":1000000}"#),
        box_(r#""gap":"10000%","rowGap":1000000,"flexGrow":1000000,"flexShrink":1000000,"aspectRatio":0.000001"#),
        box_(r#""borderWidth":{"top":1000000},"borderRadius":{"topLeft":1000000},"aspectRatio":1000000"#),
        box_(r#""display":"grid","gridTemplateColumns":[1000000,"10000%","1000000fr",{"min":"10000%","max":1000000},{"fitContent":"10000%"}],"gridAutoRows":[{"fitContent":1000000}]"#),
        box_(r#""transformOrigin":["-10000%",1000000],"transform":[{"rotate":-1000000},{"translate":["10000%",-1000000]},{"scale":[1000000,-1000000]},{"rotate":1000000},{"skew":[89.9,-89.9]},{"matrix":[1000000,-1000000,1000000,-1000000,1000000,-1000000]}]"#),
        r#"{"type":"table","style":{"borderCollapse":"separate","borderSpacing":1000000},"columns":[{"width":1000000},{"width":"1000000fr"}],
            "rows":[{"style":{"minHeight":1000000},"cells":[{},{}]}]}"#
            .into(),
        r#"{"type":"box","break":{"minPresenceAhead":1000000}}"#.into(),
    ];
    assert_eq!(run(&doc(&nodes.join(","))), vec![]);
}

#[test]
fn lengths_and_numbers_are_bounded() {
    for (node, path) in [
        (format!(r#"{{"type":"box","style":{{"width":{HUGE_PERCENT}}}}}"#), "style.width"),
        (r#"{"type":"box","style":{"height":"10000.5%"}}"#.into(), "style.height"),
        (r#"{"type":"box","style":{"maxWidth":"20000%"}}"#.into(), "style.maxWidth"),
        (format!(r#"{{"type":"box","style":{{"flexBasis":{HUGE_PERCENT}}}}}"#), "style.flexBasis"),
        (format!(r#"{{"type":"box","style":{{"margin":{{"left":{HUGE_PERCENT}}}}}}}"#), "style.margin.left"),
        (r#"{"type":"box","style":{"margin":{"top":"-10001%"}}}"#.into(), "style.margin.top"),
        (r#"{"type":"box","style":{"padding":{"right":"10001%"}}}"#.into(), "style.padding.right"),
        (r#"{"type":"box","style":{"position":"absolute","inset":{"bottom":"-10001%"}}}"#.into(), "style.inset.bottom"),
        (r#"{"type":"box","style":{"columnGap":"10001%"}}"#.into(), "style.columnGap"),
        (format!(r#"{{"type":"box","style":{{"transform":[{{"translate":[0,{HUGE_PERCENT}]}}]}}}}"#), "style.transform[0].translate[1]"),
        (r#"{"type":"box","style":{"transformOrigin":["-10001%",0]}}"#.into(), "style.transformOrigin[0]"),
        (r#"{"type":"box","style":{"display":"grid","gridTemplateColumns":[10,{"repeat":2,"tracks":[10,"10001%"]}]}}"#.into(), "style.gridTemplateColumns[1].tracks[1]"),
        (r#"{"type":"box","style":{"display":"grid","gridAutoColumns":[{"fitContent":"10001%"}]}}"#.into(), "style.gridAutoColumns[0].fitContent"),
        (r#"{"type":"box","style":{"width":1000000.5}}"#.into(), "style.width"),
        (r#"{"type":"box","style":{"minHeight":1e30}}"#.into(), "style.minHeight"),
        (r#"{"type":"box","style":{"margin":{"bottom":-1e30}}}"#.into(), "style.margin.bottom"),
        (r#"{"type":"box","style":{"position":"absolute","inset":{"left":2000000}}}"#.into(), "style.inset.left"),
        (r#"{"type":"box","style":{"padding":{"top":3e38}}}"#.into(), "style.padding.top"),
        (r#"{"type":"box","style":{"gap":1e7}}"#.into(), "style.gap"),
        (r#"{"type":"box","style":{"display":"grid","gridTemplateRows":[{"min":0,"max":1e9}]}}"#.into(), "style.gridTemplateRows[0].max"),
        (r#"{"type":"box","style":{"display":"grid","gridTemplateColumns":["1000001fr"]}}"#.into(), "style.gridTemplateColumns[0]"),
        (r#"{"type":"box","style":{"transform":[{"translate":[-1e30,0]}]}}"#.into(), "style.transform[0].translate[0]"),
        (r#"{"type":"box","style":{"transformOrigin":[0,1e30]}}"#.into(), "style.transformOrigin[1]"),
        (r#"{"type":"box","style":{"borderWidth":{"left":1e39}}}"#.into(), "style.borderWidth.left"),
        (r#"{"type":"box","style":{"borderRadius":1e39}}"#.into(), "style.borderRadius"),
        (r#"{"type":"box","style":{"borderRadius":{"bottomLeft":2e6}}}"#.into(), "style.borderRadius.bottomLeft"),
        (r#"{"type":"box","break":{"minPresenceAhead":1e39}}"#.into(), "break.minPresenceAhead"),
        (r#"{"type":"box","style":{"flexGrow":1e39}}"#.into(), "style.flexGrow"),
        (r#"{"type":"box","style":{"flexShrink":2e6}}"#.into(), "style.flexShrink"),
        (r#"{"type":"box","style":{"aspectRatio":1e-30}}"#.into(), "style.aspectRatio"),
        (r#"{"type":"box","style":{"aspectRatio":1e39}}"#.into(), "style.aspectRatio"),
        (r#"{"type":"box","style":{"transform":[{"rotate":1e39}]}}"#.into(), "style.transform[0].rotate"),
        (r#"{"type":"box","style":{"transform":[{"rotate":-2e6}]}}"#.into(), "style.transform[0].rotate"),
        (r#"{"type":"box","style":{"transform":[{"scale":[1,3e38]}]}}"#.into(), "style.transform[0].scale[1]"),
        (r#"{"type":"box","style":{"transform":[{"matrix":[1,0,0,1,0,-1e30]}]}}"#.into(), "style.transform[0].matrix[5]"),
        (r#"{"type":"table","columns":[{"width":1e39}],"rows":[]}"#.into(), "columns[0].width"),
        (r#"{"type":"table","columns":[{"width":10},{"width":"2000000fr"}],"rows":[]}"#.into(), "columns[1].width"),
        (r#"{"type":"table","columns":[{"width":10}],"rows":[{"style":{"minHeight":1e39},"cells":[{}]}]}"#.into(), "rows[0].style.minHeight"),
        (r#"{"type":"table","style":{"borderCollapse":"separate","borderSpacing":1e39},"columns":[{"width":10}],"rows":[]}"#.into(), "style.borderSpacing"),
        (r#"{"type":"table","columns":[{"width":10}],"rows":[{"cells":[{"style":{"padding":{"left":"10001%"}}}]}]}"#.into(), "rows[0].cells[0].style.padding.left"),
        (r#"{"type":"text","runs":[{"text":"x","font":"Inter-Regular","size":10,"letterSpacing":1e39}]}"#.into(), "runs[0].letterSpacing"),
        (r#"{"type":"text","style":{"textIndent":1e39},"runs":[{"text":"x","font":"Inter-Regular","size":10}]}"#.into(), "style.textIndent"),
    ] {
        let (code, got) = one(&doc(&node));
        let want = format!("pages[0].children[0].{path}");
        assert_eq!((code, got.as_str()), (C::OutOfRange, want.as_str()), "{node}");
    }
}

#[test]
fn out_of_range_messages_state_the_range() {
    let errs = run(&doc(&format!(
        r#"{{"type":"box","style":{{"width":{HUGE_PERCENT},"margin":{{"top":-2e6}},"padding":{{"left":-1}},"flexGrow":2e6,"gridTemplateColumns":["2000000fr"]}}}}"#
    )));
    let got: Vec<_> = errs
        .iter()
        .map(|e| (e.path.rsplit('.').next().unwrap(), e.message.as_str()))
        .collect();
    assert_eq!(
        got,
        [
            ("flexGrow", "must be at most 1000000"),
            ("width", "percentages must be within [0%, 10000%]"),
            ("left", "must be non-negative"),
            ("top", "points must be within [-1000000, 1000000]"),
            (
                "gridTemplateColumns[0]",
                "flexible sizes must be within [0fr, 1000000fr]"
            ),
        ]
    );
}

/// The images `logo` (alpha), `photo` (opaque) and `veil` (an SVG drawn
/// at half opacity).
fn images_1b() -> ImageStore {
    let mut images = ImageStore::new();
    images.insert("logo", fixture("images/logo.png"));
    images.insert("photo", fixture("images/photo.jpg"));
    images.insert(
        "veil",
        &br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" opacity="0.5"/></svg>"#[..],
    );
    images.insert(
        "faint",
        &br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><text y="8">a<tspan fill-opacity="0.5">b</tspan></text></svg>"#[..],
    );
    images.insert(
        "opaque-text",
        &br#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><text y="8" fill="red">ab</text></svg>"#[..],
    );
    images
}

/// [`crate::validate_with_options`] for a render as PDF/A-1b with
/// [`images_1b`].
fn validate_1b(doc: &str) -> Vec<ValidationError> {
    let options = crate::RenderOptions::default().with_pdf_a_level(crate::PdfALevel::A1b);
    crate::validate_with_options(
        doc.as_bytes(),
        InputFormat::Json,
        &options,
        &fonts(),
        Some(&images_1b()),
    )
}

/// Renders `doc` as PDF/A-1b with [`images_1b`].
fn render_1b(doc: &str) -> Result<Vec<u8>, crate::InkoxideError> {
    let images = images_1b();
    let options = crate::RenderOptions::default().with_pdf_a_level(crate::PdfALevel::A1b);
    crate::render(
        doc.as_bytes(),
        InputFormat::Json,
        &options,
        &fonts(),
        &images,
    )
}

#[test]
fn gradients_and_shadows() {
    let boxed = |style: &str| doc(&format!(r#"{{"type":"box","style":{{{style}}}}}"#));
    let two = r##""stops":[{"color":"#000"},{"color":"#fff"}]"##;
    for style in [
        format!(r#""backgroundGradient":{{"linear":{{{two}}}}}"#),
        format!(r#""backgroundGradient":{{"linear":{{"angle":-45,{two}}}}}"#),
        format!(r#""backgroundGradient":{{"linear":{{"to":"top-left",{two}}}}}"#),
        format!(r#""backgroundGradient":{{"radial":{{"shape":"circle","at":["10%",-5],{two}}}}}"#),
        r##""boxShadow":[{"x":-1,"y":2,"blur":3,"spread":-4,"color":"#000","inset":true}]"##.into(),
    ] {
        assert_eq!(run(&boxed(&style)), vec![], "{style}");
    }
    let at = "pages[0].children[0].style";
    for (style, code, path) in [
        (
            format!(r#""backgroundGradient":{{"linear":{{"angle":1,"to":"top-left",{two}}}}}"#),
            C::InvalidValue,
            "backgroundGradient.linear.to",
        ),
        (
            r##""backgroundGradient":{"linear":{"stops":[{"color":"#000"}]}}"##.into(),
            C::OutOfRange,
            "backgroundGradient.linear.stops",
        ),
        (
            r##""backgroundGradient":{"radial":{"stops":[{"color":"#000"},{"color":"#fff","offset":2}]}}"##
                .into(),
            C::OutOfRange,
            "backgroundGradient.radial.stops[1].offset",
        ),
        (
            format!(r#""backgroundGradient":{{"radial":{{"at":[0,2e9],{two}}}}}"#),
            C::OutOfRange,
            "backgroundGradient.radial.at[1]",
        ),
        (
            format!(r#""backgroundGradient":{{"conic":{{{two}}}}}"#),
            C::InvalidValue,
            "backgroundGradient",
        ),
        (r#""boxShadow":[]"#.into(), C::OutOfRange, "boxShadow"),
        (
            r##""boxShadow":[{"color":"#000","blur":-1}]"##.into(),
            C::OutOfRange,
            "boxShadow[0].blur",
        ),
        (
            r##""boxShadow":[{"color":"#000","x":2e9}]"##.into(),
            C::OutOfRange,
            "boxShadow[0].x",
        ),
    ] {
        assert_eq!(one(&boxed(&style)), (code, format!("{at}.{path}")), "{style}");
    }
    for (key, value) in [
        ("backgroundGradient", format!(r#"{{"linear":{{{two}}}}}"#)),
        ("boxShadow", r##"[{"color":"#000"}]"##.into()),
    ] {
        let cell = doc(&format!(
            r#"{{"type":"table","columns":[{{"width":10}}],"rows":[{{"cells":[{{"style":{{"{key}":{value}}}}}]}}]}}"#
        ));
        assert_eq!(
            one(&cell),
            (
                C::StyleNotApplicable,
                format!("pages[0].children[0].rows[0].cells[0].style.{key}")
            )
        );
    }
}

#[test]
fn pdf_a_1b_rejects_transparency_at_its_path() {
    let text = |run: &str| {
        format!(
            r#"{{"type":"text","runs":[{{"text":"x","font":"Inter-Regular","size":10{run}}}]}}"#
        )
    };
    let cases = [
        (text(r#","color":[0,0,0,0.5]"#), "children[0].runs[0].color", "a colour with alpha"),
        (text(r#","color":[0,0,0,0]"#), "children[0].runs[0].color", "a colour with alpha"),
        (
            text(r#","decoration":"underline","decorationColor":[1,0,0,0.9]"#),
            "children[0].runs[0].decorationColor",
            "a colour with alpha",
        ),
        (
            r#"{"type":"box","style":{"borderWidth":{"top":1},"borderColor":{"top":[0,0,0,0.5]}}}"#.into(),
            "children[0].style.borderColor.top",
            "a colour with alpha",
        ),
        (
            r#"{"type":"box","style":{"backgroundColor":[0,0,0,0.5]}}"#.into(),
            "children[0].style.backgroundColor",
            "a colour with alpha",
        ),
        (
            r#"{"type":"table","columns":[{"width":10}],"rows":[{"style":{"backgroundColor":[0,0,0,0.5]},"cells":[{}]}]}"#.into(),
            "children[0].rows[0].style.backgroundColor",
            "a colour with alpha",
        ),
        (
            r#"{"type":"box","style":{"opacity":0.5}}"#.into(),
            "children[0].style.opacity",
            "an `opacity`",
        ),
        (
            r##"{"type":"box","style":{"boxShadow":[{"color":"#000"},{"blur":2,"color":"#000"}]}}"##.into(),
            "children[0].style.boxShadow[1].blur",
            "a shadow with `blur`",
        ),
        (
            r##"{"type":"box","style":{"backgroundGradient":{"linear":{"stops":[{"color":"#000"},{"color":[0,0,0,0]}]}}}}"##.into(),
            "children[0].style.backgroundGradient.linear.stops[1].color",
            "a colour with alpha",
        ),
        (r#"{"type":"box","debug":true}"#.into(), "children[0].debug", "`debug`"),
        (
            r#"{"type":"table","columns":[{"width":10}],"rows":[{"cells":[{"debug":true}]}]}"#.into(),
            "children[0].rows[0].cells[0].debug",
            "`debug`",
        ),
        (
            r#"{"type":"image","src":"logo"}"#.into(),
            "children[0].src",
            "image `logo` (partial alpha;",
        ),
        (
            r#"{"type":"image","src":"veil"}"#.into(),
            "children[0].src",
            "image `veil` (group opacity)",
        ),
        (
            r#"{"type":"image","src":"faint"}"#.into(),
            "children[0].src",
            "image `faint` (fill or stroke opacity)",
        ),
        (
            r#"{"type":"box","backgroundImage":{"src":"logo"},"style":{"width":10,"height":10}}"#
                .into(),
            "children[0].backgroundImage.src",
            "image `logo` (partial alpha;",
        ),
        (
            r#"{"type":"text","runs":[{"font":"Inter-Regular","size":10,"kind":"image","src":"logo"}]}"#
                .into(),
            "children[0].runs[0].src",
            "image `logo` (partial alpha;",
        ),
        (
            format!(r#"{{"type":"box","children":[{},{{"type":"box","style":{{"opacity":0.5}}}}]}}"#, text(r#","color":[0,0,0,0.5]"#)),
            "children[0].children[0].runs[0].color",
            "a colour with alpha",
        ),
    ];
    for (child, path, what) in cases {
        let d = doc(&child);
        let errors = validate(d.as_bytes(), InputFormat::Json, &fonts(), &images_1b());
        assert_eq!(errors, [], "{child}");
        let e = match render_1b(&doc(&child)) {
            Err(crate::InkoxideError::Validation(e)) => e,
            other => panic!("{child}: {:?}", other.map(|_| ())),
        };
        assert_eq!(validate_1b(&d), std::slice::from_ref(&e), "{child}");
        assert_eq!(e.code, C::PdfaConflict, "{child}");
        assert_eq!(e.path, format!("pages[0].{path}"), "{child}");
        assert!(
            e.message
                .starts_with("PDF/A-1b does not allow transparency"),
            "{}",
            e.message
        );
        assert!(e.message.contains(what), "{}", e.message);
    }
    let e = render_1b(r#"{"version":2,"pages":[{"size":{"width":10,"height":10},"debug":true}]}"#)
        .unwrap_err();
    assert_eq!(
        (e.code(), e.to_string().contains("pages[0].debug")),
        ("PDFA_CONFLICT", true)
    );

    for child in [
        r#"{"type":"box","style":{"backgroundColor":[0,0,0,0]}}"#,
        r#"{"type":"box","style":{"opacity":0},"children":[{"type":"image","src":"photo"}]}"#,
        r#"{"type":"image","src":"photo"}"#,
        r#"{"type":"image","src":"opaque-text"}"#,
        r#"{"type":"box","backgroundImage":{"src":"photo"},"style":{"width":10,"height":10}}"#,
        r#"{"type":"field","name":"a","kind":"checkbox","color":[0,0,0,0.5]}"#,
        r#"{"type":"text","runs":[{"font":"Inter-Regular","size":10,"kind":"image","src":"photo"}]}"#,
    ] {
        render_1b(&doc(child)).unwrap_or_else(|e| panic!("{child}: {e}"));
    }
    let emoji = |id: &str| {
        format!(
            r#"{{"version":2,"emojiImages":{{"😀":"{id}"}},"pages":[{{"size":{{"width":10,"height":10}}}}]}}"#
        )
    };
    let e = render_1b(&emoji("logo")).unwrap_err();
    assert_eq!(
        (e.code(), e.to_string().contains("emojiImages.😀")),
        ("PDFA_CONFLICT", true),
        "{e}"
    );
    render_1b(&emoji("photo")).unwrap();
    render_1b(
        r#"{"version":2,"pages":[{"size":{"width":10,"height":10},"backgroundColor":[1,0,0,0.5]}]}"#,
    )
    .unwrap();
    let e = render_1b(&doc(r#"{"type":"box","debug":true,"style":{"width":-1}}"#)).unwrap_err();
    assert_eq!(e.code(), "OUT_OF_RANGE");
}

/// PDF/A-1b writes binary alpha (a GIF's transparency) as a stencil mask,
/// and with `flatten_alpha` draws partial alpha on white, without a soft
/// mask either way; other levels keep the soft mask.
#[test]
fn pdf_a_1b_masks_binary_alpha_and_flattens_partial_alpha_when_asked() {
    let mut images = images_1b();
    images.insert("gif", fixture("images/anim.gif"));
    let render = |src: &str, options: &crate::RenderOptions| {
        let d = doc(&format!(r#"{{"type":"image","src":"{src}"}}"#));
        let errors = crate::validate_with_options(
            d.as_bytes(),
            InputFormat::Json,
            options,
            &fonts(),
            Some(&images),
        );
        let pdf = crate::render(d.as_bytes(), InputFormat::Json, options, &fonts(), &images);
        assert_eq!(errors.is_empty(), pdf.is_ok(), "{src}: {errors:?}");
        pdf.map(|pdf| {
            let has = |key: &[u8]| pdf.windows(key.len()).any(|w| w == key);
            (has(b"/SMask"), has(b"/ImageMask true"), has(b"/Mask "))
        })
    };
    let one_b = crate::RenderOptions::default().with_pdf_a_level(crate::PdfALevel::A1b);
    let flatten = one_b.clone().with_flatten_alpha(true);
    let two_b = crate::RenderOptions::default()
        .with_pdf_a_level(crate::PdfALevel::A2b)
        .with_flatten_alpha(true);
    assert_eq!(render("gif", &one_b).unwrap(), (false, true, true));
    assert_eq!(render("gif", &flatten).unwrap(), (false, true, true));
    assert_eq!(render("gif", &two_b).unwrap(), (true, false, false));
    let e = render("logo", &one_b).unwrap_err();
    assert!(e.to_string().contains("`flattenAlpha`"), "{e}");
    assert_eq!(render("logo", &flatten).unwrap(), (false, false, false));
    assert_eq!(render("logo", &two_b).unwrap(), (true, false, false));
}

/// With the render's options, validation reports their own problems too,
/// at `options.` paths, and takes a deferred font as registered.
#[test]
fn validation_with_options_reports_what_the_render_would() {
    let check = |d: &str, options: &crate::RenderOptions| {
        crate::validate_with_options(d.as_bytes(), InputFormat::Json, options, &fonts(), None)
    };
    let plain = crate::RenderOptions::default();
    let d = doc(r#"{"type":"text","runs":[{"text":"x","font":"Inter-Regular","size":10}]}"#);
    assert_eq!(check(&d, &plain), []);
    let mut dated = plain.clone();
    dated.creation_date = Some("yesterday".into());
    let errors = check(&d, &dated);
    assert_eq!(
        errors
            .iter()
            .map(|e| (e.code, e.path.as_str()))
            .collect::<Vec<_>>(),
        [(C::InvalidValue, "options.creationDate")]
    );
    let render = crate::render(
        d.as_bytes(),
        InputFormat::Json,
        &dated,
        &fonts(),
        &ImageStore::new(),
    );
    assert!(matches!(render, Err(crate::InkoxideError::Validation(e)) if e == errors[0]));
    let encrypted = crate::RenderOptions::default()
        .with_pdf_a(true)
        .with_encryption(crate::Encryption::new().with_user_password("secret"));
    assert_eq!(check(&d, &encrypted)[0].path, "options.encryption");
    let bad = doc(r#"{"type":"box","style":{"width":-1}}"#);
    let errors = check(&bad, &dated);
    assert_eq!(errors.len(), 2);
    assert_eq!(errors[1].path, "options.creationDate");
    let later = r#"{"version":2,"fonts":[{"id":"Later","family":"L"}],"pages":[{"size":{"width":10,"height":10}}]}"#;
    assert_eq!(check(later, &plain)[0].code, C::FontNotRegistered);
    assert_eq!(
        check(later, &plain.clone().with_deferred_fonts(["Later"])),
        []
    );
}

/// PDF/A, at every level, takes page sides of 3 points or more: a smaller
/// page fails at its size, which plain PDF and validation accept.
#[test]
fn pdf_a_rejects_pages_under_3_points() {
    let pages = |sizes: &[(f32, f32)]| {
        let pages: Vec<String> = sizes
            .iter()
            .map(|(w, h)| format!(r#"{{"size":{{"width":{w},"height":{h}}}}}"#))
            .collect();
        format!(r#"{{"version":2,"pages":[{}]}}"#, pages.join(","))
    };
    let render = |d: &str, level: Option<crate::PdfALevel>| {
        let mut options = crate::RenderOptions::default();
        if let Some(level) = level {
            options = options.with_pdf_a_level(level);
        }
        crate::render(
            d.as_bytes(),
            InputFormat::Json,
            &options,
            &fonts(),
            &ImageStore::new(),
        )
    };
    for sizes in [
        &[(1.0, 1.0)][..],
        &[(2.999, 500.0)],
        &[(500.0, 2.5)],
        &[(3.0, 3.0), (100.0, 0.5), (1.0, 1.0)],
    ] {
        let d = pages(sizes);
        let i = sizes.iter().position(|(w, h)| w.min(*h) < 3.0).unwrap();
        assert_eq!(
            validate(
                d.as_bytes(),
                InputFormat::Json,
                &fonts(),
                &ImageStore::new()
            ),
            [],
            "{d}"
        );
        render(&d, None).unwrap();
        for level in crate::PdfALevel::ALL {
            let e = match render(&d, Some(level)) {
                Err(crate::InkoxideError::Validation(e)) => e,
                other => panic!("{d}: {:?}", other.map(|_| ())),
            };
            assert_eq!(
                (e.code, e.path),
                (C::PdfaConflict, format!("pages[{i}].size")),
                "{d}"
            );
            assert!(e
                .message
                .starts_with("PDF/A does not allow a page side under 3 points"));
        }
    }
    for level in crate::PdfALevel::ALL {
        render(&pages(&[(3.0, 3.0), (3.0, 14400.0)]), Some(level)).unwrap();
    }
    let e = render(
        &pages(&[(1.0, 1.0), (0.0, 1.0)]),
        Some(crate::PdfALevel::A2b),
    )
    .unwrap_err();
    assert_eq!(e.code(), "OUT_OF_RANGE");
}

#[test]
fn background_images_are_checked_like_images() {
    let bg = |b: &str| doc(&format!(r#"{{"type":"box","backgroundImage":{b}}}"#));
    let data = "PHN2ZyB4bWxucz0naHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmcnIHdpZHRoPSc0JyBoZWlnaHQ9JzQnPjxyZWN0IHdpZHRoPSc0JyBoZWlnaHQ9JzQnIGZpbGw9J3JlZCcvPjwvc3ZnPg==";
    for ok in [
        r#"{"src":"logo"}"#.to_string(),
        r#"{"src":"logo","objectFit":"cover","objectPosition":["left","25%"]}"#.to_string(),
        format!(r#"{{"data":"{data}","objectFit":"contain"}}"#),
    ] {
        assert_eq!(run(&bg(&ok)), vec![], "{ok}");
    }
    let p = "pages[0].children[0].backgroundImage";
    for (bad, code, path) in [
        (r#"{"src":"nope"}"#, C::UnknownImage, format!("{p}.src")),
        (r#"{"data":"%%%"}"#, C::InvalidImage, format!("{p}.data")),
        (r#"{"data":"AAAA"}"#, C::InvalidImage, format!("{p}.data")),
        (
            r#"{"src":"logo","data":"AAAA"}"#,
            C::InvalidValue,
            format!("{p}.data"),
        ),
        (r"{}", C::MissingField, p.to_string()),
        (
            r#"{"src":"logo","objectFit":"tile"}"#,
            C::InvalidValue,
            format!("{p}.objectFit"),
        ),
        (
            r#"{"src":"logo","repeat":true}"#,
            C::UnknownField,
            format!("{p}.repeat"),
        ),
        (
            r#"{"src":"logo","objectPosition":[2000000,"center"]}"#,
            C::OutOfRange,
            format!("{p}.objectPosition[0]"),
        ),
        (
            r#"{"src":"logo","objectPosition":["center","-10001%"]}"#,
            C::OutOfRange,
            format!("{p}.objectPosition[1]"),
        ),
    ] {
        let (c, got) = one(&bg(bad));
        assert_eq!((c, got.as_str()), (code, path.as_str()), "{bad}");
    }
    for node in [
        r#"{"type":"text","runs":[],"backgroundImage":{"src":"logo"}}"#,
        r#"{"type":"image","src":"logo","backgroundImage":{"src":"logo"}}"#,
        r#"{"type":"spacer","backgroundImage":{"src":"logo"}}"#,
    ] {
        let (c, got) = one(&doc(node));
        assert_eq!(
            (c, got.as_str()),
            (C::UnknownField, "pages[0].children[0].backgroundImage"),
            "{node}"
        );
    }
}

#[test]
fn choice_options_spelling_and_alignment_are_checked_per_kind() {
    let field = |f: &str| {
        doc(&format!(
            r#"{{"type":"field","name":"f","font":"Inter-Regular",{f}}}"#
        ))
    };
    for f in [
        r#""kind":"select","options":["b","a"],"sort":true,"edit":true,"noSpell":true,"value":"typed","align":"right""#,
        r#""kind":"list","options":["b","a"],"sort":true,"align":"center""#,
        r#""kind":"text","noSpell":true,"align":"left""#,
    ] {
        assert_eq!(run(&field(f)), vec![], "{f}");
    }
    for (f, path) in [
        (r#""kind":"text","sort":true"#, "sort"),
        (r#""kind":"list","options":["a"],"edit":true"#, "edit"),
        (
            r#""kind":"select","options":["a"],"noSpell":true"#,
            "noSpell",
        ),
        (r#""kind":"select","options":["a"],"value":"b""#, "value"),
    ] {
        assert_eq!(
            one(&field(f)),
            (C::InvalidValue, format!("pages[0].children[0].{path}")),
            "{f}"
        );
    }
    let (code, path) = one(&doc(
        r#"{"type":"field","name":"c","kind":"checkbox","align":"center"}"#,
    ));
    assert_eq!(
        (code, path.as_str()),
        (C::InvalidValue, "pages[0].children[0].align")
    );
    let (code, path) = one(&field(
        r#""kind":"select","options":["a"],"edit":true,"value":"☃""#,
    ));
    assert_eq!(
        (code, path.as_str()),
        (C::InvalidValue, "pages[0].children[0].value")
    );
    assert_eq!(
        run(&doc(
            r#"{"type":"note","contents":"x","icon":"newParagraph"}"#
        )),
        vec![]
    );
    let (code, _) = one(&doc(r#"{"type":"note","contents":"x","icon":"star"}"#));
    assert_eq!(code, C::InvalidValue);
}

#[test]
fn form_fields_need_a_font_with_outlines() {
    let mut fonts = fonts();
    fonts
        .register("Emoji", fixture("fonts/EmojiTest-CBDT.ttf"))
        .unwrap();
    let doc = r#"{"version":2,"fonts":[{"id":"Inter-Regular","family":"Inter"},{"id":"Emoji","family":"Emoji"}],
        "pages":[{"size":{"width":100,"height":100},"children":[
          {"type":"text","runs":[{"text":"😀","font":"Emoji","size":10}]},
          {"type":"field","name":"a","kind":"text","font":"Emoji"}]}]}"#;
    let errs = validate(
        doc.as_bytes(),
        InputFormat::Json,
        &fonts,
        &ImageStore::new(),
    );
    let found: Vec<_> = errs.iter().map(|e| (e.code, e.path.as_str())).collect();
    assert_eq!(found, [(C::InvalidValue, "pages[0].children[1].font")]);
}

/// A field is drawn with its own font only: what it shows must have
/// glyphs there.
#[test]
fn form_fields_show_only_characters_their_font_has() {
    let field = |extra: &str| {
        doc(&format!(
            r#"{{"type":"field","name":"a","font":"Inter-Regular",{extra}}}"#
        ))
    };
    let f = "pages[0].children[0]";
    for (extra, at) in [
        (r#""kind":"text","value":"日本 ok""#, "value"),
        (
            r#""kind":"select","options":["ok","日本"],"value":"ok""#,
            "options[1]",
        ),
        (r#""kind":"list","options":["ok","x֐"]"#, "options[1]"),
    ] {
        let errs = run(&field(extra));
        assert_eq!(errs.len(), 1, "{extra}: {errs:?}");
        assert_eq!(
            (errs[0].code, errs[0].path.as_str()),
            (C::InvalidValue, format!("{f}.{at}").as_str()),
            "{extra}"
        );
        assert!(errs[0].message.contains("U+"), "{}", errs[0].message);
    }
    for extra in [
        r#""kind":"text","multiline":true,"value":"Käse\nCafé €""#,
        r#""kind":"text","password":true,"value":"日本""#,
        r#""kind":"text","value":"12.5","format":{"type":"number","currency":"€"}"#,
    ] {
        assert_eq!(run(&field(extra)), vec![], "{extra}");
    }
}

/// A field's font is checked as the registered font its declaration
/// draws with, its `source`.
#[test]
fn form_field_fonts_are_checked_through_their_source() {
    let mut fonts = fonts();
    fonts
        .register("Emoji", fixture("fonts/EmojiTest-CBDT.ttf"))
        .unwrap();
    let doc = r#"{"version":2,"fonts":[{"id":"ui","family":"UI","source":"Inter-Regular"},{"id":"pic","family":"Pic","source":"Emoji"}],
        "pages":[{"size":{"width":100,"height":100},"children":[
          {"type":"field","name":"a","kind":"text","font":"ui","value":"日本"},
          {"type":"field","name":"b","kind":"text","font":"pic"}]}]}"#;
    let errs = validate(
        doc.as_bytes(),
        InputFormat::Json,
        &fonts,
        &ImageStore::new(),
    );
    let found: Vec<_> = errs.iter().map(|e| (e.code, e.path.as_str())).collect();
    assert_eq!(
        found,
        [
            (C::InvalidValue, "pages[0].children[0].value"),
            (C::InvalidValue, "pages[0].children[1].font"),
        ]
    );
}

/// A text node whose one run has the extra properties `extra`.
fn text_run(extra: &str) -> String {
    doc(&format!(
        r#"{{"type":"text","runs":[{{"text":"x","font":"Inter-Regular","size":10{extra}}}]}}"#
    ))
}

#[test]
fn vertical_align_of_a_run_is_baseline_super_or_sub() {
    for v in ["baseline", "super", "sub"] {
        assert_eq!(
            run(&text_run(&format!(r#","verticalAlign":"{v}""#))),
            vec![]
        );
    }
    for v in ["middle", "top", "Super"] {
        assert_eq!(
            one(&text_run(&format!(r#","verticalAlign":"{v}""#))),
            (
                C::InvalidValue,
                "pages[0].children[0].runs[0].verticalAlign".into()
            ),
            "{v}"
        );
    }
}

#[test]
fn font_features_are_tags_with_values() {
    let path = "pages[0].children[0].runs[0].fontFeatures";
    let ok = text_run(r#","fontFeatures":{"tnum":1,"liga":0,"salt":3,"ss01":1,"cv 1":65535}"#);
    assert_eq!(run(&ok), vec![]);
    assert_eq!(run(&text_run(r#","fontFeatures":{}"#)), vec![]);
    for (features, code) in [
        (r#"{"tnu":1}"#, C::InvalidValue),
        (r#"{"tnums":1}"#, C::InvalidValue),
        (r#"{"tné":1}"#, C::InvalidValue),
        (r#"{"tn\u0000m":1}"#, C::InvalidValue),
        (r#"{"tnum":65536}"#, C::OutOfRange),
        (r#"{"tnum":1,"tnum":0}"#, C::InvalidValue),
    ] {
        assert_eq!(
            one(&text_run(&format!(r#","fontFeatures":{features}"#))),
            (code, path.into()),
            "{features}"
        );
    }
    for features in [r#"{"tnum":-1}"#, r#"{"tnum":5000000000}"#] {
        let (code, p) = one(&text_run(&format!(r#","fontFeatures":{features}"#)));
        assert_eq!(code, C::OutOfRange, "{features}");
        assert!(p.starts_with(path), "{p}");
    }
    for features in [
        r#"{"tnum":true}"#,
        r#"{"tnum":1.5}"#,
        r#"["tnum"]"#,
        r#""tnum""#,
    ] {
        let (code, p) = one(&text_run(&format!(r#","fontFeatures":{features}"#)));
        assert!(
            matches!(code, C::InvalidType | C::InvalidValue),
            "{features}: {code:?}"
        );
        assert!(p.starts_with(path), "{p}");
    }
}

#[test]
fn a_document_uses_a_bounded_number_of_feature_sets() {
    use crate::validate::rules::MAX_FEATURE_SETS;
    let runs = |n: usize| {
        (0..n)
            .map(|k| {
                format!(
                    r#"{{"text":"x","font":"Inter-Regular","size":10,"fontFeatures":{{"salt":{k}}}}}"#
                )
            })
            .collect::<Vec<_>>()
            .join(",")
    };
    let text = |n: usize| doc(&format!(r#"{{"type":"text","runs":[{}]}}"#, runs(n)));
    assert_eq!(run(&text(MAX_FEATURE_SETS)), vec![]);
    let again = doc(&format!(
        r#"{{"type":"text","runs":[{}]}},{{"type":"text","runs":[{}]}}"#,
        runs(MAX_FEATURE_SETS),
        runs(MAX_FEATURE_SETS)
    ));
    assert_eq!(run(&again), vec![]);
    assert_eq!(
        one(&text(MAX_FEATURE_SETS + 1)),
        (
            C::OutOfRange,
            format!("pages[0].children[0].runs[{MAX_FEATURE_SETS}].fontFeatures")
        )
    );
}

#[test]
fn text_wrap_and_hyphenation_penalty_are_for_text_nodes() {
    let text = |v: &str| {
        doc(&format!(
            r#"{{"type":"text","style":{{"textWrap":{v}}},"runs":[{{"text":"x","font":"Inter-Regular","size":10}}]}}"#
        ))
    };
    assert_eq!(run(&text(r#""wrap""#)), vec![]);
    assert_eq!(run(&text(r#""pretty""#)), vec![]);
    assert_eq!(run(&text(r#""balance""#)), vec![]);
    assert_eq!(
        one(&text(r#""even""#)),
        (
            C::InvalidValue,
            "pages[0].children[0].style.textWrap".into()
        )
    );
    let penalty = |v: &str| {
        doc(&format!(
            r#"{{"type":"text","style":{{"hyphenationPenalty":{v}}},"runs":[{{"text":"x","font":"Inter-Regular","size":10}}]}}"#
        ))
    };
    assert_eq!(run(&penalty("0")), vec![]);
    assert_eq!(run(&penalty("10000")), vec![]);
    for v in ["-1", "10001"] {
        assert_eq!(
            one(&penalty(v)),
            (
                C::OutOfRange,
                "pages[0].children[0].style.hyphenationPenalty".into()
            )
        );
    }
    assert_eq!(
        one(&doc(r#"{"type":"box","style":{"hyphenationPenalty":50}}"#)),
        (
            C::StyleNotApplicable,
            "pages[0].children[0].style.hyphenationPenalty".into()
        )
    );
    assert_eq!(
        one(&doc(r#"{"type":"box","style":{"textWrap":"pretty"}}"#)),
        (
            C::StyleNotApplicable,
            "pages[0].children[0].style.textWrap".into()
        )
    );
}

#[test]
fn image_runs_are_checked() {
    let with_run = |r: &str| {
        doc(&format!(
            r#"{{"type":"text","runs":[{{"font":"Inter-Regular","size":10{r}}}]}}"#
        ))
    };
    let p = "pages[0].children[0].runs[0]";
    for ok in [
        r#","kind":"image","src":"logo""#,
        r#","kind":"image","src":"logo","width":1000000,"height":0.5,"objectFit":"cover","alt":"A logo""#,
        r#","kind":"image","src":"logo","verticalAlign":"middle""#,
        r#","kind":"image","src":"logo","verticalAlign":-1000000"#,
        r#","kind":"image","src":"logo","verticalAlign":"super""#,
        r#","text":"x","verticalAlign":"sub""#,
    ] {
        assert_eq!(run(&with_run(ok)), vec![], "{ok}");
    }
    let alt = "x".repeat(1025);
    for (bad, code, path) in [
        (
            r#","text":"x","kind":"image","src":"logo""#.to_string(),
            C::UnknownField,
            format!("{p}.text"),
        ),
        (r#","kind":"image""#.into(), C::MissingField, p.to_string()),
        (
            r#","kind":"image","src":"nope""#.into(),
            C::UnknownImage,
            format!("{p}.src"),
        ),
        (
            r#","kind":"image","src":"logo","width":0"#.into(),
            C::OutOfRange,
            format!("{p}.width"),
        ),
        (
            r#","kind":"image","src":"logo","height":1000001"#.into(),
            C::OutOfRange,
            format!("{p}.height"),
        ),
        (
            format!(r#","kind":"image","src":"logo","alt":"{alt}""#),
            C::InvalidValue,
            format!("{p}.alt"),
        ),
        (
            r#","kind":"image","src":"logo","objectPosition":[2000000,"center"]"#.into(),
            C::OutOfRange,
            format!("{p}.objectPosition[0]"),
        ),
        (
            r#","text":"x","verticalAlign":"middle""#.into(),
            C::InvalidValue,
            format!("{p}.verticalAlign"),
        ),
        (
            r#","kind":"image","src":"logo","verticalAlign":1000001"#.into(),
            C::OutOfRange,
            format!("{p}.verticalAlign"),
        ),
        (
            r#","kind":"image","src":"logo","verticalAlign":"center""#.into(),
            C::InvalidValue,
            format!("{p}.verticalAlign"),
        ),
    ] {
        let (c, got) = one(&with_run(&bad));
        assert_eq!((c, got.as_str()), (code, path.as_str()), "{bad}");
    }
}

#[test]
fn fallback_fonts_are_limited() {
    let with = |n: usize| {
        let ids = vec![r#""Inter-Regular""#; n].join(",");
        format!(
            r#"{{"version":2,"fonts":[{{"id":"Inter-Regular","family":"Inter"}}],"fallbackFonts":[{ids}],
                "pages":[{{"size":{{"width":10,"height":10}}}}]}}"#
        )
    };
    assert_eq!(run(&with(256)), vec![]);
    assert_eq!(
        one(&with(257)),
        (C::OutOfRange, "fallbackFonts".to_string())
    );
}

#[test]
fn font_declarations_are_limited() {
    use crate::validate::rules::MAX_FONTS;
    let with = |n: usize| {
        let fonts: Vec<String> = (0..n)
            .map(|i| format!(r#"{{"id":"f{i}","family":"Inter","source":"Inter-Regular"}}"#))
            .collect();
        format!(
            r#"{{"version":2,"fonts":[{}],"pages":[{{"size":{{"width":10,"height":10}}}}]}}"#,
            fonts.join(",")
        )
    };
    assert_eq!(run(&with(MAX_FONTS)), vec![]);
    assert_eq!(
        one(&with(MAX_FONTS + 1)),
        (C::OutOfRange, "fonts".to_string())
    );
}

#[test]
fn emoji_images_are_checked() {
    let with = |map: &str| {
        format!(
            r#"{{"version":2,"emojiImages":{{{map}}},"pages":[{{"size":{{"width":10,"height":10}}}}]}}"#
        )
    };
    for ok in [
        r#""😀":"logo""#,
        r#""👍🏽":"logo","🇫🇷":"logo","1️⃣":"logo""#,
        "\"👩\u{200D}💻\":\"logo\",\"❤\u{FE0F}\":\"logo\"",
    ] {
        assert_eq!(run(&with(ok)), vec![], "{ok}");
    }
    for (bad, code, path) in [
        (r#""a":"logo""#, C::InvalidValue, "emojiImages.a"),
        (r#""😀😀":"logo""#, C::InvalidValue, "emojiImages.😀😀"),
        (r#""😀 ":"logo""#, C::InvalidValue, "emojiImages.😀 "),
        (r#""😀":"nope""#, C::UnknownImage, "emojiImages.😀"),
    ] {
        let (c, got) = one(&with(bad));
        assert_eq!((c, got.as_str()), (code, path), "{bad}");
    }
    let long = ["👩"; 17].join("\u{200D}");
    assert!(long.chars().count() < 64 && long.len() > 64);
    let (c, path) = one(&with(&format!(r#""{long}":"logo""#)));
    assert_eq!((c, path), (C::InvalidValue, format!("emojiImages.{long}")));
    let mut images = ImageStore::new();
    let svg =
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><text>a</text></svg>"#;
    images.insert("svg", svg.as_bytes());
    images.insert("bad", b"not an image".as_slice());
    let errors = |map: &str| validate(with(map).as_bytes(), InputFormat::Json, &fonts(), &images);
    let e = errors(r#""😀":"svg""#);
    assert_eq!(
        (e[0].code, e[0].path.as_str()),
        (C::InvalidImage, "emojiImages.😀")
    );
    assert!(
        e[0].message.contains("declares no fonts"),
        "{}",
        e[0].message
    );
    let e = errors(r#""😀":"bad""#);
    assert_eq!(
        (e[0].code, e[0].path.as_str()),
        (C::InvalidImage, "emojiImages.😀")
    );
    let many: Vec<String> = (0..4097).map(|i| format!(r#""k{i}":"logo""#)).collect();
    assert_eq!(
        one(&with(&many.join(","))),
        (C::OutOfRange, "emojiImages".into())
    );
}

/// Under PDF/A-1b, a colour glyph whose image needs transparency (the PNG
/// strikes of the test fonts have alpha, the COLR grin an opacity) fails
/// the render at its run, as an image would; an opaque one draws.
/// Each image is checked for transparency on its own, even when its hash
/// equals that of an image checked before.
#[test]
fn pdf_a_1b_checks_images_with_equal_hashes_apart() {
    let mut images = ImageStore::new();
    images.insert("photo", fixture("images/photo.jpg"));
    let hash = images.get("photo").unwrap().hash;
    images.insert_with_hash("logo", fixture("images/logo.png"), hash);
    let options = crate::RenderOptions::default().with_pdf_a_level(crate::PdfALevel::A1b);
    let d = doc(r#"{"type":"image","src":"photo"},{"type":"image","src":"logo"}"#);
    let e = match crate::render(d.as_bytes(), InputFormat::Json, &options, &fonts(), &images) {
        Err(crate::InkoxideError::Validation(e)) => e,
        other => panic!("{:?}", other.map(|_| ())),
    };
    assert_eq!(
        (e.code, e.path.as_str()),
        (C::PdfaConflict, "pages[0].children[1].src")
    );
}

#[test]
fn pdf_a_1b_rejects_colour_glyphs_that_need_transparency() {
    let mut fonts = fonts();
    for id in ["EmojiTest-CBDT", "EmojiTest-COLR"] {
        fonts
            .register(id, fixture(&format!("fonts/{id}.ttf")))
            .unwrap();
    }
    let render = |font: &str, text: &str| {
        let doc = format!(
            r#"{{"version":2,"fonts":[{{"id":"Inter-Regular","family":"Inter"}},{{"id":"{font}","family":"E"}}],
                "fallbackFonts":["{font}"],
                "pages":[{{"size":{{"width":200,"height":100}},
                "header":{{"type":"text","runs":[{{"text":"head","font":"Inter-Regular","size":10}}]}},
                "children":[
                {{"type":"text","style":{{"display":"none"}},"runs":[{{"text":"😀","font":"Inter-Regular","size":10}}]}},
                {{"type":"box","children":[{{"type":"text","runs":[
                  {{"text":"a ","font":"Inter-Regular","size":10}},{{"text":"{text}","font":"Inter-Regular","size":10}}]}}]}}]}}]}}"#
        );
        let options = crate::RenderOptions::default()
            .with_pdf_a_level(crate::PdfALevel::A1b)
            .with_compress(false);
        crate::render(
            doc.as_bytes(),
            InputFormat::Json,
            &options,
            &fonts,
            &ImageStore::new(),
        )
    };
    let Err(crate::InkoxideError::Validation(e)) = render("EmojiTest-COLR", "😀 b") else {
        panic!("rendered");
    };
    assert_eq!(e.code, C::PdfaConflict);
    assert_eq!(e.path, "pages[0].children[1].children[0].runs[1]");
    assert!(
        e.message.contains("`😀` of font `EmojiTest-COLR`"),
        "{}",
        e.message
    );
    assert!(
        e.message.contains("(fill or stroke opacity)"),
        "{}",
        e.message
    );
    let pdf = render("EmojiTest-COLR", "🇫🇷 b").unwrap();
    let count = |needle: &[u8]| pdf.windows(needle.len()).filter(|w| w == &needle).count();
    assert_eq!(count(b"/Subtype /Form"), 1);
    assert_eq!(count(b"/SMask"), 0);
    let pdf = render("EmojiTest-CBDT", "😀 b").unwrap();
    let count = |needle: &[u8]| pdf.windows(needle.len()).filter(|w| w == &needle).count();
    assert_eq!((count(b"/ImageMask true"), count(b"/SMask")), (1, 0));
}

/// Under PDF/A-1b, a colour glyph in the text of an SVG image that needs
/// transparency fails the render at the image's source: `src`, or `data`
/// for an inline image.
#[test]
fn pdf_a_1b_names_the_source_of_an_svg_with_colour_glyphs() {
    const SVG: &str = "PHN2ZyB4bWxucz0iaHR0cDovL3d3dy53My5vcmcvMjAwMC9zdmciIHdpZHRoPSIyMCIgaGVpZ2h0PSIyMCI+PHRleHQgeD0iMCIgeT0iMTUiIGZvbnQtZmFtaWx5PSJFIiBmb250LXNpemU9IjEyIj7wn5iAPC90ZXh0Pjwvc3ZnPg==";
    let mut fonts = fonts();
    fonts
        .register("EmojiTest-COLR", fixture("fonts/EmojiTest-COLR.ttf"))
        .unwrap();
    let mut images = ImageStore::new();
    images.insert("svg", crate::images::base64::decode(SVG).unwrap());
    let render = |image: &str| {
        let d = format!(
            r#"{{"version":2,"fonts":[{{"id":"Inter-Regular","family":"Inter"}},{{"id":"EmojiTest-COLR","family":"E"}}],
                "pages":[{{"size":{{"width":100,"height":100}},"children":[{image}]}}]}}"#
        );
        let options = crate::RenderOptions::default().with_pdf_a_level(crate::PdfALevel::A1b);
        match crate::render(d.as_bytes(), InputFormat::Json, &options, &fonts, &images) {
            Err(crate::InkoxideError::Validation(e)) => (e.code, e.path),
            other => panic!("{:?}", other.map(|_| ())),
        }
    };
    assert_eq!(
        render(r#"{"type":"image","src":"svg"}"#),
        (C::PdfaConflict, "pages[0].children[0].src".into())
    );
    assert_eq!(
        render(&format!(
            r#"{{"type":"image","data":"data:image/svg+xml;base64,{SVG}"}}"#
        )),
        (C::PdfaConflict, "pages[0].children[0].data".into())
    );
}

#[test]
fn floats_go_in_column_boxes_and_do_not_grow() {
    let ok = doc(
        r#"{"type":"box","style":{"justifyContent":"center","height":100},"children":[
            {"type":"box","style":{"float":"left","width":10,"height":10}},
            {"type":"box","style":{"flexGrow":1}},
            {"type":"text","style":{"clear":"both"},"runs":[{"text":"x","font":"Inter-Regular","size":10}]},
            {"type":"box","style":{"float":"none","flexShrink":1}}]},
           {"type":"image","src":"logo","style":{"float":"right","width":20}}"#,
    );
    assert_eq!(run(&ok), vec![]);
    let float = r#"{"type":"box","style":{"float":"left"}}"#;
    for (json, code, path) in [
        (
            format!(r#"{{"type":"box","style":{{"flexDirection":"row"}},"children":[{float}]}}"#),
            C::InvalidValue,
            "pages[0].children[0].children[0].style.float",
        ),
        (
            format!(r#"{{"type":"box","style":{{"alignContent":"center"}},"children":[{float}]}}"#),
            C::StyleNotApplicable,
            "pages[0].children[0].style.alignContent",
        ),
        (
            r#"{"type":"box","children":[{"type":"box","style":{"float":"left","flexGrow":1}}]}"#.into(),
            C::StyleNotApplicable,
            "pages[0].children[0].children[0].style.flexGrow",
        ),
        (
            format!(r#"{{"type":"box","children":[{float},{{"type":"box","style":{{"flexBasis":10}}}}]}}"#),
            C::StyleNotApplicable,
            "pages[0].children[0].children[1].style.flexBasis",
        ),
        (
            r#"{"type":"box","style":{"float":"left","position":"absolute"}}"#.into(),
            C::InvalidValue,
            "pages[0].children[0].style.float",
        ),
        (
            r#"{"type":"box","style":{"float":"left"},"break":{"before":"page"}}"#.into(),
            C::InvalidValue,
            "pages[0].children[0].style.float",
        ),
        (
            r#"{"type":"table","columns":[{"width":10}],"rows":[{"cells":[{"style":{"float":"left"}}]}]}"#.into(),
            C::StyleNotApplicable,
            "pages[0].children[0].rows[0].cells[0].style.float",
        ),
    ] {
        assert_eq!(one(&doc(&json)), (code, path.into()), "{json}");
    }
    let (code, path) = one(&doc(
        r#"{"type":"box","style":{"float":"left"},"children":[{"type":"pageBreak"},{"type":"box"}]}"#,
    ));
    assert_eq!(
        (code, path.as_str()),
        (C::InvalidNode, "pages[0].children[0].children[0]")
    );
}

#[test]
fn shapes_are_for_floats_and_bounded() {
    use crate::validate::rules::MAX_POLYGON_POINTS;
    let float = |style: &str| {
        doc(&format!(
            r#"{{"type":"box","style":{{"float":"left",{style}}}}}"#
        ))
    };
    for style in [
        r#""shapeOutside":{"circle":{}}"#,
        r#""shapeOutside":{"circle":{"radius":"50%","at":["50%",10]}},"shapeMargin":4"#,
        r#""shapeOutside":{"ellipse":{"rx":10,"ry":"20%","at":[-5,"110%"]}}"#,
        r#""shapeOutside":{"inset":{"top":5,"left":"10%","radius":8}}"#,
        r#""shapeOutside":{"polygon":[[0,0],["100%",0],["50%","100%"]]}"#,
    ] {
        assert_eq!(run(&float(style)), vec![], "{style}");
    }
    let style = "pages[0].children[0].style";
    for (s, code, path) in [
        (
            r#""shapeOutside":{"circle":{"radius":-1}}"#,
            C::OutOfRange,
            "shapeOutside.circle.radius",
        ),
        (
            r#""shapeOutside":{"ellipse":{"at":[1,2e9]}}"#,
            C::OutOfRange,
            "shapeOutside.ellipse.at[1]",
        ),
        (
            r#""shapeOutside":{"inset":{"radius":-2}}"#,
            C::OutOfRange,
            "shapeOutside.inset.radius",
        ),
        (
            r#""shapeOutside":{"polygon":[[0,0],[1,1]]}"#,
            C::OutOfRange,
            "shapeOutside.polygon",
        ),
        (
            r#""shapeOutside":{"polygon":[[0,0],[1,1],[2,"-20000%"]]}"#,
            C::OutOfRange,
            "shapeOutside.polygon[2][1]",
        ),
        (
            r#""shapeOutside":{"circle":{}},"shapeMargin":-1"#,
            C::OutOfRange,
            "shapeMargin",
        ),
        (r#""shapeMargin":1"#, C::StyleNotApplicable, "shapeMargin"),
        (
            r#""shapeOutside":{"circle":{},"inset":{}}"#,
            C::InvalidValue,
            "shapeOutside",
        ),
        (
            r#""shapeOutside":{"star":{}}"#,
            C::InvalidValue,
            "shapeOutside",
        ),
        (
            r#""shapeOutside":{"circle":{"r":1}}"#,
            C::UnknownField,
            "shapeOutside.circle.r",
        ),
    ] {
        assert_eq!(one(&float(s)), (code, format!("{style}.{path}")), "{s}");
    }
    let (code, path) = one(&doc(
        r#"{"type":"box","style":{"shapeOutside":{"circle":{}}}}"#,
    ));
    assert_eq!(
        (code, path.as_str()),
        (
            C::StyleNotApplicable,
            "pages[0].children[0].style.shapeOutside"
        )
    );
    let polygon = vec!["[0,0]"; MAX_POLYGON_POINTS + 1].join(",");
    let (code, _) = one(&float(&format!(
        r#""shapeOutside":{{"polygon":[{polygon}]}}"#
    )));
    assert_eq!(code, C::OutOfRange);
}

#[test]
fn a_box_holds_a_bounded_number_of_floats() {
    use crate::validate::rules::MAX_FLOATS;
    let floats = |n: usize| vec![r#"{"type":"box","style":{"float":"left"}}"#; n].join(",");
    let d = |n: usize| doc(&format!(r#"{{"type":"box","children":[{}]}}"#, floats(n)));
    assert_eq!(run(&d(MAX_FLOATS)), vec![]);
    assert_eq!(
        one(&d(MAX_FLOATS + 1)),
        (C::OutOfRange, "pages[0].children[0].children".into())
    );
}

/// A table of `cols` auto columns and `rows` rows of one cell spanning
/// them all.
fn spanned_table(cols: usize, rows: usize) -> String {
    let columns = vec![r#"{"width":"auto"}"#; cols].join(",");
    let row = format!(r#"{{"cells":[{{"colSpan":{cols}}}]}}"#);
    let rows = vec![row.as_str(); rows].join(",");
    format!(r#"{{"type":"table","columns":[{columns}],"rows":[{rows}]}}"#)
}

#[test]
fn a_document_holds_a_bounded_number_of_table_slots() {
    use crate::validate::rules::MAX_TABLE_SLOTS;
    let cols = 1000;
    let rows = MAX_TABLE_SLOTS / cols;
    assert_eq!(run(&doc(&spanned_table(cols, rows))), vec![]);
    assert_eq!(
        one(&doc(&spanned_table(cols, rows + 1))),
        (C::OutOfRange, "pages[0].children[0].rows".into())
    );
    let two = format!(
        "{},{}",
        spanned_table(cols, rows / 2),
        spanned_table(cols, rows / 2 + 1)
    );
    assert_eq!(
        one(&doc(&two)),
        (C::OutOfRange, "pages[0].children[1].rows".into())
    );
}

/// Wide tables are checked without visiting every slot.
#[test]
fn checks_wide_tables_in_linear_time() {
    crate::test_timing::assert_linear("tables", 4000, |n| {
        let d = doc(&spanned_table(n, n));
        let t = std::time::Instant::now();
        assert_eq!(one(&d).0, C::OutOfRange);
        t.elapsed()
    });
}

/// Spans at the top of their range are refused, not added past it (on a
/// 32-bit target the sum would wrap).
#[test]
fn the_largest_spans_do_not_fit() {
    let table = |cells: &str| {
        doc(&format!(
            r#"{{"type":"table","columns":[{{"width":10}},{{"width":10}}],"rows":[{{"cells":[{cells}]}}]}}"#
        ))
    };
    let path = "pages[0].children[0].rows[0].cells[1]";
    assert_eq!(
        one(&table(r#"{},{"colSpan":4294967295}"#)),
        (C::InvalidTable, path.into())
    );
    assert_eq!(
        one(&table(r#"{},{"rowSpan":4294967295}"#)),
        (C::InvalidTable, format!("{path}.rowSpan"))
    );
    let two_rows = doc(
        r#"{"type":"table","columns":[{"width":10},{"width":10}],"rows":[{"cells":[{},{}]},{"cells":[{"rowSpan":4294967295},{}]}]}"#,
    );
    assert_eq!(
        one(&two_rows),
        (
            C::InvalidTable,
            "pages[0].children[0].rows[1].cells[0].rowSpan".into()
        )
    );
}

/// An integer written with a zero fraction reads as the integer, as JSON
/// Schema reads it; another fraction is the wrong type.
#[test]
fn integers_may_be_written_as_floats() {
    let text = r#"{"type":"text","runs":[{"text":"x","font":"Inter-Regular","size":9}]"#;
    let table = |rest: &str| {
        format!(r#"{{"type":"table","columns":[{{"width":10}},{{"width":10}}],{rest}}}"#)
    };
    for child in [
        format!(r#"{text},"style":{{"maxLines":3.0,"zIndex":-1.0,"orphans":2.0}}}}"#),
        table(r#""headerRows":1.0,"rows":[{"cells":[{"colSpan":2.0}]}]"#),
        table(r#""rows":[{"cells":[{"rowSpan":2.0},{}]},{"cells":[{}]}]"#),
        r#"{"type":"box","pages":[1.0,-1.0],"bookmark":{"title":"t","level":2.0}}"#.into(),
        r#"{"type":"box","style":{"gridRow":{"start":1.0,"end":-1.0},"gridColumn":{"span":2.0}}}"#
            .into(),
    ] {
        assert_eq!(run(&doc(&child)), [], "{child}");
    }
    let d = doc(&format!("{text}}}")).replace(r#""version":2"#, r#""version":2.0"#);
    assert_eq!(run(&d), [], "{d}");
    for (child, code, path) in [
        (
            format!(r#"{text},"style":{{"maxLines":2.5}}}}"#),
            C::InvalidType,
            "style.maxLines",
        ),
        (
            format!(r#"{text},"style":{{"zIndex":1e300}}}}"#),
            C::OutOfRange,
            "style.zIndex",
        ),
        (
            r#"{"type":"box","style":{"gridRow":{"start":1.5}}}"#.into(),
            C::InvalidType,
            "style.gridRow.start",
        ),
    ] {
        assert_eq!(
            one(&doc(&child)),
            (code, format!("pages[0].children[0].{path}")),
            "{child}"
        );
    }
}

/// `options`, when set, lists at least one choice, whatever the field.
#[test]
fn field_options_are_not_empty() {
    for kind in ["text", "checkbox", "select", "list"] {
        let child = format!(
            r#"{{"type":"field","name":"f","kind":"{kind}","font":"Inter-Regular","options":[]}}"#
        );
        assert_eq!(
            one(&doc(&child)),
            (C::InvalidValue, "pages[0].children[0].options".into()),
            "{kind}"
        );
    }
}

/// Percentages and flexible sizes are bounded as written, not as rounded
/// to an `f32`; a negative one that is not 0 stays negative.
#[test]
fn suffixed_numbers_are_bounded_as_written() {
    let tiny = format!("0.{}1", "0".repeat(60));
    let width = |w: &str| doc(&format!(r#"{{"type":"box","style":{{"width":"{w}"}}}}"#));
    for w in [
        "10000%",
        "9999.99999999999999999%",
        "-0.000%",
        &format!("{tiny}%"),
    ] {
        assert_eq!(run(&width(w)), [], "{w}");
    }
    for w in [
        "10000.0001%",
        "10000.0000000000000000001%",
        "010000.5%",
        &format!("-{tiny}%"),
    ] {
        assert_eq!(
            one(&width(w)),
            (C::OutOfRange, "pages[0].children[0].style.width".into()),
            "{w}"
        );
    }
    let grid = |fr: &str| {
        doc(&format!(
            r#"{{"type":"box","style":{{"display":"grid","gridTemplateColumns":["{fr}"]}}}}"#
        ))
    };
    assert_eq!(run(&grid("1000000fr")), []);
    for fr in ["1000000.01fr", "1000000.000000000000001fr"] {
        assert_eq!(one(&grid(fr)).0, C::OutOfRange, "{fr}");
    }
    let column = doc(&format!(
        r#"{{"type":"table","columns":[{{"width":"{tiny}fr"}}],"rows":[{{"cells":[{{}}]}}]}}"#
    ));
    assert_eq!(run(&column), []);
}

/// A text whose run marks a footnote, with `note` in place of its body.
fn marked(mark: &str, note: &str) -> String {
    format!(
        r#"{{"type":"text","font":"Inter-Regular","size":9,"runs":[{{"text":"{mark}","footnote":{note}}}]}}"#
    )
}

const NOTE: &str =
    r#"{"type":"text","font":"Inter-Regular","size":7,"runs":[{"text":"1 a source"}]}"#;

/// Columns are for the children of a box in the flow.
#[test]
fn columns_only_apply_to_boxes_in_the_flow() {
    let columns = |style: &str, child: &str| {
        format!(r#"{{"type":"box","style":{{"columnCount":2{style}}},"children":[{child}]}}"#)
    };
    let breaking =
        r#"{"type":"box","break":{"before":"column"}},{"type":"box","break":{"after":"column"}}"#;
    assert_eq!(run(&doc(&columns("", breaking))), []);
    assert_eq!(
        run(&doc(&columns(
            r##","columnWidth":80,"columnGap":10,"columnRule":{"width":1,"color":"#ccc","style":"dashed"}"##,
            &marked("1", NOTE)
        ))),
        []
    );
    let fixed = columns("", "").replacen('{', r#"{"break":{"fixed":true},"#, 1);
    assert_eq!(run(&doc(&fixed)), []);
    let style = |s: &str| format!(r#"{{"type":"box","style":{{{s}}}}}"#);
    for (child, path) in [
        (style(r#""columnCount":0"#), "style.columnCount"),
        (style(r#""columnWidth":0"#), "style.columnWidth"),
        (style(r#""columnRule":{"width":1}"#), "style.columnRule"),
        (
            style(r#""columnCount":2,"columnRule":{"width":-1}"#),
            "style.columnRule.width",
        ),
        (
            columns(r#","flexDirection":"row""#, ""),
            "style.columnCount",
        ),
        (columns(r#","display":"grid""#, ""), "style.columnCount"),
        (
            columns(r#","alignContent":"center""#, ""),
            "style.alignContent",
        ),
        (
            columns("", &columns("", "")),
            "children[0].style.columnCount",
        ),
        (columns("", r#"{"type":"pageBreak"}"#), "children[0]"),
        (
            columns("", r#"{"type":"box","break":{"before":"page"}}"#),
            "children[0].break",
        ),
        (
            columns("", r#"{"type":"box","break":{"fixed":true}}"#),
            "children[0].break",
        ),
        (
            columns("", r#"{"type":"box","style":{"flexBasis":10}}"#),
            "children[0].style.flexBasis",
        ),
        (
            r#"{"type":"box","break":{"before":"column"}}"#.into(),
            "break",
        ),
        (
            r#"{"type":"spacer","style":{"columnCount":2}}"#.into(),
            "style.columnCount",
        ),
    ] {
        let at: Vec<String> = run(&doc(&child)).into_iter().map(|e| e.path).collect();
        assert_eq!(at, [format!("pages[0].children[0].{path}")], "{child}");
    }
    let header = format!(
        r#"{{"version":2,"pages":[{{"size":{{"width":300,"height":300}},"header":{}}}]}}"#,
        columns("", "")
    );
    assert_eq!(one(&header).1, "pages[0].header.style.columnCount");
}

/// Footnotes are called in content painted once, by a mark.
#[test]
fn footnotes_are_marked_in_the_flow() {
    assert_eq!(run(&doc(&marked("1", NOTE))), []);
    let table = |header: u32, cell: &str| {
        format!(
            r#"{{"type":"table","columns":[{{"width":"1fr"}}],"headerRows":{header},"rows":[{{"cells":[{{"children":[{cell}]}}]}}]}}"#
        )
    };
    assert_eq!(run(&doc(&table(0, &marked("1", NOTE)))), []);
    let note = "runs[0].footnote";
    for (child, path) in [
        (marked(" ", NOTE), note.to_string()),
        (marked("1", &marked("2", NOTE)), format!("{note}.{note}")),
        (
            marked("1", r#"{"type":"box","style":{"columnCount":2}}"#),
            format!("{note}.style.columnCount"),
        ),
        (
            marked("1", r#"{"type":"box","bookmark":{"title":"x"}}"#),
            format!("{note}.bookmark"),
        ),
        (
            marked("1", r#"{"type":"box","break":{"inside":"avoid"}}"#),
            format!("{note}.break"),
        ),
        (
            marked("1", r#"{"type":"box","style":{"position":"absolute"}}"#),
            note.to_string(),
        ),
        (
            table(1, &marked("1", NOTE)),
            format!("rows[0].cells[0].children[0].{note}"),
        ),
        (
            format!(
                r#"{{"type":"box","break":{{"fixed":true}},"children":[{}]}}"#,
                marked("1", NOTE)
            ),
            format!("children[0].{note}"),
        ),
    ] {
        let at: Vec<String> = run(&doc(&child)).into_iter().map(|e| e.path).collect();
        assert_eq!(at, [format!("pages[0].children[0].{path}")], "{child}");
    }
    let footer = format!(
        r#"{{"version":2,"fonts":[{{"id":"Inter-Regular","family":"Inter"}}],"pages":[{{"size":{{"width":300,"height":300}},"footer":{}}}]}}"#,
        marked("1", NOTE)
    );
    assert_eq!(one(&footer).1, format!("pages[0].footer.{note}"));
}
