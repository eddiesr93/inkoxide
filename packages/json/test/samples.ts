import type { JsonDocument } from '../src/index.ts';

const PIXEL =
  'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==';
/** A PDF of one page of 60 by 80 points, with a gray bar. */
const TERMS =
  'data:application/pdf;base64,JVBERi0xLjcKMSAwIG9iajw8L1R5cGUvQ2F0YWxvZy9QYWdlcyAyIDAgUj4+CmVuZG9iagoyIDAgb2JqPDwvVHlwZS9QYWdlcy9Db3VudCAxL0tpZHNbMyAwIFJdPj4KZW5kb2JqCjMgMCBvYmo8PC9UeXBlL1BhZ2UvUGFyZW50IDIgMCBSL01lZGlhQm94WzAgMCA2MCA4MF0vQ29udGVudHMgNCAwIFI+PgplbmRvYmoKNCAwIG9iajw8L0xlbmd0aCAyMT4+c3RyZWFtCjAuNiBnIDkgNjAgNDAgNSByZSBmIAplbmRzdHJlYW0KZW5kb2JqCnhyZWYKMCA1CjAwMDAwMDAwMDAgNjU1MzUgZiAKMDAwMDAwMDAwOSAwMDAwMCBuIAowMDAwMDAwMDUzIDAwMDAwIG4gCjAwMDAwMDAxMDMgMDAwMDAgbiAKMDAwMDAwMDE4MCAwMDAwMCBuIAp0cmFpbGVyPDwvU2l6ZSA1L1Jvb3QgMSAwIFI+PgpzdGFydHhyZWYKMjQ3CiUlRU9GCg==';

const cell = (children: string) => ({ type: 'Cell', className: 'p-2', children }) as const;

/** Documents that use every element between them. */
export const SAMPLES: Record<string, JsonDocument> = {
  report: {
    type: 'Document',
    title: 'Report',
    lang: 'en',
    children: {
      type: 'Page',
      size: 'A5',
      className: 'px-8 py-16',
      children: [
        {
          type: 'Header',
          className: 'text-xs',
          children: { type: 'Text', children: { type: 'BookmarkTitle' } },
        },
        {
          type: 'Footer',
          className: 'text-right',
          children: { type: 'Text', children: [{ type: 'PageNumber' }, '/', { type: 'TotalPages' }] },
        },
        { type: 'Text', children: ['Totals', { type: 'Leader' }, { type: 'PageRef', to: '#totals' }] },
        {
          type: 'View',
          className: 'columns-2',
          children: { type: 'Text', children: ['Sum', { type: 'Footnote', children: 'In euros.' }] },
        },
        { type: 'PageBreak' },
        { type: 'Text', role: 'h1', id: 'totals', bookmark: 'Totals', children: 'Totals' },
        { type: 'Spacer', height: '1cm' },
        {
          type: 'Table',
          columns: ['1fr', 'auto', 60],
          headerRows: 1,
          children: [
            { type: 'Row', children: [cell('a'), cell('b'), cell('c')] },
            { type: 'Row', children: [{ type: 'Cell', colSpan: 3, children: 'wide' }] },
          ],
        },
        { type: 'Link', href: 'https://inkoxide.dev', children: 'inkoxide.dev' },
        { type: 'Image', src: PIXEL, className: 'w-4 h-4', alt: '' },
        { type: 'ImageBackground', src: PIXEL, className: 'h-4', children: 'over' },
        { type: 'View', className: 'flex-row gap-2', children: { type: 'Note', children: 'Check this' } },
      ],
    },
  },
  contract: {
    type: 'Document',
    children: [
      { type: 'Page', children: { type: 'Image', src: TERMS, page: 1, className: 'w-20' } },
      {
        type: 'PdfPages',
        src: TERMS,
        from: 1,
        to: 1,
        alt: 'The terms',
        children: { type: 'Footer', children: { type: 'Text', children: { type: 'PageNumber' } } },
      },
    ],
  },
  form: {
    type: 'Document',
    attachments: [{ name: 'data.txt', data: 'hello' }],
    children: {
      type: 'Page',
      children: {
        type: 'FieldSet',
        name: 'person',
        className: 'gap-2',
        children: [
          { type: 'TextField', name: 'name', value: 'Ada', label: 'Name' },
          { type: 'Checkbox', name: 'ok', checked: true },
          { type: 'Radio', name: 'size', value: 'small' },
          { type: 'Select', name: 'country', options: ['France', 'Spain'], value: 'Spain' },
          { type: 'List', name: 'tags', options: ['a', 'b'], multiSelect: true, value: ['a', 'b'] },
          { type: 'SignatureField', name: 'signature' },
          { type: 'Attachment', file: 'data.txt' },
        ],
      },
    },
  },
  drawing: {
    type: 'Document',
    children: {
      type: 'Page',
      children: [
        { type: 'QRCode', value: 'https://inkoxide.dev', size: 60 },
        { type: 'Barcode', symbology: 'code128', value: 'INK-42', width: 120 },
        {
          type: 'Svg',
          width: 200,
          height: 100,
          viewBox: '0 0 200 100',
          children: [
            {
              type: 'Defs',
              children: [
                {
                  type: 'LinearGradient',
                  id: 'fade',
                  children: [
                    { type: 'Stop', offset: 0, stopColor: 'red' },
                    { type: 'Stop', offset: 1, stopColor: 'blue' },
                  ],
                },
                {
                  type: 'RadialGradient',
                  id: 'glow',
                  children: { type: 'Stop', offset: 0, stopColor: 'white' },
                },
                { type: 'ClipPath', id: 'clip', children: { type: 'Circle', cx: 50, cy: 50, r: 40 } },
                { type: 'Marker', id: 'dot', children: { type: 'Circle', cx: 1, cy: 1, r: 1 } },
              ],
            },
            {
              type: 'G',
              clipPath: 'url(#clip)',
              children: [
                { type: 'Rect', x: 0, y: 0, width: 50, height: 50, fill: 'url(#fade)' },
                { type: 'Ellipse', cx: 50, cy: 50, rx: 20, ry: 10, style: { fill: 'teal' } },
                { type: 'Path', d: 'M0 0 L10 10', stroke: 'black', markerEnd: 'url(#dot)' },
                { type: 'Line', x1: 0, y1: 0, x2: 10, y2: 10, className: 'stroke-red-500' },
                { type: 'Polyline', points: '0,0 10,10 20,0' },
                { type: 'Polygon', points: [0, 0, 10, 10, 20, 0] },
              ],
            },
            {
              type: 'Text',
              x: 10,
              y: 20,
              children: ['a', { type: 'Tspan', baselineShift: 'super', children: '2' }],
            },
            {
              type: 'Text',
              children: { type: 'TextPath', path: 'M0 90 L200 90', children: 'along' },
            },
          ],
        },
      ],
    },
  },
};
