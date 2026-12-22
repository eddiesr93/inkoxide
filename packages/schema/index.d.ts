/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Id".
 */
export type Id = string;
/**
 * A page side in points, more than 0 and at most 14400 (200 inches), the largest page PDF viewers take.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "PageLength".
 */
export type PageLength = number;
/**
 * One value for every side, or one per side (a missing side is 0).
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "EdgesNumber".
 */
export type EdgesNumber =
  | NonNegative
  | {
      top?: NonNegative;
      right?: NonNegative;
      bottom?: NonNegative;
      left?: NonNegative;
    };
/**
 * A non-negative number of at most 1000000.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "NonNegative".
 */
export type NonNegative = number;
/**
 * A colour: `[r, g, b, a]`, each in [0, 1], or a CSS colour string: `#rgb`, `#rgba`, `#rrggbb`, `#rrggbbaa`, or `rgb()` / `rgba()` with three channels (numbers 0 to 255 or percentages) and an optional alpha (a number 0 to 1 or a percentage), separated by commas, or by spaces with the alpha after `/`. A value past its range is clamped, as in CSS.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Color".
 */
export type Color = [number, number, number, number] | string;
/**
 * A development aid: draws the element's boxes on top of the page, its margin (orange), border (yellow) and padding (green) as light fills and its content box as a blue outline, with its border-box size in points as a small label. On a text node it also outlines each line: its line box (dashed), its baseline, and the glyphs of each run on it, from the run font's ascender to its descender. The label is drawn with lines, so no text is added to the document. A box split across pages is drawn on each page it crosses. It changes the output: leave it off in production.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Debug".
 */
export type Debug = boolean;
/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Node".
 */
export type Node =
  | BoxNode
  | TextNode
  | ImageNode
  | TableNode
  | PageBreakNode
  | SpacerNode
  | FieldNode
  | NoteNode
  | AttachmentNode;
/**
 * A `Length` that is not negative: points (at most 1000000), a percentage of the containing block (at most 10000%), or "auto". A percentage height needs a containing block with a definite height, as for `Length`.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "NonNegativeLength".
 */
export type NonNegativeLength = number | NonNegativePercent | 'auto';
/**
 * A percentage within [0%, 10000%], like `"50%"`.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "NonNegativePercent".
 */
export type NonNegativePercent = string;
/**
 * A `LengthPercent` that is not negative: points (at most 1000000) or a percentage (at most 10000%), of what `LengthPercent` says.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "NonNegativeLengthPercent".
 */
export type NonNegativeLengthPercent = number | NonNegativePercent;
/**
 * Padding: one `NonNegativeLengthPercent` for every side, or one per side.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "EdgesLengthPercent".
 */
export type EdgesLengthPercent =
  | NonNegativeLengthPercent
  | {
      top?: NonNegativeLengthPercent;
      right?: NonNegativeLengthPercent;
      bottom?: NonNegativeLengthPercent;
      left?: NonNegativeLengthPercent;
    };
/**
 * One `Length` for every side, or one per side.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "EdgesLength".
 */
export type EdgesLength =
  | Length
  | {
      top?: Length;
      right?: Length;
      bottom?: Length;
      left?: Length;
    };
/**
 * Points (within ±1000000), a percentage of the containing block (within ±10000%), or "auto". A percentage height needs a containing block with a definite height, as in CSS: a child of the page takes it of the page content height; in a header or footer, or in a box whose height is not set, it is `auto`.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Length".
 */
export type Length = number | Percent | 'auto';
/**
 * A percentage within ±10000%, like `"50%"`.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Percent".
 */
export type Percent = string;
/**
 * Entry of a track template: a track, or CSS `repeat()` as `{repeat, tracks}`. `auto-fill`/`auto-fit` may appear once per list, and then every track in the list needs a fixed (points or percentage) minimum or maximum, and one of the repeated `tracks` a fixed size above 0 (its fixed maximum, or else its minimum).
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TemplateTrack".
 */
export type TemplateTrack =
  | TrackBreadth
  | {
      min: TrackBreadth;
      max: TrackBreadth;
      fitContent?: never;
      repeat?: never;
      tracks?: never;
    }
  | {
      fitContent: NonNegativeLengthPercent;
      min?: never;
      max?: never;
      repeat?: never;
      tracks?: never;
    }
  | {
      repeat: number | ('auto-fill' | 'auto-fit');
      /**
       * @minItems 1
       */
      tracks: [TrackSize, ...TrackSize[]];
      min?: never;
      max?: never;
      fitContent?: never;
    };
/**
 * Grid track breadth: points, a percentage, "<n>fr", "auto", "min-content" or "max-content". Points and fr are at most 1000000.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TrackBreadth".
 */
export type TrackBreadth =
  number | NonNegativePercent | Fr | ('auto' | 'min-content' | 'max-content');
/**
 * A flexible size, a share of the free space, of at most 1000000fr, like `"1fr"`.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Fr".
 */
export type Fr = string;
/**
 * Grid track: a breadth, `{min, max}` (CSS `minmax()`; `min` cannot be fr) or `{fitContent}` (CSS `fit-content()`).
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TrackSize".
 */
export type TrackSize =
  | TrackBreadth
  | {
      min: TrackBreadth;
      max: TrackBreadth;
      fitContent?: never;
    }
  | {
      fitContent: NonNegativeLengthPercent;
      min?: never;
      max?: never;
    };
/**
 * A float's shape, as an object with exactly one key, in its margin box: lengths are points, percentages are of the margin box's width (`x`, `rx`, `left`, `right`) or height (`y`, `ry`, `top`, `bottom`). The shape is clipped to the margin box.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "ShapeOutside".
 */
export type ShapeOutside =
  | {
      circle: ShapeCircle;
      ellipse?: never;
      inset?: never;
      polygon?: never;
    }
  | {
      ellipse: ShapeEllipse;
      circle?: never;
      inset?: never;
      polygon?: never;
    }
  | {
      inset: ShapeInset;
      circle?: never;
      ellipse?: never;
      polygon?: never;
    }
  | {
      /**
       * Its corners, [x, y] each, in order; the region they enclose, whichever way they wind.
       *
       * @minItems 3
       * @maxItems 1000
       */
      polygon: [
        [LengthPercent, LengthPercent],
        [LengthPercent, LengthPercent],
        [LengthPercent, LengthPercent],
        ...[LengthPercent, LengthPercent][]
      ];
      circle?: never;
      ellipse?: never;
      inset?: never;
    };
/**
 * Points (within ±1000000) or a percentage of the containing block's width (within ±10000%). In `gap`, `rowGap` and `columnGap`, a percentage is of the box's own content box instead, as in CSS: a column gap of its width, a row gap of its height.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "LengthPercent".
 */
export type LengthPercent = number | Percent;
/**
 * A length in points, within ±1000000: the bound of every length but a page's.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Points".
 */
export type Points = number;
/**
 * One colour for every side, or one per side.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "EdgesColor".
 */
export type EdgesColor =
  | Color
  | {
      top?: Color;
      right?: Color;
      bottom?: Color;
      left?: Color;
    };
/**
 * One radius for every corner, or one per corner (a missing corner is square). Radii that would overlap are scaled down together, as in CSS.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "BorderRadius".
 */
export type BorderRadius =
  | NonNegative
  | {
      topLeft?: NonNegative;
      topRight?: NonNegative;
      bottomRight?: NonNegative;
      bottomLeft?: NonNegative;
    };
/**
 * One style for every side, or one per side (an unset side is solid).
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "BorderStyles".
 */
export type BorderStyles =
  | ('solid' | 'dashed' | 'dotted')
  | {
      top?: 'solid' | 'dashed' | 'dotted';
      right?: 'solid' | 'dashed' | 'dotted';
      bottom?: 'solid' | 'dashed' | 'dotted';
      left?: 'solid' | 'dashed' | 'dotted';
    };
/**
 * One transform function, as an object with exactly one key. Lengths are points or percentages of the node's own border box; angles are degrees, clockwise. Scale factors, `rotate` and matrix entries are within ±1000000; `skew` angles are within (−90, 90).
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TransformOp".
 */
export type TransformOp =
  | {
      /**
       * @minItems 2
       * @maxItems 2
       */
      translate: [LengthPercent, LengthPercent];
      scale?: never;
      rotate?: never;
      skew?: never;
      matrix?: never;
    }
  | {
      /**
       * @minItems 2
       * @maxItems 2
       */
      scale: [number, number];
      translate?: never;
      rotate?: never;
      skew?: never;
      matrix?: never;
    }
  | {
      rotate: number;
      translate?: never;
      scale?: never;
      skew?: never;
      matrix?: never;
    }
  | {
      /**
       * @minItems 2
       * @maxItems 2
       */
      skew: [number, number];
      translate?: never;
      scale?: never;
      rotate?: never;
      matrix?: never;
    }
  | {
      /**
       * @minItems 6
       * @maxItems 6
       */
      matrix: [number, number, number, number, number, number];
      translate?: never;
      scale?: never;
      rotate?: never;
      skew?: never;
    };
/**
 * Link target. `#id` jumps to the top of the first node with that `id` in the page body (the flow or an overlay): a node in a header or footer, or hidden by `display: none`, is not a destination (`UNKNOWN_ANCHOR` if there is none). Anything else must be an absolute URI with a scheme (`https:`, `mailto:`, …) and opens in the viewer. `javascript:` is rejected.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Link".
 */
export type Link = string;
/**
 * Pages that show the node, by physical page number (as a `pageNumber` run shows it). The node keeps its place in the layout on every page; it is only painted on the matching ones.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "PageFilter".
 */
export type PageFilter =
  ('first' | 'last' | 'notFirst' | 'notLast' | 'odd' | 'even') | [number, ...number[]];
/**
 * What the node is in tagged output (render option `tagged` or `pdfUA`, or PDF/A-2a or 3a): a heading (`h1` to `h6`), a paragraph, a section, a quote, a caption, a figure, a list (`list`, whose items are `listItem` boxes, each with a `label` and a `listBody`), a table of contents (`toc`, whose entries are `tocItem` boxes), or decoration (`artifact`), which is not read. Without tagging it does nothing. A text takes `h1`–`h6`, `p`, `caption`, `label`, `blockQuote` and `artifact`; an image `figure` and `artifact`; a box any. By default a text is a paragraph, an image a figure, and a box is not an element: its children belong to its parent. Elements are read in document order, whatever `zIndex`, floats or positioning draw first. Under PDF/UA-2 (`pdfUA: '2'`), the roles inside a box with a `link` make no elements: its link holds what is inside it.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Role".
 */
