import { grid, latin1, type Modules } from './matrix.ts';
import { PDF417_PATTERNS } from './pdf417-table.ts';

const MOD = 929;
const START = '11111111010101000';
const STOP = '111111101000101001';

/** The pattern of codeword `value` in cluster `cluster` (0, 1 or 2 for 0, 3 and 6). */
function pattern(cluster: number, value: number): string {
  const packed = PDF417_PATTERNS[cluster] as string;
  return parseInt(packed.slice(value * 4, value * 4 + 4), 36)
    .toString(2)
    .padStart(17, '0');
}

const MIXED = '0123456789&\r\t,:#-.$/+%*=^';
const PUNCT = ';<>@[\\]_`~!\r\t,:\n-.$/"|*()?{}\'';

type Sub = 'alpha' | 'lower' | 'mixed';

/** Whether text compaction holds `c`. */
const textual = (c: string) =>
  (c >= 'A' && c <= 'Z') || (c >= 'a' && c <= 'z') || c === ' ' || MIXED.includes(c) || PUNCT.includes(c);

/** `text` in text compaction: two values in [0, 30) to a codeword, in submodes that latch and shift. */
function textCompaction(text: string): number[] {
  const values: number[] = [];
  let sub: Sub = 'alpha';
  for (const c of text) {
    if (c === ' ') {
      values.push(26);
    } else if (c >= 'A' && c <= 'Z') {
      if (sub === 'lower') values.push(27);
      else if (sub === 'mixed') {
        values.push(28);
        sub = 'alpha';
      }
      values.push(c.charCodeAt(0) - 65);
    } else if (c >= 'a' && c <= 'z') {
      if (sub !== 'lower') {
        values.push(27);
        sub = 'lower';
      }
      values.push(c.charCodeAt(0) - 97);
    } else if (MIXED.includes(c)) {
      if (sub !== 'mixed') {
        values.push(28);
        sub = 'mixed';
      }
      values.push(MIXED.indexOf(c));
    } else {
      values.push(29, PUNCT.indexOf(c));
    }
  }
  if (values.length % 2 === 1) values.push(29);
  const out: number[] = [];
  for (let i = 0; i < values.length; i += 2) out.push((values[i] as number) * 30 + (values[i + 1] as number));
  return out;
}

/** `bytes` in byte compaction: six bytes to five base-900 codewords, the rest one to a codeword. */
function byteCompaction(bytes: number[]): number[] {
  const out = [bytes.length % 6 === 0 ? 924 : 901];
  let i = 0;
  for (; i + 6 <= bytes.length; i += 6) {
    let v = 0n;
    for (let k = 0; k < 6; k++) v = v * 256n + BigInt(bytes[i + k] as number);
    const group: number[] = [];
    for (let k = 0; k < 5; k++) {
      group.unshift(Number(v % 900n));
      v /= 900n;
    }
    out.push(...group);
  }
  for (; i < bytes.length; i++) out.push(bytes[i] as number);
  return out;
}

/** The `count` check codewords of `data`, in GF(929) with the generator of roots 3^1 … 3^count. */
function checkCodewords(data: readonly number[], count: number): number[] {
  let g = [1];
  let root = 1;
  for (let j = 1; j <= count; j++) {
    root = (root * 3) % MOD;
    const next = Array.from({ length: g.length + 1 }, () => 0);
    g.forEach((c, i) => {
      next[i + 1] = ((next[i + 1] as number) + c) % MOD;
      next[i] = ((next[i] as number) + MOD - ((c * root) % MOD)) % MOD;
    });
    g = next;
  }
  const e = Array.from({ length: count }, () => 0);
  for (const d of data) {
    const t = (d + (e[count - 1] as number)) % MOD;
    for (let j = count - 1; j >= 1; j--) {
      e[j] = ((e[j - 1] as number) + MOD - ((t * (g[j] as number)) % MOD)) % MOD;
    }
    e[0] = (MOD - ((t * (g[0] as number)) % MOD)) % MOD;
  }
  return e.map((v) => (MOD - v) % MOD).reverse();
}

/**
 * `text` as a PDF417 symbol, its error correction level chosen for its length, without its quiet
 * zone (2 modules on each side). Each row of the result is one module high: the symbol's rows are
 * drawn 3 modules high, so its height is three times the result's.
 */
export function pdf417(text: string): Modules {
  let data: number[];
  if ([...text].every(textual)) data = textCompaction(text);
  else {
    const bytes = latin1(text);
    if (bytes === undefined) throw new Error('a PDF417 symbol takes Latin-1 text only');
    data = byteCompaction(bytes);
  }
  const level =
    data.length <= 40 ? 2 : data.length <= 160 ? 3 : data.length <= 320 ? 4 : data.length <= 863 ? 5 : 6;
  const ecc = 2 ** (level + 1);
  const needed = data.length + 1 + ecc;
  let best: { cols: number; rows: number } | undefined;
  for (let cols = 1; cols <= 30; cols++) {
    const rows = Math.max(3, Math.ceil(needed / cols));
    if (rows > 90) continue;
    const ratio = Math.abs(17 * cols + 69 - 6 * rows);
    const score = best === undefined ? Infinity : Math.abs(17 * best.cols + 69 - 6 * best.rows);
    if (ratio < score) best = { cols, rows };
  }
  if (!best || best.cols * best.rows - ecc > 928) throw new Error('the text is too long for a PDF417 symbol');
  const { cols, rows } = best;
  const count = cols * rows - ecc;
  const body = [count, ...data];
  while (body.length < count) body.push(900);
  const all = [...body, ...checkCodewords(body, ecc)];
  const width = 17 * (cols + 4) + 1;
  const out = grid(width, rows);
  for (let r = 0; r < rows; r++) {
    const cluster = r % 3;
    const base = 30 * Math.floor(r / 3);
    const indicators = [Math.floor((rows - 1) / 3), level * 3 + ((rows - 1) % 3), cols - 1];
    const left = base + (indicators[cluster] as number);
    const right = base + (indicators[(cluster + 2) % 3] as number);
    let line = START + pattern(cluster, left);
    for (let c = 0; c < cols; c++) line += pattern(cluster, all[r * cols + c] as number);
    line += pattern(cluster, right) + STOP;
    for (let x = 0; x < width; x++) out.cells[r * width + x] = line[x] === '1' ? 1 : 0;
  }
  return out;
}
