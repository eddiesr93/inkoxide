"""The elements of a document. Each function gives a plain dict, the element as JSON has it.

Written by scripts/gen-python-elements.ts from the table of the JSON front end.
"""

from __future__ import annotations

import os
from collections.abc import Iterable, Mapping, Sequence
from decimal import Decimal
from typing import Any, Literal, TypeAlias

__all__ = [
    "Child",
    "Element",
    "File",
    "Style",
    "Attachment",
    "Barcode",
    "BookmarkTitle",
    "Cell",
    "Checkbox",
    "Circle",
    "ClipPath",
    "Defs",
    "Document",
    "Ellipse",
    "FieldSet",
    "Footer",
    "Footnote",
    "G",
    "Header",
    "Image",
    "ImageBackground",
    "Leader",
    "Line",
    "LinearGradient",
    "Link",
    "List",
    "Marker",
    "Note",
    "Page",
    "PageBreak",
    "PageNumber",
    "PageRef",
    "Path",
    "PdfPages",
    "Polygon",
    "Polyline",
    "QRCode",
    "RadialGradient",
    "Radio",
    "Rect",
    "Row",
    "Select",
    "SignatureField",
    "Spacer",
    "Stop",
    "Svg",
    "Table",
    "Text",
    "TextField",
    "TextPath",
    "TotalPages",
    "Tspan",
    "View",
]

Element: TypeAlias = "dict[str, Any]"
Child: TypeAlias = "Element | str | int | float | Decimal | None | Literal[False] | Iterable[Child]"
"""What an element holds: elements, text, and lists of them. ``None`` and ``False`` are nothing."""
Style: TypeAlias = "Mapping[str, Any] | Sequence[Mapping[str, Any]]"
"""CSS properties, in camelCase: ``{"fontSize": 12, "backgroundColor": "#eee"}``."""
File: TypeAlias = "str | bytes | os.PathLike[str]"
"""A file's bytes or its ``Path``; text is an id in ``images`` or a ``data:`` URL."""

_PROPS = {
    "alignment_baseline": "alignmentBaseline",
    "baseline_shift": "baselineShift",
    "break_": "break",
    "class_name": "className",
    "clip_path": "clipPath",
    "clip_path_units": "clipPathUnits",
    "clip_rule": "clipRule",
    "col_span": "colSpan",
    "creation_date": "creationDate",
    "dominant_baseline": "dominantBaseline",
    "fallback_fonts": "fallbackFonts",
    "fill_opacity": "fillOpacity",
    "fill_rule": "fillRule",
    "flatten_alpha": "flattenAlpha",
    "font_family": "fontFamily",
    "font_feature_settings": "fontFeatureSettings",
    "font_kerning": "fontKerning",
    "font_size": "fontSize",
    "font_stretch": "fontStretch",
    "font_style": "fontStyle",
    "font_variant": "fontVariant",
    "font_weight": "fontWeight",
    "footnote_rule": "footnoteRule",
    "from_": "from",
    "gradient_transform": "gradientTransform",
    "gradient_units": "gradientUnits",
    "header_rows": "headerRows",
    "hit_slop": "hitSlop",
    "hyphenation_penalty": "hyphenationPenalty",
    "length_adjust": "lengthAdjust",
    "letter_spacing": "letterSpacing",
    "marker_end": "markerEnd",
    "marker_height": "markerHeight",
    "marker_mid": "markerMid",
    "marker_start": "markerStart",
    "marker_units": "markerUnits",
    "marker_width": "markerWidth",
    "max_length": "maxLength",
    "min_height": "minHeight",
    "min_presence_ahead": "minPresenceAhead",
    "multi_select": "multiSelect",
    "no_spell": "noSpell",
    "owner_password": "ownerPassword",
    "page_layout": "pageLayout",
    "page_mode": "pageMode",
    "pdf_a": "pdfA",
    "pdf_ua": "pdfUA",
    "preserve_aspect_ratio": "preserveAspectRatio",
    "read_only": "readOnly",
    "ref_x": "refX",
    "ref_y": "refY",
    "row_span": "rowSpan",
    "start_offset": "startOffset",
    "stop_color": "stopColor",
    "stop_opacity": "stopOpacity",
    "stroke_dasharray": "strokeDasharray",
    "stroke_dashoffset": "strokeDashoffset",
    "stroke_linecap": "strokeLinecap",
    "stroke_linejoin": "strokeLinejoin",
    "stroke_miterlimit": "strokeMiterlimit",
    "stroke_opacity": "strokeOpacity",
    "stroke_width": "strokeWidth",
    "text_anchor": "textAnchor",
    "text_decoration": "textDecoration",
    "text_length": "textLength",
    "text_orientation": "textOrientation",
    "user_password": "userPassword",
    "vertical_align": "verticalAlign",
    "view_box": "viewBox",
    "word_spacing": "wordSpacing",
    "writing_mode": "writingMode",
    "xmp_extensions": "xmpExtensions",
}


def _held(children: Iterable[Any]) -> list[Any]:
    out: list[Any] = []
    for child in children:
        if child is None or child is False:
            continue
        if isinstance(child, (str, int, float, Decimal, Mapping)):
            out.append(child)
        elif isinstance(child, Iterable) and not isinstance(child, (bytes, bytearray)):
            out.extend(_held(child))
        else:
            raise TypeError(f"an element holds elements, text and numbers, not {type(child).__name__}")
    return out


def _element(name: str, given: dict[str, Any]) -> Element:
    children = _held(given.pop("children"))
    props = {_PROPS.get(key, key): value for key, value in given.items() if value is not None}
    return {"type": name, **props, **({"children": children} if children else {})}


