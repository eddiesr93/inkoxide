/**
 * What each element of a JSON document takes: the one table the checks, the JSON Schema and the
 * reference for models are made from. TypeScript checks that it has every prop of every component
 * (`PropsByComponent`), so a prop added to the front ends is added here too.
 */
import type { PropsByComponent, SvgTextProps, TextProps } from '@inkoxide/tree';

import type { AllKeys, JsonComponent, JsonProps } from './types.ts';

/** The part of JSON Schema the props are described with. */
export interface PropSchema {
  type?: 'string' | 'number' | 'integer' | 'boolean' | 'object' | 'array';
  enum?: readonly (string | number | boolean)[];
  anyOf?: readonly PropSchema[];
  items?: PropSchema;
  minItems?: number;
  maxItems?: number;
  minimum?: number;
  maximum?: number;
  properties?: Readonly<Record<string, PropSchema>>;
  required?: readonly string[];
  additionalProperties?: boolean;
  description?: string;
}

/** An element: what it is for, its props, and which it cannot be without. */
export interface ElementSpec {
  description: string;
  props: Readonly<Record<string, PropSchema>>;
  required: readonly string[];
}

const string: PropSchema = { type: 'string' };
const number: PropSchema = { type: 'number' };
const integer: PropSchema = { type: 'integer' };
const boolean: PropSchema = { type: 'boolean' };
const numeric: PropSchema = { anyOf: [number, string] };
const oneOf = (...values: (string | number)[]): PropSchema => ({ enum: values });
const either = (...anyOf: PropSchema[]): PropSchema => ({ anyOf });
const list = (items: PropSchema, minItems?: number, maxItems?: number): PropSchema => ({
  type: 'array',
  items,
  ...(minItems !== undefined && { minItems }),
  ...(maxItems !== undefined && { maxItems }),
});
const object = (properties: Record<string, PropSchema>, required: readonly string[] = []): PropSchema => ({
  type: 'object',
  properties,
  ...(required.length > 0 && { required }),
  additionalProperties: false,
});
const about = (schema: PropSchema, description: string): PropSchema => ({ ...schema, description });

const length = about(numeric, 'Points, or a string with a unit: "20mm", "1.5cm", "1in".');
const sides = (value: PropSchema) => object({ top: value, right: value, bottom: value, left: value });

const ROLES = [
  'h1',
  'h2',
  'h3',
  'h4',
  'h5',
  'h6',
  'p',
  'section',
  'blockQuote',
  'caption',
  'figure',
  'list',
  'listItem',
  'label',
  'listBody',
  'toc',
  'tocItem',
  'artifact',
] as const;

const style = about(
  { type: 'object' },
  'CSS properties in camelCase, applied after className: { "fontSize": 12, "color": "#1e40af" }.',
);
const className = about(string, 'Tailwind CSS classes.');
const id = about(string, 'Names the element, for links ("#id") and PageRef.');
const debug = about(boolean, 'Outlines the boxes, to see the layout.');

const reserve = about(
  boolean,
  'Keeps room for it on every page, however high it is; without it, size the page margin for it.',
);
const common = { className, style, id, debug };
const breaks = either(
  oneOf('avoid', 'page-before', 'page-after', 'column-before', 'column-after'),
  object({
    before: oneOf('auto', 'page', 'column'),
    after: oneOf('auto', 'page', 'column'),
    inside: oneOf('auto', 'avoid'),
    minPresenceAhead: number,
  }),
);
const pages = about(
  either(oneOf('first', 'last', 'notFirst', 'notLast', 'odd', 'even'), list(integer, 1)),
  'The pages that paint the element: page numbers, negative from the end.',
);
const href = about(string, 'A URL, "mailto:…" or the "#id" of an element.');
const bookmark = about(
  either(
    string,
    object(
      {
        title: string,
        level: integer,
        expanded: boolean,
        zoom: either(number, oneOf('page', 'width')),
      },
      ['title'],
    ),
  ),
  'An entry of the PDF outline.',
);
const flow = {
  ...common,
  break: about(either(boolean, breaks), 'true or "page-before" starts a new page.'),
  wrap: about(boolean, 'false keeps the element on one page.'),
  minPresenceAhead: number,
  fixed: about(boolean, 'Repeats an absolutely positioned child of a Page on every page.'),
  pages,
  href,
  bookmark,
};
const { href: _href, bookmark: _bookmark, ...unlinked } = flow;
const { fixed: _fixed, ...fieldFlow } = unlinked;
const role = about(oneOf(...ROLES), 'What it is, for screen readers.');
const imageRole = oneOf('figure', 'artifact');
const alt = about(string, 'The text screen readers say for it; "" for decoration.');
const fit = oneOf('fill', 'contain', 'cover', 'none');
const src = about(
  either(string, object({ uri: string, method: string, headers: { type: 'object' }, body: string }, ['uri'])),
  'A data: URL, the id of an image given with the render, or an allowed file path or https: URL.',
);
const field = {
  ...fieldFlow,
  name: about(string, 'Unique in the document; the radio buttons of a group share it.'),
  readOnly: boolean,
  required: boolean,
  label: about(string, 'What the field is for: read by screen readers.'),
};
const align = oneOf('left', 'center', 'right');

