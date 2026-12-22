---
name: inkoxide
description: PDF documents with Inkoxide, from React, Vue, Svelte or Angular components, or from JSON, with Tailwind classes. Use when writing or changing a PDF template (invoice, report, letter, ticket, form), when code imports @inkoxide/*, or when a project needs to generate PDFs and has no library for it yet.
---

# Inkoxide

A native engine lays the document out; there is no browser and no HTML. Templates are components
(`Document`, `Page`, `View`, `Text`, `Table`) styled with Tailwind classes or `style`.

## Pick the package

| The project has | Install | Its reference |
|---|---|---|
| React | `@inkoxide/react` | `node_modules/@inkoxide/react/GUIDE.md` |
| Vue | `@inkoxide/vue` | `node_modules/@inkoxide/vue/README.md`, `GUIDE.md` |
| Svelte | `@inkoxide/svelte` | `node_modules/@inkoxide/svelte/README.md`, `GUIDE.md` |
| Angular | `@inkoxide/angular` | `node_modules/@inkoxide/angular/README.md`, `GUIDE.md` |
| No framework, or documents written by a model | `@inkoxide/json` | `node_modules/@inkoxide/json/README.md` |

Install `@inkoxide/tailwind` with it for `className`. Rendering in a browser or on an edge runtime
also needs `@inkoxide/wasm`. Requires Node.js 24.

The React guide is the reference for every framework: components, props, styles, options and
errors are the same in all of them. It is long: `grep '^#'` it, then read the section you need.
Every section answers for the installed version; memory of other PDF libraries does not.

## Write the template

```tsx
/** @jsxRuntime automatic */
import { Document, Footer, Page, PageNumber, renderToFile, Table, Row, Cell, Text, TotalPages, View } from '@inkoxide/react';

function Invoice({ number, lines }: { number: string; lines: { name: string; total: string }[] }) {
  return (
    <Document title={`Invoice ${number}`} lang="en">
      <Page size="A4" className="p-16 text-sm text-gray-800">
        <Footer className="text-xs text-gray-500">
          <Text>Page <PageNumber /> of <TotalPages /></Text>
        </Footer>
        <View className="mb-8 flex-row justify-between">
          <Text role="h1" className="text-2xl font-bold">Invoice {number}</Text>
        </View>
        <Table columns={['1fr', 90]} headerRows={1}>
          <Row className="bg-gray-100 font-bold">
            <Cell className="p-2">Item</Cell>
            <Cell className="p-2 text-right">Total</Cell>
          </Row>
          {lines.map((l) => (
            <Row key={l.name}>
              <Cell className="border-b border-gray-200 p-2">{l.name}</Cell>
              <Cell className="border-b border-gray-200 p-2 text-right">{l.total}</Cell>
            </Row>
          ))}
        </Table>
      </Page>
    </Document>
  );
}

renderToFile(<Invoice number="42" lines={[{ name: 'Consulting', total: '$1,500.00' }]} />, 'invoice.pdf');
```

What differs from the web:

- **Units are for print:** `1rem` is 12pt and `1px` is 0.75pt, so `p-4` is 12pt and `text-sm` is
  10.5pt. A number in `style` is points. A4 is 595 × 842.
- **A `View` is a flex column.** Rows say `flex-row`. `gap-*`, `flex` and `grid` go on a `View`,
  since a `Page` takes only padding (its margin), a background and text classes.
- **Text goes in a `Text`**, which holds strings, `PageNumber`, `Link`, `Image` and other `Text`.
- **Space between siblings is `gap-*`**, and lines between them are borders.
- **One `Page` is one flow.** Content continues on as many sheets as it needs; add a `Page` for a
  different size or margin, not for each sheet. `break="avoid"` keeps a block together.
- **`Header` and `Footer` sit in the page margin**, so give the page enough padding for them.
- **The first render is the document:** load data before and pass it as props. State, effects and
  suspense do nothing or fail.
- **Fonts:** Inter (`font-sans`), Inter Display and Roboto Mono are bundled. Register any other
  family with `Font.register` before the render.
- **Images** by path or URL need permission in the render's options, `localImages` and
  `remoteImages`; bytes and `data:` URLs do not.
- **Pages of an existing PDF** go in with `<PdfPages src={pdf} />` beside the `Page`s, or one in the
  flow with `<Image src={pdf} page={2} />`.

## Render

| Where | Call |
|---|---|
| A file | `renderToFile(doc, 'out.pdf')` |
| An HTTP response | `renderToBuffer(doc)`, with `Content-Type: application/pdf` |
| With the page count and warnings | `renderToResult(doc)` |
| Digitally signed | `renderToBuffer(doc, { signature: {} })`, then `signPdf(pdf, { certificate, privateKey })` of `@inkoxide/sign` |
| A page of an app | `usePdf`, `PdfViewer`, `PdfDownloadLink` from the package's `/browser` entry |

## Check it

1. Run the render. An error names the component and what to use in its place: fix that and run
   again until it passes with no warning in the output of `renderToResult`.
2. Look at every page as an image: `previewPdf(pdf)` of `@inkoxide/preview` gives PNGs. (For the
   person, `npx @inkoxide/dev <file>` shows the pages live, with the file's `previewProps`.) Done
   when no text is cut or overlapping, tables repeat their header row on each page, and no page
   holds only a stray line.
3. Render it once with much more data than usual, so it flows over several pages, and look again.
