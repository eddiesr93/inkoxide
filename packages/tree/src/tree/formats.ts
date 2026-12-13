import type { FieldFormat } from '@inkoxide/schema';

import type { TextFormat } from '../components/index.ts';
import type { Fail } from '../errors.ts';

/** A `TextField`'s format. */
export function textFieldFormat(f: TextFormat, fail: Fail): FieldFormat {
  if (typeof f !== 'object' || f === null || Array.isArray(f)) {
    fail("<TextField format> is an object, as format={{ type: 'number', decimals: 2 }}.", {
      kind: 'props',
    });
  }
  for (const [was, is] of RENAMED) {
    if ((f as unknown as Record<string, unknown>)[was] !== undefined) {
      fail(`<TextField format> takes ${is}, not ${was}, since 2.0.`, { kind: 'props' });
    }
  }
  if ((f.type as string) === 'zip4') {
    fail("<TextField format> takes type: 'zipPlus4', not 'zip4', since 2.0.", { kind: 'props' });
  }
  const out: FieldFormat = { type: f.type };
  for (const k of KEYS) {
    if (f[k] !== undefined) (out as unknown as Record<string, unknown>)[k] = f[k];
  }
  return out;
}

/** The keys a format carries over as they are. */
const KEYS = ['decimals', 'separators', 'negative', 'currency', 'currencyBefore', 'pattern'] as const;

/** The other names before 2.0 and the keys that replaced them. */
const RENAMED = [
  ['nDec', 'decimals'],
  ['sepComma', 'separators'],
  ['negStyle', 'negative'],
  ['currencyPrepend', 'currencyBefore'],
  ['param', 'pattern'],
] as const;
