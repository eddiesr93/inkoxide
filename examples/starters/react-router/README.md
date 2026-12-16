# Inkoxide on React Router

[![Open in StackBlitz](https://developer.stackblitz.com/img/open_in_stackblitz.svg)](https://stackblitz.com/github/eddiesr93/inkoxide/tree/main/examples/starters/react-router)

An invoice rendered to PDF by a resource route of React Router's framework mode (the successor of
Remix), styled with Tailwind classes.

```sh
npx degit eddiesr93/inkoxide/examples/starters/react-router my-app
cd my-app
npm install
npm run dev
```

Then open <http://localhost:5173/invoice>.

- `pdf/invoice.tsx` is the template: a QR code, a table, a total and a signature field.
- `app/routes/invoice.tsx` is a resource route: its `loader` renders the template with
  `renderToBuffer` and returns the PDF. A link to it needs `reloadDocument`, since it is not a page.

The server runs on Node.js, where the engine is a native binary. Where it cannot load, as on
StackBlitz, the same render runs on `@inkoxide/wasm`.
