/**
 * The engine host in Node: the `inkoxide` binding, and the bundled assets read from disk. The
 * only module of this package that imports `inkoxide`. Importing it installs it.
 *
 * Where the native binary cannot load (StackBlitz's WebContainers, a platform without one), or
 * with `INKOXIDE_ENGINE=wasm`, it renders with `@inkoxide/wasm` when that is installed: the same
 * engine, so the same PDF, slower.
 */
import { existsSync, realpathSync } from 'node:fs';
import { readFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

import * as native from 'inkoxide';

import { type EngineHost, setEngineHost } from './host.ts';
import { localPolicy, readLocalImage } from './local.ts';

/**
 * Where the bundled fonts and hyphenation patterns are read from: `INKOXIDE_ASSETS_DIR` when set,
 * otherwise the package's own `assets/`, next to `dist/` (or `src/` in the repository). When a
 * bundler moved this code away from it (a SvelteKit or Nuxt server build), the `assets/` of the
 * `@inkoxide/render` installed for the application, or for its front end, in the working directory.
 */
export function assetsDir(): string {
  if (process.env.INKOXIDE_ASSETS_DIR) return resolve(process.env.INKOXIDE_ASSETS_DIR);
  return (located ??= locateAssets());
}

let located: string | undefined;

const FRONT_ENDS = ['react', 'vue', 'svelte', 'angular', 'json'].map((name) => `@inkoxide/${name}`);

/**
 * The `assets/` folder: `own` when it has the fonts, else that of the `@inkoxide/render` installed
 * in `cwd`, for the application or for its front end; `own` when there is none.
 */
export function locateAssets(
  own = resolve(dirname(fileURLToPath(import.meta.url)), '..', 'assets'),
  cwd = process.cwd(),
): string {
  if (existsSync(join(own, 'fonts'))) return own;
  for (const base of [cwd, ...FRONT_ENDS.flatMap((name) => installed(cwd, name) ?? [])]) {
    const render = installed(base, '@inkoxide/render');
    if (render && existsSync(join(render, 'assets', 'fonts'))) return join(render, 'assets');
  }
  return own;
}

/** Where `name` is installed for code in `from`, as Node finds it: `node_modules/name` up the tree. */
function installed(from: string, name: string): string | undefined {
  for (let dir = resolve(from); ; dir = dirname(dir)) {
    const candidate = join(dir, 'node_modules', name);
    if (existsSync(candidate)) return realpathSync(candidate);
    if (dirname(dir) === dir) return undefined;
  }
}

type Binding = Pick<
  typeof native,
  'version' | 'registerFont' | 'registerHyphenationPatterns' | 'validate' | 'renderReport' | 'InkoxideError'
>;

let ink: Binding = native;
let started: Promise<void> | undefined;

/** Which engine renders here: `'native'` or `'wasm'`; after the engine started. */
export let engineKind: 'native' | 'wasm' | undefined;

/** The native binding, or `@inkoxide/wasm` where it cannot load (or with `INKOXIDE_ENGINE=wasm`). */
async function loadBinding(): Promise<Binding> {
  const wanted = process.env.INKOXIDE_ENGINE;
  let nativeError: unknown;
  if (wanted !== 'wasm') {
    try {
      native.version();
      engineKind = 'native';
      return native;
    } catch (e) {
      if (wanted === 'native') throw e;
      nativeError = e;
    }
  }
  let wasm: typeof import('@inkoxide/wasm');
  try {
    wasm = await import('@inkoxide/wasm');
  } catch {
    const why = nativeError instanceof Error ? `${nativeError.message} ` : '';
    throw new Error(
      `${why}To render with WebAssembly where the native binary cannot load, install @inkoxide/wasm.`,
      { cause: nativeError },
    );
  }
  await wasm.init();
  engineKind = 'wasm';
  return wasm as unknown as Binding;
}

export const nodeHost: EngineHost = {
  start: async () => {
    started ??= loadBinding().then((b) => {
      ink = b;
    });
    await started;
  },
  version: () => ink.version(),
  registerFont: async (id, bytes) => ink.registerFont(id, bytes),
  registerHyphenationPatterns: async (lang, bytes) => ink.registerHyphenationPatterns(lang, bytes),
  validate: async (doc, images) => ink.validate(doc, 'json', images),
  render: (doc, options) => ink.renderReport(doc, options),
  isEngineError: (e): e is native.InkoxideError =>
    e instanceof native.InkoxideError || e instanceof ink.InkoxideError,
  readAsset: async (path) => {
    try {
      return await readFile(join(assetsDir(), path));
    } catch {
      return undefined;
    }
  },
  assetLocation: (path) => join(assetsDir(), path),
  files: { localPolicy, readLocalImage, readFile: (path) => readFile(path) },
};

setEngineHost(nodeHost);
