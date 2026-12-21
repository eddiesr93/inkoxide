/** ASN.1 in DER, as much of it as signatures and certificates need. */

type Bytes = Uint8Array<ArrayBuffer>;

export const TAG = {
  boolean: 0x01,
  integer: 0x02,
  bitString: 0x03,
  octets: 0x04,
  null: 0x05,
  oid: 0x06,
  sequence: 0x30,
  set: 0x31,
  /** `[0]`, holding other elements. */
  context0: 0xa0,
  /** `[1]`, holding other elements. */
  context1: 0xa1,
} as const;

export function concat(parts: readonly Uint8Array[]): Bytes {
  const out = new Uint8Array(parts.reduce((n, p) => n + p.length, 0));
  let at = 0;
  for (const p of parts) {
    out.set(p, at);
    at += p.length;
  }
  return out;
}

export function sameBytes(a: Uint8Array, b: Uint8Array): boolean {
  return a.length === b.length && a.every((v, i) => v === b[i]);
}

/** The element of `tag` that holds `parts`. */
export function element(tag: number, ...parts: Uint8Array[]): Bytes {
  const length = parts.reduce((n, p) => n + p.length, 0);
  const head = [tag];
  if (length < 0x80) {
    head.push(length);
  } else {
    const digits: number[] = [];
    for (let n = length; n > 0; n = Math.floor(n / 256)) digits.unshift(n % 256);
    head.push(0x80 | digits.length, ...digits);
  }
  return concat([Uint8Array.from(head), ...parts]);
}

export const sequence = (...parts: Uint8Array[]): Bytes => element(TAG.sequence, ...parts);
export const octets = (bytes: Uint8Array): Bytes => element(TAG.octets, bytes);
export const NULL = element(TAG.null);

/** A SET OF, whose elements DER puts in the order of their bytes. */
export function setOf(...parts: Uint8Array[]): Bytes {
  const order = (a: Uint8Array, b: Uint8Array): number => {
    const at = a.findIndex((v, i) => v !== b[i]);
    return at < 0 ? a.length - b.length : (a[at] as number) - (b[at] ?? -1);
  };
  return element(TAG.set, ...parts.toSorted(order));
}

/** An integer that is not negative, of the bytes of `magnitude`, the highest first. */
export function integer(magnitude: Uint8Array): Bytes {
  const from = magnitude.findIndex((b) => b !== 0);
  const digits = from < 0 ? new Uint8Array(1) : magnitude.subarray(from);
  return element(TAG.integer, ...((digits[0] as number) & 0x80 ? [new Uint8Array(1)] : []), digits);
}

/** An object identifier: `'1.2.840.113549.1.7.2'`. */
export function oid(dotted: string): Bytes {
  const [first = 0, second = 0, ...rest] = dotted.split('.').map(Number);
  const bytes = [first * 40 + second, ...rest].flatMap((n) => {
    const digits = [n % 128];
    for (let left = Math.floor(n / 128); left > 0; left = Math.floor(left / 128)) {
      digits.unshift((left % 128) | 0x80);
    }
    return digits;
  });
  return element(TAG.oid, Uint8Array.from(bytes));
}

/** An element read: its tag, what it holds, and all of its bytes. */
export interface Element {
  tag: number;
  content: Bytes;
  raw: Bytes;
}

/** The elements one after another in `bytes`. */
export function read(bytes: Uint8Array): Element[] {
  const data = bytes as Bytes;
  const out: Element[] = [];
  let at = 0;
  while (at < data.length) {
    const start = at;
    const tag = data[at++] as number;
    let length = data[at++] ?? Number.NaN;
    if (length >= 0x80) {
      const digits = data.subarray(at, at + (length & 0x7f));
      at += digits.length;
      length = digits.length === 0 ? Number.NaN : digits.reduce((n, d) => n * 256 + d, 0);
    }
    if (!(at + length <= data.length)) throw new Error('not DER');
    out.push({ tag, content: data.subarray(at, at + length), raw: data.subarray(start, at + length) });
    at += length;
  }
  return out;
}

/** The one element `bytes` are, of `tag`. */
export function readOne(bytes: Uint8Array, tag: number): Element {
  const [e, ...more] = read(bytes);
  if (!e || e.tag !== tag || more.length > 0) throw new Error('not DER');
  return e;
}
