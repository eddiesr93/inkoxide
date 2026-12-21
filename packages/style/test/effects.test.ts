import { describe, expect, it } from 'vitest';

import { parseBoxShadow, parseGradient } from '../src/index.ts';

const shadow = (v: string) => parseBoxShadow('boxShadow', v);
const gradient = (v: string) => parseGradient('backgroundImage', v);

describe('parseBoxShadow', () => {
  it('reads layers in any order of their parts', () => {
    expect(shadow('0 4pt 6pt -1pt black, inset 1pt 0 red, #00f 0 0 0 2pt inset')).toEqual([
      { y: 4, blur: 6, spread: -1, color: [0, 0, 0, 1] },
      { x: 1, color: [1, 0, 0, 1], inset: true },
      { spread: 2, color: [0, 0, 1, 1], inset: true },
    ]);
  });

  it('takes the text colour without one, and calc()', () => {
    expect(shadow('0 calc(1pt + 1pt) 0')).toEqual([{ y: 2, color: 'currentColor' }]);
  });

  it('leaves out what draws nothing', () => {
    expect(shadow('none')).toBeUndefined();
    expect(shadow('0 0 #0000, 0 0 black')).toBeUndefined();
  });

  it.each([
    ['1pt black', /x y \[blur \[spread\]\]/],
    ['1pt 1pt -1pt black', /blur cannot be negative/],
    ['1pt 1pt black red', /one colour/],
    ['1pt 1pt nocolour', /cannot parse colour/],
    ['1pt 50% black', /percentage/],
    [Array(17).fill('0 1pt red').join(','), /at most 16/],
  ])('rejects %s', (v, why) => {
    expect(() => shadow(v)).toThrow(why);
  });
});

describe('parseGradient', () => {
  const red = { color: [1, 0, 0, 1] };
  const blue = { color: [0, 0, 1, 1] };

  it.each([
    ['linear-gradient(red, blue)', { linear: { stops: [red, blue] } }],
    ['linear-gradient(to left, red, blue)', { linear: { angle: 270, stops: [red, blue] } }],
    ['linear-gradient(to right top, red, blue)', { linear: { to: 'top-right', stops: [red, blue] } }],
    ['linear-gradient(0.25turn, red, blue)', { linear: { angle: 90, stops: [red, blue] } }],
    [
      'linear-gradient(red 10% 20%, blue)',
      { linear: { stops: [{ ...red, offset: 0.1 }, { ...red, offset: 0.2 }, blue] } },
    ],
    ['radial-gradient(red, blue)', { radial: { stops: [red, blue] } }],
    [
      'radial-gradient(circle farthest-corner at 10pt 20%, red, blue)',
      { radial: { shape: 'circle', at: [10, '20%'], stops: [red, blue] } },
    ],
  ])('reads %s', (v, want) => {
    expect(gradient(v)).toEqual(want);
  });

  it('is nothing for none', () => {
    expect(gradient('none')).toBeUndefined();
  });

  it('follows another colour space with stops in between', () => {
    const g = gradient('linear-gradient(in srgb-linear, black, white 80%)');
    const stops = g && 'linear' in g ? g.linear.stops : [];
    expect(stops).toHaveLength(9);
    expect(stops[4]?.offset).toBe(0.4);
    expect(stops[4]?.color[0]).toBeCloseTo(0.7354, 3);
  });

  it.each([
    ['conic-gradient(red, blue)', /supported: linear-gradient/],
    ['repeating-linear-gradient(red, blue)', /supported: linear-gradient/],
    ['url(a.png)', /ImageBackground/],
    ['linear-gradient(red, blue), linear-gradient(red, blue)', /one gradient/],
    ['linear-gradient(red)', /two colours/],
    ['linear-gradient(red, 30%, blue)', /hint/],
    ['linear-gradient(red, blue 20pt)', /percentage from 0% to 100%/],
    ['linear-gradient(red -10%, blue)', /percentage from 0% to 100%/],
    ['linear-gradient(to middle, red, blue)', /a direction is/],
    ['linear-gradient(in cmyk, red, blue)', /supported: srgb/],
    ['linear-gradient(in oklch longer hue, red, blue)', /shorter arc/],
    ['radial-gradient(closest-side, red, blue)', /farthest-corner/],
    ['radial-gradient(10pt 20pt, red, blue)', /farthest-corner/],
  ])('rejects %s', (v, why) => {
    expect(() => gradient(v)).toThrow(why);
  });
});
