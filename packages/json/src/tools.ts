/**
 * Tools for a model that writes PDFs, as plain objects: a name, a description, the JSON Schema of
 * the input and a function to run. Every provider's SDK takes those, so nothing here imports one.
 */
import { RenderError, type RenderToBufferOptions } from '@inkoxide/render';

import { documentIssues } from './check-document.ts';
import { renderToResult } from './node-render.ts';
import { documentReference } from './reference.ts';
import type { JsonDocument } from './types.ts';

/** What `save` is told of the PDF it keeps. */
export interface PdfInfo {
  /** The name the model gave it, without an extension: `invoice-42`. */
  name: string;
  pages: number;
}

export interface PdfToolsOptions {
  /**
   * Keeps the PDF (a file, a bucket, a message) and resolves to what the model is told of where it
   * is: a path or a URL.
   */
  save: (pdf: Uint8Array<ArrayBuffer>, info: PdfInfo) => string | Promise<string>;
  /** The options of every render. Files and URLs in `src` are refused unless they allow them. */
  render?: RenderToBufferOptions;
}

/** A tool of a model: hand `name`, `description` and `inputSchema` to its SDK, and run `execute`. */
export interface PdfTool<Output = unknown> {
  name: string;
  description: string;
  inputSchema: Record<string, unknown>;
  /** Runs the tool. A problem the model can fix is in what it resolves to, not thrown. */
  execute(input: unknown): Promise<Output>;
}

/** What `render_pdf` tells the model. */
export type RenderPdfOutput =
  | { ok: true; file: string; pages: number; warnings: string[] }
  | { ok: false; issues: { path: string; message: string }[] };

/** What `pdfTools` gives. */
export interface PdfTools {
  guide: PdfTool<string>;
  renderPdf: PdfTool<RenderPdfOutput>;
}

const failed = (path: string, message: string): RenderPdfOutput => ({
  ok: false,
  issues: [{ path, message }],
});

/** A file name of the letters, digits, dots, dashes and underscores of `name`; `document` for none. */
export function safeName(name: unknown): string {
  const text = typeof name === 'string' ? name : '';
  const safe = text
    .replace(/\.pdf$/i, '')
    .normalize('NFKD')
    .replace(/\p{M}/gu, '')
    .replace(/[^\w.-]+/g, '-')
    .replace(/^[-.]+|[-.]+$/g, '')
    .slice(0, 80);
  return safe || 'document';
}

/** The problems of a document as the model gets them; undefined for a failure that is not its fault. */
export function issuesFor(e: unknown): RenderPdfOutput | undefined {
  const issues = documentIssues(e, RenderError);
  return issues && { ok: false, issues: issues.map(({ path, message }) => ({ path, message })) };
}

/**
 * Two tools: `pdf_guide` tells a model how to write a document, and `render_pdf` makes the PDF of
 * one, or says everything that is wrong with it. The document is data: no code of the model runs.
 */
export function pdfTools({ save, render }: PdfToolsOptions): PdfTools {
  return {
    guide: {
      name: 'pdf_guide',
      description:
        'How to write a document for render_pdf: its elements, their props and an example. Read it once before the first render_pdf.',
      inputSchema: { type: 'object', properties: {}, additionalProperties: false },
      execute: async () => documentReference(),
    },
    renderPdf: {
      name: 'render_pdf',
      description:
        'Makes a PDF from a JSON document of elements such as Document, Page, View, Text and Table, styled with Tailwind classes (see pdf_guide). Gives where the PDF is and its page count, or every problem of the document with its path: fix them all and call it again.',
      inputSchema: {
        type: 'object',
        properties: {
          name: { type: 'string', description: 'A short file name, without an extension.' },
          document: {
            type: 'object',
            description: 'The document: { "type": "Document", "children": [{ "type": "Page", … }] }.',
          },
        },
        required: ['name', 'document'],
        additionalProperties: false,
      },
      async execute(input) {
        const { name, document } = (input ?? {}) as { name?: unknown; document?: unknown };
        if (document === undefined) return failed('document', 'The document is missing.');
        let doc = document;
        if (typeof document === 'string') {
          try {
            doc = JSON.parse(document);
          } catch (e) {
            return failed('document', `The document is not valid JSON: ${(e as Error).message}`);
          }
        }
        try {
          const { pdf, pages, warnings } = await renderToResult(doc as JsonDocument, render);
          const file = await save(pdf, { name: safeName(name), pages });
          return { ok: true, file, pages, warnings };
        } catch (e) {
          const issues = issuesFor(e);
          if (!issues) throw e;
          return issues;
        }
      },
    },
  };
}
