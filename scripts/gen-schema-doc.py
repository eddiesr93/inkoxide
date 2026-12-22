#!/usr/bin/env python3
"""Generates docs/SCHEMA.md from packages/schema/document.v2.json, and
checks that its table of validation codes lists exactly the codes of
`ValidationCode` (crates/core/src/error.rs).

  scripts/gen-schema-doc.py          # rewrite docs/SCHEMA.md
  scripts/gen-schema-doc.py --check  # fail if docs/SCHEMA.md is stale
"""
import json
import pathlib
import re
import sys

root = pathlib.Path(__file__).resolve().parent.parent
schema = json.loads((root / "packages/schema/document.v2.json").read_text())
defs = schema["$defs"]

INTRO = """# Document schema v2

> Generated from [`packages/schema/document.v2.json`](../packages/schema/document.v2.json) by
> `scripts/gen-schema-doc.py`. Do not edit by hand; edit the schema and
> regenerate. Behavioural notes live in the schema `description`s and in
> [ARCHITECTURE.md](ARCHITECTURE.md).

## Conventions

- **Units.** Every length is in PDF points (1/72 in). Percentages
  (`"50%"`) are allowed only where the type says `Length` or
  `LengthPercent`; they resolve against the containing block (width for
  padding and horizontal properties, as in CSS). Gaps resolve against the
  box's own content box, and a percentage height needs a containing block
  with a set height: the page content box, for a child of the page.
- **Numbers.** An integer may be written with a zero fraction (`400.0`),
  as JSON Schema reads it. Other numbers are read as 32-bit floats, so a
  number past a bound by less than a float's precision there is read as
  the bound and accepted (`1000000.01` where the maximum is `1000000`).
  Percentages and `fr` sizes are bounded as written: `"10000.0001%"` is
  out of range.
- **Colours.** A CSS colour string (`"#1e40af"`, `"rgb(30 64 175)"`) or
  `[r, g, b, a]` floats in `[0, 1]`; DeviceRGB in the PDF.
- **Strictness.** Unknown properties are errors (`UNKNOWN_FIELD`), as are
  properties on the wrong node type (e.g. `runs` on a `box`) and text-only
  style properties on non-text nodes (`STYLE_NOT_APPLICABLE`).
- **Resolved input.** Nothing is inherited from box to box. A text node's
  `font`, `size` and `color` are the defaults of its own runs.
- **Defaults** follow CSS flexbox except `flexDirection`, which defaults to
  `column` (document flow is vertical).
- **Header/footer.** Laid out at the full page width: once, or again on
  every page when it shows page numbers. The header is painted at the top
  of every physical page (y = 0), the footer with its bottom edge on the
  bottom of the page. Use their padding to inset them and size the page
  margins so the flow does not overlap them.
- **Runs.** A run is text, or by its `kind` something in place of text:
  `pageNumber`, `totalPages`, `bookmarkTitle`, `leader`, `image`, `note`
  or `attachment`. It takes its `font`, `size` and `color` from its text
  node when it sets none; a note's or an attachment's `color` is its
  icon's.
- **Page numbers.** A run of kind `pageNumber` or `totalPages`
  is filled in after pagination, and the text wraps and aligns at the
  width of the digits. A header, a footer or an overlay is laid out with
  each page's numbers. Flow text is laid out with the numbers of the page
  it lands on, and the flow is paginated again if they move it. Flow text
  painted on several pages (in a fixed node or a table's header rows)
  reserves the width of `999` in the run's font for each page's digits; a
  longer number can overflow that space.
- **Page references.** A `pageNumber` run with `of: "id"` shows the number of the
  page the node with that `id` starts on, as an entry of a table of
  contents does, and is laid out like a page number: at the width of its
  digits, with the flow paginated again when the numbers move it, and at
  the width of `999` in flow text painted on several pages. The `id` is
  one a `#id` link could name; any other is `UNKNOWN_ANCHOR`. A node
  painted on several pages counts on the first of them.
- **Leaders.** A `leader` run with `pattern: ". "` fills the room its line has
  left with the pattern repeated: the dots between an entry of a table
  of contents and its page number. It takes no room when the
  lines are broken, and it stays on the line of what follows it. When
  the line is painted, the leaders on it share the room between the
  line's width and its box's, and the line then fills its box whatever
  its `textAlign`; a justified line's spaces keep their width. Each
  draws its pattern whole, in the run's font and unshaped (a pattern
  with a character the font lacks, or in a colour font, draws nothing),
  on a grid from the right edge of the line box, so the leaders of
  several lines line up. A text node as wide as its content has no room
  to fill.
- **Bookmark titles.** A run with `bookmarkTitle: level`, in a header, a
  footer or an overlay (a fixed, absolutely positioned page child), shows
  the title of the last bookmark of that level that starts on the page
  it is painted on or on an earlier one: a running header. It is empty
  before the first such bookmark, and after a bookmark of a lower level
  until the next of its own. The header, footer or overlay is laid out
  on each page with the titles as the runs' text, shaped like any text.
  Anywhere else the run is `INVALID_VALUE`.
- **Images.** Intrinsic size is the pixel size at 96 dpi (1 px = 0.75 pt),
  like CSS. An image with no `width` and no `height` that is wider than
  the room it has is scaled down to fit it, keeping its aspect ratio
  (CSS would let it overflow). `objectFit` defaults to `fill`, like CSS `object-fit`, and
  `objectPosition` places a fitted image in its box like `object-position`
  (centred by default; what falls outside the box is clipped).

## Validation error codes

| Code | Meaning |
|---|---|
| `PARSE_ERROR` | Input is not well-formed JSON or MessagePack |
| `UNSUPPORTED_VERSION` | `version` is not `2`; a version 1 document needs Inkoxide 1.x |
| `UNKNOWN_FIELD` | Property not allowed at this position |
| `MISSING_FIELD` | Required property missing |
| `INVALID_TYPE` | Wrong JSON type |
| `INVALID_VALUE` | Value not in the allowed set / wrong format; a string too short or too long; an array with more items than its fixed length; `break` where pagination does not apply (headers, footers, table cells, fixed overlays), or a forced break where it would do nothing (see `Break.before`) |
| `OUT_OF_RANGE` | Number outside its allowed range; page margins that leave no room for content |
| `DUPLICATE_ID` | Font id declared twice, attachment `name` or XMP schema `prefix` declared twice, or form field `name` used twice (except by the buttons of one radio group), or used both for a field and for a group of fields (`a` and `a.b`) |
| `UNKNOWN_FONT` | Font id not declared in `fonts` |
| `FONT_NOT_REGISTERED` | Declared font has no registered bytes |
| `UNKNOWN_IMAGE` | Image `src` not provided in the render options |
| `INVALID_IMAGE` | Image data cannot be decoded (a JPEG is not decoded: its structure is checked) |
| `IMAGE_TOO_LARGE` | Raster image (not SVG) over 50 megapixels (width × height). An SVG has its own limit: a width or height over 100,000 px is `INVALID_IMAGE` |
| `UNKNOWN_ATTACHMENT` | An `attachment` names a file not declared in `attachments` |
| `ATTACHMENT_NOT_REGISTERED` | An attachment's `src` not provided in the render options. A render reports it, and so does validation given the render's options |
| `ATTACHMENT_TOO_LARGE` | An attachment over 64 MiB, or attachments over 256 MiB together |
| `STYLE_NOT_APPLICABLE` | Style property set on a node type it does not apply to |
| `INVALID_TABLE` | Inconsistent table structure (spans, columns, header rows) |
| `INVALID_NODE` | Node type not allowed here (e.g. `pageBreak` in a header) |
| `UNKNOWN_ANCHOR` | A `#id` link or a `pageNumber` run's `of` names no displayed node `id` in the page body, flow or overlays (ids in headers, footers and under `display: none` are not destinations) |
| `PDFA_CONFLICT` | The document uses something the PDF/A level does not allow: at any level, a page side under 3 points (at the page's `size`); under PDF/A-1b, transparency (a colour with alpha below 1, `opacity` below 1, `debug`, an image, inline image, emoji image or background image with partial alpha (unless the render option `flattenAlpha` draws it on white; binary alpha is a stencil mask), an SVG drawn with opacity, a mask, a blend mode, an isolated group or a clip path other than one path, or a colour glyph that needs transparency: a bitmap with partial alpha or a layer with an opacity); under PDF/A-1b, 2b and 2a, `attachments` (at `attachments[0]`). A render reports it at the first such use, and so does validation given the render's options, but for colour glyphs: a render checks those once the text is shaped, after the rest, and names one only when nothing else conflicts |
| `UA_CONFLICT` | With the render option `pdfUA`: the document lacks something PDF/UA requires (`meta.title`, `meta.lang`, `alt` on an image or a `figure` box, `label` on a field, headings that go down one level at a time from `h1`, a `listItem` inside a `list`, a `listBody` inside a `listItem` and a `tocItem` inside a `toc`; with `pdfUA: '2'`, no `#id` link to decoration, a `fixed` or `artifact` node, and no bookmark on it). A render reports it at the first such thing, and so does validation given the render's options |

Each error is `{ "code", "path", "message" }`, with `path` like
`pages[0].children[3].runs[1].font`. Validation returns at most 100
errors. A problem found while reading the document's structure (input
that does not parse, an unknown or missing property, a wrong type, a
value the reader rejects) is returned alone, as the rest cannot be
checked.
"""


