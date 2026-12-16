# Inkoxide on Cloudflare Workers

[![Open in StackBlitz](https://developer.stackblitz.com/img/open_in_stackblitz.svg)](https://stackblitz.com/github/eddiesr93/inkoxide/tree/main/examples/starters/cloudflare-workers)

An invoice rendered to PDF by a Cloudflare Worker, with the engine as WebAssembly.

```sh
npx degit eddiesr93/inkoxide/examples/starters/cloudflare-workers my-app
cd my-app
npm install
npm run dev
```

Then open <http://localhost:8787/invoice>. `npm run deploy` deploys it.

- `src/invoice.tsx` is the template: a QR code, a table, a total and a signature field.
- `src/index.tsx` is the Worker. It imports the engine's WebAssembly module, which Wrangler
  compiles (a Worker cannot compile WebAssembly from bytes), and gives it to `init` with an
  `assets` function that reads the bundled fonts and hyphenation patterns through the `ASSETS`
  binding.
- `copy-assets.mjs` copies those files into `public/inkoxide/` before `dev` and `deploy`, as the
  Worker's static assets.

A render runs on the request's thread and counts against the Worker's CPU limit. The Worker is
about 2.7 MB gzipped, most of it the engine, under the 3 MB limit of the free plan.