def Document(
    *children: Child,
    title: str | None = None,
    author: str | None = None,
    subject: str | None = None,
    keywords: str | None = None,
    creator: str | None = None,
    producer: str | None = None,
    lang: str | None = None,
    creation_date: str | None = None,
    page_mode: Literal["useNone", "useOutlines", "useThumbs", "fullScreen", "useAttachments"] | None = None,
    page_layout: Literal[
        "singlePage",
        "oneColumn",
        "twoColumnLeft",
        "twoColumnRight",
        "twoPageLeft",
        "twoPageRight",
    ]
    | None = None,
    fallback_fonts: Sequence[str] | None = None,
    debug: bool | None = None,
    pdf_a: bool | Literal["1b", "2b", "2a", "3b", "3a"] | None = None,
    flatten_alpha: bool | None = None,
    user_password: str | None = None,
    owner_password: str | None = None,
    permissions: Mapping[str, Any] | None = None,
    entropy: bool | None = None,
    tagged: bool | None = None,
    pdf_ua: bool | Literal["1", "2"] | None = None,
    attachments: Sequence[Mapping[str, Any]] | None = None,
    xmp_extensions: Sequence[Mapping[str, Any]] | None = None,
) -> Element:
    """The top element. Holds Page elements.

    lang: The language, as "en-US"; also picks hyphenation.
    creation_date: RFC 3339. Leave it out for the same bytes each time.
    debug: Outlines the boxes, to see the layout.
    pdf_a: Writes PDF/A, for archiving.
    tagged: Adds the structure screen readers use.
    pdf_ua: Writes PDF/UA: needs title, lang, alt and labels.
    """
    return _element("Document", locals())


def Page(
    *children: Child,
    size: str | float | Sequence[float | str] | Mapping[str, Any] | None = None,
    orientation: Literal["portrait", "landscape"] | None = None,
    margin: float | str | Mapping[str, Any] | None = None,
    footnote_rule: Literal[False] | Mapping[str, Any] | None = None,
    class_name: str | None = None,
    style: Style | None = None,
    debug: bool | None = None,
) -> Element:
    """A page, or as many as its content needs. Its padding is the page margin. For flex, grid or gap, put a
    View in it.

    size: "A4" (the default), "Letter", "A5-landscape", or [width, height].
    footnote_rule: The line above footnotes; False for none.
    class_name: Text classes, a background and padding (the page margin) only.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    debug: Outlines the boxes, to see the layout.
    """
    return _element("Page", locals())


def PdfPages(
    *children: Child,
    src: File,
    from_: int | None = None,
    to: int | None = None,
    alt: str | None = None,
    debug: bool | None = None,
) -> Element:
    """The pages of a PDF file, as they are, each a page of the document. Directly in the Document, beside
    Page elements. Holds only a Header and a Footer.

    src: The bytes or the Path of a file, its id in images, or a data: URL.
    from_: The first page to take, from 1.
    to: The last page to take.
    alt: The text screen readers say for it; "" for decoration.
    debug: Outlines the boxes, to see the layout.
    """
    return _element("PdfPages", locals())


def Header(
    *children: Child,
    reserve: bool | None = None,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
) -> Element:
    """Repeats at the top of every page, in its margin, lined up with the content. Directly in a Page.

    reserve: Keeps room for it on every page, however high it is; without it, size the page margin for it.
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    """
    return _element("Header", locals())


def Footer(
    *children: Child,
    reserve: bool | None = None,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
) -> Element:
    """As Header, at the bottom of every page.

    reserve: Keeps room for it on every page, however high it is; without it, size the page margin for it.
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    """
    return _element("Footer", locals())


def View(
    *children: Child,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    break_: bool
    | Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    wrap: bool | None = None,
    min_presence_ahead: float | None = None,
    fixed: bool | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    href: str | None = None,
    bookmark: str | Mapping[str, Any] | None = None,
    role: Literal[
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "p",
        "section",
        "blockQuote",
        "caption",
        "figure",
        "list",
        "listItem",
        "label",
        "listBody",
        "toc",
        "tocItem",
        "artifact",
    ]
    | None = None,
    alt: str | None = None,
) -> Element:
    """A box: a flex column unless its classes say otherwise (flex-row, grid).

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    break_: True or "page-before" starts a new page.
    wrap: False keeps the element on one page.
    fixed: Repeats an absolutely positioned child of a Page on every page.
    pages: The pages that paint the element: page numbers, negative from the end.
    href: A URL, "mailto:…" or the "#id" of an element.
    bookmark: An entry of the PDF outline.
    role: What it is, for screen readers.
    alt: The text screen readers say for it; "" for decoration.
    """
    return _element("View", locals())


def Text(
    *children: Child,
    fill: str | None = None,
    fill_opacity: float | str | None = None,
    fill_rule: Literal["nonzero", "evenodd"] | None = None,
    stroke: str | None = None,
    stroke_width: float | str | None = None,
    stroke_opacity: float | str | None = None,
    stroke_linecap: Literal["butt", "round", "square"] | None = None,
    stroke_linejoin: Literal["miter", "round", "bevel"] | None = None,
    stroke_dasharray: str | Sequence[float] | None = None,
    stroke_dashoffset: float | str | None = None,
    stroke_miterlimit: float | str | None = None,
    opacity: float | str | None = None,
    transform: str | None = None,
    clip_path: str | None = None,
    clip_rule: Literal["nonzero", "evenodd"] | None = None,
    marker_start: str | None = None,
    marker_mid: str | None = None,
    marker_end: str | None = None,
    visibility: Literal["visible", "hidden", "collapse"] | None = None,
    font_family: str | None = None,
    font_size: float | str | None = None,
    font_weight: float | str | None = None,
    font_style: Literal["normal", "italic"] | None = None,
    font_stretch: float | str | None = None,
    text_anchor: Literal["start", "middle", "end"] | None = None,
    dominant_baseline: str | None = None,
    id: str | None = None,
    class_name: str | None = None,
    style: Style | None = None,
    x: float | str | Sequence[float] | None = None,
    y: float | str | Sequence[float] | None = None,
    dx: float | str | Sequence[float] | None = None,
    dy: float | str | Sequence[float] | None = None,
    rotate: float | str | Sequence[float] | None = None,
    letter_spacing: float | str | None = None,
    word_spacing: float | str | None = None,
    text_decoration: str | None = None,
    text_length: float | str | None = None,
    length_adjust: Literal["spacing", "spacingAndGlyphs"] | None = None,
    direction: Literal["ltr", "rtl"] | None = None,
    writing_mode: Literal[
        "horizontal-tb",
        "vertical-rl",
        "vertical-lr",
        "sideways-rl",
        "sideways-lr",
    ]
    | None = None,
    text_orientation: Literal["mixed", "upright", "sideways"] | None = None,
    font_feature_settings: str | None = None,
    font_variant: str | None = None,
    font_kerning: Literal["auto", "normal", "none"] | None = None,
    debug: bool | None = None,
    break_: bool
    | Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    wrap: bool | None = None,
    min_presence_ahead: float | None = None,
    fixed: bool | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    href: str | None = None,
    bookmark: str | Mapping[str, Any] | None = None,
    role: Literal[
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "p",
        "section",
        "blockQuote",
        "caption",
        "figure",
        "list",
        "listItem",
        "label",
        "listBody",
        "toc",
        "tocItem",
        "artifact",
    ]
    | None = None,
    hyphenate: bool | None = None,
    lang: str | None = None,
    dir: Literal["ltr", "rtl", "auto"] | None = None,
    orphans: int | None = None,
    widows: int | None = None,
    hyphenation_penalty: float | None = None,
) -> Element:
    """A paragraph; inside another Text, a run of it (bold, coloured, linked).

    id: Names the element, for links ("#id") and PageRef.
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    debug: Outlines the boxes, to see the layout.
    break_: True or "page-before" starts a new page.
    wrap: False keeps the element on one page.
    fixed: Repeats an absolutely positioned child of a Page on every page.
    pages: The pages that paint the element: page numbers, negative from the end.
    href: A URL, "mailto:…" or the "#id" of an element.
    bookmark: An entry of the PDF outline.
    role: What it is, for screen readers: "h1" to "h6" for headings.
    """
    return _element("Text", locals())


