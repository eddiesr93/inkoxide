# Schema changelog

Changes to the document format. Within a schema version, changes are backwards compatible:
documents that were valid stay valid and render the same way, except to fix behaviour that was
clearly wrong; such fixes are listed under **Fixed**. A breaking change starts a new schema
version.

## 3.0.0 - 2026-12-22

Document schema version 2 ([ADR 5](../../docs/adr/0005-schema-v2.md)). The engine reads version 2
only; a version 1 document is `UNSUPPORTED_VERSION`, and needs Inkoxide 1.x.

### Added

- **`backgroundGradient`:** a linear or radial gradient behind a box, of 2 to 256 colours.
- **`boxShadow`:** up to 16 shadows of a box, outside it or `inset`.
- **`columnCount`, `columnWidth` and `columnRule`:** a box whose children flow in columns, and a
  break to the next `column`.
- **`footnote`** of a run: a node at the bottom of the page the run is on, and a page's
  `footnoteRule`, the line above.
- **`fallbackFonts` of a font:** the fonts its text tries first for characters it lacks.
- **`headerReserve` and `footerReserve`** of a page: its margin grows to the height of the header or
  the footer.
- **`pdf`** of a page, in place of `size`: the pages of a PDF file, `from` one `to` another, each a
  page; and **`page`** of an image whose source is a PDF.
- **`boxDecorationBreak: "clone"`:** each part of a box split across pages has its own padding,
  border and corners.
- **`kind: "signature"`:** an empty signature field (`/FT /Sig`), signed later in a PDF
  viewer. It takes no `value`.
- **`borderSpacing: [x, y]`:** a separated table's spacing between columns and between rows
  apart, as CSS `border-spacing` takes two lengths. One number still sets both.
- **`textIndent` takes a percentage** of the paragraph's width (`"5%"`).
- **Text defaults:** a text node takes `font`, `size` and `color`, which its runs that set none
  take; a run's `font` and `size` are no longer required.
- **One value for every side:** `padding`, `margin`, `inset`, `borderWidth`, `borderColor` and a
  page's `margin` take one value as well as an object of sides.
- **CSS colours:** every colour also takes a CSS colour string: `#rgb`, `#rgba`, `#rrggbb`,
  `#rrggbbaa`, `rgb()` or `rgba()`, with channels past their range clamped, as in CSS.
- **One bound for lengths:** `letterSpacing`, `textIndent`, a run's `verticalAlign` in points, an
  inline image's `width` and `height` and `objectPosition` in points take any length within
  ±1000000, as other lengths do (were ±1000, ±10000 and 14400). Only a page's `size` keeps the
  14400 that PDF viewers take (`PageLength`).

### Changed

- **`version` is `2`.** The schema is `document.v2.json`.
- **Keywords as in CSS:** a run's `decoration` is `line-through` (was `lineThrough`), and its
  `verticalAlign` is `text-top` or `text-bottom` (was `textTop`, `textBottom`).
- **A page's `background` is `backgroundColor`,** as a box's is.
- **A table row's `minHeight` and `backgroundColor`** are in its `style` (`RowStyle`).
- **A table cell's `verticalAlign`** is the cell's own, out of `Style`.
- **An image's `fit` is `objectFit`,** on an `image` node, a `backgroundImage` and an `InlineImage`,
  and **`objectPosition` is an `[x, y]` pair** (was `{x, y}`), as `transformOrigin` is.
- **Field, note and attachment nodes are flat:** their properties sit on the node beside `type`
  (were in `field`, `note` and `attachment` objects); `$defs/Field` is gone, its properties on
  `FieldNode`. Error paths lose the segment: `pages[0].children[0].name`.