const presentation = {
  fill: string,
  fillOpacity: numeric,
  fillRule: oneOf('nonzero', 'evenodd'),
  stroke: string,
  strokeWidth: numeric,
  strokeOpacity: numeric,
  strokeLinecap: oneOf('butt', 'round', 'square'),
  strokeLinejoin: oneOf('miter', 'round', 'bevel'),
  strokeDasharray: either(string, list(number)),
  strokeDashoffset: numeric,
  strokeMiterlimit: numeric,
  opacity: numeric,
  transform: string,
  clipPath: string,
  clipRule: oneOf('nonzero', 'evenodd'),
  markerStart: string,
  markerMid: string,
  markerEnd: string,
  visibility: oneOf('visible', 'hidden', 'collapse'),
  fontFamily: string,
  fontSize: numeric,
  fontWeight: numeric,
  fontStyle: oneOf('normal', 'italic'),
  fontStretch: numeric,
  textAnchor: oneOf('start', 'middle', 'end'),
  dominantBaseline: string,
  id: string,
};
const shape = { ...presentation, className, style };
const positions = either(number, string, list(number));
const svgText = {
  ...shape,
  x: positions,
  y: positions,
  dx: positions,
  dy: positions,
  rotate: positions,
  letterSpacing: numeric,
  wordSpacing: numeric,
  textDecoration: string,
  textLength: numeric,
  lengthAdjust: oneOf('spacing', 'spacingAndGlyphs'),
  direction: oneOf('ltr', 'rtl'),
  writingMode: oneOf('horizontal-tb', 'vertical-rl', 'vertical-lr', 'sideways-rl', 'sideways-lr'),
  textOrientation: oneOf('mixed', 'upright', 'sideways'),
  fontFeatureSettings: string,
  fontVariant: string,
  fontKerning: oneOf('auto', 'normal', 'none'),
};
const { writingMode: _writingMode, ...svgSpan } = svgText;
const { x: _x, y: _y, dx: _dx, dy: _dy, rotate: _rotate, ...svgOnPath } = svgSpan;
const gradient = {
  id: string,
  x1: numeric,
  y1: numeric,
  x2: numeric,
  y2: numeric,
  cx: numeric,
  cy: numeric,
  r: numeric,
  fx: numeric,
  fy: numeric,
  fr: numeric,
  gradientUnits: oneOf('userSpaceOnUse', 'objectBoundingBox'),
  gradientTransform: string,
};
const drawingBox = {
  className,
  style,
  id: string,
  pages,
  break: breaks,
  href,
  fixed: boolean,
  debug,
  alt,
  role: imageRole,
};
const { id: _id, ...codeBox } = drawingBox;

type PropsOf<P> = Readonly<Record<AllKeys<P>, PropSchema>>;
type RequiredKeys<P> = P extends unknown
  ? { [K in keyof P]-?: Record<never, never> extends Pick<P, K> ? never : K }[keyof P]
  : never;
interface Spec<P> {
  description: string;
  props: PropsOf<P>;
  required: readonly (string & RequiredKeys<P>)[];
}

