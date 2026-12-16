# Inkoxide on AWS Lambda

[![Open in StackBlitz](https://developer.stackblitz.com/img/open_in_stackblitz.svg)](https://stackblitz.com/github/eddiesr93/inkoxide/tree/main/examples/starters/aws-lambda)

An invoice rendered to PDF by a Lambda function behind a function URL, styled with Tailwind
classes.

```sh
npx degit eddiesr93/inkoxide/examples/starters/aws-lambda my-app
cd my-app
npm install
npm start
```

`npm start` builds the handler and calls it as Lambda would, writing `invoice.pdf`.

- `src/invoice.tsx` is the template: a QR code, a table, a total and a signature field.
- `src/handler.tsx` renders it with `renderToBuffer` and returns it base64-encoded, as API Gateway
  and function URLs expect a binary body.
- The build bundles the handler alone (`--packages=external`): the engine, its fonts and
  Tailwind's theme stay in `node_modules`, which the function ships.

## Deploying

`template.yaml` is an [AWS SAM](https://docs.aws.amazon.com/serverless-application-model/)
template for an arm64 function with a public function URL. The function needs the engine for
Linux on arm64, so install the dependencies for it before deploying:

```sh
npm run build
npm ci --omit=dev --os=linux --cpu=arm64
sam deploy --guided
```

Deploy with `sam deploy`, not `sam build`, which would leave out `dist/`. Where the native binary
does not match the function's platform, the render runs on `@inkoxide/wasm`, the same PDF,
slower. Give the function 1 GB of memory or more: Lambda's CPU grows with it.