- **Runs have a `kind`:** `text` (the default), `pageNumber` (with `of`, was `pageOf`),
  `totalPages`, `bookmarkTitle` (with `level`), `leader` (with `pattern`), `image`, `note` and
  `attachment`, the last three with their properties on the run. `placeholder`, `pageOf` and the
  run's `bookmarkTitle`, `leader`, `image`, `note` and `attachment` objects are gone, and so are
  `$defs/InlineImage`, `Note` and `Attachment`: `TextRun` is a `oneOf` of `TextRunText`,
  `TextRunPageNumber` and the other kinds.

### Removed

- **`Style.rotate`:** a box rotates with `transform: [{ "rotate": … }]`.

## 2.8.0 - 2026-12-13

Still document schema version 1.

### Added

- **Page references:** `pageOf` on a text run, the `id` of a node: the run shows the number of
  the page that node starts on.
- **Bookmark titles:** `bookmarkTitle` on a text run, a bookmark level (1 to 32): in a header, a
  footer or a fixed, absolutely positioned page child, the run shows the title of the last
  bookmark of that level that starts on the page or before it.
- **Leaders:** `leader` on a text run, a pattern of 1 to 8 characters: the run fills the room its
  line has left with the pattern repeated. A run takes one of `text`, `placeholder`, `pageOf`,
  `bookmarkTitle`, `leader`, `image`, `note` and `attachment`.
- **Roles:** `toc` and `tocItem`, a table of contents and its entries.
- **Checkboxes:** `value` on a checkbox field, what it exports when on (`Yes` without one; it
  was `INVALID_VALUE` before), and `mark` (`check` or `cross`), the mark it shows when on.
- **Link slop:** `linkSlop` on a node or a text run with `link`, points per side: how far the
  clickable area reaches past the node's box, or past the run's part of each line.

## 2.7.0 - 2026-10-25

Still document schema version 1.

### Added

- **Bookmarks:** `expanded` (default `true`; `false` starts the entry closed in the outline) and
  `zoom`, the view the entry opens: a scale (above 0, at most 64), `page` or `width`.

## 2.6.0 - 2026-10-22

Still document schema version 1.

### Added

- **Tagged output:** `role` on box, text and image nodes; `alt` on boxes with the role `figure`;
  `header` on table cells, which without tagging change nothing; `label` on form fields, which
  every output writes as the field's tooltip (`/TU`).
- **Attachments:** `attachments` at the top of a document (files with a `name`, `src` or `data`,
  and optional `mimeType`, `description`, `relationship` and `modified`), the `attachment` node
  type and run property, `useAttachments` in `meta.pageMode`, and `meta.xmpExtensions`.
- **`source` and `variations` on font declarations:** a declaration draws with the registered
  font `source` (default: its `id`), at the axis values of `variations` when that font is
  variable.
- **`weightRange`, `stretch`, `stretchRange` and `opticalSizing` on font declarations:** a
  variable font's weights and widths, lowest first, as CSS `@font-face` takes them (SVG text of
  a weight or width in the range draws at it); the width SVG text's `font-stretch` is matched
  against (a percentage from 1 to 1000, default 100); and whether text in a font with an `opsz`
  axis draws at the optical size of its font size (`auto`, the default) or not (`none`).
- **`alt` on image nodes:** alternative text for an `image` node (at most 1024 characters), as a
  run's `image` has: what copying, searching and screen readers get for the image.
- **Definitions:** `Role`, `AttachmentNode`, `Attachment`, `AttachmentDecl`, `XmpSchema` and
  `XmpProperty`.
- **Error codes:** `UNKNOWN_ATTACHMENT`, `ATTACHMENT_NOT_REGISTERED`, `ATTACHMENT_TOO_LARGE` and
  `UA_CONFLICT`. `PDFA_CONFLICT` also covers `attachments` under PDF/A-1b, 2b and 2a, and
  `DUPLICATE_ID` an attachment `name` or an XMP schema `prefix` declared twice.
- **Text:** `"balance"` for `textWrap`, and `hyphenationPenalty` (0 to 10 000, default 50) on
  text nodes.