export type Role =
  | 'h1'
  | 'h2'
  | 'h3'
  | 'h4'
  | 'h5'
  | 'h6'
  | 'p'
  | 'section'
  | 'blockQuote'
  | 'caption'
  | 'figure'
  | 'list'
  | 'listItem'
  | 'label'
  | 'listBody'
  | 'toc'
  | 'tocItem'
  | 'artifact';
/**
 * Key into the render option `images`.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "ImageSrc".
 */
export type ImageSrc = Id;
/**
 * Inline image bytes (JPEG, PNG, GIF, WebP, SVG or PDF; the first frame of an animation), base64-encoded; a `data:<mime>;base64,` URL is also accepted.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "ImageBytes".
 */
export type ImageBytes = string;
/**
 * How an image fills its box (CSS `object-fit`): stretched to it (`fill`), whole inside it (`contain`), covering it (`cover`) or at its natural size (`none`).
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "ObjectFit".
 */
export type ObjectFit = 'fill' | 'contain' | 'cover' | 'none';
/**
 * Where a fitted image sits in its box, `[x, y]` (CSS `object-position`): per axis a keyword, points from the left or top edge, or a percentage (that point of the image goes to that point of the box: `"0%"` is the start edge, `"100%"` the end edge). Percentages are within ±10000%. What falls outside the box is clipped. Default `["center", "center"]`.
 *
 * @minItems 2
 * @maxItems 2
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "ObjectPosition".
 */
export type ObjectPosition = [
  ('left' | 'center' | 'right') | Points | Percent,
  ('top' | 'center' | 'bottom') | Points | Percent
];
/**
 * A run of a text node: text, or by its `kind` a page number, the page count, a bookmark's title, a leader, an image, a note or an attachment, in place of text. Every run takes `font`, `size` and `color`, by default its text node's, and the other properties of text.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TextRun".
 */
export type TextRun =
  | TextRunText
  | TextRunPageNumber
  | TextRunTotalPages
  | TextRunBookmarkTitle
  | TextRunLeader
  | TextRunImage
  | TextRunNote
  | TextRunAttachment;
/**
 * A flexible size, a share of the free space, of at most 1000000fr, like `"1fr"`.
 */
export type Fr1 = string;

/**
 * A fully resolved, declarative document tree rendered to PDF by the Inkoxide engine. All lengths are PDF points (1/72 in); all colours are RGBA floats in [0, 1]. Unknown properties are errors.
 */
export interface Document {
  version: 2;
  meta?: Meta;
  /**
   * Fonts the document references. Bytes are registered through the API (registerFont / options); this list lets validation fail early.
   *
   * @maxItems 256
   */
  fonts?: FontDecl[];
  /**
   * Font ids tried, in order, for characters missing from a run's font. Every id must be declared in `fonts`; an id listed again is skipped.
   *
   * @maxItems 256
   */
  fallbackFonts?: Id[];
  /**
   * Emoji drawn as images: each key is one emoji sequence (`😀`, `👍🏽`, `🇫🇷`, `👩‍💻`; U+FE0F is ignored) of at most 64 bytes in UTF-8, each value the id of an image in the render option `images`. Where text has the sequence with emoji presentation, the image is drawn in its place, 1em high (the run's `size`), its bottom 0.1em below the run's baseline (which its `verticalAlign` raises or lowers), and the sequence is its text for copying and search. A ZWJ sequence without an image tries its parts.
   */
  emojiImages?: {
    [k: string]: Id | undefined;
  };
  /**
   * Files the PDF carries, each written once: viewers list them in their attachments panel, and `attachment` nodes and runs show icons that open them. At most 1000 files, of at most 64 MiB each and 256 MiB together. Under PDF/A, only PDF/A-3b and PDF/A-3a allow them; PDF/A-1b, PDF/A-2b and PDF/A-2a refuse them (`PDFA_CONFLICT`).
   *
   * @maxItems 1000
   */
  attachments?: AttachmentDecl[];
  /**
   * @minItems 1
   */
  pages: [PageSpec, ...PageSpec[]];
}
/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Meta".
 */
export interface Meta {
  title?: string;
  author?: string;
  subject?: string;
  keywords?: string;
  creator?: string;
  /**
   * The PDF producer, written to the PDF Info dictionary (and to the XMP metadata of PDF/A). Default `Inkoxide <version>`.
   */
  producer?: string;
  /**
   * BCP-47 language tag of the document, e.g. "en" or "en-GB".
   */
  lang?: string;
  /**
   * RFC 3339 timestamp written to the PDF Info dictionary. Overridden by the creationDate render option. When neither is set, no date is written (output stays deterministic).
   */
  creationDate?: string;
  /**
   * What the viewer shows when it opens the document: no panel (`useNone`), the bookmarks (`useOutlines`), page thumbnails (`useThumbs`), the pages full screen (`fullScreen`) or the attachments (`useAttachments`). Default: `useOutlines` when the document has bookmarks, else `useNone`.
   */
  pageMode?: 'useNone' | 'useOutlines' | 'useThumbs' | 'fullScreen' | 'useAttachments';
  /**
   * How the viewer lays out the pages: one at a time (`singlePage`), one scrolling column (`oneColumn`), two scrolling columns with odd pages on the left or right (`twoColumnLeft`, `twoColumnRight`), or two pages at a time with odd pages on the left or right (`twoPageLeft`, `twoPageRight`). Default: the viewer's own setting.
   */
  pageLayout?:
    | 'singlePage'
    | 'oneColumn'
    | 'twoColumnLeft'
    | 'twoColumnRight'
    | 'twoPageLeft'
    | 'twoPageRight';
  /**
   * XMP schemas the PDF/A metadata declares and fills in, such as Factur-X's (`fx`) for an e-invoice: PDF/A accepts properties outside its own schemas only when they are declared, which these are, as Text. At most 16 schemas of 64 properties. Without PDF/A there is no XMP to put them in, and `render` refuses them.
   *
   * @maxItems 16
   */
  xmpExtensions?:
    | []
    | [XmpSchema]
    | [XmpSchema, XmpSchema]
    | [XmpSchema, XmpSchema, XmpSchema]
    | [XmpSchema, XmpSchema, XmpSchema, XmpSchema]
    | [XmpSchema, XmpSchema, XmpSchema, XmpSchema, XmpSchema]
    | [XmpSchema, XmpSchema, XmpSchema, XmpSchema, XmpSchema, XmpSchema]
    | [XmpSchema, XmpSchema, XmpSchema, XmpSchema, XmpSchema, XmpSchema, XmpSchema]
    | [XmpSchema, XmpSchema, XmpSchema, XmpSchema, XmpSchema, XmpSchema, XmpSchema, XmpSchema]
    | [
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema
      ]
    | [
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema
      ]
    | [
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema
      ]
    | [
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema
      ]
    | [
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema
      ]
    | [
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema
      ]
    | [
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema
      ]
    | [
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema,
        XmpSchema
      ];
}
/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "XmpSchema".
 */
export interface XmpSchema {
  /**
   * What the schema is (`Factur-X PDFA Extension Schema`).
   */
  schema: string;
  /**
   * The namespace URI of its properties.
   */
  namespace: string;
  /**
   * The prefix of its properties (`fx`): not one the metadata uses already (`pdfaid`, `dc`, `xmp`, `pdf`, `rdf`, `x`, `xml`, `xmlns`, `pdfaExtension`, `pdfaSchema`, `pdfaProperty`, `pdfuaid`).
   */
  prefix: string;
  /**
   * @maxItems 64
   */
  properties: XmpProperty[];
}
/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "XmpProperty".
 */
export interface XmpProperty {
  /**
   * The property name (`DocumentType`).
   */
  name: string;
  /**
   * Its value, a Text.
   */
  value: string;
  /**
   * What the property is.
   */
  description: string;
}
/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "FontDecl".
 */
export interface FontDecl {
  id: Id;
  /**
   * The family name. Text runs name fonts by `id`; text in SVG images is matched to the declared fonts by its `font-family` against this (ignoring ASCII case), then `stretch`, `style` and `weight`, as CSS matches fonts.
   */
  family: string;
  /**
   * The weight SVG text's `font-weight` is matched against.
   */
  weight?: number;
  /**
   * A variable font's weights, lowest first, as CSS `@font-face` takes them (`[100, 900]`): SVG text of a weight in it is drawn at that `wght`, and of a weight outside it at the nearer end. It replaces `weight` in matching.
   *
   * @minItems 2
   * @maxItems 2
   */
  weightRange?: [number, number];
  /**
   * The style SVG text's `font-style` is matched against.
   */
  style?: 'normal' | 'italic';
  /**
   * The width SVG text's `font-stretch` is matched against, a percentage of the normal width (`75` is condensed).
   */
  stretch?: number;
  /**
   * A variable font's widths, as percentages, lowest first: SVG text of a width in it is drawn at that `wdth`, as `weightRange` draws weights. It replaces `stretch` in matching.
   *
   * @minItems 2
   * @maxItems 2
   */
  stretchRange?: [number, number];
  /**
   * The registered font it draws with; `id` when absent. One variable font can then serve several declarations, each with its own `variations`.
   */
  source?: Id;
  /**
   * Font ids tried, in order, before the document's `fallbackFonts` for characters this font lacks: the other files of a face split by script, say. Every id must be declared in `fonts`.
   *
   * @maxItems 256
   */
  fallbackFonts?: Id[];
  /**
   * A variable font's axis values, by tag, as CSS `font-variation-settings` (`{"wght": 650, "wdth": 75}`): text in this font is drawn and measured at that instance, and the PDF embeds the instance, never the variable font. A value is clamped to its axis; an axis the font lacks is ignored, with a warning, as every axis of a static font is. Tags are four printable ASCII characters; at most 16 axes, and at most 64 declarations with `variations` in a document.
   */
  variations?: {
    [k: string]: number | undefined;
  };
  /**
   * Whether text in a font with an `opsz` axis is drawn at the optical size of its font size in points, as CSS `font-optical-sizing`. `variations` with `opsz` set it instead. Each size a document uses is its own embedded instance: at most 64 per declaration (the smallest sizes first) and 1024 in a document (those of the first declarations first), and text of another size draws at the declaration's own.
   */
  opticalSizing?: 'auto' | 'none';
}
/**
 * A file the PDF carries. Exactly one of `src` and `data`.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "AttachmentDecl".
 */
