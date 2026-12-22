/**
 * Where the engine's WebAssembly module comes from: a URL (a relative one is
 * resolved against this module's URL), a `Response`, its bytes, or the module
 * compiled already. By default `inkoxide.wasm` next to
 * this module, or `inkoxide-threads.wasm`, the module with threads, for a
 * pool. A module given is the one used, either of the two: the module with
 * threads needs a page that can share memory.
 */
export type WasmSource = URL | string | Response | PromiseLike<Response> | BufferSource | WebAssembly.Module;

export interface InitOptions {
  /**
   * The folder of the built-in hyphenation patterns (`<file>.bin`), fetched as documents need
   * them. A relative URL is resolved against the page's location (a worker's own, in a worker),
   * not this module's as a `source` string is. Default: the package's `hyphenation/`, which
   * bundlers copy.
   */
  hyphenation?: string | URL;
  /**
   * The threads renders use, an integer from 1 to 256. Default `1`. Above 1, `init` loads the
   * module with threads and starts a pool of that many Web Workers (in Node, worker threads)
   * that share its memory, which needs `SharedArrayBuffer`: a page that is cross-origin isolated
   * (`Cross-Origin-Opener-Policy: same-origin` and `Cross-Origin-Embedder-Policy:
   * require-corp`), and a worker, since a page's main thread cannot wait (Node has both). Where
   * either is missing, or the module's memory (at most 2 GiB) cannot be reserved, it loads the
   * one-thread module; where the pool's workers cannot start (a policy that forbids them, or a
   * bundler that leaves out `thread.js`, next to this module), it renders on one thread.
   * `threadCount()` tells which. A pool has one 4 MiB stack per thread: more threads than cores
   * gain nothing.
   */
  threads?: number;
  /**
   * The name of a `BroadcastChannel` a pool thread posts `{ message }` on when it stops on a bug
   * in the engine. The render waiting for it then never ends, and its thread cannot hear of it:
   * whoever can end that thread (the page, for a worker) listens, and ends it. A channel reaches
   * every context of the origin, other tabs included: give each engine a name of its own.
   */
  trapChannel?: string;
  /**
   * What fetches the hyphenation patterns and the deferred fonts renders need, in place of the
   * global `fetch`: where those files are not at a URL the runtime can fetch (an edge runtime's
   * bundled files), it answers with their bytes. The module itself is `source`.
   */
  fetch?: (url: URL) => Promise<Response>;
}

/**
 * Compiles and instantiates the engine, and starts its pool of threads. A
 * module that cannot be fetched or compiled rejects it with `NOT_LOADED`,
 * and it may be called again. Every other function throws `NOT_LOADED` until
 * the promise resolves. Later calls return the same promise and ignore their
 * arguments.
 */
export function init(source?: WasmSource, options?: InitOptions): Promise<void>;

/**
 * The threads renders use: the size of the pool, or 1 without one. After a
 * bug in the engine on the calling thread, it is 1 until the new engine's
 * pool has started.
 */
export function threadCount(): number;

/**
 * Fetches the built-in hyphenation patterns for `langs` (BCP-47 tags) that are not loaded,
 * for `renderSync`; `render` fetches those a document needs itself. The module does not embed
 * them: each language is a download of its own.
 */
export function loadHyphenation(langs: string[]): Promise<void>;

/**
 * Empties the caches renders share (decoded images, font subsets, SVG laid
 * out with its text). The memory stays with the instance, for later
 * renders: WebAssembly memory does not shrink.
 */
export function clearCaches(): void;

/**
 * Codes of document problems, from `validate` and from a failed `render`
 * (mirrors Rust `ValidationCode`). New codes may be added in minor
 * versions; handle unknown strings.
 */
