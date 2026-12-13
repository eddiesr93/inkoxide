import { grid, latin1, type Modules, reedSolomon } from './matrix.ts';

interface Size {
  size: number;
  data: number;
  ecc: number;
  regions: number;
  blocks: number;
}

/** The square ECC 200 symbols: modules a side, data and check codewords, regions a side, blocks. */
const SIZES: readonly Size[] = (
  [
    [10, 3, 5, 1, 1],
    [12, 5, 7, 1, 1],
    [14, 8, 10, 1, 1],
    [16, 12, 12, 1, 1],
    [18, 18, 14, 1, 1],
    [20, 22, 18, 1, 1],
    [22, 30, 20, 1, 1],
    [24, 36, 24, 1, 1],
    [26, 44, 28, 1, 1],
    [32, 62, 36, 2, 1],
    [36, 86, 42, 2, 1],
    [40, 114, 48, 2, 1],
    [44, 144, 56, 2, 1],
    [48, 174, 68, 2, 1],
    [52, 204, 84, 2, 2],
    [64, 280, 112, 4, 2],
    [72, 368, 144, 4, 4],
    [80, 456, 192, 4, 4],
    [88, 576, 224, 4, 4],
    [96, 696, 272, 4, 4],
    [104, 816, 336, 4, 6],
    [120, 1050, 408, 6, 6],
    [132, 1304, 496, 6, 8],
    [144, 1558, 620, 6, 10],
  ] as const
).map(([size, data, ecc, regions, blocks]) => ({ size, data, ecc, regions, blocks }));

/** The text in ASCII encodation: two digits to a codeword, Latin-1 above 127 behind an upper shift. */
function encode(text: string): number[] {
  const bytes = latin1(text);
  if (bytes === undefined) throw new Error('a Data Matrix takes Latin-1 text only');
  const out: number[] = [];
  for (let i = 0; i < bytes.length; i++) {
    const c = bytes[i] as number;
    const next = bytes[i + 1];
    if (c >= 48 && c <= 57 && next !== undefined && next >= 48 && next <= 57) {
      out.push(130 + (c - 48) * 10 + (next - 48));
      i++;
    } else if (c > 127) {
      out.push(235, c - 127);
    } else {
      out.push(c + 1);
    }
  }
  return out;
}

/** The codewords with their padding, check codewords and the blocks interleaved. */
function codewords(data: number[], s: Size): number[] {
  const padded = [...data];
  if (padded.length < s.data) padded.push(129);
  while (padded.length < s.data) {
    const r = ((149 * (padded.length + 1)) % 253) + 1;
    padded.push(129 + r > 254 ? 129 + r - 254 : 129 + r);
  }
  const eccPer = s.ecc / s.blocks;
  const out = Array.from({ length: s.data + s.ecc }, () => 0);
  const shift = s.size === 144 ? 2 : 0;
  for (let b = 0; b < s.blocks; b++) {
    const block: number[] = [];
    for (let i = b; i < s.data; i += s.blocks) block.push(padded[i] as number);
    const at = (b + shift) % s.blocks;
    reedSolomon(block, eccPer, 0x12d, 1).forEach((cw, i) => {
      out[s.data + at + i * s.blocks] = cw;
    });
  }
  padded.forEach((cw, i) => {
    out[i] = cw;
  });
  return out;
}