def Link(
    *children: Child,
    href: str,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    break_: bool
    | Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    wrap: bool | None = None,
    min_presence_ahead: float | None = None,
    fixed: bool | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    bookmark: str | Mapping[str, Any] | None = None,
    hit_slop: float | Mapping[str, Any] | None = None,
    role: Literal[
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "p",
        "section",
        "blockQuote",
        "caption",
        "figure",
        "list",
        "listItem",
        "label",
        "listBody",
        "toc",
        "tocItem",
        "artifact",
    ]
    | None = None,
    alt: str | None = None,
) -> Element:
    """A clickable box, or a run of a Text.

    href: A URL, "mailto:…" or the "#id" of an element.
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    break_: True or "page-before" starts a new page.
    wrap: False keeps the element on one page.
    fixed: Repeats an absolutely positioned child of a Page on every page.
    pages: The pages that paint the element: page numbers, negative from the end.
    bookmark: An entry of the PDF outline.
    role: What it is, for screen readers.
    alt: The text screen readers say for it; "" for decoration.
    """
    return _element("Link", locals())


def Image(
    *children: Child,
    src: File,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    break_: bool
    | Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    wrap: bool | None = None,
    min_presence_ahead: float | None = None,
    fixed: bool | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    href: str | None = None,
    bookmark: str | Mapping[str, Any] | None = None,
    page: int | None = None,
    fit: Literal["fill", "contain", "cover", "none"] | None = None,
    alt: str | None = None,
    role: Literal["figure", "artifact"] | None = None,
) -> Element:
    """An image. Give it a width or a height in its classes.

    src: The bytes or the Path of a file, its id in images, or a data: URL.
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    break_: True or "page-before" starts a new page.
    wrap: False keeps the element on one page.
    fixed: Repeats an absolutely positioned child of a Page on every page.
    pages: The pages that paint the element: page numbers, negative from the end.
    href: A URL, "mailto:…" or the "#id" of an element.
    bookmark: An entry of the PDF outline.
    page: With a PDF as src: the page to show, from 1.
    alt: The text screen readers say for it; "" for decoration.
    """
    return _element("Image", locals())


def ImageBackground(
    *children: Child,
    src: File,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    break_: bool
    | Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    wrap: bool | None = None,
    min_presence_ahead: float | None = None,
    fixed: bool | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    href: str | None = None,
    bookmark: str | Mapping[str, Any] | None = None,
    fit: Literal["fill", "contain", "cover", "none"] | None = None,
) -> Element:
    """A box with an image behind its children.

    src: The bytes or the Path of a file, its id in images, or a data: URL.
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    break_: True or "page-before" starts a new page.
    wrap: False keeps the element on one page.
    fixed: Repeats an absolutely positioned child of a Page on every page.
    pages: The pages that paint the element: page numbers, negative from the end.
    href: A URL, "mailto:…" or the "#id" of an element.
    bookmark: An entry of the PDF outline.
    """
    return _element("ImageBackground", locals())


def Table(
    *children: Child,
    columns: Sequence[float | str],
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    break_: bool
    | Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    wrap: bool | None = None,
    min_presence_ahead: float | None = None,
    fixed: bool | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    href: str | None = None,
    bookmark: str | Mapping[str, Any] | None = None,
    header_rows: int | None = None,
) -> Element:
    """A table. Holds Row elements, each with a Cell for each column.

    columns: A width for each column: points, "1fr" or "auto".
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    break_: True or "page-before" starts a new page.
    wrap: False keeps the element on one page.
    fixed: Repeats an absolutely positioned child of a Page on every page.
    pages: The pages that paint the element: page numbers, negative from the end.
    href: A URL, "mailto:…" or the "#id" of an element.
    bookmark: An entry of the PDF outline.
    header_rows: The first rows, repeated on every page of the table.
    """
    return _element("Table", locals())


def Row(
    *children: Child,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    min_height: float | None = None,
) -> Element:
    """A row of a Table. Holds Cell elements.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    """
    return _element("Row", locals())


def Cell(
    *children: Child,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    col_span: int | None = None,
    row_span: int | None = None,
    vertical_align: Literal["top", "middle", "bottom"] | None = None,
    header: bool | None = None,
) -> Element:
    """A cell of a Row.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    header: It heads its row, for screen readers.
    """
    return _element("Cell", locals())


def PageNumber(
    *children: Child,
) -> Element:
    """The number of the page, inside a Text."""
    return _element("PageNumber", locals())


def TotalPages(
    *children: Child,
) -> Element:
    """How many pages the document has, inside a Text."""
    return _element("TotalPages", locals())


def PageRef(
    *children: Child,
    to: str,
) -> Element:
    """The number of the page an element is on, inside a Text.

    to: The "#id" of the element.
    """
    return _element("PageRef", locals())


def BookmarkTitle(
    *children: Child,
    level: int | None = None,
) -> Element:
    """The title of the current bookmark, inside a Text: a running title."""
    return _element("BookmarkTitle", locals())


def Leader(
    *children: Child,
    pattern: str | None = None,
) -> Element:
    """Dots that fill the rest of the line, inside a Text: for a table of contents."""
    return _element("Leader", locals())