export type ValidationCode =
  | 'PARSE_ERROR'
  | 'UNSUPPORTED_VERSION'
  | 'UNKNOWN_FIELD'
  | 'MISSING_FIELD'
  | 'INVALID_TYPE'
  | 'INVALID_VALUE'
  | 'OUT_OF_RANGE'
  | 'DUPLICATE_ID'
  | 'UNKNOWN_FONT'
  | 'FONT_NOT_REGISTERED'
  | 'UNKNOWN_IMAGE'
  | 'INVALID_IMAGE'
  | 'IMAGE_TOO_LARGE'
  | 'UNKNOWN_ATTACHMENT'
  | 'ATTACHMENT_NOT_REGISTERED'
  | 'ATTACHMENT_TOO_LARGE'
  | 'STYLE_NOT_APPLICABLE'
  | 'INVALID_TABLE'
  | 'INVALID_NODE'
  | 'UNKNOWN_ANCHOR'
  | 'PDFA_CONFLICT'
  | 'UA_CONFLICT';

/**
 * Every `InkoxideError.code`: a document problem, a resource failure
 * (mirrors Rust `InkoxideError::code`), a JS argument of the wrong type
 * or out of range (`INVALID_ARGUMENT`), or a bug inside
 * the engine (`INTERNAL`). After `INTERNAL`, the next call runs in a new
 * instance of the engine, with the fonts and patterns registered so far
 * (with threads, on new memory, with a new pool). A bug on a pool thread
 * does not return: see `InitOptions.trapChannel`.
 */
export type ErrorCode =
  | ValidationCode
  | 'FONT_ERROR'
  | 'IMAGE_ERROR'
  | 'LAYOUT_ERROR'
  | 'PDF_ERROR'
  | 'HYPHENATION_ERROR'
  | 'INVALID_ARGUMENT'
  | 'NOT_LOADED'
  | 'INTERNAL';

/** A PDF/A part and conformance level (mirrors Rust `PdfALevel`). */
export type PdfALevel = '1b' | '2b' | '2a' | '3b' | '3a';

/** A part of PDF/UA (mirrors Rust `PdfUaPart`). */
export type PdfUaPart = '1' | '2';

/**
 * Mirrors Rust `RenderOptions` (camelCase), plus the per-render inputs. Leave an option out with
 * `undefined`; `null` or a value of another type is `INVALID_ARGUMENT` at its path
 * (`options.threads`), without the value in the message.
 */
export interface RenderOptions {
  /**
   * Input encoding of `doc`. Default `"json"`. This build reads JSON only:
   * `"msgpack"` is a `PARSE_ERROR`.
   */
  format?: 'json' | 'msgpack';
  /** Flate-compress page content streams. Default `true`. */
  compress?: boolean;
  /** Flate level, an integer from 0 to 9, used when `compress` is on. Default `6`. */
  compressionLevel?: number;
  /**
   * RFC 3339 timestamp written as the creation date; overrides
   * `meta.creationDate`. With neither set no date is written. Default: none.
   * Another string is `INVALID_ARGUMENT`.
   */
  creationDate?: string;
  /**
   * Threads for this render: `1` renders on the calling thread. With a pool (`init` with
   * `threads`), another integer up to 256 uses the pool, whatever its size; without one, only
   * `1` is allowed. Default: the pool, if there is one.
   */
  threads?: number;
  /** Embed only the glyphs the document uses. Default `true`; `false` embeds whole fonts. */
  subsetFonts?: boolean;
  /**
   * Write PDF/A (archival): XMP metadata, an sRGB output intent and a
   * file identifier. CMYK JPEGs are converted to RGB. `true` writes
   * PDF/A-2b; `'3b'` writes PDF/A-3b, which may carry embedded files;
   * `'1b'` writes PDF/A-1b; `'2a'` and `'3a'` write PDF/A-2a and 3a: 2b and 3b, tagged.
   * Another string is `INVALID_ARGUMENT`.
   * Default `false`.
   */
  pdfA?: boolean | PdfALevel;
  /**
   * Write tagged PDF: a structure tree with the reading order (document order) and what each
   * part is (headings, paragraphs, figures with their `alt`, tables, lists), and the rest marked
   * as decoration, for screen readers and reflow. `pdfUA` and the levels `'2a'` and `'3a'` imply
   * it. Default `false`.
   */
  tagged?: boolean;
  /**
   * Write PDF/UA (ISO 14289): tagged, with the metadata it asks for. `true` or `'1'` writes
   * PDF/UA-1, on PDF 1.7; `'2'` writes PDF/UA-2, on PDF 2.0, which does not combine with
   * `pdfA`. A document without a title, a language, `alt` on its images and figures or `label`
   * on its fields, with headings that skip a level, or with a `listItem` outside a `list` (a
   * `listBody` outside a `listItem`) or a `tocItem` outside a `toc`, fails with `UA_CONFLICT`.
   * Default `false`.
   */
  pdfUA?: boolean | PdfUaPart;
  /**
   * At PDF/A-1b, which forbids transparency, draw images whose alpha is partial (neither only
   * clear nor only opaque) on white instead of failing with `PDFA_CONFLICT`. Other levels keep
   * the alpha. Binary alpha, such as a GIF's, needs no option: PDF/A-1b writes it as a stencil
   * mask. Default `false`.
   */
  flattenAlpha?: boolean;
  /** Image bytes (JPEG, PNG, GIF, WebP or SVG) by id, for this document only. */
  images?: Record<string, Uint8Array>;
  /**
   * The bytes of the files the document's `attachments` name in `src`, by id. A `src`
   * missing from here is `ATTACHMENT_NOT_REGISTERED`.
   */
  attachments?: Record<string, Uint8Array>;
  /**
   * Encrypt the PDF with AES-256 (PDF 2.0). Not with `pdfA`. Default: not
   * encrypted. A bad value is `INVALID_ARGUMENT` at its path, without the
   * password in the message.
   */
  encryption?: EncryptionOptions;
  /**
   * Leave a place for a digital signature, for a signer such as `@inkoxide/sign` to fill in:
   * a signature dictionary whose `Contents` are zeros. The engine takes no key and signs
   * nothing. Default: none. A `field` that is not a signature field of the document is
   * `INVALID_VALUE` at `options.signature.field`.
   */
  signature?: SignatureOptions;
  /**
   * Fonts the document declares that are fetched only if the render needs them, by id: the URL
   * of each, resolved as `InitOptions.hyphenation` is. A render that does not draw with one, or
   * try it for a character (a fallback, tried only once the font of its run is loaded), renders
   * as if it were registered; `render` fetches and registers those it needs, and `renderSync`
   * fails with `NOT_LOADED`.
   */
  deferredFonts?: Record<string, string | URL>;
}