/** Where each bit of each codeword goes in the mapping matrix, by the ECC 200 placement. */
function placement(nrow: number, ncol: number): Int32Array {
  const at = new Int32Array(nrow * ncol);
  const module = (row: number, col: number, chr: number, bit: number) => {
    if (row < 0) {
      row += nrow;
      col += 4 - ((nrow + 4) % 8);
    }
    if (col < 0) {
      col += ncol;
      row += 4 - ((ncol + 4) % 8);
    }
    at[row * ncol + col] = 10 * chr + bit;
  };
  const utah = (row: number, col: number, chr: number) => {
    module(row - 2, col - 2, chr, 1);
    module(row - 2, col - 1, chr, 2);
    module(row - 1, col - 2, chr, 3);
    module(row - 1, col - 1, chr, 4);
    module(row - 1, col, chr, 5);
    module(row, col - 2, chr, 6);
    module(row, col - 1, chr, 7);
    module(row, col, chr, 8);
  };
  const corner = (chr: number, spots: readonly (readonly [number, number])[]) =>
    spots.forEach(([r, c], i) => module(r, c, chr, i + 1));
  let chr = 1;
  let row = 4;
  let col = 0;
  do {
    if (row === nrow && col === 0) {
      corner(chr++, [
        [nrow - 1, 0],
        [nrow - 1, 1],
        [nrow - 1, 2],
        [0, ncol - 2],
        [0, ncol - 1],
        [1, ncol - 1],
        [2, ncol - 1],
        [3, ncol - 1],
      ]);
    }
    if (row === nrow - 2 && col === 0 && ncol % 4 !== 0) {
      corner(chr++, [
        [nrow - 3, 0],
        [nrow - 2, 0],
        [nrow - 1, 0],
        [0, ncol - 4],
        [0, ncol - 3],
        [0, ncol - 2],
        [0, ncol - 1],
        [1, ncol - 1],
      ]);
    }
    if (row === nrow - 2 && col === 0 && ncol % 8 === 4) {
      corner(chr++, [
        [nrow - 3, 0],
        [nrow - 2, 0],
        [nrow - 1, 0],
        [0, ncol - 2],
        [0, ncol - 1],
        [1, ncol - 1],
        [2, ncol - 1],
        [3, ncol - 1],
      ]);
    }
    if (row === nrow + 4 && col === 2 && ncol % 8 === 0) {
      corner(chr++, [
        [nrow - 1, 0],
        [nrow - 1, ncol - 1],
        [0, ncol - 3],
        [0, ncol - 2],
        [0, ncol - 1],
        [1, ncol - 3],
        [1, ncol - 2],
        [1, ncol - 1],
      ]);
    }
    do {
      if (row < nrow && col >= 0 && at[row * ncol + col] === 0) utah(row, col, chr++);
      row -= 2;
      col += 2;
    } while (row >= 0 && col < ncol);
    row += 1;
    col += 3;
    do {
      if (row >= 0 && col < ncol && at[row * ncol + col] === 0) utah(row, col, chr++);
      row += 2;
      col -= 2;
    } while (row < nrow && col >= 0);
    row += 3;
    col += 1;
  } while (row < nrow || col < ncol);
  if (at[nrow * ncol - 1] === 0) {
    at[nrow * ncol - 1] = 1;
    at[(nrow - 1) * ncol - 2] = 1;
  }
  return at;
}

/** `text` (Latin-1) as a square ECC 200 Data Matrix, the smallest that holds it, without its quiet zone. */
export function dataMatrix(text: string): Modules {
  const data = encode(text);
  const s = SIZES.find((x) => x.data >= data.length);
  if (!s) throw new Error('the text is too long for a Data Matrix');
  const cws = codewords(data, s);
  const region = s.size / s.regions - 2;
  const n = region * s.regions;
  const map = placement(n, n);
  const out = grid(s.size, s.size);
  const set = (x: number, y: number) => {
    out.cells[y * s.size + x] = 1;
  };
  for (let ry = 0; ry < s.regions; ry++) {
    for (let rx = 0; rx < s.regions; rx++) {
      const x0 = rx * (region + 2);
      const y0 = ry * (region + 2);
      for (let i = 0; i < region + 2; i++) {
        set(x0, y0 + i);
        set(x0 + i, y0 + region + 1);
        if (i % 2 === 0) set(x0 + i, y0);
        if (i % 2 === 1) set(x0 + region + 1, y0 + i);
      }
    }
  }
  for (let row = 0; row < n; row++) {
    for (let col = 0; col < n; col++) {
      const v = map[row * n + col] as number;
      const dark = v === 1 || (v >= 10 && ((cws[Math.floor(v / 10) - 1] as number) >> (8 - (v % 10))) & 1);
      if (dark) set(1 + col + 2 * Math.floor(col / region), 1 + row + 2 * Math.floor(row / region));
    }
  }
  return out;
}
