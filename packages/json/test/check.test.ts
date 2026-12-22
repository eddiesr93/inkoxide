import { beforeAll, describe, expect, it } from 'vitest';

import { checkDocument, init, type JsonDocument, renderToBuffer, renderToResult } from '../src/index.ts';

beforeAll(async () => {
  await init();
});

const page = (...children: unknown[]) => ({ type: 'Document', children: [{ type: 'Page', children }] });

async function issuesOf(doc: unknown) {
  const check = await checkDocument(doc);
  return check.ok ? [] : check.issues;
}

describe('checkDocument', () => {
  it('says what a good document renders to', async () => {
    const check = await checkDocument(page({ type: 'Text', className: 'text-lg', children: 'Hello' }));
    expect(check).toEqual({
      ok: true,
      pages: 1,
      warnings: [],
      fonts: expect.arrayContaining(['Inter-Regular']),
    });
  });

  it('finds every problem at once, each at its path', async () => {
    const issues = await issuesOf(
      page(
        { type: 'Text', className: 'text-lg drop-shadow-md blorp', children: 'a' },
        { type: 'Txt', children: [{ type: 'View' }] },
        { type: 'Text', style: { fontsize: 12, color: 'nope' }, children: 'b' },
        { type: 'Image' },
        { type: 'Table', columns: 'auto', children: ['x'] },
        { type: 'Checkbox', name: 'ok', mark: 'chek' },
      ),
    );
    const at = 'children[0].children';
    expect(issues.map((i) => [i.path, i.code])).toEqual([
      [`${at}[0].className`, 'UNSUPPORTED_CLASS'],
      [`${at}[0].className`, 'UNSUPPORTED_CLASS'],
      [`${at}[1].type`, 'UNKNOWN_ELEMENT'],
      [`${at}[1].children[0]`, 'WRONG_PLACE'],
      [`${at}[2].style.fontsize`, 'INVALID_STYLE'],
      [`${at}[2].style.color`, 'INVALID_STYLE'],
      [`${at}[3]`, 'MISSING_PROP'],
      [`${at}[4].columns`, 'INVALID_PROP'],
      [`${at}[4].children[0]`, 'WRONG_PLACE'],
      [`${at}[5].mark`, 'INVALID_PROP'],
    ]);
  });

  it.each([
    [{ type: 'Div' }, 'use "View"'],
    [{ type: 'text', children: 'x' }, 'use "Text"'],
    [{ type: 'View', clasName: 'p-2' }, 'did you mean "className"?'],
    [{ type: 'View', class: 'p-2' }, 'use "className"'],
    [{ type: 'View', props: { className: 'p-2' } }, 'on the element itself'],
    [{ type: 'Text', style: { fontsize: 3 }, children: 'x' }, 'did you mean "fontSize"?'],
    [{ type: 'Checkbox', name: 'a', mark: 'chek' }, 'did you mean "check"?'],
    [{ type: 'Text', text: 'x' }, 'use "children"'],
    [{ type: 'Canvas' }, 'Unknown element "Canvas"'],
  ])('suggests what was meant for %j', async (element, advice) => {
    const [first] = await issuesOf(page(element));
    expect(first?.message).toContain(advice);
  });

  it('finds the problems only building the tree shows, all of them', async () => {
    const issues = await issuesOf({
      type: 'Document',
      children: [
        {
          type: 'Page',
          className: 'p-8 gap-4',
          children: [
            { type: 'View', className: 'truncate', children: 'a' },
            { type: 'Text', children: 'fine' },
            { type: 'View', children: { type: 'Link', href: '', children: 'b' } },
          ],
        },
      ],
    });
    expect(issues.map((i) => [i.path, i.component])).toEqual([
      ['children[0]', 'Page'],
      ['children[0].children[0]', 'View'],
      ['children[0].children[2].children', 'Link'],
    ]);
  });

  it('gives every problem the engine finds, at the paths of the document', async () => {
    const link = (href: string) => ({ type: 'Link', href, children: 'x' });
    const issues = await issuesOf(page(link('#one'), { type: 'View', children: [link('#two')] }));
    expect(issues.map((i) => [i.path, i.code, i.component])).toEqual([
      ['children[0].children[0]', 'UNKNOWN_ANCHOR', 'Link'],
      ['children[0].children[1].children[0]', 'UNKNOWN_ANCHOR', 'Link'],
    ]);
  });

  it.each([null, [], 'text', 3, undefined, {}, { type: 3 }, { type: '__proto__' }, { type: 'constructor' }])(
    'refuses %j as a document',
    async (doc) => {
      expect((await issuesOf(doc)).length).toBeGreaterThan(0);
    },
  );

  it('refuses elements nested without end', async () => {
    let element: unknown = 'x';
    for (let i = 0; i < 20_000; i++) element = { type: 'View', children: element };
    const issues = await issuesOf(page(element));
    expect(issues.map((i) => i.code)).toEqual(['TOO_DEEP']);
  });

  it('stops at fifty problems', async () => {
    const many = Array.from({ length: 300 }, () => ({ type: 'Text', color: 'red', children: 'x' }));
    expect(await issuesOf(page(...many))).toHaveLength(50);
  });
});

describe('rendering', () => {
  it('takes a null prop as one left out, as a model with a strict schema writes it', async () => {
    const doc = page({ type: 'Text', className: null, href: null, children: ['a', null, false, 1] });
    const { document } = await renderToResult(doc as unknown as JsonDocument);
    expect(JSON.stringify(document)).toContain('"text":"a1"');
  });

  it('keeps the text as written, spaces and line breaks included', async () => {
    const { document } = await renderToResult(
      page({ type: 'Text', children: ['a\nb ', { type: 'Text', children: 'c' }] }) as JsonDocument,
    );
    expect(JSON.stringify(document)).toContain('a\\nb ');
  });

  it('names the first problem and counts the others', async () => {
    const doc = page({ type: 'Txt' }, { type: 'Imge' }) as unknown as JsonDocument;
    await expect(renderToBuffer(doc)).rejects.toMatchObject({
      code: 'TEMPLATE_ERROR',
      path: 'children[0].children[0].type',
      message: expect.stringMatching(/Unknown element "Txt".*And 1 more problem: see issues\./),
      issues: [{ code: 'UNKNOWN_ELEMENT' }, { code: 'UNKNOWN_ELEMENT' }],
    });
  });

  it('reads the bytes of an attachment from base64', async () => {
    const attached = (file: { data: string; encoding?: 'base64' }): JsonDocument => ({
      type: 'Document',
      attachments: [{ name: 'a.bin', ...file }],
      children: [{ type: 'Page', children: [{ type: 'Text', children: ['a'] }] }],
    });
    const text = await renderToBuffer(attached({ data: 'hé' }));
    const bytes = Buffer.from('hé').toString('base64');
    expect(await renderToBuffer(attached({ data: bytes, encoding: 'base64' }))).toEqual(text);
    const wrong = await checkDocument(attached({ data: '%', encoding: 'base64' }));
    expect(wrong.ok ? [] : wrong.issues.map((i) => i.message)).toEqual([
      expect.stringContaining('(a.bin): data is not base64'),
    ]);
  });

  it('does not change the document it is given', async () => {
    const doc = page({ type: 'View', className: 'truncate' });
    const before = structuredClone(doc);
    await issuesOf(doc);
    expect(doc).toEqual(before);
  });
});