type FlowText = Omit<TextProps, 'children' | 'render' | 'hyphenationCallback'>;
type SvgText = Omit<SvgTextProps, 'children'>;

/** The elements by the name in their `type`; `Text` is the one of the page's flow. */
export const ELEMENTS: Readonly<Record<JsonComponent, ElementSpec>> = {
  Document: {
    description: 'The top element. Holds Page elements.',
    props: {
      title: string,
      author: string,
      subject: string,
      keywords: string,
      creator: string,
      producer: string,
      lang: about(string, 'The language, as "en-US"; also picks hyphenation.'),
      creationDate: about(string, 'RFC 3339. Leave it out for the same bytes each time.'),
      pageMode: oneOf('useNone', 'useOutlines', 'useThumbs', 'fullScreen', 'useAttachments'),
      pageLayout: oneOf(
        'singlePage',
        'oneColumn',
        'twoColumnLeft',
        'twoColumnRight',
        'twoPageLeft',
        'twoPageRight',
      ),
      fallbackFonts: list(string),
      debug,
      pdfA: about(either(boolean, oneOf('1b', '2b', '2a', '3b', '3a')), 'Writes PDF/A, for archiving.'),
      flattenAlpha: boolean,
      userPassword: string,
      ownerPassword: string,
      permissions: object({
        printing: oneOf('lowResolution', 'highResolution'),
        modifying: boolean,
        copying: boolean,
        annotating: boolean,
        fillingForms: boolean,
        contentAccessibility: boolean,
        documentAssembly: boolean,
      }),
      entropy: boolean,
      tagged: about(boolean, 'Adds the structure screen readers use.'),
      pdfUA: about(either(boolean, oneOf('1', '2')), 'Writes PDF/UA: needs title, lang, alt and labels.'),
      attachments: list(
        object(
          {
            name: string,
            data: about(string, 'The text of the file, or its bytes in base64 with encoding: "base64".'),
            encoding: oneOf('base64'),
            mimeType: string,
            description: string,
            relationship: oneOf('source', 'data', 'alternative', 'supplement', 'unspecified'),
            modified: string,
          },
          ['name', 'data'],
        ),
      ),
      xmpExtensions: list({ type: 'object' }),
    },
    required: [],
  } satisfies Spec<JsonProps<'Document'>>,
  Page: {
    description:
      'A page, or as many as its content needs. Its padding is the page margin. For flex, grid or gap, put a View in it.',
    props: {
      size: about(
        either(
          string,
          number,
          list(numeric, 1, 2),
          object({ width: numeric, height: numeric }, ['width', 'height']),
        ),
        '"A4" (the default), "Letter", "A5-landscape", or [width, height].',
      ),
      orientation: oneOf('portrait', 'landscape'),
      margin: either(length, sides(length)),
      footnoteRule: about(
        either({ enum: [false] }, object({ width: length, color: string })),
        'The line above footnotes; false for none.',
      ),
      className: about(string, 'Text classes, a background and padding (the page margin) only.'),
      style,
      debug,
    },
    required: [],
  } satisfies Spec<JsonProps<'Page'>>,
  PdfPages: {
    description:
      'The pages of a PDF file, as they are, each a page of the document. Directly in the Document, beside Page elements. Holds only a Header and a Footer.',
    props: {
      src,
      from: about(integer, 'The first page to take, from 1.'),
      to: about(integer, 'The last page to take.'),
      alt,
      debug,
    },
    required: ['src'],
  } satisfies Spec<JsonProps<'PdfPages'>>,
  Header: {
    description:
      'Repeats at the top of every page, in its margin, lined up with the content. Directly in a Page.',
    props: { reserve, ...common },
    required: [],
  } satisfies Spec<JsonProps<'Header'>>,
  Footer: {
    description: 'As Header, at the bottom of every page.',
    props: { reserve, ...common },
    required: [],
  } satisfies Spec<JsonProps<'Footer'>>,
  View: {
    description: 'A box: a flex column unless its classes say otherwise (flex-row, grid).',
    props: { ...flow, role, alt },
    required: [],
  } satisfies Spec<JsonProps<'View'>>,
  Text: {
    description: 'A paragraph; inside another Text, a run of it (bold, coloured, linked).',
    props: {
      ...flow,
      role: about(role, 'What it is, for screen readers: "h1" to "h6" for headings.'),
      hyphenate: boolean,
      lang: string,
      dir: oneOf('ltr', 'rtl', 'auto'),
      orphans: integer,
      widows: integer,
      hyphenationPenalty: number,
    },
    required: [],
  } satisfies Spec<FlowText>,
  Link: {
    description: 'A clickable box, or a run of a Text.',
    props: { ...flow, hitSlop: either(number, sides(number)), role, alt },
    required: ['href'],
  } satisfies Spec<JsonProps<'Link'>>,
  Image: {
    description: 'An image. Give it a width or a height in its classes.',
    props: {
      ...flow,
      src,
      page: about(integer, 'With a PDF as src: the page to show, from 1.'),
      fit,
      alt,
      role: imageRole,
    },
    required: ['src'],
  } satisfies Spec<JsonProps<'Image'>>,
  ImageBackground: {
    description: 'A box with an image behind its children.',
    props: { ...flow, src, fit },
    required: ['src'],
  } satisfies Spec<JsonProps<'ImageBackground'>>,
  Table: {
    description: 'A table. Holds Row elements, each with a Cell for each column.',
    props: {
      ...flow,
      columns: about(list(numeric, 1), 'A width for each column: points, "1fr" or "auto".'),
      headerRows: about(integer, 'The first rows, repeated on every page of the table.'),
    },
    required: ['columns'],
  } satisfies Spec<JsonProps<'Table'>>,
  Row: {
    description: 'A row of a Table. Holds Cell elements.',
    props: { ...common, minHeight: number },
    required: [],
  } satisfies Spec<JsonProps<'Row'>>,
  Cell: {
    description: 'A cell of a Row.',
    props: {
      ...common,
      colSpan: integer,
      rowSpan: integer,
      verticalAlign: oneOf('top', 'middle', 'bottom'),
      header: about(boolean, 'It heads its row, for screen readers.'),
    },
    required: [],
  } satisfies Spec<JsonProps<'Cell'>>,
  PageNumber: {
    description: 'The number of the page, inside a Text.',
    props: {},
    required: [],
  },
  TotalPages: {
    description: 'How many pages the document has, inside a Text.',
    props: {},
    required: [],
  },
  PageRef: {
    description: 'The number of the page an element is on, inside a Text.',
    props: { to: about(string, 'The "#id" of the element.') },
    required: ['to'],
  } satisfies Spec<JsonProps<'PageRef'>>,
  BookmarkTitle: {
    description: 'The title of the current bookmark, inside a Text: a running title.',
    props: { level: integer },
    required: [],
  } satisfies Spec<JsonProps<'BookmarkTitle'>>,
  Leader: {
    description: 'Dots that fill the rest of the line, inside a Text: for a table of contents.',
    props: { pattern: string },
    required: [],
  } satisfies Spec<JsonProps<'Leader'>>,
  Footnote: {
    description:
      'A small number in a Text, and the note it holds at the bottom of the page. Holds what a Text does. Numbered by itself.',
    props: { ...common, mark: about(string, 'Another mark than the number: "*".'), lang: string },
    required: [],
  } satisfies Spec<JsonProps<'Footnote'>>,
  PageBreak: {
    description: 'Starts a new page.',
    props: { id },
    required: [],
  } satisfies Spec<JsonProps<'PageBreak'>>,
  Spacer: {
    description: 'Empty room.',
    props: { ...common, height: length, width: length },
    required: [],
  } satisfies Spec<JsonProps<'Spacer'>>,
  FieldSet: {
    description: 'A box that puts its name in front of the names of the form fields in it.',
    props: { ...flow, role, alt, name: string },
    required: ['name'],
  } satisfies Spec<JsonProps<'FieldSet'>>,
  Note: {
    description: 'A comment a reader opens from an icon. Holds strings.',
    props: {
      ...unlinked,
      author: string,
      open: boolean,
      icon: oneOf('note', 'comment', 'key', 'help', 'newParagraph', 'paragraph', 'insert'),
    },
    required: [],
  } satisfies Spec<JsonProps<'Note'>>,
  Attachment: {
    description: 'An icon that opens a file of the Document’s attachments. Holds strings.',
    props: {
      ...unlinked,
      file: about(string, 'The name of the file in attachments.'),
      icon: oneOf('pushPin', 'paperclip', 'graph', 'tag'),
    },
    required: ['file'],
  } satisfies Spec<JsonProps<'Attachment'>>,
  QRCode: {
    description: 'A QR code, in the text colour.',
    props: { ...codeBox, value: string, level: oneOf('L', 'M', 'Q', 'H'), size: length },
    required: ['value', 'size'],
  } satisfies Spec<JsonProps<'QRCode'>>,
  Barcode: {
    description: 'A barcode, in the text colour.',
    props: {
      ...codeBox,
      symbology: oneOf('code128', 'ean13', 'upca', 'datamatrix', 'pdf417'),
      value: string,
      width: length,
      height: length,
    },
    required: ['symbology', 'value', 'width'],
  } satisfies Spec<JsonProps<'Barcode'>>,
  TextField: {
    description: 'A form field for text.',
    props: {
      ...field,
      value: string,
      multiline: boolean,
      password: boolean,
      maxLength: integer,
      format: object(
        {
          type: oneOf('number', 'percent', 'date', 'time', 'zip', 'zipPlus4', 'phone', 'ssn'),
          decimals: integer,
          separators: oneOf('1,234.56', '1234.56', '1.234,56', '1234,56'),
          negative: oneOf('minus', 'red', 'parens', 'parensRed'),
          currency: string,
          currencyBefore: boolean,
          pattern: string,
        },
        ['type'],
      ),
      noSpell: boolean,
      align,
    },
    required: ['name'],
  } satisfies Spec<JsonProps<'TextField'>>,
  Checkbox: {
    description: 'A form checkbox.',
    props: { ...field, checked: boolean, value: string, mark: oneOf('check', 'cross') },
    required: ['name'],
  } satisfies Spec<JsonProps<'Checkbox'>>,
  Radio: {
    description: 'A radio button; the buttons of a group have the same name.',
    props: { ...field, value: string, checked: boolean },
    required: ['name', 'value'],
  } satisfies Spec<JsonProps<'Radio'>>,
  Select: {
    description: 'A form drop-down.',
    props: {
      ...field,
      options: list(string),
      select: about(list(string), 'Another name of options.'),
      value: string,
      sort: boolean,
      edit: about(boolean, 'A value can be typed too.'),
      noSpell: boolean,
      align,
    },
    required: ['name'],
  } satisfies Spec<JsonProps<'Select'>>,
  List: {
    description: 'A form list box. For a bulleted list, use View and Text.',
    props: {
      ...field,
      options: list(string),
      select: about(list(string), 'Another name of options.'),
      value: either(string, list(string)),
      multiSelect: boolean,
      sort: boolean,
      align,
    },
    required: ['name'],
  } satisfies Spec<JsonProps<'List'>>,
  SignatureField: {
    description: 'An empty field to sign in a PDF viewer.',
    props: field,
    required: ['name'],
  } satisfies Spec<JsonProps<'SignatureField'>>,
  Svg: {
    description: 'A vector drawing. Holds the SVG elements below and Text.',
    props: {
      ...presentation,
      ...drawingBox,
      width: length,
      height: length,
      viewBox: string,
      preserveAspectRatio: string,
    },
    required: ['width', 'height'],
  } satisfies Spec<JsonProps<'Svg'>>,
  G: {
    description: 'A group of SVG elements.',
    props: shape,
    required: [],
  } satisfies Spec<JsonProps<'G'>>,
  Path: {
    description: 'An SVG path.',
    props: { ...shape, d: string },
    required: ['d'],
  } satisfies Spec<JsonProps<'Path'>>,
  Rect: {
    description: 'An SVG rectangle.',
    props: { ...shape, x: numeric, y: numeric, width: numeric, height: numeric, rx: numeric, ry: numeric },
    required: ['width', 'height'],
  } satisfies Spec<JsonProps<'Rect'>>,
  Circle: {
    description: 'An SVG circle.',
    props: { ...shape, cx: numeric, cy: numeric, r: numeric },
    required: ['r'],
  } satisfies Spec<JsonProps<'Circle'>>,
  Ellipse: {
    description: 'An SVG ellipse.',
    props: { ...shape, cx: numeric, cy: numeric, rx: numeric, ry: numeric },
    required: ['rx', 'ry'],
  } satisfies Spec<JsonProps<'Ellipse'>>,
  Line: {
    description: 'An SVG line.',
    props: { ...shape, x1: numeric, y1: numeric, x2: numeric, y2: numeric },
    required: ['x1', 'y1', 'x2', 'y2'],
  } satisfies Spec<JsonProps<'Line'>>,
  Polyline: {
    description: 'SVG lines between points.',
    props: { ...shape, points: either(string, list(number)) },
    required: ['points'],
  } satisfies Spec<JsonProps<'Polyline'>>,
  Polygon: {
    description: 'A closed SVG shape between points.',
    props: { ...shape, points: either(string, list(number)) },
    required: ['points'],
  } satisfies Spec<JsonProps<'Polygon'>>,
  Defs: {
    description: 'SVG elements to refer to: gradients, clip paths, markers.',
    props: {},
    required: [],
  },
  ClipPath: {
    description: 'An SVG clip path.',
    props: { id: string, clipPathUnits: oneOf('userSpaceOnUse', 'objectBoundingBox') },
    required: ['id'],
  } satisfies Spec<JsonProps<'ClipPath'>>,
  Marker: {
    description: 'An SVG marker, for the ends of lines.',
    props: {
      ...shape,
      viewBox: string,
      preserveAspectRatio: string,
      refX: numeric,
      refY: numeric,
      markerWidth: numeric,
      markerHeight: numeric,
      orient: numeric,
      markerUnits: oneOf('strokeWidth', 'userSpaceOnUse'),
    },
    required: ['id'],
  } satisfies Spec<JsonProps<'Marker'>>,
  Tspan: {
    description: 'A run of SVG text.',
    props: { ...svgSpan, baselineShift: numeric, alignmentBaseline: string },
    required: [],
  } satisfies Spec<JsonProps<'Tspan'>>,
  TextPath: {
    description: 'SVG text along a path.',
    props: {
      ...svgOnPath,
      href: string,
      path: string,
      startOffset: numeric,
      side: oneOf('left', 'right'),
      method: oneOf('align', 'stretch'),
      spacing: oneOf('auto', 'exact'),
    },
    required: [],
  } satisfies Spec<JsonProps<'TextPath'>>,
  LinearGradient: {
    description: 'An SVG linear gradient. Holds Stop elements.',
    props: gradient,
    required: ['id'],
  } satisfies Spec<PropsWithoutChildren<'LinearGradient'>>,
  RadialGradient: {
    description: 'An SVG radial gradient. Holds Stop elements.',
    props: gradient,
    required: ['id'],
  } satisfies Spec<PropsWithoutChildren<'RadialGradient'>>,
  Stop: {
    description: 'A colour of an SVG gradient.',
    props: { offset: numeric, stopColor: string, stopOpacity: numeric },
    required: ['offset', 'stopColor'],
  } satisfies Spec<JsonProps<'Stop'>>,
};

type PropsWithoutChildren<K extends keyof PropsByComponent> = Omit<PropsByComponent[K], 'children'>;

/** A `Text` inside an `Svg`. */
export const SVG_TEXT: ElementSpec = {
  description: 'Text in a drawing, at x and y.',
  props: svgText,
  required: [],
} satisfies Spec<SvgText>;

/** The `style` of an element inside an `Svg`: the attributes CSS can set. */
export const SVG_STYLE: PropSchema = {
  type: 'object',
  properties: Object.fromEntries(
    Object.entries(svgText).filter(
      ([key]) =>
        !['x', 'y', 'dx', 'dy', 'rotate', 'textLength', 'lengthAdjust', 'id', 'className', 'style'].includes(
          key,
        ),
    ),
  ),
};
