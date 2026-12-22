import type { BoxNode, TextNode } from '@inkoxide/schema';
import type { ReactElement, ReactNode } from 'react';
import { beforeAll, describe, expect, it } from 'vitest';

import {
  Document,
  Footer,
  Footnote,
  Link,
  Page,
  type PageProps,
  renderTemplate,
  renderToResult,
  Text,
  View,
} from '../src/index.ts';
import { registry, setup, thrown } from './helpers.ts';

const fonts = registry();

beforeAll(setup);

const BLACK = [0, 0, 0, 1];

function pageOf(children: ReactNode, props: PageProps = {}) {
  const { document } = renderTemplate(
    <Document>
      <Page {...props}>{children}</Page>
    </Document>,
    { fonts },
  );
  const [page] = document.pages;
  if (!page) throw new Error('no page');
  return page;
}
const first = <T,>(children: ReactNode, props?: PageProps) => pageOf(children, props).children?.[0] as T;

const message = (el: ReactElement, props?: PageProps) => thrown(() => pageOf(el, props)).message;

describe('footnotes', () => {
  it('number their marks, and start with the mark', () => {
    const text = first<TextNode>(
      <Text>
        One<Footnote>First.</Footnote> two<Footnote>Second.</Footnote>.
      </Text>,
    );
    const mark = { font: 'Inter-Regular', size: 8.4, color: BLACK, verticalAlign: 'super' };
    const note = { font: 'Inter-Regular', size: 9.6, color: BLACK };
    const body = (n: string, rest: string) => ({
      type: 'text',
      runs: [
        { ...mark, text: n, size: 6.72 },
        { ...note, text: ` ${rest}` },
      ],
    });
    expect(text.runs).toEqual([
      expect.objectContaining({ text: 'One' }),
      { ...mark, text: '1', footnote: body('1', 'First.') },
      expect.objectContaining({ text: ' two' }),
      { ...mark, text: '2', footnote: body('2', 'Second.') },
      expect.objectContaining({ text: '.' }),
    ]);
  });

  it('take a mark of their own, which is not counted, and a comma between two in a row', () => {
    const { runs } = first<TextNode>(
      <Text>
        a<Footnote mark="*">x</Footnote>
        <Footnote>y</Footnote>
      </Text>,
    );
    expect(runs.map((r) => r.text)).toEqual(['a', '*', ',', '1']);
    expect(runs.map((r) => r.footnote !== undefined)).toEqual([false, true, false, true]);
  });

  it('have the text styles of the page, not of their text, and their own', () => {
    const { runs } = first<TextNode>(
      <Text className="text-xl font-bold">
        a
        <Footnote id="note" className="mt-1 text-red-500">
          b <Link href="https://example.com">c</Link>
        </Footnote>
      </Text>,
      { className: 'text-[10pt] leading-[20pt]' },
    );
    const note = runs[1]?.footnote as TextNode;
    expect(note.id).toBe('note');
    expect(note.style).toEqual({ lineHeight: 2, margin: { top: 3 } });
    expect(note.runs.slice(1)).toEqual([
      expect.objectContaining({ text: ' b ', font: 'Inter-Regular', size: 8 }),
      expect.objectContaining({ text: 'c', link: 'https://example.com' }),
    ]);
  });

  it('are errors where a page has no single place for them', () => {
    const note = <Footnote>x</Footnote>;
    expect(message(<View>{note}</View>)).toBe('<Footnote> must be inside a <Text>.');
    expect(
      message(
        <Text>
          a<Footnote>b{note}</Footnote>
        </Text>,
      ),
    ).toBe('A <Footnote> cannot be inside another.');
    expect(
      message(
        <Text>
          a
          <Footnote>
            <Text>b{note}</Text>
          </Footnote>
        </Text>,
      ),
    ).toBe('A <Footnote> cannot be inside another.');
    expect(
      message(
        <Text>
          a
          <Footnote>
            <View />
          </Footnote>
        </Text>,
      ),
    ).toBe('<View> cannot be inside <Footnote>, which contains what a <Text> does.');
    expect(
      message(
        <Footer>
          <Text>a{note}</Text>
        </Footer>,
      ),
    ).toBe('A <Footnote> cannot be inside a <Footer>, which is painted whole on every page.');
    expect(
      message(
        <Text>
          a<Footnote mark=" ">x</Footnote>
        </Text>,
      ),
    ).toContain('<Footnote mark>');
    expect(
      message(
        <Text>
          a<Footnote className="break-before-page">x</Footnote>
        </Text>,
      ),
    ).toContain('<Footnote> does not take breakBefore');
  });

  it('are errors in a render prop', () => {
    const el = (
      <Document>
        <Page>
          <Text
            render={() => (
              <>
                a<Footnote>x</Footnote>
              </>
            )}
          />
        </Page>
      </Document>
    );
    expect(() => renderTemplate(el, { fonts })).toThrow('A <Footnote> cannot be inside a render prop');
  });

  it('have a line above them, which the page sets', () => {
    const rule = (footnoteRule: PageProps['footnoteRule']) => pageOf(<View />, { footnoteRule }).footnoteRule;
    expect(rule(undefined)).toBeUndefined();
    expect(rule(false)).toEqual({ width: 0 });
    expect(rule({ color: '#ff0000' })).toEqual({ width: 0.5, color: [1, 0, 0, 1] });
    expect(rule({ width: '1mm' })).toEqual({ width: 2.834646 });
    expect(message(<View />, { footnoteRule: true as never })).toContain('<Page footnoteRule>');
    expect(message(<View />, { footnoteRule: { color: 'reddish' } })).toContain('<Page footnoteRule>');
  });

  it('render', async () => {
    const { pages, warnings } = await renderToResult(
      <Document lang="en" pdfUA title="Notes">
        <Page size={[200, 200]} margin={20}>
          <View className="columns-2">
            <Text>
              One<Footnote>First.</Footnote>
            </Text>
            <Text className="break-before-column">Two</Text>
          </View>
          <Text break="page-before">
            Three<Footnote>Second.</Footnote>
          </Text>
        </Page>
      </Document>,
    );
    expect({ pages, warnings }).toEqual({ pages: 2, warnings: [] });
  });
});

