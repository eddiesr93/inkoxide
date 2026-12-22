import '@angular/compiler';
import { CurrencyPipe, DatePipe } from '@angular/common';
import { Component, CUSTOM_ELEMENTS_SCHEMA, Injectable, inject, Input } from '@angular/core';
import { FontRegistry, loadTailwind } from '@inkoxide/tree';
import { beforeAll, describe, expect, it } from 'vitest';

import { injectPage, renderTemplate, renderToBuffer, TemplateError } from '../src/index.ts';

const fonts = new FontRegistry();
fonts.register({ id: 'Inter-Regular', family: 'Inter' });

beforeAll(async () => {
  await loadTailwind();
});

function thrown(fn: () => unknown): TemplateError {
  try {
    fn();
  } catch (e) {
    if (e instanceof TemplateError) return e;
    throw e;
  }
  throw new Error('expected a TemplateError');
}

@Component({
  selector: 'app-line',
  schemas: [CUSTOM_ELEMENTS_SCHEMA],
  template: `<ink-text class="font-bold">{{ label }}</ink-text>`,
})
class Line {
  @Input({ required: true }) label!: string;
}

@Component({
  selector: 'app-doc',
  imports: [Line],
  schemas: [CUSTOM_ELEMENTS_SCHEMA],
  template: `
    <ink-document title="T">
      <ink-page size="A5" [style]="{ padding: 20 }">
        <ink-view class="flex-row gap-2">
          <ink-text hyphenate lang="en" [hyphenationPenalty]="900"
            >Hello <ink-link href="https://x.y">link</ink-link> end</ink-text
          >
        </ink-view>
        @for (l of lines; track l) {
          <app-line [label]="l" />
        }
        @if (note) {
          <ink-text>{{ note }}</ink-text>
        }
        <ink-text-field name="email" />
        <ink-footer>
          <ink-text [render]="footer" />
          <ng-template #footer let-page>{{ page.pageNumber }} / {{ page.totalPages }}</ng-template>
        </ink-footer>
      </ink-page>
    </ink-document>
  `,
})
class Doc {
  @Input() lines = ['a', 'b'];
  @Input() note?: string;
}

@Component({
  selector: 'app-bare',
  schemas: [CUSTOM_ELEMENTS_SCHEMA],
  template: `
    <ink-document pdfA>
      <ink-page>
        <ink-header reserve><ink-text>x</ink-text></ink-header>
        <ink-footer reserve><ink-text>x</ink-text></ink-footer>
      </ink-page>
    </ink-document>
  `,
})
class Bare {}

