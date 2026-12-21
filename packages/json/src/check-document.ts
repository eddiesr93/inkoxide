import type { DataIssue, RenderError, RenderResult } from '@inkoxide/render';

import type { JsonDocument } from './types.ts';

/** What `checkDocument` found: the problems that fail a render, or what the render gives. */
export type DocumentCheck =
  | { ok: false; issues: DataIssue[] }
  | { ok: true; pages: number; warnings: string[]; fonts: string[] };

type Render<Options> = (doc: JsonDocument, opts?: Options) => Promise<RenderResult>;

/** `checkDocument` over an entry's `renderToResult` and its `RenderError`. */
export function checker<Options>(
  render: Render<Options>,
  Failure: typeof RenderError,
): (doc: unknown, opts?: Options) => Promise<DocumentCheck> {
  return async (doc, opts) => {
    try {
      const { pages, warnings, fonts } = await render(doc as JsonDocument, opts);
      return { ok: true, pages, warnings, fonts };
    } catch (e) {
      const issues = documentIssues(e, Failure);
      if (!issues) throw e;
      return { ok: false, issues };
    }
  };
}

/** The problems of a document that failed to render with `e`; undefined when it is not its fault. */
export function documentIssues(e: unknown, Failure: typeof RenderError): DataIssue[] | undefined {
  if (!(e instanceof Failure) || e.status >= 500) return undefined;
  if (e.issues && e.issues.length > 0) return e.issues;
  const { path = '', message, code, component } = e;
  return [{ path, message, code, ...(component !== undefined && { component }) }];
}
