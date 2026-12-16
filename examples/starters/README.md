# Starters

Small apps that render an invoice to PDF with Inkoxide, one per framework or platform. Each runs
on its own: open it in StackBlitz, or copy it with `npx degit`.

| Starter | Front end | Where the PDF is made | |
|---|---|---|---|
| [Next.js](nextjs) | React | a route handler of the App Router | [![Open in StackBlitz](https://developer.stackblitz.com/img/open_in_stackblitz_small.svg)](https://stackblitz.com/github/eddiesr93/inkoxide/tree/main/examples/starters/nextjs) |
| [React Router](react-router) | React | a resource route (framework mode, the successor of Remix) | [![Open in StackBlitz](https://developer.stackblitz.com/img/open_in_stackblitz_small.svg)](https://stackblitz.com/github/eddiesr93/inkoxide/tree/main/examples/starters/react-router) |
| [Astro](astro) | React | an API endpoint on the Node adapter | [![Open in StackBlitz](https://developer.stackblitz.com/img/open_in_stackblitz_small.svg)](https://stackblitz.com/github/eddiesr93/inkoxide/tree/main/examples/starters/astro) |
| [Nuxt](nuxt) | Vue | a server route | [![Open in StackBlitz](https://developer.stackblitz.com/img/open_in_stackblitz_small.svg)](https://stackblitz.com/github/eddiesr93/inkoxide/tree/main/examples/starters/nuxt) |
| [SvelteKit](sveltekit) | Svelte | an endpoint on the Node adapter | [![Open in StackBlitz](https://developer.stackblitz.com/img/open_in_stackblitz_small.svg)](https://stackblitz.com/github/eddiesr93/inkoxide/tree/main/examples/starters/sveltekit) |
| [Cloudflare Workers](cloudflare-workers) | React | a Worker, with the engine as WebAssembly | [![Open in StackBlitz](https://developer.stackblitz.com/img/open_in_stackblitz_small.svg)](https://stackblitz.com/github/eddiesr93/inkoxide/tree/main/examples/starters/cloudflare-workers) |
| [AWS Lambda](aws-lambda) | React | a function behind a function URL | [![Open in StackBlitz](https://developer.stackblitz.com/img/open_in_stackblitz_small.svg)](https://stackblitz.com/github/eddiesr93/inkoxide/tree/main/examples/starters/aws-lambda) |

Each invoice has a QR code, a table, a total and a signature field that the reader signs in a
PDF viewer.

On Node.js the engine is a native binary. StackBlitz runs Node.js in the browser, where no native
binary loads, so there the starters render with `@inkoxide/wasm`, which each one installs: the same
PDF, slower.

`node scripts/test-starters.mjs` installs every starter with this checkout's packages in place of
the published ones, builds and typechecks it, serves it and checks the PDF it returns, a second time
with `INKOXIDE_ENGINE=wasm`, as on StackBlitz. CI runs it on changes to the starters and before a
release.
