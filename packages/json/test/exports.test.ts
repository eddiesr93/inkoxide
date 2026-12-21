import { describe, expect, it } from 'vitest';

import { COMPONENTS } from '../../tree/src/index.ts';
import { undocumented, declared } from '../../tree/test/entries.ts';
import * as browser from '../src/browser.ts';
import { ELEMENTS } from '../src/elements.ts';
import * as main from '../src/index.ts';
import { SAMPLES } from './samples.ts';

const SRC = new URL('../src/', import.meta.url);

describe('the public API', () => {
  it('has the same functions in Node and in a browser, but for files and blobs', () => {
    const names = (entry: object) => new Set(Object.keys(entry));
    expect([...names(main)].filter((n) => !names(browser).has(n))).toEqual(['renderToFile']);
    expect([...names(browser)].filter((n) => !names(main).has(n)).sort()).toEqual([
      'clearCaches',
      'renderToBlob',
    ]);
  });

  it('is documented in the README or the guide', () => {
    const names = [...declared(SRC, 'index.ts'), ...declared(SRC, 'browser.ts')];
    const docs = ['../README.md', '../../react/GUIDE.md'].map((doc) => new URL(doc, import.meta.url));
    expect(undocumented(names, docs)).toEqual([]);
  });

  it('has every component, but those that take a function and second names', () => {
    const left = COMPONENTS.filter((name) => !Object.hasOwn(ELEMENTS, name));
    expect(left.sort()).toEqual(['Canvas', 'Field', 'TextInput']);
  });

  it('has a sample that uses each element', () => {
    const used = new Set(JSON.stringify(SAMPLES).match(/"type":"\w+"/g));
    const missing = Object.keys(ELEMENTS).filter((name) => !used.has(`"type":"${name}"`));
    expect(missing).toEqual([]);
  });
});
