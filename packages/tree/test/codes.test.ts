/**
 * The barcode encoders, read back with an independent decoder: each symbol is drawn as pixels,
 * with its quiet zone, and must decode to the text it was made of.
 */
import {
  BarcodeFormat,
  BinaryBitmap,
  DecodeHintType,
  HybridBinarizer,
  MultiFormatReader,
  RGBLuminanceSource,
} from '@zxing/library';
import { describe, expect, it } from 'vitest';

import { dataMatrix } from '../src/codes/datamatrix.ts';
import { barcodeSymbol, qrSymbol, symbolSvg } from '../src/codes/index.ts';
import { code128, ean13, upcA } from '../src/codes/linear.ts';
import type { Modules } from '../src/codes/matrix.ts';
import { pdf417 } from '../src/codes/pdf417.ts';
import { qrCode } from '../src/codes/qr.ts';

/** `m` as grey pixels, `scale` per module and `rowHeight` modules per row, with `quiet` modules around. */
function pixels(m: Modules, scale: number, quiet: number, rowHeight = 1) {
  const width = (m.width + 2 * quiet) * scale;
  const height = (m.height * rowHeight + 2 * quiet) * scale;
  const out = new Uint8ClampedArray(width * height).fill(255);
  for (let y = 0; y < m.height * rowHeight * scale; y++) {
    const my = Math.floor(y / (rowHeight * scale));
    for (let x = 0; x < m.width * scale; x++) {
      if (m.cells[my * m.width + Math.floor(x / scale)])
        out[(y + quiet * scale) * width + x + quiet * scale] = 0;
    }
  }
  return { out, width, height };
}

function decode(
  m: Modules,
  format: BarcodeFormat,
  opts: { scale?: number; quiet?: number; rowHeight?: number } = {},
) {
  const { out, width, height } = pixels(m, opts.scale ?? 4, opts.quiet ?? 10, opts.rowHeight ?? 1);
  const source = new RGBLuminanceSource(out, width, height);
  const reader = new MultiFormatReader();
  const hints = new Map<DecodeHintType, unknown>([
    [DecodeHintType.POSSIBLE_FORMATS, [format]],
    [DecodeHintType.PURE_BARCODE, true],
    [DecodeHintType.TRY_HARDER, true],
  ]);
  return reader.decode(new BinaryBitmap(new HybridBinarizer(source)), hints).getText();
}

describe('QR codes', () => {
  it('read back as their text, in every mode, level and size', () => {
    const long = 'Inkoxide renders PDFs. '.repeat(60);
    for (const [text, level] of [
      ['0123456789', 'M'],
      ['HELLO WORLD $%*+-./:', 'Q'],
      ['https://inkoxide.dev/docs?q=qr&lang=ro', 'L'],
      ['Factură nr. 2026-0815 — total 9,70 €', 'H'],
      [long, 'L'],
      [long.slice(0, 300), 'H'],
    ] as const) {
      expect(decode(qrCode(text, level), BarcodeFormat.QR_CODE), `${text.slice(0, 20)} ${level}`).toBe(text);
    }
  });

  it('take the smallest version: 21 modules for a short text, 177 at most', () => {
    expect(qrCode('A').width).toBe(21);
    expect(qrCode('x'.repeat(2953), 'L').width).toBe(177);
    expect(() => qrCode('x'.repeat(2954), 'L')).toThrow('too long for a QR code at level L');
  });
});

describe('linear barcodes', () => {
  it('read Code 128 back in code sets A, B and C', () => {
    for (const text of ['Inkoxide-2026', '123456', '12345', 'INV 0815\t9.70', 'abc1234567xyz', '0']) {
      expect(decode(code128(text), BarcodeFormat.CODE_128, { rowHeight: 40 }), text).toBe(text);
    }
    expect(() => code128('é')).toThrow('ASCII only');
  });

  it('read EAN-13 and UPC-A back, with their check digit', () => {
    expect(decode(ean13('590123412345'), BarcodeFormat.EAN_13, { rowHeight: 40 })).toBe('5901234123457');
    expect(decode(ean13('4006381333931'), BarcodeFormat.EAN_13, { rowHeight: 40 })).toBe('4006381333931');
    expect(decode(upcA('03600029145'), BarcodeFormat.UPC_A, { rowHeight: 40 })).toBe('036000291452');
    expect(ean13('590123412345').width).toBe(95);
    expect(() => ean13('5901234123450')).toThrow('the check digit of 5901234123450 is 7, not 0');
  });
});

