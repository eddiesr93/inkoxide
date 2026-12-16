# Inkoxide on Next.js

[![Open in StackBlitz](https://developer.stackblitz.com/img/open_in_stackblitz.svg)](https://stackblitz.com/github/eddiesr93/inkoxide/tree/main/examples/starters/nextjs)

An invoice rendered to PDF by a route handler of the App Router, styled with Tailwind classes.

```sh
npx degit eddiesr93/inkoxide/examples/starters/nextjs my-app
cd my-app
npm install
npm run dev
```

Then open <http://localhost:3000/invoice>.

- `pdf/invoice.tsx` is the template: a QR code, a table, a total and a signature field.
- `app/invoice/route.tsx` renders it with `renderToBuffer` and returns the PDF.
- `next.config.ts` keeps the engine and the Tailwind compiler out of the server bundle
  (`serverExternalPackages`), and `withInkoxideTailwind` gives browser bundles the classes, for
  templates rendered in the browser.

Route handlers run on Node.js, where the engine is a native binary. Where it cannot load, as on
StackBlitz, the same render runs on `@inkoxide/wasm`.
