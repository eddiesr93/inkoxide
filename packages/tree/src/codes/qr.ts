import { grid, type Modules, reedSolomon } from './matrix.ts';

/** How much of a QR code can be damaged and still read: about 7, 15, 25 or 30 %. */
export type QrLevel = 'L' | 'M' | 'Q' | 'H';

const LEVELS: Record<QrLevel, { index: number; format: number }> = {
  L: { index: 0, format: 1 },
  M: { index: 1, format: 0 },
  Q: { index: 2, format: 3 },
  H: { index: 3, format: 2 },
};

const ECC_PER_BLOCK = [
  [
    7, 10, 15, 20, 26, 18, 20, 24, 30, 18, 20, 24, 26, 30, 22, 24, 28, 30, 28, 28, 28, 28, 30, 30, 26, 28, 30,
    30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
  ],
  [
    10, 16, 26, 18, 24, 16, 18, 22, 22, 26, 30, 22, 22, 24, 24, 28, 28, 26, 26, 26, 26, 28, 28, 28, 28, 28,
    28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28, 28,
  ],
  [
    13, 22, 18, 26, 18, 24, 18, 22, 20, 24, 28, 26, 24, 20, 30, 24, 28, 28, 26, 30, 28, 30, 30, 30, 30, 28,
    30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
  ],
  [
    17, 28, 22, 16, 22, 28, 26, 26, 24, 28, 24, 28, 22, 24, 24, 30, 28, 28, 26, 28, 30, 24, 30, 30, 30, 30,
    30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30, 30,
  ],
] as const;

const BLOCKS = [
  [
    1, 1, 1, 1, 1, 2, 2, 2, 2, 4, 4, 4, 4, 4, 6, 6, 6, 6, 7, 8, 8, 9, 9, 10, 12, 12, 12, 13, 14, 15, 16, 17,
    18, 19, 19, 20, 21, 22, 24, 25,
  ],
  [
    1, 1, 1, 2, 2, 4, 4, 4, 5, 5, 5, 8, 9, 9, 10, 10, 11, 13, 14, 16, 17, 17, 18, 20, 21, 23, 25, 26, 28, 29,
    31, 33, 35, 37, 38, 40, 43, 45, 47, 49,
  ],
  [
    1, 1, 2, 2, 4, 4, 6, 6, 8, 8, 8, 10, 12, 16, 12, 17, 16, 18, 21, 20, 23, 23, 25, 27, 29, 34, 34, 35, 38,
    40, 43, 45, 48, 51, 53, 56, 59, 62, 65, 68,
  ],
  [
    1, 1, 2, 4, 4, 4, 5, 6, 8, 8, 11, 11, 16, 16, 18, 16, 19, 21, 25, 25, 25, 34, 30, 32, 35, 37, 40, 42, 45,
    48, 51, 54, 57, 60, 63, 66, 70, 74, 77, 81,
  ],
] as const;

const ALPHANUMERIC = '0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZ $%*+-./:';

interface Segment {
  mode: number;
  count: number;
  bits: number[];
  countBits: readonly [number, number, number];
}

/** Appends `value` as `length` bits, most significant first. */
function push(out: number[], value: number, length: number): void {
  for (let i = length - 1; i >= 0; i--) out.push((value >>> i) & 1);
}

/** `text` as one segment, in the densest mode that holds all of it. */
function segment(text: string): Segment {
  if (/^[0-9]*$/.test(text)) {
    const bits: number[] = [];
    for (let i = 0; i < text.length; i += 3) {
      const part = text.slice(i, i + 3);
      push(bits, Number(part), part.length * 3 + 1);
    }
    return { mode: 1, count: text.length, bits, countBits: [10, 12, 14] };
  }
  if ([...text].every((c) => ALPHANUMERIC.includes(c))) {
    const bits: number[] = [];
    for (let i = 0; i + 1 < text.length; i += 2) {
      push(
        bits,
        ALPHANUMERIC.indexOf(text[i] as string) * 45 + ALPHANUMERIC.indexOf(text[i + 1] as string),
        11,
      );
    }
    if (text.length % 2 === 1) push(bits, ALPHANUMERIC.indexOf(text.at(-1) as string), 6);
    return { mode: 2, count: text.length, bits, countBits: [9, 11, 13] };
  }
  const bytes = new TextEncoder().encode(text);
  const bits: number[] = [];
  for (const b of bytes) push(bits, b, 8);
  return { mode: 4, count: bytes.length, bits, countBits: [8, 16, 16] };
}

/** The modules that hold data and check codewords in a symbol of `version`. */
function rawModules(version: number): number {
  let n = (16 * version + 128) * version + 64;
  if (version >= 2) {
    const align = Math.floor(version / 7) + 2;
    n -= (25 * align - 10) * align - 55;
    if (version >= 7) n -= 36;
  }
  return n;
}