export interface AttachmentDecl {
  /**
   * The file name viewers show and save it under, unique in the document: no `/`, `\\` or control characters. `attachment` icons name the file by it.
   */
  name: string;
  /**
   * Key into the render option `attachments`.
   */
  src?: Id;
  /**
   * The file's bytes, base64-encoded.
   */
  data?: string;
  /**
   * The file's MIME type (`text/xml`, `application/pdf`).
   */
  mimeType?: string;
  /**
   * What the file is; viewers show it in their attachments panel.
   */
  description?: string;
  /**
   * How the file relates to the document (`/AFRelationship`, which PDF/A-3 requires): the original it was made from (`source`), the data it shows (`data`, as an e-invoice's XML), another form of the same content (`alternative`), or something that adds to it (`supplement`).
   */
  relationship?: 'source' | 'data' | 'alternative' | 'supplement' | 'unspecified';
  /**
   * When the file was last changed (RFC 3339). Default: the creation date, when there is one; otherwise none is written.
   */
  modified?: string;
}
/**
 * A page template. Its content flows across as many physical pages as needed. With `pdf` instead of `size`, the pages of a PDF file, which take only `header`, `footer` and `debug` besides.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "PageSpec".
 */
export interface PageSpec {
  size?: Size;
  pdf?: PdfPages;
  /**
   * `left + right` must be less than the page width and `top + bottom` less than its height; margins that leave no room for content are `OUT_OF_RANGE` at `margin`.
   */
  margin?: EdgesNumber;
  /**
   * Fills the whole page behind its content. The fill is opaque: the alpha of the colour is ignored, so `[1, 0, 0, 0]` paints solid red.
   */
  backgroundColor?: Color;
  /**
   * Draws the boxes of the page (its margins and content area) and of every element on it, the header and footer included.
   */
  debug?: Debug;
  /**
   * Laid out at the full page width, once, or again on every page when it shows page numbers, and painted at the top of every physical page (y = 0). Use padding to inset it. Size the top margin to leave room for it, or set `headerReserve`. `break` (other than its defaults) and `pageBreak` are not allowed in it, at any depth.
   */
  header?: Node;
  /**
   * Laid out at the full page width, once, or again on every page when it shows page numbers, and painted with its bottom edge on the bottom of every physical page. `break` (other than its defaults) and `pageBreak` are not allowed in it, at any depth.
   */
  footer?: Node;
  /**
   * Grows the top margin to the height of `header` when the header is higher, so the content starts under it on every page. The height is the one of its first layout, with stand-in page numbers and no bookmark titles. A header and a footer that leave no room for content are a `LAYOUT_ERROR`.
   */
  headerReserve?: boolean;
  /**
   * As `headerReserve`: grows the bottom margin to the height of `footer`.
   */
  footerReserve?: boolean;
  /**
   * The line above the footnotes of a page, 30% as wide as the content; by default black, 0.5 points thick. A `width` of 0 draws none.
   */
  footnoteRule?: FootnoteRule;
  children?: Node[];
}
/**
 * Page size in points. PDF/A, at any level, takes sides of 3 points or more: a render of a smaller page as PDF/A fails with `PDFA_CONFLICT` at the page's `size`.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Size".
 */
export interface Size {
  width: PageLength;
  height: PageLength;
}
/**
 * Pages of a PDF file, each a page of the document as large as it is there, with its text, shapes and images as they are and what its annotations and form fields show; links and actions are left out. Exactly one of `src` and `data`. PDF/A does not take them (`PDFA_CONFLICT`).
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "PdfPages".
 */
export interface PdfPages {
  /**
   * Key into the images given to the render.
   */
  src?: Id;
  /**
   * The file's bytes, base64-encoded.
   */
  data?: string;
  /**
   * The first page, from 1.
   */
  from?: number;
  /**
   * The last page; default: the last of the file.
   */
  to?: number;
  /**
   * What each page says, for screen readers; PDF/UA requires it.
   */
  alt?: string;
}
/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "BoxNode".
 */
export interface BoxNode {
  type: 'box';
  id?: Id;
  style?: Style;
  break?: Break;
  link?: Link;
  /**
   * With `link`: how far the clickable area reaches past the node's box, in points per side; a side left out is 0. Without `link` it is `INVALID_VALUE`.
   */
  linkSlop?: EdgesNumber;
  bookmark?: Bookmark;
  pages?: PageFilter;
  debug?: Debug;
  role?: Role;
  /**
   * A `figure` box's alternative text: what screen readers say for it. Only with the role `figure`.
   */
  alt?: string;
  children?: Node[];
  backgroundImage?: BackgroundImage;
}
/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Style".
 */
