# Inkoxide for Python

PDFs from Python: invoices, reports, tickets, letters. You describe the pages with elements and
Tailwind classes, and a Rust engine lays them out, with flexbox, grid, tables that split across
pages, headers, footers and page numbers. No browser to start and no system library to install: one
wheel, with the fonts in it.

```sh
pip install inkoxide
```

```python
from pathlib import Path

from inkoxide import Cell, Document, Footer, Page, PageNumber, Row, Table, Text, View, render

items = [("Design", 1200), ("Development", 3400), ("Hosting", 240)]

pdf = render(
    Document(
        Page(
            View(
                Text("Invoice", class_name="text-3xl font-bold"),
                Text("INV-2041", class_name="text-slate-500"),
                class_name="flex-row justify-between items-end",
            ),
            Table(
                Row(Cell("Item"), Cell("Amount", class_name="text-right"), class_name="font-bold"),
                [
                    Row(
                        Cell(name, class_name="p-2 border-b border-slate-200"),
                        Cell(f"${amount:,}", class_name="p-2 border-b border-slate-200 text-right"),
                    )
                    for name, amount in items
                ],
                columns=["1fr", 100],
                header_rows=1,
                class_name="mt-8",
            ),
            Footer(Text("Page ", PageNumber(), class_name="text-xs text-slate-400 text-center")),
            class_name="p-12 text-sm",
        ),
        title="Invoice INV-2041",
    )
)
Path("invoice.pdf").write_bytes(pdf)
```

An element takes what it holds first, then its props by name: `class_name`, `style`, `min_height`.
Lists are flattened, and `None` and `False` hold nothing, so `total > 0 and Text("Due")` works. A
name that is a Python keyword has an underscore after it: `break_="avoid"`. Editors complete the
props of each element and show what they do.

A template is a function that returns a document. There is nothing else to learn: no template
language, no context, no files to find.

## Documents as JSON

An element is a dict, `{"type": "Text", "className": "font-bold", "children": ["Hello"]}`, the
format of [`@inkoxide/json`](https://github.com/eddiesr93/inkoxide/tree/main/packages/json), so a document can come from a
database, an API or a model. `render` takes the dict or its JSON text.

`check(document)` gives every problem of a document that does not render, as `Issue`s with a `path`,
a `message` that says what was probably meant, a `code` and the `component`. For a model that writes
documents, `document_reference()` is the format in Markdown, for its prompt, and
`document_schema()` its JSON Schema:

```python
from inkoxide import check, document_reference

issues = check(document)
if issues:
    answer = "\n".join(f"{i.path}: {i.message}" for i in issues)
```

## Rendering

| | |
|---|---|
| `render(document)` | The PDF, as `bytes` |
| `render_to_result(document)` | A `RenderResult`: `pdf`, `pages`, `warnings` and `fonts` |

Both take, by name:

| | |
|---|---|
| `images` | Files by the ids that `src` names: `images={"logo": Path("logo.png")}` |
| `creation_date` | A `datetime`, or RFC 3339 text. Without it the same document gives the same bytes |
| `threads` | Cores a render may use. All of them by default |
| `compress`, `subset_fonts` | `True` by default |

PDF/A, PDF/UA, tagged PDF, passwords and attachments are props of `Document`:
`Document(..., pdf_a="3b", attachments=[{"name": "data.xml", "data": xml, "relationship": "alternative"}])`.

A render that fails raises `InkoxideError`, with the `code`, `path` and `component` of the first
problem and all of them in `issues`.

Renders leave the GIL, so threads render side by side. In `asyncio`:

```python
pdf = await asyncio.to_thread(render, document)
```

With FastAPI or Django, answer with the bytes and `application/pdf`. The first render of a process
takes about 0.1 s more, to load the front end; `document_reference()` at startup takes it there.

## Images and other PDFs

`src` takes a `Path`, `bytes`, an id in `images` or a `data:` URL. PNG, JPEG, GIF, WebP and SVG work:

```python
Image(src=Path("logo.svg"), class_name="w-32")
```

A `Path` is read as it is, so make it from names your code chose. A URL is not fetched: download the
file and pass its bytes. A PDF works too: `Image(src=Path("terms.pdf"), page=2)` shows one page,
and `PdfPages(src=Path("terms.pdf"))` adds them all.

## Fonts

Inter, Inter Display, Noto Sans and Roboto Mono come with the package. Any other:

```python
register_font("Brand", Path("Brand-Regular.ttf"))
register_font("Brand", Path("Brand-Bold.ttf"), weight=700)
```

Then `class_name="font-[Brand]"`. `style="italic"` is for an italic face, and a variable font takes
ranges: `weight=(100, 900)`.

## Compatibility

Python 3.10 and later, on Linux (glibc 2.28 and musl 1.2) and macOS, x86-64 and ARM, and on Windows
x86-64. It works under
gunicorn and other servers that fork.

The components are those of the other front ends: see the
[guide](https://github.com/eddiesr93/inkoxide/blob/main/packages/react/GUIDE.md) for what each does.

## Licence

MIT. The bundled fonts are under the SIL Open Font License 1.1.