/** The data codewords a symbol of `version` holds at `level`. */
function dataCodewords(version: number, level: number): number {
  return (
    Math.floor(rawModules(version) / 8) -
    (ECC_PER_BLOCK[level]?.[version - 1] as number) * (BLOCKS[level]?.[version - 1] as number)
  );
}

/** The centres of the alignment patterns on each axis. */
function alignments(version: number): number[] {
  if (version === 1) return [];
  const count = Math.floor(version / 7) + 2;
  const step = version === 32 ? 26 : Math.floor((version * 4 + count * 2 + 1) / (count * 2 - 2)) * 2;
  const out = [6];
  for (let pos = version * 4 + 10; out.length < count; pos -= step) out.splice(1, 0, pos);
  return out;
}

/** The data codewords split in blocks, each followed by its check codewords, interleaved. */
function interleave(data: number[], version: number, level: number): number[] {
  const blocks = BLOCKS[level]?.[version - 1] as number;
  const ecc = ECC_PER_BLOCK[level]?.[version - 1] as number;
  const raw = Math.floor(rawModules(version) / 8);
  const short = blocks - (raw % blocks);
  const shortLength = Math.floor(raw / blocks);
  const all: number[][] = [];
  for (let i = 0, k = 0; i < blocks; i++) {
    const length = shortLength - ecc + (i < short ? 0 : 1);
    const part = data.slice(k, k + length);
    k += length;
    const check = reedSolomon(part, ecc, 0x11d, 0);
    if (i < short) part.push(0);
    all.push([...part, ...check]);
  }
  const out: number[] = [];
  for (let i = 0; i < (all[0] as number[]).length; i++) {
    all.forEach((block, j) => {
      if (i !== shortLength - ecc || j >= short) out.push(block[i] as number);
    });
  }
  return out;
}

class Symbol {
  readonly size: number;
  readonly dark: Uint8Array;
  readonly fixed: Uint8Array;

  constructor(readonly version: number) {
    this.size = version * 4 + 17;
    this.dark = new Uint8Array(this.size * this.size);
    this.fixed = new Uint8Array(this.size * this.size);
  }

  set(x: number, y: number, dark: boolean): void {
    this.dark[y * this.size + x] = dark ? 1 : 0;
    this.fixed[y * this.size + x] = 1;
  }

  functionPatterns(): void {
    const n = this.size;
    for (let i = 0; i < n; i++) {
      this.set(6, i, i % 2 === 0);
      this.set(i, 6, i % 2 === 0);
    }
    for (const [cx, cy] of [
      [3, 3],
      [n - 4, 3],
      [3, n - 4],
    ] as const) {
      for (let dy = -4; dy <= 4; dy++) {
        for (let dx = -4; dx <= 4; dx++) {
          const x = cx + dx;
          const y = cy + dy;
          const d = Math.max(Math.abs(dx), Math.abs(dy));
          if (x >= 0 && x < n && y >= 0 && y < n) this.set(x, y, d !== 2 && d !== 4);
        }
      }
    }
    const at = alignments(this.version);
    const last = at.length - 1;
    at.forEach((cx, i) =>
      at.forEach((cy, j) => {
        if ((i === 0 && j === 0) || (i === 0 && j === last) || (i === last && j === 0)) return;
        for (let dy = -2; dy <= 2; dy++) {
          for (let dx = -2; dx <= 2; dx++)
            this.set(cx + dx, cy + dy, Math.max(Math.abs(dx), Math.abs(dy)) !== 1);
        }
      }),
    );
    this.format(0, 0);
    if (this.version >= 7) {
      let rem = this.version;
      for (let i = 0; i < 12; i++) rem = (rem << 1) ^ ((rem >>> 11) * 0x1f25);
      const word = (this.version << 12) | rem;
      for (let i = 0; i < 18; i++) {
        const bit = ((word >>> i) & 1) === 1;
        const a = n - 11 + (i % 3);
        const b = Math.floor(i / 3);
        this.set(a, b, bit);
        this.set(b, a, bit);
      }
    }
  }

  format(level: number, mask: number): void {
    const data = (level << 3) | mask;
    let rem = data;
    for (let i = 0; i < 10; i++) rem = (rem << 1) ^ ((rem >>> 9) * 0x537);
    const word = ((data << 10) | rem) ^ 0x5412;
    const bit = (i: number) => ((word >>> i) & 1) === 1;
    const n = this.size;
    for (let i = 0; i <= 5; i++) this.set(8, i, bit(i));
    this.set(8, 7, bit(6));
    this.set(8, 8, bit(7));
    this.set(7, 8, bit(8));
    for (let i = 9; i < 15; i++) this.set(14 - i, 8, bit(i));
    for (let i = 0; i < 8; i++) this.set(n - 1 - i, 8, bit(i));
    for (let i = 8; i < 15; i++) this.set(8, n - 15 + i, bit(i));
    this.set(8, n - 8, true);
  }