def type_of(p):
    if "$ref" in p:
        name = p["$ref"].split("/")[-1]
        return f"[`{name}`](#{name.lower()})"
    if "const" in p:
        return f"`{json.dumps(p['const'])}`"
    if "enum" in p:
        return " \\| ".join(f"`{json.dumps(v)}`" for v in p["enum"])
    if "oneOf" in p:
        return " or ".join(nested(o) for o in p["oneOf"])
    t = p.get("type", "")
    if t == "array" and "prefixItems" in p:
        return "`[` " + ", ".join(nested(i) for i in p["prefixItems"]) + " `]`"
    if t == "object" and "properties" in p:
        if p.get("required"):
            req = p["required"]
            types = "; ".join(f"`{k}`: {nested(p['properties'][k])}" for k in req)
            return f"`{{{', '.join(req)}}}` ({types})"
        keys = ", ".join(f"`{k}`" for k in p["properties"])
        return f"object with {keys}"
    if t == "array":
        items = p.get("items", {})
        each = constraints(items, defaults=False)
        return f"array of {type_of(items)}" + (f" (each {each})" if each else "")
    out = f"`{t}`" if t else ""
    if "pattern" in p:
        out += f" matching `{p['pattern']}`"
    return out


def nested(p):
    """The type of a value inside another type (a `oneOf` branch, an object
    key, an array item), with its constraints, which have no Notes column."""
    c = constraints(p, defaults=False)
    return type_of(p) + (f" ({c})" if c else "")