export interface Style {
  display?: 'flex' | 'grid' | 'none';
  flexDirection?: 'row' | 'column' | 'row-reverse' | 'column-reverse';
  flexWrap?: 'nowrap' | 'wrap' | 'wrap-reverse';
  justifyContent?:
    | 'flex-start'
    | 'flex-end'
    | 'center'
    | 'space-between'
    | 'space-around'
    | 'space-evenly'
    | 'start'
    | 'end'
    | 'stretch';
  alignItems?: 'flex-start' | 'flex-end' | 'center' | 'baseline' | 'stretch' | 'start' | 'end';
  alignSelf?:
    'auto' | 'flex-start' | 'flex-end' | 'center' | 'baseline' | 'stretch' | 'start' | 'end';
  alignContent?:
    | 'flex-start'
    | 'flex-end'
    | 'center'
    | 'space-between'
    | 'space-around'
    | 'space-evenly'
    | 'stretch'
    | 'start'
    | 'end';
  flexGrow?: NonNegative;
  flexShrink?: NonNegative;
  flexBasis?: NonNegativeLength;
  /**
   * Sets both rowGap and columnGap; either of those, when present, wins.
   */
  gap?: NonNegativeLengthPercent;
  /**
   * A percentage is of the box's own content height, as in CSS. In a box whose height is not set, it is of the height of the content without the gaps, so it adds little: use points.
   */
  rowGap?: NonNegativeLengthPercent;
  columnGap?: NonNegativeLengthPercent;
  /**
   * Sets the children of a box in this many columns, `columnGap` apart (with `columnWidth`, at most this many). The columns of a box are as high as each other, and as low as the children fit in them; a box taller than the room left on the page fills its columns down to the end of the page and goes on on the next. Only on a box whose children are one under the other, in content cut into pages (not in a header, a footer, a footnote or an overlay), and not inside another box with columns. Its children take no `flexBasis`, it no `alignContent`.
   */
  columnCount?: number;
  /**
   * As `columnCount`, with as many columns as fit at least this many points wide.
   */
  columnWidth?: number;
  /**
   * A line in the middle of the gaps between columns with content. Requires `columnCount` or `columnWidth`.
   */
  columnRule?: ColumnRule;
  width?: NonNegativeLength;
  height?: NonNegativeLength;
  minWidth?: NonNegativeLength;
  minHeight?: NonNegativeLength;
  maxWidth?: NonNegativeLength;
  maxHeight?: NonNegativeLength;
  /**
   * Width divided by height.
   */
  aspectRatio?: number;
  padding?: EdgesLengthPercent;
  margin?: EdgesLength;
  position?: 'relative' | 'absolute';
  /**
   * top/right/bottom/left offsets for positioned boxes. Percentages are of the containing block: its width for `left` and `right`, its height for `top` and `bottom` (the page content box, for a child of the page). A relative box (the default `position`) is moved by them before pagination, so pagination sees it where it is drawn: moved past the foot of a page, it moves to the next page or runs onto it.
   */
  inset?: EdgesLength;
  gridTemplateColumns?: TemplateTrack[];
  gridTemplateRows?: TemplateTrack[];
  /**
   * Rows of whitespace-separated area names, as in CSS; a token of dots is an unnamed cell. Every row has the same number of cells and each area is a rectangle. At most 10000 cells (rows × columns; `OUT_OF_RANGE`).
   *
   * @minItems 1
   */
  gridTemplateAreas?: [string, ...string[]];
  gridAutoColumns?: TrackSize[];
  gridAutoRows?: TrackSize[];
  gridAutoFlow?: 'row' | 'column' | 'row dense' | 'column dense';
  gridColumn?: GridPlacement;
  gridRow?: GridPlacement;
  /**
   * Name of an area in the parent's `gridTemplateAreas`; replaces `gridRow` and `gridColumn`, and cannot be combined with them (`INVALID_VALUE`).
   */
  gridArea?: string;
  /**
   * Grid only: default inline-axis alignment of the items.
   */
  justifyItems?: 'flex-start' | 'flex-end' | 'center' | 'baseline' | 'stretch' | 'start' | 'end';
  /**
   * Grid only: inline-axis alignment of this item.
   */
  justifySelf?:
    'auto' | 'flex-start' | 'flex-end' | 'center' | 'baseline' | 'stretch' | 'start' | 'end';
  overflow?: 'visible' | 'hidden';
  /**
   * Children of a column box (not of a row, grid, wrapping or reversed box, and not a table cell itself) only; not with `position: absolute`. Floats the node to that side of its parent's content box, shrink-to-fit, at or below where it occurs, as in CSS. Lines of text after it wrap beside it: beside its margin box, or around its `shapeOutside`. A column box after it with children and no floats of its own, without `overflow: hidden` or `aspectRatio`, keeps its width and lays its children out beside it, so its lines wrap beside it too (to a depth of 8 such boxes). Other boxes after it are narrowed to the room beside its margin box, or move below it when their min-content width does not fit there, as CSS does with boxes that make a block formatting context. The parent's height includes its floats, and the room the floats leave goes to `flexGrow` and `justifyContent` as in a column box. A float takes no `flexGrow`; its parent takes no `alignContent`, and the parent's children no `flexBasis`. At most 1000 floated children per box. A float forces no page break: `break.before` or `break.after` `"page"` on it, or on a node inside it, and a `pageBreak` node inside it, are rejected. A float moves to the next page with the lines beside it, and is sliced when taller than a page.
   */
  float?: 'left' | 'right' | 'none';
  /**
   * Puts the node's border box below the margin boxes of the earlier floats of its parent on these sides.
   */
  clear?: 'left' | 'right' | 'both' | 'none';
  /**
   * Floats only. The shape lines beside the float wrap around, instead of its margin box, as CSS `shape-outside` with a basic shape: a line takes the room of the shape's widest part beside it, so lines come closer where the shape narrows. Only lines: the float is placed, and boxes beside it are narrowed, by its margin box. The shape is followed in strips at least 2 points high, at most 128 a float; past 4096 strips in one box, a float's lines wrap beside its margin box.
   */
  shapeOutside?: ShapeOutside;
  /**
   * Floats with a `shapeOutside` only. Points the lines beside the float keep from its shape, within its margin box.
   */
  shapeMargin?: NonNegative;
  backgroundColor?: Color;
  /**
   * A gradient over `backgroundColor` and under `backgroundImage`, clipped to the box and its rounded corners. Not on table cells.
   */
  backgroundGradient?: Gradient;
  /**
   * Shadows of the border box, as CSS `box-shadow`: the first is on top. They take no room. Those of a box split across pages are cut at the page's top and bottom margins. A blurred one is drawn as an image of its alpha, so PDF/A-1b, which forbids transparency, takes only opaque ones without `blur`. Not on table cells.
   *
   * @minItems 1
   * @maxItems 16
   */
  boxShadow?:
    | [BoxShadow]
    | [BoxShadow, BoxShadow]
    | [BoxShadow, BoxShadow, BoxShadow]
    | [BoxShadow, BoxShadow, BoxShadow, BoxShadow]
    | [BoxShadow, BoxShadow, BoxShadow, BoxShadow, BoxShadow]
    | [BoxShadow, BoxShadow, BoxShadow, BoxShadow, BoxShadow, BoxShadow]
    | [BoxShadow, BoxShadow, BoxShadow, BoxShadow, BoxShadow, BoxShadow, BoxShadow]
    | [BoxShadow, BoxShadow, BoxShadow, BoxShadow, BoxShadow, BoxShadow, BoxShadow, BoxShadow]
    | [
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow
      ]
    | [
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow
      ]
    | [
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow
      ]
    | [
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow
      ]
    | [
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow
      ]
    | [
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow
      ]
    | [
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow
      ]
    | [
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow,
        BoxShadow
      ];
  /**
   * What a box, a text or a table split across pages looks like where it is split. `slice`: cut, as if the page ended there. `clone`: each part has the padding, the border with its corners, and the background of a whole one, when that leaves the content at least half of the page. Not on table cells.
   */
  boxDecorationBreak?: 'slice' | 'clone';
  /**
   * Multiplies the alpha of what the node paints and of everything inside it, element by element: unlike CSS, it does not fade the node and its children as one group, so overlapping children show through each other. `0` draws nothing for the node's children and leaves out the links, form fields and notes inside them. Form fields, notes and attachment icons, which viewers draw over the page, are not faded by an opacity above 0: only a field's background and border are.
   */
  opacity?: number;
  borderWidth?: EdgesNumber;
  borderColor?: EdgesColor;
  borderRadius?: BorderRadius;
  /**
   * default `"solid"`
   */
  borderStyle?: BorderStyles;
  /**
   * Transform functions, as in CSS: the list applies right to left. Not on table cells. A transformed node moves to the next page as a whole.
   */
  transform?: TransformOp[];
  /**
   * x and y of the origin of `transform` within the border box. Default `["50%", "50%"]`. Not on table cells.
   *
   * @minItems 2
   * @maxItems 2
   */
  transformOrigin?: [LengthPercent, LengthPercent];
  /**
   * Paint order among siblings: higher paints later (above); equal values keep document order, except that floats paint after their siblings of the same `zIndex`, as in CSS. Default 0. Not on table cells.
   */
  zIndex?: number;
  /**
   * text nodes only; `start`/`end` follow the paragraph direction. Default `start`.
   */
  textAlign?: 'left' | 'center' | 'right' | 'justify' | 'start' | 'end';
  /**
   * text nodes only; multiplier of the largest run size on the line
   */
  lineHeight?: number;
  /**
   * text nodes only
   */
  maxLines?: number;
  /**
   * text nodes only; requires maxLines
   */
  ellipsis?: boolean;
  /**
   * text nodes only. Hyphenates the words in the language of the node (`lang`, or `meta.lang`); with no language, nothing is hyphenated and the render logs a warning. A word wider than its line breaks between any two characters, hyphenated or not.
   */
  hyphenate?: boolean;
  /**
   * text nodes only; BCP-47, selects hyphenation patterns
   */
  lang?: string;
  /**
   * text nodes only. `normal` collapses spaces and keeps newlines as breaks (as `pre-line`); `pre-wrap` keeps spaces and tabs and wraps. As in CSS, only spaces, tabs and line breaks collapse: other space characters (thin, em, figure, no-break, …) keep their width, and only the breaking ones are break opportunities. `pre` and `pre-wrap` advance a tab to the next tab stop (CSS `tab-size: 8`): stops are 8 spaces of the tab's font apart, from the start of the line (a line `pre-wrap` wraps keeps the stops of the line it continues), and a tab narrower than half a `0` goes on to the next stop.
   */
  whiteSpace?: 'normal' | 'pre' | 'nowrap' | 'pre-wrap' | 'pre-line';
  /**
   * text nodes only. How lines break: `wrap` fills each line in turn (first fit); `pretty` chooses the breaks over each stretch of the paragraph between forced breaks to make its lines even (Knuth and Plass's total fit, as TeX), with fewer hyphens, and lets the spaces of justified lines shrink by up to a third. A stretch with more than 20 000 break opportunities, or past 512 open breakpoints or 2 097 152 lines tried in the paragraph, falls back to `wrap`, as do `pre` and `nowrap` text, justified text without spaces, and a word wider than its line. `balance` (for headings and captions) breaks each stretch first fit into as many lines as `wrap` does, in the narrowest width that keeps that many, so its lines are of about the same length; a stretch of one line or more than 10, beside a float, or with a word wider than its line breaks as `wrap`.
   */
  textWrap?: 'wrap' | 'pretty' | 'balance';
  /**
   * text nodes only. How much `textWrap: pretty` avoids breaking at a hyphenation point (a soft hyphen, or one `hyphenate` finds): the demerits of such a break, as TeX's `\hyphenpenalty`. 0 hyphenates as readily as it breaks at a space; higher values give fewer hyphens and looser lines. From 10 000, a hyphenation point is no break, whatever `textWrap`; below it, `wrap` and `balance` ignore it.
   */
  hyphenationPenalty?: number;
  /**
   * text nodes only; indent of the first line, in points or as a percentage of the paragraph's width (negative: hanging indent). A percentage counts for nothing in the text's min-content width, as in CSS.
   */
  textIndent?: LengthPercent;
  /**
   * text nodes only; base direction of the paragraph (`auto`: from its first strong character). Right-to-left runs are reordered with the Unicode bidi algorithm in any direction.
   */
  direction?: 'ltr' | 'rtl' | 'auto';
  /**
   * text nodes only; minimum number of lines left at the bottom of a page when the paragraph breaks
   */
  orphans?: number;
  /**
   * text nodes only; minimum number of lines carried to the top of the next page when the paragraph breaks
   */
  widows?: number;
  /**
   * Tables only. `collapse`: adjacent cell borders merge into one, drawn in the winner's style and colour: the wider wins, and at equal widths solid wins over dashed and dashed over dotted. `separate`: every cell draws its own borders, background and `borderRadius`, `borderSpacing` apart.
   */
  borderCollapse?: 'collapse' | 'separate';
  /**
   * Tables with `borderCollapse: separate` only: space between cells and around them, in points. Default 0. One length for both directions, or `[x, y]`: between columns (and before the first and after the last), then between rows (and above the first and below the last), as CSS `border-spacing`.
   */
  borderSpacing?: NonNegative | [NonNegative, NonNegative];
}
/**
 * A line between columns.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "ColumnRule".
 */
export interface ColumnRule {
  /**
   * Points. The line takes no room: it is in the middle of the gap.
   */
  width: number;
  /**
   * Default black.
   */
  color?: Color;
  style?: 'solid' | 'dashed' | 'dotted';
}
/**
 * 1-based CSS grid line placement. Negative lines count from the end; there is no line 0. Use `span` alone, with `start` or with `end`. With both `start` and `end`, `span` is ignored.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "GridPlacement".
 */
export interface GridPlacement {
  start?: number;
  end?: number;
  span?: number;
}
/**
 * CSS `circle()`.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "ShapeCircle".
 */
export interface ShapeCircle {
  /**
   * A percentage is of the margin box's diagonal over √2, as in CSS. By default, to the margin box's closest side.
   */
  radius?: NonNegativeLengthPercent;
  /**
   * The centre, [x, y]. By default, the middle of the margin box.
   *
   * @minItems 2
   * @maxItems 2
   */
  at?: [LengthPercent, LengthPercent];
}
/**
 * CSS `ellipse()`.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "ShapeEllipse".
 */
export interface ShapeEllipse {
  /**
   * The horizontal radius. By default, to the closest of the left and right sides.
   */
  rx?: NonNegativeLengthPercent;
  /**
   * The vertical radius. By default, to the closest of the top and bottom sides.
   */
  ry?: NonNegativeLengthPercent;
  /**
   * The centre, [x, y]. By default, the middle of the margin box.
   *
   * @minItems 2
   * @maxItems 2
   */
  at?: [LengthPercent, LengthPercent];
}
/**
 * CSS `inset()`: a rectangle inset from the margin box's sides, by 0 on a side not set.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "ShapeInset".
 */
export interface ShapeInset {
  top?: LengthPercent;
  right?: LengthPercent;
  bottom?: LengthPercent;
  left?: LengthPercent;
  /**
   * Points the corners are rounded by; at most half the rectangle's width and height.
   */
  radius?: NonNegative;
}
/**
 * Colours that blend into each other, as CSS `linear-gradient()` and `radial-gradient()`. Colours are interpolated in sRGB. At PDF/A-1b, which forbids transparency, every colour is opaque.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Gradient".
 */
export interface Gradient {
  linear?: LinearGradient;
  radial?: RadialGradient;
}
/**
 * Colours along a line through the middle of the box, at an `angle` or `to` a corner, not both.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "LinearGradient".
 */
export interface LinearGradient {
  /**
   * Degrees clockwise from upwards: 90 goes to the right, 180 down.
   */
  angle?: number;
  /**
   * The corner it ends in; the other two corners have the middle colour, whatever the proportions of the box.
   */
  to?: 'top-left' | 'top-right' | 'bottom-right' | 'bottom-left';
  /**
   * @minItems 2
   * @maxItems 256
   */
  stops: [GradientStop, GradientStop, ...GradientStop[]];
}
/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "GradientStop".
 */
export interface GradientStop {
  color: Color;
  /**
   * Where the colour is, from 0 to 1. Without it, the first is at 0, the last at 1 and the others spread evenly. One before the stop it follows moves up to it.
   */
  offset?: number;
}
/**
 * Colours outwards from a point, to the farthest corner of the box.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "RadialGradient".
 */
export interface RadialGradient {
  /**
   * An `ellipse` has the proportions of the distances to the farthest sides.
   */
  shape?: 'ellipse' | 'circle';
  /**
   * Its centre, from the box's top left corner; the middle by default.
   *
   * @minItems 2
   * @maxItems 2
   */
  at?: [LengthPercent, LengthPercent];
  /**
   * @minItems 2
   * @maxItems 256
   */
  stops: [GradientStop, GradientStop, ...GradientStop[]];
}
/**
 * A shadow, in points.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "BoxShadow".
 */
