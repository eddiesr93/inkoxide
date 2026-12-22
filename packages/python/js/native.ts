/** What the Rust side of the Python package (`crates/python/src/js.rs`) gives the front end. */

export interface EngineFailure {
  code: string;
  path: string;
  message: string;
}

type Files = Record<string, Uint8Array>;

export interface Native {
  /** `{ engine, schema, gitSha }` as JSON. */
  version(): string;
  /** These two give the failure, as JSON, or nothing. */
  registerFont(id: string, bytes: Uint8Array): string | undefined;
  registerHyphenation(lang: string, bytes: Uint8Array): string | undefined;
  /** The problems found, as a JSON array. */
  validate(doc: string, images: Files): string;
  /** Starts a render: `settle` is called with `ticket` when it ends. */
  render(ticket: number, doc: string, options: string, images: Files, attachments: Files): void;
  /** A file of the package's `assets/`. */
  readAsset(path: string): Uint8Array | undefined;
  /** Answers the call `id`. */
  reply(id: number, json: string, pdf: Uint8Array | undefined): void;

  now(): number;
  warn(message: string): void;
  latin1(bytes: Uint8Array): string;
  encodeUtf8(text: string): Uint8Array;
  /** Base64 text to a character a byte, and back. */
  atob(base64: string): string | undefined;
  btoa(text: string): string;
  /** `text` in the case of `lang`, as `toLocaleUpperCase` and `toLocaleLowerCase` give it. */
  upperCase(text: string, lang: string): string;
  lowerCase(text: string, lang: string): string;
  isLocale(tag: string): boolean;
}

export const native = (globalThis as unknown as { native: Native }).native;