- **Floats:** `shapeOutside` (a circle, an ellipse, an inset or a polygon of 3 to 1000 corners,
  in the float's margin box) and `shapeMargin`, on floats only; `justifyContent` on a box with
  floats, and `flexGrow` on its children that are not floats, which were rejected.
- **Fields:** `sort` on select and list fields, `edit` on select fields, `noSpell` on text
  fields and on select fields with `edit`, and `align` (`left`, `center`, `right`) on text, select
  and list fields. A select field with `edit` takes a `value` that is not among its options.
- **Notes:** `icon` (`note`, `comment`, `key`, `help`, `newParagraph`, `paragraph`, `insert`).
- **Definitions:** `ShapeOutside`, `ShapeCircle`, `ShapeEllipse` and `ShapeInset`.

### Fixed

- **Boxes beside floats:** a column box after a float, with children and no floats of its own,
  without `overflow: "hidden"` or `aspectRatio`, lays its children out beside the float, as CSS
  does, so that its text wraps beside the float line by line; it was narrowed to the room beside
  the float over its whole height, or moved below it. Other boxes are narrowed or moved below
  as before; `overflow: "hidden"` keeps a box so.
- **Radio groups:** a group is read-only, or required, when any of its buttons is; it took
  both from its first button only. Each button's `label` is kept (`/Contents` of its widget).
- **Time formats:** a `time` format refuses a date without a time (`INVALID_VALUE`), as
  documented; it took one as midnight.
- **Font declarations:** `fonts` holds at most 256 declarations (`maxItems`). Each costs memory
  in every render, and past 65 536 of them text drew in another declaration's font.
- **Fixed nodes:** a fixed node inside a node with `display: "none"` or `opacity: 0`, or on a page
  that the `pages` of a node around it leaves out, is not painted there; it was painted on every
  page.
- **Tables:** a cell that spans `auto` columns widens them, by equal parts, to hold its content;
  they were as wide as their single-column cells.
- **Cells:** `verticalAlign` places a cell's content down its row whatever the cell's
  `flexDirection` or `display`; on a row or grid cell it moved the content across. A cell holding
  floats takes it too.
- **Offsets:** a percentage `top` or `bottom` on a child of the page is of the page content height;
  a relative one was ignored unless the page held floats, and an absolute one was of the whole
  flow.
- **Floats:** in a box with floats, children with `flexGrow` take the free room before `auto`
  margins, as in a column box; the margins took it all.
- **Tables:** header rows as tall as the page (with those of the tables around them) are not
  repeated; room was kept for them on every continuation page, which left pages with only the
  header.
- **Headers and footers:** a page's `header` or `footer` is checked as a page child is: a
  `gridArea` is `INVALID_VALUE`, as no grid holds it, and a floated one takes no `position:
  "absolute"`, `flexGrow` or `flexBasis`. They were accepted.

## 2.5.1 - 2026-10-16

Still document schema version 1.

### Documentation

- **Descriptions:** `opacity` applies to each element, not to a group, and `0` leaves out the
  links, form fields and notes inside the node; the `background` of a page is opaque, whatever
  the alpha of its colour; a header or footer that shows page numbers is laid out again on every
  page; `hyphenate` on a node with no `lang` and no `meta.lang` hyphenates nothing, and the
  engine logs a warning for it; a word wider than its line breaks between any two characters;
  `fontFeatures` takes at most 32 features of 0 to 65535 per run; a forced page break is
  refused inside an *absolutely* positioned node, not inside any positioned node.
- **SCHEMA.md** shows `minProperties` and `maxProperties` (4096 `emojiImages`), and its error
  table lists every case of `DUPLICATE_ID` and `PDFA_CONFLICT`, and says that `IMAGE_TOO_LARGE`
  is for raster images only.

## 2.5.0 - 2026-10-15

Still document schema version 1. New definitions `NonNegativePercent`, `NonNegativeLength`
and `NonNegativeLengthPercent`.

### Fixed

- A character that the font of a text, select or list field has no glyph for, in the shown
  value or in an option, is `INVALID_VALUE`. Fields are drawn with their own font only, so the
  character was left out without a word; such a document was valid before.
- A second radio button with `checked` in the same group is `INVALID_VALUE`; such a group was
  valid before, with both buttons drawn on but only the first one's value as the group's.
  Buttons of a group with the same value are now on together, as viewers show them, encrypted
  or not.
- An `emojiImages` image in a run with `verticalAlign` `super` or `sub` is raised or lowered
  with the run's glyphs, its bottom 0.1em below the run's moved baseline. It stayed on the
  line's baseline.
- A page with a side under 3 points renders as PDF/A no more: the render fails with
  `PDFA_CONFLICT` at the page's `size`, at every level. Such a file was not PDF/A. The `Size`
  description says so.
- The schema and the engine agree on more values:
  - `width`, `height`, `minWidth`, `minHeight`, `maxWidth`, `maxHeight`, `flexBasis`, `gap`,
    `rowGap`, `columnGap` and `padding`, percentage grid tracks and `fitContent` are not
    negative in the schema either (new `NonNegativePercent`, `NonNegativeLength` and
    `NonNegativeLengthPercent`). The engine already rejected negative ones with `OUT_OF_RANGE`.
  - An integer written with a zero fraction (`"weight": 400.0`, `"version": 1.0`,
    `"colSpan": 1.0`) is read as the integer, as JSON Schema reads it. It was `INVALID_TYPE`.
  - `"options": []` is `INVALID_VALUE` on every field kind, as the schema's `minItems` says. On
    a text or checkbox field the engine accepted it.
  - A percentage or `fr` size past its bound by digits a 32-bit float drops (`"10000.0001%"`,
    `"1000000.01fr"`) is `OUT_OF_RANGE`, as the schema's pattern says, and a negative
    percentage too small for a float stays negative. Other numbers are read as 32-bit floats,
    which `docs/SCHEMA.md` now says.
  - `TableCell.style` lists `float` and `clear` among the properties a cell does not take, and
    `float`, `Break.before` and `PageBreakNode` say that a float takes no forced page break,
    on it or inside it.

## 2.4.1 - 2026-10-15

Still document schema version 1.

### Fixed

- `fallbackFonts` holds at most 256 ids; a longer list is `OUT_OF_RANGE`. It was unbounded, so
  a document with a longer one was valid before. An id listed again is skipped: each font is
  tried once, where it is first listed.

## 2.4.0 - 2026-10-15

Still document schema version 1.

### Added

- `Style.float` (`left`, `right`, `none`) and `Style.clear` (`left`, `right`, `both`,
  `none`): floats in column boxes, the page and cells, with text wrapping beside them and boxes
  narrowed beside them. Floats go in column boxes only, not on cells, not absolutely positioned
  and without forced breaks; at most 1000 per box; a box with floats takes no `justifyContent`
  or `alignContent`, and its children no `flexGrow` or `flexBasis`.
- `Style.textWrap` on text nodes: `wrap` (the default, first fit, as before) or `pretty`, which
  sets each stretch between forced breaks as a whole (Knuth and Plass's total fit) and lets the
  spaces of justified lines shrink by up to a third. Bounded per paragraph (20 000 break
  opportunities, 512 open breakpoints, 2 097 152 lines tried), past which it breaks first fit.
- `TextRun.verticalAlign`: `baseline` (the default), `super` or `sub`. A superscript's
  baseline is raised and a subscript's lowered by the offsets the font gives (OS/2), for text
  of the run's size, and the line grows to fit them. The run keeps its own `size`.
- `TextRun.fontFeatures`: OpenType features by tag, as CSS `font-feature-settings`
  (`{"tnum": 1, "liga": 0}`): 0 turns a feature off, 1 on, and a larger value picks an
  alternate. At most 32 per run, values up to 65535, and 64 different sets in a document.
- `BoxNode.backgroundImage` (`$defs/BackgroundImage`): an image painted into the box's padding
  box, over its `backgroundColor` and under its borders and children, clipped to the padding box
  rounded by `borderRadius`. It takes `src` or `data` (exactly one, as on an `image` node), `fit`
  (default `fill`) and `objectPosition`, with the same bounds as on an `image` node. Optional;
  documents without it render as before.
- `TextRun.image` (`$defs/InlineImage`): an image in the line in place of the run's text, a run
  having exactly one of `text`, `placeholder` and `image`. It takes `src` or `data`, `width` and
  `height` in (0, 14400] points (one from the other by the image's aspect ratio, and 1em high,
  the run's `size`, with neither), `fit`, `objectPosition`, and `alt` (at most 1024 characters),
  the text copying and searching give for it. The run's `font` and `size` are the line's strut.
  It breaks lines like one character.
- `Document.emojiImages`: emoji sequences drawn as images, sequence → image id (at most 4096,
  each key one emoji sequence of at most 64 bytes in UTF-8; U+FE0F is ignored). Where text has the
  sequence with emoji presentation, the image takes its place, 1em high with its aspect ratio,
  its bottom 0.1em below the baseline, and copies as the sequence. A ZWJ sequence without an
  image tries its parts; the rest is drawn by the fonts.
- `TextRun.verticalAlign` places an image run with `middle`, `textTop`, `textBottom`, `top`,
  `bottom`, or a number: points its bottom sits above the baseline (within ±14400). On a text
  run they are `INVALID_VALUE`.
- `Field.name` may contain dots, which make groups of fields: `address.street` is the field
  `street` in the group `address`. A name has at most 32 parts of 1 to 128 characters, and at
  most 512 characters in all (it was one part of at most 128). A name that is both a field and a
  group (`a` and `a.b`) is `DUPLICATE_ID`. Documents without dots render as before.
- `Field.kind: "list"`, a list box: `options` (required) and `font` (required) as for `select`,
  and `value`, the selected option. `Field.multiSelect` (list only) lets several options be
  selected; `value` is then an array of options, each at most once (at most 1000). An array
  `value` on any other field is `INVALID_VALUE`.
- `Field.format` (`$defs/FieldFormat`), on single-line text fields that are not passwords:
  `type` (`number`, `percent`, `date`, `time`, `zip`, `zipPlus4`, `phone`, `ssn`) with
  `decimals` (0 to 10), `separators`, `negative`, `currency` (at most 8 characters, no control
  characters, quotes or backslashes) and `currencyBefore` for numbers, and `pattern` (required,
  at most 64 characters; a time's shows only `H`, `h`, `M`, `s` and `t`) for dates and times.
  `value` must fit the format; a time is `HH:MM[:SS]`, or a date with a time.
- A `note` node (`NoteNode`): a text annotation, `{"type":"note","note":{"contents"}}` with
  `author`, `color` (default yellow) and `open`. `contents` is 1 to 8000 characters and `author`
  at most 256. It takes `style`, `break`, `pages`, `debug` and `id`, but no `link` or
  `bookmark`, and no space in the layout. Its icon is 20 pt square at any zoom and stays upright
  under a transform.
- `TextRun.note` (`$defs/Note`): a note in the line, in place of the run's text, a run having
  exactly one of `text`, `placeholder`, `image` and `note`. It takes no room; its icon hangs from
  the top of the line where the run is, on the page where the line starts. The run's `font` and
  `size` are the line's strut, and line breaking keeps it with the character before it, or after
  a space, the one after it.
- SVG images may contain text (`<text>`, `<tspan>`). It is laid out with the document's fonts:
  `FontDecl.family`, `weight` and `style`, which were descriptive until now, are what its
  `font-family`, `font-weight` and `font-style` select a declared font by. A document whose SVG
  images have text must declare a font; one that declares none fails with `INVALID_IMAGE`, and
  so does text on a path, vertical text and text that an XML entity expands to. The text counts
  toward the limits of its SVG as it is drawn (its text nodes as elements). Documents with SVG
  images without text render as before.

### Fixed

- `debug` on a text node also outlines its lines: each line box, its baseline, and the glyphs of
  each run on the line.
- `Field.options` holds at most 1000 options of at most 1000 characters each, and `Field.value`
  at most 8000 characters; longer ones are `INVALID_VALUE`. Both were unbounded, so a document
  with longer ones was valid before.

## 2.3.0 - 2026-10-13

Still document schema version 1.

### Added

- `Meta.producer`, `Meta.pageMode` and `Meta.pageLayout`: the PDF producer (default
  `Inkoxide <version>`), what the viewer shows when it opens the document (`useNone`,
  `useOutlines`, `useThumbs`, `fullScreen`; default `useOutlines` when the document has
  bookmarks, else `useNone`, as before), and how it lays out the pages (`singlePage`,
  `oneColumn`, `twoColumnLeft`, `twoColumnRight`, `twoPageLeft`, `twoPageRight`; default: not
  set). All optional; documents without them render as before.

### Fixed

- **Engine parity:** integers are bounded as the schema states. An integer past the engine's own
  integer type (`weight: 70000`, `level: 300`, `orphans: -1`, `maxLines: 5000000000`) is
  `OUT_OF_RANGE`, like one past a bound the schema states; it was `INVALID_VALUE`. The schema
  states those limits where it had none: `maxLines`, `Field.maxLength`, `colSpan`, `rowSpan` and
  `headerRows` are at most 4294967295, and `pages` numbers are within ±2147483647 (from
  -2147483648). The engine already rejected larger values.
- **Engine parity:** percentages and flexible sizes are read exactly as the `Percent` and `Fr`
  patterns state. The engine accepted `".5%"`, `"5.%"`, `".5fr"` and `"-0fr"`, which the
  schema rejects; they are `INVALID_VALUE`. A table column of `"0fr"` is rejected by both now:
  the schema states that an fr column width is positive, as a width in points is, and the
  engine reports it as `OUT_OF_RANGE` instead of `INVALID_VALUE` with a misleading message.
- An empty or too long `link` or bookmark `title` is `INVALID_VALUE`, like an `Id` or a field
  `name` of the wrong length; it was `OUT_OF_RANGE`, which is for numbers.
- **Forced breaks:** a `pageBreak` or `break.before/after: "page"` inside a row, grid, wrapping
  or reversed box, or inside a positioned, rotated, transformed or fixed node, is
  `INVALID_NODE` / `INVALID_VALUE`, and so is `before/after: "page"` on an absolutely
  positioned node: the engine accepted them and did nothing. Forced breaks elsewhere work at any
  depth and inside `inside: "avoid"`, and one at the end of the flow adds no page. `Break`
  documents how rows, grids and content taller than a page split.
- **Table cells:** `TableCell.style` says how a cell is sized. A cell's `height` is a minimum
  (the row grows to fit the content) instead of a fixed height that let the content overlap the
  next row. The styles a cell ignored or misapplied are `STYLE_NOT_APPLICABLE`: `width`,
  `minWidth`, `maxWidth`, `maxHeight`, `margin`, `position`, `inset`, `alignSelf`,
  `justifySelf`, `flexGrow`, `flexShrink`, `flexBasis`, `gridRow`, `gridColumn`, `gridArea`,
  `overflow`, `opacity` and `rotate`, as `transform`, `transformOrigin` and `zIndex` already
  were.
- **Collapsed borders:** a cell's `borderStyle` applies in a table with `borderCollapse:
  "collapse"`; dashed and dotted borders were drawn solid. `Style.borderCollapse` says how two
  borders that meet are merged: the wider wins, then solid over dashed over dotted.
- **Pagination:** `Break.minPresenceAhead` is described: it counts from the node's top and
  includes its height. On a box's first in-flow child, it and `break.before: "page"` (and a
  `pageBreak`) move the box too, so the box no longer leaves its empty top on the page before.
  A table whose first row is taller than a page splits that row where the table starts, instead
  of moving to a new page. `inset` says that relative offsets count in pagination.
- **Lengths:** a percentage height of a page child is of the page content height; it was
  `auto`. `Length` and `LengthPercent` say what percentages resolve against: gaps against the
  box's own content box, as in CSS.
- **Text:** `whiteSpace` collapses only spaces, tabs and line breaks, as in CSS; other space
  characters keep their width (they became ordinary spaces). Tabs in `pre` and `pre-wrap`
  advance to the next tab stop, 8 spaces of the font apart, instead of becoming four spaces.
- **`GridPlacement`** with `start`, `end` and `span` places the item between `start` and
  `end`, and ignores `span`, as CSS does when both lines are set after a span. The engine used
  `start` and `span` and ignored `end`. The description also says that `span` can go with `end`
  alone, which the engine already supported.
- **Page numbers in flow text** (engine 0.5.0): a `placeholder` run in a page's flow is laid
  out with the digits of the page it lands on, as in headers and footers, and the flow is
  paginated again when those digits move it. Until then flow text kept the width of a
  three-digit stand-in, so a box sized by its text was too wide for a short number and a number
  of four digits or more could overflow. Text painted on several pages (a fixed node, a table's
  header rows) keeps the stand-in width.

### Documentation

- **Descriptions:** the schema describes rules the engine already applied. A radio button needs
  a non-empty `value` (`MISSING_FIELD`); a text field's `value` is at most `maxLength`
  characters; `gridArea` cannot be combined with `gridRow` or `gridColumn`;
  `gridTemplateAreas` has at most 10000 cells; `transformOrigin` does not apply to table cells;
  a `#id` link must name a displayed node in the flowing content, not one in a header or footer
  or under `display: none`.
- **`TransformOp`:** the description said angles are within ±1000000; `skew` angles are within
  (−90, 90), as the schema's own bounds and the engine already required.
- **SCHEMA.md** states every bound of the schema: `maxItems` and `exclusiveMaximum` (an array of
  a fixed length reads "exactly N items"), the bounds of array items and of `oneOf` branches,
  and every required key of an inline object (`TrackSize` is `{min, max}`, not `{min: …}`). Its
  table of validation codes is checked against the engine's, and `PARSE_ERROR` covers
  MessagePack too.
- **Types:** a `TransformOp`, `TrackSize` or `TemplateTrack` object forbids the keys of the
  other forms (`rotate?: never` beside `translate`), so `{ translate: [1, 2], rotate: 5 }` no
  longer type-checks; validation always rejected it.

## 2.2.0 - 2026-10-12

Still document schema version 1.

### Fixed

- **Engine parity:** the engine enforces every bound the schema states. An `Id` of 0 or more
  than 256 characters and an empty `FontDecl.family` are `INVALID_VALUE`, and a
  `GridPlacement.span` of 0 is `OUT_OF_RANGE`; the engine accepted them, and laid out
  `span: 0` as 1. The schema states the engine's existing bounds of `GridPlacement`: `start`
  and `end` are within ±32767 and not 0, and `span` is at most 65535.

### Documentation

- **Descriptions:** the schema describes rules the engine already applied. `break` with a value
  other than its defaults is `INVALID_VALUE` on a header or footer, on a node in a table cell
  and on any node inside these, and `pageBreak` is `INVALID_NODE` there; page margins that
  leave no room for content are `OUT_OF_RANGE` at `margin`; a form field `name` used twice is
  `DUPLICATE_ID`.

## 2.1.0 - 2026-10-12

Still document schema version 1.

### Added

- **Debugging:** `debug` on nodes (all but `pageBreak`), table rows and cells, and pages draws
  the element's margin, border, padding and content boxes and its size over the page; on a
  page, for the page and every element on it. It changes the output and is off by default.
- **Text runs:** `hyphenate` on a run overrides the text node's `hyphenate` for the run's
  words, in the node's language.
- **Images:** `objectPosition` places an image with `fit` `contain`, `cover` or `none` in its
  box, like CSS `object-position`: `{x, y}`, each a keyword (`left`/`center`/`right`,
  `top`/`center`/`bottom`), a percentage (within ±10000%) or points (within ±14400). The
  default is centred, as before.

### Fixed

- **Fixed nodes:** a fixed node (`break.fixed`) with `position: "absolute"` that is a child of
  the page is placed against the page content box, at the same place on every page, and takes
  no space. Before, its `inset` and percentages were resolved against the whole flow, several
  pages tall, so a `bottom` inset or a node after content that moved to a later page landed
  elsewhere, and a node below the content could add a page. One placed on the first page with
  `top`, `left` and `right` in points, before any content moves to another page, renders as
  before. `fixed` now has a description in the schema. Such a node with a negative `zIndex` is
  painted under the flow, the others over it. Its own `break` may hold only `fixed`, and inside
  it `break` and `pageBreak` are refused, as they did nothing there.
- **Number bounds:** every length and the other unbounded numbers have a range, so layout can
  no longer overflow and write `inf` or `NaN` into the PDF, which made it invalid. A percentage
  like `"9999999999999999999999999999999999999%"` in `width`, `margin` or a `translate` was
  accepted. Percentages are now within ±10000% everywhere; points (lengths, column widths, grid
  tracks, border widths and radii, `borderSpacing`, `minPresenceAhead`, row `minHeight`), `fr`,
  `flexGrow`, `flexShrink`, `rotate` and the scale, rotate and matrix values of `transform` are
  within ±1000000 (non-negative where they were); `aspectRatio` is within [0.000001, 1000000].
  A value past these is `OUT_OF_RANGE` at its path; errors on grid tracks and skew angles now
  point at the value (`gridTemplateRows[0].min`, `transform[0].skew[0]`). The schema also
  states the engine's existing bounds of `lineHeight` (at most 100), `letterSpacing` (±1000)
  and `textIndent` (±10000).

## 2.0.0 - 2026-10-11

Still document schema version 1; documents do not change. Released with `inkoxide` 0.2.0.

### Breaking

- **ES modules only:** the package is an ES module (`"type": "module"`) and needs Node.js 22 or
  later. Replace `require('@inkoxide/schema')` with `import … from '@inkoxide/schema'`.

## 1.0.0 - 2026-10-11

Schema version 1, the first release.

- **Nodes:** `box`, `text` (with styled runs), `image`, `table`, `field` (text, checkbox, radio
  and select form fields), `pageBreak` and `spacer`.
- **Pages:** page templates with size, margin, header and footer; `pageNumber` and
  `totalPages` placeholders in text.
- **Layout:** flexbox and CSS grid (track sizing with `minmax`, `fitContent`, `repeat` with
  `auto-fill` and `auto-fit`, named areas), absolute positioning, `zIndex`, transforms.
- **Visual styles:** backgrounds, borders per side with per-side styles, per-corner radii,
  opacity, clipping with `overflow`.
- **Text:** font, size, weight and style per run; alignment including `justify`, `start` and
  `end`; hyphenation; `whiteSpace`, `textIndent`, `maxLines` with ellipsis; bidirectional text
  with `direction`; underline and strike-through with colour, thickness and style.
- **Tables:** column widths, `colSpan` and `rowSpan`, repeating header rows, collapsed or
  separate borders with `borderSpacing`; rows split across pages.
- **Pagination:** `break` (before, after, inside, `minPresenceAhead`), `orphans` and `widows`,
  and `pages` to show a node on some pages only.
- **Links and outline:** `link` (`#id` or a URI) on nodes and runs, and `bookmark` entries
  that build the document outline.
- **Images:** JPEG, PNG, GIF (first frame), WebP and SVG, by id or as a `data:` URL.
- **Validation:** the JSON Schema carries `discriminator: { propertyName: "type" }` on `Node`,
  so ajv reports errors for the matching node type only, with the engine's error paths.