describe('Data Matrix', () => {
  it('reads back as its text, in every size up to 144 × 144', () => {
    const texts = ['A', '123456', 'Inkoxide', 'Café crème, 9,70 €'.replace('€', 'EUR')];
    for (const n of [20, 40, 60, 100, 150, 200, 260, 360, 450, 560, 680, 800, 1000, 1300, 1550]) {
      texts.push('Ab1-'.repeat(Math.ceil(n / 4)).slice(0, n));
    }
    texts.push('0123456789'.repeat(311).slice(0, 3116));
    const sizes = new Set<number>();
    for (const text of texts) {
      const m = dataMatrix(text);
      sizes.add(m.width);
      let got: string;
      try {
        got = decode(m, BarcodeFormat.DATA_MATRIX);
      } catch (e) {
        got = `failed: ${String(e)}`;
      }
      expect(got, `${text.length} chars, ${m.width} modules`).toBe(text);
    }
    expect([...sizes].sort((a, b) => a - b)).toContain(144);
    expect(dataMatrix('A').width).toBe(10);
    expect(() => dataMatrix('x'.repeat(1559))).toThrow('too long for a Data Matrix');
  });
});

describe('PDF417', () => {
  it('reads back as its text, in text and byte compaction, short and long', () => {
    for (const text of [
      'Inkoxide',
      'INVOICE 2026-0815: total $9.70 (paid) #42 & more; see <https://inkoxide.dev/?q=a|b>!',
      'mixed CASE text with 1234567890 digits\tand\ttabs\r\n',
      'Café crème à 9,70 €'.replace('€', 'EUR'),
      'Lorem ipsum dolor sit amet, consectetur adipiscing elit. '.repeat(18),
      'é'.repeat(700),
    ]) {
      let got: string;
      try {
        got = decode(pdf417(text), BarcodeFormat.PDF_417, { scale: 2, rowHeight: 3 });
      } catch (e) {
        got = `failed: ${String(e)}`;
      }
      expect(got, `${text.length} chars`).toBe(text);
    }
    expect(() => pdf417('ж')).toThrow('Latin-1 text only');
  });
});

describe('the drawing', () => {
  it('draws each dark module once, in rows of runs, inside the quiet zone', () => {
    for (const s of [
      qrSymbol('https://inkoxide.dev', 'Q'),
      barcodeSymbol('pdf417', 'Inkoxide'),
      barcodeSymbol('code128', 'A1'),
    ]) {
      const svg = symbolSvg(s, 100, 50, 'rgba(0,0,0,1)');
      const { width: w, height: h, cells } = s.modules;
      const drawn = new Uint8Array(w * h);
      for (const [, x, y, run] of svg.matchAll(/M(\d+) (\d+)h(\d+)v/g)) {
        for (let i = 0; i < Number(run); i++) {
          const at = ((Number(y) - s.quiet[1]) / s.rowHeight) * w + Number(x) - s.quiet[0] + i;
          drawn[at] = (drawn[at] ?? 0) + 1;
        }
      }
      expect(drawn).toEqual(cells);
      expect(svg).toContain(`viewBox="0 0 ${w + 2 * s.quiet[0]} ${h * s.rowHeight + 2 * s.quiet[1]}"`);
    }
    expect(symbolSvg(barcodeSymbol('ean13', '590123412345'), 100, 50, 'red')).toContain(
      'preserveAspectRatio="none"',
    );
    expect(symbolSvg(barcodeSymbol('datamatrix', 'x'), 50, 50, 'red')).toContain(
      'preserveAspectRatio="xMidYMid meet"',
    );
  });
});
