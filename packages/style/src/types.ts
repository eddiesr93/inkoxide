import type {
  BorderStyles,
  BoxShadow as SchemaBoxShadow,
  Break,
  ColumnRule as SchemaColumnRule,
  GradientStop as SchemaGradientStop,
  GridPlacement,
  ImageNode,
  LinearGradient,
  ObjectPosition,
  RadialGradient,
  ShapeOutside,
  Style,
  TableCell,
  TemplateTrack,
  TextRun,
  TrackSize,
  TransformOp,
} from '@inkoxide/schema';

import type { FontFeatures, FontVariations } from './features.ts';

/** RGBA floats in [0, 1], the engine's colour format. */
export type Color = [number, number, number, number];
/** A colour, or CSS `currentColor` (resolved against the inherited text colour by the tree builder). */
export type ColorValue = Color | 'currentColor';
/** Points, a percentage string (`"50%"`) or `"auto"`. */
export type Len = number | `${number}%` | 'auto';
/** Points or a percentage string. */
export type LenPercent = number | `${number}%`;

/**
 * Line height before inheritance is resolved. A length (`leading-6`) only becomes the engine's
 * multiplier once the text size is known, so the tree builder converts `{ pt }` to `pt / fontSize`.
 */
export type LineHeight = { mult: number } | { pt: number };
/** Letter spacing before inheritance is resolved: `em` needs the run's font size. */
export type LetterSpacing = { pt: number } | { em: number };

export type TextAlign = NonNullable<Style['textAlign']>;
export type TextDecoration = NonNullable<TextRun['decoration']>;
/** Not in the schema: the tree builder transforms the text itself. */
export type TextTransform = 'none' | 'uppercase' | 'lowercase' | 'capitalize';
export type WhiteSpace = NonNullable<Style['whiteSpace']>;
export type TextWrap = NonNullable<Style['textWrap']>;
export type BorderStyle = Extract<BorderStyles, string>;
export const BORDER_STYLES = ['solid', 'dashed', 'dotted'] as const satisfies readonly BorderStyle[];
export type DecorationStyle = NonNullable<TextRun['decorationStyle']>;
export type ObjectFit = NonNullable<ImageNode['objectFit']>;
export const OBJECT_FITS = ['fill', 'contain', 'cover', 'none'] as const satisfies readonly ObjectFit[];
export type Direction = NonNullable<Style['direction']>;
/** Where a run sits on its line: `verticalAlign` on a `Text` (on a `Cell`, it is `top`, `middle` or `bottom`). */
export type RunAlign = NonNullable<TextRun['verticalAlign']>;
export const RUN_ALIGNS = ['baseline', 'super', 'sub'] as const satisfies readonly RunAlign[];

export type { ObjectPosition, ShapeOutside, TransformOp };

/** A colour of a gradient, which may be `currentColor`, and its place from 0 to 1. */
export type GradientStop = Omit<SchemaGradientStop, 'color'> & { color: ColorValue };
/** The schema's gradient, its colours not yet resolved. */
export type Gradient =
  | { linear: Omit<LinearGradient, 'stops'> & { stops: GradientStop[] } }
  | { radial: Omit<RadialGradient, 'stops'> & { stops: GradientStop[] } };
/** The schema's shadow, its colour not yet resolved. */
export type BoxShadow = Omit<SchemaBoxShadow, 'color'> & { color: ColorValue };

/** The schema's line between columns, its colour not yet resolved. */
export type ColumnRule = Omit<SchemaColumnRule, 'color'> & { color: ColorValue };

/**
 * The style of one element, flattened: what `tw()` reads from a class string and the React tree
 * builder from a `style` prop, before it becomes the schema's style. Edges are separate keys so
 * that `px-4 pt-2` merge without allocating objects; the tree builder folds them into the
 * schema's `{ top, right, … }`.
 *
 * Text properties (the `TEXT_INHERITED` keys) cascade from `Page` to `View` to `Text` to nested
 * `Text`. Everything else applies to the element that carries the class only.
 */
