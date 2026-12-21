import { mkdtemp, readdir, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

import { Client, StreamableHTTPClientTransport } from '@modelcontextprotocol/client';
import { createMcpHandler } from '@modelcontextprotocol/server';
import { afterEach, beforeEach, describe, expect, it } from 'vitest';

import { createServer } from '../src/index.ts';
import { readOptions } from '../src/options.ts';

let folder: string;
let client: Client;
let handler: ReturnType<typeof createMcpHandler>;

beforeEach(async () => {
  folder = join(await mkdtemp(join(tmpdir(), 'inkoxide-mcp-')), 'out');
  handler = createMcpHandler(() => createServer({ folder }));
  client = new Client({ name: 'test', version: '1.0.0' }, { versionNegotiation: { mode: 'auto' } });
  await client.connect(
    new StreamableHTTPClientTransport(new URL('http://test.local/mcp'), {
      fetch: (url, init) => handler.fetch(new Request(url, init)),
    }),
  );
});

afterEach(async () => {
  await client.close();
  await handler.close();
  await rm(join(folder, '..'), { recursive: true });
});

const document = {
  type: 'Document',
  children: { type: 'Page', className: 'p-8', children: { type: 'Text', children: 'Hello' } },
};
const call = (args: Record<string, unknown>) => client.callTool({ name: 'render_pdf', arguments: args });

describe('the MCP server', () => {
  it('lists its two tools with what they take', async () => {
    const { tools } = await client.listTools();
    expect(tools.map((t) => t.name)).toEqual(['pdf_guide', 'render_pdf']);
    expect(tools[1]?.inputSchema).toMatchObject({ type: 'object', required: ['name', 'document'] });
  });

  it('gives the guide', async () => {
    const { content } = await client.callTool({ name: 'pdf_guide', arguments: {} });
    expect(content).toMatchObject([{ type: 'text', text: expect.stringContaining('## Elements') }]);
  });

  it('writes the PDF, never over another', async () => {
    const first = await call({ name: 'hello', document });
    const file = join(folder, 'hello.pdf');
    expect(first.isError).toBeFalsy();
    expect(first.content).toMatchObject([
      { type: 'text', text: JSON.stringify({ ok: true, file, pages: 1, warnings: [] }) },
      { type: 'resource_link', uri: pathToFileURL(file).href, name: 'hello.pdf' },
      { type: 'image', mimeType: 'image/png' },
    ]);
    await call({ name: 'hello', document });
    expect((await readdir(folder)).sort()).toEqual(['hello-2.pdf', 'hello.pdf']);
    expect((await readFile(file)).subarray(0, 5).toString()).toBe('%PDF-');
  });

  it('shows the pages asked for, of those there are', async () => {
    const page = document.children;
    const long = { type: 'Document', children: [page, page, page] };
    const shown = async (view?: number[]) => {
      const { content } = await call({ name: 'a', document: long, ...(view && { view }) });
      return (content as { type: string }[]).filter((c) => c.type === 'image').length;
    };
    expect(await shown()).toBe(2);
    expect(await shown([3])).toBe(1);
    expect(await shown([2, 9])).toBe(1);
    expect(await shown([])).toBe(0);
  });

  it('answers a wrong document with every problem', async () => {
    const wrong = {
      type: 'Document',
      children: { type: 'Page', children: [{ type: 'Div' }, { type: 'P' }] },
    };
    const { isError, content } = await call({ name: 'a', document: wrong });
    expect(isError).toBe(true);
    const [text] = content as { text: string }[];
    expect(JSON.parse(text?.text ?? '')).toMatchObject({ ok: false, issues: [{}, {}] });
  });

  it('keeps the file in its folder, whatever its name', async () => {
    await call({ name: '../../escape', document });
    expect(await readdir(folder)).toEqual(['escape.pdf']);
  });
});

describe('the command line', () => {
  it('writes to a folder in the home folder, and allows no image', () => {
    expect(readOptions([], '/home/ada')).toEqual({
      folder: '/home/ada/inkoxide',
      render: { localImages: { root: [] }, remoteImages: { allow: [] } },
    });
  });

  it('reads its options', () => {
    const args = ['--out', '/pdf', '--images', '/a', '--images', '/b', '--remote-images', 'x.com, y.com'];
    expect(readOptions(args)).toEqual({
      folder: '/pdf',
      render: { localImages: { root: ['/a', '/b'] }, remoteImages: { allow: ['x.com', 'y.com'] } },
    });
  });

  it('refuses an unknown option, and shows help', () => {
    expect(() => readOptions(['--ouput', 'x'])).toThrow('--ouput');
    expect(readOptions(['--help'])).toBeUndefined();
  });
});
