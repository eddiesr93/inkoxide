# Inkoxide on Nuxt

[![Open in StackBlitz](https://developer.stackblitz.com/img/open_in_stackblitz.svg)](https://stackblitz.com/github/eddiesr93/inkoxide/tree/main/examples/starters/nuxt)

An invoice rendered to PDF by a Nuxt server route, written with Vue's render functions and styled
with Tailwind classes.

```sh
npx degit eddiesr93/inkoxide/examples/starters/nuxt my-app
cd my-app
npm install
npm run dev
```

Then open <http://localhost:3000/invoice>.

- `server/pdf/invoice.ts` is the template: a QR code, a table, a total and a signature field. It
  is a render function, since Nitro builds the server routes without compiling `.vue` files.
- `server/routes/invoice.get.ts` renders it with `renderToBuffer` and returns the PDF.
- `nuxt.config.ts` keeps the engine's packages out of the server bundle and leaves them in the
  app's `node_modules` (`trace: false`): the engine reads its fonts and Tailwind's theme from
  there. Deploy the server with them, as a Docker image of the app does.

The server runs on Node.js, where the engine is a native binary. Where it cannot load, as on
StackBlitz, the same render runs on `@inkoxide/wasm`.
