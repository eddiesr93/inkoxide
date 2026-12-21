/** Needs src/inkoxide-preview.wasm (scripts/build-preview.sh): without it the tests skip, except in CI. */
import { existsSync, readFileSync } from 'node:fs';

import { type JsonDocument, renderToBuffer } from '@inkoxide/json';
import { PNG } from 'pngjs';
import { describe, expect, it } from 'vitest';

import { declared, undocumented } from '../../tree/test/entries.ts';
import { initPreview, pageSizes, previewPdf } from '../src/index.ts';

const WASM = new URL('../src/inkoxide-preview.wasm', import.meta.url);
const built = existsSync(WASM);
if (!built && process.env.CI) {
  throw new Error('inkoxide-preview.wasm is missing: run scripts/build-preview.sh');
}

const page = (className: string, ...children: JsonDocument[]) =>
  ({ type: 'Page', size: [100, 50], className, children }) as never;
const colours = (options = {}) =>
  renderToBuffer(
    { type: 'Document', children: [page('bg-[#ff0000]'), page('bg-[#00ff00]'), page('bg-[#0000ff]')] },
    options,
  );
const corner = (png: Uint8Array) => [...PNG.sync.read(Buffer.from(png)).data.subarray(0, 4)];

describe.runIf(built)('previewPdf', () => {
  it('draws every page, at 2 pixels a point', async () => {
    const { pageCount, images } = await previewPdf(await colours());
    expect(pageCount).toBe(3);
    expect(images.map(({ page, width, height }) => [page, width, height])).toEqual([
      [1, 200, 100],
      [2, 200, 100],
      [3, 200, 100],
    ]);
    expect(images.map((i) => corner(i.png))).toEqual([
      [255, 0, 0, 255],
      [0, 255, 0, 255],
      [0, 0, 255, 255],
    ]);
  });

  it('draws the pages asked for, at a scale', async () => {
    const { pageCount, images } = await previewPdf(await colours(), { pages: [3, 1], scale: 0.5 });
    expect(pageCount).toBe(3);
    expect(images.map((i) => [i.page, i.width, i.height, corner(i.png)])).toEqual([
      [3, 50, 25, [0, 0, 255, 255]],
      [1, 50, 25, [255, 0, 0, 255]],
    ]);
  });

  it('gives the sizes of the pages in points', async () => {
    expect(await pageSizes(await colours())).toEqual(Array(3).fill({ width: 100, height: 50 }));
    await expect(pageSizes(new Uint8Array(4))).rejects.toThrow('pageSizes: not a PDF');
  });

  it('is white where the page paints nothing', async () => {
    const pdf = await renderToBuffer({ type: 'Document', children: page('') });
    expect(corner((await previewPdf(pdf)).images[0]?.png ?? new Uint8Array())).toEqual([255, 255, 255, 255]);
  });

  it('opens an encrypted PDF with its password', async () => {
    const pdf = await colours({ encryption: { userPassword: 'open', ownerPassword: 'own' } });
    expect((await previewPdf(pdf, { password: 'open', pages: [2] })).pageCount).toBe(3);
    await expect(previewPdf(pdf)).rejects.toThrow('needs a password');
    await expect(previewPdf(pdf, { password: 'x' })).rejects.toThrow('does not open');
  });

  it.each([
    [{ pages: [4] }, 'there is no page 4: the PDF has 3'],
    [{ pages: [] }, 'pages is empty'],
    [{ pages: [0] }, 'whole numbers from 1'],
    [{ scale: 0 }, 'above 0'],
    [{ scale: Number.NaN }, 'above 0'],
    [{ scale: 1000 }, 'a side is at most'],
  ])('refuses %j', async (options, message) => {
    await expect(previewPdf(await colours(), options)).rejects.toThrow(message);
  });

  it('refuses what is not a PDF, and goes on after', async () => {
    await expect(previewPdf(new Uint8Array())).rejects.toThrow('not a PDF');
    await expect(previewPdf(new TextEncoder().encode('%PDF-1.7 hello'))).rejects.toThrow('not a PDF');
    expect((await previewPdf(await colours())).images).toHaveLength(3);
  });

  it('takes the module compiled, and tries again after one that does not load', async () => {
    await expect(initPreview({ wasm: new Uint8Array([1, 2]) })).rejects.toThrow();
    await initPreview({ wasm: await WebAssembly.compile(readFileSync(WASM)) });
    expect((await previewPdf(await colours())).pageCount).toBe(3);
  });
});

it('has every export in its README', () => {
  const names = declared(new URL('../src/', import.meta.url), 'index.ts');
  expect(undocumented(names, [new URL('../README.md', import.meta.url)])).toEqual([]);
});