def Footnote(
    *children: Child,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    mark: str | None = None,
    lang: str | None = None,
) -> Element:
    """A small number in a Text, and the note it holds at the bottom of the page. Holds what a Text does.
    Numbered by itself.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    mark: Another mark than the number: "*".
    """
    return _element("Footnote", locals())


def PageBreak(
    *children: Child,
    id: str | None = None,
) -> Element:
    """Starts a new page.

    id: Names the element, for links ("#id") and PageRef.
    """
    return _element("PageBreak", locals())


def Spacer(
    *children: Child,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    height: float | str | None = None,
    width: float | str | None = None,
) -> Element:
    """Empty room.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    height: Points, or a string with a unit: "20mm", "1.5cm", "1in".
    width: Points, or a string with a unit: "20mm", "1.5cm", "1in".
    """
    return _element("Spacer", locals())


def FieldSet(
    *children: Child,
    name: str,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    break_: bool
    | Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    wrap: bool | None = None,
    min_presence_ahead: float | None = None,
    fixed: bool | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    href: str | None = None,
    bookmark: str | Mapping[str, Any] | None = None,
    role: Literal[
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
        "p",
        "section",
        "blockQuote",
        "caption",
        "figure",
        "list",
        "listItem",
        "label",
        "listBody",
        "toc",
        "tocItem",
        "artifact",
    ]
    | None = None,
    alt: str | None = None,
) -> Element:
    """A box that puts its name in front of the names of the form fields in it.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    break_: True or "page-before" starts a new page.
    wrap: False keeps the element on one page.
    fixed: Repeats an absolutely positioned child of a Page on every page.
    pages: The pages that paint the element: page numbers, negative from the end.
    href: A URL, "mailto:…" or the "#id" of an element.
    bookmark: An entry of the PDF outline.
    role: What it is, for screen readers.
    alt: The text screen readers say for it; "" for decoration.
    """
    return _element("FieldSet", locals())


def Note(
    *children: Child,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    break_: bool
    | Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    wrap: bool | None = None,
    min_presence_ahead: float | None = None,
    fixed: bool | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    author: str | None = None,
    open: bool | None = None,
    icon: Literal["note", "comment", "key", "help", "newParagraph", "paragraph", "insert"] | None = None,
) -> Element:
    """A comment a reader opens from an icon. Holds strings.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    break_: True or "page-before" starts a new page.
    wrap: False keeps the element on one page.
    fixed: Repeats an absolutely positioned child of a Page on every page.
    pages: The pages that paint the element: page numbers, negative from the end.
    """
    return _element("Note", locals())


def Attachment(
    *children: Child,
    file: str,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    break_: bool
    | Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    wrap: bool | None = None,
    min_presence_ahead: float | None = None,
    fixed: bool | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    icon: Literal["pushPin", "paperclip", "graph", "tag"] | None = None,
) -> Element:
    """An icon that opens a file of the Document’s attachments. Holds strings.

    file: The name of the file in attachments.
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    break_: True or "page-before" starts a new page.
    wrap: False keeps the element on one page.
    fixed: Repeats an absolutely positioned child of a Page on every page.
    pages: The pages that paint the element: page numbers, negative from the end.
    """
    return _element("Attachment", locals())


def QRCode(
    *children: Child,
    value: str,
    size: float | str,
    class_name: str | None = None,
    style: Style | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    break_: Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    href: str | None = None,
    fixed: bool | None = None,
    debug: bool | None = None,
    alt: str | None = None,
    role: Literal["figure", "artifact"] | None = None,
    level: Literal["L", "M", "Q", "H"] | None = None,
) -> Element:
    """A QR code, in the text colour.

    size: Points, or a string with a unit: "20mm", "1.5cm", "1in".
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    pages: The pages that paint the element: page numbers, negative from the end.
    href: A URL, "mailto:…" or the "#id" of an element.
    debug: Outlines the boxes, to see the layout.
    alt: The text screen readers say for it; "" for decoration.
    """
    return _element("QRCode", locals())


def Barcode(
    *children: Child,
    symbology: Literal["code128", "ean13", "upca", "datamatrix", "pdf417"],
    value: str,
    width: float | str,
    class_name: str | None = None,
    style: Style | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    break_: Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    href: str | None = None,
    fixed: bool | None = None,
    debug: bool | None = None,
    alt: str | None = None,
    role: Literal["figure", "artifact"] | None = None,
    height: float | str | None = None,
) -> Element:
    """A barcode, in the text colour.

    width: Points, or a string with a unit: "20mm", "1.5cm", "1in".
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    pages: The pages that paint the element: page numbers, negative from the end.
    href: A URL, "mailto:…" or the "#id" of an element.
    debug: Outlines the boxes, to see the layout.
    alt: The text screen readers say for it; "" for decoration.
    height: Points, or a string with a unit: "20mm", "1.5cm", "1in".
    """
    return _element("Barcode", locals())


def TextField(
    *children: Child,
    name: str,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    break_: bool
    | Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    wrap: bool | None = None,
    min_presence_ahead: float | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    read_only: bool | None = None,
    required: bool | None = None,
    label: str | None = None,
    value: str | None = None,
    multiline: bool | None = None,
    password: bool | None = None,
    max_length: int | None = None,
    format: Mapping[str, Any] | None = None,
    no_spell: bool | None = None,
    align: Literal["left", "center", "right"] | None = None,
) -> Element:
    """A form field for text.

    name: Unique in the document; the radio buttons of a group share it.
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    break_: True or "page-before" starts a new page.
    wrap: False keeps the element on one page.
    pages: The pages that paint the element: page numbers, negative from the end.
    label: What the field is for: read by screen readers.
    """
    return _element("TextField", locals())


def Checkbox(
    *children: Child,
    name: str,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    break_: bool
    | Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    wrap: bool | None = None,
    min_presence_ahead: float | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    read_only: bool | None = None,
    required: bool | None = None,
    label: str | None = None,
    checked: bool | None = None,
    value: str | None = None,
    mark: Literal["check", "cross"] | None = None,
) -> Element:
    """A form checkbox.

    name: Unique in the document; the radio buttons of a group share it.
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    break_: True or "page-before" starts a new page.
    wrap: False keeps the element on one page.
    pages: The pages that paint the element: page numbers, negative from the end.
    label: What the field is for: read by screen readers.
    """
    return _element("Checkbox", locals())


