import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';

import type { RenderToBufferOptions } from '@inkoxide/json';
import { type PdfTool, pdfTools } from '@inkoxide/json/tools';
import { previewPdf } from '@inkoxide/preview';
import { type CallToolResult, fromJsonSchema, McpServer } from '@modelcontextprotocol/server';

import { saveNew } from './files.ts';

const { version } = createRequire(import.meta.url)('../package.json') as { version: string };

export interface PdfServerOptions {
  /** The folder PDFs are written to; made when it does not exist. No file is overwritten. */
  folder: string;
  /** The options of every render: `localImages` and `remoteImages` allow images by path and URL. */
  render?: RenderToBufferOptions;
}

const INSTRUCTIONS =
  'Makes PDF files on this computer from JSON documents: invoices, reports, letters, forms, tickets. Read pdf_guide once, then call render_pdf. When it answers with issues, fix all of them and call it again. Look at the page images it gives, and correct what does not look right.';

/** Pages shown when a call names none, and at most. */
const SHOWN = 2;
const MAX_SHOWN = 8;

const VIEW = {
  type: 'array',
  items: { type: 'integer', minimum: 1 },
  maxItems: MAX_SHOWN,
  description: `The pages to give back as images, from 1: the first ${SHOWN} without it, none for [].`,
};

/** An MCP server with the tools `pdf_guide` and `render_pdf`, to serve over any transport. */
export function createServer({ folder, render }: PdfServerOptions): McpServer {
  const server = new McpServer(
    { name: 'inkoxide', title: 'Inkoxide PDF', version, websiteUrl: 'https://inkoxide.dev' },
    { instructions: INSTRUCTIONS },
  );
  const { guide, renderPdf } = pdfTools({
    save: (pdf, { name }) => saveNew(folder, name, pdf),
    ...(render && { render }),
  });

  server.registerTool(
    guide.name,
    { ...about(guide, 'PDF guide'), annotations: { readOnlyHint: true, openWorldHint: false } },
    async () => ({ content: [{ type: 'text', text: await guide.execute({}) }] }),
  );
  server.registerTool(
    renderPdf.name,
    {
      ...about(
        {
          ...renderPdf,
          description: `${renderPdf.description} Also gives images of pages, to look at the result.`,
          inputSchema: {
            ...renderPdf.inputSchema,
            properties: { ...(renderPdf.inputSchema.properties as object), view: VIEW },
          },
        },
        'Make a PDF',
      ),
      annotations: { readOnlyHint: false, destructiveHint: false, openWorldHint: false },
    },
    async (input): Promise<CallToolResult> => {
      const result = await renderPdf.execute(input);
      const text = { type: 'text', text: JSON.stringify(result) } as const;
      if (!result.ok) return { content: [text], isError: true };
      const { file, pages } = result;
      const { view } = input as { view?: number[] };
      return {
        content: [
          text,
          {
            type: 'resource_link',
            uri: pathToFileURL(file).href,
            name: file.replace(/^.*[\\/]/, ''),
            mimeType: 'application/pdf',
          },
          ...(await imagesOf(file, view ?? firstPages(pages), pages)),
        ],
      };
    },
  );
  return server;
}

const about = (tool: PdfTool, title: string) => ({
  title,
  description: tool.description,
  inputSchema: fromJsonSchema(tool.inputSchema),
});

const firstPages = (count: number) => Array.from({ length: Math.min(count, SHOWN) }, (_, i) => i + 1);

/** The pages `numbers` of the PDF in `file`, as images; those it does not have are left out. */
async function imagesOf(file: string, numbers: readonly number[], count: number) {
  const pages = numbers.filter((n) => n <= count);
  if (pages.length === 0) return [];
  const { images } = await previewPdf(await readFile(file), { pages, scale: 1.25 });
  return images.map(({ png }) => ({
    type: 'image' as const,
    data: Buffer.from(png).toString('base64'),
    mimeType: 'image/png',
  }));
}
