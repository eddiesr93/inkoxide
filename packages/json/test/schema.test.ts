import Ajv2020 from 'ajv/dist/2020.js';
import { beforeAll, describe, expect, it } from 'vitest';

import { checkDocument, documentReference, documentSchema, init } from '../src/index.ts';
import { SAMPLES } from './samples.ts';

const ajv = new Ajv2020({ strict: false });
const matches = ajv.compile(documentSchema());

beforeAll(async () => {
  await init();
});

describe('documentSchema', () => {
  it.each(Object.entries(SAMPLES))('takes the document %s, which renders', async (_, doc) => {
    expect(await checkDocument(doc)).toMatchObject({ ok: true, warnings: [] });
    expect(matches(doc), ajv.errorsText(matches.errors)).toBe(true);
  });

  it.each([
    { type: 'Page' },
    { type: 'Document', children: { type: 'View' } },
    { type: 'Document', children: { type: 'Page', children: { type: 'Text', children: { type: 'View' } } } },
    { type: 'Document', children: { type: 'Page', children: { type: 'Text', colour: 'red' } } },
    { type: 'Document', children: { type: 'Page', children: { type: 'Image' } } },
  ])('refuses %j, as the check does', async (doc) => {
    expect(matches(doc)).toBe(false);
    expect(await checkDocument(doc)).toMatchObject({ ok: false });
  });
});

describe('documentReference', () => {
  it('has an example that renders', async () => {
    const example = /```json\n(.*)\n```/.exec(documentReference())?.[1] ?? '';
    expect(await checkDocument(JSON.parse(example))).toMatchObject({ ok: true, pages: 1, warnings: [] });
  });

  it('is short enough to give to a model', () => {
    expect(documentReference().length).toBeLessThan(20_000);
  });
});
