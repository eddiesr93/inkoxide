import { converter, interpolateWithPremultipliedAlpha } from 'culori';

import { parseOrigin, Reader } from './reader.ts';
import type { BoxShadow, Color, ColorValue, Gradient, GradientStop } from './types.ts';
import { NUMBER_SOURCE, round, splitTopLevel, type Units } from './values.ts';

/** The most shadows a box takes. */
const MAX_SHADOWS = 16;

const LENGTH = new RegExp(`^(?:${NUMBER_SOURCE}(?:[a-z%]*)$|-?calc\\()`, 'i');

/**
 * Parses CSS `box-shadow`: layers of 2 to 4 lengths, a colour (by default `currentColor`) and
 * `inset`. Lengths take `em`, `vw` and `vh` against `units`. Layers that draw nothing are left
 * out; undefined when none is left, as with `none`.
 */
export function parseBoxShadow(prop: string, value: string, units?: Units): BoxShadow[] | undefined {
  if (value.trim() === 'none') return undefined;
  const r = new Reader(prop, units);
  const out: BoxShadow[] = [];
  for (const layer of splitTopLevel(value)) {
    const lengths: number[] = [];
    let color: ColorValue | undefined;
    let inset = false;
    for (const part of splitTopLevel(layer, ' ')) {
      if (part.toLowerCase() === 'inset') inset = true;
      else if (LENGTH.test(part)) lengths.push(r.points(part));
      else if (color === undefined) color = r.color(part);
      else throw r.error(`${prop}: ${layer} (one colour a shadow)`);
    }
    if (lengths.length < 2 || lengths.length > 4) {
      throw r.error(`${prop}: ${layer} (a shadow is x y [blur [spread]] and a colour)`);
    }
    const [x = 0, y = 0, blur = 0, spread = 0] = lengths;
    if (blur < 0) throw r.error(`${prop}: ${layer} (a blur cannot be negative)`);
    color ??= 'currentColor';
    if (color !== 'currentColor' && color[3] === 0) continue;
    if (x === 0 && y === 0 && blur === 0 && (spread === 0 || (spread < 0 && !inset))) continue;
    out.push({
      ...(x !== 0 && { x }),
      ...(y !== 0 && { y }),
      ...(blur !== 0 && { blur }),
      ...(spread !== 0 && { spread }),
      color,
      ...(inset && { inset }),
    });
  }
  if (out.length > MAX_SHADOWS) throw r.error(`${prop}: ${value} (at most ${MAX_SHADOWS} shadows)`);
  return out.length > 0 ? out : undefined;
}

const SIDE_ANGLE: Readonly<Record<string, number>> = { top: 0, right: 90, bottom: 180, left: 270 };

/** The CSS colour spaces a gradient may go through, as culori names them. */
const SPACES = {
  srgb: 'rgb',
  'srgb-linear': 'lrgb',
  oklab: 'oklab',
  oklch: 'oklch',
  lab: 'lab',
  lch: 'lch',
  hsl: 'hsl',
  hwb: 'hwb',
} as const;

type Space = keyof typeof SPACES;

/** Between two colours in another space than sRGB, how many steps stand in for the curve. */
const STEPS = 8;

/**
 * Parses CSS `background-image` with one `linear-gradient()` or `radial-gradient()` (an ellipse or
 * a circle to the farthest corner). PDF blends colours in sRGB, so for another space (`in oklab`)
 * stops in between follow the curve. Undefined for `none`.
 */
export function parseGradient(prop: string, value: string, units?: Units): Gradient | undefined {
  const v = value.trim();
  if (v === 'none') return undefined;
  const r = new Reader(prop, units);
  if (splitTopLevel(v).length > 1) throw r.error(`${prop}: ${value} (one gradient an element)`);
  const m = /^([a-z-]+)\(([\s\S]*)\)$/i.exec(v);
  const name = m?.[1]?.toLowerCase();
  if (name === 'url' || name === 'image-set') {
    throw r.error(`${prop}: ${name}() (use <ImageBackground> for an image behind an element)`);
  }
  if (name !== 'linear-gradient' && name !== 'radial-gradient') {
    throw r.error(`${prop}: ${name ?? v} (supported: linear-gradient() and radial-gradient())`);
  }
  const parts = splitTopLevel(m?.[2] ?? '');
  const head = splitTopLevel(parts[0] ?? '', ' ');
  const setup = isSetup(head) ? head : [];
  const stops = readStops(r, setup.length > 0 ? parts.slice(1) : parts, value);

  let space: Space = 'srgb';
  const at = setup.indexOf('in');
  if (at >= 0) {
    const named = setup[at + 1] ?? '';
    if (!Object.hasOwn(SPACES, named)) {
      throw r.error(`${prop}: in ${named} (supported: ${Object.keys(SPACES).join(', ')})`);
    }
    space = named as Space;
    const [arc, hue] = setup.slice(at + 2);
    const arcs = hue === 'hue';
    if (arcs && arc !== 'shorter') throw r.error(`${prop}: ${arc} hue (only the shorter arc is supported)`);
    setup.splice(at, arcs ? 4 : 2);
  }
  const blended = blend(stops, space);
  return name === 'linear-gradient'
    ? { linear: { ...direction(r, setup, value), stops: blended } }
    : { radial: { ...circle(r, setup, value, units), stops: blended } };
}

