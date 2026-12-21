import { ELEMENTS, type ElementSpec, type PropSchema } from './elements.ts';
import { expected } from './validate.ts';

const EXAMPLE = {
  type: 'Document',
  title: 'Invoice 42',
  lang: 'en',
  children: {
    type: 'Page',
    size: 'A4',
    className: 'p-12 text-sm text-gray-800',
    children: [
      {
        type: 'View',
        className: 'flex-row justify-between mb-8',
        children: [
          { type: 'Text', role: 'h1', className: 'text-2xl font-bold', children: 'Invoice 42' },
          { type: 'Text', className: 'text-gray-500', children: '21 December 2026' },
        ],
      },
      {
        type: 'Table',
        columns: ['1fr', 80],
        headerRows: 1,
        children: [
          {
            type: 'Row',
            className: 'bg-gray-100 font-bold',
            children: [
              { type: 'Cell', className: 'p-2', children: 'Item' },
              { type: 'Cell', className: 'p-2 text-right', children: 'Total' },
            ],
          },
          {
            type: 'Row',
            children: [
              { type: 'Cell', className: 'p-2', children: 'Consulting' },
              { type: 'Cell', className: 'p-2 text-right', children: '$1,500.00' },
            ],
          },
        ],
      },
      {
        type: 'Footer',
        className: 'px-12 pb-6 text-xs text-gray-500',
        children: {
          type: 'Text',
          children: ['Page ', { type: 'PageNumber' }, ' of ', { type: 'TotalPages' }],
        },
      },
    ],
  },
};

/** The props listed once, for every element that has them. */
const SHARED = Object.entries(ELEMENTS.View.props).filter(([name]) => name !== 'role' && name !== 'alt');
const SVG_SHARED = Object.entries(ELEMENTS.G.props);

const line = ([name, schema]: [string, PropSchema], required: readonly string[]): string => {
  const type = schema.enum || schema.anyOf || schema.type !== 'object' ? expected(schema) : 'an object';
  const note = schema.description ? ` ${schema.description}` : '';
  return `- ${name}${required.includes(name) ? ' (required)' : ''}: ${type}.${note}`;
};

function section(name: string, spec: ElementSpec): string {
  const isDrawing = Object.hasOwn(spec.props, 'stroke') && name !== 'Svg';
  const shared = new Map([...SHARED, ...(isDrawing || name === 'Svg' ? SVG_SHARED : [])]);
  const own = Object.entries(spec.props).filter(
    ([prop, schema]) => shared.get(prop) !== schema || spec.required.includes(prop),
  );
  const listed = own.map((prop) => line(prop, spec.required));
  return [`### ${name}`, spec.description, ...listed].join('\n');
}

let made: string | undefined;

/**
 * How to write a document, for a model: the format, the elements with their props, and an example,
 * in Markdown. Made from the table the checks use, so it says what they accept.
 */
export function documentReference(): string {
  made ??= [
    '# Inkoxide JSON documents',
    'A document is a tree of elements that becomes a PDF. An element is an object: its `type` is one of the names below, its props are the other keys, and `children` is a string, a number, an element, or an array of them. There are no functions and no HTML.',
    [
      '## Rules',
      '- The top element is a Document. It holds Page elements, and nothing else.',
      '- Style with Tailwind classes in `className`. What has no meaning in a PDF is an error: hover and other states, shadows, animations, filters, gradients.',
      '- A View is a flex column. Rows need `flex-row`. Put `gap-*`, `flex` and `grid` on a View, not on a Page.',
      '- A Text holds strings and runs: Text, Link, Image, PageNumber, TotalPages, PageRef, BookmarkTitle, Leader. A View cannot be in a Text.',
      '- Content flows onto new pages by itself. `"wrap": false` keeps an element on one page.',
      '- Lengths are points (72 to an inch, A4 is 595 × 842), or strings with a unit ("20mm").',
      '- Text size, colour and font come from the elements around it, as in CSS. The font families are `font-sans` (Inter) and `font-mono` (Roboto Mono).',
    ].join('\n'),
    ['## Example', '```json', JSON.stringify(EXAMPLE), '```'].join('\n'),
    [
      '## Props of the elements in the flow',
      'Each element says which it takes beyond these; Row, Cell, Header, Footer and Page take only the first four.',
      ...SHARED.map((prop) => line(prop, [])),
    ].join('\n'),
    [
      '## Props of the elements in an Svg',
      'As SVG attributes, in camelCase.',
      Object.keys(ELEMENTS.G.props).join(', '),
    ].join('\n'),
    '## Elements',
    ...Object.entries(ELEMENTS).map(([name, spec]) => section(name, spec)),
  ].join('\n\n');
  return made;
}
