import { compile, type PreviewModule, type WasmSource } from './module.ts';

export interface PreviewOptions {
  /** The pages to draw, from 1, in this order; every page without it. */
  pages?: readonly number[];
  /** Pixels per point: 1 is 72 dpi (an A4 page is 595 × 842), 2 (the default) is 144 dpi. */
  scale?: number;
  /** The password of an encrypted PDF. */
  password?: string;
}

/** A page as an image. */
export interface PageImage {
  /** The number of the page, from 1. */
  page: number;
  /** In pixels. */
  width: number;
  height: number;
  /** The bytes of the PNG file. */
  png: Uint8Array<ArrayBuffer>;
}

export interface Preview {
  /** How many pages the PDF has. */
  pageCount: number;
  images: PageImage[];
}

let compiled: Promise<WebAssembly.Module> | undefined;

/**
 * Loads the module ahead of the first preview. `wasm` is for a place where the module is not next
 * to the package's code: an edge runtime, which compiles it, or a bundle that moves the code.
 */
export async function initPreview(options: { wasm?: WasmSource } = {}): Promise<void> {
  const { wasm } = options;
  if (wasm !== undefined || !compiled) {
    const loading = compile(wasm ?? new URL('./inkoxide-preview.wasm', import.meta.url));
    compiled = loading;
    loading.catch(() => {
      if (compiled === loading) compiled = undefined;
    });
  }
  await compiled;
}

/** Draws pages of a PDF as PNG images. Rejects for what is not a PDF, or a page it has not. */
export async function previewPdf(pdf: Uint8Array, options: PreviewOptions = {}): Promise<Preview> {
  const { pages, scale = 2, password = '' } = options;
  if (pages?.some((n) => !Number.isInteger(n) || n < 1 || n > 0xffffffff))
    throw new RangeError('previewPdf: pages are whole numbers from 1');
  if (pages?.length === 0) throw new RangeError('previewPdf: pages is empty');
  const numbers = new Uint8Array((pages ?? []).length * 4);
  const view = new DataView(numbers.buffer);
  for (const [i, n] of (pages ?? []).entries()) view.setUint32(i * 4, n, true);
  return read(
    await run('previewPdf', (module, give) =>
      module.ink_pages(...give(pdf), ...give(encoder.encode(password)), ...give(numbers), scale),
    ),
  );
}

/** The size of a page, in points: 595.28 × 841.89 for A4. */
export interface PageSize {
  width: number;
  height: number;
}

/** The size of each page of a PDF, without drawing them. */
export async function pageSizes(
  pdf: Uint8Array,
  options: Pick<PreviewOptions, 'password'> = {},
): Promise<PageSize[]> {
  const { password = '' } = options;
  const result = await run('pageSizes', (module, give) =>
    module.ink_sizes(...give(pdf), ...give(encoder.encode(password))),
  );
  const view = new DataView(result.buffer, result.byteOffset, result.byteLength);
  return Array.from({ length: result.length / 8 }, (_, i) => ({
    width: view.getFloat32(i * 8, true),
    height: view.getFloat32(i * 8 + 4, true),
  }));
}

const encoder = new TextEncoder();

type Give = (bytes: Uint8Array) => [at: number, length: number];

/** The result of a call of a new instance of the module, whose memory goes away with it. */
async function run(name: string, call: (module: PreviewModule, give: Give) => number): Promise<Uint8Array> {
  await initPreview();
  const instance = await WebAssembly.instantiate((await compiled) as WebAssembly.Module, {});
  const module = instance.exports as unknown as PreviewModule;
  let status: number;
  try {
    status = call(module, (bytes) => {
      const at = module.ink_alloc(bytes.length);
      new Uint8Array(module.memory.buffer, at, bytes.length).set(bytes);
      return [at, bytes.length];
    });
  } catch (e) {
    throw new Error(`${name}: the PDF could not be drawn`, { cause: e });
  }
  const result = new Uint8Array(module.memory.buffer, module.ink_result_ptr(), module.ink_result_len());
  if (status !== 0) throw new Error(`${name}: ${new TextDecoder().decode(result)}`);
  return result;
}

/** The pages in the module's result (see `crates/preview`). */
function read(result: Uint8Array): Preview {
  const view = new DataView(result.buffer, result.byteOffset, result.byteLength);
  const images: PageImage[] = [];
  for (let at = 4; at < result.length;) {
    const [page, width, height, length] = [0, 4, 8, 12].map((i) => view.getUint32(at + i, true)) as [
      number,
      number,
      number,
      number,
    ];
    images.push({
      page,
      width,
      height,
      png: result.slice(at + 16, at + 16 + length) as Uint8Array<ArrayBuffer>,
    });
    at += 16 + length;
  }
  return { pageCount: view.getUint32(0, true), images };
}
