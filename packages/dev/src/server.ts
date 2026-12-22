import { readFileSync } from 'node:fs';
import { createServer as createHttpServer, type IncomingMessage, type ServerResponse } from 'node:http';
import type { AddressInfo } from 'node:net';
import { sep } from 'node:path';
import { stripVTControlCharacters } from 'node:util';

import { pageSizes, previewPdf } from '@inkoxide/preview';

import { nameOf, templateFiles } from './files.ts';
import { type Framework, frameworkOf } from './frameworks.ts';
import { openProject, type Project } from './project.ts';

export interface DevOptions {
  /** The template files, and the folders of some, relative to `root`. */
  templates: readonly string[];
  /** The folder of the project (the working directory). */
  root?: string;
  /** The port to listen on (4300; 0 for any that is free). */
  port?: number;
  /** The framework of templates that do not tell it by themselves. */
  framework?: Framework;
  /** A Vite config to compile the templates with, in place of the plugins this package picks. */
  config?: string;
}

/** A running preview. */
export interface DevServer {
  /** Where the preview is: `http://localhost:4300`. */
  url: string;
  close(): Promise<void>;
}

/** What a render gave, for the page. */
type Answer =
  | {
      ok: true;
      render: number;
      ms: number;
      bytes: number;
      pages: { width: number; height: number }[];
      warnings: string[];
      fonts: string[];
    }
  | { ok: false; error: Problem };

interface Problem {
  message: string;
  code?: string;
  /** The components the problem is in, innermost first. */
  components: string[];
  path?: string;
  /** Lines of source around it, from the compiler. */
  frame?: string;
  /** Where it was thrown, in the project's files. */
  stack: string[];
  issues: { path: string; message: string }[];
}

/** PDFs of the last renders that pages can still ask for. */
const KEPT = 8;

/** Serves a page that shows the templates as PDFs, and shows them again when a file changes. */
export async function startDev(options: DevOptions): Promise<DevServer> {
  const { root = process.cwd(), port = 4300 } = options;
  const files = new Map(templateFiles(options.templates, root).map((file) => [nameOf(file, root), file]));
  const framework = (file: string) =>
    file.endsWith('.json') ? 'json' : (options.framework ?? frameworkOf(file, root));
  const used = new Set([...files.values()].map(framework));
  const project = await openProject({
    root,
    frameworks: [...used],
    ...(options.config !== undefined && { config: options.config }),
  });

  const pdfs = new Map<number, Uint8Array>();
  let renders = 0;
  const pages = new Set<ServerResponse>();
  let waiting: NodeJS.Timeout | undefined;
  project.watch(() => {
    clearTimeout(waiting);
    waiting = setTimeout(() => {
      for (const page of pages) page.write('data: changed\n\n');
    }, 30);
  });

  const http = createHttpServer((req, res) => {
    handle(req, res).catch((e: unknown) => {
      if (!res.headersSent) res.writeHead(500, { 'content-type': 'text/plain' });
      res.end(String(e));
    });
  });

  async function handle(req: IncomingMessage, res: ServerResponse): Promise<void> {
    const url = new URL(req.url ?? '/', 'http://localhost');
    const send = (status: number, type: string, body: string | Uint8Array, headers = {}) =>
      res.writeHead(status, { 'content-type': type, 'cache-control': 'no-store', ...headers }).end(body);
    if (!isLocal(req.headers.host))
      return void send(403, 'text/plain', 'This preview answers localhost only.');
    if (req.method !== 'GET') return void send(405, 'text/plain', 'GET only.');

    const file = files.get(url.searchParams.get('template') ?? '');
    const pdf = pdfs.get(Number(url.searchParams.get('render')));
    switch (url.pathname) {
      case '/':
        return void send(200, 'text/html; charset=utf-8', page([...files.keys()]));
      case '/events':
        res.writeHead(200, { 'content-type': 'text/event-stream', 'cache-control': 'no-store' });
        res.write('\n');
        pages.add(res);
        return void res.on('close', () => pages.delete(res));
      case '/render': {
        if (!file) break;
        const answer = await renderFile(project, file, framework(file), root, (bytes) => {
          renders += 1;
          pdfs.set(renders, bytes);
          for (const old of pdfs.keys()) if (old <= renders - KEPT) pdfs.delete(old);
          return renders;
        });
        return void send(200, 'application/json', JSON.stringify(answer));
      }
      case '/page.png': {
        const number = Number(url.searchParams.get('page'));
        const scale = Math.min(Math.max(Number(url.searchParams.get('scale')) || 2, 0.1), 6);
        if (!pdf) break;
        const { images } = await previewPdf(pdf, { pages: [number], scale });
        return void send(200, 'image/png', images[0]?.png ?? '', { 'cache-control': 'max-age=3600' });
      }
      case '/document.pdf':
        if (!pdf) break;
        return void send(200, 'application/pdf', pdf);
    }
    send(404, 'text/plain', 'Not found.');
  }

  try {
    await new Promise<void>((resolve, reject) => {
      http.once('error', reject);
      http.listen(port, '127.0.0.1', resolve);
    });
  } catch (e) {
    await project.close();
    throw (e as NodeJS.ErrnoException).code === 'EADDRINUSE'
      ? new Error(`Port ${port} is in use: give another with --port.`)
      : e;
  }
  return {
    url: `http://localhost:${(http.address() as AddressInfo).port}`,
    async close() {
      clearTimeout(waiting);
      for (const page of pages) page.end();
      http.close();
      http.closeAllConnections();
      await project.close();
    },
  };
}

