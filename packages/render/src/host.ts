/**
 * What renders need from where they run: the engine and the bundled fonts and hyphenation
 * patterns. Each entry of the package installs its host before anything renders: the Node one
 * (`node-host.ts`, the `inkoxide` binding and `node:fs`) for the main entry and `/templates`. The
 * rest of the package imports neither the engine nor Node modules; it goes through `engineHost()`.
 */
import type { RenderOptions, RenderReport } from 'inkoxide';

import type { LocalImageOptions } from './types.ts';

export type { RenderReport };

export interface EngineVersion {
  engine: string;
  schema: number;
  gitSha: string;
}

/** A problem the engine reports: what `inkoxide` throws or `validate` returns. */
export interface EngineIssue {
  code: string;
  path: string;
  message: string;
}

export interface EngineHost {
  /** Gets the engine ready; `initEngine` calls it once, first. */
  start(): Promise<void>;
  /** The engine's version; after `start`. */
  version(): EngineVersion;
  /** The threads a render uses, where the engine has a fixed number (in a browser); after `start`. */
  threads?(): number;
  registerFont(id: string, bytes: Uint8Array): Promise<void>;
  registerHyphenationPatterns(lang: string, bytes: Uint8Array): Promise<void>;
  /** The problems of a JSON document, its image references checked against `images`. */
  validate(doc: string, images: Record<string, Uint8Array>): Promise<EngineIssue[]>;
  /**
   * The PDF of a JSON document, with the characters no font has. A host that can stop a render does when `signal` aborts.
   * `deferredFonts` are bundled fonts the document declares and the engine does not have, by
   * their asset paths: a host that `defersFonts` fetches each only when the render needs it.
   */
  render(
    doc: string,
    options: RenderOptions,
    signal?: AbortSignal,
    deferredFonts?: Record<string, string>,
  ): Promise<RenderReport>;
  /** Whether `e` is an error of the engine, with its code and path. */
  isEngineError(e: unknown): e is Error & EngineIssue;
  /** A bundled asset by its path in `assets/` (`fonts/Inter-Regular.ttf`); undefined when missing. */
  readAsset(path: string): Promise<Uint8Array | undefined>;
  /** Where a bundled asset is read from, for messages. */
  assetLocation(path: string): string;
  /** Files, where there is a file system: undefined in a browser. */
  files?: FileAccess;
  /**
   * Whether the bundled fonts are read when a document uses them, rather than all at start-up
   * (in a browser, where each is a download).
   */
  defersFonts?: boolean;
}

/** Files: image files (`localImages`) and fonts registered from a path. */
export interface FileAccess {
  /** The local image policy of the options, else of the environment. */
  localPolicy(opts: LocalImageOptions | undefined): LocalImageOptions | undefined;
  /** An image file inside the policy's folders (`local.ts`). */
  readLocalImage(src: string, opts: LocalImageOptions): Promise<Uint8Array>;
  /** A file by path or `file:` URL. */
  readFile(path: string | URL): Promise<Uint8Array>;
}

/** Why a file cannot be read where there is no file system. */
export const NO_FILES = 'files cannot be read here (no file system): pass the bytes or a URL.';

let host: EngineHost | undefined;
let used = false;

/**
 * Installs the host of the entry being loaded. Where both entries are loaded (a server that
 * imports a component whose module imports `/browser`), Node's stays, whichever comes first: the
 * browser's is a `fallback`. A host that has been used is not replaced.
 */
export function setEngineHost(h: EngineHost, { fallback = false } = {}): void {
  if (host && (fallback || used)) return;
  host = h;
}

export function engineHost(): EngineHost {
  if (!host)
    throw new Error('@inkoxide/render: no engine host installed; import the package through an entry.');
  used = true;
  return host;
}