describe('templates', () => {
  it('takes a bare reserve on a header or footer and a bare pdfA on the document', () => {
    const tree = renderTemplate({ component: Bare }, { fonts });
    expect(tree.output.pdfA).toBe('2b');
    expect(tree.document.pages[0]).toMatchObject({ headerReserve: true, footerReserve: true });
  });

  it('reads attributes, property bindings, classes, styles, blocks and component hosts', () => {
    const tree = renderTemplate({ component: Doc, inputs: { note: 'Note' } }, { fonts, pageCount: 2 });
    const page = tree.document.pages[0];
    expect(page?.margin).toEqual({ top: 20, right: 20, bottom: 20, left: 20 });
    const json = JSON.stringify(tree.document);
    expect(json).toContain('"hyphenate":true');
    expect(json).toContain('"hyphenationPenalty":900');
    expect(json).toContain('"text":"Hello "');
    expect(json).toContain('"text":"Note"');
    expect(json).toContain('"name":"email","kind":"text"');
    expect(json).toContain('2 / 2');
    const texts = (page?.children ?? []).filter((n) => n.type === 'text');
    expect(texts.map((t) => (t as { runs: { text: string }[] }).runs[0]?.text)).toEqual(['a', 'b', 'Note']);
  });

  it('names the components above a misplaced element', () => {
    @Component({ selector: 'app-inner', schemas: [CUSTOM_ELEMENTS_SCHEMA], template: '<ink-view />' })
    class Inner {}
    @Component({
      selector: 'app-outer',
      imports: [Inner],
      schemas: [CUSTOM_ELEMENTS_SCHEMA],
      template: '<ink-document><ink-page><ink-text><app-inner /></ink-text></ink-page></ink-document>',
    })
    class Outer {}
    const e = thrown(() => renderTemplate(Outer, { fonts }));
    expect(e.message).toMatch(/^<View> cannot be inside <Text>/);
    expect(e.componentStack).toBe(
      '\n    in View\n    in Inner\n    in Text\n    in Page\n    in Document\n    in Outer',
    );
  });

  it('refuses an element that is not a component of Inkoxide', () => {
    @Component({
      selector: 'app-div',
      schemas: [CUSTOM_ELEMENTS_SCHEMA],
      template: '<ink-document><ink-page><div></div></ink-page></ink-document>',
    })
    class WithDiv {}
    expect(thrown(() => renderTemplate(WithDiv, { fonts })).message).toMatch(
      /^<div> is not an Inkoxide component/,
    );
  });

  it('gives injectPage the page inside a render template, and refuses it elsewhere', () => {
    @Component({ selector: 'app-num', template: '{{ text }}' })
    class Num {
      readonly text = `p. ${injectPage().pageNumber}`;
    }
    @Component({
      selector: 'app-paged',
      imports: [Num],
      schemas: [CUSTOM_ELEMENTS_SCHEMA],
      template:
        '<ink-document><ink-page><ink-text [render]="t" /><ng-template #t><app-num /></ng-template></ink-page></ink-document>',
    })
    class Paged {}
    expect(JSON.stringify(renderTemplate(Paged, { fonts, pageCount: 1 }).document)).toContain('p. 1');
    @Component({
      selector: 'app-bad',
      imports: [Num],
      schemas: [CUSTOM_ELEMENTS_SCHEMA],
      template: '<ink-document><ink-page><ink-text><app-num /></ink-text></ink-page></ink-document>',
    })
    class Bad {}
    expect(thrown(() => renderTemplate(Bad, { fonts })).message).toMatch(
      /^injectPage\(\) works only inside a render template/,
    );
  });

  it('reports what a template throws, with the components it is in', () => {
    @Component({ selector: 'app-throws', template: '{{ boom() }}' })
    class Throws {
      boom(): string {
        throw new Error('boom');
      }
    }
    @Component({
      selector: 'app-holder',
      imports: [Throws],
      schemas: [CUSTOM_ELEMENTS_SCHEMA],
      template: '<ink-document><ink-page><ink-text><app-throws /></ink-text></ink-page></ink-document>',
    })
    class Holder {}
    const e = thrown(() => renderTemplate(Holder, { fonts }));
    expect(e.message).toBe('The template threw: boom');
    expect(e.componentStack).toBe(
      '\n    in Throws\n    in Text\n    in Page\n    in Document\n    in Holder',
    );
  });

  it('names the element a render template is for, and the components around it', () => {
    @Component({
      selector: 'app-footer-view',
      schemas: [CUSTOM_ELEMENTS_SCHEMA],
      template:
        '<ink-document><ink-page><ink-footer><ink-text [render]="t" /><ng-template #t><ink-view /></ng-template></ink-footer></ink-page></ink-document>',
    })
    class FooterView {}
    const e = thrown(() => renderTemplate(FooterView, { fonts }));
    expect(e.message).toMatch(/^<View> cannot be inside <Text>/);
    expect(e.componentStack).toBe(
      '\n    in View\n    in Text\n    in Footer\n    in Page\n    in Document\n    in FooterView',
    );
  });

  it('keeps the stacks of a render apart from those of the renders after it', () => {
    @Component({
      selector: 'app-labelled',
      schemas: [CUSTOM_ELEMENTS_SCHEMA],
      template:
        '<ink-text [render]="t" /><ng-template #t let-page>{{ label(page.pageNumber) }}</ng-template>',
    })
    class Labelled {
      label(n: number): string {
        if (n === 2) throw new Error('no second page');
        return `Page ${n}`;
      }
    }
    @Component({
      selector: 'app-outer-labelled',
      imports: [Labelled],
      schemas: [CUSTOM_ELEMENTS_SCHEMA],
      template: '<ink-document><ink-page><app-labelled /></ink-page></ink-document>',
    })
    class OuterLabelled {}
    @Component({
      selector: 'app-other',
      schemas: [CUSTOM_ELEMENTS_SCHEMA],
      template: '<ink-document><ink-page><ink-text>Other</ink-text></ink-page></ink-document>',
    })
    class Other {}
    const tree = renderTemplate(OuterLabelled, { fonts });
    renderTemplate(Other, { fonts }).dispose();
    const e = thrown(() => tree.rebuild(2));
    expect(e.message).toBe('The template threw: no second page');
    expect(e.componentStack).toBe('\n    in Labelled\n    in Page\n    in Document\n    in OuterLabelled');
    tree.dispose();
  });

  it('injects what is provided in the root, as an application does', () => {
    @Injectable({ providedIn: 'root' })
    class Seller {
      readonly name = 'Acme';
    }
    @Component({
      selector: 'app-dated',
      imports: [CurrencyPipe, DatePipe],
      schemas: [CUSTOM_ELEMENTS_SCHEMA],
      template: `<ink-document
        ><ink-page>
          <ink-text>{{ seller.name }} {{ 1234.5 | currency: 'EUR' }} {{ day | date: 'yyyy-MM-dd' }}</ink-text>
        </ink-page></ink-document
      >`,
    })
    class Dated {
      readonly seller = inject(Seller);
      readonly day = new Date(2026, 9, 25);
    }
    const tree = renderTemplate(Dated, { fonts });
    expect(JSON.stringify(tree.document)).toContain('Acme €1,234.50 2026-10-25');
    tree.dispose();
  });

  it('refuses a listener', () => {
    @Component({
      selector: 'app-clicks',
      schemas: [CUSTOM_ELEMENTS_SCHEMA],
      template: '<ink-document><ink-page><ink-view (click)="go()" /></ink-page></ink-document>',
    })
    class Clicks {
      go(): void {}
    }
    const e = thrown(() => renderTemplate(Clicks, { fonts }));
    expect(e.message).toBe(
      '<View> takes no listener (click): nothing happens in a PDF. Remove the (click) binding.',
    );
    expect(e.componentStack).toBe('\n    in View\n    in Page\n    in Document\n    in Clicks');
  });
});

describe('renderToBuffer', () => {
  it('renders a component with its inputs', async () => {
    const pdf = await renderToBuffer(
      { component: Doc, inputs: { lines: ['x'] } },
      { creationDate: '2026-10-25T00:00:00Z' },
    );
    expect(new TextDecoder().decode(pdf.subarray(0, 5))).toBe('%PDF-');
  });
});