export interface FlatStyle {
  display?: Style['display'];
  flexDirection?: Style['flexDirection'];
  flexWrap?: Style['flexWrap'];
  justifyContent?: Style['justifyContent'];
  alignItems?: Style['alignItems'];
  alignSelf?: Style['alignSelf'];
  alignContent?: Style['alignContent'];
  justifyItems?: Style['justifyItems'];
  justifySelf?: Style['justifySelf'];
  flexGrow?: number;
  flexShrink?: number;
  flexBasis?: Len;
  rowGap?: LenPercent;
  columnGap?: LenPercent;
  /** Sets the children in columns: how many, or at most, with a `columnWidth`. */
  columnCount?: number | 'auto';
  /** Sets the children in as many columns as fit at least this wide. */
  columnWidth?: number | 'auto';
  /** The line between columns. */
  columnRule?: ColumnRule | 'none';
  /** Where the element starts and ends a page or a column, as its `break` prop. */
  breakBefore?: Break['before'];
  breakAfter?: Break['after'];
  breakInside?: Break['inside'];
  /** Whether each part of a box split across pages has its padding and border. */
  boxDecorationBreak?: Style['boxDecorationBreak'];
  width?: Len;
  height?: Len;
  minWidth?: Len;
  minHeight?: Len;
  maxWidth?: Len;
  maxHeight?: Len;
  aspectRatio?: number;
  paddingTop?: LenPercent;
  paddingRight?: LenPercent;
  paddingBottom?: LenPercent;
  paddingLeft?: LenPercent;
  marginTop?: Len;
  marginRight?: Len;
  marginBottom?: Len;
  marginLeft?: Len;
  position?: Style['position'];
  insetTop?: Len;
  insetRight?: Len;
  insetBottom?: Len;
  insetLeft?: Len;
  gridTemplateColumns?: TemplateTrack[];
  gridTemplateRows?: TemplateTrack[];
  gridAutoColumns?: TrackSize[];
  gridAutoRows?: TrackSize[];
  gridAutoFlow?: Style['gridAutoFlow'];
  gridColumn?: GridPlacement;
  gridRow?: GridPlacement;
  overflow?: Style['overflow'];
  /** Floats the element to a side of its column parent; text after it wraps beside it. */
  float?: Style['float'];
  /** Moves the element below the floats before it on these sides. */
  clear?: Style['clear'];
  /** Floats only: the shape the lines beside the float wrap around, as CSS `shape-outside`. */
  shapeOutside?: ShapeOutside;
  /** Floats with a `shapeOutside` only: the points lines keep from the shape. */
  shapeMargin?: number;
  backgroundColor?: ColorValue;
  /** Over `backgroundColor`, and under the image of an `ImageBackground`. */
  backgroundGradient?: Gradient | 'none';
  /** The shadows of the box, the first on top; an empty list for none. */
  boxShadow?: BoxShadow[];
  opacity?: number;
  borderTopWidth?: number;
  borderRightWidth?: number;
  borderBottomWidth?: number;
  borderLeftWidth?: number;
  borderTopColor?: ColorValue;
  borderRightColor?: ColorValue;
  borderBottomColor?: ColorValue;
  borderLeftColor?: ColorValue;
  /** One radius for every corner; the corner keys below override it. */
  borderRadius?: number;
  borderTopLeftRadius?: number;
  borderTopRightRadius?: number;
  borderBottomRightRadius?: number;
  borderBottomLeftRadius?: number;
  /** One style for every side; the side keys below override it. */
  borderStyle?: BorderStyle;
  borderTopStyle?: BorderStyle;
  borderRightStyle?: BorderStyle;
  borderBottomStyle?: BorderStyle;
  borderLeftStyle?: BorderStyle;
  /**
   * CSS's individual transform properties and `transform`. The tree builder composes them in
   * CSS order: `translate`, `rotate`, `scale`, then the `transform` list.
   */
  rotate?: number;
  translate?: [LenPercent, LenPercent];
  scale?: [number, number];
  transform?: TransformOp[];
  transformOrigin?: [LenPercent, LenPercent];
  zIndex?: number;
  borderCollapse?: Style['borderCollapse'];
  /** Points: one for both directions, or `[x, y]`. */
  borderSpacing?: number | [number, number];
  /**
   * A cell's content (`top`, `middle`, `bottom`), a run on its line (`super`, `sub`), or an image
   * in a line (`text-top`, `text-bottom`, a number of points, and the others).
   */
  verticalAlign?: TableCell['verticalAlign'] | RunAlign;
  /** How an `Image` or `ImageBackground` fills its box: the image's `fit`. */
  objectFit?: ObjectFit;
  /** Where a fitted `Image` or `ImageBackground` image sits in its box: the image's `objectPosition`. */
  objectPosition?: ObjectPosition;

