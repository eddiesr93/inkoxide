import { dataMatrix } from './datamatrix.ts';
import { code128, ean13, upcA } from './linear.ts';
import type { Modules } from './matrix.ts';
import { pdf417 } from './pdf417.ts';
import { qrCode, type QrLevel } from './qr.ts';

export type { QrLevel } from './qr.ts';

/** The symbologies of `<Barcode>`. */
export type BarcodeType = 'code128' | 'ean13' | 'upca' | 'datamatrix' | 'pdf417';

/** A symbol ready to draw: its modules, its quiet zone and how its rows stretch. */
export interface BarcodeSymbol {
  modules: Modules;
  /** Light modules around it, on the left and right, and above and below. */
  quiet: [number, number];
  /** Modules a row is high. */
  rowHeight: number;
  /** Whether it stretches to its box (bars), or keeps its modules square (a grid). */
  stretch: boolean;
}

/** `value` as a QR code at `level`. */
export function qrSymbol(value: string, level: QrLevel): BarcodeSymbol {
  return { modules: qrCode(value, level), quiet: [4, 4], rowHeight: 1, stretch: false };
}

/** `value` as a symbol of `type`. */
export function barcodeSymbol(type: BarcodeType, value: string): BarcodeSymbol {
  switch (type) {
    case 'code128':
      return { modules: code128(value), quiet: [10, 0], rowHeight: 1, stretch: true };
    case 'ean13':
      return { modules: ean13(value), quiet: [11, 0], rowHeight: 1, stretch: true };
    case 'upca':
      return { modules: upcA(value), quiet: [9, 0], rowHeight: 1, stretch: true };
    case 'datamatrix':
      return { modules: dataMatrix(value), quiet: [1, 1], rowHeight: 1, stretch: false };
    case 'pdf417':
      return { modules: pdf417(value), quiet: [2, 2], rowHeight: 3, stretch: false };
    default:
      throw new Error(
        `type must be 'code128', 'ean13', 'upca', 'datamatrix' or 'pdf417', not ${JSON.stringify(type)}`,
      );
  }
}

/** The width over the height of `s` with its quiet zone, in modules. */
export function aspect(s: BarcodeSymbol): number {
  return (s.modules.width + 2 * s.quiet[0]) / (s.modules.height * s.rowHeight + 2 * s.quiet[1]);
}

/**
 * `s` as SVG markup `width` × `height` points: one path of its dark modules in `fill`, each run of
 * dark modules in a row one rectangle. Bars stretch to the box; a grid keeps square modules, centred.
 */
export function symbolSvg(s: BarcodeSymbol, width: number, height: number, fill: string): string {
  const { width: w, height: h, cells } = s.modules;
  const vw = w + 2 * s.quiet[0];
  const vh = h * s.rowHeight + 2 * s.quiet[1];
  let d = '';
  for (let y = 0; y < h; y++) {
    for (let x = 0; x < w;) {
      if (!cells[y * w + x]) {
        x++;
        continue;
      }
      let run = 1;
      while (x + run < w && cells[y * w + x + run]) run++;
      d += `M${x + s.quiet[0]} ${y * s.rowHeight + s.quiet[1]}h${run}v${s.rowHeight}h-${run}z`;
      x += run;
    }
  }
  const fit = s.stretch ? 'none' : 'xMidYMid meet';
  return (
    `<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${vw} ${vh}" ` +
    `preserveAspectRatio="${fit}" shape-rendering="crispEdges"><path fill="${fill}" d="${d}"/></svg>`
  );
}