/** Mirrors Rust `Signature`. */
export interface SignatureOptions {
  /**
   * The name of the signature field to sign. Default: the first of the document, or without
   * one a field of its own that no page shows.
   */
  field?: string;
  /** Who signs. Viewers show the name in the certificate. */
  name?: string;
  /** Why it is signed. */
  reason?: string;
  /** Where it is signed. */
  location?: string;
  /** How to reach the signer. */
  contact?: string;
  /** When it is signed, an RFC 3339 timestamp. Default: the creation date, if there is one. */
  date?: string;
  /** Bytes the signature may take, from 1024 to 1048576. Default 16384. */
  reserve?: number;
}

/** Mirrors Rust `Encryption`. */
export interface EncryptionOptions {
  /**
   * The password that opens the file: text SASLprep (RFC 4013) accepts,
   * at most 127 bytes of UTF-8 once prepared. Default: none (anyone opens it).
   */
  userPassword?: string;
  /**
   * The password that lifts the permissions. Default: the user password,
   * so whoever opens the file may do anything. At least one of the two is
   * required.
   */
  ownerPassword?: string;
  /** What a reader without the owner password may do. Needs an `ownerPassword` other than `userPassword`. */
  permissions?: Permissions;
  /**
   * Random bytes (16 to 256) mixed into the keys, so each render of the same
   * document gets other keys; `true`: 32 from `crypto.getRandomValues`. Default:
   * none, and the same document and passwords give the same file.
   */
  entropy?: boolean | Uint8Array;
}

/**
 * Mirrors Rust `Permissions`. Every permission is off unless set, except
 * `contentAccessibility`, which is on. Readers enforce them.
 */
export interface Permissions {
  printing?: 'lowResolution' | 'highResolution';
  modifying?: boolean;
  copying?: boolean;
  annotating?: boolean;
  fillingForms?: boolean;
  contentAccessibility?: boolean;
  documentAssembly?: boolean;
}

export interface ValidationError {
  /** Stable machine-readable code, e.g. `"UNKNOWN_FONT"`. */
  code: ValidationCode;
  /** Location in the document, e.g. `"pages[0].children[3].runs[1].font"`. */
  path: string;
  /** Human-readable description. */
  message: string;
}