  fontFamily?: string[];
  fontWeight?: number;
  fontStyle?: 'normal' | 'italic';
  /** A percentage of the normal width (`font-stretch`): a variable font draws it on `wdth`. */
  fontStretch?: number;
  fontSize?: number;
  color?: Color;
  lineHeight?: LineHeight;
  letterSpacing?: LetterSpacing;
  textAlign?: TextAlign;
  textDecoration?: TextDecoration;
  decorationColor?: Color;
  /** Points. */
  decorationThickness?: number;
  decorationStyle?: DecorationStyle;
  textTransform?: TextTransform;
  whiteSpace?: WhiteSpace;
  /**
   * How lines break: first fit (`wrap`), even lines over the paragraph (`pretty`), or first fit
   * in lines of about the same length (`balance`).
   */
  textWrap?: TextWrap;
  hyphenate?: boolean;
  /** How much `pretty` avoids hyphens: 0 to 10 000 (no hyphenation), default 50. */
  hyphenationPenalty?: number;
  /** Points or a percentage of the paragraph's width; negative for a hanging indent. */
  textIndent?: LenPercent;
  direction?: Direction;
  orphans?: number;
  widows?: number;
  /** OpenType features (`font-feature-settings`); they win over `fontVariantNumeric`'s. */
  fontFeatureSettings?: FontFeatures;
  /** The features `font-variant-numeric` turns on (`tabular-nums`: `tnum`). */
  fontVariantNumeric?: FontFeatures;
  /** A variable font's axis values (`font-variation-settings`); `wght` wins over `fontWeight`. */
  fontVariationSettings?: FontVariations;

  maxLines?: number;
  ellipsis?: boolean;

  /**
   * Under the style of every child but the last (`space-y-4`, `divide-y`): set by classes only.
   */
  between?: FlatStyle;

  /** How shapes and SVG text are filled (`fill-*`); `none` leaves them empty. */
  fill?: ColorValue | 'none';
  /** How shapes and SVG text are stroked (`stroke-*`); `none` leaves them unstroked. */
  stroke?: ColorValue | 'none';
  /** The stroke's width in the drawing's units (`stroke-<n>`). */
  strokeWidth?: number;
}

export type FlatStyleKey = keyof FlatStyle;

/**
 * Keys that cascade to descendants, like inherited CSS properties. The React tree builder's text
 * context follows this list, so a key added here is inherited without other changes.
 */
export const TEXT_INHERITED = [
  'fontFamily',
  'fontWeight',
  'fontStyle',
  'fontStretch',
  'fontSize',
  'color',
  'lineHeight',
  'letterSpacing',
  'textAlign',
  'textDecoration',
  'decorationColor',
  'decorationThickness',
  'decorationStyle',
  'textTransform',
  'whiteSpace',
  'textWrap',
  'hyphenate',
  'hyphenationPenalty',
  'textIndent',
  'direction',
  'orphans',
  'widows',
  'fontFeatureSettings',
  'fontVariantNumeric',
  'fontVariationSettings',
] as const satisfies readonly FlatStyleKey[];

/** Keys that only mean something on a `Text` node. */
export const TEXT_ONLY = ['maxLines', 'ellipsis'] as const satisfies readonly FlatStyleKey[];

/** Keys that only mean something on the elements inside an `<Svg>`. */
export const SVG_ONLY = ['fill', 'stroke', 'strokeWidth'] as const satisfies readonly FlatStyleKey[];
