# Inkoxide on Astro

[![Open in StackBlitz](https://developer.stackblitz.com/img/open_in_stackblitz.svg)](https://stackblitz.com/github/eddiesr93/inkoxide/tree/main/examples/starters/astro)

An invoice rendered to PDF by an API endpoint of an Astro site on the Node adapter, styled with
Tailwind classes.

```sh
npx degit eddiesr93/inkoxide/examples/starters/astro my-app
cd my-app
npm install
npm run dev
```

Then open <http://localhost:4321/invoice>.

- `src/pdf/invoice.tsx` is the template, in React: a QR code, a table, a total and a signature
  field. Astro compiles it with the JSX settings of `tsconfig.json`; no UI framework integration is
  needed, since it is never rendered as HTML.
- `src/pages/invoice.ts` is an endpoint: its `GET` renders the template with `renderToBuffer` and
  returns the PDF.

The server runs on Node.js, where the engine is a native binary. Where it cannot load, as on
StackBlitz, the same render runs on `@inkoxide/wasm`.