/** Whether a request is for this computer, not for a name a web page pointed at it. */
export const isLocal = (host: string | undefined): boolean =>
  /^(localhost|127\.0\.0\.1|\[::1\])(:\d+)?$/.test(host ?? '');

const PAGE = new URL('./page.html', import.meta.url);

const page = (templates: string[]): string =>
  readFileSync(PAGE, 'utf8').replace('__TEMPLATES__', () =>
    JSON.stringify(templates).replaceAll('<', '\\u003c'),
  );

async function renderFile(
  project: Project,
  file: string,
  framework: Framework,
  root: string,
  keep: (pdf: Uint8Array) => number,
): Promise<Answer> {
  const start = performance.now();
  try {
    const { pdf, warnings, fonts } = await project.render(file, framework);
    const ms = performance.now() - start;
    const pages = await pageSizes(pdf);
    return { ok: true, render: keep(pdf), ms, bytes: pdf.length, pages, warnings, fonts };
  } catch (e) {
    return { ok: false, error: problemOf(e, root) };
  }
}

/** What an error says of a template: `RenderError` and Vite's errors say more than their message. */
export function problemOf(e: unknown, root: string): Problem {
  const error = (typeof e === 'object' && e !== null ? e : { message: String(e) }) as Partial<
    Problem & { componentStack: string; frame: string }
  >;
  const [message = '', ...more] = stripVTControlCharacters(error.message ?? String(e)).split('\n');
  const frame = stripVTControlCharacters(error.frame ?? '') || more.join('\n');
  return {
    message,
    ...(error.code !== undefined && { code: String(error.code) }),
    components: [...(error.componentStack ?? '').matchAll(/^\s*in (\S+)/gm)].map((m) => m[1] ?? ''),
    ...(error.path !== undefined && { path: error.path }),
    ...(frame.trim() && { frame: frame.replace(/^\n+|\s+$/g, '') }),
    stack: stackIn(e, root),
    issues: (error.issues ?? []).map(({ path, message }) => ({ path, message })),
  };
}

/** The lines of the stack in files of `root`, of the innermost cause that has some. */
function stackIn(e: unknown, root: string): string[] {
  if (!(e instanceof Error)) return [];
  const inner = stackIn(e.cause, root);
  if (inner.length > 0) return inner;
  return (e.stack ?? '')
    .split('\n')
    .filter((line) => /^\s*at /.test(line) && line.includes(root) && !line.includes('node_modules'))
    .map((line) => line.trim().replace(root + sep, ''));
}
