/** Needs packages/preview/src/inkoxide-preview.wasm (scripts/build-preview.sh): without it the tests skip, except in CI. */
import {
  cpSync,
  existsSync,
  mkdtempSync,
  readFileSync,
  realpathSync,
  rmSync,
  symlinkSync,
  writeFileSync,
} from 'node:fs';
import { get } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

import { afterAll, beforeAll, describe, expect, it } from 'vitest';

import { declared, undocumented } from '../../tree/test/entries.ts';
import { templateFiles } from '../src/files.ts';
import { frameworkOf } from '../src/frameworks.ts';
import { type DevServer, startDev } from '../src/index.ts';
import { isLocal, problemOf } from '../src/server.ts';

const built = existsSync(new URL('../../preview/src/inkoxide-preview.wasm', import.meta.url));
if (!built && process.env.CI) {
  throw new Error('inkoxide-preview.wasm is missing: run scripts/build-preview.sh');
}

/** For `expect.poll`, whose second is shorter than one render on a busy CI runner. */
const SLOW = { timeout: 20_000 };

const root = realpathSync(mkdtempSync(join(tmpdir(), 'inkoxide-dev-')));
cpSync(fileURLToPath(new URL('./project', import.meta.url)), root, { recursive: true });
symlinkSync(fileURLToPath(new URL('../node_modules', import.meta.url)), join(root, 'node_modules'));
afterAll(() => rmSync(root, { recursive: true, force: true }));

describe.runIf(built)('startDev', () => {
  let server: DevServer;
  beforeAll(async () => {
    server = await startDev({ templates: ['templates'], root, port: 0 });
  });
  afterAll(() => server?.close());

  const render = async (name: string) =>
    (await fetch(`${server.url}/render?template=${encodeURIComponent(`templates/${name}`)}`)).json();

  it.each([
    ['invoice.tsx', [298, 420]],
    ['letter.vue', [420, 595]],
    ['ticket.svelte', [210, 298]],
    ['note.json', [147, 210]],
    ['typed.ts', [595, 842]],
  ])('renders %s', async (name, size) => {
    const answer = await render(name);
    expect(answer.error).toBeUndefined();
    expect(
      answer.pages.map((p: { width: number; height: number }) => [p.width, p.height].map(Math.round)),
    ).toEqual([size]);
  });

  it('serves the PDF of a render and its pages as images', async () => {
    const { render: id } = await render('note.json');
    const pdf = await fetch(`${server.url}/document.pdf?render=${id}`);
    expect(pdf.headers.get('content-type')).toBe('application/pdf');
    expect((await pdf.text()).slice(0, 5)).toBe('%PDF-');
    const image = await fetch(`${server.url}/page.png?render=${id}&page=1&scale=1`);
    expect(
      Buffer.from(await image.arrayBuffer())
        .subarray(1, 4)
        .toString(),
    ).toBe('PNG');
    expect((await fetch(`${server.url}/page.png?render=999&page=1`)).status).toBe(404);
    expect((await fetch(`${server.url}/render?template=../package.json`)).status).toBe(404);
  });

  it('puts the names of the templates in its page', async () => {
    const page = await (await fetch(server.url)).text();
    expect(page).toContain('["templates/invoice.tsx","templates/letter.vue"');
    expect(page).not.toContain('__TEMPLATES__');
  });

  it('says a file changed, and renders what it holds then', async () => {
    const events = await fetch(`${server.url}/events`);
    const reader = events.body?.pipeThrough(new TextDecoderStream()).getReader();
    const file = join(root, 'total.ts');
    const before = readFileSync(file, 'utf8');
    expect((await render('invoice.tsx')).ok).toBe(true);

    writeFileSync(file, "export const total = (): string => {\n  throw new Error('no total');\n};\n");
    let heard = '';
    while (!heard.includes('changed')) heard += (await reader?.read())?.value ?? 'changed: closed';
    expect(heard).toContain('data: changed');
    const { ok, error } = await render('invoice.tsx');
    expect(ok).toBe(false);
    expect(error).toMatchObject({ code: 'TEMPLATE_ERROR', components: ['Invoice'] });
    expect(error.message).toContain('no total');
    expect(error.stack[0]).toMatch(/total\.ts:2:\d+\)?$/);

    writeFileSync(file, before);
    await expect.poll(async () => (await render('invoice.tsx')).ok, SLOW).toBe(true);
    await reader?.cancel();
  });

  it('shows the lines around a syntax error', async () => {
    const file = join(root, 'templates/invoice.tsx');
    const before = readFileSync(file, 'utf8');
    writeFileSync(file, before.replace('<Text ', '<Text < '));
    try {
      await expect
        .poll(async () => (await render('invoice.tsx')).error?.frame, SLOW)
        .toContain('invoice.tsx:9:');
    } finally {
      writeFileSync(file, before);
    }
  });

  it('refuses a request for another host, as a page that points its name here makes', async () => {
    const status = await new Promise((resolve) => {
      get(server.url, { headers: { host: 'evil.example' } }, (res) => resolve(res.resume().statusCode));
    });
    expect(status).toBe(403);
    expect(['localhost', 'localhost:4300', '127.0.0.1:1', '[::1]:80'].map(isLocal)).not.toContain(false);
    expect(['localhost.evil.example', 'evil.example:4300', undefined].map(isLocal)).not.toContain(true);
  });

  it('says when its port is in use', async () => {
    const port = Number(new URL(server.url).port);
    await expect(startDev({ templates: ['templates/note.json'], root, port })).rejects.toThrow('--port');
  });
});

describe('templateFiles', () => {
  it('takes files as given, and those of a folder that can be templates', () => {
    const folder = join(root, 'mixed');
    cpSync(join(root, 'templates'), folder, { recursive: true });
    for (const name of ['a.test.tsx', 'b.d.ts', 'c.stories.tsx', 'package.json', 'style.css'])
      writeFileSync(join(folder, name), '');
    const names = ['invoice.tsx', 'letter.vue', 'note.json', 'ticket.svelte', 'typed.ts'];
    expect(templateFiles(['mixed', 'mixed/note.json'], root)).toEqual(names.map((n) => join(folder, n)));
    expect(() => templateFiles(['nowhere'], root)).toThrow('nowhere does not exist');
    expect(() => templateFiles(['mixed/style.css'], root)).toThrow('is not a template');
  });
});

describe('frameworkOf', () => {
  it('goes by the extension, then by the import', () => {
    const file = (name: string) => frameworkOf(join(root, 'templates', name), root);
    expect(['letter.vue', 'ticket.svelte', 'note.json', 'invoice.tsx', 'typed.ts'].map(file)).toEqual([
      'vue',
      'svelte',
      'json',
      'react',
      'json',
    ]);
  });

  it('asks when several are installed and nothing tells', () => {
    const file = join(root, 'plain.ts');
    writeFileSync(file, 'export default 1;');
    expect(() => frameworkOf(file, root)).toThrow('--framework');
  });
});

it('reports what is not an Error', () => {
  expect(problemOf('no', root)).toEqual({ message: 'no', components: [], stack: [], issues: [] });
});

it('has every export in its README', () => {
  const names = declared(new URL('../src/', import.meta.url), 'index.ts');
  expect(undocumented(names, [new URL('../README.md', import.meta.url)])).toEqual([]);
});
