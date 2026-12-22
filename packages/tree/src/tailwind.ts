import type { FlatStyle, Units } from '@inkoxide/style';
import { DEFAULT_SANS } from '@inkoxide/style/internal';

/**
 * What is used of `@inkoxide/tailwind`. Declared here, not imported, so that the published types
 * do not name a package that may not be installed.
 */
interface Tailwind {
  initTailwind(): Promise<void>;
  isTailwindReady(): boolean;
  tw(className: string, units?: ClassUnits): FlatStyle;
  UnsupportedUtilityError: abstract new (...args: never[]) => Error & { className: string };
}

/** What `em`, `vw` and `vh` in a class resolve against: `@inkoxide/tailwind`'s `TwUnits`. */
export interface ClassUnits {
  /** The inherited font size: `em` in `text-[…]`, and in other values unless the element sets one. */
  parentFontSize: number;
  /** The element's font size when its `style` sets it, which wins over the classes' own. */
  fontSize: number | undefined;
  page: Units['page'];
}

/** The loaded module, `null` when it is not installed, `undefined` before `loadTailwind`. */
let tailwind: Tailwind | null | undefined;

/**
 * Loads and starts `@inkoxide/tailwind` when it is installed, so that `className` works, and
 * resolves to whether it is. `renderToTree` and `@inkoxide/render` call it; call it once before
 * `renderTemplate`, which is synchronous, when templates use `className`. A theme set up with
 * `initTailwind` beforehand is kept.
 *
 * The `import()` is inside a `try` for the bundlers: webpack and Turbopack then leave a package
 * that is not installed to fail when it is imported, and not the build.
 */
export function loadTailwind(): Promise<boolean> {
  return loadWith(async () => {
    try {
      return await import('@inkoxide/tailwind');
    } catch (e) {
      return missing(e);
    }
  });
}

/** `loadTailwind` with the module from `load`, `null` when it is not installed. */
export async function loadWith(load: () => Promise<Tailwind | null>): Promise<boolean> {
  if (tailwind === undefined) tailwind = await load();
  await tailwind?.initTailwind();
  return tailwind != null;
}

/**
 * `null` when `e` says that `@inkoxide/tailwind` itself is not installed, as Node, webpack,
 * Turbopack and Vite say it; throws `e` otherwise (one of its own imports is missing, say).
 */
export function missing(e: unknown): null {
  const message = e instanceof Error ? e.message : '';
  if (/(?:Cannot find (?:package|module)|Could not resolve) ['"]@inkoxide\/tailwind['"]/.test(message)) {
    return null;
  }
  throw e;
}

/**
 * The style of `className`, or why there is none: the reason, to end "needs Tailwind: …". The
 * Tailwind error for an unsupported class is thrown, to report with the element.
 */
export function classStyle(className: string, units: ClassUnits): FlatStyle | string {
  if (tailwind === null) return 'install it with `npm install @inkoxide/tailwind`';
  if (!tailwind?.isTailwindReady()) {
    return 'call `await loadTailwind()` before `renderTemplate`, or use `renderToTree`';
  }
  return tailwind.tw(className, units);
}

/** Whether `e` is Tailwind's error for a class it cannot map. */
export function isUnsupportedClass(e: unknown): e is Error & { className: string } {
  return tailwind != null && e instanceof tailwind.UnsupportedUtilityError;
}

/** The font families of a document that sets none: the Tailwind theme's `font-sans`, if loaded. */
export function defaultFamily(): readonly string[] {
  return (tailwind?.isTailwindReady() && tailwind.tw('font-sans').fontFamily) || DEFAULT_SANS;
}
