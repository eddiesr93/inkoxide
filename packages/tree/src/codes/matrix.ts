/** A barcode as dark and light modules: `width` × `height`, row by row, 1 for dark. */
export interface Modules {
  width: number;
  height: number;
  cells: Uint8Array;
}

/** A light grid of `width` × `height` modules. */
export function grid(width: number, height: number): Modules {
  return { width, height, cells: new Uint8Array(width * height) };
}

/** One row of modules from bar and space widths, starting with a bar. */
export function row(widths: readonly number[]): Modules {
  const width = widths.reduce((a, b) => a + b, 0);
  const out = grid(width, 1);
  let x = 0;
  widths.forEach((w, i) => {
    if (i % 2 === 0) out.cells.fill(1, x, x + w);
    x += w;
  });
  return out;
}

/** One row of modules from a string of `1` (dark) and `0` (light). */
export function bits(pattern: string): Modules {
  const out = grid(pattern.length, 1);
  for (let i = 0; i < pattern.length; i++) out.cells[i] = pattern[i] === '1' ? 1 : 0;
  return out;
}

/** The text's bytes in Latin-1, or undefined when a character is outside it. */
export function latin1(text: string): number[] | undefined {
  const out: number[] = [];
  for (const ch of text) {
    const c = ch.codePointAt(0) as number;
    if (c > 255) return undefined;
    out.push(c);
  }
  return out;
}

/** Products in GF(2^8) with the reducing polynomial `poly`. */
export function gfMultiply(poly: number): (x: number, y: number) => number {
  return (x, y) => {
    let z = 0;
    for (let i = 7; i >= 0; i--) {
      z = (z << 1) ^ ((z >>> 7) * poly);
      z ^= ((y >>> i) & 1) * x;
    }
    return z & 0xff;
  };
}

/**
 * The Reed-Solomon check codewords of `data` in GF(2^8): `degree` of them, for the generator whose
 * roots are α^first … α^(first + degree − 1), α = 2.
 */
export function reedSolomon(data: readonly number[], degree: number, poly: number, first: number): number[] {
  const mul = gfMultiply(poly);
  let root = 1;
  for (let i = 0; i < first; i++) root = mul(root, 2);
  const divisor = Array.from({ length: degree }, () => 0);
  divisor[degree - 1] = 1;
  for (let i = 0; i < degree; i++) {
    for (let j = 0; j < degree; j++) {
      divisor[j] = mul(divisor[j] as number, root);
      if (j + 1 < degree) divisor[j] = (divisor[j] as number) ^ (divisor[j + 1] as number);
    }
    root = mul(root, 2);
  }
  const out = Array.from({ length: degree }, () => 0);
  for (const b of data) {
    const factor = b ^ (out.shift() as number);
    out.push(0);
    for (let i = 0; i < degree; i++) out[i] = (out[i] as number) ^ mul(divisor[i] as number, factor);
  }
  return out;
}