/** Whether the first part of a gradient says how it runs, rather than being its first colour. */
function isSetup(words: readonly string[]): boolean {
  return /^(?:to|in|at|circle|ellipse|closest-side|closest-corner|farthest-side|farthest-corner|calc\(.*|[-+.\d].*)$/i.test(
    words[0] ?? '',
  );
}

function direction(r: Reader, setup: readonly string[], value: string): { angle?: number; to?: Corner } {
  const [first, ...rest] = setup;
  if (first === undefined) return {};
  if (first !== 'to') {
    if (rest.length > 0) throw r.error(`${r.prop}: ${value}`);
    return { angle: r.angle(first) };
  }
  const [a = '', b] = rest;
  if (rest.length === 1 && Object.hasOwn(SIDE_ANGLE, a)) return { angle: SIDE_ANGLE[a] as number };
  const [y, x] = a === 'top' || a === 'bottom' ? [a, b] : [b, a];
  if (rest.length === 2 && (y === 'top' || y === 'bottom') && (x === 'left' || x === 'right')) {
    return { to: `${y}-${x}` };
  }
  throw r.error(`${r.prop}: ${value} (a direction is an angle, or to a side or a corner)`);
}

type Corner = `${'top' | 'bottom'}-${'left' | 'right'}`;

function circle(
  r: Reader,
  setup: readonly string[],
  value: string,
  units: Units | undefined,
): Omit<Extract<Gradient, { radial: unknown }>['radial'], 'stops'> {
  const at = setup.indexOf('at');
  const words = (at < 0 ? setup : setup.slice(0, at)).filter((w) => w !== 'farthest-corner');
  const [shape] = words;
  if (words.length > 1 || (shape !== undefined && shape !== 'circle' && shape !== 'ellipse')) {
    throw r.error(
      `${r.prop}: ${value} (a radial gradient is a circle or an ellipse to the farthest-corner; other sizes are not supported)`,
    );
  }
  return {
    ...(shape === 'circle' && { shape }),
    ...(at >= 0 && { at: parseOrigin(r.prop, setup.slice(at + 1).join(' '), units) }),
  };
}

function readStops(r: Reader, parts: readonly string[], value: string): GradientStop[] {
  const stops: GradientStop[] = [];
  for (const part of parts) {
    const words = splitTopLevel(part, ' ');
    const [color = '', ...places] = words;
    if (LENGTH.test(color)) throw r.error(`${r.prop}: ${part} (a hint between two colours is not supported)`);
    if (places.length > 2) throw r.error(`${r.prop}: ${part} (a colour has one or two places)`);
    const c = r.color(color);
    if (places.length === 0) stops.push({ color: c });
    for (const p of places) stops.push({ color: c, offset: offset(r, p) });
  }
  if (stops.length < 2) throw r.error(`${r.prop}: ${value} (a gradient has two colours or more)`);
  return stops;
}

function offset(r: Reader, v: string): number {
  const l = r.lenPercent(v);
  if (l === 0) return 0;
  const n = typeof l === 'string' ? round(Number.parseFloat(l) / 100) : undefined;
  if (n === undefined || n < 0 || n > 1) {
    throw r.error(`${r.prop}: ${v} (the place of a colour is a percentage from 0% to 100%)`);
  }
  return n;
}

/** `stops` with, between two that differ, those that follow the curve of `space`. */
function blend(stops: GradientStop[], space: Space): GradientStop[] {
  if (space === 'srgb') return stops;
  const at = places(stops);
  const out: GradientStop[] = [];
  const toRgb = converter('rgb');
  for (const [i, s] of stops.entries()) {
    out.push({ color: s.color, offset: at[i] as number });
    const next = stops[i + 1];
    const [from, to] = [at[i] as number, at[i + 1] as number];
    if (!next || to <= from || !differ(s.color, next.color)) continue;
    const curve = interpolateWithPremultipliedAlpha([culori(s.color), culori(next.color)], SPACES[space]);
    for (let k = 1; k < STEPS; k++) {
      const c = toRgb(curve(k / STEPS));
      const unit = (x: number | undefined) => round(Math.min(1, Math.max(0, x ?? 0)));
      const color: Color = [unit(c.r), unit(c.g), unit(c.b), unit(c.alpha ?? 1)];
      out.push({ color, offset: round(from + ((to - from) * k) / STEPS) });
    }
  }
  return out;
}

function differ(a: ColorValue, b: ColorValue): a is Color {
  return a !== 'currentColor' && b !== 'currentColor' && a.some((x, i) => x !== b[i]);
}

function culori(c: ColorValue) {
  const [r, g, b, alpha] = c as Color;
  return { mode: 'rgb', r, g, b, alpha } as const;
}

/** Where every stop is, as CSS fixes them up. */
function places(stops: readonly GradientStop[]): number[] {
  const last = stops.length - 1;
  const known = stops.map((s, i) => s.offset ?? (i === 0 ? 0 : i === last ? 1 : undefined));
  let most = 0;
  let from = 0;
  const out: number[] = [];
  for (const [i, k] of known.entries()) {
    if (k === undefined) continue;
    most = Math.max(most, k);
    const start = out[from] ?? most;
    for (let j = from + 1; j < i; j++) out[j] = start + ((most - start) * (j - from)) / (i - from);
    out[i] = most;
    from = i;
  }
  return out;
}