export interface BoxShadow {
  /**
   * Offset to the right.
   */
  x?: Points;
  /**
   * Offset down.
   */
  y?: Points;
  /**
   * How far its edge fades, as the CSS blur radius.
   */
  blur?: NonNegative;
  /**
   * How much larger than the box it is on every side.
   */
  spread?: Points;
  color: Color;
  /**
   * Inside the box, under its content.
   */
  inset?: boolean;
}
/**
 * Pagination controls. They apply to flowing content only: on a header or footer, on a node in a table cell, or on any node inside these, a `break` with a value other than the defaults is `INVALID_VALUE`. For fixed overlays, see `fixed`. A box laid out as a row, a grid, wrapping or reversed moves to the next page whole when it fits on one; taller than a page, it splits between its rows (children whose extents overlap), each child continuing from the row's top. Content that cannot split (an image, an absolutely positioned, rotated, transformed or fixed node, table rows tied by a row span) is cut across pages when it is taller than a page.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Break".
 */
export interface Break {
  /**
   * `page` starts a new page before the node, unless it is at the top of one already; `column`, in a box with columns, the next column. `INVALID_VALUE` inside a row, grid, wrapping or reversed box, or inside an absolutely positioned, rotated, transformed, floated or fixed node, or on an absolutely positioned or floated node: there it would do nothing. So is `page` in a box with columns, and `column` outside one.
   */
  before?: 'auto' | 'page' | 'column';
  /**
   * `page` starts a new page after the node when in-flow content follows it: a break at the end of the flow adds no page; `column`, in a box with columns, the next column. Allowed where `before` is.
   */
  after?: 'auto' | 'page' | 'column';
  /**
   * `avoid` keeps the node on one page: it moves to the next page whole when it does not fit. A node taller than a page splits anyway, and a forced page break inside it still starts a new page; the part before the break moves whole.
   */
  inside?: 'auto' | 'avoid';
  /**
   * Points of room the node needs from its top: when less is left on the page than this (or than its first unbreakable piece, when taller), the node moves to the next page. The node's own height counts, and nothing needs to follow it. On a box's first in-flow child it applies to the box too, so a box never leaves its top padding behind. `break.before: "page"` on a first child moves the box the same way.
   */
  minPresenceAhead?: NonNegative;
  /**
   * Paint the node on every page of its flow. A child of the page with `position: "absolute"` is laid out on its own, against the page content box (`inset` and percentages are relative to one page's content box, inside the margins), takes no space and is painted over the flow, or under it when its `zIndex` is negative; no other pagination control applies to it or inside it, and it cannot hold a `pageBreak`. Any other fixed node is laid out in the flow, takes its space there once, and is painted at the same place on every page: where the flow's paint order puts it, without the opacity, transform and clip of the nodes around it. It is not painted inside a node with `display: "none"` or `opacity: 0`, nor on the pages that the `pages` of a node around it leave out. A node in a box with columns cannot be fixed.
   */
  fixed?: boolean;
}
/**
 * Document outline entry pointing at the top of its node. Entries appear in document order; an entry nests under the nearest earlier entry with a lower `level`. Flowing content only (not headers or footers).
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "Bookmark".
 */
export interface Bookmark {
  title: string;
  level?: number;
  /**
   * Whether the entry starts open in the viewer's outline, showing the entries under it. Default `true`.
   */
  expanded?: boolean;
  /**
   * How the viewer shows the node: at a scale (`1` is 100%) with the node's top-left corner at the top-left of the window, the whole page (`page`), or the page's width from the node's top (`width`). Default: the node at the top-left, at the viewer's current zoom.
   */
  zoom?: number | ('page' | 'width');
}
/**
 * An image painted behind the box's children and over its `backgroundColor`, under its borders. It fills the padding box (inside the borders), placed by `objectFit` and `objectPosition`, and is clipped to that box, rounded by `borderRadius`. A box split across pages is sliced, like its background colour.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "BackgroundImage".
 */
export interface BackgroundImage {
  src?: ImageSrc;
  data?: ImageBytes;
  objectFit?: ObjectFit;
  /**
   * Where the image sits in the padding box with `objectFit` `contain`, `cover` or `none` (CSS `object-position`); `fill` ignores it. Default centred.
   */
  objectPosition?: ObjectPosition;
}
/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TextNode".
 */
export interface TextNode {
  type: 'text';
  id?: Id;
  style?: Style;
  break?: Break;
  link?: Link;
  /**
   * With `link`: how far the clickable area reaches past the node's box, in points per side; a side left out is 0. Without `link` it is `INVALID_VALUE`.
   */
  linkSlop?: EdgesNumber;
  bookmark?: Bookmark;
  pages?: PageFilter;
  debug?: Debug;
  role?: Role;
  /**
   * The font of the runs that set none: a declared font id.
   */
  font?: Id;
  /**
   * The font size, in points, of the runs that set none.
   */
  size?: number;
  /**
   * The text colour of the runs that set none; a note's or an attachment's icon keeps its own.
   */
  color?: Color;
  runs: TextRun[];
}
/**
 * Text: a run with `kind` `"text"`, or without a `kind`.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TextRunText".
 */
export interface TextRunText {
  kind?: 'text';
  /**
   * The run's text.
   */
  text: string;
  /**
   * Makes the text the mark of a footnote, this node: it is laid out as wide as the page's content, at the bottom of the page the mark is on (or of the next, when a page has no room for both). Marks are not numbered: write the number in the run and in the footnote. Only in content cut into pages (not in a header, a footer, a fixed node, the header rows of a table or a footnote); a footnote takes no `break`, `bookmark` or absolute position.
   */
  footnote?: Node;
  /**
   * The run's font: a declared font id. Default the text node's `font`.
   */
  font?: Id;
  /**
   * The run's font size in points. Default the text node's `size`.
   */
  size?: number;
  /**
   * The run's text colour. Default the text node's `color`, else black.
   */
  color?: Color;
  letterSpacing?: Points;
  decoration?: 'none' | 'underline' | 'line-through';
  /**
   * Default: the run colour.
   */
  decorationColor?: Color;
  /**
   * Points. Default: from the font.
   */
  decorationThickness?: number;
  decorationStyle?: 'solid' | 'double' | 'dotted' | 'dashed' | 'wavy';
  /**
   * Makes the run a link; the clickable area covers the run's glyphs on each line.
   */
  link?: Link;
  /**
   * With `link`: how far the clickable area reaches past the run's part of each line, in points per side; a side left out is 0. Without `link` it is `INVALID_VALUE`.
   */
  linkSlop?: EdgesNumber;
  /**
   * Overrides the text node's `hyphenate` for this run's words, in the node's language.
   */
  hyphenate?: boolean;
  /**
   * Moves the run's baseline: `super` raises it and `sub` lowers it, by the offsets the font gives for superscripts and subscripts (OS/2), for text of the run's `size`. The size stays the run's own: give a superscript a smaller `size`. The line grows to fit the moved glyphs. An `image` run also takes `middle` (its middle at the baseline plus half the x-height of the run's font), `text-top` and `text-bottom` (its top at the font's ascender, its bottom at its descender), `top` and `bottom` (its top or bottom at the line's), and a number: points its bottom sits above the baseline (negative: below).
   */
  verticalAlign?:
    | ('baseline' | 'super' | 'sub' | 'middle' | 'text-top' | 'text-bottom' | 'top' | 'bottom')
    | Points;
  /**
   * OpenType features by tag, as CSS `font-feature-settings`: 1 turns a feature on, 0 off, and a larger number picks an alternate (`{"tnum": 1, "liga": 0}`). Tags are four printable ASCII characters, and a value is 0 to 65535. A run may have at most 32 features, and a document at most 64 different sets of features.
   */
  fontFeatures?: {
    [k: string]: number | undefined;
  };
  of?: never;
  level?: never;
  pattern?: never;
  src?: never;
  data?: never;
  width?: never;
  height?: never;
  objectFit?: never;
  objectPosition?: never;
  alt?: never;
  contents?: never;
  author?: never;
  open?: never;
  icon?: never;
  file?: never;
}
/**
 * A page number in place of text. Without `of`, the physical number of the page the run is painted on; with `of`, the number of the page a node starts on, as a table of contents shows it.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TextRunPageNumber".
 */
export interface TextRunPageNumber {
  kind: 'pageNumber';
  /**
   * The id of a node of the page body (as a `#id` link's target): the run shows the number of the page that node starts on, in place of text, as a table of contents does. Laid out as three digits first, then again with the number, a few times at most.
   */
  of?: Id;
  /**
   * The run's font: a declared font id. Default the text node's `font`.
   */
  font?: Id;
  /**
   * The run's font size in points. Default the text node's `size`.
   */
  size?: number;
  /**
   * The run's text colour. Default the text node's `color`, else black.
   */
  color?: Color;
  letterSpacing?: Points;
  decoration?: 'none' | 'underline' | 'line-through';
  /**
   * Default: the run colour.
   */
  decorationColor?: Color;
  /**
   * Points. Default: from the font.
   */
  decorationThickness?: number;
  decorationStyle?: 'solid' | 'double' | 'dotted' | 'dashed' | 'wavy';
  /**
   * Makes the run a link; the clickable area covers the run's glyphs on each line.
   */
  link?: Link;
  /**
   * With `link`: how far the clickable area reaches past the run's part of each line, in points per side; a side left out is 0. Without `link` it is `INVALID_VALUE`.
   */
  linkSlop?: EdgesNumber;
  /**
   * Overrides the text node's `hyphenate` for this run's words, in the node's language.
   */
  hyphenate?: boolean;
  /**
   * Moves the run's baseline: `super` raises it and `sub` lowers it, by the offsets the font gives for superscripts and subscripts (OS/2), for text of the run's `size`. The size stays the run's own: give a superscript a smaller `size`. The line grows to fit the moved glyphs. An `image` run also takes `middle` (its middle at the baseline plus half the x-height of the run's font), `text-top` and `text-bottom` (its top at the font's ascender, its bottom at its descender), `top` and `bottom` (its top or bottom at the line's), and a number: points its bottom sits above the baseline (negative: below).
   */
  verticalAlign?:
    | ('baseline' | 'super' | 'sub' | 'middle' | 'text-top' | 'text-bottom' | 'top' | 'bottom')
    | Points;
  /**
   * OpenType features by tag, as CSS `font-feature-settings`: 1 turns a feature on, 0 off, and a larger number picks an alternate (`{"tnum": 1, "liga": 0}`). Tags are four printable ASCII characters, and a value is 0 to 65535. A run may have at most 32 features, and a document at most 64 different sets of features.
   */
  fontFeatures?: {
    [k: string]: number | undefined;
  };
  text?: never;
  footnote?: never;
  level?: never;
  pattern?: never;
  src?: never;
  data?: never;
  width?: never;
  height?: never;
  objectFit?: never;
  objectPosition?: never;
  alt?: never;
  contents?: never;
  author?: never;
  open?: never;
  icon?: never;
  file?: never;
}
/**
 * The document's page count, in place of text.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TextRunTotalPages".
 */
