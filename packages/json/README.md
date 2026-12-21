# @inkoxide/json

PDFs from JSON documents with the Inkoxide engine. A document is data: elements with a `type`,
props and `children`, styled with Tailwind classes. It needs no framework and runs no code, so it
can come from a database, another language, or an AI model.

Part of [Inkoxide](https://github.com/eddiesr93/inkoxide). Requires Node.js 24 or later; ES
modules only.

```sh
npm install @inkoxide/json @inkoxide/tailwind
```

`@inkoxide/tailwind` is only needed for `className`; `style` works without it.

## Quick start

```ts
import { type JsonDocument, renderToFile } from '@inkoxide/json';

const receipt: JsonDocument = {
  type: 'Document',
  title: 'Receipt',
  children: {
    type: 'Page',
    size: 'A6',
    className: 'p-8 text-xs text-gray-900',
    children: [
      { type: 'Text', className: 'text-lg font-bold', children: 'Receipt' },
      {
        type: 'View',
        className: 'flex-row justify-between border-b border-gray-200 py-1.5',
        children: [
          { type: 'Text', children: 'Espresso' },
          { type: 'Text', children: '$3.20' },
        ],
      },
    ],
  },
};

await renderToFile(receipt, 'receipt.pdf');
```

The components, props, styles, errors and options are those of the
[guide](https://github.com/eddiesr93/inkoxide/blob/main/packages/react/GUIDE.md), with these
differences:

- `children` is a string, a number, an element, or an array of them. `null` renders nothing, and
  a prop that is `null` counts as left out.
- There are no functions: page numbers are the elements `PageNumber` and `TotalPages`, and
  `Canvas` and `render` do not exist.
- What a `Barcode` encodes with is `symbology`, since `type` names the element.
- An image's `src` is a data URL, the id of an image in the `images` option, or a path or URL that
  `localImages` or `remoteImages` allows.

The types are `JsonDocument`, `JsonElement`, `JsonChild`, `JsonProps` (the props of one component)
and `JsonComponent` (the names).

## Every problem at once

A document that is wrong throws a `RenderError` whose `issues` has all its problems, up to 50, each
with the path in the document. `checkDocument` gives them without throwing:

```ts
import { checkDocument } from '@inkoxide/json';

const check = await checkDocument(JSON.parse(text));
if (!check.ok) for (const { path, message } of check.issues) console.log(path, message);
```

```text
children[0].children[0].type Unknown element "Div"; use "View".
children[0].children[1].className Unsupported class "drop-shadow-md" …
children[0].children[2].style.fontsize Text style: … did you mean "fontSize"?
```

A `DocumentCheck` that is `ok` has the page count, warnings and fonts of the render.

## AI models

A model can write the document. `documentReference()` is the format in Markdown, with an example,
for its prompt. `documentSchema()` is the JSON Schema of a document, for editors and validators.
It is recursive, so the strict modes of model providers do not take it.

`pdfTools` from `@inkoxide/json/tools` makes two tools of those: `pdf_guide` gives the model the
reference, and `render_pdf` makes the PDF or tells the model everything to fix. They are plain
objects (`name`, `description`, `inputSchema`, `execute`), so they fit any provider's SDK:

```ts
import { writeFile } from 'node:fs/promises';
import { pdfTools } from '@inkoxide/json/tools';

const { guide, renderPdf } = pdfTools({
  async save(pdf, { name }) {
    await writeFile(`out/${name}.pdf`, pdf);
    return `out/${name}.pdf`;
  },
});
```

With the Anthropic SDK's tool runner:

```ts
import Anthropic from '@anthropic-ai/sdk';
import { betaTool } from '@anthropic-ai/sdk/helpers/beta/json-schema';

const tools = [guide, renderPdf].map((tool) =>
  betaTool({
    name: tool.name,
    description: tool.description,
    inputSchema: tool.inputSchema as { type: 'object' },
    run: async (input) => JSON.stringify(await tool.execute(input)),
  }),
);

await new Anthropic().beta.messages.toolRunner({
  model: 'claude-opus-5-6',
  max_tokens: 32000,
  messages: [{ role: 'user', content: 'Make an invoice for 3 hours of consulting at $150.' }],
  tools,
});
```

With the AI SDK:

```ts
import { jsonSchema, tool } from 'ai';

const tools = {
  pdf_guide: tool({ ...guide, inputSchema: jsonSchema(guide.inputSchema) }),
  render_pdf: tool({ ...renderPdf, inputSchema: jsonSchema(renderPdf.inputSchema) }),
};
```

The model's document is untrusted input. It runs no code, and the files and URLs it names are
refused unless `render` allows them (`localImages`, `remoteImages`). Set `render.timeoutMs` and the
other limits as for any untrusted document.

### Your layout, the model's data

For documents that must always look the same, keep the layout and let the model fill the data. A
template is a zod schema and a function; the schema is what a provider's structured output takes:

```ts
import { generate, type TemplateLike } from '@inkoxide/json';
import { z } from 'zod';

const schema = z.object({ customer: z.string(), total: z.string() });

const receipt: TemplateLike<typeof schema> = {
  meta: { id: 'receipt' },
  schema,
  Template: ({ customer, total }) => ({
    type: 'Document',
    children: { type: 'Page', children: { type: 'Text', children: `${customer}: ${total}` } },
  }),
};

const { pdf } = await generate(receipt, dataFromTheModel);
```

## In the browser

In a browser bundle `@inkoxide/json` is its browser entry, `@inkoxide/json/browser`: it renders
with [`@inkoxide/wasm`](https://www.npmjs.com/package/@inkoxide/wasm), which must be installed.

## API

| | |
|---|---|
| `renderToBuffer`, `renderToStream`, `renderToResult` | The PDF: its bytes, a stream, or a `RenderResult` with pages, warnings, fonts and `Timings` |
| `renderToFile` | Node: writes the PDF |
| `renderToBlob`, `clearCaches` | Browser: the PDF as a `Blob`; forgets fetched files |
| `checkDocument` | A `DocumentCheck`: the problems of a document, or what it renders to |
| `documentReference`, `documentSchema` | The format, for a model and as JSON Schema |
| `generate`, `TemplateLike`, `GenerateOptions` | Renders a template with checked data |
| `renderToTree`, `renderTemplate` | The engine's document tree. `renderTemplate` is synchronous, takes `TreeOptions` and has `locate`, which gives the `Located` element of an engine path |
| `init`, `version`, `engineStatus`, `countPages` | The engine: `EngineVersion`, `EngineStatus` |
| `Font` | Registers fonts: `FontRegistration`, `FontSource`, `FontSrc`, `FontWeight` |
| `RenderError`, `TemplateError` | What renders throw (its `code` is a `RenderErrorCode`, its `issues` are `DataIssue`s), and what `renderTemplate` throws (its `kind` is a `TemplateErrorKind`) |
| `RenderToBufferOptions`, `LocalImageOptions`, `RemoteImageOptions` | The options of a render |
| `BrowserOptions`, `BrowserRenderOptions` | Those of the browser |

The other names it exports are those every front end has: see the
[guide](https://github.com/eddiesr93/inkoxide/blob/main/packages/react/GUIDE.md#api).

## Licence

MIT
