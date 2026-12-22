import { describe, expect, it } from 'vitest';

import { parseColumns } from '../src/index.ts';
import { parseBreak, parseBreakInside } from '../src/internal.ts';

describe('parseColumns', () => {
  it('reads a count, a width or both, in any order', () => {
    expect(parseColumns('columns', '3')).toEqual({ columnCount: 3, columnWidth: 'auto' });
    expect(parseColumns('columns', '100pt')).toEqual({ columnCount: 'auto', columnWidth: 100 });
    expect(parseColumns('columns', '100pt 3')).toEqual({ columnCount: 3, columnWidth: 100 });
    expect(parseColumns('columns', 'auto 3')).toEqual({ columnCount: 3, columnWidth: 'auto' });
    expect(parseColumns('columns', 'auto')).toEqual({ columnCount: 'auto', columnWidth: 'auto' });
    const units = { em: 10, page: { width: 500, height: 500 } };
    expect(parseColumns('columns', '20em', units)).toEqual({ columnCount: 'auto', columnWidth: 200 });
  });

  it.each(['', '0', '101', '2 3', '1pt 2pt', '0pt', '-1pt', '2 1pt auto', '50%', 'two'])(
    'rejects "%s"',
    (v) => {
      expect(() => parseColumns('columns', v)).toThrow('columns: ');
    },
  );
});

describe('parseBreak', () => {
  it('reads the CSS keywords a PDF has a use for', () => {
    expect(['auto', 'page', 'all', 'column'].map((v) => parseBreak('break-before', v))).toEqual([
      'auto',
      'page',
      'page',
      'column',
    ]);
    expect(['auto', 'avoid', 'avoid-page', 'avoid-column'].map((v) => parseBreakInside('p', v))).toEqual([
      'auto',
      'avoid',
      'avoid',
      'avoid',
    ]);
    expect(() => parseBreak('break-before', 'left')).toThrow('supported: auto, page, column');
    expect(() => parseBreakInside('break-inside', 'page')).toThrow('supported: auto, avoid');
  });
});
