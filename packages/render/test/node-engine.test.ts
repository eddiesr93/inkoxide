/**
 * The Node host picks its engine when it starts: the native binary, or `@inkoxide/wasm` where the
 * binary cannot load or with `INKOXIDE_ENGINE=wasm`. Both render the same PDF.
 */
import type { Document } from '@inkoxide/schema';
import { afterEach, describe, expect, it, vi } from 'vitest';

const doc: Document = {
  version: 2,
  meta: { title: 'Engines', creationDate: '2026-12-16T00:00:00Z' },
  fonts: [{ id: 'Inter-Regular', family: 'Inter' }],
  pages: [
    {
      size: { width: 298, height: 420 },
      children: [
        {
          type: 'text',
          runs: [
            {
              text: 'The same PDF from either engine, hyphenated and shaped.',
              font: 'Inter-Regular',
              size: 10,
            },
          ],
        },
        { type: 'field', name: 'agree', kind: 'checkbox', label: 'I agree', checked: true },
      ],
    },
  ],
};

async function renderWith(engine: string | undefined) {
  vi.resetModules();
  if (engine === undefined) delete process.env.INKOXIDE_ENGINE;
  else process.env.INKOXIDE_ENGINE = engine;
  const render = await import('../src/index.ts');
  const host = await import('../src/node-host.ts');
  const { pdf } = await render.renderDocument(doc);
  return { pdf, kind: host.engineKind, version: render.version() };
}

describe('the Node engine', () => {
  afterEach(() => {
    delete process.env.INKOXIDE_ENGINE;
    vi.doUnmock('inkoxide');
    vi.doUnmock('@inkoxide/wasm');
  });

  const noBinary = () =>
    vi.doMock('inkoxide', async (original) => ({
      ...(await original<typeof import('inkoxide')>()),
      version: () => {
        throw new Error('inkoxide: no native binary for linux-x64-gnu.');
      },
    }));

  it('is the native binary where it loads, and WebAssembly on request, with the same output', async () => {
    const native = await renderWith(undefined);
    expect(native.kind).toBe('native');
    const wasm = await renderWith('wasm');
    expect(wasm.kind).toBe('wasm');
    expect({ ...wasm.version, gitSha: '' }).toEqual({ ...native.version, gitSha: '' });
    expect(Buffer.from(wasm.pdf).equals(Buffer.from(native.pdf))).toBe(true);
  });

  it('is WebAssembly where the native binary cannot load', async () => {
    noBinary();
    const { kind, pdf } = await renderWith(undefined);
    expect(kind).toBe('wasm');
    expect(Buffer.from(pdf.subarray(0, 5)).toString()).toBe('%PDF-');
  });

  it('says what to install when neither engine loads', async () => {
    noBinary();
    vi.doMock('@inkoxide/wasm', () => {
      throw new Error('Cannot find package @inkoxide/wasm');
    });
    await expect(renderWith(undefined)).rejects.toThrow(
      'The engine could not start: inkoxide: no native binary for linux-x64-gnu. To render with WebAssembly where the native binary cannot load, install @inkoxide/wasm.',
    );
  });

  it('fails with the native error when INKOXIDE_ENGINE is native', async () => {
    noBinary();
    await expect(renderWith('native')).rejects.toThrow('no native binary for linux-x64-gnu');
  });
});

describe('both entries in one process', () => {
  it.each([
    ['../src/index.ts', '../src/browser.ts'],
    ['../src/browser.ts', '../src/index.ts'],
  ])('render with the engine of Node: %s, then %s', async (first, second) => {
    vi.resetModules();
    await import(first);
    await import(second);
    const { renderDocument } = await import('../src/browser.ts');
    const { engineKind } = await import('../src/node-host.ts');
    expect(engineKind).toBeUndefined();
    await renderDocument(doc);
    expect((await import('../src/node-host.ts')).engineKind).toBe('native');
  });

  it('keeps the engine that has rendered', async () => {
    vi.resetModules();
    const { renderDocument } = await import('../src/browser.ts');
    await renderDocument(doc);
    await import('../src/index.ts');
    await renderDocument(doc);
    expect((await import('../src/node-host.ts')).engineKind).toBeUndefined();
  });
});

describe('the bundled assets', () => {
  it('are found in the installed package when a bundler moved the code away from them', async () => {
    const { locateAssets } = await import('../src/node-host.ts');
    const { join, resolve } = await import('node:path');
    const { realpathSync } = await import('node:fs');
    const root = resolve(import.meta.dirname, '..', '..', '..');
    const moved = join(root, 'tmp', 'no-assets-here');
    const found = locateAssets(moved, join(root, 'packages', 'react'));
    expect(realpathSync(found)).toBe(join(root, 'packages', 'render', 'assets'));
    expect(locateAssets(moved, moved)).toBe(moved);
  });
});
