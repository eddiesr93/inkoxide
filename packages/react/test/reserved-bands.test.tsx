import type { BoxNode, PageSpec } from '@inkoxide/schema';
import type { ReactNode } from 'react';
import { beforeAll, describe, expect, it } from 'vitest';

import {
  Document,
  Footer,
  Header,
  Page,
  type PageProps,
  PdfPages,
  renderTemplate,
  renderToResult,
  type Style,
  Text,
  View,
} from '../src/index.ts';
import { registry, setup, thrown } from './helpers.ts';

const fonts = registry();

beforeAll(setup);

const pageOf = (children: ReactNode, props?: PageProps): PageSpec =>
  renderTemplate(
    <Document>
      <Page {...props}>{children}</Page>
    </Document>,
    { fonts },
  ).document.pages[0] as PageSpec;

describe('<Header reserve> and <Footer reserve>', () => {
  it('start at the margins of the page, with their own added', () => {
    const page = pageOf(
      <>
        <Header reserve className="mx-2 mb-4" />
        <Footer reserve style={{ marginBottom: 5, marginTop: 6 }} />
      </>,
      { style: { padding: '10pt 16pt 36pt 20pt' } },
    );
    expect(page).toMatchObject({ headerReserve: true, footerReserve: true });
    expect((page.header as BoxNode).style).toEqual({
      margin: { top: 10, right: 22, bottom: 12, left: 26 },
    });
    expect((page.footer as BoxNode).style).toEqual({
      margin: { top: 6, right: 16, bottom: 41, left: 20 },
    });
  });

  it('leave a band without it as it was', () => {
    const page = pageOf(<Header />, { style: { padding: 20 } });
    expect(page).not.toHaveProperty('headerReserve');
    expect((page.header as BoxNode).style).toMatchObject({ minHeight: 20, justifyContent: 'center' });
  });

  it('push the content of every page after them', async () => {
    const lines = Array.from({ length: 60 }, (_, i) => <Text key={i}>{`Line ${i}`}</Text>);
    const pages = async (height: number, reserve: boolean) => {
      const result = await renderToResult(
        <Document>
          <Page size={[300, 400]} style={{ padding: 20, fontSize: 10, lineHeight: 1 }}>
            <Header reserve={reserve}>
              <View style={{ height }} />
            </Header>
            {lines}
          </Page>
        </Document>,
      );
      return result.pages;
    };
    expect(await pages(180, false)).toBe(2);
    expect(await pages(180, true)).toBe(4);
  });

  it('is an error over the pages of a PDF', () => {
    const { message } = thrown(() =>
      renderTemplate(
        <Document>
          <PdfPages src="data:application/pdf;base64,JVBERi0=">
            <Header reserve />
          </PdfPages>
        </Document>,
        { fonts },
      ),
    );
    expect(message).toContain('<Header reserve>: the pages of a PDF have no content to make room in.');
  });
});

describe('sides in a string', () => {
  const style = (style: Style) => (pageOf(<View style={style} />).children as BoxNode[])[0]?.style;

  it('take two to four values, in the order of CSS', () => {
    expect(style({ padding: '1pt 2pt' })).toEqual(
      style({ padding: { top: 1, right: 2, bottom: 1, left: 2 } }),
    );
    expect(style({ margin: '1pt auto 3pt' })).toEqual(
      style({ margin: { top: 1, right: 'auto', bottom: 3, left: 'auto' } }),
    );
    expect(style({ padding: 'calc(1pt + 2pt)  2pt 3pt 4pt ', paddingLeft: 9 })).toEqual(
      style({ padding: { top: 3, right: 2, bottom: 3, left: 9 } }),
    );
    expect(style({ borderWidth: '1pt 0 2pt' })).toEqual(
      style({ borderTopWidth: 1, borderRightWidth: 0, borderBottomWidth: 2, borderLeftWidth: 0 }),
    );
  });

  it('are the margin of a page too', () => {
    expect(pageOf(null, { margin: '1pt 2pt 3pt' }).margin).toEqual({ top: 1, right: 2, bottom: 3, left: 2 });
  });

  it('are at most four', () => {
    expect(thrown(() => style({ padding: '1pt 2pt 3pt 4pt 5pt' })).message).toContain('padding: 1pt 2pt');
  });
});