def Radio(
    *children: Child,
    name: str,
    value: str,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    break_: bool
    | Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    wrap: bool | None = None,
    min_presence_ahead: float | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    read_only: bool | None = None,
    required: bool | None = None,
    label: str | None = None,
    checked: bool | None = None,
) -> Element:
    """A radio button; the buttons of a group have the same name.

    name: Unique in the document; the radio buttons of a group share it.
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    break_: True or "page-before" starts a new page.
    wrap: False keeps the element on one page.
    pages: The pages that paint the element: page numbers, negative from the end.
    label: What the field is for: read by screen readers.
    """
    return _element("Radio", locals())


def Select(
    *children: Child,
    name: str,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    break_: bool
    | Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    wrap: bool | None = None,
    min_presence_ahead: float | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    read_only: bool | None = None,
    required: bool | None = None,
    label: str | None = None,
    options: Sequence[str] | None = None,
    select: Sequence[str] | None = None,
    value: str | None = None,
    sort: bool | None = None,
    edit: bool | None = None,
    no_spell: bool | None = None,
    align: Literal["left", "center", "right"] | None = None,
) -> Element:
    """A form drop-down.

    name: Unique in the document; the radio buttons of a group share it.
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    break_: True or "page-before" starts a new page.
    wrap: False keeps the element on one page.
    pages: The pages that paint the element: page numbers, negative from the end.
    label: What the field is for: read by screen readers.
    select: Another name of options.
    edit: A value can be typed too.
    """
    return _element("Select", locals())


def List(
    *children: Child,
    name: str,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    break_: bool
    | Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    wrap: bool | None = None,
    min_presence_ahead: float | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    read_only: bool | None = None,
    required: bool | None = None,
    label: str | None = None,
    options: Sequence[str] | None = None,
    select: Sequence[str] | None = None,
    value: str | Sequence[str] | None = None,
    multi_select: bool | None = None,
    sort: bool | None = None,
    align: Literal["left", "center", "right"] | None = None,
) -> Element:
    """A form list box. For a bulleted list, use View and Text.

    name: Unique in the document; the radio buttons of a group share it.
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    break_: True or "page-before" starts a new page.
    wrap: False keeps the element on one page.
    pages: The pages that paint the element: page numbers, negative from the end.
    label: What the field is for: read by screen readers.
    select: Another name of options.
    """
    return _element("List", locals())


def SignatureField(
    *children: Child,
    name: str,
    class_name: str | None = None,
    style: Style | None = None,
    id: str | None = None,
    debug: bool | None = None,
    break_: bool
    | Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    wrap: bool | None = None,
    min_presence_ahead: float | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    read_only: bool | None = None,
    required: bool | None = None,
    label: str | None = None,
) -> Element:
    """An empty field to sign in a PDF viewer.

    name: Unique in the document; the radio buttons of a group share it.
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    id: Names the element, for links ("#id") and PageRef.
    debug: Outlines the boxes, to see the layout.
    break_: True or "page-before" starts a new page.
    wrap: False keeps the element on one page.
    pages: The pages that paint the element: page numbers, negative from the end.
    label: What the field is for: read by screen readers.
    """
    return _element("SignatureField", locals())


def Svg(
    *children: Child,
    width: float | str,
    height: float | str,
    fill: str | None = None,
    fill_opacity: float | str | None = None,
    fill_rule: Literal["nonzero", "evenodd"] | None = None,
    stroke: str | None = None,
    stroke_width: float | str | None = None,
    stroke_opacity: float | str | None = None,
    stroke_linecap: Literal["butt", "round", "square"] | None = None,
    stroke_linejoin: Literal["miter", "round", "bevel"] | None = None,
    stroke_dasharray: str | Sequence[float] | None = None,
    stroke_dashoffset: float | str | None = None,
    stroke_miterlimit: float | str | None = None,
    opacity: float | str | None = None,
    transform: str | None = None,
    clip_path: str | None = None,
    clip_rule: Literal["nonzero", "evenodd"] | None = None,
    marker_start: str | None = None,
    marker_mid: str | None = None,
    marker_end: str | None = None,
    visibility: Literal["visible", "hidden", "collapse"] | None = None,
    font_family: str | None = None,
    font_size: float | str | None = None,
    font_weight: float | str | None = None,
    font_style: Literal["normal", "italic"] | None = None,
    font_stretch: float | str | None = None,
    text_anchor: Literal["start", "middle", "end"] | None = None,
    dominant_baseline: str | None = None,
    id: str | None = None,
    class_name: str | None = None,
    style: Style | None = None,
    pages: Literal["first", "last", "notFirst", "notLast", "odd", "even"] | Sequence[int] | None = None,
    break_: Literal[
        "avoid",
        "page-before",
        "page-after",
        "column-before",
        "column-after",
    ]
    | Mapping[str, Any]
    | None = None,
    href: str | None = None,
    fixed: bool | None = None,
    debug: bool | None = None,
    alt: str | None = None,
    role: Literal["figure", "artifact"] | None = None,
    view_box: str | None = None,
    preserve_aspect_ratio: str | None = None,
) -> Element:
    """A vector drawing. Holds the SVG elements below and Text.

    width: Points, or a string with a unit: "20mm", "1.5cm", "1in".
    height: Points, or a string with a unit: "20mm", "1.5cm", "1in".
    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    pages: The pages that paint the element: page numbers, negative from the end.
    href: A URL, "mailto:…" or the "#id" of an element.
    debug: Outlines the boxes, to see the layout.
    alt: The text screen readers say for it; "" for decoration.
    """
    return _element("Svg", locals())


def G(
    *children: Child,
    fill: str | None = None,
    fill_opacity: float | str | None = None,
    fill_rule: Literal["nonzero", "evenodd"] | None = None,
    stroke: str | None = None,
    stroke_width: float | str | None = None,
    stroke_opacity: float | str | None = None,
    stroke_linecap: Literal["butt", "round", "square"] | None = None,
    stroke_linejoin: Literal["miter", "round", "bevel"] | None = None,
    stroke_dasharray: str | Sequence[float] | None = None,
    stroke_dashoffset: float | str | None = None,
    stroke_miterlimit: float | str | None = None,
    opacity: float | str | None = None,
    transform: str | None = None,
    clip_path: str | None = None,
    clip_rule: Literal["nonzero", "evenodd"] | None = None,
    marker_start: str | None = None,
    marker_mid: str | None = None,
    marker_end: str | None = None,
    visibility: Literal["visible", "hidden", "collapse"] | None = None,
    font_family: str | None = None,
    font_size: float | str | None = None,
    font_weight: float | str | None = None,
    font_style: Literal["normal", "italic"] | None = None,
    font_stretch: float | str | None = None,
    text_anchor: Literal["start", "middle", "end"] | None = None,
    dominant_baseline: str | None = None,
    id: str | None = None,
    class_name: str | None = None,
    style: Style | None = None,
) -> Element:
    """A group of SVG elements.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    """
    return _element("G", locals())