export interface TextRunTotalPages {
  kind: 'totalPages';
  /**
   * The run's font: a declared font id. Default the text node's `font`.
   */
  font?: Id;
  /**
   * The run's font size in points. Default the text node's `size`.
   */
  size?: number;
  /**
   * The run's text colour. Default the text node's `color`, else black.
   */
  color?: Color;
  letterSpacing?: Points;
  decoration?: 'none' | 'underline' | 'line-through';
  /**
   * Default: the run colour.
   */
  decorationColor?: Color;
  /**
   * Points. Default: from the font.
   */
  decorationThickness?: number;
  decorationStyle?: 'solid' | 'double' | 'dotted' | 'dashed' | 'wavy';
  /**
   * Makes the run a link; the clickable area covers the run's glyphs on each line.
   */
  link?: Link;
  /**
   * With `link`: how far the clickable area reaches past the run's part of each line, in points per side; a side left out is 0. Without `link` it is `INVALID_VALUE`.
   */
  linkSlop?: EdgesNumber;
  /**
   * Overrides the text node's `hyphenate` for this run's words, in the node's language.
   */
  hyphenate?: boolean;
  /**
   * Moves the run's baseline: `super` raises it and `sub` lowers it, by the offsets the font gives for superscripts and subscripts (OS/2), for text of the run's `size`. The size stays the run's own: give a superscript a smaller `size`. The line grows to fit the moved glyphs. An `image` run also takes `middle` (its middle at the baseline plus half the x-height of the run's font), `text-top` and `text-bottom` (its top at the font's ascender, its bottom at its descender), `top` and `bottom` (its top or bottom at the line's), and a number: points its bottom sits above the baseline (negative: below).
   */
  verticalAlign?:
    | ('baseline' | 'super' | 'sub' | 'middle' | 'text-top' | 'text-bottom' | 'top' | 'bottom')
    | Points;
  /**
   * OpenType features by tag, as CSS `font-feature-settings`: 1 turns a feature on, 0 off, and a larger number picks an alternate (`{"tnum": 1, "liga": 0}`). Tags are four printable ASCII characters, and a value is 0 to 65535. A run may have at most 32 features, and a document at most 64 different sets of features.
   */
  fontFeatures?: {
    [k: string]: number | undefined;
  };
  text?: never;
  footnote?: never;
  of?: never;
  level?: never;
  pattern?: never;
  src?: never;
  data?: never;
  width?: never;
  height?: never;
  objectFit?: never;
  objectPosition?: never;
  alt?: never;
  contents?: never;
  author?: never;
  open?: never;
  icon?: never;
  file?: never;
}
/**
 * The run shows the title of the last bookmark of level `level` that starts on the page it is painted on or on an earlier one, in place of text, as a running header shows the current chapter. It shows nothing before the first such bookmark, and after a bookmark of a lower level (a new chapter has no section until its first). Only in a header, a footer or a fixed, absolutely positioned page child.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TextRunBookmarkTitle".
 */
export interface TextRunBookmarkTitle {
  kind: 'bookmarkTitle';
  /**
   * The bookmark level, from 1 to 32.
   */
  level: number;
  /**
   * The run's font: a declared font id. Default the text node's `font`.
   */
  font?: Id;
  /**
   * The run's font size in points. Default the text node's `size`.
   */
  size?: number;
  /**
   * The run's text colour. Default the text node's `color`, else black.
   */
  color?: Color;
  letterSpacing?: Points;
  decoration?: 'none' | 'underline' | 'line-through';
  /**
   * Default: the run colour.
   */
  decorationColor?: Color;
  /**
   * Points. Default: from the font.
   */
  decorationThickness?: number;
  decorationStyle?: 'solid' | 'double' | 'dotted' | 'dashed' | 'wavy';
  /**
   * Makes the run a link; the clickable area covers the run's glyphs on each line.
   */
  link?: Link;
  /**
   * With `link`: how far the clickable area reaches past the run's part of each line, in points per side; a side left out is 0. Without `link` it is `INVALID_VALUE`.
   */
  linkSlop?: EdgesNumber;
  /**
   * Overrides the text node's `hyphenate` for this run's words, in the node's language.
   */
  hyphenate?: boolean;
  /**
   * Moves the run's baseline: `super` raises it and `sub` lowers it, by the offsets the font gives for superscripts and subscripts (OS/2), for text of the run's `size`. The size stays the run's own: give a superscript a smaller `size`. The line grows to fit the moved glyphs. An `image` run also takes `middle` (its middle at the baseline plus half the x-height of the run's font), `text-top` and `text-bottom` (its top at the font's ascender, its bottom at its descender), `top` and `bottom` (its top or bottom at the line's), and a number: points its bottom sits above the baseline (negative: below).
   */
  verticalAlign?:
    | ('baseline' | 'super' | 'sub' | 'middle' | 'text-top' | 'text-bottom' | 'top' | 'bottom')
    | Points;
  /**
   * OpenType features by tag, as CSS `font-feature-settings`: 1 turns a feature on, 0 off, and a larger number picks an alternate (`{"tnum": 1, "liga": 0}`). Tags are four printable ASCII characters, and a value is 0 to 65535. A run may have at most 32 features, and a document at most 64 different sets of features.
   */
  fontFeatures?: {
    [k: string]: number | undefined;
  };
  text?: never;
  footnote?: never;
  of?: never;
  pattern?: never;
  src?: never;
  data?: never;
  width?: never;
  height?: never;
  objectFit?: never;
  objectPosition?: never;
  alt?: never;
  contents?: never;
  author?: never;
  open?: never;
  icon?: never;
  file?: never;
}
/**
 * The run fills the room its line has left with `pattern` repeated, in place of text, as the dots between an entry of a table of contents and its page number. It takes no room when the lines are broken and stays on the line of what follows it; the patterns are whole, on a grid from the right edge of the line, so the leaders of several lines line up. Several leaders on a line share the room. The characters are drawn in the run's font, unshaped; control characters are not allowed.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TextRunLeader".
 */
export interface TextRunLeader {
  kind: 'leader';
  /**
   * What it repeats, such as `. `: 1 to 8 characters.
   */
  pattern: string;
  /**
   * The run's font: a declared font id. Default the text node's `font`.
   */
  font?: Id;
  /**
   * The run's font size in points. Default the text node's `size`.
   */
  size?: number;
  /**
   * The run's text colour. Default the text node's `color`, else black.
   */
  color?: Color;
  letterSpacing?: Points;
  decoration?: 'none' | 'underline' | 'line-through';
  /**
   * Default: the run colour.
   */
  decorationColor?: Color;
  /**
   * Points. Default: from the font.
   */
  decorationThickness?: number;
  decorationStyle?: 'solid' | 'double' | 'dotted' | 'dashed' | 'wavy';
  /**
   * Makes the run a link; the clickable area covers the run's glyphs on each line.
   */
  link?: Link;
  /**
   * With `link`: how far the clickable area reaches past the run's part of each line, in points per side; a side left out is 0. Without `link` it is `INVALID_VALUE`.
   */
  linkSlop?: EdgesNumber;
  /**
   * Overrides the text node's `hyphenate` for this run's words, in the node's language.
   */
  hyphenate?: boolean;
  /**
   * Moves the run's baseline: `super` raises it and `sub` lowers it, by the offsets the font gives for superscripts and subscripts (OS/2), for text of the run's `size`. The size stays the run's own: give a superscript a smaller `size`. The line grows to fit the moved glyphs. An `image` run also takes `middle` (its middle at the baseline plus half the x-height of the run's font), `text-top` and `text-bottom` (its top at the font's ascender, its bottom at its descender), `top` and `bottom` (its top or bottom at the line's), and a number: points its bottom sits above the baseline (negative: below).
   */
  verticalAlign?:
    | ('baseline' | 'super' | 'sub' | 'middle' | 'text-top' | 'text-bottom' | 'top' | 'bottom')
    | Points;
  /**
   * OpenType features by tag, as CSS `font-feature-settings`: 1 turns a feature on, 0 off, and a larger number picks an alternate (`{"tnum": 1, "liga": 0}`). Tags are four printable ASCII characters, and a value is 0 to 65535. A run may have at most 32 features, and a document at most 64 different sets of features.
   */
  fontFeatures?: {
    [k: string]: number | undefined;
  };
  text?: never;
  footnote?: never;
  of?: never;
  level?: never;
  src?: never;
  data?: never;
  width?: never;
  height?: never;
  objectFit?: never;
  objectPosition?: never;
  alt?: never;
  contents?: never;
  author?: never;
  open?: never;
  icon?: never;
  file?: never;
}
/**
 * An image in a line of text, as wide as `width` and as high as `height`, in points. With one of them, the other follows the image's aspect ratio; with neither, it is as high as the run's `size` (1em). The run's `font` and `size` still set the line's strut, and its `verticalAlign` places the image.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TextRunImage".
 */
