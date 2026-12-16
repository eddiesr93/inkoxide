# Inkoxide on SvelteKit

[![Open in StackBlitz](https://developer.stackblitz.com/img/open_in_stackblitz.svg)](https://stackblitz.com/github/eddiesr93/inkoxide/tree/main/examples/starters/sveltekit)

An invoice rendered to PDF by a SvelteKit endpoint on the Node adapter, written as a Svelte
component and styled with Tailwind classes.

```sh
npx degit eddiesr93/inkoxide/examples/starters/sveltekit my-app
cd my-app
npm install
npm run dev
```

Then open <http://localhost:5173/invoice>.

- `src/lib/pdf/Invoice.svelte` is the template: a QR code, a table, a total and a signature
  field. SvelteKit compiles it for the server, as `@inkoxide/svelte` renders it.
- `src/routes/invoice/+server.ts` renders it with `renderToBuffer` and returns the PDF. A link to
  it needs `data-sveltekit-reload`, since it is not a page.

The server runs on Node.js, where the engine is a native binary. Where it cannot load, as on
StackBlitz, the same render runs on `@inkoxide/wasm`.
