/**
 * What the front end uses of the web and QuickJS does not have. Only as much of each as it uses.
 * Imported first: the modules after it use these as they load.
 */
import { native } from './native.ts';

/** Only its name is used: nothing here is read from a URL. */
class URL {
  constructor(url: string) {
    throw new TypeError(`${url}: URLs are not read here.`);
  }
}

class TextDecoder {
  readonly encoding: string;

  constructor(encoding = 'utf-8') {
    if (encoding !== 'latin1') throw new RangeError(`TextDecoder: ${encoding} is not supported here.`);
    this.encoding = encoding;
  }

  decode(bytes: Uint8Array): string {
    return native.latin1(bytes);
  }
}

class TextEncoder {
  encode(text: string): Uint8Array {
    return native.encodeUtf8(text);
  }
}

/** Copies plain data, the only kind the front end copies. */
function structuredClone(value: unknown): unknown {
  if (Array.isArray(value)) return value.map(structuredClone);
  if (value instanceof Map) return new Map(structuredClone([...value]) as [unknown, unknown][]);
  if (value instanceof Set) return new Set(structuredClone([...value]) as unknown[]);
  if (typeof value !== 'object' || value === null) return value;
  return Object.fromEntries(Object.entries(value).map(([k, v]) => [k, structuredClone(v)]));
}

const warn = (...values: unknown[]): void => native.warn(values.map(String).join(' '));

const Intl = {
  getCanonicalLocales(tag: string): string[] {
    if (!native.isLocale(tag)) throw new RangeError(`Incorrect locale information provided: ${tag}`);
    return [tag];
  },
  ListFormat: class {
    format(items: Iterable<string>): string {
      const all = [...items];
      const last = all.pop() ?? '';
      if (all.length === 0) return last;
      return all.length === 1 ? `${all[0]} and ${last}` : `${all.join(', ')}, and ${last}`;
    }
  },
};

Object.assign(globalThis, {
  URL,
  TextDecoder,
  TextEncoder,
  structuredClone,
  Intl,
  performance: { now: () => native.now() },
  console: { log: warn, info: warn, warn, error: warn, debug: warn },
  atob(base64: string): string {
    const text = native.atob(base64);
    if (text === undefined) throw new Error('atob: the text is not base64.');
    return text;
  },
  btoa: (text: string) => native.btoa(text),
});

const localeCase = (change: (text: string, lang: string) => string) =>
  function (this: string, lang?: string): string {
    return change(String(this), lang ?? 'und');
  };
Object.assign(String.prototype, {
  toLocaleUpperCase: localeCase((text, lang) => native.upperCase(text, lang)),
  toLocaleLowerCase: localeCase((text, lang) => native.lowerCase(text, lang)),
});
