import { expect, it } from 'vitest';

import { loadWith, missing } from '../../tree/src/tailwind.ts';
import { Document, Page, renderTemplate, Text } from '../src/index.ts';
import { registry, thrown } from './helpers.ts';

const page = (text: React.ReactNode) => (
  <Document>
    <Page size="A4">{text}</Page>
  </Document>
);

it('styles with `style` alone need no Tailwind', () => {
  const r = renderTemplate(page(<Text style={{ fontSize: 18 }}>Hello</Text>), { fonts: registry() });
  expect(r.document.pages[0]?.children?.[0]).toMatchObject({ type: 'text', runs: [{ size: 18 }] });
  expect((r.document.fonts ?? []).map((f) => f.family)).toContain('Inter');
});

it('className before loadTailwind says how to load it', () => {
  const e = thrown(() => renderTemplate(page(<Text className="text-lg">Hi</Text>), { fonts: registry() }));
  expect(e.kind).toBe('tailwind');
  expect(e.className).toBe('text-lg');
  expect(e.message).toContain('call `await loadTailwind()` before `renderTemplate`');
});

it('a missing import inside Tailwind is not mistaken for Tailwind missing', () => {
  for (const message of [
    "Cannot find package 'tailwindcss' imported from /app/node_modules/@inkoxide/tailwind/dist/index.js",
    'Could not resolve "tailwindcss" imported by "@inkoxide/tailwind". Is it installed?',
  ]) {
    expect(() => missing(new Error(message))).toThrow(message);
  }
});

it.each([
  ['Node', "Cannot find package '@inkoxide/tailwind' imported from /app/index.js"],
  ['webpack and Turbopack', "Cannot find module '@inkoxide/tailwind'"],
  ['Vite', 'Could not resolve "@inkoxide/tailwind" imported by "@inkoxide/tree". Is it installed?'],
])('Tailwind missing is told from the error of %s', (_, message) => {
  expect(missing(new Error(message))).toBeNull();
});

it('className without Tailwind installed says to install it', async () => {
  expect(await loadWith(() => Promise.resolve(null))).toBe(false);
  const e = thrown(() => renderTemplate(page(<Text className="text-lg">Hi</Text>), { fonts: registry() }));
  expect(e.message).toBe(
    'className="text-lg" on <Text> needs Tailwind: install it with `npm install @inkoxide/tailwind`.',
  );
});
