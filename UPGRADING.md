# Upgrading

## From 1.x to 2.0

### Documents are schema version 2

The engine reads `"version": 2` only. A version 1 document fails with `UNSUPPORTED_VERSION`; set
`version` to `2` and rewrite the shapes that changed, listed below. Templates written with React,
Vue, Svelte or Angular need no change for the schema: the front ends write version 2.

### Keywords are spelt as in CSS

| Version 1                       | Version 2                         |
| ------------------------------- | --------------------------------- |
| `"decoration": "lineThrough"`   | `"decoration": "line-through"`    |
| `"verticalAlign": "textTop"`    | `"verticalAlign": "text-top"`     |
| `"verticalAlign": "textBottom"` | `"verticalAlign": "text-bottom"`  |

The front ends' style props follow: `textDecoration: 'lineThrough'` is now
`textDecoration: 'line-through'`, and `verticalAlign: 'textTop'` / `'textBottom'` are
`'text-top'` / `'text-bottom'`.

### A box rotates with `transform`

`Style.rotate` is gone: write `"transform": [{ "rotate": 30 }]`, first in the list when the box
has other transform functions. The front ends keep the CSS `rotate` style prop and Tailwind's
`rotate-*`, and write it as a transform.

### A page fills with `backgroundColor`

A page's `background` is `backgroundColor`, as a box's is.

### A table row styles itself with `style`

A row's `minHeight` and `backgroundColor` move into its `style`:
`{ "style": { "minHeight": 20, "backgroundColor": "#f3f4f6" }, "cells": […] }`. They are the
only keys a row's style takes; the rest of a box's style goes on its cells.

### Edges take one value for every side

`padding`, `margin`, `inset`, `borderWidth`, `borderColor` and a page's `margin` take one value
for every side, as `borderStyle` did: `"padding": 8` is `{ "top": 8, "right": 8, "bottom": 8,
"left": 8 }`. Objects of sides read as before, so documents need no change for this.

### A table cell aligns its content with its own `verticalAlign`

A cell's `verticalAlign` moves out of its `style` onto the cell, beside `colSpan`:
`{ "verticalAlign": "middle", "style": { … }, "children": […] }`. `Style` no longer has a
`verticalAlign`; a text run keeps its own. The front ends' `<Cell>` takes it as before.

### Images take `objectFit`, and an `objectPosition` pair

An image's `fit` is `objectFit`, as in CSS, on an `image` node, a `backgroundImage` and a run's
`image`. `objectPosition` is an `[x, y]` pair, as `transformOrigin` is:
`{ "x": "left", "y": "25%" }` is `["left", "25%"]`, and an axis left out is `"center"`. The front
ends' `fit` prop, `objectFit` and `objectPosition` style props and `object-*` classes write the
new shapes.

### Fields, notes and attachments sit on their nodes

A `field`, `note` or `attachment` node takes its properties beside `type`, as an `image` node
does, instead of in an object of its own:
`{ "type": "note", "note": { "contents": "Check" } }` is
`{ "type": "note", "contents": "Check" }`, and `{ "type": "field", "field": { "name": "email",
"kind": "text" } }` is `{ "type": "field", "name": "email", "kind": "text" }`. A note or an
attachment in a line of text keeps its object: `{ "note": { … }, "font": …, "size": … }`. The
front ends write the new shape.

### Runs say what they are with `kind`

A run that is not text says what it is with `kind`, and takes that kind's properties beside it:

| Version 1                                                | Version 2                                            |
| -------------------------------------------------------- | ---------------------------------------------------- |
| `{ "placeholder": "pageNumber", … }`                     | `{ "kind": "pageNumber", … }`                        |
| `{ "placeholder": "totalPages", … }`                     | `{ "kind": "totalPages", … }`                        |
| `{ "pageOf": "totals", … }`                              | `{ "kind": "pageNumber", "of": "totals", … }`        |
| `{ "bookmarkTitle": 1, … }`                              | `{ "kind": "bookmarkTitle", "level": 1, … }`         |
| `{ "leader": ". ", … }`                                  | `{ "kind": "leader", "pattern": ". ", … }`           |
| `{ "image": { "src": "logo", "height": 12 }, … }`        | `{ "kind": "image", "src": "logo", "height": 12, … }` |
| `{ "note": { "contents": "Check" }, … }`                 | `{ "kind": "note", "contents": "Check", … }`         |
| `{ "attachment": { "file": "data.csv" }, … }`            | `{ "kind": "attachment", "file": "data.csv", … }`    |

A text run needs no `kind`. A note's or an attachment's `color` is the run's `color`. A run no
longer needs its own `font` and `size`: a text node takes `font`, `size` and `color`, and its runs
that set none take them from it. The front ends write the new shapes.

### Front-end props take their 2.0 names

| Before                                                           | 2.0                                     |
| ---------------------------------------------------------------- | --------------------------------------- |
| `<Document conformance="PDF/A-2b">`                              | `<Document pdfA>` or `pdfA="2b"`        |
| `conformance="PDF/A-3b"`, `"PDF/A-1b"`, `"PDF/A-2a"`, `"PDF/A-3a"` | `pdfA="3b"`, `"1b"`, `"2a"`, `"3a"`   |
| `<Spacer h={12} w={4} />`                                        | `<Spacer height={12} width={4} />`      |
| `<Link src="#totals">`                                           | `<Link href="#totals">`                 |
| `format={{ nDec, sepComma, negStyle, currencyPrepend, param }}`  | `decimals`, `separators`, `negative`, `currencyBefore`, `pattern` |
| `format={{ type: 'zip4' }}`                                      | `type: 'zipPlus4'`                      |

