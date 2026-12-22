/** What the module exports (`crates/preview`). */
export interface PreviewModule {
  memory: WebAssembly.Memory;
  ink_alloc(len: number): number;
  ink_pages(
    pdf: number,
    pdfLen: number,
    password: number,
    passwordLen: number,
    pages: number,
    pagesLen: number,
    scale: number,
  ): number;
  ink_sizes(pdf: number, pdfLen: number, password: number, passwordLen: number): number;
  ink_result_ptr(): number;
  ink_result_len(): number;
}

/** Where the module comes from: its bytes, a compiled module, a response or a URL of it. */
export type WasmSource = WebAssembly.Module | BufferSource | Response | URL | string;

/** The bytes of a `file:` URL, in Node, where `fetch` does not read files; else the source. */
async function readFile(source: WasmSource): Promise<WasmSource> {
  if (!(source instanceof URL) || source.protocol !== 'file:') return source;
  const { process } = globalThis as { process?: { getBuiltinModule?: (id: string) => unknown } };
  const fs = process?.getBuiltinModule?.('node:fs/promises') as
    | { readFile(url: URL): Promise<Uint8Array<ArrayBuffer>> }
    | undefined;
  return fs ? fs.readFile(source) : source;
}

/** Compiles the module at `source`. */
export async function compile(source: WasmSource): Promise<WebAssembly.Module> {
  if (source instanceof WebAssembly.Module) return source;
  let from = await readFile(source);
  if (typeof from === 'string' || from instanceof URL) from = await fetch(from);
  if (from instanceof Response) {
    if (!from.ok)
      throw new Error(`the preview module could not be loaded from ${from.url}: HTTP ${from.status}`);
    from = await from.arrayBuffer();
  }
  return WebAssembly.compile(from as BufferSource);
}
