import { describe, expect, it } from 'vitest';

import { type PdfInfo, pdfTools } from '../src/tools.ts';

function setup() {
  const saved: { pdf: Uint8Array; info: PdfInfo }[] = [];
  const tools = pdfTools({
    save: (pdf, info) => {
      saved.push({ pdf, info });
      return `/out/${info.name}.pdf`;
    },
  });
  return { ...tools, saved };
}

const document = {
  type: 'Document',
  children: { type: 'Page', children: { type: 'Text', className: 'text-lg', children: 'Hi' } },
};

describe('pdfTools', () => {
  it('saves the PDF and says where it is', async () => {
    const { renderPdf, saved } = setup();
    expect(await renderPdf.execute({ name: 'invoice-42', document })).toEqual({
      ok: true,
      file: '/out/invoice-42.pdf',
      pages: 1,
      warnings: [],
    });
    expect(Buffer.from(saved[0]?.pdf ?? []).toString('latin1', 0, 5)).toBe('%PDF-');
  });

  it('takes a document written as a string', async () => {
    const { renderPdf } = setup();
    expect(await renderPdf.execute({ name: 'a', document: JSON.stringify(document) })).toMatchObject({
      ok: true,
    });
  });

  it.each([
    ['../../etc/passwd', 'etc-passwd'],
    ['Factură nr. 3.pdf', 'Factura-nr.-3'],
    ['..', 'document'],
    [undefined, 'document'],
    ['a/b\\c\0d', 'a-b-c-d'],
  ])('names the file %j safely', async (name, expected) => {
    const { renderPdf, saved } = setup();
    await renderPdf.execute({ name, document });
    expect(saved[0]?.info.name).toBe(expected);
  });

  it.each([undefined, {}, { name: 'a' }, { name: 'a', document: '{' }, { name: 'a', document: [] }])(
    'tells the model what is wrong with %j',
    async (input) => {
      const { renderPdf, saved } = setup();
      expect(await renderPdf.execute(input)).toMatchObject({ ok: false, issues: [{}] });
      expect(saved).toEqual([]);
    },
  );

  it('refuses files and URLs the document names', async () => {
    const { renderPdf } = setup();
    for (const src of ['/etc/hosts', 'file:///etc/hosts', 'http://169.254.169.254/latest/meta-data']) {
      const doc = { type: 'Document', children: { type: 'Page', children: { type: 'Image', src } } };
      expect(await renderPdf.execute({ name: 'a', document: doc }), src).toMatchObject({ ok: false });
    }
  });

  it('throws when saving fails, which is not for the model to fix', async () => {
    const { renderPdf } = pdfTools({
      save: () => {
        throw new Error('disk full');
      },
    });
    await expect(renderPdf.execute({ name: 'a', document })).rejects.toThrow('disk full');
  });

  it('gives the reference as the guide', async () => {
    expect(await setup().guide.execute({})).toContain('# Inkoxide JSON documents');
  });
});