`<Document pdfA>` takes the values of the render option `pdfA`. The old names fail with a message
that names the new one. A format no longer changes its defaults when it uses the Acrobat names:
a number or percent has 2 decimals and `'1,234.56'` unless it says otherwise, and a time's
pattern is written out (`'h:MM tt'`), not a style index.

### Angular's directives take their 2.0 names

| Before                                           | 2.0                                                 |
| ------------------------------------------------ | --------------------------------------------------- |
| `InkPdfDownload`, `<a [inkPdfDownload]>`         | `InkPdfDownloadLink`, `<a [inkPdfDownloadLink]>`    |
| `inkPdfDownloadFile="invoice.pdf"`               | `inkPdfDownloadLinkFileName="invoice.pdf"`          |
| `[inkPdfDownloadOptions]`                        | `[inkPdfDownloadLinkOptions]`                       |
| `#link="inkPdfDownload"`                         | `#link="inkPdfDownloadLink"`                        |
| `[inkPdfViewerToolbar]="false"`                  | `[inkPdfViewerShowToolbar]="false"`                 |
| `InjectPdfResult`                                | `UsePdfResult`, as in React and Vue                 |

### React's `usePdf` follows its element

`usePdf(<Invoice invoice={invoice} />)` renders again when the element is another document,
as `<PdfViewer>`, `<PdfDownloadLink>` and the other front ends' hooks do. An element made again
with equal props is the same document and does not render again. Code that called `update()`
after changing the element can drop the call.

### `@inkoxide/react` exports what the other front ends export

The low-level names it re-exported from `@inkoxide/tree` before 1.0 are gone from it: import
`assertValidTree`, `validateTree`, `HOST`, `HOST_NAME`, `FontRegistry`, `fonts`, `loadTailwind`,
`imageSource`, `parsePath` and the rest from `@inkoxide/tree`. `PdfALevel` and `PdfUaPart` stay,
in every front end, as the types of `<Document pdfA pdfUA>`.

### Node.js 24

The packages need Node.js 24 or later.

### What 1.x deprecated is gone

| Removed                                                              | Use                                                  |
| -------------------------------------------------------------------- | ---------------------------------------------------- |
| `timings.reactMs`                                                    | `timings.templateMs`                                 |
| `FontRegistry.loadDirectory(dir, faces)` and a face's `file`         | read each file and pass its bytes to `register`      |
| `FontRegistry.families()`                                            | nothing: no part of Inkoxide used it                 |
| `TwStyle`, `TwKey`                                                   | `FlatStyle`, `FlatStyleKey`                          |
| `ENUMS`, `Reader`, `evalDim`, `substituteVars`, `parseFontFamily` from `@inkoxide/style` | nothing: they are internal              |
| `TailwindCompiler`, `SUPPORTED`, `UNSUPPORTED` from `@inkoxide/tailwind` | `initTailwind({ css })` for a theme; docs/TAILWIND_SUPPORT.md for the list |
| `bg-brand`, `text-ink` and the other colours of the default Tailwind theme | your own theme: `initTailwind({ css })` with `--color-brand` and the others |

## From 0.10 to 1.0

1.0 adds front ends for Vue, Svelte and Angular beside React. React templates render as before,
to the same PDFs; what changes is where they import from.

### React templates import from `@inkoxide/react`

The components and the render functions moved from `@inkoxide/render` to `@inkoxide/react`, so
that every framework has one package of its own:

```sh
npm uninstall @inkoxide/render
npm install @inkoxide/react
```

| 0.10 | 1.0 |
|---|---|
| `import { Document, Page, Text, renderToFile } from '@inkoxide/render'` | `from '@inkoxide/react'` |
| `from '@inkoxide/render/browser'` | `from '@inkoxide/react/browser'` |
| `from '@inkoxide/render/templates'` | `from '@inkoxide/react/templates'` |

Every name is there, with the same props and options. `@inkoxide/render` still exists: it is the
engine every front end uses, and it renders documents you have as JSON (`renderDocument`). Its
`Font`, `init`, `countPages`, `version` and `RenderError` are the ones `@inkoxide/react` exports,
so code that imports `Font` from either sees the same registry.

### `timings.reactMs` is `timings.templateMs`

`generate`, and the tree of `renderTemplate`, report the time the template took to render as
`templateMs`, whatever the framework. `reactMs` still reads it, deprecated, but a spread or
`JSON.stringify` of the timings leaves it out: read `templateMs`.

### `@inkoxide/react` keeps its other names

`@inkoxide/react` still exports what it exported in 0.10 (`fonts`, `FontRegistry`,
`loadTailwind`, `validateTree`, `renderTemplate`, `renderToTree`, `HOST`, …), so code that built
document trees with it runs as before. Every front end shares them, from `@inkoxide/tree`.

### SVG markup

The SVG image an `<Svg>` becomes writes its attributes by name, so the markup is the same in every
framework. The drawing is the same; code that compared the markup as text sees another order.

### The other frameworks

To move a template to Vue, Svelte or Angular, see the README of
[`@inkoxide/vue`](packages/vue/README.md), [`@inkoxide/svelte`](packages/svelte/README.md) or
[`@inkoxide/angular`](packages/angular/README.md): each shows how its templates write the
components, the per-page content and the browser helpers.
