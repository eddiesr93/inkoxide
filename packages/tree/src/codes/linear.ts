import { bits, type Modules, row } from './matrix.ts';

const CODE_128 = (
  '212222 222122 222221 121223 121322 131222 122213 122312 132212 221213 221312 231212 112232 ' +
  '122132 122231 113222 123122 123221 223211 221132 221231 213212 223112 312131 311222 321122 ' +
  '321221 312212 322112 322211 212123 212321 232121 111323 131123 131321 112313 132113 132311 ' +
  '211313 231113 231311 112133 112331 132131 113123 113321 133121 313121 211331 231131 213113 ' +
  '213311 213131 311123 311321 331121 312113 312311 332111 314111 221411 431111 111224 111422 ' +
  '121124 121421 141122 141221 112214 112412 122114 122411 142112 142211 241211 221114 413111 ' +
  '241112 134111 111242 121142 121241 114212 124112 124211 411212 421112 421211 212141 214121 ' +
  '412121 111143 111341 131141 114113 114311 411113 411311 113141 114131 311141 411131 211412 ' +
  '211214 211232 2331112'
).split(' ');

const START = { A: 103, B: 104, C: 105 } as const;
const SWITCH = { A: 101, B: 100, C: 99 } as const;

type CodeSet = keyof typeof START;

/**
 * `text` as Code 128: ASCII only, in code set C for runs of digits and A or B for the rest,
 * without its quiet zone (10 modules on each side).
 */
export function code128(text: string): Modules {
  const codes = [...text].map((c) => c.codePointAt(0) as number);
  if (codes.length === 0) throw new Error('Code 128 needs at least one character');
  const bad = codes.find((c) => c > 127);
  if (bad !== undefined)
    throw new Error(`Code 128 takes ASCII only, not ${JSON.stringify(String.fromCodePoint(bad))}`);
  const values: number[] = [];
  let set: CodeSet | undefined;
  const enter = (next: CodeSet) => {
    if (set === next) return;
    values.push(set === undefined ? START[next] : SWITCH[next]);
    set = next;
  };
  const digits = (from: number) => {
    let n = 0;
    while (from + n < codes.length && (codes[from + n] as number) >= 48 && (codes[from + n] as number) <= 57)
      n++;
    return n;
  };
  for (let i = 0; i < codes.length;) {
    const run = digits(i);
    if (
      (set === 'C' && run >= 2) ||
      (run >= 4 && run % 2 === 0) ||
      (run >= 4 && set === undefined && run === codes.length)
    ) {
      enter('C');
      values.push(Number(text.slice(i, i + 2)));
      i += 2;
      continue;
    }
    const c = codes[i] as number;
    if (c < 32) enter('A');
    else if (c >= 96) enter('B');
    else if (set !== 'A' && set !== 'B') enter('B');
    values.push(set === 'A' ? (c < 32 ? c + 64 : c - 32) : c - 32);
    i++;
  }
  const check = values.reduce((sum, v, i) => sum + v * Math.max(i, 1), 0) % 103;
  const widths = [...values, check, 106].flatMap((v) => [...(CODE_128[v] as string)].map(Number));
  return row(widths);
}

const L_CODES = [
  '0001101',
  '0011001',
  '0010011',
  '0111101',
  '0100011',
  '0110001',
  '0101111',
  '0111011',
  '0110111',
  '0001011',
];
const PARITY = [
  'LLLLLL',
  'LLGLGG',
  'LLGGLG',
  'LLGGGL',
  'LGLLGG',
  'LGGLLG',
  'LGGGLL',
  'LGLGLG',
  'LGLGGL',
  'LGGLGL',
];

const invert = (s: string) => [...s].map((b) => (b === '1' ? '0' : '1')).join('');

/** The check digit of the first 12 digits of an EAN-13. */
function checkDigit(digits: string): number {
  const sum = [...digits].reduce((a, d, i) => a + Number(d) * (i % 2 === 0 ? 1 : 3), 0);
  return (10 - (sum % 10)) % 10;
}

/**
 * An EAN-13 of 12 digits (the check digit is added) or 13 (the last must be the check digit),
 * without its quiet zone (11 modules before, 7 after).
 */
export function ean13(value: string): Modules {
  if (!/^\d{12,13}$/.test(value))
    throw new Error(`an EAN-13 is 12 or 13 digits, not ${JSON.stringify(value)}`);
  const check = checkDigit(value.slice(0, 12));
  if (value.length === 13 && Number(value[12]) !== check) {
    throw new Error(`the check digit of ${value} is ${check}, not ${value[12]}`);
  }
  const digits = [...value.slice(0, 12), String(check)].map(Number);
  const parity = PARITY[digits[0] as number] as string;
  let out = '101';
  for (let i = 1; i <= 6; i++) {
    const l = L_CODES[digits[i] as number] as string;
    out += parity[i - 1] === 'L' ? l : [...invert(l)].reverse().join('');
  }
  out += '01010';
  for (let i = 7; i <= 12; i++) out += invert(L_CODES[digits[i] as number] as string);
  return bits(out + '101');
}

/** A UPC-A of 11 digits (the check digit is added) or 12: an EAN-13 that starts with 0. */
export function upcA(value: string): Modules {
  if (!/^\d{11,12}$/.test(value)) throw new Error(`a UPC-A is 11 or 12 digits, not ${JSON.stringify(value)}`);
  return ean13(`0${value}`);
}
