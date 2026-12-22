# @inkoxide/angular guide

How to write Inkoxide templates in Angular. The [README](README.md) covers installing and the
quick start. The components, their props, styles, fonts, images, pagination, forms, options and
errors are the same in every front end, and the
[React guide](https://github.com/eddiesr93/inkoxide/blob/main/packages/react/GUIDE.md) is their
reference; this guide says how Angular writes them.

- [Templates](#templates)
- [Elements and props](#elements-and-props)
- [Styling](#styling)
- [Content per page](#content-per-page)
- [Errors](#errors)
- [On a server](#on-a-server)
- [In the browser](#in-the-browser)
- [Serving templates](#serving-templates)
- [API](#api)

## Templates

A template is a standalone component whose template is an `<ink-document>`, with
`CUSTOM_ELEMENTS_SCHEMA`, so that Angular passes the attributes and property bindings of the
elements on:

```ts
import { Component, CUSTOM_ELEMENTS_SCHEMA, input } from '@angular/core';

@Component({
  selector: 'app-receipt',
  schemas: [CUSTOM_ELEMENTS_SCHEMA],
  template: `
    <ink-document title="Receipt">
      <ink-page size="A6" class="p-8">
        <ink-text class="text-lg font-bold">Receipt for {{ customer() }}</ink-text>
      </ink-page>
    </ink-document>
  `,
})
export class Receipt {
  readonly customer = input.required<string>();
}
```

Inputs, `@if`, `@for`, `ng-content`, dependency injection and components of your own work; a
component's host element is replaced by its content. Templates are created in a root injector of
their own, as an application's components are in its root: what is `providedIn: 'root'` is there
(made once, and shared by every render), and so is `LOCALE_ID`, which the `date`, `currency` and
`number` pipes read. Change detection runs once. The white space of
a template is read as JSX reads it, so a document gives the same tree, and the same PDF, in every
front end.

## Elements and props

Each component of the React guide is an element: `ink-` and its name in kebab case (`<ink-view>`,
`<ink-text>`, `<ink-table>`, `<ink-path>`, `<ink-text-field>`, `<ink-page-number>`). Its props:

| | React | Angular |
|---|---|---|
| A string | `size="A4"` | `size="A4"` |
| Another value | `headerRows={1}` | `[headerRows]="1"` (an attribute is a string: bind numbers) |
| `true` | `hyphenate` | `hyphenate` |
| A function (`paint`, `hyphenationCallback`) | `paint={fn}` | `[paint]="fn"` |

The elements are not type-checked in templates: `CUSTOM_ELEMENTS_SCHEMA` lets any property
through, and the props' errors come when the document is built.

## Styling

`class`, `[class]` and `[class.x]` take Tailwind classes (with
[`@inkoxide/tailwind`](https://www.npmjs.com/package/@inkoxide/tailwind) installed).
`[style]="{ padding: 20 }"` takes the style object of the React guide's flat properties; Angular
refuses nested objects there, so `@media` blocks and lists of styles go in `[inkStyle]`, which
applies after `[style]`. Classes apply first.

## Content per page

The `render` prop of `ink-text` and `ink-view` is an `ng-template` in Angular, given the page as
its context:

```html
<ink-footer>
  <ink-text [render]="footer" />
  <ng-template #footer let-page>Page {{ page.pageNumber }} of {{ page.totalPages }}</ng-template>
</ink-footer>
```

`let-n="pageNumber"` reads one field. In a component inside the template, `injectPage()` (or
`inject(INK_PAGE)`) gives the page. `<ink-page-number>` and `<ink-total-pages>` are simpler where
they do.

## Errors

A problem in a template is a `TemplateError` (a `RenderError` with the code `TEMPLATE_ERROR` from
the render functions), whose `componentStack` names the elements and components from the
element at fault outwards, as React's does:

```text
<View> cannot be inside <Text>. A Text contains only strings, numbers, <Text>, <Link>, …
    in View
    in Address
    in Page
    in Document
    in Invoice
```

What a template throws names the components of the error's trace (each template is a function
named after its component), where the code keeps its names, then the elements around the
innermost. Listeners (`(click)`) are errors: nothing happens in a PDF.

## On a server

`renderToBuffer`, `renderToFile` and `renderToStream` take a component with the values of its
inputs (`{ component: Invoice, inputs: { invoice } }`), or a component alone. The component is
compiled like any other: by the Angular build of your server (Angular SSR, Analog), or just in time
in a plain Node script, with `import '@angular/compiler';` first. Signal inputs need the AOT
compiler; a script compiled just in time uses `@Input()`. Run the script and the component as ES
modules (`"type": "module"` in `package.json`, which a project made by `ng new` lacks, then
`npx tsx --tsconfig tsconfig.app.json render.ts`): compiled as CommonJS, the component loads a
second copy of Angular, and the render fails with `NG0203`.

## In the browser

`@inkoxide/angular/browser` renders in a Web Worker, with
[`@inkoxide/wasm`](https://www.npmjs.com/package/@inkoxide/wasm) installed:

- `injectPdf(document, options?)` renders the document (a value, a signal, or a function that reads
  signals) at once and whenever it changes, and gives `blob`, `url`, `safeUrl` (trusted for
  `<iframe [src]>`), `loading` and `error` as signals, and `update()`. Call it in an injection
  context; destroying the injector stops the render and revokes the URL.
- Three directives, for the elements they drive:
  - `<iframe [inkPdfViewer]="document">` shows the PDF in the browser's viewer
    (`[inkPdfViewerShowToolbar]="false"` hides its toolbar; `[inkPdfViewerFallback]="loading"`,
    an `<ng-template #loading>`, shows in place of the frame until the first PDF is ready);
  - `<a [inkPdfDownloadLink]="document" inkPdfDownloadLinkFileName="invoice.pdf">` downloads it once it has
    rendered (`aria-disabled` until then); `#link="inkPdfDownloadLink"` gives `link.pdf`, the state;
  - `<ng-container *inkBlobProvider="document; let pdf">` shows its content with the state; on an
    `<ng-template [inkBlobProvider]="document">`, `#provider="inkBlobProvider"` gives
    `provider.pdf`.
- `renderToBlob`, `renderToResult` and `renderToStream` (a web stream).

```ts
import { Component, input } from '@angular/core';
import { InkPdfDownloadLink, InkPdfViewer } from '@inkoxide/angular/browser';

import { Receipt } from './receipt';

@Component({
  selector: 'app-preview',
  imports: [InkPdfViewer, InkPdfDownloadLink],
  template: `
    <iframe [inkPdfViewer]="document()" title="Receipt"></iframe>
    <a [inkPdfDownloadLink]="document()" inkPdfDownloadLinkFileName="receipt.pdf">Download</a>
  `,
})
export class Preview {
  readonly customer = input.required<string>();
  readonly document = () => ({ component: Receipt, inputs: { customer: this.customer() } });
}
```

They render again only when the document is another one: another component, or other input
values (arrays and plain objects are compared by their contents, so a document a template builds
on every change detection, `{ component: Invoice, inputs: { invoice: { ...invoice } } }`, is the
same one). The directives are declared as a library compiled for linking is, so the application's
Angular build links them. Where the engine and the fonts come from, a CDN and Content Security
Policy are in the React guide's
[In the browser](https://github.com/eddiesr93/inkoxide/blob/main/packages/react/GUIDE.md#in-the-browser);
an application compiled ahead of time needs no `'unsafe-eval'`.

### In an Angular CLI application

The Angular CLI bundles the workers of the application's own code, not those of its packages, and
copies no file a package refers to by URL. So the application makes the engine's worker and
serves the engine's files as assets:

```jsonc
// angular.json, the build target of the application
"options": {
  "webWorkerTsConfig": "tsconfig.worker.json",
  "assets": [
    { "glob": "**/*", "input": "public" },
    { "glob": "*.wasm", "input": "node_modules/@inkoxide/wasm", "output": "inkoxide" },
    { "glob": "*.bin", "input": "node_modules/@inkoxide/wasm/hyphenation", "output": "inkoxide/hyphenation" },
    { "glob": "**/*", "input": "node_modules/@inkoxide/render/assets", "output": "inkoxide" }
  ]
}
```

```jsonc
// tsconfig.worker.json
{
  "extends": "./tsconfig.json",
  "compilerOptions": { "outDir": "./out-tsc/worker", "lib": ["es2022", "webworker"], "types": [] },
  "include": ["src/**/*.worker.ts"]
}
```

```ts
// src/pdf.worker.ts: the engine's worker, as a worker of the application
import '@inkoxide/angular/worker';
```

```ts
// src/main.ts, before the first render
import { init } from '@inkoxide/angular/browser';

void init({
  worker: () => new Worker(new URL('./pdf.worker', import.meta.url), { type: 'module' }),
  wasm: new URL('inkoxide/inkoxide.wasm', document.baseURI),
  assets: new URL('inkoxide/', document.baseURI),
});
```

`worker` is a function that makes the worker; it is called again when a stopped render ends its
worker. `@inkoxide/render` is a dependency of `@inkoxide/angular`: with pnpm, its `assets` are at
`node_modules/@inkoxide/angular/node_modules/@inkoxide/render/assets`. Without any of this the
first render fails with `INTERNAL`: the engine's worker did not start. Analog and other builds on
Vite need none of it.

### Tailwind in an Angular CLI build

In a browser, `@inkoxide/tailwind` loads Tailwind's compiler (about 90 KB with brotli) unless the
build replaces it with a table of the classes the sources use: its esbuild plugin,
`inkoxideTailwindEsbuild`, does that ([`@inkoxide/tailwind`](https://www.npmjs.com/package/@inkoxide/tailwind)).
The Angular CLI's `application` builder takes no esbuild plugins of its own;
[`@angular-builders/custom-esbuild`](https://www.npmjs.com/package/@angular-builders/custom-esbuild)
(of your Angular major version) adds them:

```jsonc
// angular.json, the build target of the application
"builder": "@angular-builders/custom-esbuild:application",
"options": {
  "plugins": ["./esbuild/inkoxide-tailwind.ts"]
  // … the application builder's own options, as before
}
```

```ts
// esbuild/inkoxide-tailwind.ts
import { inkoxideTailwindEsbuild } from '@inkoxide/tailwind/plugin';

// The templates' classes, in the components' inline templates and .html files.
export default inkoxideTailwindEsbuild({ sources: ['src'] });
```

The plugin acts on the browser bundles and leaves the server's (`ng build` with SSR) alone, which
keeps the compiler. The conformance tests build an application this way. Without it, the templates get the same classes, with the compiler loaded in
the browser.

## Serving templates

`@inkoxide/angular/templates` is the React guide's
[Serving templates](https://github.com/eddiesr93/inkoxide/blob/main/packages/react/GUIDE.md#serving-templates)
for Angular: a template is `{ meta: { id }, schema, Template, images? }`, whose `Template` is a
component with the input `data`.

## API

| Name | What it does |
|---|---|
| `renderToBuffer(input, options?)`, `renderToResult(input, options?)`, `renderToFile(input, path, options?)`, `renderToStream(input, options?)` | A component (with its inputs) to a PDF (Node); `renderToResult` gives it with its page count, warnings and `Timings` (a `RenderResult`). |
| `renderTemplate(input, options?)`, `renderToTree(input)` | A template to its document tree, without the engine; the tree's `dispose()` releases what the template rendered. |
| `injectPage()`, `INK_PAGE` | The page, in a `render` template: `injectPage()` throws outside one, `inject(INK_PAGE)` gives the token's value. |
| `Renderable` | What renders to a document: a component, or `{ component, inputs }`. |
| `Font`, `init`, `countPages`, `version`, `engineStatus`, `RenderError`, `TemplateError` | As in the React guide. |
| `@inkoxide/angular/browser` | The above without what needs Node, with `injectPdf` (its result is an `UsePdfResult`), `InkPdfViewer`, `InkPdfDownloadLink`, `InkBlobProvider` (its template's context is a `BlobProviderContext`), `renderToBlob`, `generate`. |
| `@inkoxide/angular/templates` | `generate`, `renderTree`, `parseData`, `renderSettled`, `renderDocument`. |
| `@inkoxide/angular/vite` | `inkoxide()`, the Vite plugin a page that renders in the browser needs, for a build on Vite such as Analog (an `InkoxidePlugin`; [React guide](https://github.com/eddiesr93/inkoxide/blob/main/packages/react/GUIDE.md#in-the-browser)). |
| `@inkoxide/angular/worker` | The script of the engine's worker, for a worker file of the application to import ([Angular CLI](#in-an-angular-cli-application)). |

The options of each are the React guide's
[API](https://github.com/eddiesr93/inkoxide/blob/main/packages/react/GUIDE.md#api).