def Path(
    *children: Child,
    d: str,
    fill: str | None = None,
    fill_opacity: float | str | None = None,
    fill_rule: Literal["nonzero", "evenodd"] | None = None,
    stroke: str | None = None,
    stroke_width: float | str | None = None,
    stroke_opacity: float | str | None = None,
    stroke_linecap: Literal["butt", "round", "square"] | None = None,
    stroke_linejoin: Literal["miter", "round", "bevel"] | None = None,
    stroke_dasharray: str | Sequence[float] | None = None,
    stroke_dashoffset: float | str | None = None,
    stroke_miterlimit: float | str | None = None,
    opacity: float | str | None = None,
    transform: str | None = None,
    clip_path: str | None = None,
    clip_rule: Literal["nonzero", "evenodd"] | None = None,
    marker_start: str | None = None,
    marker_mid: str | None = None,
    marker_end: str | None = None,
    visibility: Literal["visible", "hidden", "collapse"] | None = None,
    font_family: str | None = None,
    font_size: float | str | None = None,
    font_weight: float | str | None = None,
    font_style: Literal["normal", "italic"] | None = None,
    font_stretch: float | str | None = None,
    text_anchor: Literal["start", "middle", "end"] | None = None,
    dominant_baseline: str | None = None,
    id: str | None = None,
    class_name: str | None = None,
    style: Style | None = None,
) -> Element:
    """An SVG path.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    """
    return _element("Path", locals())


def Rect(
    *children: Child,
    width: float | str,
    height: float | str,
    fill: str | None = None,
    fill_opacity: float | str | None = None,
    fill_rule: Literal["nonzero", "evenodd"] | None = None,
    stroke: str | None = None,
    stroke_width: float | str | None = None,
    stroke_opacity: float | str | None = None,
    stroke_linecap: Literal["butt", "round", "square"] | None = None,
    stroke_linejoin: Literal["miter", "round", "bevel"] | None = None,
    stroke_dasharray: str | Sequence[float] | None = None,
    stroke_dashoffset: float | str | None = None,
    stroke_miterlimit: float | str | None = None,
    opacity: float | str | None = None,
    transform: str | None = None,
    clip_path: str | None = None,
    clip_rule: Literal["nonzero", "evenodd"] | None = None,
    marker_start: str | None = None,
    marker_mid: str | None = None,
    marker_end: str | None = None,
    visibility: Literal["visible", "hidden", "collapse"] | None = None,
    font_family: str | None = None,
    font_size: float | str | None = None,
    font_weight: float | str | None = None,
    font_style: Literal["normal", "italic"] | None = None,
    font_stretch: float | str | None = None,
    text_anchor: Literal["start", "middle", "end"] | None = None,
    dominant_baseline: str | None = None,
    id: str | None = None,
    class_name: str | None = None,
    style: Style | None = None,
    x: float | str | None = None,
    y: float | str | None = None,
    rx: float | str | None = None,
    ry: float | str | None = None,
) -> Element:
    """An SVG rectangle.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    """
    return _element("Rect", locals())


def Circle(
    *children: Child,
    r: float | str,
    fill: str | None = None,
    fill_opacity: float | str | None = None,
    fill_rule: Literal["nonzero", "evenodd"] | None = None,
    stroke: str | None = None,
    stroke_width: float | str | None = None,
    stroke_opacity: float | str | None = None,
    stroke_linecap: Literal["butt", "round", "square"] | None = None,
    stroke_linejoin: Literal["miter", "round", "bevel"] | None = None,
    stroke_dasharray: str | Sequence[float] | None = None,
    stroke_dashoffset: float | str | None = None,
    stroke_miterlimit: float | str | None = None,
    opacity: float | str | None = None,
    transform: str | None = None,
    clip_path: str | None = None,
    clip_rule: Literal["nonzero", "evenodd"] | None = None,
    marker_start: str | None = None,
    marker_mid: str | None = None,
    marker_end: str | None = None,
    visibility: Literal["visible", "hidden", "collapse"] | None = None,
    font_family: str | None = None,
    font_size: float | str | None = None,
    font_weight: float | str | None = None,
    font_style: Literal["normal", "italic"] | None = None,
    font_stretch: float | str | None = None,
    text_anchor: Literal["start", "middle", "end"] | None = None,
    dominant_baseline: str | None = None,
    id: str | None = None,
    class_name: str | None = None,
    style: Style | None = None,
    cx: float | str | None = None,
    cy: float | str | None = None,
) -> Element:
    """An SVG circle.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    """
    return _element("Circle", locals())


def Ellipse(
    *children: Child,
    rx: float | str,
    ry: float | str,
    fill: str | None = None,
    fill_opacity: float | str | None = None,
    fill_rule: Literal["nonzero", "evenodd"] | None = None,
    stroke: str | None = None,
    stroke_width: float | str | None = None,
    stroke_opacity: float | str | None = None,
    stroke_linecap: Literal["butt", "round", "square"] | None = None,
    stroke_linejoin: Literal["miter", "round", "bevel"] | None = None,
    stroke_dasharray: str | Sequence[float] | None = None,
    stroke_dashoffset: float | str | None = None,
    stroke_miterlimit: float | str | None = None,
    opacity: float | str | None = None,
    transform: str | None = None,
    clip_path: str | None = None,
    clip_rule: Literal["nonzero", "evenodd"] | None = None,
    marker_start: str | None = None,
    marker_mid: str | None = None,
    marker_end: str | None = None,
    visibility: Literal["visible", "hidden", "collapse"] | None = None,
    font_family: str | None = None,
    font_size: float | str | None = None,
    font_weight: float | str | None = None,
    font_style: Literal["normal", "italic"] | None = None,
    font_stretch: float | str | None = None,
    text_anchor: Literal["start", "middle", "end"] | None = None,
    dominant_baseline: str | None = None,
    id: str | None = None,
    class_name: str | None = None,
    style: Style | None = None,
    cx: float | str | None = None,
    cy: float | str | None = None,
) -> Element:
    """An SVG ellipse.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    """
    return _element("Ellipse", locals())


