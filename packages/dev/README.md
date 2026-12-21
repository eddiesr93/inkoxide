# @inkoxide/dev

Shows [Inkoxide](https://github.com/eddiesr93/inkoxide) PDF templates while you write them: save the
file, and the pages change. For templates in React, Vue, Svelte and JSON.

```sh
npx @inkoxide/dev pdf/invoice.tsx
```

Give it files, or a folder of templates:

```sh
npx @inkoxide/dev pdf --open
```

The preview shows each page as the PDF has it, how long the render took and its warnings. When a
template fails, it says in which component and on which line, above the last pages that worked.

## Templates

A file's default export is its template: a component that renders the `Document`, the document
itself, or a template of `generate`. A file with one export needs no default. A `.json` file is a
document of [`@inkoxide/json`](https://www.npmjs.com/package/@inkoxide/json).

`previewProps` are the data to show it with, and `previewOptions` the render options:

```tsx
import { Document, Page, Text } from '@inkoxide/react';

export default function Invoice({ number }: { number: string }) {
  return (
    <Document>
      <Page size="A4" className="p-12">
        <Text className="text-xl font-bold">Invoice {number}</Text>
      </Page>
    </Document>
  );
}

export const previewProps = { number: 'INV-042' };
```

The project needs what its templates need anyway: `@inkoxide/react` and `react`; or `@inkoxide/vue`
and `@vitejs/plugin-vue`; or `@inkoxide/svelte` and `@sveltejs/vite-plugin-svelte`. Import aliases
come from its `tsconfig.json`. Tailwind classes need `@inkoxide/tailwind`, as in any render.

## Options

| | |
|---|---|
| `--port <number>` | The port of the preview: 4300 |
| `--open` | Opens the preview in the browser |
| `--framework <name>` | `react`, `vue`, `svelte` or `json`, for templates that do not import a front end |
| `--config <file>` | A Vite config to compile the templates with, in place of the plugins it picks |

It answers this computer only.

## From code

```ts
import { startDev } from '@inkoxide/dev';

const server = await startDev({ templates: ['pdf'], port: 4300 });
console.log(server.url);
await server.close();
```

`DevOptions` are the options above, with `templates` and the `root` of the project; `startDev`
resolves to a `DevServer`: its `url` and `close()`. `Framework` is the type of `framework`.

## Not here

Angular templates need Angular's own compiler: preview them from your Angular build.
