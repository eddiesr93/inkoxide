import { readFileSync } from 'node:fs';

import type { ImageNode } from '@inkoxide/schema';
import type { ReactElement, ReactNode } from 'react';
import { beforeAll, describe, expect, it } from 'vitest';

import {
  Document,
  Footer,
  Header,
  Image,
  ImageBackground,
  Page,
  PageNumber,
  PdfPages,
  renderTemplate,
  renderToBuffer,
  renderToResult,
  Text,
  View,
} from '../src/index.ts';
import { registry, setup, thrown } from './helpers.ts';

const fonts = registry();
const terms = new Uint8Array(readFileSync(new URL('../../../fixtures/images/terms.pdf', import.meta.url)));

beforeAll(setup);

const build = (children: ReactNode) => renderTemplate(<Document>{children}</Document>, { fonts });
const message = (el: ReactElement) => thrown(() => build(el)).message;

describe('PdfPages', () => {
  it('takes the pages of a file, with a header and a footer', () => {
    const { document, images } = build(
      <PdfPages src={terms} from={2} to={3} alt="Terms" debug>
        <Footer className="pl-2">
          <Text>
            <PageNumber />
          </Text>
        </Footer>
      </PdfPages>,
    );
    const [page] = document.pages;
    const src = page.pdf?.src as string;
    expect(images[src]).toEqual(terms);
    expect(page).toMatchObject({ pdf: { src, from: 2, to: 3, alt: 'Terms' }, debug: true });
    expect(page.footer).toMatchObject({ type: 'box', style: { padding: { left: 6 } } });
    expect(page).not.toHaveProperty('size');
  });

  it('count as pages of the document', async () => {
    const { pages } = await renderToResult(
      <Document>
        <Page size={[100, 100]} />
        <PdfPages src={terms} />
        <PdfPages src={() => new Blob([terms])} from={2} to={2} />
      </Document>,
    );
    expect(pages).toBe(5);
  });

  it('contain only a header and a footer', () => {
    expect(
      message(
        <PdfPages src={terms}>
          <View />
        </PdfPages>,
      ),
    ).toBe('<View> cannot be inside <PdfPages>, which contains only a <Header> and a <Footer>.');
    expect(message(<PdfPages src={terms}>text</PdfPages>)).toContain('put it in its <Header> or <Footer>');
    expect(
      message(
        <PdfPages src={terms}>
          <Header />
          <Header />
        </PdfPages>,
      ),
    ).toContain('A <PdfPages> can have only one <Header>.');
  });

  it('go directly in the document', () => {
    expect(
      message(
        <Page>
          <PdfPages src={terms} />
        </Page>,
      ),
    ).toBe('<PdfPages> goes directly inside <Document>, beside the <Page>s.');
  });

  it('take no styles, and need a src', () => {
    const styled = { className: 'p-4' } as object;
    expect(message(<PdfPages src={terms} {...styled} />)).toBe(
      '<PdfPages> does not take `className`: its pages are as the file has them.',
    );
    expect(message(<PdfPages src={undefined as never} />)).toContain('<PdfPages> needs a src');
  });

  it('fail with the reason when the file has no such page, naming the element', async () => {
    const past = renderToBuffer(
      <Document>
        <PdfPages src={terms} from={4} />
      </Document>,
    );
    await expect(past).rejects.toMatchObject({ code: 'ENGINE_REJECTED' });
    await expect(past).rejects.toThrow(/PdfPages/);
  });
});

describe('Image of a PDF', () => {
  it('shows a page', () => {
    const { document } = build(
      <Page>
        <Image src={terms} page={2} />
        <Image src={terms} />
      </Page>,
    );
    const [second, first] = document.pages[0].children as ImageNode[];
    expect(second?.page).toBe(2);
    expect(first).not.toHaveProperty('page');
  });

  it('takes no page in a line, or as a background', () => {
    expect(
      message(
        <Page>
          <Text>
            <Image src={terms} page={2} />
          </Text>
        </Page>,
      ),
    ).toContain('`page` does not apply to it');
    const paged = { page: 2 } as object;
    expect(
      message(
        <Page>
          <ImageBackground src={terms} {...paged} />
        </Page>,
      ),
    ).toContain('<ImageBackground> shows the first page of a PDF');
  });
});