def number(v):
    """A bound as written in the schema: `0.000001`, not `1e-06`."""
    return f"{v:f}".rstrip("0").rstrip(".") if isinstance(v, float) else str(v)


def constraints(p, defaults=True):
    parts = []
    for key, label in [
        ("minimum", "≥"),
        ("exclusiveMinimum", ">"),
        ("maximum", "≤"),
        ("exclusiveMaximum", "<"),
        ("minLength", "min length"),
        ("maxLength", "max length"),
        ("minProperties", "min properties"),
        ("maxProperties", "max properties"),
    ]:
        if key in p:
            parts.append(f"{label} {number(p[key])}")
    if "minItems" in p and p.get("maxItems") == p["minItems"]:
        parts.append(f"exactly {p['minItems']} items")
    else:
        for key, label in [("minItems", "min items"), ("maxItems", "max items")]:
            if key in p:
                parts.append(f"{label} {p[key]}")
    if "format" in p:
        parts.append(f"format `{p['format']}`")
    if "const" in p.get("not", {}):
        parts.append(f"≠ {json.dumps(p['not']['const'])}")
    if "pattern" in p.get("not", {}):
        parts.append(f"not matching `{p['not']['pattern']}`")
    if "default" in p and defaults:
        parts.append(f"default `{json.dumps(p['default'])}`")
    return ", ".join(parts)


def obj_section(name, d):
    lines = [f"### {name}", ""]
    if "description" in d:
        lines += [d["description"], ""]
    props = d.get("properties", {})
    if props:
        req = set(d.get("required", []))
        lines += ["| Property | Type | Required | Notes |", "|---|---|---|---|"]
        for k, p in props.items():
            notes = "; ".join(x for x in [constraints(p), p.get("description", "").replace("\n", " ")] if x)
            lines.append(f"| `{k}` | {type_of(p)} | {'yes' if k in req else ''} | {notes} |")
        lines.append("")
    elif "oneOf" in d or "type" in d or "enum" in d:
        lines += [f"Type: {type_of(d)}" + (f" ({constraints(d)})" if constraints(d) else ""), ""]
    return lines


error_rs = (root / "crates/core/src/error.rs").read_text()
engine_codes = re.findall(r'^\s*\w+ = "([A-Z_]+)",$', error_rs.split("validation_codes! {")[1].split("\n}")[0], re.M)
table_codes = re.findall(r"^\| `([A-Z_]+)` \|", INTRO, re.M)
if sorted(engine_codes) != sorted(table_codes):
    print(
        "the validation code table in scripts/gen-schema-doc.py differs from ValidationCode "
        f"in crates/core/src/error.rs: missing {sorted(set(engine_codes) - set(table_codes))}, "
        f"extra {sorted(set(table_codes) - set(engine_codes))}"
    )
    sys.exit(1)

out = [INTRO, "## Document (top level)", ""]
out += obj_section("Document", schema)[2:]
out += ["## Definitions", ""]
for name, d in defs.items():
    out += obj_section(name, d)
text = "\n".join(out).rstrip() + "\n"

target = root / "docs/SCHEMA.md"
if "--check" in sys.argv:
    if not target.exists() or target.read_text() != text:
        print("docs/SCHEMA.md is stale: run scripts/gen-schema-doc.py")
        sys.exit(1)
    print("docs/SCHEMA.md: up to date")
else:
    target.write_text(text)
    print(f"wrote {target.relative_to(root)}")