describe('columns', () => {
  it('are a style and classes, with a gap as wide as the text is high unless one is set', () => {
    const style = (el: ReactElement) => first<BoxNode>(el).style;
    expect(style(<View className="columns-2" />)).toEqual({ columnCount: 2, columnGap: 12 });
    expect(style(<View className="columns-2 text-[9pt]" />)).toEqual({ columnCount: 2, columnGap: 9 });
    expect(style(<View className="columns-2 gap-4" />)).toEqual({ columnCount: 2, gap: 12 });
    expect(style(<View className="columns-2" style={{ columns: 'auto' }} />)).toBeUndefined();
    expect(style(<View style={{ columns: '3 200pt', columnGap: 0, columnRule: '1pt dashed' }} />)).toEqual({
      columnCount: 3,
      columnWidth: 200,
      columnGap: 0,
      columnRule: { width: 1, style: 'dashed', color: BLACK },
    });
    expect(style(<View style={{ columnWidth: '1in', columnRule: 'none' }} />)).toEqual({
      columnWidth: 72,
      columnGap: 12,
    });
    expect(message(<View style={{ columns: '2 3' }} />)).toContain('one number of columns');
  });

  it('break from the style and the prop, which wins', () => {
    const brk = (el: ReactElement) => first<BoxNode>(el).break;
    expect(brk(<View className="break-inside-avoid break-before-page" />)).toEqual({
      before: 'page',
      inside: 'avoid',
    });
    expect(brk(<View className="break-inside-avoid" break="column-before" />)).toEqual({
      before: 'column',
      inside: 'avoid',
    });
    expect(brk(<View style={{ breakBefore: 'page' }} break={{ before: 'auto' }} />)).toEqual({
      before: 'auto',
    });
    expect(brk(<View className="break-before-auto" />)).toBeUndefined();
    expect(message(<View style={{ breakAfter: 'left' as never }} />)).toContain(
      'supported: auto, page, column',
    );
    expect(message(<View />, { className: 'break-after-page' })).toContain('breakAfter');
    expect(
      message(
        <Footer className="break-inside-avoid">
          <Text>a</Text>
        </Footer>,
      ),
    ).toContain('<Footer> does not take breakInside');
  });
});
