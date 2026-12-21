import { createRequire } from 'node:module';
import { pathToFileURL } from 'node:url';

import type { RenderToBufferOptions } from '@inkoxide/json';
import { type PdfTool, pdfTools } from '@inkoxide/json/tools';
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
  'Makes PDF files on this computer from JSON documents: invoices, reports, letters, forms, tickets. Read pdf_guide once, then call render_pdf. When it answers with issues, fix all of them and call it again.';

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
      ...about(renderPdf, 'Make a PDF'),
      annotations: { readOnlyHint: false, destructiveHint: false, openWorldHint: false },
    },
    async (input): Promise<CallToolResult> => {
      const result = await renderPdf.execute(input);
      const text = { type: 'text', text: JSON.stringify(result) } as const;
      if (!result.ok) return { content: [text], isError: true };
      const { file } = result;
      return {
        content: [
          text,
          {
            type: 'resource_link',
            uri: pathToFileURL(file).href,
            name: file.replace(/^.*[\\/]/, ''),
            mimeType: 'application/pdf',
          },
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
