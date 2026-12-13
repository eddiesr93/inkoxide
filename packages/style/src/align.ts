import { RUN_ALIGNS } from './types.ts';

/** `verticalAlign`'s keywords: a cell's, then a run's, then those that place an image in a line. */
export const VERTICAL_ALIGNS = ['top', 'middle', 'bottom', ...RUN_ALIGNS, 'text-top', 'text-bottom'] as const;
/** A `verticalAlign` keyword. */
export type VerticalAlignKeyword = (typeof VERTICAL_ALIGNS)[number];

/** A `verticalAlign` keyword; undefined for any other value. */
export function verticalAlignKeyword(value: string): VerticalAlignKeyword | undefined {
  return (VERTICAL_ALIGNS as readonly string[]).includes(value) ? (value as VerticalAlignKeyword) : undefined;
}
