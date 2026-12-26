import { inflateSync } from 'node:zlib';

/**
 * The bytes of `pdf`, then each object of its object streams written as `n 0 obj … endobj`, for
 * tests that look for text in them.
 *
 * @param {Uint8Array} pdf
 * @returns {Buffer}
 */
export function expandPdf(pdf) {
  const bytes = Buffer.from(pdf);
  const raw = bytes.toString('latin1');
  const parts = [bytes];
  for (const m of raw.matchAll(/<<([^>]*\/Type \/ObjStm[^>]*)>>\s*stream\r?\n/g)) {
    const dict = m[1] ?? '';
    const number = (/** @type {string} */ key) =>
      Number(new RegExp(`/${key} (\\d+)`).exec(dict)?.[1]);
    const start = m.index + m[0].length;
    const packed = bytes.subarray(start, start + number('Length'));
    const data = dict.includes('/FlateDecode') ? inflateSync(packed) : packed;
    const first = number('First');
    const head = data.toString('latin1', 0, first).trim().split(/\s+/).map(Number);
    for (let i = 0; i < head.length; i += 2) {
      const end = i + 3 < head.length ? first + (head[i + 3] ?? 0) : data.length;
      const body = data.subarray(first + (head[i + 1] ?? 0), end);
      parts.push(Buffer.from(`\n${head[i]} 0 obj\n`), body, Buffer.from('endobj\n'));
    }
  }
  return Buffer.concat(parts);
}
