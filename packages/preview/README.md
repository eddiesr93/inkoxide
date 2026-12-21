# @inkoxide/preview

PDF pages as PNG images, in Node and in browsers. One WebAssembly module: no native dependency, no
browser to start, nothing to install on the system.

It draws any PDF, those of [Inkoxide](https://github.com/eddiesr93/inkoxide) included, with
[hayro](https://github.com/LaurenzV/hayro).

```sh
npm install @inkoxide/preview
```

```ts
import { readFile, writeFile } from 'node:fs/promises';
import { previewPdf } from '@inkoxide/preview';

const { pageCount, images } = await previewPdf(await readFile('invoice.pdf'), { pages: [1] });
for (const { page, png } of images) await writeFile(`invoice-${page}.png`, png);
```

## API

`previewPdf(pdf, options?)` takes the bytes of the PDF and resolves to a `Preview`: `pageCount`, and
the `images`, each a `PageImage` with its `page` number, `width` and `height` in pixels, and `png`.

| `PreviewOptions` | |
|---|---|
| `pages` | The pages to draw, from 1. Every page without it |
| `scale` | Pixels per point: 2 by default (144 dpi); 1 makes an A4 page 595 × 842 pixels |
| `password` | The password of an encrypted PDF |

It rejects for what is not a PDF, a page the PDF has not, a wrong password, and images over 10,000
pixels on a side or 250 million pixels in all.

`pageSizes(pdf, { password }?)` gives the `PageSize` of each page, its `width` and `height` in points,
without drawing it.

`initPreview()` loads the module ahead of the first call. `initPreview({ wasm })` takes it from
somewhere else, for a runtime or a bundle that has no `inkoxide-preview.wasm` next to the package's
code. `wasm` is a `WasmSource`: a compiled module, its bytes, a response or a URL. The file is
`@inkoxide/preview/inkoxide-preview.wasm`, 4.8 MB.

Drawing holds the thread for about 20 ms a page: in a browser, call it in a worker.

## Licence

MIT. The module holds fonts and character maps with their own licences: see [NOTICE.md](NOTICE.md).