export interface TextRunImage {
  kind: 'image';
  src?: ImageSrc;
  data?: ImageBytes;
  width?: number;
  height?: number;
  objectFit?: ObjectFit;
  /**
   * Where the image sits in its box with `objectFit` `contain`, `cover` or `none` (CSS `object-position`); `fill` ignores it. Default centred.
   */
  objectPosition?: ObjectPosition;
  /**
   * Alternative text: what copying, searching and screen readers get for the image. In tagged output, `""` makes the image decoration; PDF/UA requires `alt` on every image that is not.
   */
  alt?: string;
  /**
   * The run's font: a declared font id. Default the text node's `font`.
   */
  font?: Id;
  /**
   * The run's font size in points. Default the text node's `size`.
   */
  size?: number;
  /**
   * The run's text colour. Default the text node's `color`, else black.
   */
  color?: Color;
  letterSpacing?: Points;
  decoration?: 'none' | 'underline' | 'line-through';
  /**
   * Default: the run colour.
   */
  decorationColor?: Color;
  /**
   * Points. Default: from the font.
   */
  decorationThickness?: number;
  decorationStyle?: 'solid' | 'double' | 'dotted' | 'dashed' | 'wavy';
  /**
   * Makes the run a link; the clickable area covers the run's glyphs on each line.
   */
  link?: Link;
  /**
   * With `link`: how far the clickable area reaches past the run's part of each line, in points per side; a side left out is 0. Without `link` it is `INVALID_VALUE`.
   */
  linkSlop?: EdgesNumber;
  /**
   * Overrides the text node's `hyphenate` for this run's words, in the node's language.
   */
  hyphenate?: boolean;
  /**
   * Moves the run's baseline: `super` raises it and `sub` lowers it, by the offsets the font gives for superscripts and subscripts (OS/2), for text of the run's `size`. The size stays the run's own: give a superscript a smaller `size`. The line grows to fit the moved glyphs. An `image` run also takes `middle` (its middle at the baseline plus half the x-height of the run's font), `text-top` and `text-bottom` (its top at the font's ascender, its bottom at its descender), `top` and `bottom` (its top or bottom at the line's), and a number: points its bottom sits above the baseline (negative: below).
   */
  verticalAlign?:
    | ('baseline' | 'super' | 'sub' | 'middle' | 'text-top' | 'text-bottom' | 'top' | 'bottom')
    | Points;
  /**
   * OpenType features by tag, as CSS `font-feature-settings`: 1 turns a feature on, 0 off, and a larger number picks an alternate (`{"tnum": 1, "liga": 0}`). Tags are four printable ASCII characters, and a value is 0 to 65535. A run may have at most 32 features, and a document at most 64 different sets of features.
   */
  fontFeatures?: {
    [k: string]: number | undefined;
  };
  text?: never;
  footnote?: never;
  of?: never;
  level?: never;
  pattern?: never;
  contents?: never;
  author?: never;
  open?: never;
  icon?: never;
  file?: never;
}
/**
 * A note in the line, in place of text: it takes no room, and its icon (20 pt square, the same at any zoom) hangs from the top of the line where the run is, on the page where the line starts. The run's `font` and `size` are the line's strut. Line breaking keeps it with the character before it, or after a space, the one after it.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TextRunNote".
 */
export interface TextRunNote {
  kind: 'note';
  /**
   * The text of the note.
   */
  contents: string;
  /**
   * Who wrote it; viewers show it as the note's title.
   */
  author?: string;
  /**
   * Whether viewers show the text when the document opens.
   */
  open?: boolean;
  /**
   * The icon: a sticky note, a speech bubble, a key, a question mark, a new paragraph, a paragraph sign or a caret.
   */
  icon?: 'note' | 'comment' | 'key' | 'help' | 'newParagraph' | 'paragraph' | 'insert';
  /**
   * The run's font: a declared font id. Default the text node's `font`.
   */
  font?: Id;
  /**
   * The run's font size in points. Default the text node's `size`.
   */
  size?: number;
  /**
   * The icon's colour, also the colour viewers give the note (its alpha is not used); default yellow, [1, 0.82, 0.2, 1].
   */
  color?: Color;
  letterSpacing?: Points;
  decoration?: 'none' | 'underline' | 'line-through';
  /**
   * Default: the run colour.
   */
  decorationColor?: Color;
  /**
   * Points. Default: from the font.
   */
  decorationThickness?: number;
  decorationStyle?: 'solid' | 'double' | 'dotted' | 'dashed' | 'wavy';
  /**
   * Makes the run a link; the clickable area covers the run's glyphs on each line.
   */
  link?: Link;
  /**
   * With `link`: how far the clickable area reaches past the run's part of each line, in points per side; a side left out is 0. Without `link` it is `INVALID_VALUE`.
   */
  linkSlop?: EdgesNumber;
  /**
   * Overrides the text node's `hyphenate` for this run's words, in the node's language.
   */
  hyphenate?: boolean;
  /**
   * Moves the run's baseline: `super` raises it and `sub` lowers it, by the offsets the font gives for superscripts and subscripts (OS/2), for text of the run's `size`. The size stays the run's own: give a superscript a smaller `size`. The line grows to fit the moved glyphs. An `image` run also takes `middle` (its middle at the baseline plus half the x-height of the run's font), `text-top` and `text-bottom` (its top at the font's ascender, its bottom at its descender), `top` and `bottom` (its top or bottom at the line's), and a number: points its bottom sits above the baseline (negative: below).
   */
  verticalAlign?:
    | ('baseline' | 'super' | 'sub' | 'middle' | 'text-top' | 'text-bottom' | 'top' | 'bottom')
    | Points;
  /**
   * OpenType features by tag, as CSS `font-feature-settings`: 1 turns a feature on, 0 off, and a larger number picks an alternate (`{"tnum": 1, "liga": 0}`). Tags are four printable ASCII characters, and a value is 0 to 65535. A run may have at most 32 features, and a document at most 64 different sets of features.
   */
  fontFeatures?: {
    [k: string]: number | undefined;
  };
  text?: never;
  footnote?: never;
  of?: never;
  level?: never;
  pattern?: never;
  src?: never;
  data?: never;
  width?: never;
  height?: never;
  objectFit?: never;
  objectPosition?: never;
  alt?: never;
  file?: never;
}
/**
 * An attachment's icon in the line, in place of text, as a note is: it takes no room, and its icon hangs from the top of the line where the run is.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TextRunAttachment".
 */
export interface TextRunAttachment {
  kind: 'attachment';
  /**
   * The `name` of a file in `attachments`.
   */
  file: string;
  /**
   * The icon: a push pin, a paper clip, a bar chart or a tag.
   */
  icon?: 'pushPin' | 'paperclip' | 'graph' | 'tag';
  /**
   * The text viewers show for the icon; default the file's `description`, else its name.
   */
  contents?: string;
  /**
   * The run's font: a declared font id. Default the text node's `font`.
   */
  font?: Id;
  /**
   * The run's font size in points. Default the text node's `size`.
   */
  size?: number;
  /**
   * The icon's colour (its alpha is not used); default blue, [0.3, 0.55, 0.9, 1].
   */
  color?: Color;
  letterSpacing?: Points;
  decoration?: 'none' | 'underline' | 'line-through';
  /**
   * Default: the run colour.
   */
  decorationColor?: Color;
  /**
   * Points. Default: from the font.
   */
  decorationThickness?: number;
  decorationStyle?: 'solid' | 'double' | 'dotted' | 'dashed' | 'wavy';
  /**
   * Makes the run a link; the clickable area covers the run's glyphs on each line.
   */
  link?: Link;
  /**
   * With `link`: how far the clickable area reaches past the run's part of each line, in points per side; a side left out is 0. Without `link` it is `INVALID_VALUE`.
   */
  linkSlop?: EdgesNumber;
  /**
   * Overrides the text node's `hyphenate` for this run's words, in the node's language.
   */
  hyphenate?: boolean;
  /**
   * Moves the run's baseline: `super` raises it and `sub` lowers it, by the offsets the font gives for superscripts and subscripts (OS/2), for text of the run's `size`. The size stays the run's own: give a superscript a smaller `size`. The line grows to fit the moved glyphs. An `image` run also takes `middle` (its middle at the baseline plus half the x-height of the run's font), `text-top` and `text-bottom` (its top at the font's ascender, its bottom at its descender), `top` and `bottom` (its top or bottom at the line's), and a number: points its bottom sits above the baseline (negative: below).
   */
  verticalAlign?:
    | ('baseline' | 'super' | 'sub' | 'middle' | 'text-top' | 'text-bottom' | 'top' | 'bottom')
    | Points;
  /**
   * OpenType features by tag, as CSS `font-feature-settings`: 1 turns a feature on, 0 off, and a larger number picks an alternate (`{"tnum": 1, "liga": 0}`). Tags are four printable ASCII characters, and a value is 0 to 65535. A run may have at most 32 features, and a document at most 64 different sets of features.
   */
  fontFeatures?: {
    [k: string]: number | undefined;
  };
  text?: never;
  footnote?: never;
  of?: never;
  level?: never;
  pattern?: never;
  src?: never;
  data?: never;
  width?: never;
  height?: never;
  objectFit?: never;
  objectPosition?: never;
  alt?: never;
  author?: never;
  open?: never;
}
/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "ImageNode".
 */
export interface ImageNode {
  type: 'image';
  id?: Id;
  style?: Style;
  break?: Break;
  link?: Link;
  /**
   * With `link`: how far the clickable area reaches past the node's box, in points per side; a side left out is 0. Without `link` it is `INVALID_VALUE`.
   */
  linkSlop?: EdgesNumber;
  bookmark?: Bookmark;
  pages?: PageFilter;
  debug?: Debug;
  role?: Role;
  src?: ImageSrc;
  data?: ImageBytes;
  /**
   * With a PDF as the image: which of its pages, from 1. A page the file does not have, or any but 1 of another image, is `INVALID_IMAGE`.
   */
  page?: number;
  objectFit?: ObjectFit;
  /**
   * Where the image sits in its box with `objectFit` `contain`, `cover` or `none` (CSS `object-position`); `fill` ignores it. Default centred.
   */
  objectPosition?: ObjectPosition;
  /**
   * Alternative text: what copying, searching and screen readers get for the image. In tagged output, `""` makes the image decoration; PDF/UA requires `alt` on every image that is not.
   */
  alt?: string;
}
/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TableNode".
 */
export interface TableNode {
  type: 'table';
  id?: Id;
  style?: Style;
  break?: Break;
  link?: Link;
  /**
   * With `link`: how far the clickable area reaches past the node's box, in points per side; a side left out is 0. Without `link` it is `INVALID_VALUE`.
   */
  linkSlop?: EdgesNumber;
  bookmark?: Bookmark;
  pages?: PageFilter;
  debug?: Debug;
  /**
   * @minItems 1
   */
  columns: [ColumnSpec, ...ColumnSpec[]];
  /**
   * The first rows, repeated at the top of every page the table continues on, below the header rows of the tables around it. Header rows that, with those, are as tall as the page are not repeated.
   */
  headerRows?: number;
  rows: TableRow[];
}
/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "ColumnSpec".
 */
export interface ColumnSpec {
  width: number | Fr1 | 'auto';
}
/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TableRow".
 */
export interface TableRow {
  id?: Id;
  debug?: Debug;
  style?: RowStyle;
  cells: TableCell[];
}
/**
 * What a row's style sets: the rest of a box's style goes on its cells.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "RowStyle".
 */
export interface RowStyle {
  /**
   * The row's minimum height; the row grows to fit its cells.
   */
  minHeight?: NonNegative;
  /**
   * Fills the row, under its cells' own backgrounds.
   */
  backgroundColor?: Color;
}
/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "TableCell".
 */