  codewords(data: readonly number[]): void {
    const n = this.size;
    let i = 0;
    for (let right = n - 1; right >= 1; right -= 2) {
      if (right === 6) right = 5;
      for (let vert = 0; vert < n; vert++) {
        for (let j = 0; j < 2; j++) {
          const x = right - j;
          const up = ((right + 1) & 2) === 0;
          const y = up ? n - 1 - vert : vert;
          if (!this.fixed[y * n + x] && i < data.length * 8) {
            this.dark[y * n + x] = ((data[i >>> 3] as number) >>> (7 - (i & 7))) & 1;
            i++;
          }
        }
      }
    }
  }

  mask(k: number): void {
    const n = this.size;
    for (let y = 0; y < n; y++) {
      for (let x = 0; x < n; x++) {
        if (this.fixed[y * n + x]) continue;
        const flip = [
          (x + y) % 2 === 0,
          y % 2 === 0,
          x % 3 === 0,
          (x + y) % 3 === 0,
          (Math.floor(x / 3) + Math.floor(y / 2)) % 2 === 0,
          ((x * y) % 2) + ((x * y) % 3) === 0,
          (((x * y) % 2) + ((x * y) % 3)) % 2 === 0,
          (((x + y) % 2) + ((x * y) % 3)) % 2 === 0,
        ][k];
        if (flip) this.dark[y * n + x] = (this.dark[y * n + x] as number) ^ 1;
      }
    }
  }

  penalty(): number {
    const n = this.size;
    const at = (x: number, y: number) => this.dark[y * n + x] as number;
    let score = 0;
    const lines = (get: (i: number, j: number) => number) => {
      for (let i = 0; i < n; i++) {
        let run = 1;
        for (let j = 1; j <= n; j++) {
          if (j < n && get(i, j) === get(i, j - 1)) {
            run++;
            continue;
          }
          if (run >= 5) score += 3 + (run - 5);
          run = 1;
        }
        for (let j = 0; j + 10 < n + 4; j++) {
          const v = (k: number) => (j + k < 0 || j + k >= n ? 0 : get(i, j + k));
          const finder = [1, 0, 1, 1, 1, 0, 1];
          const fits = finder.every((b, k) => v(k) === b);
          if (fits && [-4, -3, -2, -1].every((k) => v(k) === 0)) score += 40;
          if (fits && [7, 8, 9, 10].every((k) => v(k) === 0)) score += 40;
        }
      }
    };
    lines((i, j) => at(j, i));
    lines((i, j) => at(i, j));
    for (let y = 0; y + 1 < n; y++) {
      for (let x = 0; x + 1 < n; x++) {
        const c = at(x, y);
        if (c === at(x + 1, y) && c === at(x, y + 1) && c === at(x + 1, y + 1)) score += 3;
      }
    }
    const dark = this.dark.reduce((a, b) => a + b, 0);
    const total = n * n;
    score += (Math.ceil(Math.abs(dark * 20 - total * 10) / total) - 1) * 10;
    return score;
  }
}

/**
 * `text` as a QR code at error correction `level`, in the smallest version that holds it, without
 * its quiet zone (4 modules on each side). Text that is all digits, or all of `0-9 A-Z $%*+-./:`
 * and space, takes fewer modules; other text is written as UTF-8.
 */
export function qrCode(text: string, level: QrLevel = 'M'): Modules {
  const { index, format } = LEVELS[level];
  const seg = segment(text);
  let version = 1;
  let used = 0;
  for (; ; version++) {
    if (version > 40) throw new Error(`the text is too long for a QR code at level ${level}`);
    const countBits = seg.countBits[version < 10 ? 0 : version < 27 ? 1 : 2];
    used = 4 + countBits + seg.bits.length;
    if (seg.count < 1 << countBits && used <= dataCodewords(version, index) * 8) break;
  }
  const capacity = dataCodewords(version, index) * 8;
  const bits: number[] = [];
  push(bits, seg.mode, 4);
  push(bits, seg.count, seg.countBits[version < 10 ? 0 : version < 27 ? 1 : 2]);
  bits.push(...seg.bits);
  push(bits, 0, Math.min(4, capacity - bits.length));
  push(bits, 0, (8 - (bits.length % 8)) % 8);
  const data: number[] = [];
  for (let i = 0; i < bits.length; i += 8) data.push(bits.slice(i, i + 8).reduce((a, b) => (a << 1) | b, 0));
  for (let pad = 0xec; data.length < capacity / 8; pad ^= 0xec ^ 0x11) data.push(pad);
  const symbol = new Symbol(version);
  symbol.functionPatterns();
  symbol.codewords(interleave(data, version, index));
  let best = 0;
  let lowest = Infinity;
  for (let k = 0; k < 8; k++) {
    symbol.mask(k);
    symbol.format(format, k);
    const score = symbol.penalty();
    if (score < lowest) {
      best = k;
      lowest = score;
    }
    symbol.mask(k);
  }
  symbol.mask(best);
  symbol.format(format, best);
  const out = grid(symbol.size, symbol.size);
  out.cells.set(symbol.dark);
  return out;
}