def Line(
    *children: Child,
    x1: float | str,
    y1: float | str,
    x2: float | str,
    y2: float | str,
    fill: str | None = None,
    fill_opacity: float | str | None = None,
    fill_rule: Literal["nonzero", "evenodd"] | None = None,
    stroke: str | None = None,
    stroke_width: float | str | None = None,
    stroke_opacity: float | str | None = None,
    stroke_linecap: Literal["butt", "round", "square"] | None = None,
    stroke_linejoin: Literal["miter", "round", "bevel"] | None = None,
    stroke_dasharray: str | Sequence[float] | None = None,
    stroke_dashoffset: float | str | None = None,
    stroke_miterlimit: float | str | None = None,
    opacity: float | str | None = None,
    transform: str | None = None,
    clip_path: str | None = None,
    clip_rule: Literal["nonzero", "evenodd"] | None = None,
    marker_start: str | None = None,
    marker_mid: str | None = None,
    marker_end: str | None = None,
    visibility: Literal["visible", "hidden", "collapse"] | None = None,
    font_family: str | None = None,
    font_size: float | str | None = None,
    font_weight: float | str | None = None,
    font_style: Literal["normal", "italic"] | None = None,
    font_stretch: float | str | None = None,
    text_anchor: Literal["start", "middle", "end"] | None = None,
    dominant_baseline: str | None = None,
    id: str | None = None,
    class_name: str | None = None,
    style: Style | None = None,
) -> Element:
    """An SVG line.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    """
    return _element("Line", locals())


def Polyline(
    *children: Child,
    points: str | Sequence[float],
    fill: str | None = None,
    fill_opacity: float | str | None = None,
    fill_rule: Literal["nonzero", "evenodd"] | None = None,
    stroke: str | None = None,
    stroke_width: float | str | None = None,
    stroke_opacity: float | str | None = None,
    stroke_linecap: Literal["butt", "round", "square"] | None = None,
    stroke_linejoin: Literal["miter", "round", "bevel"] | None = None,
    stroke_dasharray: str | Sequence[float] | None = None,
    stroke_dashoffset: float | str | None = None,
    stroke_miterlimit: float | str | None = None,
    opacity: float | str | None = None,
    transform: str | None = None,
    clip_path: str | None = None,
    clip_rule: Literal["nonzero", "evenodd"] | None = None,
    marker_start: str | None = None,
    marker_mid: str | None = None,
    marker_end: str | None = None,
    visibility: Literal["visible", "hidden", "collapse"] | None = None,
    font_family: str | None = None,
    font_size: float | str | None = None,
    font_weight: float | str | None = None,
    font_style: Literal["normal", "italic"] | None = None,
    font_stretch: float | str | None = None,
    text_anchor: Literal["start", "middle", "end"] | None = None,
    dominant_baseline: str | None = None,
    id: str | None = None,
    class_name: str | None = None,
    style: Style | None = None,
) -> Element:
    """SVG lines between points.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    """
    return _element("Polyline", locals())


def Polygon(
    *children: Child,
    points: str | Sequence[float],
    fill: str | None = None,
    fill_opacity: float | str | None = None,
    fill_rule: Literal["nonzero", "evenodd"] | None = None,
    stroke: str | None = None,
    stroke_width: float | str | None = None,
    stroke_opacity: float | str | None = None,
    stroke_linecap: Literal["butt", "round", "square"] | None = None,
    stroke_linejoin: Literal["miter", "round", "bevel"] | None = None,
    stroke_dasharray: str | Sequence[float] | None = None,
    stroke_dashoffset: float | str | None = None,
    stroke_miterlimit: float | str | None = None,
    opacity: float | str | None = None,
    transform: str | None = None,
    clip_path: str | None = None,
    clip_rule: Literal["nonzero", "evenodd"] | None = None,
    marker_start: str | None = None,
    marker_mid: str | None = None,
    marker_end: str | None = None,
    visibility: Literal["visible", "hidden", "collapse"] | None = None,
    font_family: str | None = None,
    font_size: float | str | None = None,
    font_weight: float | str | None = None,
    font_style: Literal["normal", "italic"] | None = None,
    font_stretch: float | str | None = None,
    text_anchor: Literal["start", "middle", "end"] | None = None,
    dominant_baseline: str | None = None,
    id: str | None = None,
    class_name: str | None = None,
    style: Style | None = None,
) -> Element:
    """A closed SVG shape between points.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    """
    return _element("Polygon", locals())


def Defs(
    *children: Child,
) -> Element:
    """SVG elements to refer to: gradients, clip paths, markers."""
    return _element("Defs", locals())


def ClipPath(
    *children: Child,
    id: str,
    clip_path_units: Literal["userSpaceOnUse", "objectBoundingBox"] | None = None,
) -> Element:
    """An SVG clip path."""
    return _element("ClipPath", locals())


def Marker(
    *children: Child,
    id: str,
    fill: str | None = None,
    fill_opacity: float | str | None = None,
    fill_rule: Literal["nonzero", "evenodd"] | None = None,
    stroke: str | None = None,
    stroke_width: float | str | None = None,
    stroke_opacity: float | str | None = None,
    stroke_linecap: Literal["butt", "round", "square"] | None = None,
    stroke_linejoin: Literal["miter", "round", "bevel"] | None = None,
    stroke_dasharray: str | Sequence[float] | None = None,
    stroke_dashoffset: float | str | None = None,
    stroke_miterlimit: float | str | None = None,
    opacity: float | str | None = None,
    transform: str | None = None,
    clip_path: str | None = None,
    clip_rule: Literal["nonzero", "evenodd"] | None = None,
    marker_start: str | None = None,
    marker_mid: str | None = None,
    marker_end: str | None = None,
    visibility: Literal["visible", "hidden", "collapse"] | None = None,
    font_family: str | None = None,
    font_size: float | str | None = None,
    font_weight: float | str | None = None,
    font_style: Literal["normal", "italic"] | None = None,
    font_stretch: float | str | None = None,
    text_anchor: Literal["start", "middle", "end"] | None = None,
    dominant_baseline: str | None = None,
    class_name: str | None = None,
    style: Style | None = None,
    view_box: str | None = None,
    preserve_aspect_ratio: str | None = None,
    ref_x: float | str | None = None,
    ref_y: float | str | None = None,
    marker_width: float | str | None = None,
    marker_height: float | str | None = None,
    orient: float | str | None = None,
    marker_units: Literal["strokeWidth", "userSpaceOnUse"] | None = None,
) -> Element:
    """An SVG marker, for the ends of lines.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    """
    return _element("Marker", locals())


