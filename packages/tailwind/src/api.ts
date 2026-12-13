import { DEFAULT_THEME_CSS, TailwindCompiler as Compiler } from './compile.ts';
import { initSource, type TailwindOptions } from './tw.ts';

export * from './exports.ts';

/**
 * Loads Tailwind's design system once per process. Safe to call repeatedly. A call without `css`
 * or `base` keeps the theme loaded or being loaded, so it can run alongside one that sets a theme.
 */
export async function initTailwind(opts: TailwindOptions = {}): Promise<void> {
  const themed = opts.css !== undefined || opts.base !== undefined;
  await initSource(opts, () => Compiler.load(opts.css ?? DEFAULT_THEME_CSS, opts.base), themed);
}
