/**
 * An edge runtime: no `Worker`, a WebAssembly module the application compiled (bundled), and the
 * bundled files read by an `assets` function, since they cannot be fetched.
 */
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

import type { Document } from '@inkoxide/schema';
import { describe, expect, it } from 'vitest';

import { init, renderDocument } from '../src/browser.ts';

const here = dirname(fileURLToPath(import.meta.url));
const wasmDir = dirname(createRequire(import.meta.url).resolve('@inkoxide/wasm'));
const files: Record<string, string> = {
  fonts: join(here, '..', 'assets', 'fonts'),
  hyphenation: join(here, '..', 'assets', 'hyphenation'),
};

const doc: Document = {
  version: 2,
  meta: { title: 'Edge', lang: 'de', creationDate: '2026-12-16T00:00:00Z' },
  fonts: [{ id: 'Inter-Regular', family: 'Inter' }],
  pages: [
    {
      size: { width: 120, height: 300 },
      children: [
        {
          type: 'text',
          size: 10,
          font: 'Inter-Regular',
          style: { hyphenate: true },
          runs: [{ text: 'Donaudampfschifffahrtsgesellschaft und Rechtsschutzversicherungen.' }],
        },
      ],
    },
  ],
};

describe('an edge runtime', () => {
  it('renders with a compiled module and an assets function, on the calling thread', async () => {
    expect(typeof Worker).toBe('undefined');
    const read: string[] = [];
    const module = await WebAssembly.compile(await readFile(join(wasmDir, 'inkoxide.wasm')));
    await init({
      wasm: module,
      assets: async (path) => {
        read.push(path);
        const [folder, ...rest] = path.split('/');
        const file = rest.join('/');
        const dir =
          folder === 'hyphenation' && file.endsWith('.bin')
            ? join(wasmDir, 'hyphenation')
            : files[folder ?? ''];
        return dir ? readFile(join(dir, file)).catch(() => undefined) : undefined;
      },
    });
    const { pdf } = await renderDocument(doc);
    expect(Buffer.from(pdf.subarray(0, 5)).toString()).toBe('%PDF-');
    expect(read).toContain('fonts/Inter-Regular.ttf');
    expect(read.some((p) => /^hyphenation\/.+\.bin$/.test(p))).toBe(true);
  });
});