def Tspan(
    *children: Child,
    fill: str | None = None,
    fill_opacity: float | str | None = None,
    fill_rule: Literal["nonzero", "evenodd"] | None = None,
    stroke: str | None = None,
    stroke_width: float | str | None = None,
    stroke_opacity: float | str | None = None,
    stroke_linecap: Literal["butt", "round", "square"] | None = None,
    stroke_linejoin: Literal["miter", "round", "bevel"] | None = None,
    stroke_dasharray: str | Sequence[float] | None = None,
    stroke_dashoffset: float | str | None = None,
    stroke_miterlimit: float | str | None = None,
    opacity: float | str | None = None,
    transform: str | None = None,
    clip_path: str | None = None,
    clip_rule: Literal["nonzero", "evenodd"] | None = None,
    marker_start: str | None = None,
    marker_mid: str | None = None,
    marker_end: str | None = None,
    visibility: Literal["visible", "hidden", "collapse"] | None = None,
    font_family: str | None = None,
    font_size: float | str | None = None,
    font_weight: float | str | None = None,
    font_style: Literal["normal", "italic"] | None = None,
    font_stretch: float | str | None = None,
    text_anchor: Literal["start", "middle", "end"] | None = None,
    dominant_baseline: str | None = None,
    id: str | None = None,
    class_name: str | None = None,
    style: Style | None = None,
    x: float | str | Sequence[float] | None = None,
    y: float | str | Sequence[float] | None = None,
    dx: float | str | Sequence[float] | None = None,
    dy: float | str | Sequence[float] | None = None,
    rotate: float | str | Sequence[float] | None = None,
    letter_spacing: float | str | None = None,
    word_spacing: float | str | None = None,
    text_decoration: str | None = None,
    text_length: float | str | None = None,
    length_adjust: Literal["spacing", "spacingAndGlyphs"] | None = None,
    direction: Literal["ltr", "rtl"] | None = None,
    text_orientation: Literal["mixed", "upright", "sideways"] | None = None,
    font_feature_settings: str | None = None,
    font_variant: str | None = None,
    font_kerning: Literal["auto", "normal", "none"] | None = None,
    baseline_shift: float | str | None = None,
    alignment_baseline: str | None = None,
) -> Element:
    """A run of SVG text.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    """
    return _element("Tspan", locals())


def TextPath(
    *children: Child,
    fill: str | None = None,
    fill_opacity: float | str | None = None,
    fill_rule: Literal["nonzero", "evenodd"] | None = None,
    stroke: str | None = None,
    stroke_width: float | str | None = None,
    stroke_opacity: float | str | None = None,
    stroke_linecap: Literal["butt", "round", "square"] | None = None,
    stroke_linejoin: Literal["miter", "round", "bevel"] | None = None,
    stroke_dasharray: str | Sequence[float] | None = None,
    stroke_dashoffset: float | str | None = None,
    stroke_miterlimit: float | str | None = None,
    opacity: float | str | None = None,
    transform: str | None = None,
    clip_path: str | None = None,
    clip_rule: Literal["nonzero", "evenodd"] | None = None,
    marker_start: str | None = None,
    marker_mid: str | None = None,
    marker_end: str | None = None,
    visibility: Literal["visible", "hidden", "collapse"] | None = None,
    font_family: str | None = None,
    font_size: float | str | None = None,
    font_weight: float | str | None = None,
    font_style: Literal["normal", "italic"] | None = None,
    font_stretch: float | str | None = None,
    text_anchor: Literal["start", "middle", "end"] | None = None,
    dominant_baseline: str | None = None,
    id: str | None = None,
    class_name: str | None = None,
    style: Style | None = None,
    letter_spacing: float | str | None = None,
    word_spacing: float | str | None = None,
    text_decoration: str | None = None,
    text_length: float | str | None = None,
    length_adjust: Literal["spacing", "spacingAndGlyphs"] | None = None,
    direction: Literal["ltr", "rtl"] | None = None,
    text_orientation: Literal["mixed", "upright", "sideways"] | None = None,
    font_feature_settings: str | None = None,
    font_variant: str | None = None,
    font_kerning: Literal["auto", "normal", "none"] | None = None,
    href: str | None = None,
    path: str | None = None,
    start_offset: float | str | None = None,
    side: Literal["left", "right"] | None = None,
    method: Literal["align", "stretch"] | None = None,
    spacing: Literal["auto", "exact"] | None = None,
) -> Element:
    """SVG text along a path.

    class_name: Tailwind CSS classes.
    style: CSS properties in camelCase, applied after class_name: { "fontSize": 12, "color": "#1e40af" }.
    """
    return _element("TextPath", locals())


def LinearGradient(
    *children: Child,
    id: str,
    x1: float | str | None = None,
    y1: float | str | None = None,
    x2: float | str | None = None,
    y2: float | str | None = None,
    cx: float | str | None = None,
    cy: float | str | None = None,
    r: float | str | None = None,
    fx: float | str | None = None,
    fy: float | str | None = None,
    fr: float | str | None = None,
    gradient_units: Literal["userSpaceOnUse", "objectBoundingBox"] | None = None,
    gradient_transform: str | None = None,
) -> Element:
    """An SVG linear gradient. Holds Stop elements."""
    return _element("LinearGradient", locals())


def RadialGradient(
    *children: Child,
    id: str,
    x1: float | str | None = None,
    y1: float | str | None = None,
    x2: float | str | None = None,
    y2: float | str | None = None,
    cx: float | str | None = None,
    cy: float | str | None = None,
    r: float | str | None = None,
    fx: float | str | None = None,
    fy: float | str | None = None,
    fr: float | str | None = None,
    gradient_units: Literal["userSpaceOnUse", "objectBoundingBox"] | None = None,
    gradient_transform: str | None = None,
) -> Element:
    """An SVG radial gradient. Holds Stop elements."""
    return _element("RadialGradient", locals())


def Stop(
    *children: Child,
    offset: float | str,
    stop_color: str,
    stop_opacity: float | str | None = None,
) -> Element:
    """A colour of an SVG gradient."""
    return _element("Stop", locals())