/** Thrown (or rejected) by every function on failure. */
export class InkoxideError extends Error {
  readonly name: 'InkoxideError';
  readonly code: ErrorCode;
  /** Empty for errors that are not tied to a document location. */
  readonly path: string;
}

/**
 * Registers (or replaces) a TrueType, CFF OpenType, WOFF or WOFF2 font for all later renders. A
 * WOFF2 font gives other PDF bytes than its TrueType file; WOFF gives the same.
 */
export function registerFont(id: string, data: Uint8Array): void;
/** Removes a registered font; returns whether it existed. */
export function unregisterFont(id: string): boolean;
/**
 * Registers (or replaces), for all later renders, TeX hyphenation patterns
 * for a language: a hyph-utf8 file such as `hyph-en-us.tex` with
 * `\patterns{…}` and optional `\hyphenation{…}` groups, in UTF-8.
 * `lang` is a BCP-47 tag with a two- or three-letter language (`"en"`,
 * `"en-GB"`, `"haw"`). Text uses the patterns of its own tag, else of the
 * nearest less specific one (`"en-GB"`, then `"en"`), else the built-in
 * ones. Throws `HYPHENATION_ERROR` for a malformed tag or patterns.
 */
export function registerHyphenationPatterns(lang: string, data: Uint8Array | string): void;
/** Removes the patterns registered for exactly `lang`; returns whether there were any. */
export function unregisterHyphenationPatterns(lang: string): boolean;
/**
 * Validates a document against the schema and the registered fonts. Image
 * references (`src`) are checked only when `images` (or `options.images`) is
 * given: each must be there and decode. Inline images (`data`) are always
 * checked. Returns at most 100 problems; one in the document's structure is
 * returned alone. An empty array means the document is valid.
 *
 * With `options`, those a render will be given (`format` and `images` win
 * over theirs), it also reports what that render would refuse: what the PDF/A
 * level or PDF/UA does not allow (`PDFA_CONFLICT`, `UA_CONFLICT`), an
 * attachment's `src` missing from `options.attachments` or too large, and an
 * invalid `creationDate`, `encryption` or `signature` (`INVALID_VALUE` at `options.…`). A
 * wrong type or value of another option throws, as `render` does. Without
 * them, `render` can also fail on those. Either way it can fail on the page
 * limit, the limit on content repeated on every page, a font that cannot be
 * embedded, or at PDF/A-1b a colour glyph that needs transparency.
 */
export function validate(
  doc: Uint8Array | string,
  format?: 'json' | 'msgpack',
  images?: Record<string, Uint8Array>,
  options?: RenderOptions,
): ValidationError[];
/**
 * Renders to PDF, after fetching what the document needs: built-in hyphenation patterns and its
 * `deferredFonts`. The render itself runs on the calling thread, so in a page call it from a worker.
 */
export function render(doc: Uint8Array | string, options?: RenderOptions): Promise<Uint8Array>;
/** What {@link renderReport} gives. */
export interface RenderReport {
  pdf: Uint8Array;
  /**
   * The characters that neither the font of their text nor a fallback has. The page shows the
   * font's empty box in their place, or nothing in PDF/A and PDF/UA.
   */
  missingCharacters: MissingCharacters[];
}
export interface MissingCharacters {
  /** The id of the text's font in the document. */
  font: string;
  /** The characters, each once, in code point order. */
  characters: string;
}
/** `render`, with what the render found that is not an error. */
export function renderReport(doc: Uint8Array | string, options?: RenderOptions): Promise<RenderReport>;
/**
 * Renders on the calling thread, with what is loaded: a document that needs built-in
 * hyphenation patterns not loaded (`loadHyphenation`) or one of its `deferredFonts` fails with
 * `NOT_LOADED`.
 */
export function renderSync(doc: Uint8Array | string, options?: RenderOptions): Uint8Array;
export interface Version {
  /** Engine version, e.g. `"0.1.0"`. */
  engine: string;
  /** The document `version` this engine reads. */
  schema: number;
  /** Commit the module was built from (12 hex digits), or `"unknown"`. */
  gitSha: string;
}
export function version(): Version;
