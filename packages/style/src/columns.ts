import { Reader } from './reader.ts';
import { splitTopLevel, type Units } from './values.ts';

/** How many columns, and how wide at least; `auto` where the other says. */
export interface Columns {
  columnCount: number | 'auto';
  columnWidth: number | 'auto';
}

/** The most columns a box takes. */
const MAX_COLUMNS = 100;

/**
 * Parses CSS `columns`: a count (`3`), the least width of a column (`'200pt'`), both or `auto`.
 * Lengths take `em`, `vw` and `vh` against `units`.
 */
export function parseColumns(prop: string, value: string, units?: Units): Columns {
  const r = new Reader(prop, units);
  const out: Columns = { columnCount: 'auto', columnWidth: 'auto' };
  const parts = splitTopLevel(value, ' ');
  if (parts.length < 1 || parts.length > 2) {
    throw r.error(`${prop}: ${value} (a number of columns, a width, or both)`);
  }
  for (const part of parts) {
    if (part === 'auto') continue;
    if (/^\d+$/.test(part)) {
      if (out.columnCount !== 'auto') throw r.error(`${prop}: ${value} (one number of columns)`);
      out.columnCount = r.integer(part, 1, MAX_COLUMNS);
    } else {
      if (out.columnWidth !== 'auto') throw r.error(`${prop}: ${value} (one width)`);
      const width = r.points(part);
      if (width <= 0) throw r.error(`${prop}: ${value} (a column is wider than 0)`);
      out.columnWidth = width;
    }
  }
  return out;
}

const BREAKS: Readonly<Record<string, 'auto' | 'page' | 'column'>> = {
  auto: 'auto',
  page: 'page',
  all: 'page',
  column: 'column',
};

/** Parses CSS `break-before` or `break-after`: `auto`, `page` (or `all`) or `column`. */
export function parseBreak(prop: string, value: string): 'auto' | 'page' | 'column' {
  const v = value.trim();
  if (!Object.hasOwn(BREAKS, v)) {
    throw new Reader(prop).error(`${prop}: ${value} (supported: auto, page, column)`);
  }
  return BREAKS[v] as 'auto' | 'page' | 'column';
}

/** Parses CSS `break-inside`: `avoid`, for pages and columns alike, or `auto`. */
export function parseBreakInside(prop: string, value: string): 'auto' | 'avoid' {
  const v = value.trim();
  if (v === 'auto') return v;
  if (/^avoid(?:-(?:page|column))?$/.test(v)) return 'avoid';
  throw new Reader(prop).error(`${prop}: ${value} (supported: auto, avoid)`);
}