export interface TableCell {
  id?: Id;
  debug?: Debug;
  colSpan?: number;
  rowSpan?: number;
  /**
   * Places the cell's content down its row, whatever the cell's `flexDirection` or `display`: in a cell that is not a column (row, reversed, wrapping or grid), the content keeps its own height. Default `top`.
   */
  verticalAlign?: 'top' | 'middle' | 'bottom';
  /**
   * The table places and sizes the cell: its columns set the width, and `height` and `minHeight` are minimums (the row grows to fit the content). The cell's own placement, size and effects are `STYLE_NOT_APPLICABLE`: `width`, `minWidth`, `maxWidth`, `maxHeight`, `margin`, `position`, `inset`, `alignSelf`, `justifySelf`, `flexGrow`, `flexShrink`, `flexBasis`, `gridRow`, `gridColumn`, `gridArea`, `overflow`, `opacity`, `backgroundGradient`, `boxShadow`, `transform`, `transformOrigin`, `zIndex`, `float` and `clear`.
   */
  style?: Style;
  children?: Node[];
  /**
   * In tagged output, a header of its row (`TH`, scope row); the cells of the header rows are headers of their columns.
   */
  header?: boolean;
}
/**
 * Starts a new page when in-flow content follows it: at the end of the flow it adds no page. Flowing content only: in a header, a footer, a table cell or a fixed overlay, and inside a row, grid, wrapping or reversed box, or inside an absolutely positioned, rotated, transformed, floated or fixed node, it is `INVALID_NODE`.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "PageBreakNode".
 */
export interface PageBreakNode {
  type: 'pageBreak';
  id?: Id;
}
/**
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "SpacerNode".
 */
export interface SpacerNode {
  type: 'spacer';
  id?: Id;
  style?: Style;
  break?: Break;
  link?: Link;
  /**
   * With `link`: how far the clickable area reaches past the node's box, in points per side; a side left out is 0. Without `link` it is `INVALID_VALUE`.
   */
  linkSlop?: EdgesNumber;
  bookmark?: Bookmark;
  pages?: PageFilter;
  debug?: Debug;
}
/**
 * An interactive AcroForm field. `style` sizes and decorates its box (background, border, padding); the widget covers the content box. Without a width or height it takes an intrinsic size (text and select: 150 pt wide, one line, or three when multiline; list: 150 pt wide, one row per option up to four; checkbox and radio: `size` + 2 pt square). Fields with the same `name` are one field with several widgets (for example a field in a header, repeated on every page); only radio buttons may share a name with different values.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "FieldNode".
 */
export interface FieldNode {
  type: 'field';
  id?: Id;
  style?: Style;
  break?: Break;
  pages?: PageFilter;
  debug?: Debug;
  /**
   * Field name; unique in the document except for the buttons of one radio group. Dots make groups: `address.street` is the field `street` in the group `address`, as in PDF's own field names. At most 32 parts of 1 to 128 characters, and 512 characters in all. A name used again, or used both for a field and for a group (`a` and `a.b`), is `DUPLICATE_ID`.
   */
  name: string;
  /**
   * `select` is a drop-down list, `list` a list box that shows several options at once, and `signature` an empty signature field that a viewer signs (it takes no `value`)
   */
  kind: 'text' | 'checkbox' | 'radio' | 'select' | 'list' | 'signature';
  /**
   * text: the initial text, at most `maxLength` characters (`OUT_OF_RANGE`); select and list: the selected option (one of `options`), or for a list with `multiSelect` an array of them, each at most once; radio: the value this button exports when selected, required and non-empty (`MISSING_FIELD`); checkbox: the value it exports when on, non-empty (`INVALID_VALUE`), `Yes` without one. A string is at most 8000 characters.
   */
  value?: string | string[];
  /**
   * checkbox and radio: initially selected; at most one button of a radio group (`INVALID_VALUE`), and buttons of the group with the same value are selected together
   */
  checked?: boolean;
  /**
   * select and list only (required there): the choices, at most 1000 of at most 1000 characters each
   *
   * @minItems 1
   * @maxItems 1000
   */
  options?: [string, ...string[]];
  /**
   * list only: several options can be selected at once
   */
  multiSelect?: boolean;
  /**
   * select and list only: the options sorted by their lowercase text (then their text), as the field shows and stores them.
   */
  sort?: boolean;
  /**
   * select only: a value can be typed as well as chosen; `value` need not be one of `options`.
   */
  edit?: boolean;
  /**
   * text only
   */
  multiline?: boolean;
  /**
   * text only; the value is neither shown nor stored
   */
  password?: boolean;
  /**
   * text, and select with `edit`: viewers do not check the spelling of what is typed.
   */
  noSpell?: boolean;
  /**
   * text only; maximum number of characters
   */
  maxLength?: number;
  /**
   * A radio group is read-only when any of its buttons is.
   */
  readOnly?: boolean;
  /**
   * A radio group is required (a button must be selected) when any of its buttons is.
   */
  required?: boolean;
  /**
   * text, select and list (required there): a declared font for the value, with outlines (a font with colour bitmaps only is `INVALID_VALUE`). Its glyphs for the common Latin range are embedded so edits display. The value and the options are drawn with this font only, a glyph per character: no fallback fonts, no shaping and no right-to-left ordering, as viewers redraw them. A character the font has no glyph for is `INVALID_VALUE` at the value or the option.
   */
  font?: Id;
  /**
   * font size; also the mark size of checkboxes and radio buttons
   */
  size?: number;
  /**
   * text and mark colour (its alpha is not used); default black
   */
  color?: Color;
  format?: FieldFormat;
  /**
   * What the field is for, which screen readers say and viewers show as its tooltip (`/TU`). PDF/UA requires it. A radio group's tooltip is the label of its first button that has one; a button with another label says it in its widget (`/Contents`).
   */
  label?: string;
  /**
   * text, select and list only: where the text sits across the field, as written and as viewers lay out what is typed (`/Q`).
   */
  align?: 'left' | 'center' | 'right';
  /**
   * checkbox only: the mark it shows when on, a check mark or a cross.
   */
  mark?: 'check' | 'cross';
}
/**
 * Single-line, non-password text fields only: how the field shows and takes its value. The field shows `value` formatted; viewers format what the user types with the standard form scripts (`AFNumber_Format` and the like), which PDF/A leaves out (the formatted text and value stay). `value` must fit the format (`INVALID_VALUE`): a number or percent is `-?digits[.digits]` (at most 15 digits on each side; a percent is a fraction, `0.125` shows `12.50%`), a date `YYYY-MM-DD` with an optional `THH:MM[:SS]`, a time `HH:MM[:SS]` or a date with a time, `zip` 5 digits, `zipPlus4` 9, `phone` 10 and `ssn` 9. A key that does not apply to the `type` is `INVALID_VALUE`.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "FieldFormat".
 */
export interface FieldFormat {
  type: 'number' | 'percent' | 'date' | 'time' | 'zip' | 'zipPlus4' | 'phone' | 'ssn';
  /**
   * number and percent: digits after the decimal separator, rounded half away from zero; default 2
   */
  decimals?: number;
  /**
   * number and percent: the thousands and decimal separators, by example; default `1,234.56`
   */
  separators?: '1,234.56' | '1234.56' | '1.234,56' | '1234,56';
  /**
   * number: how a negative number shows: `-1.00`, `1.00` in red, `(1.00)` or `(1.00)` in red; default `minus`
   */
  negative?: 'minus' | 'red' | 'parens' | 'parensRed';
  /**
   * number: a currency symbol, shown as it is (add a space to separate it); no control characters, quotes or backslashes
   */
  currency?: string;
  /**
   * number: the currency goes before the number
   */
  currencyBefore?: boolean;
  /**
   * date and time (required there): how the value shows, with `d`, `dd`, `ddd` (Mon), `dddd` (Monday), `m`, `mm`, `mmm` (Jan), `mmmm` (January), `yy`, `yyyy`, `H`, `HH` (0–23), `h`, `hh` (1–12), `M`, `MM` (minutes), `s`, `ss`, `t` (a/p), `tt` (am/pm) and the characters ` .,/:-`; a time shows only `H`, `h`, `M`, `s` and `t`. Names are English.
   */
  pattern?: string;
}
/**
 * A text annotation: a sticky-note icon that opens its text in the viewer. It takes no space; its icon (20 pt square, the same at any zoom) sits at the top-left corner of its box, inside the page, on the page where the box starts. Under a transform, the icon stays upright and the same size: only its corner moves. In a header, a footer or a fixed element it is on every page.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "NoteNode".
 */
export interface NoteNode {
  type: 'note';
  id?: Id;
  style?: Style;
  break?: Break;
  pages?: PageFilter;
  debug?: Debug;
  /**
   * The text of the note.
   */
  contents: string;
  /**
   * Who wrote it; viewers show it as the note's title.
   */
  author?: string;
  /**
   * The icon's colour, also the colour viewers give the note (its alpha is not used); default yellow, [1, 0.82, 0.2, 1].
   */
  color?: Color;
  /**
   * Whether viewers show the text when the document opens.
   */
  open?: boolean;
  /**
   * The icon: a sticky note, a speech bubble, a key, a question mark, a new paragraph, a paragraph sign or a caret.
   */
  icon?: 'note' | 'comment' | 'key' | 'help' | 'newParagraph' | 'paragraph' | 'insert';
}
/**
 * An icon that opens a file of `attachments` (a file attachment annotation). It takes no space, and sits as a note does: at the top-left corner of its box, inside the page, on the page where the box starts, 20 pt square at any zoom. In a header, a footer or a fixed element it is on every page, each icon opening the one file.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "AttachmentNode".
 */
export interface AttachmentNode {
  type: 'attachment';
  id?: Id;
  style?: Style;
  break?: Break;
  pages?: PageFilter;
  debug?: Debug;
  /**
   * The `name` of a file in `attachments`.
   */
  file: string;
  /**
   * The icon: a push pin, a paper clip, a bar chart or a tag.
   */
  icon?: 'pushPin' | 'paperclip' | 'graph' | 'tag';
  /**
   * The icon's colour (its alpha is not used); default blue, [0.3, 0.55, 0.9, 1].
   */
  color?: Color;
  /**
   * The text viewers show for the icon; default the file's `description`, else its name.
   */
  contents?: string;
}
/**
 * The line above footnotes.
 *
 * This interface was referenced by `Document`'s JSON-Schema
 * via the `definition` "FootnoteRule".
 */
export interface FootnoteRule {
  /**
   * Points.
   */
  width: number;
  /**
   * Default black.
   */
  color?: Color;
}

/** The document `version` this schema describes. */
export declare const SCHEMA_VERSION: 2;
/** The JSON Schema (draft 2020-12), for client-side validation with e.g. ajv. */
export declare const schema: Record<string, unknown>;
/**
 * The engine's error path (`pages[0].children[3].font`) for an ajv error.
 * For `additionalProperties` and `required` errors the offending
 * property is appended, as the engine does.
 */
export declare function enginePath(error: {
  instancePath: string;
  keyword?: string;
  params?: Record<string, unknown>;
}): string;
