/**
 * The JSON front end for the Python package: Rust runs it in QuickJS, calls `call` with what Python
 * asks, and `settle` when a render of the engine ends. Everything it needs is behind `EngineHost`,
 * as in Node and in browsers.
 */
import './web.ts';
import { documentIssues } from '../../json/src/check-document.ts';
import { json } from '../../json/src/front-end.ts';
import { documentReference } from '../../json/src/reference.ts';
import { documentSchema } from '../../json/src/schema.ts';
import type { JsonDocument } from '../../json/src/types.ts';
import { Font, type FontRegistration, loadRegisteredFonts } from '../../render/src/font.ts';
import { type EngineHost, type RenderReport, setEngineHost } from '../../render/src/host.ts';
import { init, type RenderToBufferOptions, renderToResult } from '../../render/src/pipeline.ts';
import { RenderError } from '../../render/src/types.ts';
import { type EngineFailure, native } from './native.ts';

class EngineError extends Error implements EngineFailure {
  readonly code: string;
  readonly path: string;

  constructor({ code, path, message }: EngineFailure) {
    super(message);
    this.code = code;
    this.path = path;
  }
}

function check(failure: string | undefined): void {
  if (failure !== undefined) throw new EngineError(JSON.parse(failure) as EngineFailure);
}

interface Ticket {
  resolve(report: RenderReport): void;
  reject(e: EngineError): void;
}
const tickets = new Map<number, Ticket>();
let nextTicket = 0;

const host: EngineHost = {
  start: async () => {},
  version: () => JSON.parse(native.version()),
  registerFont: async (id, bytes) => check(native.registerFont(id, bytes)),
  registerHyphenationPatterns: async (lang, bytes) => check(native.registerHyphenation(lang, bytes)),
  validate: async (doc, images) => JSON.parse(native.validate(doc, images)),
  render: (doc, { images = {}, attachments = {}, encryption, ...rest }) =>
    new Promise((resolve, reject) => {
      const random = encryption?.entropy === true ? entropy : undefined;
      const options = { ...rest, ...(encryption && { encryption: { ...encryption, entropy: random } }) };
      const ticket = nextTicket++;
      tickets.set(ticket, { resolve, reject });
      native.render(ticket, doc, JSON.stringify(options), images, attachments);
    }),
  isEngineError: (e): e is EngineError => e instanceof EngineError,
  readAsset: async (path) => native.readAsset(path),
  assetLocation: (path) => path,
};
setEngineHost(host);

/** The end of the render `ticket`: its PDF and the characters no font has (JSON), or its failure as JSON. */
export function settle(
  ticket: number,
  failure: string | undefined,
  pdf: Uint8Array | undefined,
  missing: string | undefined,
): void {
  const waiting = tickets.get(ticket);
  tickets.delete(ticket);
  if (failure !== undefined) waiting?.reject(new EngineError(JSON.parse(failure) as EngineFailure));
  else waiting?.resolve({ pdf: pdf as Uint8Array, missingCharacters: JSON.parse(missing as string) });
}

/** What the calls that render take; `entropy` is random. */
interface Job {
  document: JsonDocument;
  options: Pick<RenderToBufferOptions, 'creationDate' | 'threads' | 'compress' | 'subsetFonts'>;
  entropy: number[];
}

interface Answer {
  json: unknown;
  pdf?: Uint8Array;
}

let entropy: number[] = [];

function run({ document, options, entropy: random }: Job, images: Record<string, Uint8Array>) {
  entropy = random;
  return renderToResult(json, document, { ...options, images, validate: false });
}

/** What Python asks for, by name; `files` are the bytes it passes along. */
const CALLS: Record<string, (args: never, files: Record<string, Uint8Array>) => Promise<Answer>> = {
  async render(job: Job, images) {
    const { pdf, pages, warnings, fonts } = await run(job, images);
    return { json: { pages, warnings, fonts }, pdf };
  },
  async check(job: Job, images) {
    try {
      await run(job, images);
      return { json: [] };
    } catch (e) {
      const issues = documentIssues(e, RenderError);
      if (!issues) throw e;
      return { json: issues };
    }
  },
  async registerFont(face: FontRegistration, { src }) {
    await init();
    Font.register({ ...face, src } as FontRegistration);
    await loadRegisteredFonts();
    return { json: null };
  },
  reference: async () => ({ json: documentReference() }),
  schema: async () => ({ json: documentSchema() }),
};

/** Runs the call `id`, and replies to it. */
export function call(id: number, name: string, args: string, files: Record<string, Uint8Array>): void {
  const answer = CALLS[name] as (typeof CALLS)[string];
  answer(JSON.parse(args) as never, files).then(
    ({ json: value, pdf }) => native.reply(id, JSON.stringify({ ok: value }), pdf),
    (e: unknown) => native.reply(id, JSON.stringify({ error: failureOf(e) }), undefined),
  );
}

function failureOf(e: unknown) {
  if (!(e instanceof RenderError)) {
    return { code: 'INVALID_ARGUMENT', message: e instanceof Error ? e.message : String(e) };
  }
  const { code, message, path, component, issues } = e;
  return { code, message, path, component, issues };
}
