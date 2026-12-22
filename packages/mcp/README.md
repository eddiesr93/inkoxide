# @inkoxide/mcp

An [MCP](https://modelcontextprotocol.io) server that gives an AI assistant a PDF tool. Ask for an
invoice, a report, a letter or a form, and it writes the PDF on your computer, with the
[Inkoxide](https://github.com/eddiesr93/inkoxide) engine: no browser, no account, nothing sent
anywhere.

The assistant describes the document as data, with Tailwind classes. No code it writes runs. When a
document is wrong, the server answers with every problem at once, so it is fixed in one round. It also shows the assistant the pages it made.

Requires Node.js 24 or later.

## Install

Claude Code:

```sh
claude mcp add inkoxide -- npx -y @inkoxide/mcp
```

Claude Desktop, Cursor, Windsurf and others, in their MCP configuration:

```json
{
  "mcpServers": {
    "inkoxide": { "command": "npx", "args": ["-y", "@inkoxide/mcp"] }
  }
}
```

VS Code, in `.vscode/mcp.json`:

```json
{
  "servers": {
    "inkoxide": { "command": "npx", "args": ["-y", "@inkoxide/mcp"] }
  }
}
```

## Tools

| Tool | What it does |
|---|---|
| `pdf_guide` | Gives the assistant the format of documents: the elements, their props, an example |
| `render_pdf` | Writes the PDF of a document and gives its path, its page count and images of its pages, or everything to fix |

## Options

They go after the package name (`"args": ["-y", "@inkoxide/mcp", "--out", "/Users/ada/PDFs"]`):

| Option | |
|---|---|
| `--out <folder>` | Where PDFs are written; the folder `inkoxide` in your home folder without it. No file is overwritten |
| `--images <folder>` | Lets documents use the images in the folder, by path. May be repeated |
| `--remote-images <hosts>` | Lets documents use images from these hosts, separated by commas |

Without the last two, a document can only carry its images as data URLs: the server reads no file
and makes no request that a document names.

## In your own server

`createServer` gives the server of `@modelcontextprotocol/server`, to serve over any transport. Its
options are `PdfServerOptions`: the `folder` and the `render` options of
[`@inkoxide/json`](https://www.npmjs.com/package/@inkoxide/json).

```ts
import { createServer } from '@inkoxide/mcp';
import { createMcpHandler } from '@modelcontextprotocol/server';

export default createMcpHandler(() => createServer({ folder: '/srv/pdfs' }));
```

To keep the PDFs somewhere else (a bucket, a database), use `pdfTools` of `@inkoxide/json/tools`.

## Licence

MIT
